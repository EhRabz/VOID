// The depth and the movements of a picture that was turned about the eye, as if it had been drawn from there: what Streamline's frame generation is told
// of it. The picture before may have been turned too, by another angle, so a movement has to end where that one shows the thing. About the eye a place of
// the picture goes to the same place at any depth. Compiled: dxc -T cs_6_0 -E main -Fo warp_retold.dxil warp_retold.hlsl
cbuffer Turn : register(b0) {
    row_major float4x4 turned_to_drawn;
    row_major float4x4 drawn_to_turned;
    // The same of the picture before.
    row_major float4x4 before_to_turned;
    uint2 depth_size, vectors_size;
    // Makes parts of the picture's size of a movement. It goes from a thing's place to the one it had in the picture before.
    float2 scale;
};
Texture2D<float> depth_in : register(t0);
Texture2D<float2> vectors_in : register(t1);
RWTexture2D<float> depth_out : register(u0);
RWTexture2D<float2> vectors_out : register(u1);

float4 seen(float2 uv, float depth, float4x4 to) {
    return mul(float4(uv.x * 2 - 1, 1 - uv.y * 2, depth, 1), to);
}

float2 place(float4 clip) {
    return (clip.xy / clip.w) * float2(0.5, -0.5) + 0.5;
}

// The texel at a place; beyond an edge the picture is mirrored (warp_edges.hlsl).
int3 texel(float2 uv, uint2 size) {
    int2 p = int2(floor(uv * float2(size))), n = int2(size);
    return int3(clamp(min(max(p, -1 - p), 2 * n - 1 - p), 0, n - 1), 0);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (all(id.xy < depth_size)) {
        float2 drawn = place(seen((float2(id.xy) + 0.5) / float2(depth_size), 0, turned_to_drawn));
        float4 clip = seen(drawn, depth_in.Load(texel(drawn, depth_size)), drawn_to_turned);
        depth_out[id.xy] = saturate(clip.z / clip.w);
    }
    if (all(id.xy < vectors_size)) {
        float2 uv = (float2(id.xy) + 0.5) / float2(vectors_size);
        float2 drawn = place(seen(uv, 0, turned_to_drawn));
        float2 moved = vectors_in.Load(texel(drawn, vectors_size));
        float4 before = seen(drawn + moved * scale, 0, before_to_turned);
        // (What was beside or behind the camera has no place there.)
        vectors_out[id.xy] = before.w > 0.05 ? (place(before) - uv) / scale : moved;
    }
}
