//! The game's phone as the renderer sees it: a texture of its own, which the engine draws its phone's screen into before that is part of the world. The
//! picture of an app of ours (`crate::phone`) is copied over what the engine drew there.
//!
//! A script asks for that texture, and `crate::phone::target` hears it: then it is known, whatever its size and format, and the picture is made to fit.
//! Where nothing was heard it is learned while the phone's home screen is drawn anew, by its size and format; where there are two like that, none is
//! written to, and the app is shown over the screen instead.
use std::sync::{Arc, Mutex, PoisonError};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::decode::family;
use super::textures::{Shape, Tex};
use crate::phone::surface::{self, PHONE_H, PHONE_W, Texels};
use crate::phone::{apps, target};
use crate::title::get;

/// What is known of it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Learned {
    /// How often the home screen had been drawn anew.
    since: u64,
    id: Option<u32>,
    /// How sure that is: 0 by its size alone, else by the script that asked for it ([`sure`]).
    sure: u64,
    /// There was another like it.
    two: bool,
}

static KNOWN: Mutex<Learned> = Mutex::new(Learned::NOTHING);

/// The later one of two that scripts asked for, and one in the memory for a phone before all others.
fn sure(asked: &target::Asked) -> u64 {
    u64::from(asked.phones) << 63 | asked.number
}

impl Learned {
    const NOTHING: Learned = Learned { since: 0, id: None, sure: 0, two: false };

    /// The home screen is there, for the `seen`th time, and the engine draws into a texture that may be the phone's. True: that is news.
    fn note(&mut self, seen: u64, id: u32, sure: u64) -> bool {
        if sure < self.sure {
            return false;
        }
        if sure > 0 || self.since != seen {
            let new = self.id != Some(id) || self.two;
            *self = Learned { since: seen, id: Some(id), sure, two: false };
            return new;
        }
        let two = self.id != Some(id) && !self.two;
        self.two |= two;
        two
    }

    fn is(&self, seen: u64, id: u32) -> bool {
        // (The home screen may be drawn anew once more while an app opens.)
        !self.two && self.id == Some(id) && self.since != 0 && (self.sure > 0 || (self.since..=self.since + 2).contains(&seen))
    }
}

/// Whether a texture the engine draws into as `format`, without a depth, may be the phone's by its size.
fn may_be(shape: &Shape, format: u32) -> bool {
    (shape.width, shape.height) == (u64::from(PHONE_W), PHONE_H)
        && format == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB.0 as u32
        && matches!(shape.format, 27..=29)
        && flat(shape)
}

fn flat(shape: &Shape) -> bool {
    shape.dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D.0 as u32 && shape.depth <= 1 && shape.samples == 1
}

/// Whether a texture of this shape, which a script got when it asked for one, can be its phone.
fn is_asked(asked: &target::Asked, shape: &Shape) -> bool {
    (u64::from(asked.size[0]), u32::from(asked.size[1])) == (shape.width, shape.height)
        && flat(shape)
        && (asked.phones || shape.height > shape.width as u32)
        && Texel::of(shape.format).is_some()
}

/// How often the home screen was drawn anew, and whether an app of ours is open.
#[inline]
fn now() -> (u64, bool) {
    #[cfg(test)]
    if let Some(now) = NOW.get() {
        return now;
    }
    (apps::homescreen_seen(), apps::menu_open())
}

// The same for one test, whatever others do.
#[cfg(test)]
thread_local! {
    pub(super) static NOW: std::cell::Cell<Option<(u64, bool)>> = const { std::cell::Cell::new(None) };
}

/// Whether the phone was there at all so far.
#[inline]
pub(super) fn looks() -> bool {
    now().0 != 0
}

/// The engine begins to draw into a texture, through its target view `view` and as `format`; `alone`: into nothing else, a depth neither. True: it is the
/// phone's, and an app of ours goes over it.
///
/// # Safety
/// `view` is a target view of the engine's, alive.
pub(super) unsafe fn drawn_into(view: usize, tex: &Arc<Tex>, format: u32, alone: bool) -> bool {
    // SAFETY: the caller's.
    let asked = target::asked(unsafe { get(view + 8) }).filter(|a| is_asked(a, &tex.title));
    let mine = match asked {
        Some(a) => of_the_phone(tex, sure(&a)),
        None => alone && may_be(&tex.title, format) && of_the_phone(tex, 0),
    };
    if !mine && now().1 && surface::copies() == 0 {
        seen(&tex.title, format, alone);
    }
    mine
}

#[cold]
fn of_the_phone(tex: &Tex, sure: u64) -> bool {
    let (now, open) = now();
    if !surface::on_the_phone() {
        return false;
    }
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    // (What a script asked for is the phone at any time. Another is learned only while the engine's own home screen is there.)
    if (sure > 0 || !open) && known.note(now, tex.id, sure) {
        if known.two {
            tracing::warn!("VOID phone: there are two textures that may be the phone's; an app is shown over the screen");
        } else {
            let (Shape { width, height, format, .. }, how) = (&tex.title, if sure > 0 { "a script asked for it" } else { "by its size" });
            tracing::info!("VOID phone: the phone is tex{}, {width}x{height} of format {format} ({how})", tex.id);
        }
    }
    open && known.is(now, tex.id)
}

/// What else the engine drew into while an app was open and nothing took it, for the log.
static DRAWN: Mutex<Vec<(u64, u32, u32, u32, bool)>> = Mutex::new(Vec::new());

#[cold]
fn seen(shape: &Shape, format: u32, alone: bool) {
    let one = (shape.width, shape.height, shape.format, format, alone);
    let mut all = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);
    if all.len() < 64 && !all.contains(&one) {
        all.push(one);
    }
}

/// An app is open and no texture took its picture: the log says what there was.
pub(crate) fn explain() {
    let asked: Vec<String> =
        target::all().iter().map(|a| format!("{}x{}{}", a.size[0], a.size[1], if a.phones { " in the phone's memory" } else { "" })).collect();
    let mut drawn = std::mem::take(&mut *DRAWN.lock().unwrap_or_else(PoisonError::into_inner));
    drawn.sort_unstable();
    let drawn: Vec<String> =
        drawn.iter().map(|(w, h, f, v, alone)| format!("{w}x{h} f{f}/{v}{}", if *alone { "" } else { " with others" })).collect();
    let known = *KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    tracing::warn!("VOID phone: no phone to draw on; known: {known:?}; scripts asked for: [{}]; drawn into: [{}]", asked.join(", "), drawn.join(", "));
}

/// How a texel of the phone's lies in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Texel {
    Rgba,
    Bgra,
    /// Ten bits a colour.
    Ten,
    /// Halves, of light and not of what the eye sees.
    Half,
}

impl Texel {
    fn of(format: u32) -> Option<Texel> {
        Some(match family(format) {
            27 => Texel::Rgba,
            90 | 92 => Texel::Bgra,
            23 => Texel::Ten,
            9 => Texel::Half,
            _ => return None,
        })
    }
    fn bytes(self) -> u32 {
        if self == Texel::Half { 8 } else { 4 }
    }
    fn put(self, out: &mut [u8], [r, g, b, a]: [u8; 4]) {
        match self {
            Texel::Rgba => out.copy_from_slice(&[r, g, b, a]),
            Texel::Bgra => out.copy_from_slice(&[b, g, r, a]),
            Texel::Ten => {
                let ten = |v: u8| u32::from(v) << 2 | u32::from(v) >> 6;
                out.copy_from_slice(&(ten(r) | ten(g) << 10 | ten(b) << 20 | u32::from(a >> 6) << 30).to_le_bytes());
            }
            Texel::Half => {
                for (out, v) in out.chunks_exact_mut(2).zip([light(r), light(g), light(b), f32::from(a) / 255.0]) {
                    out.copy_from_slice(&half(v).to_le_bytes());
                }
            }
        }
    }
}

/// The light of an sRGB value, 0 to 1.
fn light(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// A number from 0 to 1 in 16 bits (what is too small for that is 0).
fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let power = (bits >> 23) as i32 - 112;
    if power <= 0 { 0 } else { ((power as u32) << 10 | bits >> 13 & 0x3ff) as u16 }
}

/// The picture as it is copied into the phone's texture: its rows, and how they lie.
pub(super) struct Fitted {
    of: Arc<Texels>,
    format: DXGI_FORMAT,
    pub(super) bytes: Vec<u8>,
    pub(super) footprint: D3D12_SUBRESOURCE_FOOTPRINT,
}

impl Fitted {
    /// `format`: the texture's on the card.
    fn new(of: Arc<Texels>, format: DXGI_FORMAT, [w, h]: [u32; 2]) -> Option<Fitted> {
        let texel = Texel::of(format.0 as u32)?;
        // (A footprint has no typeless format.)
        let typed = match format {
            DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_FORMAT_B8G8R8X8_TYPELESS => DXGI_FORMAT_B8G8R8X8_UNORM,
            DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
            DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
            f => f,
        };
        let one = texel.bytes() as usize;
        let pitch = (w * texel.bytes()).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let mut bytes = vec![0; pitch as usize * h as usize];
        // Where a texel's middle lies among the picture's: the one before, and how much of the next in 256.
        let along = |to: u32, of: u32| -> Vec<(usize, usize, u32)> {
            let place = |i: u32| (((2 * u64::from(i) + 1) * u64::from(of) * 128 / u64::from(to)) as i64 - 128).max(0) as u32;
            (0..to).map(place).map(|p| ((p >> 8).min(of - 1) as usize, ((p >> 8) + 1).min(of - 1) as usize, p & 255)).collect()
        };
        let (across, down) = (along(w, PHONE_W), along(h, PHONE_H));
        for (row, &(y, below, dy)) in bytes.chunks_exact_mut(pitch as usize).zip(&down) {
            let [y, below] = [y, below].map(|y| &of[y * PHONE_W as usize..][..PHONE_W as usize]);
            for (out, &(x, next, dx)) in row.chunks_exact_mut(one).zip(&across) {
                let t = if dx | dy == 0 {
                    y[x]
                } else {
                    std::array::from_fn(|c| {
                        let mix = |row: &[[u8; 4]]| u32::from(row[x][c]) * (256 - dx) + u32::from(row[next][c]) * dx;
                        ((mix(y) * (256 - dy) + mix(below) * dy + (1 << 15)) >> 16) as u8
                    })
                };
                texel.put(out, t);
            }
        }
        Some(Fitted { of, format, bytes, footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: typed, Width: w, Height: h, Depth: 1, RowPitch: pitch } })
    }
}

/// The app's picture for a copy into the phone's texture. (A menu's stays the same for long, and a texture is drawn into more than once in a frame.)
pub(super) fn picture_for(tex: &Tex) -> Option<Arc<Fitted>> {
    static LAST: Mutex<Option<Arc<Fitted>>> = Mutex::new(None);
    // SAFETY: a plain question about a live texture.
    let desc = unsafe { tex.resource.GetDesc() };
    let size = [u32::try_from(desc.Width).ok()?, desc.Height];
    let of = surface::picture()?;
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(last) =
        last.as_ref().filter(|l| Arc::ptr_eq(&l.of, &of) && l.format == desc.Format && [l.footprint.Width, l.footprint.Height] == size)
    {
        return Some(last.clone());
    }
    let new = Arc::new(Fitted::new(of, desc.Format, size)?);
    *last = Some(new.clone());
    Some(new)
}

pub(super) fn copied() {
    if surface::copied() == 0 {
        tracing::info!("VOID phone: an app is on the phone");
    }
}

/// Nothing is known any more.
#[cfg(test)]
pub(super) fn forget() {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = Learned::NOTHING;
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Shape = Shape { dimension: 3, width: 512, height: 1024, depth: 1, mips: 1, format: 27, samples: 1, flags: 0 };

    #[test]
    fn the_phone_is_known_by_its_size_while_its_home_screen_is_there() {
        assert!(may_be(&PHONE, 29));
        assert!(!may_be(&PHONE, 28));
        assert!(!may_be(&Shape { width: 1024, height: 512, ..PHONE }, 29));
        assert!(!may_be(&Shape { format: 87, ..PHONE }, 29));
    }

    #[test]
    fn what_a_script_asked_for_may_have_any_size_and_format() {
        let asked = |w, h, phones| target::Asked { size: [w, h], phones, number: 1 };
        for format in [28, 29, 87, 91, 24, 10] {
            assert!(is_asked(&asked(720, 1440, false), &Shape { width: 720, height: 1440, format, ..PHONE }), "{format}");
        }
        assert!(!is_asked(&asked(720, 1440, false), &PHONE), "another texture at the same address");
        assert!(!is_asked(&asked(1024, 512, false), &Shape { width: 1024, height: 512, ..PHONE }), "a television");
        assert!(is_asked(&asked(512, 512, true), &Shape { height: 512, ..PHONE }));
        assert!(!is_asked(&asked(512, 1024, true), &Shape { format: 98, ..PHONE }) && !is_asked(&asked(512, 1024, true), &Shape { samples: 4, ..PHONE }));
    }

    #[test]
    fn of_two_like_it_none_is_written_to() {
        let mut known = Learned::NOTHING;
        assert!(!known.is(0, 7));
        assert!(known.note(1, 7, 0));
        assert!(!known.note(1, 7, 0) && known.is(1, 7) && known.is(3, 7) && !known.is(4, 7) && !known.is(1, 8));
        assert!(known.note(1, 8, 0));
        assert!(!known.is(1, 7) && !known.is(1, 8));
        // The home screen again: it is learned anew.
        assert!(known.note(2, 8, 0));
        assert!(known.is(2, 8) && !known.note(3, 8, 0));
        // A script's comes before, however often the home screen is drawn, until there is a later one; one in the phone's memory before all.
        assert!(known.note(3, 9, 1) && !known.note(3, 8, 0) && !known.note(4, 8, 0) && known.is(90, 9));
        assert!(known.note(4, 10, 2) && !known.note(4, 9, 1) && known.is(4, 10) && !known.is(4, 9));
        assert!(known.note(5, 11, 1 << 63 | 1) && !known.note(5, 12, 3) && known.is(5, 11));
    }

    #[test]
    fn a_picture_is_made_to_fit() {
        // Red to the right, green down.
        let of: Arc<Texels> = Arc::new((0..PHONE_W * PHONE_H).map(|i| [(i % PHONE_W / 2) as u8, (i / PHONE_W / 4) as u8, 40, 255]).collect());
        let same = Fitted::new(of.clone(), DXGI_FORMAT_R8G8B8A8_TYPELESS, [PHONE_W, PHONE_H]).unwrap();
        assert!(same.footprint.Format == DXGI_FORMAT_R8G8B8A8_UNORM && same.bytes.chunks(4).zip(of.iter()).all(|(a, b)| a == b));
        for [w, h] in [[720, 1440], [1024, 2048], [300, 600]] {
            let f = Fitted::new(of.clone(), DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, [w, h]).unwrap();
            assert!(f.footprint.RowPitch >= 4 * w && f.footprint.RowPitch % 256 == 0 && f.bytes.len() == (f.footprint.RowPitch * h) as usize);
            for (x, y) in [(0, 0), (w / 3, h / 2), (w - 1, h - 1)] {
                let at = (y * f.footprint.RowPitch + 4 * x) as usize;
                let want = [40, (y * 256 / h) as i32, (x * 256 / w) as i32, 255];
                assert!(f.bytes[at..at + 4].iter().zip(want).all(|(&a, b)| (i32::from(a) - b).abs() <= 1), "{w}x{h} at {x},{y}: {:?}, not {want:?}", &f.bytes[at..at + 4]);
            }
        }
        assert!(Fitted::new(of, DXGI_FORMAT_BC7_UNORM, [PHONE_W, PHONE_H]).is_none());
    }

    #[test]
    fn texels_lie_as_the_format_says() {
        let put = |t: Texel, v| {
            let mut out = vec![0; t.bytes() as usize];
            t.put(&mut out, v);
            out
        };
        assert_eq!(put(Texel::Bgra, [1, 2, 3, 4]), [3, 2, 1, 4]);
        assert_eq!(put(Texel::Ten, [255, 0, 128, 255]), (0x3ffu32 | 514 << 20 | 3 << 30).to_le_bytes());
        assert_eq!(put(Texel::Half, [255, 0, 188, 255])[..4], [0x00, 0x3c, 0, 0]);
        assert_eq!([half(1.0), half(0.5), half(0.25), half(0.0)], [0x3c00, 0x3800, 0x3400, 0]);
        assert!((light(188) - 0.5).abs() < 0.01);
    }
}
