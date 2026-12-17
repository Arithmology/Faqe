#import <Metal/Metal.h>
#include <cassert>
#include <chrono>
#include <complex>
#include <cstdint>
#include <map>
#include <sys/resource.h>
#include <vector>
using U = uint32_t;
using Z = std::complex<float>;
using Clock = std::chrono::steady_clock;
static NSString *src = @R"metal(
#include <metal_stdlib>
using namespace metal;
inline float2 muladd(float2 z,float2 a,float2 b){
 return z+a*b.x+float2(-a.y,a.x)*b.y;
}
kernel void scatter(device float2* state,constant uint *lanes,constant float2* seed,uint r [[thread_position_in_grid]]){
 state[lanes[r]]=seed[r];
}
kernel void gather(device float2* state,constant uint *lanes,device float2* out,uint r [[thread_position_in_grid]]){
 out[r]=state[lanes[r]];
}
// One thread owns a disjoint set of complex entries. Read all inputs before
// replacing them, including when a map expands or contracts the frontier.
template<uint I,uint O> inline void dotmap(device float2* state,constant uint *lut,constant float2 *m,uint r){
 auto k=lut+I+O;
 uint base=k[r&255]|k[256+((r>>8)&255)]|k[512+(r>>16)];
 float2 cell[I];
 #pragma unroll
 for(uint i=0;i<I;i++)cell[i]=state[base+lut[i]];
 for(uint j=0;j<O;j++){
   float2 z=0;
   #pragma unroll
   for(uint i=0;i<I;i++)z=muladd(z,cell[i],m[j*I+i]);
   state[base+lut[I+j]]=z;
 }
}
kernel void general(device float2* state,constant uint *lut,constant float2 *m,constant uint2 &n,constant uint &offset [[buffer(4)]],uint r [[thread_position_in_grid]]){
 r+=offset;
 auto k=lut+n.x+n.y;
 uint base=k[r&255]|k[256+((r>>8)&255)]|k[512+(r>>16)];
 float2 cell[256];
 for(uint i=0;i<n.x;i++)cell[i]=state[base+lut[i]];
 for(uint j=0;j<n.y;j++){
   float2 z=0;
   for(uint i=0;i<n.x;i++)z=muladd(z,cell[i],m[j*n.x+i]);
   state[base+lut[n.x+j]]=z;
 }
}
)metal";
struct Map {
  U in, out, n, addr, coeff;
  id<MTLComputePipelineState> kernel;
};
static U get() {
  U i;
  assert(fread(&i, 4, 1, stdin) == 1);
  return i;
}
struct Panel {
  U begin, end, parts;
};

int main() {
  @autoreleasepool {
    assert(get() == 1);
    std::map<std::pair<U, U>, id<MTLComputePipelineState>> pipes;
    std::vector<U> table;
    U count = get(), L = 1U << get(), R = 1U << get();
    assert(count == 50 && L == 16384 && R == 1024);
    table.resize(L + R);
    assert(fread(table.data(), 4, L + R, stdin) == L + R);
    std::vector<Panel> panels(get());
    for (auto &p : panels) {
      p.begin = get();
      p.end = get();
      p.parts = get();
    }
    std::vector<Map> stages(count);
    U size = L;
    for (U t = 0; t < count; t++) {
      auto &op = stages[t];
      U a = op.in = get(), b = op.out = get();
      op.n = get();
      assert(a <= 256 && b <= 256 && a * b <= 16384);
      op.addr = table.size();
      op.coeff = size;
      size += a * b * (t == 0 ? 4 : t == count - 1 ? 2 : 1);
      U len = a + b + 768;
      table.resize(op.addr + len);
      assert(fread(table.data() + op.addr, 4, len, stdin) == len);
      if (a <= 32 && b <= 32)
        pipes[{a, b}] = nil;
    }
    U right = size;
    size += 2 * R;
    auto dev = MTLCreateSystemDefaultDevice();
    for (auto &[p, obj] : pipes) {
      U i = p.first, o = p.second;
      src = [src
          stringByAppendingFormat:
              @"\nkernel void m%u_%u(device float2* a, constant uint* b, "
              @"constant float2* c,constant uint &base [[buffer(4)]],uint r "
              @"[[thread_position_in_grid]]){dotmap<%u,%u>(a,b,c,r+base);}\n",
              i, o, i, o];
    }
    NSError *err = nil;
    auto library = [dev newLibraryWithSource:src options:nil error:&err];
    if (!library) {
      NSLog(@"%@", err);
      return 1;
    }
    auto pipe = [&](NSString *s) {
      auto f = [library newFunctionWithName:s];
      auto p = [dev newComputePipelineStateWithFunction:f error:nil];
      assert(p);
      return p;
    };
    auto init = pipe(@"scatter"), getout = pipe(@"gather"),
         other = pipe(@"general");
    for (auto &[p, obj] : pipes)
      obj = pipe([NSString stringWithFormat:@"m%u_%u", p.first, p.second]);

    for (auto &op : stages)
      op.kernel =
          op.in <= 32 && op.out <= 32 ? pipes.at({op.in, op.out}) : other;
    auto queue = [dev newCommandQueue];
    auto alloc = [&](U n) {
      auto p = [dev newBufferWithLength:n options:MTLResourceStorageModeShared];
      assert(p);
      return p;
    };
    auto v = alloc(1u << 26), lut = alloc(4 * table.size()),
         coeff = alloc(8 * size), out = alloc(8 * 4 * R);
    memcpy(lut.contents, table.data(), lut.length);
    std::vector<U>().swap(table);
    U bytes = v.length + lut.length + coeff.length + out.length;
    printf("%u %lu\n", bytes, dev.currentAllocatedSize);
    fflush(stdout);
    auto m = (Z *)coeff.contents;

    U ticket;
    while (fread(&ticket, 4, 1, stdin) == 1) {
      @autoreleasepool {
        auto t0 = Clock::now();
        assert(ticket == 0 && fread(m, 8, size, stdin) == size);
        auto cmd = [queue commandBuffer];
        auto enc = [cmd computeCommandEncoder];
        auto run = [&](id<MTLComputePipelineState> p, U n) {
          [enc setComputePipelineState:p];
          [enc dispatchThreads:MTLSizeMake(n, 1, 1)
              threadsPerThreadgroup:MTLSizeMake(std::min(128U, n), 1, 1)];
        };
        [enc setBuffer:v offset:0 atIndex:0];
        // Each (413,458) contribution has its own seed map, penultimate
        // projection and final row. Recycle the same 23-index state four times.
        for (U c = 0; c < 4; c++) {
          [enc setBuffer:lut offset:0 atIndex:1];
          [enc setBuffer:coeff offset:0 atIndex:2];
          run(init, L);
          for (auto p : panels) {
            for (U tile = 0; tile < p.parts; tile++)
              for (U t = p.begin; t < p.end; t++) {
                auto &op = stages[t];
                U base = tile * (op.n / p.parts);
                U lane = t == 0 ? c : t == count - 1 ? c >> 1 : 0;
                [enc setBytes:&base length:4 atIndex:4];
                [enc setBufferOffset:op.addr * 4ULL atIndex:1];
                [enc setBufferOffset:(op.coeff + lane * op.in * op.out) * 8ULL
                             atIndex:2];
                if (op.kernel == other) {
                  U n[2] = {op.in, op.out};
                  [enc setBytes:n length:8 atIndex:3];
                }
                run(op.kernel, op.n / p.parts);
              }
          }
          [enc setBufferOffset:L * 4ULL atIndex:1];
          [enc setBuffer:out offset:c * R * 8ULL atIndex:2];
          run(getout, R);
        }
        [enc endEncoding];
        [cmd commit];
        [cmd waitUntilCompleted];
        if (cmd.status != MTLCommandBufferStatusCompleted) {
          NSLog(@"%@", cmd.error);
          return 2;
        }
        auto result = (Z *)out.contents;
        std::complex<double> sum = 0;
        for (U c = 0; c < 4; c++) {
          auto edge = m + right + (c & 1) * R;
          for (U i = 0; i < R; i++)
            sum += std::complex<double>(result[c * R + i]) *
                   std::complex<double>(edge[i]);
        }
        struct rusage ru;
        getrusage(RUSAGE_SELF, &ru);
        printf("%.16g %.16g %.10g %.10g %ld\n", sum.real(), sum.imag(),
               std::chrono::duration<double>(Clock::now() - t0).count(),
               cmd.GPUEndTime - cmd.GPUStartTime, ru.ru_maxrss);
        fflush(stdout);
      }
    }
  }
}
