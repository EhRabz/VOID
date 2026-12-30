//! The performance panel in the upper left corner: the one of 1.0.5 (`larp-gpu/src/overlay`). F9 goes through its sizes: small (one line: VOID's
//! version, the frame rate, the frame time and the 1 % low, what frame generation makes of it, and how busy the processor is), medium ([`medium`]) and off.
//!
//! How it is drawn is 1.0.5's own source ([`small`] with [`canvas`], [`text`] with [`font`]). The numbers are the native engine's: rows of 1.0.5 that
//! count how the Classic engine translates (what a frame copies, where its memory's limit is) have nothing to say here and are left out.
#[rustfmt::skip]
mod canvas;
mod cpu;
#[rustfmt::skip]
mod font;
mod medium;
#[rustfmt::skip]
#[allow(clippy::all, reason = "1.0.5's source as it is")]
mod small;
#[rustfmt::skip]
#[allow(clippy::all, reason = "1.0.5's source as it is")]
mod text;

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

use super::Pane;
use crate::render;

/// The panel's size: 0 off, 1 small, 2 medium.
static SIZE: AtomicU8 = AtomicU8::new(0);

/// The size it begins with, as the launcher says it.
pub(super) fn begins() {
    let said = std::env::var("LARP_PERF_OVERLAY").unwrap_or_default();
    SIZE.store(size_of(&said), Relaxed);
}

fn size_of(said: &str) -> u8 {
    match said.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => 0,
        "mini" | "small" => 1,
        _ => 2,
    }
}

pub(super) fn size() -> u8 {
    SIZE.load(Relaxed)
}

/// F9: the next size.
pub(super) fn turn() {
    SIZE.store((size() + 1) % 3, Relaxed);
}

/// The panel as it is shown now: what a medium one needs of the times before.
#[derive(Default)]
pub(super) struct Panel {
    size: u8,
    next: Option<Instant>,
    medium: medium::Medium,
}

impl Panel {
    /// When it is painted again, while it is shown.
    pub(super) fn next(&self) -> Option<Instant> {
        self.next
    }

    /// The panel for a picture of this size, if it is to be painted anew (`another`: the picture is another): none in it is that there is no panel.
    pub(super) fn turn(&mut self, picture: [u32; 2], another: bool, now: Instant) -> Option<Option<Pane>> {
        let size = size();
        let turned = std::mem::replace(&mut self.size, size) != size;
        if size == 0 {
            (self.next, self.medium) = Default::default();
            return turned.then_some(None);
        }
        if picture[0] == 0 || !(turned || another || self.next.is_none_or(|next| now >= next)) {
            return None;
        }
        let every = if size == 1 { 500 } else { 250 };
        self.next = Some(now + Duration::from_millis(every));
        let times = render::frames::last_minute();
        Some(if size == 1 { line(&Counts::now(&times, 500.0), picture) } else { self.medium.pane(&times, picture, now) })
    }
}

/// VOID's version as both sizes begin with it.
fn version() -> String {
    format!("VOID V{}", super::f10::version())
}

/// How fast the game runs.
#[derive(Clone, Default, Debug)]
struct Counts {
    /// The engine's own frames: how many a second, and how long one takes.
    fps: f64,
    frame_ms: f64,
    /// The slowest hundredth of the last minute's frames, its slowest thousandth and its longest one; none of too few.
    lows: Option<[f32; 3]>,
    /// While pictures are generated: how many there are for each of the engine's frames, those included, and who makes them.
    generation: Option<(u32, &'static str)>,
    /// The frames a second the screen shows.
    screen_fps: f64,
    /// How busy the processor is, once that is known.
    cpu: Option<cpu::Load>,
    /// How unevenly the last seconds' frames came, in milliseconds ([`render::frames::unevenness`]).
    uneven: Option<f32>,
}

impl Counts {
    /// `times`: of the last minute's frames, the oldest first. The rate is that of the last `over` milliseconds.
    fn now(times: &[f32], over: f32) -> Counts {
        let mut counts = Counts { cpu: cpu::load(), ..Counts::of(times, over) };
        if let Some((generated, who)) = render::generate::making() {
            counts.generation = Some((generated + 1, who));
            counts.screen_fps = render::frames::with_generated().map_or(counts.fps, f64::from);
        }
        counts
    }

    fn of(times: &[f32], over: f32) -> Counts {
        let (mut n, mut sum) = (0u32, 0.0f32);
        for &ms in times.iter().rev() {
            if sum >= over {
                break;
            }
            (n, sum) = (n + 1, sum + ms);
        }
        let (fps, frame_ms) = if sum > 0.0 { (f64::from(n) * 1000.0 / f64::from(sum), f64::from(sum) / f64::from(n)) } else { (0.0, 0.0) };
        Counts { fps, frame_ms, lows: lows(times), generation: None, screen_fps: fps, cpu: None, uneven: uneven(times) }
    }
}

/// Of the last five seconds.
fn uneven(times: &[f32]) -> Option<f32> {
    let mut sum = 0.0;
    let last = times.iter().rev().take_while(|&&ms| {
        sum += ms;
        sum <= 5000.0
    });
    render::frames::unevenness(&times[times.len() - last.count()..])
}

/// Mean times of the slowest hundredth and the slowest thousandth, and the longest.
fn lows(times: &[f32]) -> Option<[f32; 3]> {
    if times.len() < 100 {
        return None;
    }
    let mut sorted = times.to_vec();
    let [one, tenth] = [100, 1000].map(|part| times.len().div_ceil(part));
    let slowest = |a: &f32, b: &f32| b.total_cmp(a);
    sorted.select_nth_unstable_by(one - 1, slowest);
    sorted[..one].sort_unstable_by(slowest);
    let mean = |n: usize| sorted[..n].iter().sum::<f32>() / n as f32;
    Some([mean(one), mean(tenth), sorted[0]])
}

/// The small one.
fn line(counts: &Counts, picture: [u32; 2]) -> Option<Pane> {
    let height = picture[1];
    let mut canvas = small::paint(counts, height);
    // Half of the shade that 1.0.5 has behind it, which gets a little lighter to the upper right.
    const COLOUR: [[f32; 3]; 4] = [[0.0; 3], [22.0, 22.0, 26.0], [0.0; 3], [8.0, 8.0, 10.0]];
    let (w, h) = (canvas.w as usize, canvas.h as usize);
    for (i, p) in canvas.px.chunks_exact_mut(4).enumerate() {
        let (fx, fy) = ((i % w) as f32 / (w.max(2) - 1) as f32, (i / w) as f32 / (h.max(2) - 1) as f32);
        let a = f32::from(p[3]) / 255.0;
        let under = 0.45 * (1.0 - a);
        for c in 0..3 {
            let [left, right, below_left, below_right] = COLOUR.map(|colour| colour[c]);
            let (top, bottom) = (left + (right - left) * fx, below_left + (below_right - below_left) * fx);
            p[c] = (f32::from(p[c]) + under * (top + (bottom - top) * fy)).round().min(255.0) as u8;
        }
        p[3] = ((a + under) * 255.0).round() as u8;
    }
    let texels = canvas.px.chunks_exact(4).map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]])).collect();
    let margin = (14 * height).div_ceil(941);
    corner(texels, [canvas.w, canvas.h], margin, picture)
}

/// In the upper left corner, if there is room for it.
fn corner(texels: Vec<u32>, size: [u32; 2], margin: u32, picture: [u32; 2]) -> Option<Pane> {
    let free = [0, 1].map(|i| picture[i].checked_sub(size[i]));
    let [Some(x), Some(y)] = free else { return None };
    Some(Pane { at: [margin.min(x), margin.min(y)], size, texels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launchers_sizes_are_understood() {
        assert_eq!(["", "off", "small", "mini", "medium", "1"].map(size_of), [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    fn rates_and_lows_are_those_of_the_frames() {
        let mut times = vec![20.0; 99];
        assert!(Counts::of(&times, 500.0).lows.is_none());
        times.insert(0, 90.0);
        let counts = Counts::of(&times, 500.0);
        assert_eq!((counts.fps, counts.frame_ms, counts.lows), (50.0, 20.0, Some([90.0; 3])));
        assert_eq!(Counts::of(&[], 500.0).fps, 0.0);
        let mut many: Vec<f32> = (0..3600).map(|i| (i * 37 % 53 + 5) as f32).collect();
        let got = lows(&many).unwrap();
        many.sort_by(|a, b| b.total_cmp(a));
        assert_eq!(got, [many[..36].iter().sum::<f32>() / 36.0, many[..4].iter().sum::<f32>() / 4.0, many[0]]);
    }

    #[test]
    fn the_small_one_is_a_line_in_the_corner() {
        let counts = Counts { generation: Some((2, "MVFG")), screen_fps: 100.0, ..Counts::of(&[20.0; 200], 500.0) };
        let pane = line(&counts, [2560, 1440]).unwrap();
        assert_eq!(pane.at, [22, 22]);
        assert!(pane.size[0] > 300 && pane.size[1] < 80 && pane.texels.len() == (pane.size[0] * pane.size[1]) as usize);
        assert!(line(&counts, [60, 40]).is_none());
        let alone = line(&Counts::of(&[20.0; 200], 500.0), [2560, 1440]).unwrap();
        assert!(alone.size[0] < pane.size[0]);
        let busy = Counts { cpu: Some(cpu::Load { all: 34.0, most: 78.0 }), ..counts };
        assert!(line(&busy, [2560, 1440]).unwrap().size[0] > pane.size[0]);
        assert_eq!((counts.uneven, uneven(&[20.0; 10])), (Some(0.0), None));
    }

    /// The small panel's texels in `VOID_F9_SHOT` (a .ppm file) over a grey picture, to compare with 1.0.5's.
    #[test]
    #[ignore = "writes a picture; run with VOID_F9_SHOT"]
    fn picture() {
        let Some(path) = std::env::var_os("VOID_F9_SHOT") else { return };
        let counts = Counts { fps: 60.0, frame_ms: 16.7, lows: Some([1000.0 / 56.0; 3]), generation: Some((2, "MVFG")), screen_fps: 120.0, cpu: Some(cpu::Load { all: 34.0, most: 78.0 }), uneven: Some(1.2) };
        let pane = line(&counts, [2560, 1440]).unwrap();
        let mut ppm = b"P6 2560 1440 255\n".to_vec();
        for y in 0..1440 {
            for x in 0..2560 {
                let [px, py] = [x, y].iter().zip(pane.at).map(|(n, at): (&u32, u32)| n.wrapping_sub(at)).collect::<Vec<_>>()[..] else { unreachable!() };
                let there = px < pane.size[0] && py < pane.size[1];
                let [a, r, g, b] = if there { pane.texels[(py * pane.size[0] + px) as usize] } else { 0 }.to_be_bytes();
                let over = |c: u8, under: u8| (u32::from(c) + u32::from(under) * (255 - u32::from(a)) / 255).min(255) as u8;
                ppm.extend([over(r, 70), over(g, 80), over(b, 90)]);
            }
        }
        std::fs::write(path, ppm).unwrap();
    }
}
