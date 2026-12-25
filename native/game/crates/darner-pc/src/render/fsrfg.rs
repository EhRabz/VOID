//! AMD's FSR frame generation: a generator beside NVIDIA's ([`super::dlssg`]) and VOID's own ([`super::mvfg`]), by the library the upscaler comes from
//! ([`super::fsr`]). It makes one picture to each of the engine's, on any card the library knows.
//!
//! It is driven by hand (AMD's guide, "Dispatch frame generation"): AMD's own swap chain is not made, since `screen_generated.rs` shows the pictures.
//! Of a frame it is told by three calls in one list: the configuration; the preparation with its depth, movements and camera; and the generation, with
//! the picture in and the one before it out. The three name one number, one more than the last frame's. From the Classic engine's `fsrfg.rs`
//! (GPL-3.0-or-later).
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::fsr::{self, Backend, Header, NONE, Named, alone};
use super::generate::{Inputs, View};

pub(super) const CREATE: u64 = 0x2_0001;
const CONFIGURE: u64 = 0x2_0002;
const GENERATE: u64 = 0x2_0003;
const PREPARE: u64 = 0x2_000C;
const VERSION: u64 = 0x2_000E;

/// `FfxApiCreateContextFramegenerationFlags`.
const MOTION_VECTORS_AT_OUTPUT: u32 = 1 << 1;
const MOTION_VECTORS_JITTERED: u32 = 1 << 2;
const DEPTH_INVERTED: u32 = 1 << 3;
const HIGH_DYNAMIC_RANGE: u32 = 1 << 5;

/// `FFX_FRAMEGENERATION_FLAG_NO_SWAPCHAIN_CONTEXT_NOTIFY`.
const NO_SWAP_CHAIN: u32 = 1 << 3;

/// `FFX_FRAMEGENERATION_VERSION`: the headers these descriptions are from
/// (4.0.2).
const HEADERS_VERSION: u32 = (4 << 22) | 2;

/// `FfxApiBackbufferTransferFunction`.
const TRANSFER_SRGB: u32 = 0;
const TRANSFER_SCRGB: u32 = 2;

/// `ffxCreateContextDescFrameGeneration`.
#[repr(C)]
struct CreateDesc {
    header: Header,
    flags: u32,
    display: [u32; 2],
    max_render: [u32; 2],
    format: u32,
}

/// `ffxCreateContextDescFrameGenerationVersion`.
#[repr(C)]
struct CreateVersion {
    header: Header,
    version: u32,
}

/// `ffxConfigureDescFrameGeneration`.
#[repr(C)]
struct Configure {
    header: Header,
    swap_chain: *mut c_void,
    present_callback: *const c_void,
    present_callback_context: *mut c_void,
    generation_callback: *const c_void,
    generation_callback_context: *mut c_void,
    enabled: bool,
    allow_async: bool,
    hudless: Named,
    flags: u32,
    only_generated: bool,
    rect: [i32; 4],
    frame: u64,
}

/// `ffxDispatchDescFrameGenerationPrepareV2`.
#[repr(C)]
struct Prepare {
    header: Header,
    frame: u64,
    flags: u32,
    list: *mut c_void,
    render: [u32; 2],
    jitter: [f32; 2],
    vectors_scale: [f32; 2],
    frame_ms: f32,
    reset: bool,
    near: f32,
    far: f32,
    fov: f32,
    meters: f32,
    depth: Named,
    vectors: Named,
    position: [f32; 3],
    up: [f32; 3],
    right: [f32; 3],
    forward: [f32; 3],
}

/// `ffxDispatchDescFrameGeneration`.
#[repr(C)]
struct Generate {
    header: Header,
    list: *mut c_void,
    picture: Named,
    outputs: [Named; 4],
    count: u32,
    reset: bool,
    transfer: u32,
    luminance: [f32; 2],
    rect: [i32; 4],
    frame: u64,
}

// The headers' layouts on x64.
const _: () = {
    assert!(size_of::<CreateDesc>() == 40);
    assert!(size_of::<Configure>() == 144);
    assert!(size_of::<Prepare>() == 232);
    assert!(size_of::<Generate>() == 312);
};

/// What a context is made for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Marks(u32);

impl Marks {
    pub(super) fn of(inputs: &Inputs, output: [u32; 2], format: DXGI_FORMAT) -> Marks {
        let said = &inputs.said;
        let all = [
            (said.inverted, DEPTH_INVERTED),
            (said.vectors_jittered, MOTION_VECTORS_JITTERED),
            (said.vectors_size == output && said.vectors_size != said.render, MOTION_VECTORS_AT_OUTPUT),
            (format == DXGI_FORMAT_R16G16B16A16_FLOAT, HIGH_DYNAMIC_RANGE),
        ];
        Marks(all.into_iter().filter(|(on, _)| *on).map(|(_, mark)| mark).sum())
    }
}

/// A context of the library's, used by one thread at a time (whoever holds the window's lock).
pub(super) struct Context {
    handle: *mut c_void,
    next: AtomicU64,
}

// SAFETY: the library's name for something; see above.
unsafe impl Send for Context {}
// SAFETY: as above.
unsafe impl Sync for Context {}

impl Drop for Context {
    /// (Only when the card is through with all it recorded.)
    fn drop(&mut self) {
        if let Some(library) = fsr::library() {
            // SAFETY: made by the library, and nobody uses it any more.
            unsafe { (library.destroy)(&mut self.handle, std::ptr::null()) };
        }
    }
}

/// What one picture is made of.
pub(super) struct Work<'a> {
    pub(super) swap_chain: *mut c_void,
    /// The engine's picture without the interface, and where the made one goes.
    pub(super) picture: &'a ID3D12Resource,
    pub(super) into: &'a ID3D12Resource,
    pub(super) size: [u32; 2],
    pub(super) format: DXGI_FORMAT,
    pub(super) inputs: &'a Inputs,
    pub(super) view: &'a View,
    pub(super) milliseconds: f32,
    pub(super) reset: bool,
}

impl Context {
    /// For pictures of `size` and `format`, of frames drawn at `render` at the most.
    pub(super) fn make(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT, render: [u32; 2], marks: Marks) -> Result<Context, String> {
        let library = fsr::library().ok_or("AMD's library is not there")?;
        let mut backend = Backend { header: alone(fsr::BACKEND), device: device.as_raw() };
        let mut version = CreateVersion { header: Header { kind: VERSION, next: &mut backend.header }, version: HEADERS_VERSION };
        let mut desc =
            CreateDesc { header: Header { kind: CREATE, next: &mut version.header }, flags: marks.0, display: size, max_render: render, format: fsr::number(format) };
        let mut handle = std::ptr::null_mut();
        // SAFETY: a chain of our descriptions, there for the call.
        let said = unsafe { (library.create)(&mut handle, &mut desc.header, std::ptr::null()) };
        if said != 0 || handle.is_null() {
            return Err(format!("FSR's is refused for {size:?}, drawn at {render:?} ({said})"));
        }
        tracing::info!("frame generation: FSR's is made for {size:?}, format {}, drawn at {render:?}, marks {:#x}", format.0, marks.0);
        Ok(Context { handle, next: AtomicU64::new(0) })
    }

    /// Records the picture between the frame before and this one.
    ///
    /// # Safety
    /// `list` is open; the textures are at home, and live, as does this, until it has run. (The library turns them with barriers of the older kind,
    /// which may only follow ours, and ours them, where a texture is at home.)
    pub(super) unsafe fn record(&self, list: &ID3D12GraphicsCommandList7, work: &Work) -> Result<(), String> {
        let library = fsr::library().ok_or("AMD's library is not there")?;
        let frame = self.next.fetch_add(1, Relaxed);
        let rect = [0, 0, work.size[0] as i32, work.size[1] as i32];
        let (said, mut handle) = (&work.inputs.said, self.handle);
        let went = |what: &str, code: u32| if code == 0 { Ok(()) } else { Err(format!("FSR refuses {what} ({code})")) };
        let configure = Configure {
            header: alone(CONFIGURE),
            swap_chain: work.swap_chain,
            present_callback: std::ptr::null(),
            present_callback_context: std::ptr::null_mut(),
            generation_callback: std::ptr::null(),
            generation_callback_context: std::ptr::null_mut(),
            enabled: true,
            allow_async: false,
            hudless: NONE,
            flags: NO_SWAP_CHAIN,
            only_generated: false,
            rect,
            frame,
        };
        // SAFETY: a context the library made, and a description that is there for the call.
        went("its configuration", unsafe { (library.configure)(&mut handle, &configure.header) })?;
        let [right, up, forward, position] = work.view.axes();
        let prepare = Prepare {
            header: alone(PREPARE),
            frame,
            flags: NO_SWAP_CHAIN,
            list: list.as_raw(),
            render: said.render,
            jitter: said.jitter,
            vectors_scale: said.vectors_scale.map(|v| if v == 0.0 { 1.0 } else { v }),
            frame_ms: work.milliseconds,
            reset: work.reset,
            near: said.planes[0],
            far: said.planes[1],
            fov: said.fov,
            // (The library's own unit.)
            meters: 0.0,
            depth: fsr::describe(&work.inputs.copies.depth, fsr::HOME),
            vectors: fsr::describe(&work.inputs.copies.vectors, fsr::HOME),
            position,
            up,
            right,
            forward,
        };
        // SAFETY: as above; an open list and live textures.
        went("a frame", unsafe { (library.dispatch)(&mut handle, &prepare.header) })?;
        let mut outputs = [NONE; 4];
        outputs[0] = fsr::describe(work.into, fsr::HOME);
        let hdr = work.format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        let generate = Generate {
            header: alone(GENERATE),
            list: list.as_raw(),
            picture: fsr::describe(work.picture, fsr::HOME),
            outputs,
            count: 1,
            reset: work.reset,
            // (scRGB's 1 is 80 nits: from 0 to 80 its values stay as they are.)
            transfer: if hdr { TRANSFER_SCRGB } else { TRANSFER_SRGB },
            luminance: if hdr { [0.0, 80.0] } else { [0.0, 0.0] },
            rect,
            frame,
        };
        // SAFETY: as above.
        went("a picture", unsafe { (library.dispatch)(&mut handle, &generate.header) })
    }
}
