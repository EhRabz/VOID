//! DLSS frame generation and Reflex through NVIDIA's Streamline, for the cards whose driver makes no pictures when it is asked directly
//! ([`super::dlssg`]): an RTX 20 or 30 with the MFG Unlocker, which lets DLSS's pictures through only once Streamline has begun, and refuses every
//! other way (0xbad00001). From VOID's Classic engine (`larp-gpu` `slfg.rs`, GPL-3.0-or-later), which has it from Darner.
//!
//! The order counts. The unlocker is there before anything of Direct3D ([`unlock`]); Streamline begins before there is a device ([`begins`]) and is
//! handed it as soon as it is made; the queue for graphics is made through its stand-in for the device ([`device_made`]) and the window's buffers
//! through that for DXGI's factory ([`factory`]). From then on the buffers are Streamline's. It makes the pictures at each of our presents and shows
//! them at even steps itself, so nothing of `screen_generated.rs` runs: the engine's frame is drawn as if there were no frame generation, and before
//! its present Streamline is told of its depth, its movements, its camera and the picture without the interface ([`before_present`]). DLSS wants
//! Reflex with the same frame numbers, so [`super::reflex`] goes through here too.
//!
//! Without the unlocker nothing of this runs. `VOID_MFG_DLL` names it, `VOID_STREAMLINE_PATH` Streamline's folder. `VOID_FG_BACKEND=streamline`:
//! Streamline without the unlocker. `VOID_FG_HUDLESS=0`: DLSS is not given the picture without the interface. `VOID_STREAMLINE_LOG=<folder>`:
//! Streamline's own log, in full.
mod abi;

use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::IDXGIFactory2;
use windows::core::Interface;

use super::generate::{Copies, M4, MOST, Said, View, single};

const INTERPOSER: &str = "sl.interposer.dll";
/// What it loads from its folder for frame generation.
const PLUGINS: [&str; 4] = ["sl.common.dll", "sl.dlss_g.dll", "sl.reflex.dll", "sl.pcl.dll"];
const PROJECT: &CStr = c"4e1b7a3c-52d9-4f60-8c2e-91a7d3b5f04c";
const ENGINE: &CStr = c"VOID 2.0";
/// Frame generation wants this one.
const VIEWPORT: abi::ViewportHandle = abi::ViewportHandle::new(0);
/// Buffers of the window while they are Streamline's, which has more of its own behind them.
pub(super) const BUFFERS: u32 = 2;
/// Presents in a row that DLSS refuses until it is left alone.
const ENOUGH: u32 = 8;

macro_rules! once {
    ($level:ident, $($arg:tt)*) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::$level!($($arg)*));
    }};
}

fn held<T>(lock: &'static Mutex<T>) -> MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn named(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).filter(|v| !v.is_empty()).map(PathBuf::from)
}

// ---- The unlocker -------------------------------------------------------------------------------------------------------------------------

/// The unlocker is in this process.
static UNLOCKED: AtomicBool = AtomicBool::new(false);
/// Why Streamline is not in, though it was to be.
static WHY_NOT: OnceLock<String> = OnceLock::new();

/// Loads the MFG Unlocker if the player wants it: before the mods, and before anything of Direct3D. Without Streamline's files it stays out: it would
/// only take away what the driver does by itself.
pub(crate) fn unlock() {
    let Some(library) = named("VOID_MFG_DLL") else { return };
    let loaded = folder().and_then(|_| {
        use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
        if !library.is_file() {
            return Err(format!("{} is not there", library.display()));
        }
        // SAFETY: a path with an end; it stays for as long as the process.
        if unsafe { LoadLibraryW(wide(&library).as_ptr()) }.is_null() {
            return Err(format!("{} does not load: {}", library.display(), std::io::Error::last_os_error()));
        }
        Ok(())
    });
    match loaded {
        Ok(()) => {
            UNLOCKED.store(true, Release);
            tracing::info!("MFG Unlocker: loaded from {} (Backspace opens its own menu)", library.display());
        }
        Err(why) => {
            tracing::warn!("MFG Unlocker: not loaded: {why}");
            let _ = WHY_NOT.set(format!("the MFG Unlocker is not loaded: {why}"));
        }
    }
}

pub(super) fn unlocked() -> bool {
    UNLOCKED.load(Acquire)
}

/// Why it is not in, though the player wants it.
pub(super) fn why_not() -> Option<&'static str> {
    WHY_NOT.get().map(String::as_str)
}

// ---- The library --------------------------------------------------------------------------------------------------------------------------

struct Library {
    init: abi::SlInit,
    supported: abi::SlIsFeatureSupported,
    requirements: abi::SlGetFeatureRequirements,
    version: abi::SlGetFeatureVersion,
    set_device: abi::SlSetD3DDevice,
    upgrade: abi::SlUpgradeInterface,
    native: abi::SlGetNativeInterface,
    function: abi::SlGetFeatureFunction,
    token: abi::SlGetNewFrameToken,
    constants: abi::SlSetConstants,
    tags: abi::SlSetTagForFrame,
}

/// What its parts can do, asked for once they have the device.
struct Functions {
    set_options: abi::SlDlssgSetOptions,
    state: abi::SlDlssgGetState,
    reflex_options: abi::SlReflexSetOptions,
    reflex_sleep: abi::SlReflexSleep,
    marker: abi::SlPclSetMarker,
}

/// Its stand-ins, which stay for as long as the process.
struct Proxies {
    _device: ID3D12Device,
    queue: ID3D12CommandQueue,
}

// SAFETY: objects of Direct3D's, which any thread may use.
unsafe impl Send for Proxies {}
// SAFETY: as above.
unsafe impl Sync for Proxies {}

static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
static FUNCTIONS: OnceLock<Functions> = OnceLock::new();
static PROXIES: OnceLock<Proxies> = OnceLock::new();
/// It has the device and the queue.
static READY: AtomicBool = AtomicBool::new(false);
/// The window's buffers are its own.
static LIVE: AtomicBool = AtomicBool::new(false);

/// It has the device, and Reflex goes through it. The window's buffers are to be made through it.
pub(super) fn ready() -> bool {
    READY.load(Acquire)
}

/// The window's buffers are its own: it can make pictures.
pub(super) fn live() -> bool {
    LIVE.load(Acquire)
}

/// Its folder, with all that is needed of it.
fn folder() -> Result<PathBuf, String> {
    let beside = || Some(std::env::current_exe().ok()?.parent()?.join("streamline"));
    let folder = named("VOID_STREAMLINE_PATH").or_else(beside).ok_or("nobody knows where Streamline is")?;
    match [INTERPOSER].iter().chain(&PLUGINS).find(|file| !folder.join(file).is_file()) {
        Some(file) => Err(format!("{file} is not in {}", folder.display())),
        None => Ok(folder),
    }
}

/// Before there is a device: Streamline begins if the unlocker is in, or it is asked for.
pub(super) fn begins() {
    let asked = std::env::var("VOID_FG_BACKEND").is_ok_and(|v| v.trim().eq_ignore_ascii_case("streamline"));
    if !unlocked() && !asked || super::only_compiles().is_some() {
        return;
    }
    if let Err(why) = begin() {
        fails(why);
    }
}

fn fails(why: String) {
    READY.store(false, Release);
    tracing::warn!("frame generation: Streamline is not in: {why}");
    let _ = WHY_NOT.set(format!("NVIDIA's Streamline does not work here: {why}"));
}

fn begin() -> Result<(), String> {
    let folder = std::path::absolute(folder()?).map_err(|e| e.to_string())?;
    let file = folder.join(INTERPOSER);
    if !super::nvidia_files::signed(&file) {
        return Err(format!("{} is not signed, or was changed since", file.display()));
    }
    let library = LIBRARY.get_or_init(|| load(&file).map_err(|why| tracing::warn!("{why}")).ok()).as_ref().ok_or("its library does not load")?;
    // (Its part for NGX gives these folders to the driver: without DLSS's among them DLSS itself is not found afterwards, 0xbad00004.)
    let mut folders = vec![folder.clone()];
    folders.extend(super::nvidia_files::folders().into_iter().filter_map(|f| std::path::absolute(f).ok()).filter(|f| *f != folder));
    let texts: Vec<_> = folders.iter().map(|f| wide(f)).collect();
    let paths: Vec<_> = texts.iter().map(|t| t.as_ptr()).collect();
    let log = named("VOID_STREAMLINE_LOG").map(|f| wide(&f));
    let features = [abi::FEATURE_DLSS_G, abi::FEATURE_REFLEX, abi::FEATURE_PCL];
    let wishes = abi::Preferences {
        base: abi::BaseStructure::new(abi::PREFERENCES, 1),
        show_console: false,
        log_level: if log.is_some() { abi::LOG_VERBOSE } else { abi::LOG_DEFAULT },
        paths_to_plugins: paths.as_ptr(),
        num_paths_to_plugins: paths.len() as u32,
        path_to_logs_and_data: log.as_ref().map_or(std::ptr::null(), |l| l.as_ptr()),
        allocate_callback: std::ptr::null(),
        release_callback: std::ptr::null(),
        log_message_callback: Some(says),
        // (It downloads nothing: what runs is what is in the folder.)
        flags: abi::DISABLE_CL_STATE_TRACKING
            | abi::DISABLE_DEBUG_TEXT
            | abi::USE_MANUAL_HOOKING
            | abi::USE_DXGI_FACTORY_PROXY
            | abi::USE_FRAME_BASED_RESOURCE_TAGGING,
        features_to_load: features.as_ptr(),
        num_features_to_load: features.len() as u32,
        application_id: 0,
        engine: abi::ENGINE_CUSTOM,
        engine_version: ENGINE.as_ptr(),
        project_id: PROJECT.as_ptr(),
        render_api: abi::RENDER_API_D3D12,
    };
    // SAFETY: a filled description; the library copies what it keeps.
    done("slInit", unsafe { (library.init)(&wishes, abi::SDK_VERSION) })?;
    tracing::info!("frame generation: Streamline begins ({})", folder.display());
    BEGUN.store(true, Release);
    Ok(())
}

static BEGUN: AtomicBool = AtomicBool::new(false);

fn done(what: &str, code: i32) -> Result<(), String> {
    if code == abi::RESULT_OK { Ok(()) } else { Err(format!("{what}: {} ({code})", abi::result_name(code))) }
}

fn load(file: &Path) -> Result<Library, String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    // (Its own folder and Windows' only, never the folder the program happens to be in.)
    // SAFETY: a whole path with an end; it stays for as long as the process.
    let module = unsafe { LoadLibraryExW(wide(file).as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        return Err(format!("{INTERPOSER} does not load: {}", std::io::Error::last_os_error()));
    }
    let find = |name: &CStr| {
        // SAFETY: a library that stays, and a text with an end.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }.map(|f| f as *const c_void).ok_or_else(|| format!("{INTERPOSER} has no {}", name.to_string_lossy()))
    };
    macro_rules! get {
        ($name:literal, $kind:ty) => {
            // SAFETY: the function of that name, by its header.
            unsafe { std::mem::transmute::<*const c_void, $kind>(find($name)?) }
        };
    }
    Ok(Library {
        init: get!(c"slInit", abi::SlInit),
        supported: get!(c"slIsFeatureSupported", abi::SlIsFeatureSupported),
        requirements: get!(c"slGetFeatureRequirements", abi::SlGetFeatureRequirements),
        version: get!(c"slGetFeatureVersion", abi::SlGetFeatureVersion),
        set_device: get!(c"slSetD3DDevice", abi::SlSetD3DDevice),
        upgrade: get!(c"slUpgradeInterface", abi::SlUpgradeInterface),
        native: get!(c"slGetNativeInterface", abi::SlGetNativeInterface),
        function: get!(c"slGetFeatureFunction", abi::SlGetFeatureFunction),
        token: get!(c"slGetNewFrameToken", abi::SlGetNewFrameToken),
        constants: get!(c"slSetConstants", abi::SlSetConstants),
        tags: get!(c"slSetTagForFrame", abi::SlSetTagForFrame),
    })
}

/// What Streamline says of itself goes into the log.
unsafe extern "C" fn says(kind: u32, message: *const c_char) {
    static SAID: AtomicU64 = AtomicU64::new(0);
    if message.is_null() {
        return;
    }
    // SAFETY: a text with an end, there for the call.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    let text = text.trim_end();
    // (Every part in the folder that nobody asked for says so.)
    if text.contains("not requested by the host") {
        return;
    }
    if !matches!(kind, abi::LOG_ERROR | abi::LOG_WARN) {
        tracing::debug!("Streamline: {text}");
    } else if let n = SAID.fetch_add(1, Relaxed)
        && (n < 200 || n.is_multiple_of(1000))
    {
        // (It repeats itself with every frame.)
        tracing::warn!("Streamline: {text}");
    }
}

/// What it wants for one of its features, and what is there.
fn wants(library: &Library, feature: u32) -> String {
    // SAFETY: plain data: no pointers, and nought of everything.
    let mut r: abi::FeatureRequirements = unsafe { std::mem::zeroed() };
    r.base = abi::BaseStructure::new(abi::FEATURE_REQUIREMENTS, 2);
    // SAFETY: a place for the answer.
    if unsafe { (library.requirements)(feature, &mut r) } != abi::RESULT_OK {
        return "nobody says what it needs".into();
    }
    format!(
        "Windows {} of at least {}, driver {} of at least {}{}",
        r.os_version_detected,
        r.os_version_required,
        r.driver_version_detected,
        r.driver_version_required,
        if r.flags & abi::REQUIRES_HARDWARE_SCHEDULING != 0 { ", hardware-accelerated GPU scheduling on" } else { "" }
    )
}

/// The device is made: Streamline gets it. The queue for graphics is made through its stand-in for the device; the one behind that is ours to give lists
/// to. None: Streamline is not in, and the queue is made as ever.
pub(super) fn device_made(device: &ID3D12Device) -> Option<ID3D12CommandQueue> {
    if !BEGUN.load(Acquire) {
        return None;
    }
    hand_over(device).map_err(fails).ok()
}

fn hand_over(device: &ID3D12Device) -> Result<ID3D12CommandQueue, String> {
    let library = LIBRARY.get().and_then(Option::as_ref).ok_or("it did not begin")?;
    // SAFETY: a plain question.
    let luid = unsafe { device.GetAdapterLuid() };
    let card = abi::AdapterInfo {
        base: abi::BaseStructure::new(abi::ADAPTER_INFO, 1),
        device_luid: (&raw const luid).cast(),
        device_luid_size: size_of_val(&luid) as u32,
        vk_physical_device: std::ptr::null_mut(),
    };
    for (feature, name) in [(abi::FEATURE_DLSS_G, "DLSS frame generation"), (abi::FEATURE_REFLEX, "Reflex")] {
        // SAFETY: a description that lives for the call.
        let code = unsafe { (library.supported)(feature, &card) };
        done(name, code).map_err(|why| format!("{why}; it needs {}", wants(library, feature)))?;
    }
    // SAFETY: the device, which stays for as long as the process.
    done("slSetD3DDevice", unsafe { (library.set_device)(device.as_raw()) })?;
    let find = |feature, name: &CStr| {
        let mut f = std::ptr::null_mut();
        // SAFETY: a text with an end, and a place for the answer.
        done(&name.to_string_lossy(), unsafe { (library.function)(feature, name.as_ptr(), &mut f) })?;
        if f.is_null() { Err(format!("there is no {}", name.to_string_lossy())) } else { Ok(f) }
    };
    macro_rules! get {
        ($feature:expr, $name:literal, $kind:ty) => {
            // SAFETY: the function of that name, by its header.
            unsafe { std::mem::transmute::<*mut c_void, $kind>(find($feature, $name)?) }
        };
    }
    let functions = Functions {
        set_options: get!(abi::FEATURE_DLSS_G, c"slDLSSGSetOptions", abi::SlDlssgSetOptions),
        state: get!(abi::FEATURE_DLSS_G, c"slDLSSGGetState", abi::SlDlssgGetState),
        reflex_options: get!(abi::FEATURE_REFLEX, c"slReflexSetOptions", abi::SlReflexSetOptions),
        reflex_sleep: get!(abi::FEATURE_REFLEX, c"slReflexSleep", abi::SlReflexSleep),
        marker: get!(abi::FEATURE_PCL, c"slPCLSetMarker", abi::SlPclSetMarker),
    };
    let stand_in = stand_in(library, device).map_err(|why| format!("the device: {why}"))?;
    let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
    // SAFETY: a plain creation.
    let queue: ID3D12CommandQueue = unsafe { stand_in.CreateCommandQueue(&desc) }.map_err(|e| format!("its queue: {e}"))?;
    let mut behind = std::ptr::null_mut();
    // SAFETY: a place for the answer, which comes with a reference of its own.
    done("slGetNativeInterface", unsafe { (library.native)(queue.as_raw(), &mut behind) })?;
    if behind.is_null() {
        return Err("there is no queue behind its own".into());
    }
    // SAFETY: the reference it came with.
    let behind = unsafe { ID3D12CommandQueue::from_raw(behind) };
    let mut version =
        abi::FeatureVersion { base: abi::BaseStructure::new(abi::FEATURE_VERSION, 1), version_sl: Default::default(), version_ngx: Default::default() };
    // SAFETY: a place for the answer.
    if unsafe { (library.version)(abi::FEATURE_DLSS_G, &mut version) } == abi::RESULT_OK {
        tracing::info!("frame generation: DLSS {} through Streamline {}", version.version_ngx, version.version_sl);
    }
    let _ = PROXIES.set(Proxies { _device: stand_in, queue });
    let _ = FUNCTIONS.set(functions);
    READY.store(true, Release);
    Ok(behind)
}

/// Streamline's stand-in for an object.
fn stand_in<T: Interface>(library: &Library, object: &T) -> Result<T, String> {
    let mut raw = object.as_raw();
    // SAFETY: a live object. What comes back is another one, with a reference of its own to this.
    done("slUpgradeInterface", unsafe { (library.upgrade)(&mut raw) })?;
    if raw.is_null() || raw == object.as_raw() {
        return Err("there is no stand-in for it".into());
    }
    // SAFETY: its one reference, ours now.
    Ok(unsafe { T::from_raw(raw) })
}

/// What the window's buffers are made with: its stand-ins for DXGI's factory and for the queue. None: they are made as ever.
pub(super) fn factory(of: &IDXGIFactory2) -> Option<(IDXGIFactory2, ID3D12CommandQueue)> {
    if !ready() {
        return None;
    }
    let library = LIBRARY.get()?.as_ref()?;
    match stand_in(library, of) {
        Ok(factory) => Some((factory, PROXIES.get()?.queue.clone())),
        Err(why) => {
            fails(format!("the window's buffers: {why}"));
            None
        }
    }
}

/// The window's buffers were made through it, or could not be.
pub(super) fn buffers_made(how: Result<(), String>) {
    LIVE.store(how.is_ok(), Release);
    match how {
        Ok(()) => tracing::info!("frame generation: the window's {BUFFERS} buffers are Streamline's, and DLSS makes its pictures at each present"),
        Err(why) => fails(format!("the window's buffers: {why}")),
    }
}

// ---- Reflex -------------------------------------------------------------------------------------------------------------------------------

/// The mark of a frame. Its numbers have 32 bits, and nought is none.
fn token(frame: u64) -> Option<*mut abi::FrameToken> {
    let (mut token, number) = (std::ptr::null_mut(), (frame as u32).max(1));
    // SAFETY: a place for the answer, and a number.
    let code = unsafe { (LIBRARY.get()?.as_ref()?.token)(&mut token, &number) };
    (code == abi::RESULT_OK && !token.is_null()).then_some(token)
}

const NOBODY: i32 = -1;

/// 0 off, 1 on, 2 on with the card at its highest clock. The answer: nought is well.
pub(super) fn reflex_mode(mode: u32) -> i32 {
    let options = abi::ReflexOptions {
        base: abi::BaseStructure::new(abi::REFLEX_OPTIONS, 1),
        mode,
        frame_limit_us: 0,
        use_markers_to_optimize: false,
        virtual_key: 0,
        id_thread: 0,
    };
    // SAFETY: a filled description.
    FUNCTIONS.get().map_or(NOBODY, |f| unsafe { (f.reflex_options)(&options) })
}

/// Waits until the tick of this frame is to begin.
pub(super) fn reflex_sleep(frame: u64) -> i32 {
    // SAFETY: a live mark.
    FUNCTIONS.get().zip(token(frame)).map_or(NOBODY, |(f, token)| unsafe { (f.reflex_sleep)(token) })
}

/// `kind`: as the driver numbers them.
pub(super) fn marker(frame: u64, kind: u32) -> i32 {
    // SAFETY: a live mark.
    FUNCTIONS.get().zip(token(frame)).map_or(NOBODY, |(f, token)| unsafe { (f.marker)(kind, token) })
}

// ---- The pictures -------------------------------------------------------------------------------------------------------------------------

/// What DLSS is told of a frame. The textures are at home, and what draws them is on its way to the card.
pub(super) struct Frame {
    pub(super) copies: Arc<Copies>,
    pub(super) said: Said,
    pub(super) view: View,
    /// What the window shows, without the interface and the panels.
    pub(super) bare: Option<ID3D12Resource>,
    /// What the engine had taken of the mouse and the stick when its camera was read, for Frame Warp.
    pub(super) consumed: super::warp::ConsumedInput,
}

#[derive(Default)]
struct State {
    /// So many are made to each frame now (0: it is off).
    each: u32,
    /// The most this card makes (0: nobody asked yet).
    most: u32,
    /// The camera of the last frame that DLSS was told of, and its sizes.
    earlier: Option<(View, [[u32; 2]; 3])>,
    /// What DLSS was told of last: it may still read it.
    kept: Vec<(Arc<Copies>, Option<ID3D12Resource>)>,
    refusals: u32,
}

static STATE: Mutex<State> = Mutex::new(State { each: 0, most: 0, earlier: None, kept: Vec::new(), refusals: 0 });
/// It makes pictures.
static ON: AtomicBool = AtomicBool::new(false);
/// So many pictures came of the last present, the engine's own included.
static SHOWN: AtomicU32 = AtomicU32::new(1);
static COUNT: Mutex<Count> = Mutex::new(Count::NEW);

/// How many it makes to a frame at the most.
pub(super) fn most() -> u32 {
    match held(&STATE).most {
        0 => MOST,
        n => n,
    }
}

/// So many pictures come of each of the engine's now, its own included.
pub(super) fn shown() -> u32 {
    if ON.load(Relaxed) { SHOWN.load(Relaxed).max(1) } else { 1 }
}

/// What it does, for the menu.
pub(super) fn status() -> String {
    match held(&STATE).each {
        0 => "Frame generation: DLSS is ready and begins with the next picture of the world".into(),
        n => format!("Frame generation: DLSS {}x through Streamline ({} shown)", n + 1, shown()),
    }
}

/// Whether DLSS is given the picture without the interface.
pub(super) fn wants_bare() -> bool {
    static WANTS: OnceLock<bool> = OnceLock::new();
    *WANTS.get_or_init(|| !std::env::var("VOID_FG_HUDLESS").is_ok_and(|v| matches!(v.trim(), "0" | "off")))
}

/// A camera that looks down its third axis, as DLSS has it (the engine's looks the other way): to the screen, and back.
fn left_handed(view: &View) -> [M4; 2] {
    let (mut to, mut from) = (view.to_clip, view.from_clip);
    to[2] = to[2].map(|v| -v);
    from.iter_mut().for_each(|row| row[2] = -row[2]);
    [to, from]
}

/// Makes parts of the picture's size of the engine's movements.
pub(super) fn vectors_scale(said: &Said) -> [f32; 2] {
    let scale = |v: f32| if v == 0.0 { 1.0 } else { v };
    [0, 1].map(|i| scale(said.vectors_scale[i]) / said.vectors_size[i].max(1) as f32)
}

fn constants(view: &View, said: &Said, earlier: Option<&View>) -> abi::Constants {
    let [right, up, forward, at] = view.axes();
    let [to_clip, from_clip] = left_handed(view);
    let before = earlier.unwrap_or(view);
    abi::Constants {
        base: abi::BaseStructure::new(abi::CONSTANTS, 2),
        camera_view_to_clip: single(&to_clip),
        clip_to_camera_view: single(&from_clip),
        clip_to_lens_clip: std::array::from_fn(|i| std::array::from_fn(|j| f32::from(i == j))),
        clip_to_prev_clip: single(&view.to(before)),
        prev_clip_to_clip: single(&before.to(view)),
        jitter_offset: said.jitter,
        mvec_scale: vectors_scale(said),
        camera_pinhole_offset: [0.0; 2],
        camera_pos: at,
        camera_up: up,
        camera_right: right,
        camera_fwd: forward,
        camera_near: view.near,
        camera_far: view.far,
        camera_fov: view.fov,
        camera_aspect_ratio: view.aspect,
        motion_vectors_invalid_value: 0.0,
        depth_inverted: abi::boolean(said.inverted),
        camera_motion_included: abi::TRUE,
        motion_vectors_3d: abi::FALSE,
        reset: abi::boolean(said.reset || earlier.is_none()),
        orthographic_projection: abi::FALSE,
        motion_vectors_dilated: abi::FALSE,
        motion_vectors_jittered: abi::boolean(said.vectors_jittered),
        min_relative_linear_depth_object_separation: 40.0,
    }
}

/// Right before the present of the window's buffer, of `size`: DLSS is told of the frame and makes `wanted` pictures to it; without one, or with nought
/// wanted, none. `number`: Reflex's of the frame (0: Reflex is off, and DLSS makes nothing).
pub(super) fn before_present(number: u64, wanted: u32, frame: Option<Frame>, size: [u32; 2]) {
    let Some(functions) = FUNCTIONS.get().filter(|_| live()) else { return };
    let mut state = held(&STATE);
    let earlier = state.earlier.take();
    if number == 0 && wanted > 0 {
        once!(warn, "frame generation: Reflex is not on, and DLSS makes no pictures without it");
    }
    let Some(token) = Some(number).filter(|&n| n != 0).and_then(token) else {
        return state.turn(functions, 0, size);
    };
    let told = frame.filter(|_| wanted > 0).and_then(|frame| match tell(token, &frame, earlier.as_ref(), size) {
        Ok(()) => Some(frame),
        Err(why) => {
            once!(warn, "frame generation: DLSS is not told of a frame: {why}");
            None
        }
    });
    match told {
        Some(frame) => {
            state.earlier = Some((frame.view, sizes(&frame, size)));
            state.kept.push((frame.copies, frame.bare));
            if state.kept.len() > 4 {
                state.kept.remove(0);
            }
            state.turn(functions, wanted, size);
        }
        None => {
            if state.each > 0 {
                forget(token, size);
            }
            state.turn(functions, 0, size);
        }
    }
}

fn sizes(frame: &Frame, size: [u32; 2]) -> [[u32; 2]; 3] {
    [frame.said.render, frame.said.vectors_size, size]
}

fn tell(token: *const abi::FrameToken, frame: &Frame, earlier: Option<&(View, [[u32; 2]; 3])>, size: [u32; 2]) -> Result<(), String> {
    let library = LIBRARY.get().and_then(Option::as_ref).ok_or("it is not in")?;
    let (said, of) = (&frame.said, &frame.copies.of);
    for (part, (width, height, _)) in [said.render, said.vectors_size].into_iter().zip(of) {
        if part.contains(&0) || u64::from(part[0]) > *width || part[1] > *height {
            return Err(format!("{part:?} of a texture of {width}x{height}"));
        }
    }
    if !said.jitter.iter().chain(&said.vectors_scale).all(|v| v.is_finite()) {
        return Err("its movement by parts of a pixel is no number".into());
    }
    // (With another size it begins anew.)
    let constants = constants(&frame.view, said, earlier.filter(|(_, was)| *was == sizes(frame, size)).map(|(view, _)| view));
    // SAFETY: a filled description for this frame.
    done("slSetConstants", unsafe { (library.constants)(&constants, token, &VIEWPORT) })?;
    // (At home a texture of ours is in the state Direct3D calls common.)
    let texture = |t: &ID3D12Resource| abi::Resource::texture(t.as_raw(), D3D12_RESOURCE_STATE_COMMON.0 as u32);
    let (mut depth, mut vectors) = (texture(&frame.copies.depth), texture(&frame.copies.vectors));
    let mut bare = frame.bare.as_ref().map(texture);
    let tag = |r: *mut abi::Resource, kind, size| abi::ResourceTag::new(r, kind, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(size));
    let mut tags = vec![tag(&mut depth, abi::BUFFER_DEPTH, said.render), tag(&mut vectors, abi::BUFFER_MOTION_VECTORS, said.vectors_size)];
    if let Some(bare) = &mut bare {
        tags.push(tag(bare, abi::BUFFER_HUDLESS_COLOR, size));
    }
    // SAFETY: descriptions that live for the call, of textures that are kept until DLSS is through with them.
    done("slSetTagForFrame", unsafe { (library.tags)(token, &VIEWPORT, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) })?;
    once!(
        info,
        "frame generation: DLSS is told of the first frame: drawn at {:?}, movements {:?}, window {size:?}, near {}, far {}, angle {}, scale {:?}, interface {}",
        said.render,
        said.vectors_size,
        frame.view.near,
        frame.view.far,
        frame.view.fov,
        constants.mvec_scale,
        if frame.bare.is_some() { "apart" } else { "in the picture" }
    );
    Ok(())
}

/// A frame of which there is nothing to tell: DLSS is not to take the last one's.
fn forget(token: *const abi::FrameToken, size: [u32; 2]) {
    let Some(library) = LIBRARY.get().and_then(Option::as_ref) else { return };
    let tags = [abi::BUFFER_DEPTH, abi::BUFFER_MOTION_VECTORS, abi::BUFFER_HUDLESS_COLOR]
        .map(|kind| abi::ResourceTag::new(std::ptr::null_mut(), kind, abi::VALID_UNTIL_PRESENT, abi::Extent::sized(size)));
    // SAFETY: descriptions of nothing.
    unsafe { (library.tags)(token, &VIEWPORT, tags.as_ptr(), tags.len() as u32, std::ptr::null_mut()) };
}

/// It works, if perhaps with little memory left.
fn well(code: i32) -> bool {
    matches!(code, abi::RESULT_OK | abi::RESULT_WARN_OUT_OF_VRAM)
}

impl State {
    /// So many pictures to each frame from the next present on.
    fn turn(&mut self, functions: &Functions, wanted: u32, size: [u32; 2]) {
        if wanted > 0 && self.most == 0 {
            self.most = ask(functions, size);
        }
        let each = wanted.min(self.most);
        if each == self.each {
            return;
        }
        // (If it does not make as many: one.)
        for each in if each > 1 { vec![each, 1] } else { vec![each] } {
            let mut options = options(each, size);
            options.flags = abi::DLSSG_RETAIN_RESOURCES_WHEN_OFF;
            options.on_error_callback = Some(failed);
            // SAFETY: a filled description, on the thread that shows frames.
            let code = unsafe { (functions.set_options)(&VIEWPORT, &options) };
            if well(code) {
                if each > 0 && self.each == 0 {
                    once!(info, "frame generation: DLSS makes {each} to each frame, {}x", each + 1);
                }
                if each > 0 && each < wanted {
                    self.most = each;
                }
                (self.each, self.refusals) = (each, 0);
                ON.store(each > 0, Relaxed);
                SHOWN.store(1, Relaxed);
                *held(&COUNT) = Count::NEW;
                return;
            }
            let why = format!("DLSS refuses {}x: {} ({code})", each + 1, abi::result_name(code));
            self.refusals += 1;
            if self.refusals == ENOUGH {
                super::generate::give_up(why);
            } else if self.refusals == 1 {
                tracing::warn!("frame generation: {why}");
            }
        }
    }
}

fn options(each: u32, size: [u32; 2]) -> abi::DlssgOptions {
    let mut options = abi::DlssgOptions::new(if each > 0 { abi::DLSSG_ON } else { abi::DLSSG_OFF });
    options.num_frames_to_generate = each.max(1);
    options.num_back_buffers = BUFFERS;
    [options.color_width, options.color_height] = size;
    options
}

/// How many the card makes to a frame at the most.
fn ask(functions: &Functions, size: [u32; 2]) -> u32 {
    let mut said = abi::DlssgState::default();
    // SAFETY: a place for the answer.
    let code = unsafe { (functions.state)(&VIEWPORT, &mut said, &options(1, size)) };
    let most = if well(code) { said.num_frames_to_generate_max.clamp(1, MOST) } else { 1 };
    tracing::info!("frame generation: DLSS makes up to {}x here (its answer: {}, {})", most + 1, said.num_frames_to_generate_max, abi::result_name(code));
    most
}

unsafe extern "C" fn failed(error: *const i32) {
    // SAFETY: there for the call.
    let code = unsafe { error.as_ref() }.copied().unwrap_or(0);
    once!(warn, "frame generation: a present of Streamline's fails: {:#x}", code as u32);
}

/// Right after the present: how many pictures came of it, the engine's own included.
pub(super) fn after_present() -> u32 {
    static STATUS: AtomicU32 = AtomicU32::new(0);
    let Some(functions) = FUNCTIONS.get().filter(|_| live() && ON.load(Relaxed)) else { return 1 };
    let mut said = abi::DlssgState::default();
    // SAFETY: a place for the answer.
    if !well(unsafe { (functions.state)(&VIEWPORT, &mut said, std::ptr::null()) }) {
        return 1;
    }
    let (shown, steady) = held(&COUNT).answer(said.num_frames_actually_presented);
    SHOWN.store(steady, Relaxed);
    if STATUS.swap(said.status, Relaxed) != said.status {
        tracing::warn!("frame generation: DLSS says {}", problems(said.status));
    }
    if shown > 1 {
        once!(info, "frame generation: the first pictures of DLSS's are shown");
    }
    shown
}

/// Streamline's last answers of how many pictures it showed for a frame.
struct Count([u32; 16]);

impl Count {
    const NEW: Count = Count([1; 16]);

    /// How many it is for this frame, and how many there are to a frame. (Half a second after its start DLSS makes none for eight frames or so, while the
    /// driver takes over the pictures' times. That is no change of anybody's.)
    fn answer(&mut self, said: u32) -> (u32, u32) {
        let now = said.clamp(1, MOST + 1);
        self.0.rotate_left(1);
        self.0[15] = now;
        (now, self.0.into_iter().max().unwrap_or(now))
    }
}

fn problems(status: u32) -> String {
    const KNOWN: [&str; 5] = ["the window is too small", "it sees no Reflex", "it does not take this kind of HDR", "what it is told of the frame is wrong", "nobody asks which buffer is next"];
    let all: Vec<_> = KNOWN.iter().enumerate().filter(|(i, _)| status & 1 << i != 0).map(|(_, what)| *what).collect();
    match (status, all.is_empty()) {
        (0, _) => "all is well again".into(),
        (_, true) => format!("something is wrong ({status:#x})"),
        _ => format!("{} ({status:#x})", all.join(", ")),
    }
}

/// It makes no more pictures until it is told of a frame again: another generator does, or the window's buffers are made anew.
pub(super) fn stop() {
    if !ON.load(Relaxed) {
        return;
    }
    if let Some(functions) = FUNCTIONS.get() {
        let mut state = held(&STATE);
        // SAFETY: a filled description.
        unsafe { (functions.set_options)(&VIEWPORT, &options(0, [0; 2])) };
        (state.each, state.earlier) = (0, None);
        ON.store(false, Relaxed);
    }
}

#[cfg(test)]
#[path = "streamline_tests.rs"]
mod tests;
