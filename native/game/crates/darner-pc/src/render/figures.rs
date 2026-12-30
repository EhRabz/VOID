//! What the renderer knows of itself that the player's panel of figures shows (`crate::panels::f9`). Asked four times a second while that is open.
use std::sync::OnceLock;

use windows::Win32::Graphics::Dxgi::*;

use super::{card, hdr, hooks, reflex, upscaler};

/// Pipelines: those the driver had on disk, those it had to compile, those asked for and not made yet, and the threads that make them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Compiling {
    pub(crate) from_disk: u64,
    pub(crate) compiled: u64,
    pub(crate) waiting: u64,
    pub(crate) threads: u64,
}

pub(crate) fn compiling() -> Compiling {
    hooks::compiling().unwrap_or_default()
}

/// What the picture is made with.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Made {
    /// The upscaler in the place of the engine's own and the size the engine draws in for it.
    pub(crate) upscaler: Option<(&'static str, [u32; 2])>,
    pub(crate) hdr: bool,
    /// 0: off, 1: on, 2: with the card at its highest clock.
    pub(crate) reflex: u8,
    pub(crate) rays: bool,
}

/// For a picture of this size.
pub(crate) fn made(size: [u32; 2]) -> Made {
    Made { upscaler: upscaler::draws_for(size), hdr: hdr::on(), reflex: reflex::now(), rays: hooks::rays() }
}

fn adapter() -> Option<&'static IDXGIAdapter3> {
    static ADAPTER: OnceLock<Option<IDXGIAdapter3>> = OnceLock::new();
    let device = &card::get()?.device;
    let find = || {
        // SAFETY: plain creations and questions.
        unsafe { CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?.EnumAdapterByLuid(device.GetAdapterLuid()).ok() }
    };
    ADAPTER.get_or_init(find).as_ref()
}

/// What the game has, and what Windows gives it: of the card's own memory, and of the PC's that the card reads.
pub(crate) fn memory() -> Option<[[u64; 2]; 2]> {
    let of = |kind| {
        let mut said = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        // SAFETY: a plain question, with room for the answer.
        unsafe { adapter()?.QueryVideoMemoryInfo(0, kind, &mut said) }.ok()?;
        Some([said.CurrentUsage, said.Budget])
    };
    Some([of(DXGI_MEMORY_SEGMENT_GROUP_LOCAL)?, of(DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL)?])
}

/// The numbers of the card's maker, of the card and of who built it, by which others know it too.
pub(crate) fn card_ids() -> Option<(u32, u32, u32)> {
    // SAFETY: a plain question.
    let said = unsafe { adapter()?.GetDesc1() }.ok()?;
    Some((said.VendorId, said.DeviceId, said.SubSysId))
}

/// The card's name as Windows has it.
pub(crate) fn card_name() -> Option<String> {
    // SAFETY: a plain question.
    let said = unsafe { adapter()?.GetDesc1() }.ok()?;
    Some(String::from_utf16_lossy(said.Description.split(|&c| c == 0).next()?))
}

/// [`hooks::kept`] and [`hooks::drawn`] of a renderer.
impl super::recorder::Renderer {
}
