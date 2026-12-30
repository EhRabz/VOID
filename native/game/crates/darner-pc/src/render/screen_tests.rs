//! What the window shows, read back from its buffers, for a window nobody sees.
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_EX_STYLE, WS_POPUP};
use windows::core::w;

use super::super::testgpu::{Gpu, committed};
use super::*;

/// Keeps what the window shows of every frame.
#[derive(Clone, Default)]
struct Every(Arc<Mutex<Vec<Shot>>>);

impl Shots for Every {
    fn wants(&self, _: u64) -> bool {
        true
    }
    fn take(&self, _: u64, shot: Shot) {
        lock(&self.0).push(shot);
    }
}

struct Never;

impl Shots for Never {
    fn wants(&self, _: u64) -> bool {
        false
    }
    fn take(&self, _: u64, _: Shot) {
        unreachable!()
    }
}

fn hidden([width, height]: [u32; 2]) -> Option<usize> {
    // SAFETY: a plain creation, with a class of the system's.
    unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, width as i32, height as i32, None, None, None, None) }
        .ok()
        .map(|w| w.0 as usize)
}

/// A texture of the engine's object `object` with these texels of four bytes.
fn texture(gpu: &Gpu, all: &Textures, object: usize, [width, height]: [u32; 2], format: u32, texel: impl Fn(u32, u32) -> u32) -> Arc<Tex> {
    let tex = all.of(object, &[3, 0, 0, 0, width, 0, height, 1 | 1 << 16, format, 1, 0, 0, 5, 0]).unwrap();
    fill(gpu, &tex.resource, [width, height], format, texel);
    tex
}

fn fill(gpu: &Gpu, into: &ID3D12Resource, [width, height]: [u32; 2], format: u32, texel: impl Fn(u32, u32) -> u32) {
    let pitch = (4 * width).next_multiple_of(256);
    let from = committed(&gpu.device, D3D12_HEAP_TYPE_UPLOAD, u64::from(pitch * height), D3D12_RESOURCE_FLAG_NONE);
    let place = |r: &ID3D12Resource, kind, what| D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: a borrowed pointer nobody releases.
        pResource: unsafe { std::mem::transmute_copy(r) },
        Type: kind,
        Anonymous: what,
    };
    // SAFETY: rows inside the buffer, a copy of all of them, run before the buffer goes.
    unsafe {
        let mut p = std::ptr::null_mut();
        from.Map(0, None, Some(&mut p)).unwrap();
        for y in 0..height {
            for x in 0..width {
                p.cast::<u8>().add((pitch * y + 4 * x) as usize).cast::<u32>().write(texel(x, y));
            }
        }
        let rows = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT(format as i32), Width: width, Height: height, Depth: 1, RowPitch: pitch },
        };
        let to = place(into, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 });
        let of = place(&from, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: rows });
        gpu.run(|l| l.CopyTextureRegion(&to, 0, 0, 0, &of, None));
    }
}

/// Panels over pictures of 16 x 8, new ones with every fourth picture; none over others. (Pixels are drawn four at a time: the first one's edges go
/// through such fours.)
fn panels(size: [u32; 2]) -> Vec<Arc<Pane>> {
    static ASKED: Mutex<(u32, Vec<Arc<Pane>>)> = Mutex::new((0, Vec::new()));
    if size != [16, 8] {
        return Vec::new();
    }
    let (n, now) = &mut *lock(&ASKED);
    if n.is_multiple_of(4) {
        *now = vec![Arc::new(panel([3, 1], [5, 3], *n)), Arc::new(panel([12, 6], [8, 8], *n))];
    }
    *n += 1;
    // (The first two pictures have none.)
    if *n > 2 { now.clone() } else { Vec::new() }
}

/// A panel whose texels cover nothing, half, all.
fn panel(at: [u32; 2], size: [u32; 2], n: u32) -> Pane {
    let texels = (0..size[0] * size[1]).map(|i| [0, 0x8020_4060, 0xff00_0000 | (n & 63) << 18 | i][i as usize % 3]).collect();
    Pane { at, size, texels }
}

fn plane(object: &usize, colours: u32) -> Plane {
    Plane { token: 0, count: 1, resources: object, part: [0; 2], colours, rest: [0; 7] }
}

fn at(s: &Shot, x: u32, y: u32) -> u32 {
    let i = s.pitch * y as usize + 4 * x as usize;
    u32::from_le_bytes(s.rows[i..i + 4].try_into().unwrap())
}

/// Colours eight bits each, red first.
fn eight(c: u32) -> [i32; 3] {
    [c & 255, c >> 8 & 255, c >> 16 & 255].map(|c| c as i32)
}

fn ten(c: u32) -> [i32; 3] {
    [c & 1023, c >> 10 & 1023, c >> 20 & 1023].map(|c| c as i32)
}

fn near(a: [i32; 3], b: [i32; 3], by: i32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

#[test]
fn the_window_shows_the_picture_and_the_interface_over_it() {
    let Some(gpu) = Gpu::get() else { return };
    let textures = Arc::new(Textures::new(&gpu.device).unwrap());
    let every = Every::default();
    let screen = Screen::new(&gpu.device, gpu.queue.clone(), textures.clone(), Box::new(every.clone()), hidden, panels).unwrap();
    // (The present draws on the queue itself: what fills the textures has to be there first, as the engine's lists are.)
    let (scene, over, large, unknown) = (0x100usize, 0x200usize, 0x300usize, 0x400usize);
    let picture = |x: u32, y: u32| 0xff00_0000 | x * 15 | y * 30 << 8 | (x ^ y) * 9 << 16;
    // Nothing, half of a colour, all of one.
    let interface = |x: u32, _: u32| [0, 0x8000_4020, 0xff30_60c0, 0][x as usize % 4];
    let _held = [
        texture(&gpu, &textures, scene, [16, 8], 28, picture),
        texture(&gpu, &textures, over, [16, 8], 29, interface),
        texture(&gpu, &textures, large, [32, 24], 24, |x, y| 3 << 30 | x * 33 | y * 40 << 10 | 1023 << 20),
    ];
    // SAFETY: pictures of the test's, there for the calls.
    let show = |planes: &[Plane]| unsafe { screen.show(planes.len() as u32, planes.as_ptr()) };
    show(&[plane(&scene, 0), plane(&over, 0)]);
    show(&[plane(&scene, 0)]);
    show(&[plane(&large, 0)]);
    show(&[plane(&unknown, 0)]);
    show(&[]);
    let shots = lock(&every.0);
    let kinds: Vec<_> = shots.iter().map(|s| (s.size, s.format, s.white)).collect();
    let (eights, tens) = (DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM);
    assert_eq!(kinds, [([16, 8], eights, 0.0), ([16, 8], eights, 0.0), ([32, 24], tens, 0.0)], "{}", screen.line());
    for (x, y) in (0..16).flat_map(|x| (0..8).map(move |y| (x, y))) {
        let (under, i) = (eight(picture(x, y)), interface(x, y));
        let left = 1.0 - f64::from(i >> 24) / 255.0;
        let mut want = under;
        want.iter_mut().zip(eight(i)).for_each(|(u, i)| *u = (f64::from(*u) * left).round() as i32 + i);
        assert!(near(eight(at(&shots[0], x, y)), want, 1), "{x} {y}: {:x?} for {want:x?}", at(&shots[0], x, y));
        assert_eq!(at(&shots[1], x, y), picture(x, y), "{x} {y}");
    }
    assert_eq!(ten(at(&shots[2], 31, 23)), [31 * 33, 23 * 40, 1023]);
    // As a picture of eight bits a colour.
    let rows = plain(&shots[2]).unwrap();
    let i = shots[2].pitch * 23 + 4 * 31;
    assert_eq!(rows[i..i + 4], [255, (23.0 * 40.0 / 1023.0 * 255.0f64).round() as u8, 255, 255]);
    drop(shots);
    // Panels of ours lie over both, texel for texel, each picture with its own; what goes beyond the picture is not seen.
    for _ in 0..12 {
        show(&[plane(&scene, 0), plane(&over, 0)]);
    }
    let shots = lock(&every.0);
    for (i, shot) in shots.iter().enumerate().skip(3) {
        // (That many pictures of this size came before: two, and those of this loop.)
        let n = (i as u32 - 1) / 4 * 4;
        for (x, y) in (0..16).flat_map(|x| (0..8).map(move |y| (x, y))) {
            let mut want = eight(at(&shots[0], x, y));
            for (from, size) in [([3, 1], [5, 3]), ([12, 6], [8, 8])] {
                let Some([px, py]) = x.checked_sub(from[0]).zip(y.checked_sub(from[1])).map(|(x, y)| [x, y]).filter(|p| p[0] < size[0] && p[1] < size[1]) else { continue };
                let t = panel(from, size, n).texels[(py * size[0] + px) as usize];
                let left = 1.0 - f64::from(t >> 24) / 255.0;
                let over = [t >> 16 & 255, t >> 8 & 255, t & 255].map(|c| c as i32);
                want.iter_mut().zip(over).for_each(|(w, o)| *w = (f64::from(*w) * left).round() as i32 + o);
            }
            assert!(near(eight(at(shot, x, y)), want, 1), "picture {i}, {x} {y}: {:x} for {want:x?}", at(shot, x, y));
        }
    }
    let sheets = lock(&screen.0).sheets.len();
    assert!(sheets <= 2 * IN_THE_AIR, "{sheets} sheets");
    let line = screen.line();
    assert!(line.contains("15 frames shown, 13 with something laid over") && line.contains("16x8 of format 28"), "{line}");
    assert!(line.contains("nothing was drawn into its picture\": 1"), "{line}");
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

#[test]
fn presents_go_round_with_few_lists_and_let_go_of_what_they_showed() {
    let Some(gpu) = Gpu::get() else { return };
    let textures = Arc::new(Textures::new(&gpu.device).unwrap());
    let screen = Screen::new(&gpu.device, gpu.queue.clone(), textures.clone(), Box::new(Never), hidden, |_| Vec::new()).unwrap();
    let (first, second) = (0x100usize, 0x200usize);
    let one = texture(&gpu, &textures, first, [64, 32], 28, |x, y| x * y);
    let two = texture(&gpu, &textures, second, [64, 32], 28, |x, _| x);
    let before = (Arc::strong_count(&one), Arc::strong_count(&two));
    // SAFETY: as above.
    let show = |object: &usize| unsafe { screen.show(1, &raw const *Box::leak(Box::new(plane(object, 0)))) };
    show(&first);
    assert_eq!(Arc::strong_count(&one), before.0 + 1, "the list still reads it, as far as anybody knows");
    for _ in 0..4 * IN_THE_AIR {
        show(&second);
    }
    let s = &mut *lock(&screen.0);
    assert!(s.air.all.len() <= IN_THE_AIR && s.shown == 4 * IN_THE_AIR as u64 + 1, "{} lists, {:?}", s.air.all.len(), s.whys);
    s.air.settle(&s.queue).unwrap();
    assert!(Arc::strong_count(&two) <= before.1 + IN_THE_AIR);
    assert_eq!(Arc::strong_count(&one), before.0, "its list ran, and was used again");
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// The present's draw into a target of the test's own, which is read back.
fn drawn(gpu: &Gpu, pass: &mut Pass, size: [u32; 2], format: DXGI_FORMAT, white: f32, under: &Tex, bright: bool, over: Option<&Tex>) -> Shot {
    drawn_on(gpu, pass, Canvas::of(size, None), format, white, under, bright, over)
}

#[allow(clippy::too_many_arguments)]
fn drawn_on(gpu: &Gpu, pass: &mut Pass, canvas: Canvas, format: DXGI_FORMAT, white: f32, under: &Tex, bright: bool, over: Option<&Tex>) -> Shot {
    let size = canvas.size;
    // SAFETY: a target of the test's with its view; lists run before anything goes.
    unsafe {
        let desc = D3D12_RESOURCE_DESC1 {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: size[0].into(),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let device: ID3D12Device10 = gpu.device.cast().unwrap();
        let mut target: Option<ID3D12Resource> = None;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        device
            .CreateCommittedResource3(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_BARRIER_LAYOUT_RENDER_TARGET, None, None, None, &mut target)
            .unwrap();
        let target = target.unwrap();
        let views = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() };
        let views: ID3D12DescriptorHeap = gpu.device.CreateDescriptorHeap(&views).unwrap();
        let view = views.GetCPUDescriptorHandleForHeapStart();
        gpu.device.CreateRenderTargetView(&target, None, view);
        let mut read = None;
        let laid = Laid {
            under: Part { texture: &under.resource, format: DXGI_FORMAT(under.format as i32), bright },
            over: over.map(|o| Part { texture: &o.resource, format: DXGI_FORMAT(o.format as i32), bright: false }),
            white,
        };
        gpu.run(|l| {
            pass.draw(&gpu.device, l, 0, view, canvas, [under.title.width as u32, under.title.height], format, &laid).unwrap();
            barrier(l, &target, Use::Target, Use::CopiedFrom);
            read = Some(read_back(&gpu.device, l, &target).unwrap());
        });
        let (bytes, rows) = read.unwrap();
        Shot { size, format, pitch: rows.RowPitch as usize, rows: mapped(&bytes).unwrap(), white }
    }
}

const PLAIN: Wanted = Wanted { exposure: 0.0, lift: 0.0, scale: 1.0, at_edge: false, radar: true };

/// The radar's corner gets smaller, larger or goes to the edge; the rest of the interface stays where it is.
#[test]
fn the_radar_has_a_size_and_a_place_of_its_own() {
    let Some(gpu) = Gpu::get() else { return };
    const PLANE: [u32; 2] = [64, 36];
    const RADAR: u32 = 0xff20_c040;
    const REST: u32 = 0xff80_1010;
    let textures = Textures::new(&gpu.device).unwrap();
    // The radar fills x 2..10, y 29..34; something else is in the upper right corner.
    let interface = |x: u32, y: u32| match (x, y) {
        (2..10, 29..34) => RADAR,
        (56.., ..8) => REST,
        _ => 0,
    };
    let under = texture(&gpu, &textures, 0x100, PLANE, 28, |_, _| 0xff00_0000);
    let wide = texture(&gpu, &textures, 0x300, [64, 24], 28, |_, _| 0xff00_0000);
    let over = texture(&gpu, &textures, 0x200, PLANE, 28, interface);
    let mut pass = Pass::new(&gpu.device).unwrap();
    let mut look = |under: &Tex, size: [u32; 2], wanted: fn() -> Wanted| {
        pass.wanted = wanted;
        drawn(&gpu, &mut pass, size, DXGI_FORMAT_R8G8B8A8_UNORM, 0.0, under, false, Some(&over))
    };
    let count = |s: &Shot, c: u32| (0..s.size[0]).flat_map(|x| (0..s.size[1]).map(move |y| (x, y))).filter(|&(x, y)| at(s, x, y) == c).count();
    let shot = look(&under, PLANE, || PLAIN);
    assert_eq!((count(&shot, RADAR), count(&shot, REST)), (40, 64));
    // Half as large, from the lower left corner: x 1..5, y 32.5..35.
    let shot = look(&under, PLANE, || Wanted { scale: 0.5, ..PLAIN });
    assert_eq!((at(&shot, 2, 34), at(&shot, 6, 33), at(&shot, 3, 30)), (RADAR, 0xff00_0000, 0xff00_0000));
    assert_eq!(count(&shot, REST), 64);
    // Half as large again: x 3..15, y 25.5..33.
    let shot = look(&under, PLANE, || Wanted { scale: 1.5, ..PLAIN });
    assert_eq!((at(&shot, 13, 27), at(&shot, 13, 31), at(&shot, 1, 30), count(&shot, REST)), (RADAR, RADAR, 0xff00_0000, 64));
    // No radar: a menu may have something there.
    let shot = look(&under, PLANE, || Wanted { scale: 1.5, radar: false, ..PLAIN });
    assert_eq!(count(&shot, RADAR), 40);
    // On a wider picture the interface keeps its shape in the middle, and the radar goes to the edge if it is to.
    let shot = look(&wide, [64, 24], || PLAIN);
    assert_eq!((at(&shot, 14, 21), at(&shot, 4, 21), at(&shot, 50, 2), at(&shot, 60, 2)), (RADAR, 0xff00_0000, REST, 0xff00_0000));
    let shot = look(&wide, [64, 24], || Wanted { at_edge: true, ..PLAIN });
    assert_eq!((at(&shot, 14, 21), at(&shot, 4, 21), at(&shot, 50, 2)), (0xff00_0000, RADAR, REST));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// A window of another shape has black beside the picture, which stays as it is, and the interface lies on it as before.
#[test]
fn a_canvas_has_black_around_the_picture() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [16, 8];
    let textures = Textures::new(&gpu.device).unwrap();
    let picture = |x: u32, y: u32| 0xff00_0040 | x * 15 << 8 | y * 30 << 16;
    let under = texture(&gpu, &textures, 0x100, SIZE, 28, picture);
    let over = texture(&gpu, &textures, 0x200, SIZE, 28, |x, _| if x == 3 { 0xff30_60c0 } else { 0 });
    let mut pass = Pass::new(&gpu.device).unwrap();
    pass.wanted = || PLAIN;
    let canvas = Canvas { size: [24, 12], at: [4, 2], picture: SIZE };
    let shot = drawn_on(&gpu, &mut pass, canvas, DXGI_FORMAT_R8G8B8A8_UNORM, 0.0, &under, false, Some(&over));
    for (x, y) in (0..24).flat_map(|x| (0..12).map(move |y| (x, y))) {
        let want = match (x, y) {
            (7, 2..10) => 0xff30_60c0,
            (4..20, 2..10) => picture(x - 4, y - 2),
            _ => 0xff00_0000,
        };
        assert_eq!(at(&shot, x, y), want, "{x} {y}");
    }
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// A larger picture than the window is for: a pixel is the mean of what is under it, as light.
#[test]
fn a_larger_picture_is_brought_to_the_window_as_light() {
    let Some(gpu) = Gpu::get() else { return };
    let textures = Textures::new(&gpu.device).unwrap();
    // Black and white in turn; the last columns are one colour.
    let under = texture(&gpu, &textures, 0x100, [24, 12], 28, |x, y| if x >= 18 { 0xff40_8020 } else { [0xff00_0000, 0xffff_ffff][(x + y) as usize % 2] });
    let mut pass = Pass::new(&gpu.device).unwrap();
    pass.wanted = || PLAIN;
    let mut look = |size| drawn(&gpu, &mut pass, size, DXGI_FORMAT_R8G8B8A8_UNORM, 0.0, &under, false, None);
    // Half of the light is 186 of 255, not 128.
    let half = look([12, 6]);
    assert!(near(eight(at(&half, 3, 3)), [186; 3], 1) && at(&half, 11, 5) == 0xff40_8020, "{:x}", at(&half, 3, 3));
    // One and a half: the corner has all of one texel, half of two and a quarter of one.
    let part = look([16, 8]);
    let light = |of: f64| (of.powf(1.0 / 2.2) * 255.0).round() as i32;
    assert!(near(eight(at(&part, 0, 0)), [light(1.0 / 2.25); 3], 1) && at(&part, 15, 7) == 0xff40_8020, "{:x}", at(&part, 0, 0));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// The picture gets brighter as light does, on either kind of screen, and what lies over it stays as it is.
#[test]
fn the_picture_is_brighter_under_the_interface() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [16, 4];
    let textures = Textures::new(&gpu.device).unwrap();
    let grey = |x: u32, _: u32| 0xff00_0000 | (x * 16) * 0x01_0101;
    let under = texture(&gpu, &textures, 0x100, SIZE, 28, grey);
    let over = texture(&gpu, &textures, 0x200, SIZE, 28, |_, y| if y == 0 { 0xff30_60c0 } else { 0 });
    let mut pass = Pass::new(&gpu.device).unwrap();
    pass.wanted = || Wanted { exposure: 1.0, ..PLAIN };
    let shot = drawn(&gpu, &mut pass, SIZE, DXGI_FORMAT_R8G8B8A8_UNORM, 0.0, &under, false, Some(&over));
    for x in 0..16 {
        let want = ((f64::from(x * 16) / 255.0).powf(2.2) * 2.0).min(1.0).powf(1.0 / 2.2) * 255.0;
        assert!(near(eight(at(&shot, x, 2)), [want.round() as i32; 3], 1), "{x}: {:x} for {want}", at(&shot, x, 2));
        assert_eq!(at(&shot, x, 0), 0xff30_60c0, "the interface");
    }
    // White of 100 nits is one of 200.
    let ten_bits = DXGI_FORMAT_R10G10B10A2_UNORM;
    let shot = drawn(&gpu, &mut pass, SIZE, ten_bits, 100.0, &over, false, None);
    let mut twice = Pass::new(&gpu.device).unwrap();
    twice.wanted = || PLAIN;
    let want = drawn(&gpu, &mut twice, SIZE, ten_bits, 200.0, &over, false, None);
    assert!(near(ten(at(&shot, 3, 0)), ten(at(&want, 3, 0)), 1), "{:?} for {:?}", ten(at(&shot, 3, 0)), ten(at(&want, 3, 0)));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// Dark parts get lighter and bright ones do not, nor does the interface, nor anything on a screen in HDR.
#[test]
fn dark_parts_of_the_picture_are_lifted() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [16, 4];
    let textures = Textures::new(&gpu.device).unwrap();
    let under = texture(&gpu, &textures, 0x100, SIZE, 28, |x: u32, _: u32| 0xff00_0000 | (x * 16) * 0x01_0101);
    let over = texture(&gpu, &textures, 0x200, SIZE, 28, |_, y| if y == 0 { 0xff00_0000 } else { 0 });
    let mut pass = Pass::new(&gpu.device).unwrap();
    pass.wanted = || Wanted { lift: 0.3, ..PLAIN };
    let shot = drawn(&gpu, &mut pass, SIZE, DXGI_FORMAT_R8G8B8A8_UNORM, 0.0, &under, false, Some(&over));
    for x in 0..16 {
        let had = f64::from(x * 16) / 255.0;
        let want = (had + 0.3 * (1.0 - 2.0 * had).max(0.0).powi(2)) * 255.0;
        assert!(near(eight(at(&shot, x, 2)), [want.round() as i32; 3], 1), "{x}: {:x} for {want}", at(&shot, x, 2));
        assert_eq!(at(&shot, x, 0), 0xff00_0000, "the interface");
    }
    let mut plain = Pass::new(&gpu.device).unwrap();
    plain.wanted = || PLAIN;
    let ten_bits = DXGI_FORMAT_R10G10B10A2_UNORM;
    let [bright, want] = [&mut pass, &mut plain].map(|p| drawn(&gpu, p, SIZE, ten_bits, 100.0, &under, false, None));
    assert_eq!(bright.rows, want.rows);
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// On a screen in HDR: the engine's picture is made for it, the interface is not.
#[test]
fn an_interface_for_an_ordinary_screen_is_brought_to_a_bright_one() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [16, 4];
    const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R10G10B10A2_UNORM;
    let textures = Textures::new(&gpu.device).unwrap();
    let scene = |x: u32, y: u32| 3 << 30 | x * 60 | y * 200 << 10 | 700 << 20;
    // White, grey, colours; one that covers half of what is under it, one that is not there.
    let colours = [0xffff_ffffu32, 0xff80_8080, 0xff10_90e0, 0xffff_0000, 0x8040_2010, 0];
    let under = texture(&gpu, &textures, 0x100, SIZE, 24, scene);
    let over = texture(&gpu, &textures, 0x200, SIZE, 28, |x, _| *colours.get(x as usize).unwrap_or(&0));
    let mut pass = Pass::new(&gpu.device).unwrap();
    // SAFETY: a target of the test's with its view; lists run before anything goes.
    let mut drawn = |white: f32, under: &Tex, bright: bool, over: Option<&Tex>| unsafe {
        let desc = D3D12_RESOURCE_DESC1 {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: SIZE[0].into(),
            Height: SIZE[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        };
        let device: ID3D12Device10 = gpu.device.cast().unwrap();
        let mut target: Option<ID3D12Resource> = None;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        device
            .CreateCommittedResource3(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_BARRIER_LAYOUT_RENDER_TARGET, None, None, None, &mut target)
            .unwrap();
        let target = target.unwrap();
        let views = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default() };
        let views: ID3D12DescriptorHeap = gpu.device.CreateDescriptorHeap(&views).unwrap();
        let view = views.GetCPUDescriptorHandleForHeapStart();
        gpu.device.CreateRenderTargetView(&target, None, view);
        let mut read = None;
        gpu.run(|l| {
            let part = |t: &'static ID3D12Resource, format: u32, bright| Part { texture: t, format: DXGI_FORMAT(format as i32), bright };
            // (They outlive the call.)
            let lent = |t: &Tex| std::mem::transmute::<&ID3D12Resource, &'static ID3D12Resource>(&t.resource);
            let laid = Laid { under: part(lent(under), under.format, bright), over: over.map(|o| part(lent(o), o.format, false)), white };
            pass.draw(&gpu.device, l, 0, view, Canvas::of(SIZE, None), SIZE, FORMAT, &laid).unwrap();
            barrier(l, &target, Use::Target, Use::CopiedFrom);
            read = Some(read_back(&gpu.device, l, &target).unwrap());
        });
        let (bytes, rows) = read.unwrap();
        Shot { size: SIZE, format: FORMAT, pitch: rows.RowPitch as usize, rows: mapped(&bytes).unwrap(), white }
    };
    // 100 nits are 0.50808 of the scale, in every colour.
    let shot = drawn(100.0, &under, true, Some(&over));
    assert_eq!(ten(at(&shot, 0, 0)), [520; 3], "white");
    // Seen as an ordinary screen shows it, the interface has its own colours again, and the picture is as it was where nothing covers it.
    let seen = plain(&shot).unwrap();
    for (x, c) in colours.iter().enumerate().take(4) {
        let there = u32::from_le_bytes(seen[4 * x..4 * x + 4].try_into().unwrap());
        assert!(near(eight(there), eight(*c), 2), "{x}: {there:x} for {c:x}");
    }
    for y in 0..4 {
        assert_eq!(at(&shot, 5, y) & 0x3fff_ffff, scene(5, y) & 0x3fff_ffff);
        assert_eq!(at(&shot, 15, y) & 0x3fff_ffff, scene(15, y) & 0x3fff_ffff);
    }
    // Half a colour over half of what is under it: what it would be alone, as much of it as covers.
    let nits = |c: f64| {
        let p = (c / 10000.0).powf(0.1593017578125);
        ((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p)).powf(78.84375)
    };
    let covers = 128.0 / 255.0;
    let l = [0x10, 0x20, 0x40].map(|c| (f64::from(c) / 128.0).powf(2.2));
    let wide = [[0.6274039, 0.3292830, 0.0433131], [0.0690973, 0.9195404, 0.0113623], [0.0163914, 0.0880133, 0.8955953]]
        .map(|m| m.iter().zip(l).map(|(m, l)| m * l).sum::<f64>());
    let under_it = ten(scene(4, 2));
    let want: [i32; 3] =
        std::array::from_fn(|i| (nits(wide[i] * 100.0) * covers * 1023.0 + f64::from(under_it[i]) * (1.0 - covers)).round() as i32);
    assert!(near(ten(at(&shot, 4, 2)), want, 2), "{:?} for {want:?}", ten(at(&shot, 4, 2)));
    // A picture that is not made for such a screen (its menus while it starts) is brought there as well.
    let shot = drawn(100.0, &over, false, None);
    assert_eq!(ten(at(&shot, 0, 0)), [520; 3]);
    // And on an ordinary screen nothing is done to anything.
    let shot = drawn(0.0, &under, false, None);
    assert_eq!(at(&shot, 7, 3), scene(7, 3));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// A generator makes pictures between ours and the window shows them all, in turn. Only with `HUSTLER_DLSSG=1` (the driver's own library, which stays
/// for the whole process), on a card that has it; `HUSTLER_DLSSG=neural`: of what neural rendering makes of ours; `HUSTLER_DLSSG=fsr` (AMD's library,
/// from `DARNER_FSR_PATH`) and `HUSTLER_DLSSG=own`: on any card.
#[test]
fn dlss_makes_pictures_between_those_of_a_window() {
    use super::super::{dlss, generate, neural, nvidia_files};
    let how = std::env::var("HUSTLER_DLSSG").unwrap_or_default();
    let neural_too = how == "neural";
    if !["1", "neural", "fsr", "own"].contains(&how.as_str()) {
        return;
    }
    const SIZE: [u32; 2] = [1280, 720];
    let gpu = Gpu::get().unwrap();
    match how.as_str() {
        "own" => generate::ask_generator(Some(3)),
        "fsr" => {
            super::super::fsr::install(&gpu.device);
            generate::ask_generator(Some(2));
        }
        _ => println!("{:?}", dlss::prepare(&gpu.device, &nvidia_files::folders())),
    }
    neural::ask(neural_too);
    generate::ask(std::env::var("HUSTLER_DLSSG_EACH").ok().and_then(|n| n.parse().ok()).unwrap_or(1));
    let each = generate::wanted().unwrap();
    assert!(each > 0);
    let textures = Arc::new(Textures::new(&gpu.device).unwrap());
    let screen = Screen::new(&gpu.device, gpu.queue.clone(), textures.clone(), Box::new(Never), hidden, |_| Vec::new()).unwrap();
    let make = |object: usize, format, flags| textures.of(object, &[3, 0, 0, 0, SIZE[0], 0, SIZE[1], 1 | 1 << 16, format, 1, 0, 0, flags, 0]).unwrap();
    let (scene, over) = (0x100usize, 0x200usize);
    let _held = [make(scene, 24, 5), make(over, 28, 5)];
    let (depth, vectors) = (make(0x300, 40, 2), make(0x400, 34, 5));
    let show = |planes: &[Plane]| unsafe { screen.show(planes.len() as u32, planes.as_ptr()) };
    let planes = [plane(&scene, 0), plane(&over, 0)];
    for n in 0..40u64 {
        // (Ten in the middle are a menu's.)
        if !(20..30).contains(&n) {
            let mut inputs = None;
            gpu.run(|l| inputs = generate::copied(l, &depth, &vectors, generate::tests::SAID_LARGE));
            let mut inputs = inputs.unwrap_or_else(|| panic!("{:?}", generate::wanted()));
            inputs.view = Some(generate::tests::view_at(n as f32 * 0.1));
            if neural_too {
                let mut same = None;
                gpu.run(|l| same = neural::copied(l, &depth, &vectors, generate::tests::SAID_LARGE, Some(&inputs.copies)));
                neural::recorded(1 << 40 | n, same.unwrap());
                neural::ran(1 << 40 | n);
            }
            generate::recorded(1 << 40 | n, inputs);
            generate::ran(1 << 40 | n);
        }
        show(&planes);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let shown = frames::with_generated();
    let s = lock(&screen.0);
    println!("{} of the engine's, {} made, {shown:?} shown in the last second; {:?}", s.shown, s.generated.made(), s.whys);
    // The first of all and the first after the menu have nothing before them.
    assert_eq!((s.shown, s.generated.made()), (40, 28 * u64::from(each)), "{:?}", s.whys);
    assert!(s.whys.is_empty(), "{:?}", s.whys);
    drop(s);
    if neural_too {
        assert_eq!(neural::tests::state(), ("it works on the picture as shown".to_owned(), 30));
        neural::ask(false);
    }
    // Off: all of it goes, and frames are shown as they are.
    generate::ask(0);
    show(&planes);
    assert_eq!(lock(&screen.0).generated.made(), 28 * u64::from(each));
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// `VOID_MFG_DLL` naming the MFG Unlocker, `VOID_STREAMLINE_PATH` Streamline's folder and `DARNER_DLSS_PATH` DLSS's; a card of NVIDIA's; alone in its
/// process, which has the unlocker and Streamline until it ends. A window is on the screen for some seconds.
#[test]
#[ignore = "needs NVIDIA's files, and a process of its own"]
fn dlss_makes_pictures_through_streamline() {
    use super::super::{card, dlss, generate, reflex, streamline};
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE, ShowWindow};

    const SIZE: [u32; 2] = [1280, 720];
    const DRAWN: [u32; 2] = [640, 360];
    fn seen(size: [u32; 2]) -> Option<usize> {
        let window = hidden(size)?;
        // SAFETY: a window of this thread's.
        let _ = unsafe { ShowWindow(HWND(window as *mut _), SW_SHOWNOACTIVATE) };
        in_front(window);
        Some(window)
    }
    let _ = tracing::subscriber::set_global_default(Log);
    let each: u32 = std::env::var("EACH").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    streamline::unlock();
    assert!(streamline::unlocked() || std::env::var_os("VOID_MFG_DLL").is_none(), "{:?}", streamline::why_not());
    card::make().unwrap();
    assert!(streamline::ready(), "{:?}", streamline::why_not());
    let card = card::get().unwrap();
    // DLSS itself is still there.
    dlss::install(&card.device);
    assert!(dlss::there(), "no DLSS with the unlocker");
    generate::ask(each);
    generate::ask_generator(Some(1));
    let gpu = Gpu { device: card.device.clone(), queue: card.graphics.clone() };
    let upscales = || gpu.run(|list| dlss::tried(list, [1712, 960], [2560, 1440]).expect("DLSS upscales with the unlocker"));
    upscales();
    let textures = Arc::new(Textures::new(&gpu.device).unwrap());
    let screen = Screen::new(&gpu.device, gpu.queue.clone(), textures.clone(), Box::new(Never), seen, |_| Vec::new()).unwrap();
    // The picture goes to the right by 16 pixels a frame, and begins anew after sixteen.
    let (scenes, over, small) = (std::array::from_fn::<usize, 16, _>(|k| 0x1000 + 0x100 * k), 0x200usize, 0x300usize);
    let _scenes = scenes.map(|s| texture(&gpu, &textures, s, SIZE, 24, |x, y| moved(x, y, 16 * (s as i32 - 0x1000) / 0x100)));
    let _held = [
        texture(&gpu, &textures, small, [1024, 576], 24, |x, y| moved(x, y, 0)),
        texture(&gpu, &textures, over, [64, 36], 29, |x, y| if x < 8 && y < 8 { 0xff30_60c0 } else { 0 }),
    ];
    let of = |size: [u32; 2], format| generate::texture(&gpu.device, &generate::plain(size, format, D3D12_RESOURCE_FLAG_NONE)).unwrap();
    let copies = Arc::new(generate::Copies {
        depth: of(DRAWN, DXGI_FORMAT_R32_FLOAT),
        vectors: of(DRAWN, DXGI_FORMAT_R16G16_FLOAT),
        of: [(DRAWN[0].into(), DRAWN[1], DXGI_FORMAT_R32_FLOAT.0), (DRAWN[0].into(), DRAWN[1], DXGI_FORMAT_R16G16_FLOAT.0)],
    });
    fill(&gpu, &copies.depth, DRAWN, 41, |_, _| 0.02f32.to_bits());
    // (Where it was the frame before: 8 pixels of the drawn size to the left, as halves.)
    fill(&gpu, &copies.vectors, DRAWN, 34, |_, _| 0xc900);
    shots::take(&gpu);
    let (mut most, mut without, mut after) = (0, 0, 0);
    for n in 0..400u64 {
        // SAFETY: the messages of this thread's window.
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        reflex::a_frame_for_tests();
        // A menu in between has nothing to make pictures of.
        let world = !(200..240).contains(&n);
        if world {
            let said = generate::Said { reset: n % 16 == 0, ..generate::tests::SAID_SMALL };
            let view = Some(generate::tests::view_at(0.0));
            generate::recorded(n + 1, generate::Inputs { copies: copies.clone(), said, view, consumed: Default::default() });
            generate::ran(n + 1);
        }
        // SAFETY: pictures of the test's, there for the call.
        // Another resolution comes in between.
        let scene = if n < 360 { &scenes[n as usize % 16] } else { &small };
        shots::ON.store((102..=108).contains(&n), std::sync::atomic::Ordering::Relaxed);
        unsafe { screen.show(2, [plane(scene, 0), plane(&over, 0)].as_ptr()) };
        if world { most = most.max(streamline::shown()) } else if n > 201 { without = without.max(streamline::shown()) }
        std::thread::sleep(std::time::Duration::from_millis(12));
        // Another generator takes over, and gives it back.
        match n {
            150 => upscales(),
            300 => generate::ask_generator(Some(3)),
            320 => assert!(streamline::shown() == 1 && generate::made() == each, "VOID's own makes them"),
            340 => generate::ask_generator(Some(1)),
            385 => after = streamline::shown(),
            _ => {}
        }
    }
    println!("{}; {}; {:?}; {:?}", screen.line(), generate::status(), frames::with_generated(), generate::making());
    // SAFETY: a plain question.
    unsafe { gpu.device.GetDeviceRemovedReason() }.unwrap();
    assert_eq!((most, without, after), (each + 1, 1, each + 1));
    assert_eq!(generate::making(), Some((each, "DLSS")));
    assert!(frames::with_generated().is_some());
    // Each picture that the window showed: how far the scene has gone in it, and how far it is from that. The scene of frame 102 is at 96.
    let all = shots::all();
    let gone: Vec<(i32, f64)> = all
        .iter()
        .map(|s| {
            let off = |by: i32| {
                let of = (0..200).map(|i| (300 + 37 * i % 900, 200 + 53 * i % 460));
                of.map(|(x, y)| (ten(at(s, x, y))[0] - ten(moved(x, y, by))[0]).abs()).sum::<i32>() as f64 / 200.0
            };
            (60..240).map(|by| (by, off(by))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
        })
        .collect();
    println!("gone: {gone:?}");
    let step = 16 / (each as i32 + 1);
    let between: Vec<_> = gone.iter().filter(|g| g.0 % 16 != 0).collect();
    assert!(between.len() >= 5 * each as usize, "pictures between those of the engine's");
    assert!(between.iter().all(|g| (g.0 % step).min(step - g.0 % step) <= 1 && g.1 < 40.0), "the scene is where it was at the time");
    // The interface over it stands still.
    let first = ten(at(&all[0], 60, 60));
    assert!(all.iter().all(|s| [60, 100, 140].iter().all(|&x| near(ten(at(s, x, 60)), first, 12))), "the interface is not moved along");
}

/// A scene of soft blots that are nowhere the same, gone to the right by `by`.
fn moved(x: u32, y: u32, by: i32) -> u32 {
    let (x, y) = ((x as i32 - by) as f32, y as f32);
    let wave = (x * 0.031).sin() + (x * 0.0473 + y * 0.029).sin() + (y * 0.041 - x * 0.0117).sin();
    let c = ((wave / 6.0 + 0.5) * 800.0 + 100.0) as u32;
    c | c << 10 | (1000 - c) << 20 | 3 << 30
}

/// The pictures that this process gives the system to show, whoever made them.
mod shots {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
    use windows::Win32::Graphics::Dxgi::*;
    use windows::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
    use windows::core::HRESULT;

    pub(super) static ON: AtomicBool = AtomicBool::new(false);
    static GPU: std::sync::OnceLock<(ID3D12Device, ID3D12CommandQueue)> = std::sync::OnceLock::new();
    static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());
    static WAS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

    pub(super) fn all() -> Vec<Shot> {
        std::mem::take(&mut *SHOTS.lock().unwrap())
    }

    fn copy(this: *mut std::ffi::c_void) {
        if !ON.load(Relaxed) {
            return;
        }
        // The card is done with it by then.
        std::thread::sleep(std::time::Duration::from_millis(6));
        let (device, queue) = GPU.get().unwrap();
        let gpu = Gpu { device: device.clone(), queue: queue.clone() };
        // SAFETY: the chain that is shown, for the call.
        let shown: ID3D12Resource = unsafe {
            let chain: IDXGISwapChain3 = IDXGISwapChain::from_raw_borrowed(&this).unwrap().cast().unwrap();
            chain.GetBuffer(chain.GetCurrentBackBufferIndex()).unwrap()
        };
        let rows = committed(&gpu.device, D3D12_HEAP_TYPE_READBACK, 5120 * 720, D3D12_RESOURCE_FLAG_NONE);
        gpu.copy_rows(&shown, &rows, DXGI_FORMAT(24), [1280, 720], 5120, false);
        let mut p = std::ptr::null_mut();
        // SAFETY: a buffer of that size, written to its end.
        let rows = unsafe {
            rows.Map(0, None, Some(&mut p)).unwrap();
            std::slice::from_raw_parts(p.cast::<u8>(), 5120 * 720).to_vec()
        };
        SHOTS.lock().unwrap().push(Shot { size: [1280, 720], format: DXGI_FORMAT(24), pitch: 5120, rows, white: 0.0 });
    }

    unsafe extern "system" fn present(this: *mut std::ffi::c_void, sync: u32, flags: u32) -> HRESULT {
        copy(this);
        // SAFETY: what was there before.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*mut std::ffi::c_void, u32, u32) -> HRESULT>(WAS[0].load(Relaxed))(this, sync, flags) }
    }

    unsafe extern "system" fn present1(this: *mut std::ffi::c_void, sync: u32, flags: u32, with: *const std::ffi::c_void) -> HRESULT {
        copy(this);
        // SAFETY: what was there before.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn(*mut std::ffi::c_void, u32, u32, *const std::ffi::c_void) -> HRESULT>(WAS[1].load(Relaxed))(this, sync, flags, with)
        }
    }

    /// Goes between the callers and the system's swap chains, whose functions are the same for all of a process.
    pub(super) fn take(gpu: &Gpu) {
        // SAFETY: a chain of a window that nobody sees; two entries of its table, which holds as long as the process.
        unsafe {
            // (A queue of the system's own: the card's may be Streamline's.)
            let queue: ID3D12CommandQueue = gpu.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }).unwrap();
            let _ = GPU.set((gpu.device.clone(), queue.clone()));
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: 64,
                Height: 64,
                Format: DXGI_FORMAT(24),
                SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let chain = factory.CreateSwapChainForHwnd(&queue, HWND(hidden([64, 64]).unwrap() as *mut _), &desc, None, None).unwrap();
            let table = *chain.as_raw().cast::<*mut usize>();
            for (i, (entry, ours)) in [(8, present as *const () as usize), (22, present1 as *const () as usize)].into_iter().enumerate() {
                let mut was = PAGE_PROTECTION_FLAGS(0);
                VirtualProtect(table.add(entry) as _, 8, PAGE_READWRITE, &mut was).unwrap();
                WAS[i].store(*table.add(entry), Relaxed);
                *table.add(entry) = ours;
                VirtualProtect(table.add(entry) as _, 8, was, &mut was).unwrap();
            }
            std::mem::forget(chain);
        }
    }
}

/// Has this process take the window for the one in front, as DLSS makes pictures for no other: nobody's typing goes to a test's window.
fn in_front(window: usize) {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS, VirtualProtect};
    // mov rax, window; ret
    let mut code = [0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xc3];
    code[2..10].copy_from_slice(&window.to_le_bytes());
    // SAFETY: the first bytes of this process's own copy of a function that nobody else is in this early.
    unsafe {
        let at = GetProcAddress(GetModuleHandleW(windows::core::w!("user32.dll")).unwrap(), windows::core::s!("GetForegroundWindow")).unwrap() as *mut u8;
        let mut was = PAGE_PROTECTION_FLAGS(0);
        VirtualProtect(at as _, code.len(), PAGE_EXECUTE_READWRITE, &mut was).unwrap();
        std::ptr::copy_nonoverlapping(code.as_ptr(), at, code.len());
        VirtualProtect(at as _, code.len(), was, &mut was).unwrap();
    }
}

/// What is logged goes to the test's output.
struct Log;

impl tracing::Subscriber for Log {
    fn enabled(&self, of: &tracing::Metadata<'_>) -> bool {
        *of.level() <= tracing::Level::INFO
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                self.0 += &format!(" {}={value:?}", field.name());
            }
        }
        let mut text = Text(event.metadata().level().to_string());
        event.record(&mut text);
        println!("{}", text.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Whoever shows pictures ends the game when the card's device is gone, and only then. (In a process of its own, which ends by it, and on Windows' own
/// software card.)
#[test]
fn the_game_ends_when_the_device_is_gone() {
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
    const CHILD: &str = "DARNER_TEST_GONE";
    if std::env::var_os(CHILD).is_none() {
        let name = std::thread::current().name().unwrap().to_owned();
        let ended = std::process::Command::new(std::env::current_exe().unwrap()).args([&name, "--exact", "--nocapture"]).env(CHILD, "1").output().unwrap();
        let said = String::from_utf8_lossy(&ended.stdout);
        assert!(said.contains("there: goes on") && !said.contains("gone: goes on"), "{said}");
        assert_eq!(ended.status.code(), Some(0x887A_0005_u32 as i32), "{said}");
        return;
    }
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain creations.
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let soft: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
        D3D12CreateDevice(&soft, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
    }
    let device = device.unwrap();
    ends_if_gone(&device, "a test's failure");
    println!("there: goes on");
    // SAFETY: a device of this process alone, which has no other use for it.
    unsafe { device.cast::<ID3D12Device5>().unwrap().RemoveDevice() };
    ends_if_gone(&device, "a test's failure");
    println!("gone: goes on");
}
