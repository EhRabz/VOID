//! Memory of the card's that the processor writes in place, by NVIDIA's driver: for its cards of which Windows says they have none.
//!
//! Windows offers such heaps (`GPU_UPLOAD`) from Windows 11 24H2 on, and not for every card, however much of the card's memory the processor can
//! reach. NVIDIA's driver makes them where Windows does not (`NvAPI_D3D12_CreateHeap2`), and says how much there is
//! (`NvAPI_D3D12_QueryCpuVisibleVidmem`). It is asked wherever Windows has none: without either, what
//! the processor writes goes to the card by copies (`carry.rs`). (Until 2.0.4 only with a setting,
//! `DARNER_CVV`, which the program that compiles before play did not read.) With Resizable BAR off a card shows up to 256 MiB, which is not enough. From Darner's `nvapi.rs` (GPL-3.0-or-later).
//!
//! `DARNER_PC_RENDER_GPU_UPLOAD=0` does as if Windows had none, to try this on a card that has both; `off` as if the driver had none either, so that all
//! goes by copies (the launcher's "Card memory").
use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, Interface};

use super::driver_profile::{Driver, NVIDIA};

const QUERY: u32 = 0x2632_2bc3;
const CREATE_HEAP: u32 = 0x924b_e9d6;
/// `NV_D3D12_HEAP_FLAG_CPUVISIBLE_VIDMEM`.
const SEEN: u32 = 1;
/// A card shows as much without Resizable BAR.
const LITTLE: u64 = 256 << 20;

/// `NV_HEAP_PARAMS_V1`.
#[repr(C)]
struct Params {
    version: u32,
    flags: u32,
}

const VERSION: u32 = size_of::<Params>() as u32 | 1 << 16;
const _: () = assert!(VERSION == 0x0001_0008);

/// Ordinary memory, which processor and card both see. (The kind that windows' tiles can be, too.)
pub(super) const ORDINARY: D3D12_HEAP_PROPERTIES = D3D12_HEAP_PROPERTIES {
    Type: D3D12_HEAP_TYPE_CUSTOM,
    CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
    MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
    CreationNodeMask: 0,
    VisibleNodeMask: 0,
};

type Query = unsafe extern "C" fn(*mut c_void, *mut u64, *mut u64) -> i32;
type CreateHeap = unsafe extern "C" fn(*mut c_void, *const D3D12_HEAP_DESC, *const Params, *const GUID, *mut *mut c_void) -> i32;

/// How heaps are made, once a card gets them this way.
static MAKES: OnceLock<CreateHeap> = OnceLock::new();
/// How much of it there is, asked again while the game runs ([`left`]).
static ASKS: OnceLock<Query> = OnceLock::new();

/// Not the driver's either: copies.
fn no_driver() -> bool {
    std::env::var("DARNER_PC_RENDER_GPU_UPLOAD").is_ok_and(|v| v.trim() == "off")
}

/// What Windows says of such heaps on this card.
pub(super) fn by_windows(device: &ID3D12Device) -> bool {
    static TAKEN: OnceLock<bool> = OnceLock::new();
    if *TAKEN.get_or_init(|| std::env::var("DARNER_PC_RENDER_GPU_UPLOAD").is_ok_and(|v| matches!(v.trim(), "0" | "off"))) {
        return false;
    }
    let mut said = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
    // SAFETY: a plain query into our own structure.
    let known = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS16, (&raw mut said).cast(), size_of_val(&said) as u32) };
    known.is_ok() && said.GPUUploadHeapSupported.as_bool()
}

/// Whether the processor can write this card's memory in place: by Windows, or by its driver if it is NVIDIA's.
pub(super) fn there(device: &ID3D12Device, vendor: u32) -> bool {
    if by_windows(device) {
        return true;
    }
    if no_driver() {
        tracing::info!("the processor does not write the card's memory in place: \"Card memory\" in the launcher is on Copies");
        return false;
    }
    if vendor != NVIDIA {
        return false;
    }
    match seen(device) {
        Ok(all) if enough(all) => {
            let left = left(device).map_or(0, |(_, left)| left);
            tracing::info!("Windows offers no memory of the card the processor writes in place, though Resizable BAR is on: it comes from NVIDIA's driver, which shows {} MiB of it, {} MiB of them free", all >> 20, left >> 20);
            true
        }
        Ok(all) => {
            tracing::warn!("Resizable BAR is off: the processor sees {} MiB of the card's memory", all >> 20);
            false
        }
        Err(why) => {
            tracing::warn!("Windows offers no memory of the card the processor writes in place, and NVIDIA's driver does not either: {why}");
            false
        }
    }
}

/// Whether heaps can be had, by whichever way the card was chosen with.
pub(super) fn has(device: &ID3D12Device) -> bool {
    MAKES.get().is_some() || by_windows(device)
}

/// For tests: with `DARNER_PC_RENDER_GPU_UPLOAD=0` all of them try the driver's, with `off` they do without any (copies).
#[cfg(test)]
pub(super) fn tried(device: &ID3D12Device) {
    if !by_windows(device) && !no_driver() {
        let _ = seen(device).inspect_err(|why| println!("nothing of the driver's: {why}"));
    }
}

fn enough(all: u64) -> bool {
    all > LITTLE
}

/// How much of the card's memory the driver shows the processor. From here on it can make heaps of it, if that is [`enough`].
fn seen(device: &ID3D12Device) -> Result<u64, String> {
    let driver = Driver::load().map_err(|e| e.0)?;
    // SAFETY: the functions' numbers and types from NVIDIA's header; a live device and two places for the answers.
    unsafe {
        let query: Query = driver.get(QUERY).map_err(|e| e.0)?;
        let makes: CreateHeap = driver.get(CREATE_HEAP).map_err(|e| e.0)?;
        let (mut all, mut free) = (0, 0);
        match query(device.as_raw(), &mut all, &mut free) {
            0 => {
                // (With too little of it none may be made: [`has`] and [`heap`] go by this.)
                if enough(all) {
                    let _ = (MAKES.set(makes), ASKS.set(query));
                }
                Ok(all)
            }
            said => Err(format!("NvAPI_D3D12_QueryCpuVisibleVidmem: {said}")),
        }
    }
}

/// How much of the card's memory the driver shows the processor, and how much of that is free now. `None`: its heaps are not used. (A card may show
/// less than it has, and what finds no room there can only lie somewhere else.)
pub(super) fn left(device: &ID3D12Device) -> Option<(u64, u64)> {
    let (mut all, mut free) = (0, 0);
    // SAFETY: as in [`seen`].
    (unsafe { ASKS.get()?(device.as_raw(), &mut all, &mut free) } == 0).then_some((all, free))
}

/// A heap for buffers in memory of the card's that the processor writes in place: `desc` is one of Windows' own kind. Where there is none it is ordinary
/// memory, which the card reads over the bus.
pub(super) fn heap(device: &ID3D12Device, desc: &D3D12_HEAP_DESC) -> Result<ID3D12Heap, String> {
    if by_windows(device) {
        let mut heap = None;
        // SAFETY: a plain creation.
        unsafe { device.CreateHeap(desc, &mut heap) }.map_err(crate::d3d::err("a heap"))?;
        return heap.ok_or_else(|| "no heap".into());
    }
    let Some(makes) = MAKES.get() else {
        let desc = D3D12_HEAP_DESC { Properties: ORDINARY, ..*desc };
        let mut heap = None;
        // SAFETY: a plain creation.
        unsafe { device.CreateHeap(&desc, &mut heap) }.map_err(crate::d3d::err("a heap of ordinary memory"))?;
        return heap.ok_or_else(|| "no heap of ordinary memory".into());
    };
    let properties = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_CUSTOM,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_COMBINE,
        MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
        ..Default::default()
    };
    let desc = D3D12_HEAP_DESC { Properties: properties, ..*desc };
    let params = Params { version: VERSION, flags: SEEN };
    let mut made = std::ptr::null_mut();
    // SAFETY: a live device and descriptions that live for the call; what comes back is a heap that is ours.
    unsafe {
        match makes(device.as_raw(), &desc, &params, &ID3D12Heap::IID, &mut made) {
            0 if !made.is_null() => Ok(ID3D12Heap::from_raw(made)),
            said => Err(format!("a heap by NvAPI_D3D12_CreateHeap2: {said}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testgpu::Gpu;
    use super::*;

    #[test]
    fn as_much_as_without_resizable_bar_is_too_little() {
        assert_eq!([0, 256 << 20, (256 << 20) + 1, 12 << 30].map(enough), [false, false, true, true]);
    }

    /// (Passes by on a card without it.)
    #[test]
    fn the_drivers_heaps_are_written_by_the_processor_and_read_by_the_card() {
        let Some(gpu) = Gpu::get() else { return };
        let all = match seen(&gpu.device) {
            Ok(all) => all,
            Err(why) => return println!("none here: {why}"),
        };
        println!("the driver shows {} MiB", all >> 20);
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: 4 << 20,
            Alignment: D3D12_DEFAULT_RESOURCE_PLACEMENT_ALIGNMENT.into(),
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS | D3D12_HEAP_FLAG_CREATE_NOT_ZEROED,
            ..Default::default()
        };
        if by_windows(&gpu.device) {
            // (`heap` would go to Windows: the driver's own way is what is tried here.)
            println!("Windows has it too; DARNER_PC_RENDER_GPU_UPLOAD=0 tries the driver's");
            return;
        }
        let heap = heap(&gpu.device, &desc).expect("a heap");
        // SAFETY: a plain question.
        assert_eq!(unsafe { heap.GetDesc() }.SizeInBytes, desc.SizeInBytes);
        let (shown, free) = left(&gpu.device).expect("the driver says how much is free");
        println!("{} MiB of {} are free", free >> 20, shown >> 20);
        assert!(shown == all && free <= all);
    }
}
