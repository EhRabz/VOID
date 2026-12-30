//! Whether a card of this PC can draw what the native program asks of it, before anything is made for it: the same questions as the program's own
//! (`game/`'s `render/card.rs`), asked in a process of its own (`void-native card`), so that a driver that fails here ends
//! nobody else.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{Interface, s, w};

const CAN: &str = "card: ";
const CANNOT: &str = "no card: ";
/// The line of what was measured of Resizable BAR.
const REACH: &str = "reach: ";
/// The line that is there where the processor does not write the card's memory in place, and why.
const COPIES: &str = "copies: ";
/// `off` in it: the player wants copies (the launcher's "Card memory"; `render/cvv.rs` in `game/` reads the same).
const CHOSEN: &str = "DARNER_PC_RENDER_GPU_UPLOAD";
/// Without Resizable BAR the processor reaches so much of a card's memory.
const LITTLE: u64 = 256 << 20;
const PATIENCE: Duration = Duration::from_secs(30);

/// What the card said.
pub(super) struct Said {
    /// The card the native program would take, with its driver's version. `Err`: there is none, and what each lacks.
    pub(super) card: Result<String>,
    /// How much of its memory the processor reaches, as it was measured.
    pub(super) reach: Option<String>,
    /// What the processor writes goes to the card by copies: why, and what a player can do about it.
    pub(super) copies: Option<String>,
}

pub(super) fn ask() -> Result<Said> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut other = Command::new(std::env::current_exe()?);
    other.arg("card").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    let mut other = other.spawn().context("asking the graphics card")?;
    let began = Instant::now();
    let ended = loop {
        if let Some(ended) = other.try_wait()? {
            break ended;
        }
        if began.elapsed() > PATIENCE {
            let _ = other.kill();
            let _ = other.wait();
            bail!("the graphics card did not say what it can do within {} s", PATIENCE.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut said = String::new();
    other.stdout.take().context("what the card said")?.read_to_string(&mut said)?;
    let Some(card) = read(&said) else { bail!("the graphics card could not be asked ({ended})") };
    let line = |what: &str| said.lines().find_map(|line| line.strip_prefix(what)).map(|rest| rest.trim().to_owned());
    Ok(Said { card, reach: line(REACH), copies: line(COPIES) })
}

/// What the answer ends with: the kind of card its programs are made for (`darner_pack::Card`).
const KIND: &str = ", programs for ";

/// The kind of card in what [`ask`] says.
pub(super) fn kind(card: &str) -> &str {
    card.rsplit_once(KIND).map_or("", |c| c.1)
}

/// The kind of a card, by its maker's number and the most lanes of a wave it runs, as the converter is told.
fn kind_of(maker: u32, device: &ID3D12Device) -> darner_pack::Card {
    let mut waves = D3D12_FEATURE_DATA_D3D12_OPTIONS1::default();
    // SAFETY: a structure of the size the query writes. Where the device does not know it, it stays at nought.
    let known = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS1, (&raw mut waves).cast(), size_of_val(&waves) as u32) }.is_ok();
    darner_pack::Card { nvidia: maker == 0x10de, amd: maker == 0x1002, lanes: if known { waves.WaveLaneCountMax } else { 32 } }
}

fn read(said: &str) -> Option<Result<String>> {
    said.lines().find_map(|line| {
        let can = line.strip_prefix(CAN).map(|card| Ok(card.trim().to_owned()));
        can.or_else(|| line.strip_prefix(CANNOT).map(|why| Err(anyhow::anyhow!("{}", why.trim()))))
    })
}

/// The answer, as the lines [`ask`] reads.
pub(super) fn look() -> String {
    let mut told = Told::default();
    let card = match find(&mut told) {
        Ok(card) => format!("{CAN}{card}"),
        Err(why) => format!("{CANNOT}{why}"),
    };
    let line = |what: &str, text: Option<String>| text.map_or(String::new(), |text| format!("{what}{text}\n"));
    line(REACH, told.reach) + &line(COPIES, told.copies) + &card
}

/// How much of a card's memory the processor reaches. (`render/cvv.rs` in `game/` goes by the same two.)
#[derive(Debug, PartialEq)]
enum Reach {
    /// Windows offers it. (With as much as NVIDIA's driver measures.)
    Windows(Option<u64>),
    /// Windows does not, NVIDIA's driver does.
    Driver(u64),
    /// Resizable BAR is off, or the card has none.
    Little(u64),
    /// Neither does, and nothing could be measured: why.
    Unknown(String),
    /// Windows does not offer it on a card of another maker.
    Refused,
}

impl Reach {
    fn of(windows: bool, vendor: u32, measured: impl FnOnce() -> Result<u64, String>) -> Reach {
        match (windows, (vendor == NVIDIA).then(measured)) {
            (true, all) => Reach::Windows(all.and_then(Result::ok)),
            (false, Some(Ok(all))) if all > LITTLE => Reach::Driver(all),
            (false, Some(Ok(all))) => Reach::Little(all),
            (false, Some(Err(why))) => Reach::Unknown(why),
            (false, None) => Reach::Refused,
        }
    }

    fn is_enough(&self) -> bool {
        matches!(self, Reach::Windows(_) | Reach::Driver(_))
    }

    /// For the log and the reports; `card`: the bytes the card has.
    fn told(&self, card: u64) -> String {
        let (mib, card) = (|bytes: u64| bytes >> 20, card >> 20);
        match self {
            Reach::Windows(Some(all)) => format!("on, the processor reaches {} of the card's {card} MiB, through Windows", mib(*all)),
            Reach::Windows(None) => "on, through Windows".into(),
            Reach::Driver(all) => format!("on, the processor reaches {} of the card's {card} MiB, through NVIDIA's driver because Windows does not offer it", mib(*all)),
            Reach::Little(all) => format!("off, the processor reaches only {} of the card's {card} MiB", mib(*all)),
            Reach::Unknown(why) => format!("not known, Windows does not offer it and NVIDIA's driver gives no answer ({why})"),
            Reach::Refused => "not offered by Windows".into(),
        }
    }

    /// What a player can do about it.
    fn advice(&self) -> &'static str {
        match self {
            Reach::Windows(_) | Reach::Driver(_) => "",
            Reach::Little(_) => "Resizable BAR is off. For more speed turn on Resizable BAR and Above 4G Decoding in the PC's BIOS. NVIDIA cards before the RTX 30 series do not have it",
            Reach::Unknown(_) => "Resizable BAR could not be checked. For more speed update NVIDIA's driver, and check that Resizable BAR is on in the PC's BIOS",
            Reach::Refused => "Windows does not offer Resizable BAR for this card. For more speed turn it on in the PC's BIOS (Smart Access Memory). If it is on, update Windows 11 to 24H2 or newer and the card's driver",
        }
    }
}

/// How much of the card's memory the processor reaches, by NVIDIA's driver (`NvAPI_D3D12_QueryCpuVisibleVidmem`).
fn measured(device: &ID3D12Device) -> Result<u64, String> {
    type Begin = unsafe extern "C" fn() -> i32;
    type Query = unsafe extern "C" fn(*mut std::ffi::c_void, *mut u64, *mut u64) -> i32;
    // SAFETY: the driver's library from Windows' folder, for good. Its one export gives its functions by their numbers, which have these types in
    // NVIDIA's header; a live device and two places for the answers.
    unsafe {
        let library = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(|e| format!("nvapi64.dll: {e}"))?;
        let get = GetProcAddress(library, s!("nvapi_QueryInterface")).ok_or("nvapi64.dll has no nvapi_QueryInterface")?;
        let get = std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn(u32) -> *const std::ffi::c_void>(get);
        let (begin, query) = (get(0x0150_e828), get(0x2632_2bc3));
        if begin.is_null() || query.is_null() {
            return Err("the driver is too old to say".into());
        }
        let (begin, query) = (std::mem::transmute::<*const std::ffi::c_void, Begin>(begin), std::mem::transmute::<*const std::ffi::c_void, Query>(query));
        let said = begin();
        if said != 0 {
            return Err(format!("NvAPI_Initialize: {said}"));
        }
        let (mut all, mut free) = (0, 0);
        match query(device.as_raw(), &mut all, &mut free) {
            0 => Ok(all),
            said => Err(format!("NvAPI_D3D12_QueryCpuVisibleVidmem: {said}")),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Can {
    model: i32,
    binding: i32,
    tiles: i32,
    mesh: i32,
    rays: i32,
    barriers: bool,
    /// What Windows says of memory of the card's that the processor writes. (Faster with it; the native program does without.)
    in_place: bool,
}

impl Can {
    fn of(device: &ID3D12Device) -> Can {
        /// Noughts where the device does not know the group.
        ///
        /// # Safety
        /// `T` is the structure for `group`.
        unsafe fn asked<T: Default>(device: &ID3D12Device, group: D3D12_FEATURE, mut said: T) -> T {
            // SAFETY: the caller's: a structure of the size the query writes.
            let known = unsafe { device.CheckFeatureSupport(group, (&raw mut said).cast(), size_of::<T>() as u32) }.is_ok();
            if known { said } else { T::default() }
        }
        // SAFETY: plain queries, each with the structure it is for.
        unsafe {
            let model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_6 };
            let plain = asked(device, D3D12_FEATURE_D3D12_OPTIONS, D3D12_FEATURE_DATA_D3D12_OPTIONS::default());
            Can {
                model: asked(device, D3D12_FEATURE_SHADER_MODEL, model).HighestShaderModel.0,
                binding: plain.ResourceBindingTier.0,
                tiles: plain.TiledResourcesTier.0,
                mesh: asked(device, D3D12_FEATURE_D3D12_OPTIONS7, D3D12_FEATURE_DATA_D3D12_OPTIONS7::default()).MeshShaderTier.0,
                rays: asked(device, D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS5::default()).RaytracingTier.0,
                barriers: asked(device, D3D12_FEATURE_D3D12_OPTIONS12, D3D12_FEATURE_DATA_D3D12_OPTIONS12::default()).EnhancedBarriersSupported.as_bool(),
                in_place: asked(device, D3D12_FEATURE_D3D12_OPTIONS16, D3D12_FEATURE_DATA_D3D12_OPTIONS16::default()).GPUUploadHeapSupported.as_bool(),
            }
        }
    }

    fn lacks(self) -> Vec<&'static str> {
        [
            (self.model >= D3D_SHADER_MODEL_6_6.0, "shader model 6.6"),
            (self.binding >= D3D12_RESOURCE_BINDING_TIER_3.0, "resource binding tier 3"),
            (self.tiles >= D3D12_TILED_RESOURCES_TIER_2.0, "tiled resources tier 2"),
            (self.mesh >= D3D12_MESH_SHADER_TIER_1.0, "mesh shaders"),
            (self.rays >= D3D12_RAYTRACING_TIER_1_1.0, "ray tracing 1.1"),
            (self.barriers, "enhanced barriers"),
        ]
        .into_iter()
        .filter_map(|(can, what)| (!can).then_some(what))
        .collect()
    }
}

const NVIDIA: u32 = 0x10de;

/// Why a card that can do the rest gets what the processor writes by copies. `None`: the processor writes there itself.
fn by_copies(reach: &Reach, chosen: bool) -> Option<&'static str> {
    if chosen { Some("Card memory is set to Copies in the launcher") } else { (!reach.is_enough()).then(|| reach.advice()) }
}

/// What was measured of the card that [`find`] says, or of the first that cannot.
#[derive(Default)]
struct Told {
    reach: Option<String>,
    copies: Option<String>,
}

/// The first card that can do all of it, in the order the native program looks at them.
fn find(told: &mut Told) -> Result<String, String> {
    let chosen = std::env::var(CHOSEN).is_ok_and(|v| v.trim() == "off");
    let mut refused = Vec::new();
    // SAFETY: plain creations and queries.
    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(|e| format!("Windows lists no graphics cards: {e}"))?;
        let all = (0..).map_while(|i| factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).ok());
        for card in all {
            let Ok(said) = card.GetDesc1() else { continue };
            if said.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let name = String::from_utf16_lossy(&said.Description).trim_end_matches('\0').trim().to_owned();
            let mut device: Option<ID3D12Device> = None;
            let made = D3D12CreateDevice(&card, D3D_FEATURE_LEVEL_12_0, &mut device);
            let Some(device) = made.ok().and(device) else {
                refused.push(format!("{name} makes no Direct3D 12 device"));
                continue;
            };
            let can = Can::of(&device);
            let reach = Reach::of(can.in_place, said.VendorId, || measured(&device));
            let lacks = can.lacks();
            if lacks.is_empty() || told.reach.is_none() {
                told.reach = Some(reach.told(said.DedicatedVideoMemory as u64));
            }
            if lacks.is_empty() {
                told.copies = by_copies(&reach, chosen).map(str::to_owned);
                let driver = card.CheckInterfaceSupport(&IDXGIDevice::IID).unwrap_or(0) as u64;
                let version: Vec<_> = (0..4).rev().map(|i| (driver >> (16 * i) & 0xffff).to_string()).collect();
                return Ok(format!("{name}, driver {}{KIND}{}", version.join("."), kind_of(said.VendorId, &device)));
            }
            refused.push(format!("{name} lacks {}", lacks.join(", ")));
        }
    }
    Err(if refused.is_empty() { "this PC has no graphics card".into() } else { refused.join("; ") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_told_all_it_lacks() {
        assert_eq!(Can::default().lacks().len(), 6);
        let enough = Can { model: 0x66, binding: 3, tiles: 2, mesh: 10, rays: 11, barriers: true, in_place: true };
        assert!(enough.lacks().is_empty());
        assert_eq!(Can { rays: 10, ..enough }.lacks(), ["ray tracing 1.1"]);
        assert_eq!(Can { model: 0x65, barriers: false, ..enough }.lacks().len(), 2);
        assert!(Can { in_place: false, ..enough }.lacks().is_empty(), "what the processor writes goes by copies there");
    }

    #[test]
    fn what_the_processor_reaches_has_a_name() {
        let of = |windows, vendor, all: Result<u64, &str>| Reach::of(windows, vendor, || all.map_err(str::to_owned));
        let whole = 12 << 30;
        assert_eq!(of(true, NVIDIA, Ok(whole)), Reach::Windows(Some(whole)));
        assert_eq!((of(true, NVIDIA, Err("x")), of(true, 0x1002, Ok(1))), (Reach::Windows(None), Reach::Windows(None)));
        assert_eq!((of(false, NVIDIA, Ok(whole)), of(false, NVIDIA, Ok(LITTLE))), (Reach::Driver(whole), Reach::Little(LITTLE)));
        assert_eq!((of(false, NVIDIA, Err("x")), of(false, 0x1002, Ok(whole))), (Reach::Unknown("x".into()), Reach::Refused));
        assert_eq!(Reach::Little(LITTLE).told(whole), "off, the processor reaches only 256 of the card's 12288 MiB");
        assert!([Reach::Little(LITTLE), Reach::Unknown("x".into()), Reach::Refused].iter().all(|reach| by_copies(reach, false).unwrap().contains("BIOS")));
        assert_eq!([Reach::Windows(None), Reach::Driver(whole)].map(|reach| by_copies(&reach, false)), [None; 2]);
        assert!(by_copies(&Reach::Windows(None), true).unwrap().contains("Card memory"));
        // (The reports find the card by these words.)
        assert!([Reach::Windows(Some(1)), Reach::Driver(1), Reach::Unknown("x".into())].iter().all(|reach| !reach.told(1).contains(", driver ")));
    }

    #[test]
    fn the_answer_comes_through_among_other_lines() {
        assert_eq!(read("D3D12 runtime: x\ncard: Card 1, driver 32.0\r\n").unwrap().unwrap(), "Card 1, driver 32.0");
        assert_eq!(read("no card: Card 1 lacks mesh shaders\n").unwrap().unwrap_err().to_string(), "Card 1 lacks mesh shaders");
        assert!(read("").is_none());
        assert_eq!((kind("Card 1, driver 32.0, programs for amd-64"), kind("Card 1")), ("amd-64", ""));
        // (Whatever this PC has: an answer, not a crash.)
        assert!(read(&look()).is_some());
    }
}
