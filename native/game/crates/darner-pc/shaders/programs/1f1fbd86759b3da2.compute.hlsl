// 1f1fbd86759b3da2, compute: the projected decals' second step for tiles of one key. One group per tile of 8 x 8 pixels in the
// front of the list of tiles (0e90505eff274aa4 sorts it): the positions of the tile's pixels are bounded by one sphere, the 128
// decals of the key's mask are tested against it, the tile's mask gets a bit for each that meets it, and a tile without any is
// taken out of the list.
//
// One key does not mean one mesh: the pieces of a person's clothes have the same list of decals, each with vertices of its own.
// The translation reads the layout of a pixel's vertices in a loop that serves one piece a round. Both waves of 32 have to meet
// in that loop, and each pixel leaves it when its own piece was served. When one half of a tile shows more pieces than the other,
// the halves no longer meet at the same place, the layout is not the piece's, the positions are wrong, and the tile is taken out:
// squares of 8 x 8 without blood along the seams. Here each pixel reads through its own piece's views, and the group meets twice.
//
// This is Darner's own program for it (`shaders/replace/1f1fbd86759b3da2.compute.hlsl`, by TrustNo1, GPL-3.0-or-later; what each
// part comes from in the console's code is said there), with its views, constants and raw buffers at the registers the native
// renderer's packs bind. The offsets below are the console program's.
cbuffer UserData : register(b0, space0) { uint4 ud[3]; };
cbuffer Root : register(b128, space1) { uint4 root[4096]; };
// The bytes (0, 4, 8 or 12) by which the raw view at each place of the heap begins before the console's.
ByteAddressBuffer view_shifts : register(t253, space1);
ByteAddressBuffer decals : register(t0, space2);
ByteAddressBuffer views : register(t1, space2);
ByteAddressBuffer key_views : register(t2, space2);
ByteAddressBuffer instances : register(t3, space2);
Texture2D<uint4> boxes : register(t4, space2);
Texture2D<uint4> visibility : register(t5, space2);
RWByteAddressBuffer objects : register(u0, space2);
RWByteAddressBuffer tiles : register(u1, space2);
RWByteAddressBuffer masks : register(u2, space2);

static const uint MAX_BYTE = 2147483584u;

// How many bytes a raw view at a register begins before the console's: two bits each in the user data.
uint early(uint bit) { return (ud[2].x >> bit) & 12u; }
static const uint DECALS = 28u, VIEWS = 26u, KEY_VIEWS = 24u, INSTANCES = 22u, OBJECTS = 20u, TILES = 18u, MASKS = 16u;
uint from(uint off, uint bit) { uint b = off + early(bit); return min(max(off, b), MAX_BYTE); }

// A view of the heap: its place and the bytes its raw view begins before the console's.
struct View { uint slot; uint shift; };
View view_of(uint word) { View v; v.slot = word & 0x7ffffffu; v.shift = view_shifts.Load(min(v.slot, 2097151u) << 2u); return v; }
uint shifted(View v, uint off) { uint b = off + v.shift; return b < v.shift ? off : b; }
uint at(View v, uint off) { return min(shifted(v, off), MAX_BYTE); }
// An offset below 2^32 - 12: no wrap test.
uint unwrapped(View v, uint off) { return min(off + v.shift, MAX_BYTE); }
// An offset below 2147483584 - 12: neither.
uint near(View v, uint off) { return off + v.shift; }

ByteAddressBuffer srv_nu(uint i) { ByteAddressBuffer r = ResourceDescriptorHeap[NonUniformResourceIndex(i)]; return r; }
Buffer<float4> typed_nu(uint i) { Buffer<float4> r = ResourceDescriptorHeap[NonUniformResourceIndex(i)]; return r; }

float mul_legacy(float a, float b) { precise float p = a * b; return (a == 0.0f || b == 0.0f) ? 0.0f : p; }

// The three vertex indices of triangle `tri` of the object whose index descriptor is `w0`.
uint3 triangle_indices(uint w0, uint tri)
{
    if (int(w0) >= 0) {
        // 0x268-0x338: a typed index buffer, three entries a triangle.
        Buffer<float4> ib = typed_nu(w0 & 0x7ffffffu);
        uint i = 3u * tri; // v_mul_u32_u24; tri < 2^19
        return uint3(asuint(ib.Load(i).x), asuint(ib.Load(i + 1u).x), asuint(ib.Load(i + 2u).x));
    }
    // 0x340-0x614: a packed buffer: a header, a dword per triangle (its group and three 7-bit
    // offsets), per group a base, and 16-bit indices.
    View s = view_of(w0);
    ByteAddressBuffer b = srv_nu(s.slot);
    uint e = b.Load(near(s, (((b.Load(near(s, 0u)) << 4u) & 0x1ffff0u) | 12u) + (tri << 2u)));
    uint2 h0 = b.Load2(near(s, 0u));
    uint2 h1 = b.Load2(near(s, ((e >> 17u) & 0x7ff0u) + 12u));
    uint base = (((h0.x << 4u) & 0x1ffff0u) | 12u) + (h0.y << 2u) + ((((h1.x << 2u) & 0x10000u) | (h1.y & 0xffffu)) << 1u);
    uint3 off = base + uint3((e << 1u) & 0xfeu, (e >> 6u) & 0xfeu, (e >> 13u) & 0xfeu);
    uint3 idx;
    [unroll] for (uint k = 0u; k < 3u; k++) {
        uint w = b.Load(unwrapped(s, off[k] & 0x7ffffffcu));
        idx[k] = ((off[k] >> 1u) & 1u) == 1u ? (w >> 16u) : (w & 0xffffu);
    }
    return idx;
}

// The vertex layout of the object whose vertex descriptor is `w1`: the word at byte 0 is the
// positions' format in bits 0-4, stride ((w >> 3) & 60) and offset ((w >> 7) & 0x1fffffc); for
// quantised positions a base (96), an axis order (108) and a scale (112).
struct Vertices
{
    View view;
    uint pos_word;
    float3 qbase; uint qorder; float3 qscale;
};

// 0x718-0x884 (vertex 0; 0xa08-0xb64, 0xcb4-0xe0c the others): format 3, three floats; format 2, 64
// bits quantised (24, 24, 16), each a mad of the base and scale, the axes ordered by `qorder`, then
// reversed; any other format, zero.
float3 vertex_position(Vertices v, uint i)
{
    uint fmt = v.pos_word & 31u;
    uint off = ((v.pos_word >> 3u) & 60u) * i + ((v.pos_word >> 7u) & 0x1fffffcu);
    ByteAddressBuffer b = srv_nu(v.view.slot);
    if (fmt == 3u) return asfloat(b.Load3(at(v.view, off)));
    if (fmt != 2u) return float3(0.0f, 0.0f, 0.0f);
    uint2 r = b.Load2(at(v.view, off));
    precise float x = mad(float(r.x >> 8u), v.qscale.x, v.qbase.x);
    precise float y = mad(float((r.x & 0xffu) | ((r.y & 0xffffu) << 8u)), v.qscale.y, v.qbase.y); // v_perm_b32 0x0c060500
    precise float z = mad(float(r.y >> 16u), v.qscale.z, v.qbase.z);
    precise float3 p = float3(x, y, z);
    if (v.qorder == 1u) p = float3(x, z, y);
    else if (v.qorder != 0u) p = float3(z, y, x);
    return p.zyx;
}

// A pixel's position (0xdc-0xec0) and whether it is valid: the console's EXEC at 0xec4. `part` is its mask set, view and decal
// part (v4, v1, v5 at 0x1060-0x1068).
bool pixel_position(uint px, uint py, out float3 pos, out uint4 part)
{
    pos = float3(0.0f, 0.0f, 0.0f);
    part = uint4(0u, 0u, 0u, 0u);

    // 0xdc-0x10c: the visibility texel: x the triangle (19 bits), y the instance (high 16) and object + 1 (low 16), z and w two
    // barycentrics (24 bits each).
    uint4 vis = visibility.Load(int3(px, py, 0));
    if (vis.y == 0u) return false;

    // 0x128-0x1d0. Element -1 of the objects, for a low half of 0, gives 0 on the console.
    uint2 c1 = root[1].xy;
    uint key = instances.Load((vis.y >> 16u) * 48u + 32u + early(INSTANCES)) & 0xffffu;
    uint3 object = uint3(0u, 0u, 0u);
    if ((vis.y & 0xffffu) != 0u) object = objects.Load3(((vis.y & 0xffffu) - 1u) * 12u + early(OBJECTS));
    uint view = key_views.Load(key * 8u + early(KEY_VIEWS));
    uint mask_set = (object.z & c1.x) >> (firstbitlow(c1.x) & 31u);
    if (!(key != 0u && view != 0xffffffffu && mask_set < 64u)) return false;

    // 0x1d4-0x250.
    const float k24 = asfloat(0x33800001u);
    precise float bz = float(vis.z & 0xffffffu);
    precise float bw = float(vis.w & 0xffffffu);
    precise float b1 = saturate(k24 * bw);                   // v6
    precise float b0 = saturate(k24 * bz);                   // v8
    precise float b2 = saturate(-bz * k24 + 1.0f) - b1;      // v7
    uint decal_part = (object.z & c1.y) >> (firstbitlow(c1.y) & 31u);

    uint3 idx = triangle_indices(object.x, vis.x & 0x7ffffu);

    // 0x620-0x714: the layout of this pixel's own piece.
    Vertices v;
    v.view = view_of(object.y);
    ByteAddressBuffer vb = srv_nu(v.view.slot);
    v.pos_word = vb.Load(near(v.view, 0u));
    v.qbase = 0.0f; v.qorder = 0u; v.qscale = 0.0f;
    if ((v.pos_word & 31u) == 2u) {
        uint4 q = vb.Load4(near(v.view, 96u));
        v.qbase = asfloat(q.xyz); v.qorder = q.w;
        v.qscale = asfloat(vb.Load3(near(v.view, 112u)));
    }

    // 0xe9c-0xec0: the position at the pixel.
    float3 p0 = vertex_position(v, idx.x), p1 = vertex_position(v, idx.y), p2 = vertex_position(v, idx.z);
    precise float3 p;
    [unroll] for (uint c = 0u; c < 3u; c++) p[c] = mad(p2[c], b2, mad(p1[c], b1, mul_legacy(p0[c], b0)));
    pos = p;
    part = uint4(mask_set, view, decal_part, 0u);
    return true;
}

// Per lane t: its position (x, y, z, the float's bits; 0 for a lane that is not valid) and 1 when it
// is valid; its mask set, view and decal part.
groupshared uint4 lane_pos[64];
groupshared uint4 lane_part[64];
// The tile's mask, a bit per decal: the console's group memory words 0-3.
groupshared uint mask_words[4];

// 0xec4-0xfb0: the sums of the 64 lanes' positions, as the console's reduction adds them: a pairwise
// tree over the lanes in order (float addition commutes exactly, so each step's operand order does not
// matter, only the grouping).
float3 tree_sum()
{
    precise float3 s8[8];
    [unroll] for (uint g = 0u; g < 8u; g++) {
        precise float3 x[8];
        [unroll] for (uint k = 0u; k < 8u; k++) x[k] = asfloat(lane_pos[8u * g + k].xyz);
        s8[g] = ((x[0] + x[1]) + (x[2] + x[3])) + ((x[4] + x[5]) + (x[6] + x[7]));
    }
    precise float3 r = ((s8[0] + s8[1]) + (s8[2] + s8[3])) + ((s8[4] + s8[5]) + (s8[6] + s8[7]));
    return r;
}

// 0xfcc-0xfe0: a valid lane's squared distance from the mean.
float squared_distance(float3 p, float3 mean)
{
    precise float dy = p.y - mean.y;
    precise float dx = p.x - mean.x;
    precise float dz = p.z - mean.z;
    precise float d2 = mad(dz, dz, mad(dx, dx, dy * dy));
    return d2;
}

[numthreads(64, 1, 1)]
void main(uint3 group_id : SV_GroupID, uint t : SV_GroupIndex)
{
    // 0x1c-0x4c: the tile's word, the group's own in the list.
    uint tile = group_id.x + ud[1].w;
    uint word = tiles.Load(from(tile * 4u, TILES));
    if (word == 0xffffffffu) return;

    // 0x64-0x88: the tile's mask, zero.
    if (t < 4u) mask_words[t] = 0u;

    // 0x6c-0xd8: the pixel; the group ends when no pixel of the tile is inside the target (c0.x, c0.y).
    uint2 c0 = root[0].xy;
    uint x0 = (word << 3u) & 0x7fff8u, y0 = ((word >> 16u) & 0xffffu) << 3u;
    if (c0.y <= y0 || c0.x <= x0) return;
    uint px = (t & 7u) | x0, py = y0 + (t >> 3u);
    bool inside = !(c0.y <= py || c0.x <= px);

    float3 pos = float3(0.0f, 0.0f, 0.0f);
    uint4 part = uint4(0u, 0u, 0u, 0u);
    bool valid = false;
    if (inside) valid = pixel_position(px, py, pos, part);

    // Meeting 1: every lane's position, for the sums, the count, the first valid lane and the radius.
    lane_pos[t] = valid ? uint4(asuint(pos), 1u) : uint4(0u, 0u, 0u, 0u);
    lane_part[t] = part;
    GroupMemoryBarrierWithGroupSync();

    if (inside) {
        // 0xfb4, 0x1044: the valid lanes' count and the first of them.
        uint count = 0u, first = 64u;
        [loop] for (uint j = 0u; j < 64u; j++) {
            uint w = lane_pos[j].w;
            count += w;
            if (w != 0u && first == 64u) first = j;
        }
        // 0x108c-0x1098: the decals are tested when a lane is valid.
        if (count != 0u) {
            // 0xec4-0xfc8: the mean position.
            float3 sum = tree_sum();
            precise float rc = 1.0f / float(count & 0xffu);   // v_cvt_f32_ubyte0, v_rcp_iflag_f32
            precise float3 mean = sum * rc;
            // 0xfcc-0x1038, 0x1058: the radius, the largest distance of a valid lane from the mean.
            precise float far2 = asfloat(0xff800000u);
            [loop] for (uint k = 0u; k < 64u; k++) {
                uint4 r = lane_pos[k];
                if (r.w != 0u) far2 = max(far2, squared_distance(asfloat(r.xyz), mean));
            }
            precise float radius = sqrt(far2);
            // 0x1060-0x1068: the first valid lane's mask set, view and decal part.
            uint4 fp = lane_part[first];
            uint mask_set = fp.x, view = fp.y, decal_part = fp.z;

            // 0x10b8-0x1188: the view's record: the decal mask chosen by mask_set (448), the origin (128)
            // and extent (144) of the boxes' packed positions, the first decal of the mask (160).
            uint vr = view * 1472u;
            uint4 mask = views.Load4(from(vr + (mask_set << 4u) + 448u, VIEWS));
            float3 origin = asfloat(views.Load3(from(vr + 128u, VIEWS)));
            float3 extent = asfloat(views.Load3(from(vr + 144u, VIEWS)));
            uint first_decal = views.Load(from(vr + 160u, VIEWS));
            precise float3 cell = float3(asfloat(0x3a001002u) * extent.x,   // 1 / 2047
                                         asfloat(0x3a802008u) * extent.y,   // 1 / 1023
                                         asfloat(0x3a001002u) * extent.z);
            precise float3 rel = mean - origin;
            uint half_at = 0xc0u + 0x5cu * decal_part;

            // 0x1190-0x12cc: decals t and t + 64; a decal of the mask whose sphere (the half at
            // half_at times its scale, plus the tile's radius) holds its box's packed position sets
            // its bit.
            [loop] for (uint i = t;;) {
                uint m = (i >> 5u) == 3u ? mask.w : (i >> 5u) == 2u ? mask.z : (i >> 5u) == 1u ? mask.y : mask.x; // 0x1198-0x11dc
                uint bit = 1u << (i & 31u);
                if ((m & bit) != 0u) {
                    uint r = (first_decal + i) * 420u;
                    int bx = int(asfloat(decals.Load(from(r, DECALS))));
                    uint half_word = decals.Load(from(r + half_at, DECALS));
                    precise float scale = asfloat(decals.Load(from(r + 12u, DECALS)));
                    precise float reach = mad(f16tof32(half_word), scale, radius);  // v_fma_mix_f32
                    precise float reach2 = reach * reach;
                    uint box = boxes.Load(int3(bx, view, 0)).x;
                    precise float dy = mad(float((box >> 11u) & 0x3ffu) + 0.5f, -cell.y, rel.y);
                    precise float dx = mad(float(box >> 21u) + 0.5f, -cell.x, rel.x);
                    precise float dz = mad(float(box & 0x7ffu) + 0.5f, -cell.z, rel.z);
                    precise float d2 = mad(dz, dz, mad(dx, dx, dy * dy));
                    precise bool hit = d2 <= reach2;   // 0x1284 v_cmp_le_f32: false for NaN
                    if (hit) InterlockedOr(mask_words[i >> 5u], bit);
                }
                i += 64u;
                if (i > 127u) break;   // 0x12b4-0x12cc: i starts at t < 64, so two passes
            }
        }
    }

    // Meeting 2: the ORs of every lane before threads 0-3 read the words.
    GroupMemoryBarrierWithGroupSync();

    // 0x1300-0x1324: the tile's mask.
    if (inside && t < 4u) {
        masks.Store(from(tile * 16u + (t << 2u), MASKS), mask_words[t]);
    }
    // 0x1330-0x134c: a tile with no hit leaves the list (thread 0 is inside).
    if (t == 0u && (mask_words[0] | mask_words[1] | mask_words[2] | mask_words[3]) == 0u) {
        tiles.Store(from(tile * 4u, TILES), 0xffffffffu);
    }
}
