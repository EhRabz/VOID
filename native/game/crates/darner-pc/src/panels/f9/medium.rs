//! The medium panel: 1.0.5's rows (`larp-gpu/src/overlay/perf.rs`), four times a second.
use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use darner_core::i18n;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use super::text::{Band, Look, Panel, Row, Span, Tone, raster, size};
use super::{Counts, Pane};
use crate::render::{self, figures::Compiling};
use crate::settings;

/// The panel's width in letters, which a longer line makes wider ([`Panel::fit`]).
const COLUMNS: u16 = 30;
/// Between the panel and the picture's edges, before scaling.
const INSET: u32 = 16;
/// The rate frame generation presents at, in the head.
const GENERATED: [u8; 3] = [132, 204, 148];

/// What is kept from one panel to the next.
#[derive(Default)]
pub(super) struct Medium {
    /// Programs the driver had compiled at the last looks, the oldest first.
    compiled: VecDeque<(Instant, u64)>,
    /// It does not get narrower again while it is shown.
    columns: u16,
}

/// The memory: what of the game's is in the PC's and what is free there, what the game has asked for, and what is left of that.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    used: u64,
    free: u64,
    committed: u64,
    left: u64,
}

impl Memory {
    fn now() -> Option<Memory> {
        let mut game = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        let mut all = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: questions about this process and the system; both structures say how large they are.
        let known = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut game, game.cb) != 0 && GlobalMemoryStatusEx(&mut all) != 0 };
        known.then(|| Memory {
            used: all.ullTotalPhys.saturating_sub(all.ullAvailPhys),
            free: all.ullAvailPhys,
            committed: game.PagefileUsage as u64,
            left: all.ullAvailPageFile,
        })
    }
}

/// All that the rows say.
#[derive(Clone, Default, Debug)]
struct Facts {
    counts: Counts,
    times: Vec<f32>,
    card: String,
    processor: String,
    picture: [u32; 2],
    upscaling: String,
    busy: Option<f32>,
    memory: Option<Memory>,
    /// Used and given: of the card's memory, of the PC's that the card reads.
    card_memory: Option<[[u64; 2]; 2]>,
    compiling: Compiling,
    /// Programs compiled in a second.
    compiled: f64,
}

impl Medium {
    pub(super) fn pane(&mut self, times: &[f32], picture: [u32; 2], now: Instant) -> Option<Pane> {
        let compiling = render::figures::compiling();
        self.compiled.push_back((now, compiling.compiled));
        while self.compiled.len() > 2 && now.saturating_duration_since(self.compiled[0].0) > Duration::from_secs(1) {
            self.compiled.pop_front();
        }
        let over = |&(since, before): &(Instant, u64)| {
            let seconds = now.saturating_duration_since(since).as_secs_f64();
            if seconds > 0.0 { compiling.compiled.saturating_sub(before) as f64 / seconds } else { 0.0 }
        };
        let facts = Facts {
            counts: Counts::now(times, 1000.0),
            times: times.to_vec(),
            card: render::card_name().unwrap_or_else(|| "Unknown GPU".into()),
            processor: processor().to_owned(),
            picture,
            upscaling: upscaling(picture),
            busy: render::card_busy(),
            memory: Memory::now(),
            card_memory: render::figures::memory(),
            compiling,
            compiled: self.compiled.front().map_or(0.0, over),
        };
        let panel = facts.panel(self.columns);
        self.columns = panel.columns;
        drawn(&panel, picture, Look::corner(scale(picture[1])))
    }
}

fn drawn(panel: &Panel, picture: [u32; 2], look: Look) -> Option<Pane> {
    let (w, h) = size(panel, &look);
    if look.px(w + 2 * INSET) > picture[0] || look.px(h + 2 * INSET) > picture[1] {
        return None;
    }
    let inset = look.px(INSET);
    let drawn = raster(panel, look);
    let texels = drawn.pixels.iter().map(|&[r, g, b]| u32::from_be_bytes([255, r, g, b])).collect();
    super::corner(texels, [drawn.width, drawn.height], inset, picture)
}

/// The monitor's scale for text times how much the picture is stretched into the window, in eighths; at 96 DPI the letters are 9/16 of their own size.
fn scale(height: u32) -> f32 {
    const AT_96_DPI: f32 = 0.5625;
    let window = crate::system::window::handle().and_then(|window| {
        let window = window as windows_sys::Win32::Foundation::HWND;
        let mut inside = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: plain questions about a window; there is none any more at the worst.
        let (dpi, known) = unsafe { (GetDpiForWindow(window), GetClientRect(window, &mut inside)) };
        (dpi != 0 && known != 0 && inside.bottom > 0).then_some((dpi as f32, inside.bottom as f32))
    });
    let (dpi, inside) = window.unwrap_or((96.0, height as f32));
    ((dpi / 96.0 * AT_96_DPI * height as f32 / inside * 8.0).round() / 8.0).clamp(0.5, 4.0)
}

/// The processor's name, as it says it.
fn processor() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        use std::arch::x86_64::__cpuid;
        let named = __cpuid(0x8000_0000).eax >= 0x8000_0004;
        let bytes: Vec<u8> = (0x8000_0002..=0x8000_0004)
            .filter(|_| named)
            .map(__cpuid)
            .flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx])
            .flat_map(u32::to_le_bytes)
            .collect();
        let name = String::from_utf8_lossy(&bytes).trim_matches(['\0', ' ']).to_owned();
        if name.is_empty() { "Unknown CPU".into() } else { name }
    })
}

/// The upscaler that makes this picture, and its mode.
fn upscaling(picture: [u32; 2]) -> String {
    const MODES: [(&str, &str); 6] = [
        ("native", "Native"),
        ("ultra quality", "Ultra Quality"),
        ("quality", "Quality"),
        ("balanced", "Balanced"),
        ("performance", "Performance"),
        ("ultra performance", "Ultra Performance"),
    ];
    let Some((name, [_, drawn])) = render::figures::made(picture).upscaler else { return "Off".into() };
    let part = drawn as f32 / picture[1].max(1) as f32;
    let shares = |mode: &str| settings::share_of(mode).is_some_and(|share| (share as f32 - part).abs() < 0.02);
    let mode = MODES.iter().find(|(mode, _)| shares(mode)).map_or_else(|| format!("{:.0}%", part * 100.0), |(_, label)| (*label).to_owned());
    format!("{name} {mode}")
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

/// A span that ends at the panel's right edge.
fn right(text: impl Into<String>, tone: Tone) -> Span {
    let text = text.into();
    span(COLUMNS.saturating_sub(i18n::display_width(&text) as u16), text, tone)
}

fn plain(spans: Vec<Span>) -> Row {
    Row { band: Band::Plain, spans }
}

/// A row of a label at the left and its value at the right.
fn line(label: &str, value: impl Into<String>, tone: Tone) -> Row {
    plain(vec![span(0, label, Tone::Dim), right(value, tone)])
}

/// A frame time as the rate it makes and itself: "<rate> fps  <time> ms", the time with a decimal under 100 ms.
fn rate_and_time(ms: f32) -> String {
    let time = if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") };
    format!("{:>3.0} fps {time:>6} ms", 1000.0 / ms.max(0.001))
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 30)
}

impl Facts {
    fn panel(&self, least: u16) -> Panel {
        let mut rows = vec![
            plain(vec![span(0, super::version(), Tone::Rgb([245, 245, 245]))]),
            plain(vec![span(0, "GPU", Tone::Dim)]),
            plain(vec![span(2, &*self.card, Tone::Value)]),
            plain(vec![span(0, "CPU", Tone::Dim)]),
            plain(vec![span(2, &*self.processor, Tone::Value)]),
            line("Resolution", format!("{} x {}", self.picture[0], self.picture[1]), Tone::Value),
            Row { band: Band::Head, spans: self.head() },
            line("Upscaling", &*self.upscaling, Tone::Value),
            line("Frame generation", self.counts.generation.map_or("Off".into(), |(times, who)| format!("{who} {times}x")), Tone::Value),
        ];
        let columns = least.max(COLUMNS);
        rows.push(Row { band: Band::Bars(self.bars(columns)), spans: Vec::new() });
        let labels = ["perf.1pct_low", "perf.01pct_low", "perf.longest"];
        for (i, key) in labels.into_iter().enumerate() {
            let tone = if i < 2 && self.counts.lows.is_some() { Tone::Value } else { Tone::Dim };
            rows.push(line(i18n::text(key), self.counts.lows.map_or("-".into(), |lows| rate_and_time(lows[i])), tone));
        }
        // (By how much one frame differs from the next: a steady rate is near nought.)
        rows.extend(self.counts.uneven.map(|ms| line("Frame pacing", format!("±{ms:.1} ms"), Tone::Value)));
        rows.extend(self.busy.map(|busy| line("GPU", format!("{busy:.0}%"), Tone::Value)));
        if let Some(cpu) = self.counts.cpu {
            rows.push(line("CPU", format!("{:.0}%", cpu.all), Tone::Value));
            rows.push(line("Highest CPU thread", format!("{:.0}%", cpu.most), Tone::Value));
        }
        if let Some(m) = self.memory {
            rows.push(line("RAM used/free", format!("{:.1}/{:.1} GB", gb(m.used), gb(m.free)), Tone::Value));
            rows.push(line("Commit", format!("{:.1} GB", gb(m.committed)), Tone::Value));
        }
        if let Some([own, shared]) = self.card_memory {
            let of = |[used, given]: [u64; 2]| format!("{:.1} / {:.1} GB", gb(used), gb(given));
            let over = |[used, given]: [u64; 2]| if used > given { Tone::Fixed } else { Tone::Value };
            rows.push(line("VRAM", of(own), over(own)));
            if shared[0] >= 1 << 29 {
                rows.push(line(i18n::text("perf.shared"), of(shared), over(shared)));
            }
        }
        // Programs of the card's: those the driver had on disk, and those it had to compile.
        let c = self.compiling;
        rows.push(line("Shader cache H/M", format!("{}/{}", c.from_disk, c.compiled), Tone::Value));
        rows.push(line("Compile jobs/s", format!("{:.1}", self.compiled), Tone::Value));
        let making = c.waiting.min(c.threads);
        rows.push(line("Compile workers", format!("{making}/{}", c.threads), Tone::Value));
        if let Some(m) = self.memory {
            rows.push(line("RAM/commit free MiB", format!("{}/{}", m.free >> 20, m.left >> 20), Tone::Value));
        }
        rows.push(line(i18n::text("perf.pipelines"), (c.from_disk + c.compiled).to_string(), Tone::Value));
        if c.waiting > 0 {
            let detail = i18n::format("perf.compiling_detail", &[&making, &(c.waiting - making)]);
            rows.push(line(i18n::text("perf.compiling"), detail, Tone::Fixed));
        }
        Panel { columns: COLUMNS, rows }.fit(least)
    }

    /// The last second's rate, large, and its frame time; after the rate, in brackets, what the window is given while pictures are generated.
    fn head(&self) -> Vec<Span> {
        let c = &self.counts;
        if c.fps <= 0.0 {
            return vec![span(0, "-", Tone::Dim), span(3, "fps", Tone::Dim)];
        }
        let rate = format!("{:.0}", c.fps);
        let mut after = rate.len() as u16 * 2 + 1;
        let mut head = vec![span(0, rate, Tone::Heading)];
        if c.generation.is_some() {
            let shown = format!("({:.0})", c.screen_fps);
            let width = shown.len() as u16;
            head.push(span(after, shown, Tone::Rgb(GENERATED)));
            after += width + 1;
        }
        head.extend([span(after, "fps", Tone::Dim), right(format!("{:.1} ms", c.frame_ms), Tone::Value)]);
        head
    }

    /// The last frames' times, a bar each: the top is the longest (at least a frame at 30 a second), and one more than half again as long as the one in
    /// the middle is a hitch.
    fn bars(&self, columns: u16) -> Vec<(u8, Tone)> {
        let times = &self.times[self.times.len().saturating_sub(usize::from(columns) * 4)..];
        let mut sorted = times.to_vec();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let top = sorted.last().copied().unwrap_or(0.0).max(1000.0 / 30.0);
        let bar = |&ms: &f32| ((ms / top * 255.0).clamp(0.0, 255.0) as u8, if ms > 1.5 * middle { Tone::Fixed } else { Tone::Value });
        times.iter().map(bar).collect()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn facts() -> Facts {
        let times: Vec<f32> = (0..2000).map(|i| if i % 90 == 0 { 34.0 } else { 20.0 + (i % 7) as f32 * 0.4 }).collect();
        Facts {
            counts: Counts { generation: Some((2, "MVFG")), screen_fps: 94.0, cpu: Some(super::super::cpu::Load { all: 34.0, most: 78.0 }), ..Counts::of(&times, 1000.0) },
            times,
            card: "NVIDIA GeForce RTX 3080 Ti".into(),
            processor: "12th Gen Intel(R) Core(TM) i9-12900K".into(),
            picture: [2560, 1440],
            upscaling: "DLSS Quality".into(),
            busy: Some(97.0),
            memory: Some(Memory { used: 21 << 30, free: 10 << 30, committed: 14 << 30, left: 30 << 30 }),
            card_memory: Some([[9 << 30, 11 << 30], [1 << 30, 15 << 30]]),
            compiling: Compiling { from_disk: 9000, compiled: 41, waiting: 12, threads: 8 },
            compiled: 3.5,
        }
    }

    fn says(panel: &Panel) -> String {
        let row = |row: &Row| row.spans.iter().map(|s| &*s.text).collect::<Vec<_>>().join("|");
        panel.rows.iter().map(row).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_rows_are_those_of_1_0_5() {
        let panel = facts().panel(0);
        let all = says(&panel);
        for line in [
            "Resolution|2560 x 1440", "Upscaling|DLSS Quality", "Frame generation|MVFG 2x", "GPU|97%", "CPU|34%", "Highest CPU thread|78%", "RAM used/free|21.0/10.0 GB", "Commit|14.0 GB",
            "VRAM|9.0 / 11.0 GB", "shared|1.0 / 15.0 GB", "Shader cache H/M|9000/41", "Compile jobs/s|3.5", "Compile workers|8/8",
            "RAM/commit free MiB|10240/30720", "pipelines|9041", "compiling|8 now, 4 queued",
        ] {
            assert!(all.contains(line), "{line} is not in\n{all}");
        }
        assert!(panel.columns > COLUMNS, "the processor's name is longer than that");
        // What nobody knows yet has no number, and nothing is divided by nought.
        let none = says(&Facts::default().panel(0));
        assert!(none.contains("1% low|-") && none.contains("-|fps") && !none.contains("VRAM") && !none.contains("thread"), "{none}");
    }

    #[test]
    fn it_is_drawn_where_there_is_room() {
        let pane = drawn(&facts().panel(0), [2560, 1440], Look::corner(0.75)).unwrap();
        assert_eq!(pane.at, [12, 12]);
        assert!(pane.texels.iter().all(|t| t >> 24 == 255));
        assert!(drawn(&facts().panel(0), [320, 200], Look::corner(0.75)).is_none());
        assert_ne!(processor(), "");
    }

    /// The medium panel in `VOID_F9_SHOT` (a .ppm file), to compare with 1.0.5's.
    #[test]
    #[ignore = "writes a picture; run with VOID_F9_SHOT"]
    fn picture() {
        let Some(path) = std::env::var_os("VOID_F9_SHOT") else { return };
        let pane = drawn(&facts().panel(0), [2560, 1440], Look::corner(1.0)).unwrap();
        let mut ppm = format!("P6\n{} {}\n255\n", pane.size[0], pane.size[1]).into_bytes();
        ppm.extend(pane.texels.iter().flat_map(|t| t.to_be_bytes()[1..].to_vec()));
        std::fs::write(path, ppm).unwrap();
    }
}
