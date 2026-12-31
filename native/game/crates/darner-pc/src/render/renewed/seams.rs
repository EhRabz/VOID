//! The program that looks for the projected decals of a tile of one key, on the card and on WARP: made-up tiles in which one person's clothes, each piece
//! with vertices and indices of its own, meet; against the same work done here.
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::super::testgpu::{Gpu, committed};
use super::tiles::warp;

const HASH: u64 = 0x1f1f_bd86_759b_3da2;
/// Tiles across and down, and pixels: the last row and column of tiles are cut.
const TILES: [u32; 2] = [16, 12];
const SIZE: [u32; 2] = [TILES[0] * 8 - 3, TILES[1] * 8 - 5];
const PLACES: usize = (TILES[0] * TILES[1]) as usize;
const FIELDS: [u32; 2] = [0x0001_ff00, 0x00e0_0000];
const PIECES: usize = 6;
const BARE: usize = PIECES;
/// The key all pieces have: their list of decals, its set of masks and the part of a decal's record.
const LIST: usize = 2;
const SET: usize = 5;
const PART: usize = 1;
const FIRST_DECAL: usize = 3;
/// Where the pieces' views begin in the heap: the vertices of each, then the indices of each.
const HEAP: usize = 16;

struct Dice(u32);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n
    }

    fn part(&mut self) -> f32 {
        self.roll(1 << 20) as f32 / (1 << 20) as f32
    }
}

struct Scene {
    /// What each pixel shows (a piece or [`BARE`]), and where in the piece's one triangle.
    pixels: Vec<(usize, [u32; 2])>,
    corners: [[[f32; 3]; 3]; PIECES],
    /// Each decal's place in its box's grid, and how far it reaches.
    decals: Vec<([u32; 3], f32)>,
    mask: [u32; 4],
}

fn scene() -> Scene {
    let mut dice = Dice(0x2545_f491);
    let corners = std::array::from_fn(|piece| {
        let middle = [0.1 + 0.15 * piece as f32, 0.5, 0.5];
        std::array::from_fn(|_| middle.map(|m| m + dice.part() * 0.06 - 0.03))
    });
    let mut pixels = Vec::new();
    for tile in 0..PLACES {
        let [a, b, c, at] = [PIECES, PIECES, PIECES, 64].map(|n| dice.roll(n));
        for i in 0..64 {
            let piece = match tile % 8 {
                0 => a,
                // A seam: one piece above, another below.
                1 => if i < 32 { a } else { b },
                // One half of one piece, the other of two or three.
                2 => if i < 32 { a } else if i % 8 < 4 { b } else { c },
                3 => if i >= 32 { a } else if i % 8 < 3 { b } else { c },
                4 => if i == at { b } else { a },
                5 => if i < 32 { a } else { BARE },
                6 => dice.roll(PIECES + 1),
                _ => if i % 8 < 4 { a } else { b },
            };
            // (Close together, as the pixels of a tile are.)
            pixels.push((piece, [0.3, 0.3].map(|m| ((m + dice.part() * 0.02) * 16_777_216.0) as u32)));
        }
    }
    // Two of three pieces have decals on them.
    let decals = (0..128)
        .map(|i| {
            let m = [0.1 + 0.15 * (i % PIECES) as f32, 0.5, 0.5].map(|m| m + dice.part() * 0.1 - 0.05);
            ([(m[0] * 2047.0) as u32, (m[1] * 1023.0) as u32, (m[2] * 2047.0) as u32], 0.0625 * (1 + dice.roll(2)) as f32 * 0.25)
        })
        .collect();
    let mask = std::array::from_fn(|w| (0..32).filter(|b| (w * 32 + b) % 3 != 0).fold(0, |all, b| all | 1 << b));
    Scene { pixels, corners, decals, mask }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn squared(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum()
}

/// Each tile's mask (all nought: the tile leaves the list), and the bits too near the edge to ask for.
fn reckoned(s: &Scene) -> Vec<([u32; 4], [u32; 4])> {
    (0..PLACES as u32)
        .map(|tile| {
            let (x, y) = (tile % TILES[0], tile / TILES[0]);
            let there: Vec<[f32; 3]> = (0..64)
                .filter(|i| x * 8 + i % 8 < SIZE[0] && y * 8 + i / 8 < SIZE[1])
                .map(|i| s.pixels[(tile * 64 + i) as usize])
                .filter(|p| p.0 != BARE)
                .map(|(piece, [z, w])| {
                    let (b0, b1) = (z as f32 / 16_777_216.0, w as f32 / 16_777_216.0);
                    let [p0, p1, p2] = s.corners[piece];
                    std::array::from_fn(|i| p0[i] * b0 + p1[i] * b1 + p2[i] * (1.0 - b0 - b1))
                })
                .collect();
            let (mut mask, mut near) = ([0; 4], [0; 4]);
            if !there.is_empty() {
                let mean: [f32; 3] = std::array::from_fn(|i| there.iter().map(|p| p[i]).sum::<f32>() / there.len() as f32);
                let radius = there.iter().map(|&p| squared(sub(p, mean))).fold(0.0, f32::max).sqrt();
                for (i, (at, reach)) in s.decals.iter().enumerate() {
                    // The lanes outside the picture test none.
                    let lane = (i % 64) as u32;
                    if s.mask[i / 32] >> (i % 32) & 1 == 0 || x * 8 + lane % 8 >= SIZE[0] || y * 8 + lane / 8 >= SIZE[1] {
                        continue;
                    }
                    let middle = [(at[0] as f32 + 0.5) / 2047.0, (at[1] as f32 + 0.5) / 1023.0, (at[2] as f32 + 0.5) / 2047.0];
                    let over = squared(sub(mean, middle)).sqrt() - (reach + radius);
                    mask[i / 32] |= u32::from(over <= 0.0) << (i % 32);
                    near[i / 32] |= u32::from(over.abs() < 1e-4) << (i % 32);
                }
            }
            (mask, near)
        })
        .collect()
}

/// Runs `code`, each raw view beginning `early` words before what it is of: each tile's word of the list, and its mask.
fn run(gpu: &Gpu, code: &[u8], s: &Scene, early: usize) -> Vec<(u32, [u32; 4])> {
    let buffer = |words: &[u32]| {
        let b = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, words.len() as u64 * 4, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS);
        gpu.write_buffer(&b, 0, &words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>());
        b
    };
    // Which of the views begins how early: another number each.
    let ahead = |view: usize| (early + view) % 4 * usize::from(early != 0);
    let after = |view: usize, words: Vec<u32>| [vec![0; ahead(view)], words, vec![0; 8]].concat();
    let [mut decals, mut views, mut lists, mut instances, mut objects] = [vec![0u32; 105 * 132], vec![0; 368 * 3], vec![u32::MAX; 16], vec![0; 12 * 8], vec![0; 3 * 8]];
    for (i, (_, reach)) in s.decals.iter().enumerate() {
        let r = 105 * (FIRST_DECAL + i);
        decals[r] = (i as f32).to_bits();
        decals[r + 3] = (reach * 4.0).to_bits();
        decals[r + 48 + 23 * PART] = 0x3400; // a quarter
    }
    let view = 1;
    let r = 368 * view;
    for i in 0..3 {
        views[r + 36 + i] = 1f32.to_bits();
    }
    views[r + 40] = FIRST_DECAL as u32;
    views[r + 112 + 4 * SET..][..4].copy_from_slice(&s.mask);
    lists[LIST * 2] = view as u32;
    let mut shifts = vec![0u32; 64];
    let mut meshes = Vec::new();
    for piece in 0..PIECES {
        instances[piece * 12 + 8] = 0xabcd_0000 | LIST as u32;
        let [vertices, indices] = [HEAP + piece, HEAP + PIECES + piece];
        objects[piece * 3..][..3].copy_from_slice(&[0x8000_0000 | indices as u32, vertices as u32, (SET as u32) << 8 | (PART as u32) << 21 | 0x8000_0001]);
        // Another layout for each piece: how far one vertex is from the next, and where the first lies.
        let (step, first) = (3 + piece % 3, 32 + 4 * piece);
        let mut words = vec![0u32; first + step * 3];
        words[0] = 3 | (step as u32 * 4) << 3 | (first as u32 * 4) << 7;
        for (v, corner) in s.corners[piece].iter().enumerate() {
            words[first + step * v..][..3].copy_from_slice(&corner.map(f32::to_bits));
        }
        // One triangle: a header of seven words, the three corners' numbers, and the indices of two bytes each.
        let list = vec![1, 1, 0, 0, 0, 0, 0, 1 << 7 | 2 << 14, 1 << 16, 2];
        for (slot, words) in [(vertices, words), (indices, list)] {
            shifts[slot] = ahead(slot) as u32 * 4;
            meshes.push((slot, buffer(&after(slot, words))));
        }
    }
    let list = (0..PLACES as u32).map(|t| t / TILES[0] << 16 | t % TILES[0]).collect();
    let mut root = vec![0u32; 16384];
    root[..6].copy_from_slice(&[SIZE[0], SIZE[1], TILES[0], TILES[1], FIELDS[0], FIELDS[1]]);
    let read_only = [decals, views, lists, instances].into_iter().enumerate().map(|(i, w)| buffer(&after(i, w))).collect::<Vec<_>>();
    let written = [objects, list, vec![0; PLACES * 4]].into_iter().enumerate().map(|(i, w)| buffer(&after(4 + i, w))).collect::<Vec<_>>();
    let [shifts, root] = [shifts, root].map(|w| buffer(&w));
    let bits = [28, 26, 24, 22, 20, 18, 16].iter().enumerate().fold(0, |all, (i, bit)| all | (ahead(i) as u32 * 4) << bit);
    let user = [0u32, 0, 0, 0, 0, 0, 0, 0, bits, 0, 0, 0];

    let mut pixels = vec![0u32; (TILES[0] * 8 * TILES[1] * 8 * 4) as usize];
    for (i, &(piece, [z, w])) in s.pixels.iter().enumerate() {
        let (tile, i) = ((i / 64) as u32, (i % 64) as u32);
        let at = ((tile / TILES[0] * 8 + i / 8) * TILES[0] * 8 + tile % TILES[0] * 8 + i % 8) as usize * 4;
        if piece != BARE {
            pixels[at..at + 4].copy_from_slice(&[0, (piece as u32) << 16 | (piece as u32 + 1), z | 0x5500_0000, w | 0xaa00_0000]);
        }
    }
    let mut boxes = vec![0u32; 256 * 2];
    for (i, ([x, y, z], _)) in s.decals.iter().enumerate() {
        boxes[256 * view + i] = x << 21 | y << 11 | z;
    }
    // SAFETY: plain creations and a list that runs to its end before what it uses goes; the descriptions outlive the calls.
    unsafe {
        let picture = |format, size: [u32; 2], words: &[u32]| {
            let mut made: Option<ID3D12Resource> = None;
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: size[0].into(),
                Height: size[1],
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            let at_home = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
            gpu.device.CreateCommittedResource(&at_home, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made).unwrap();
            let made = made.unwrap();
            gpu.copy_rows(&made, &buffer(words), format, size, words.len() as u32 / size[1] * 4, true);
            made
        };
        let seen = picture(DXGI_FORMAT_R32G32B32A32_UINT, TILES.map(|t| t * 8), &pixels);
        let boxes = picture(DXGI_FORMAT_R32_UINT, [256, 2], &boxes);
        let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 64, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 };
        let heap: ID3D12DescriptorHeap = gpu.device.CreateDescriptorHeap(&desc).unwrap();
        let step = gpu.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let place = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: heap.GetCPUDescriptorHandleForHeapStart().ptr + i * step };
        let words = |b: &ID3D12Resource| (b.GetDesc().Width / 4) as u32;
        for (i, b) in read_only.iter().enumerate().chain(meshes.iter().map(|(slot, b)| (*slot, b))) {
            let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D12_BUFFER_SRV { NumElements: words(b), Flags: D3D12_BUFFER_SRV_FLAG_RAW, ..Default::default() } },
            };
            gpu.device.CreateShaderResourceView(b, Some(&desc), place(i));
        }
        gpu.device.CreateShaderResourceView(&boxes, None, place(4));
        gpu.device.CreateShaderResourceView(&seen, None, place(5));
        for (i, b) in written.iter().enumerate() {
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: DXGI_FORMAT_R32_TYPELESS,
                ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Buffer: D3D12_BUFFER_UAV { NumElements: words(b), Flags: D3D12_BUFFER_UAV_FLAG_RAW, ..Default::default() } },
            };
            gpu.device.CreateUnorderedAccessView(b, None, Some(&desc), place(6 + i));
        }

        let ranges = [(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 6, 0), (D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 3, 6)].map(|(kind, count, at)| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: count,
            BaseShaderRegister: 0,
            RegisterSpace: 2,
            OffsetInDescriptorsFromTableStart: at,
        });
        let view = |kind, register, space| D3D12_ROOT_PARAMETER {
            ParameterType: kind,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: register, RegisterSpace: space } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        };
        let parameters = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: user.len() as u32 } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            view(D3D12_ROOT_PARAMETER_TYPE_CBV, 128, 1),
            view(D3D12_ROOT_PARAMETER_TYPE_SRV, 253, 1),
            // (The translation binds it and reads nothing there.)
            view(D3D12_ROOT_PARAMETER_TYPE_SRV, 255, 1),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: parameters.len() as u32,
            pParameters: parameters.as_ptr(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
            ..Default::default()
        };
        let mut blob = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).unwrap();
        let blob = blob.unwrap();
        let signature: ID3D12RootSignature =
            gpu.device.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())).unwrap();
        let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(signature.clone())),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        };
        let pipeline: ID3D12PipelineState = gpu.device.CreateComputePipelineState(&desc).unwrap();
        ManuallyDrop::drop(&mut desc.pRootSignature);
        gpu.run(|l| {
            l.SetDescriptorHeaps(&[Some(heap.clone())]);
            l.SetComputeRootSignature(&signature);
            l.SetPipelineState(&pipeline);
            l.SetComputeRoot32BitConstants(0, user.len() as u32, user.as_ptr().cast(), 0);
            l.SetComputeRootConstantBufferView(1, root.GetGPUVirtualAddress());
            l.SetComputeRootShaderResourceView(2, shifts.GetGPUVirtualAddress());
            l.SetComputeRootShaderResourceView(3, shifts.GetGPUVirtualAddress());
            l.SetComputeRootDescriptorTable(4, heap.GetGPUDescriptorHandleForHeapStart());
            l.Dispatch(PLACES as u32, 1, 1);
        });
    }
    let read = |b: &ID3D12Resource, at: usize, n: usize| gpu.read_buffer(b, at as u64 * 4, n as u64 * 4).as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect::<Vec<_>>();
    let (list, masks) = (read(&written[1], ahead(5), PLACES), read(&written[2], ahead(6), PLACES * 4));
    list.into_iter().zip(masks.as_chunks::<4>().0.iter().copied()).collect()
}

/// The tiles in which `got` is not what it should be, and those of them that were taken out of the list though they have decals.
fn wrong(want: &[([u32; 4], [u32; 4])], got: &[(u32, [u32; 4])]) -> [Vec<usize>; 2] {
    let lost = |i: usize| got[i].0 == u32::MAX && (0..4).any(|w| want[i].0[w] & !want[i].1[w] != 0);
    let other = |i: usize| (0..4).any(|w| (want[i].0[w] ^ got[i].1[w]) & !want[i].1[w] != 0) || (got[i].0 == u32::MAX) != (got[i].1 == [0; 4]);
    [(0..PLACES).filter(|&i| lost(i) || other(i)).collect(), (0..PLACES).filter(|&i| lost(i)).collect()]
}

#[test]
fn a_tile_with_a_seam_keeps_the_decals_of_every_piece() {
    let s = scene();
    let want = reckoned(&s);
    assert!(want.iter().filter(|w| w.0 != [0; 4]).count() > PLACES / 2);
    let code = super::RENEWED.iter().find(|r| r.0 == HASH).unwrap().1;
    for gpu in Gpu::get().into_iter().chain([warp()]) {
        for early in 0..4 {
            assert_eq!(wrong(&want, &run(&gpu, code, &s, early)), [vec![], vec![]], "{early}");
        }
    }
}

/// `HUSTLER_SEAMS_CODE`: another program for the same work, to see what it does with the same tiles. `HUSTLER_SEAMS_WARP=1`: not on the card.
#[test]
#[ignore = "needs a program to look at"]
fn what_another_program_makes_of_them() {
    let s = scene();
    let want = reckoned(&s);
    let code = std::fs::read(std::env::var("HUSTLER_SEAMS_CODE").unwrap()).unwrap();
    let gpu = if std::env::var("HUSTLER_SEAMS_WARP").is_ok() { warp() } else { Gpu::get().unwrap() };
    let [other, lost] = wrong(&want, &run(&gpu, &code, &s, 0));
    println!("tiles: {PLACES}, with decals: {}; wrong: {}, their decals lost: {}", want.iter().filter(|w| w.0 != [0; 4]).count(), other.len(), lost.len());
    for kind in 0..8 {
        println!("kind {kind}: wrong {}", other.iter().filter(|&&t| t % 8 == kind).count());
    }
}
