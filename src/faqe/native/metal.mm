#import <Metal/Metal.h>
#include <sys/resource.h>
#include <vector>
#include <array>
#include <random>
#include <algorithm>
#include <cstdio>
#include <cassert>
#include <cmath>

static NSString* code = @R"metal(
#include <metal_stdlib>
using namespace metal;
struct Op { uint mask,flip; float a,b,c; };
struct Metadata {uint first,last,count;};
kernel void step(device half2 *v [[buffer(0)]],device float *norm [[buffer(1)]],
 constant uint *lut [[buffer(2)]], constant Op *ops [[buffer(3)]],constant Metadata &m [[buffer(4)]],
 uint2 group [[threadgroup_position_in_grid]], uint r [[thread_index_in_threadgroup]]) {
 uint j=group.x+(group.y<<12);
 uint i=lut[r]|lut[256+(j&4095)]|lut[4352+(j>>12)];
 threadgroup float2 share[256];
 float2 z=m.first ? float2(i==0?256.f:0.f,0.f) : float2(v[ulong(i)]);
 for(uint k=0;k<m.count;k++){
  Op o=ops[k];
  float sign=(popcount(i&o.mask)&1)?1.f:-1.f;
  if(o.flip==0){
   z=z*o.a+float2(-z.y,z.x)*(sign*o.b);
  }else{
   float2 x;
   if(o.flip<32){x=simd_shuffle_xor(z,ushort(o.flip));}
   else{
    threadgroup_barrier(mem_flags::mem_threadgroup);
    share[r]=z;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    x=share[r^o.flip];
   }
   z=z*o.a+x*(sign*o.b)+float2(-x.y,x.x)*o.c;
  }
 }
 half2 rounded=half2(z);
 v[ulong(i)]=rounded;
 if(m.last){
  float2 h=float2(rounded);
  float q=simd_sum(dot(h,h));
  threadgroup_barrier(mem_flags::mem_threadgroup);
  if((r&31)==0)share[r>>5].x=q;
  threadgroup_barrier(mem_flags::mem_threadgroup);
  if(r==0){float s=0;for(int u=0;u<8;u++)s+=share[u].x;norm[j]=s;}
 }
}
)metal";
struct Op {unsigned mask,flip;float a,b,c;};
using U=uint32_t;
struct Cx {__fp16 x,y;};
double weight(Cx z){return double(z.x)*z.x+double(z.y)*z.y;}
static void get(void* p,size_t bytes){assert(fread(p,1,bytes,stdin)==bytes);}
int main(int argc,char**argv){
 @autoreleasepool {
 U n,passes;
 get(&n,4);get(&passes,4);assert(n>=12&&n<=32&&passes<2048);
 size_t size=1ULL<<n, blocks=size/256;
 auto dev=MTLCreateSystemDefaultDevice();
 NSError* err=nil;
 auto lib=[dev newLibraryWithSource:code options:nil error:&err];
 if(!lib){NSLog(@"%@",err);return 1;}
 auto pipe=[dev newComputePipelineStateWithFunction:[lib newFunctionWithName:@"step"] error:&err];
 if(!pipe){NSLog(@"%@",err);return 1;}
 assert(pipe.threadExecutionWidth==32 && pipe.maxTotalThreadsPerThreadgroup>=256);
 auto queue=[dev newCommandQueue];
 auto v=[dev newBufferWithLength:4*size options:MTLResourceStorageModeShared];
 auto norm=[dev newBufferWithLength:4*blocks options:MTLResourceStorageModeShared];
 assert(v && norm);
 double gpu=0;
 std::vector<U> lut(8448);
 for(U step=0;step<passes;step++){
  @autoreleasepool {
  U cnt;get(&cnt,4);std::vector<uint8_t> wires(n);get(wires.data(),n);
  std::vector<Op> ops(cnt);get(ops.data(),20*cnt);
  auto fill=[&](U base,U bit,U len){
   lut[base]=0;
   for(U j=1;j<len;j++)lut[base+j]=lut[base+(j&(j-1))]|(1U<<wires[bit+__builtin_ctz(j)]);
  };
  fill(0,0,256);fill(256,8,std::min<size_t>(4096,blocks));fill(4352,20,(blocks+4095)/4096);
  auto lookup=[dev newBufferWithBytes:lut.data() length:lut.size()*4 options:MTLResourceStorageModeShared];
  auto gates=[dev newBufferWithBytes:ops.data() length:cnt*20 options:MTLResourceStorageModeShared];
  auto cmd=[queue commandBuffer];
  auto enc=[cmd computeCommandEncoder];[enc setComputePipelineState:pipe];
  [enc setBuffer:v offset:0 atIndex:0];[enc setBuffer:norm offset:0 atIndex:1];
  [enc setBuffer:lookup offset:0 atIndex:2];[enc setBuffer:gates offset:0 atIndex:3];
  U flags[]={step==0,step+1==passes,cnt};[enc setBytes:flags length:12 atIndex:4];
  [enc dispatchThreadgroups:MTLSizeMake(std::min<size_t>(blocks,4096),(blocks+4095)/4096,1) threadsPerThreadgroup:MTLSizeMake(256,1,1)];
  [enc endEncoding];[cmd commit];[cmd waitUntilCompleted];
  if(cmd.status!=MTLCommandBufferStatusCompleted){NSLog(@"%@",cmd.error);return 2;}
  gpu+=cmd.GPUEndTime-cmd.GPUStartTime;
  }
 }
 const auto *a=(Cx*)v.contents;const auto *w=(float*)norm.contents;
 double total=0;for(size_t j=0;j<blocks;j++)total+=w[j];
 if(!std::isfinite(total)||total<=0){fprintf(stderr,"norm %g first %g last %g GPU %g\n",total,w[0],w[blocks-1],gpu);return 3;}
 std::mt19937_64 gen(strtoull(argv[1],nullptr,10));
 std::array<double,100> draws;
 for(auto &t:draws)t=std::generate_canonical<double,53>(gen)*total;
 std::sort(draws.begin(),draws.end());
 std::vector<U> samples;
 size_t block=0;double offset=0;
 for(double t:draws){
  while(block+1<blocks && offset+w[block]<=t)offset+=w[block++];
  U base=lut[256+(block&4095)]|lut[4352+(block>>12)];
  double h=t-offset;U result=base;
  for(int j=0;j<256;j++){
   U pos=base|lut[j];double p=weight(a[pos]);if(p>0)result=pos;
   if(h<p){result=pos;break;}h-=p;
  }
  samples.push_back(result);
 }
 struct rusage ru;getrusage(RUSAGE_SELF,&ru);
 double cpu=ru.ru_utime.tv_sec+ru.ru_stime.tv_sec+1e-6*(ru.ru_utime.tv_usec+ru.ru_stime.tv_usec);
 printf("%.15g %.10g %llu %ld %.9g\n",total/65536.,gpu,(unsigned long long)(size*4+blocks*4),ru.ru_maxrss,cpu);
 for(int j=0;j<200;j++){U idx;get(&idx,4);assert(idx<size);printf("%.15g ",weight(a[idx])/65536.);}
 puts("");
 for(auto p:samples)printf("%u %.15g\n",p,weight(a[p])/65536.);
 }
}
