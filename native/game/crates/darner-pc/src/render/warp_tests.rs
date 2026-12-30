use super::foretell::build_target_view;
use super::*;
use crate::render::testgpu::{Gpu, committed};

pub(super) fn test_view(pos: [f64; 3], yaw_right: f64, pitch_up: f64) -> View {
    let base = View {
        to_world: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [pos[0], pos[1], pos[2], 1.0]],
        from_world: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [-pos[0], -pos[2], pos[1], 1.0]],
        to_clip: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.777_777_8, 0.0, 0.0], [0.0, 0.0, 0.0001, -1.0], [0.0, 0.0, 0.1, 0.0]],
        from_clip: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.5625, 0.0, 0.0], [0.0, 0.0, 0.0, 10.0], [0.0, 0.0, -1.0, 0.001]],
        near: 0.1,
        far: 1000.0,
        fov: 1.0,
        aspect: 16.0 / 9.0,
    };
    if yaw_right == 0.0 && pitch_up == 0.0 { base } else { build_target_view(&base, yaw_right, pitch_up) }
}

#[test]
fn only_the_known_library_is_used() {
    let mut file = vec![7; 13];
    for word in [0xfeef_04bd_u32, 0x0001_0000, 310 << 16 | 4, 0] {
        file.extend(word.to_le_bytes());
    }
    assert_eq!(version(&file), Some([310, 4, 0, 0]));
    assert!(known(version(&file)).is_ok());
    assert_eq!(version(&file[..file.len() - 1]), None);
    assert!(known(Some([311, 0, 0, 0])).unwrap_err().contains("311.0.0.0"));
    assert!(known(None).is_err());
}

#[test]
fn the_mirrored_edge_is_96_unless_said_otherwise() {
    for (said, is) in [(None, 96), (Some("bad"), 96), (Some("-8"), 96), (Some(" 0 "), 0), (Some("7"), 0), (Some("99"), 96), (Some("1024"), 256)] {
        assert_eq!(edge(said), is, "{said:?}");
    }
}

#[test]
fn a_wider_picture_has_a_wider_camera() {
    let format = DXGI_FORMAT_R10G10B10A2_UNORM;
    let layout = Layout::new([2560, 1440], format, [1280, 720], 96).unwrap();
    assert_eq!((layout.whole(), layout.whole_depth(), layout.depth_edge), ([2752, 1632], [1376, 816], [48, 48]));
    // What was at the picture's right edge is as far from the middle as before, in pixels.
    let view = test_view([0.0; 3], 0.0, 0.0);
    let wide = layout.camera(&view);
    let at = |v: &View, width: f64| v.to_clip[0][0] * width / 2.0;
    assert!((at(&view, 2560.0) - at(&wide, 2752.0)).abs() < 1e-9);
    assert!((wide.to_clip[1][1] * wide.from_clip[1][1] - 1.0).abs() < 1e-6);
    assert_eq!(Layout::new([64, 64], format, [32, 32], 96), None, "smaller than its edge");
    assert_eq!(Layout::new([64, 64], format, [0, 32], 0), None);
}

/// Where a place of the picture (0 to 1) is seen by another camera at the same point, from their axes alone.
fn seen_by(from: &View, to: &View, [u, v]: [f64; 2]) -> [f64; 2] {
    let (x, y) = ((u * 2.0 - 1.0) / from.to_clip[0][0], (1.0 - v * 2.0) / from.to_clip[1][1]);
    let ray = [0, 1, 2].map(|i| x * from.to_world[0][i] + y * from.to_world[1][i] - from.to_world[2][i]);
    let dot = |axis: usize| (0..3).map(|i| ray[i] * to.to_world[axis][i]).sum::<f64>();
    let w = -dot(2);
    [0.5 + 0.5 * dot(0) * to.to_clip[0][0] / w, 0.5 - 0.5 * dot(1) * to.to_clip[1][1] / w]
}

const AT: [f64; 3] = [4200.0, -3000.0, 23.0];

#[test]
fn only_a_turn_about_the_eye_has_a_field() {
    let view = test_view(AT, 0.0, 0.0);
    let said = |to: &View| field_words(&view, to, [33, 19]);
    assert_eq!(said(&view).unwrap()[32..], [33, 19, 1]);
    assert_eq!(said(&test_view(AT, 0.02, 0.01)).unwrap()[34], 0);
    let mut moved = view;
    moved.to_world[3][0] += 0.001;
    assert!(said(&moved).is_none());
    let mut zoomed = view;
    zoomed.to_clip[0][0] *= 1.1;
    assert!(said(&zoomed).is_none());
    assert!(said(&test_view(AT, 1.5, 0.0)).is_none(), "a corner is behind the camera");
}

fn half(bits: u16) -> f64 {
    let (sign, exponent, rest) = (if bits >> 15 == 1 { -1.0 } else { 1.0 }, i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    sign * if exponent == 0 { rest * 2f64.powi(-24) } else { (1.0 + rest / 1024.0) * 2f64.powi(exponent - 15) }
}

#[test]
fn the_field_says_where_everything_went() {
    let Some(gpu) = Gpu::get() else { return };
    let (view, to) = (test_view(AT, 0.0, 0.0), test_view(AT, 0.019, 0.011));
    let mut warp = Warp::default();
    let mut field = None;
    gpu.run(|l| field = Some(warp.said(&gpu.device, l, [65, 37], &view, &to).unwrap()));
    let field = field.unwrap();
    assert_eq!(field.size, [33, 19]);
    const PITCH: u32 = 512;
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(PITCH) * 19, D3D12_RESOURCE_FLAG_NONE);
    let read = || {
        gpu.copy_rows(&field.texture, &buffer, DXGI_FORMAT_R16G16B16A16_FLOAT, field.size, PITCH, false);
        gpu.read_buffer(&buffer, 0, u64::from(PITCH) * 19)
    };
    let bytes = read();
    for (x, y) in [(0, 0), (16, 9), (32, 18), (31, 1)] {
        let at = (y * PITCH + x * 8) as usize;
        let got: [f64; 4] = std::array::from_fn(|i| half(u16::from_le_bytes([bytes[at + 2 * i], bytes[at + 2 * i + 1]])));
        let uv = [(f64::from(x) + 0.5) / 33.0, (f64::from(y) + 0.5) / 19.0];
        let (from, into) = (seen_by(&to, &view, uv), seen_by(&view, &to, uv));
        let want = [from[0] - uv[0], from[1] - uv[1], into[0] - uv[0], into[1] - uv[1]];
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 2e-5), "{x},{y}: {got:?} for {want:?}");
    }
    gpu.run(|l| drop(warp.said(&gpu.device, l, [65, 37], &view, &view).unwrap()));
    let rows = read();
    assert!(rows.chunks(PITCH as usize).all(|row| row[..33 * 8].iter().all(|&b| b == 0)), "nothing turned");
}

/// A wall ten away, seen by two frames that Frame Warp turned by different angles: depth and movements are those of the turned cameras.
#[test]
fn streamline_is_told_of_a_frame_drawn_from_the_turned_camera() {
    let Some(gpu) = Gpu::get() else { return };
    const SIZE: [u32; 2] = [65, 37];
    const PITCH: u32 = 768;
    const AWAY: f64 = 10.0;
    // The place in the world that is seen at a place of the picture, and what a camera says of one: where it is seen, and its depth.
    let point = |v: &View, [x, y]: [f64; 2]| -> [f64; 3] {
        let (x, y) = ((x * 2.0 - 1.0) / v.to_clip[0][0], (1.0 - y * 2.0) / v.to_clip[1][1]);
        std::array::from_fn(|i| v.to_world[3][i] + AWAY * (x * v.to_world[0][i] + y * v.to_world[1][i] - v.to_world[2][i]))
    };
    let seen = |v: &View, p: [f64; 3]| {
        let along = |axis: usize| (0..3).map(|i| (p[i] - v.to_world[3][i]) * v.to_world[axis][i]).sum::<f64>();
        let away = -along(2);
        let at = [0.5 + 0.5 * along(0) * v.to_clip[0][0] / away, 0.5 - 0.5 * along(1) * v.to_clip[1][1] / away];
        (at, (v.to_clip[3][2] - v.to_clip[2][2] * away) / away)
    };
    let middle = |x: u32, y: u32| [(f64::from(x) + 0.5) / 65.0, (f64::from(y) + 0.5) / 37.0];
    let was = test_view(AT, 0.0, 0.0);
    let is = test_view([AT[0] + 0.05, AT[1] - 0.1, AT[2]], 0.03, -0.01);
    let before = [was, build_target_view(&was, 0.012, 0.004)];
    let now = [is, build_target_view(&is, 0.019, 0.011)];

    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(PITCH) * 37, D3D12_RESOURCE_FLAG_NONE);
    let texture = |format| generate::texture(&gpu.device, &generate::plain(SIZE, format, D3D12_RESOURCE_FLAG_NONE)).unwrap();
    let filled = |format, texel: &dyn Fn(u32, u32) -> Vec<u8>| {
        let t = texture(format);
        let mut bytes = vec![0; (PITCH * 37) as usize];
        for (x, y) in (0..37).flat_map(|y| (0..65).map(move |x| (x, y))) {
            let texel = texel(x, y);
            let at = y as usize * PITCH as usize + x as usize * texel.len();
            bytes[at..][..texel.len()].copy_from_slice(&texel);
        }
        gpu.write_buffer(&buffer, 0, &bytes);
        gpu.copy_rows(&t, &buffer, format, SIZE, PITCH, true);
        t
    };
    let depth = seen(&is, point(&is, [0.5; 2])).1 as f32;
    let copies = Copies::for_tests(
        filled(DXGI_FORMAT_R32_FLOAT, &|_, _| depth.to_le_bytes().to_vec()),
        filled(DXGI_FORMAT_R32G32_FLOAT, &|x, y| {
            let at = middle(x, y);
            let old = seen(&was, point(&is, at)).0;
            [(old[0] - at[0]) * 65.0, (old[1] - at[1]) * 37.0].iter().flat_map(|v| (*v as f32).to_le_bytes()).collect()
        }),
    );
    let said = generate::Said { render: SIZE, vectors_size: SIZE, vectors_scale: [1.0; 2], ..generate::tests::SAID_SMALL };
    let inputs = Inputs { copies: Arc::new(copies), said, view: None, consumed: ConsumedInput::default() };
    let mut warp = Warp::default();
    let mut told = None;
    gpu.run(|l| told = Some(warp.retold(&gpu.device, l, &inputs, &before, &now).unwrap()));
    let told = told.unwrap();
    let read = |t: &ID3D12Resource, format| {
        gpu.copy_rows(t, &buffer, format, SIZE, PITCH, false);
        gpu.read_buffer(&buffer, 0, u64::from(PITCH) * 37)
    };
    let (depths, vectors) = (read(&told.depth, DXGI_FORMAT_R32_FLOAT), read(&told.vectors, DXGI_FORMAT_R16G16_FLOAT));
    for (x, y) in [(3, 5), (32, 18), (50, 30), (20, 8)] {
        let at = middle(x, y);
        let p = point(&is, seen_by(&now[1], &is, at));
        let ((_, deep), (old, _)) = (seen(&now[1], p), seen(&before[1], p));
        let i = (y * PITCH + x * 4) as usize;
        let got = f64::from(f32::from_le_bytes(depths[i..i + 4].try_into().unwrap()));
        assert!((got - deep).abs() < 1e-5 * deep, "{x},{y}: depth {got} for {deep}");
        let moved = [0, 2].map(|n| half(u16::from_le_bytes([vectors[i + n], vectors[i + n + 1]])));
        let want = [(old[0] - at[0]) * 65.0, (old[1] - at[1]) * 37.0];
        assert!(moved.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.05), "{x},{y}: moved {moved:?} for {want:?}");
    }
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}

/// The library turns a picture as far as it was told, and the strip that comes into view is not black. Only with `HUSTLER_LATEWARP=1` and
/// `DARNER_DLSS_PATH` naming a folder that has it (the driver's part stays for the whole process, which has not been seen to
/// end by itself after this test: the library waits for something as Windows takes it out).
#[test]
fn the_library_turns_a_picture() {
    if std::env::var("HUSTLER_LATEWARP").as_deref() != Ok("1") {
        return;
    }
    let Some(gpu) = Gpu::get() else { return };
    dlss::install(&gpu.device);
    assert!(offered(), "no DLSS here");
    library().unwrap();
    const SIZE: [u32; 2] = [1280, 720];
    const PITCH: u32 = 1280 * 4;
    let format = DXGI_FORMAT_R10G10B10A2_UNORM;
    let texture = |size, format| generate::texture(&gpu.device, &generate::plain(size, format, D3D12_RESOURCE_FLAG_NONE)).unwrap();
    let buffer = committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, u64::from(PITCH) * 720, D3D12_RESOURCE_FLAG_NONE);
    let filled = |t: &ID3D12Resource, format, size: [u32; 2], value: &dyn Fn(u32, u32) -> u32| {
        let rows: Vec<u8> = (0..size[1]).flat_map(|y| (0..PITCH / 4).map(move |x| (x, y))).flat_map(|(x, y)| value(x, y).to_le_bytes()).collect();
        gpu.write_buffer(&buffer, 0, &rows);
        gpu.copy_rows(t, &buffer, format, size, PITCH, true);
    };
    // Red grows to the right, green downwards.
    let (picture, into) = (texture(SIZE, format), texture(SIZE, format));
    filled(&picture, format, SIZE, &|x, y| (100 + x / 2) | (100 + y) << 10 | 3 << 30);
    let copies = Arc::new(generate::Copies::for_tests(texture([640, 360], DXGI_FORMAT_R32_FLOAT), texture([640, 360], DXGI_FORMAT_R16G16_FLOAT)));
    filled(&copies.depth, DXGI_FORMAT_R32_FLOAT, [640, 360], &|_, _| 0.01f32.to_bits());
    let view = test_view(AT, 0.0, 0.0);
    let inputs = Inputs { copies, said: generate::tests::SAID_SMALL, view: Some(view), consumed: ConsumedInput::default() };
    let mut warp = Warp::default();
    let turn = 1f64.to_radians();
    for edge in [96, 0] {
        let mut keeps = Keeps::new();
        let mut said = Ok(());
        let from = Picture { texture: &picture, size: SIZE, format };
        gpu.run(|l| said = warp.recorded(&gpu.device, l, from, edge, &inputs, &view, &test_view(AT, turn, 0.0), &into, &mut keeps));
        said.unwrap();
        gpu.copy_rows(&into, &buffer, format, SIZE, PITCH, false);
        let bytes = gpu.read_buffer(&buffer, 0, u64::from(PITCH) * 720);
        let at = |x: usize, y: usize| {
            let p = (y * 1280 + x) * 4;
            let v = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
            [v & 1023, v >> 10 & 1023]
        };
        // Turned to the right by 1 degree: 11 pixels further to the left.
        let [red, green] = at(640, 360);
        println!("edge {edge}: the middle is {red},{green}, the right edge {:?}", at(1278, 360));
        assert!((424..=427).contains(&red) && (458..=462).contains(&green), "{red},{green}");
        if edge > 0 {
            assert!(at(1278, 360)[0] > 700, "{:?}", at(1278, 360));
        }
    }
    let said = gpu.complaints();
    assert!(said.is_empty(), "{}", said.join(" | "));
}
