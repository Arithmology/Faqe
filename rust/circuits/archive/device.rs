//! Apple Silicon uses the same in-place linear maps via wgpu's Metal backend.
use super::maps::{Layout, Pair};
use super::C;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fmt::Write;
use wgpu::{util::DeviceExt, *};

const HEADER: &str = r#"
@group(0) @binding(0) var<storage,read_write> v:array<vec2f>;
@group(0) @binding(1) var<storage,read> lut:array<u32>;
@group(0) @binding(2) var<storage,read> coeff:array<vec2f>;
@group(0) @binding(3) var<storage,read_write> out:array<vec2f>;
@group(0) @binding(4) var<uniform> p:vec4u;
@compute @workgroup_size(128)
fn seed(@builtin(global_invocation_id) id:vec3u){
    if id.x<p.z { v[lut[id.x]]=coeff[id.x]; }
}
@compute @workgroup_size(128)
fn gather(@builtin(global_invocation_id) id:vec3u){
    if id.x<p.z { out[p.y+id.x]=v[lut[p.x+id.x]]; }
}
fn mac(z:vec2f,x:vec2f,y:vec2f)->vec2f{
    return z+x*y.x+vec2f(-x.y,x.x)*y.y;
}
fn address(r:u32,b:u32)->u32{
    return lut[b+(r&255u)]|lut[b+256u+((r>>8u)&255u)]|lut[b+512u+(r>>16u)];
}
"#;

fn kernel(s: &mut String, i: usize, o: usize) {
    // The wide expansion shares one row across a workgroup. Each lane
    // writes one output after all 32 inputs have left the state buffer.
    if i == 32 && o == 128 {
        s.push_str(r#"
var<workgroup> source:array<vec2f,32>;
@compute @workgroup_size(128) fn m32_128(@builtin(workgroup_id) g:vec3u, @builtin(local_invocation_index) j:u32){
    let base=address(g.x,p.x+160u);
    let c=p.y+(g.x>>p.w)*4096u;
    if j<32u { source[j]=v[base+lut[p.x+j]]; }
    workgroupBarrier();
    var z=vec2f(0.);
    for(var k=0u;k<32u;k++){z=mac(z,source[k],coeff[c+j*32u+k]);}
    v[base+lut[p.x+32u+j]]=z;
}
"#);
        return;
    }
    writeln!(
        s,
        "@compute @workgroup_size(128) fn m{i}_{o}(@builtin(global_invocation_id) id:vec3u){{
        let r=id.x; let c=p.y+(r>>p.w)*{i}u*{o}u; if id.x>=p.z{{return;}}
        let base=address(r,p.x+{}u);",
        i + o
    )
    .unwrap();
    // Large rectangular maps touch only the narrow ends of the schedule.
    if i.max(o) > 32 {
        writeln!(
            s,
            "var x:array<vec2f,{i}>;for(var a=0u;a<{i}u;a++){{x[a]=v[base+lut[p.x+a]];}}
          for(var b=0u;b<{o}u;b++){{
          var z=vec2f(0.); for(var a=0u;a<{i}u;a++){{z=mac(z,x[a],coeff[c+b*{i}u+a]);}}
          v[base+lut[p.x+{i}u+b]]=z;}}"
        )
        .unwrap();
    } else {
        for k in 0..i {
            writeln!(s, "let x{k}=v[base+lut[p.x+{k}u]];").unwrap()
        }
        for j in 0..o {
            writeln!(s, "var z{j}=vec2f(0.);").unwrap();
            for k in 0..i {
                writeln!(s, "z{j}=mac(z{j},x{k},coeff[c+{}u]);", j * i + k).unwrap()
            }
            writeln!(s, "v[base+lut[p.x+{}u]]=z{j};", i + j).unwrap();
        }
    }
    s.push_str("}\n");
}

pub(super) struct DeviceMaps {
    device: Device,
    queue: Queue,
    bind: BindGroup,
    pipelines: Vec<ComputePipeline>,
    work: Vec<(usize, u32)>,
    input: Buffer,
    out: Buffer,
    read: Buffer,
}
impl DeviceMaps {
    pub fn new(l: &Layout) -> Result<Option<Self>> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::METAL,
            ..Default::default()
        });
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
        else {
            return Ok(None);
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))?;
        let buffer = |usage, size: usize| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size: size as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        let data = |usage, bytes: &[u32]| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                usage,
                contents: bytemuck::cast_slice(bytes),
            })
        };
        let state = buffer(BufferUsages::STORAGE, l.cells * 8);
        let input = buffer(
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
            l.base.last().unwrap() * 8,
        );
        let output = l.end.len() * l.slices * 8;
        let out = buffer(BufferUsages::STORAGE | BufferUsages::COPY_SRC, output);
        let read = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST, output);
        let mut table: Vec<u32> = l.seed.iter().chain(&l.end).map(|&x| x as u32).collect();
        let mut desc = vec![];
        let mut source = HEADER.to_owned();
        let mut names = vec!["seed".to_string(), "gather".to_string()];
        let mut shapes = BTreeMap::new();
        for m in &l.maps {
            let shape = (m.read.len(), m.write.len());
            let pipeline = *shapes.entry(shape).or_insert_with(|| {
                kernel(&mut source, shape.0, shape.1);
                names.push(format!("m{}_{}", shape.0, shape.1));
                names.len() - 1
            });
            desc.push((
                pipeline,
                table.len(),
                if shape == (32, 128) {
                    m.rows * 128
                } else {
                    m.rows
                },
                (m.rows / m.banks).ilog2(),
            ));
            table.extend(
                m.read
                    .iter()
                    .chain(&m.write)
                    .chain(&m.ext)
                    .map(|&x| x as u32),
            );
        }
        let mut work = vec![];
        let mut params = vec![];
        let mut step = |i, x, y, rows: usize, shift| {
            work.push((i, rows.div_ceil(128) as u32));
            params.extend([x as u32, y as u32, rows as u32, shift]);
            params.resize(params.len() + 60, 0);
        };
        for s in 0..l.slices {
            step(0, 0, 0, l.seed.len(), 0);
            for (j, &(p, a, r, shift)) in desc.iter().enumerate() {
                step(p, a, l.lane(j + 1, s), r, shift);
            }
            step(1, l.seed.len(), s * l.end.len(), l.end.len(), 0);
        }
        let lut = data(BufferUsages::STORAGE, &table);
        let uniform = data(BufferUsages::UNIFORM, &params);
        let entries = [false, true, true, false, false]
            .map(|read_only| BufferBindingType::Storage { read_only });
        let bindings: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(i, &ty)| BindGroupLayoutEntry {
                binding: i as u32,
                visibility: ShaderStages::COMPUTE,
                ty: BindingType::Buffer {
                    ty: if i == 4 {
                        BufferBindingType::Uniform
                    } else {
                        ty
                    },
                    has_dynamic_offset: i == 4,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &bindings,
        });
        let resources: Vec<_> = [&state, &lut, &input, &out, &uniform]
            .iter()
            .enumerate()
            .map(|(i, b)| BindGroupEntry {
                binding: i as u32,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: b,
                    offset: 0,
                    size: if i == 4 { BufferSize::new(16) } else { None },
                }),
            })
            .collect();
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &resources,
        });
        let pipeline = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(source.into()),
        });
        let pipelines = names
            .iter()
            .map(|s| {
                device.create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some(s),
                    layout: Some(&pipeline),
                    module: &module,
                    entry_point: Some(s),
                    compilation_options: Default::default(),
                    cache: None,
                })
            })
            .collect();
        Ok(Some(Self {
            device,
            queue,
            bind,
            pipelines,
            work,
            input,
            out,
            read,
        }))
    }
    pub fn run(&self, l: &Layout, c: &[Pair]) -> Result<C> {
        self.queue
            .write_buffer(&self.input, 0, bytemuck::cast_slice(c));
        let mut cmd = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = cmd.begin_compute_pass(&Default::default());
            for (j, &(i, n)) in self.work.iter().enumerate() {
                pass.set_pipeline(&self.pipelines[i]);
                pass.set_bind_group(0, &self.bind, &[j as u32 * 256]);
                pass.dispatch_workgroups(n, 1, 1);
            }
        }
        cmd.copy_buffer_to_buffer(&self.out, 0, &self.read, 0, self.read.size());
        self.queue.submit([cmd.finish()]);
        let slice = self.read.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        // The Metal backend sleeps a millisecond between blocking polls.
        // Keep short maps responsive without busy-waiting on longer ones.
        for _ in 0..96 {
            if self
                .device
                .poll(PollType::Poll)
                .context("Metal progress")?
                .is_queue_empty()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_micros(50));
        }
        self.device.poll(PollType::Wait).context("Metal wait")?;
        rx.recv()??;
        let z = l.finish(c, bytemuck::cast_slice(&slice.get_mapped_range()));
        self.read.unmap();
        Ok(z)
    }
}
