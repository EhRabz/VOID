// Two independent mip jobs share one dispatch and scratch UAV. Each
// group belongs to exactly one job, including partial final rows.
struct Job {
 uint width,height,pitch,bpe;
 uint bw,bh,blocks,blockBytes;
 uint4 xlo,xhi,ylo,yhi;
};
cbuffer Params : register(b0) {
 Job jobs[2];
 uint split,offset0,offset1,pad0;
};
ByteAddressBuffer firstInput : register(t0);
ByteAddressBuffer secondInput : register(t1);
RWByteAddressBuffer result : register(u0);
uint swizzle(uint x,uint4 lo,uint4 hi) {
 return ((x&1)?lo.x:0)|((x&2)?lo.y:0)|((x&4)?lo.z:0)|((x&8)?lo.w:0)
       |((x&16)?hi.x:0)|((x&32)?hi.y:0)|((x&64)?hi.z:0)|((x&128)?hi.w:0);
}
[numthreads(64,1,1)]
void main(uint3 group:SV_GroupID,uint lane:SV_GroupIndex) {
 bool second=group.x>=split;
 Job j=jobs[second?1:0];
 uint g=second?group.x-split:group.x;
 uint cols=(j.width+63)/64;
 uint y=g/cols, x=(g-y*cols)*64+lane;
 if(x>=j.width || y>=j.height) return;
 uint src=(((y>>j.bh)*j.blocks)+(x>>j.bw))*j.blockBytes;
 src|=swizzle(x,j.xlo,j.xhi)|swizzle(y,j.ylo,j.yhi);
 uint dst=(second?offset1:offset0)+y*j.pitch+x*j.bpe;
 [branch] if(second) {
    if(j.bpe==8) result.Store2(dst,secondInput.Load2(src));
    else result.Store4(dst,secondInput.Load4(src));
 } else {
    if(j.bpe==8) result.Store2(dst,firstInput.Load2(src));
    else result.Store4(dst,firstInput.Load4(src));
 }
}
