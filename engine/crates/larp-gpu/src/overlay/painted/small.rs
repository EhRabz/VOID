//! The small performance panel: one line in the style of the others, the frame rate (and with frame
//! generation the rate shown), then unless hidden the frame time and the 1 % low, and how busy the
//! processor and its busiest thread are.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas};
use super::paint::{O_CYAN, O_LABEL, O_WHITE, Snapshot};

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// The small panel: one line in the medium panel's style, the frame rate (and with frame
/// generation the rate shown), then unless hidden the frame time and the 1 % low.
pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let mut parts: Vec<(String, i32, [u8; 3])> = vec![
        (super::super::perf::VOID_VERSION.into(), 600, [210, 180, 255]),
        (format!("{:.0}", s.fps), 600, O_WHITE),
        ("FPS".into(), 400, O_LABEL),
    ];
    if panels::shows(Part::SmallDetail) {
        parts.push((format!("{:.1}", s.frame_ms), 600, O_WHITE));
        parts.push(("ms".into(), 400, O_LABEL));
        if s.counted {
            parts.push(("1%".into(), 400, O_LABEL));
            parts.push((format!("{:.0}", s.low1_fps), 600, O_WHITE));
        }
    }
    if s.generation.0 > 1 {
        parts.push((format!("FG({}x)",s.generation.0),400,O_LABEL));
        parts.push((format!("{:.0} FPS",s.screen_fps),600,O_CYAN));
    }
    if let Some(cpu) = s.cpu.filter(|_| panels::shows(Part::SmallDetail)) {
        parts.push(("CPU".into(), 400, O_LABEL));
        parts.push((format!("{:.0}%", cpu.all), 600, O_WHITE));
        parts.push(("Thread".into(), 400, O_LABEL));
        parts.push((format!("{:.0}%", cpu.most), 600, O_WHITE));
    }
    let size = 16.0;
    let pad = 18.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if p.0 == "CPU" || p.0 == "Thread" {
                14.0
            } else if parts[i - 1].0 == "CPU" || parts[i - 1].0 == "Thread" {
                6.0
            } else if p.1 == 600
                && parts[i - 1].1 == 400
                && parts[i - 1].0 != "FG"
                && parts[i - 1].0 != "1%"
            {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        // (Each text's middle on the box's: the figures are drawn larger than the size asked,
        // `canvas::FIGURES`, and Bahnschrift sits a little lower in its cell.)
        let (drawn, lift) = if *weight >= 600 {
            (size * super::canvas::FIGURES, 1.5)
        } else {
            (size, 0.0)
        };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(
            x * k,
            (mid - drawn * 0.62) * k,
            size * k,
            *weight,
            *colour,
            1.0,
            Align::Left,
            t,
        ) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    out.k = k;
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    // A restrained star field and luminous border, behind the existing text.
    for y in 0..h {for x in 0..w {let i=((y*w+x)*4) as usize;if out.px[i+3]==0 {let star=(x.wrapping_mul(73856093)^y.wrapping_mul(19349663))%997==0;let edge=y==0||y+1==h||x==0||x+1==w;let v=if edge{110}else if star{85}else{8};out.px[i..i+4].copy_from_slice(&[v,v,v,235]);}}}
    out
}
