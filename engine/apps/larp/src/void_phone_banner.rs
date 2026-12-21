//! Native phone home-screen label binding for VOID.
//! The ABI and property identifiers are documented in VISF 0.1.17 (GPL-3.0-or-later).
//! This independent name registry and lifetime management do not depend on VISF or VISE.
//! No stock localization key is replaced: only the two phone focus-banner properties
//! are redirected while one of VOID's injected tiles is focused.
use super::*;
use std::ffi::{CString, c_char, c_void};
use std::sync::Mutex;

const TEXT_LOOKUP: usize = 0x0375_D280;
const TEXT_ENTRY: &[u8] = &[0x56,0x57,0x53,0x48,0x83,0xEC,0x40,0x45,0x31,0xC9,0x31,0xF6];
const BUILD_PATH: usize = 0x0038_77D0;
const BUILD_PATH_ENTRY: &[u8] = &[0x56,0x57,0x48,0x83,0xEC,0x28,0x48,0x89,0xD7,0x48,0x89,0xCE];
const NOTIFY: usize = 0x0078_7A70;
const NOTIFY_ENTRY: &[u8] = &[0x56,0x57,0x55,0x53,0x48,0x83,0xEC,0x38,0x80,0xB9,0x10,0x2B,0x08,0x00,0x01];
const PUSH_PROP: usize = 0x0100_AE30;
const PUSH_ENTRY: &[u8] = &[0x56,0x57,0x53,0x48,0x83,0xEC,0x60,0xC5,0xF8,0x29,0x74,0x24,0x50];
const PROP_VTABLE: usize = 0x061A_B1B0;
const LABEL_PROPERTY: u32 = 0xD1DD_B326;
const SHOW_PROPERTY: u32 = 0xFC9C_5015;
const BANNER_SCHEMA_HASH: u32 = 0x564f_4903;
// Distinct from VOID app IDs (0x564Fxxxx) and root hashes (0x564F49xx).
const LABEL_BASE: u32 = 0x564E_0000;
const MAX_LABELS: usize = 4096;

static ENABLED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_TEXT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PUSH: AtomicUsize = AtomicUsize::new(0);
static LABEL_MEMBER: AtomicUsize = AtomicUsize::new(0);
static SHOW_PROP: AtomicUsize = AtomicUsize::new(0);
static LABEL_PATH: AtomicU32 = AtomicU32::new(0);
static SHOW_PATH: AtomicU32 = AtomicU32::new(0);
static FOCUSED_LABEL: AtomicU32 = AtomicU32::new(0);
static PUSH_LOGS: AtomicU32 = AtomicU32::new(0);

#[repr(C, align(8))]
struct BannerValues { name: u32, show: u8, pad: [u8; 3] }

#[repr(C, packed)]
struct BannerSchema {
    flags: u8,
    count: u16,
    relative: [u16; 2],
    label: ParMemberStringData,
    visible: ParMemberSimpleData,
}
static BANNER_BLOB: SyncCell<BannerSchema> = SyncCell::new(BannerSchema {
    flags: 0,
    count: 2,
    relative: [
        core::mem::offset_of!(BannerSchema, label) as u16,
        core::mem::offset_of!(BannerSchema, visible) as u16,
    ],
    label: ParMemberStringData::new(LABEL_PROPERTY, PAR_STR_SUBTYPE_HASH32, 0),
    visible: ParMemberSimpleData::new(SHOW_PROPERTY, PAR_TYPE_BOOL, 1.0),
});
static BANNER_DESC: SyncCell<ParStructureStaticData<2>> = SyncCell::new(ParStructureStaticData {
    par_struct: 0, blob_ptr: 0, struct_name_hash: BANNER_SCHEMA_HASH,
    struct_size: core::mem::size_of::<BannerValues>() as u32, flags: 0x0180,
    member_offsets: [
        core::mem::offset_of!(BannerValues, name) as u32,
        core::mem::offset_of!(BannerValues, show) as u32,
    ],
});

// The native CopyFrom only calls this property's typed getter vtable entries.
// Keep both the property record and its data alive for the entire title lifetime.
#[repr(C, align(8))]
struct Property {
    vtable: usize,
    reserved0: [u8; 0xF0],
    member: usize,
    data: usize,
    reserved1: [u8; 0x20],
}
const _: () = assert!(core::mem::size_of::<Property>() == 0x128);
const _: () = assert!(core::mem::offset_of!(Property, member) == 0xF8);
const _: () = assert!(core::mem::offset_of!(Property, data) == 0x100);

impl Property {
    fn new(member: usize, data: usize) -> Self {
        Self { vtable: base() + PROP_VTABLE, reserved0: [0; 0xF0], member, data, reserved1: [0; 0x20] }
    }
}
struct Binding {
    key: u32,
    text: CString,
    _value: Box<u32>,
    prop: Box<Property>,
}
// CString and Box allocations remain stable even as Vec grows. Never free a
// retired name while the native UI might still hold a pointer to its string.
static NAMES: Mutex<Vec<Binding>> = Mutex::new(Vec::new());
static VISIBLE: u8 = 1;

fn label_for(name: &str) -> Option<u32> {
    let cleaned: String = name.chars().filter(|&c| c != '\0').collect();
    let text = CString::new(cleaned).ok()?;
    let mut entries = NAMES.lock().unwrap_or_else(|err| err.into_inner());
    if let Some(binding) = entries.iter().find(|b| b.text == text) {
        return Some(binding.key);
    }
    if entries.len() >= MAX_LABELS {
        tracing::warn!("VOID phone: native name table full");
        return None;
    }
    let member = LABEL_MEMBER.load(Ordering::Acquire);
    if member == 0 { return None; }
    let key = LABEL_BASE + entries.len() as u32 + 1;
    let value = Box::new(key);
    let prop = Box::new(Property::new(member, &*value as *const u32 as usize));
    entries.push(Binding { key, text, _value: value, prop });
    Some(key)
}

unsafe extern "win64" fn lookup(ctx: *mut c_void, hash: u32, flag: u32) -> *const c_char {
    if hash > LABEL_BASE && hash <= LABEL_BASE + MAX_LABELS as u32 {
        let entries = NAMES.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(binding) = entries.get((hash - LABEL_BASE - 1) as usize) {
            if binding.key == hash { return binding.text.as_ptr(); }
        }
    }
    let orig: unsafe extern "win64" fn(*mut c_void, u32, u32) -> *const c_char =
        unsafe { core::mem::transmute(ORIGINAL_TEXT.load(Ordering::Acquire)) };
    unsafe { orig(ctx, hash, flag) }
}

unsafe extern "win64" fn push(
    count: u32, groups: usize, source: usize, pair: *const [u32; 2], p0: u32, p1: u32,
) {
    let mut effective = source;
    let focused = FOCUSED_LABEL.load(Ordering::Acquire);
    if focused != 0 && is_valid_ptr(pair as usize) {
        let [root, path] = unsafe { pair.read_unaligned() };
        if root == HASH_UI_HOMESCREEN_APP {
            if path == LABEL_PATH.load(Ordering::Acquire) {
                let entries = NAMES.lock().unwrap_or_else(|err| err.into_inner());
                if let Some(binding) = entries.iter().find(|b| b.key == focused) {
                    effective = &*binding.prop as *const Property as usize;
                    if PUSH_LOGS.fetch_add(1, Ordering::Relaxed) < 40 {
                        tracing::info!(key = format_args!("{focused:#x}"), "VOID phone: pushed native app name");
                    }
                }
            } else if path == SHOW_PATH.load(Ordering::Acquire) {
                let prop = SHOW_PROP.load(Ordering::Acquire);
                if prop != 0 { effective = prop; }
            }
        }
    }
    let orig: unsafe extern "win64" fn(u32, usize, usize, *const [u32; 2], u32, u32) =
        unsafe { core::mem::transmute(ORIGINAL_PUSH.load(Ordering::Acquire)) };
    unsafe { orig(count, groups, effective, pair, p0, p1) };
}

unsafe fn path_key(property: u32) -> [u32; 2] {
    let make: unsafe extern "win64" fn(*mut [u32; 2], *const u32, usize) =
        unsafe { core::mem::transmute(base() + BUILD_PATH) };
    let path = [HASH_UI_HOMESCREEN_APP, property];
    let mut result = [0; 2];
    unsafe { make(&mut result, path.as_ptr(), path.len()); }
    result
}

pub(super) unsafe fn register_schema(b: usize, rw: usize) {
    if !ENABLED.load(Ordering::Acquire) { return; }
    let Some(schema) = (unsafe { register_par_structure(b, BANNER_DESC.get(), BANNER_BLOB.get().cast(), rw) }) else {
        tracing::warn!("VOID phone: native banner schema registration failed");
        return;
    };
    let Some(members) = (unsafe { rd::<usize>(schema + 0x20) }).filter(|&p| is_valid_ptr(p)) else { return; };
    if unsafe { rd::<u16>(schema + 0x28) }.unwrap_or(0) < 2 { return; }
    let Some(label) = (unsafe { rd::<usize>(members) }).filter(|&p| is_valid_ptr(p)) else { return; };
    let Some(show) = (unsafe { rd::<usize>(members + 8) }).filter(|&p| is_valid_ptr(p)) else { return; };
    let [root_a, path_a] = unsafe { path_key(LABEL_PROPERTY) };
    let [root_b, path_b] = unsafe { path_key(SHOW_PROPERTY) };
    if root_a != HASH_UI_HOMESCREEN_APP || root_b != HASH_UI_HOMESCREEN_APP || path_a == path_b {
        tracing::warn!("VOID phone: native banner path verification failed");
        return;
    }
    LABEL_PATH.store(path_a, Ordering::Release);
    SHOW_PATH.store(path_b, Ordering::Release);
    SHOW_PROP.store(Box::into_raw(Box::new(Property::new(show, &VISIBLE as *const u8 as usize))) as usize, Ordering::Release);
    LABEL_MEMBER.store(label, Ordering::Release);
    tracing::info!("VOID phone: native home banner properties ready");
}

fn refresh() {
    if LABEL_MEMBER.load(Ordering::Acquire) == 0 { return; }
    let b = base();
    let Some(mgr) = (unsafe { get_ui_datamodel_mgr(b) }) else { return; };
    let notify: unsafe extern "win64" fn(usize, *const [u32; 2]) =
        unsafe { core::mem::transmute(b + NOTIFY) };
    for path in [SHOW_PATH.load(Ordering::Acquire), LABEL_PATH.load(Ordering::Acquire)] {
        let pair = [HASH_UI_HOMESCREEN_APP, path];
        unsafe { notify(mgr, &pair); }
    }
}

pub(super) fn focus(name: &str) {
    if LABEL_MEMBER.load(Ordering::Acquire) == 0 { return; }
    if let Some(key) = label_for(name) {
        if FOCUSED_LABEL.swap(key, Ordering::AcqRel) != key {
            tracing::info!(%name, key = format_args!("{key:#x}"), "VOID phone: native banner focus");
            refresh();
        }
    }
}
pub(super) fn clear() {
    if FOCUSED_LABEL.swap(0, Ordering::AcqRel) != 0 { refresh(); }
}

pub(super) unsafe fn install(b: usize) {
    // The caller has already checked the full executable hash and all tile ABIs.
    // Keep native tile registration working if a different mod owns these hooks.
    for (rva, entry) in [(TEXT_LOOKUP, TEXT_ENTRY), (BUILD_PATH, BUILD_PATH_ENTRY),
                         (NOTIFY, NOTIFY_ENTRY), (PUSH_PROP, PUSH_ENTRY)] {
        if unsafe { core::slice::from_raw_parts((b + rva) as *const u8, entry.len()) } != entry {
            tracing::warn!(rva = format_args!("{rva:#x}"), "VOID phone: native name ABI mismatch; registration unaffected");
            return;
        }
    }
    if !unsafe { rd::<usize>(b + PROP_VTABLE) }.is_some_and(is_valid_ptr) { return; }
    if let Err(err) = unsafe { larp_loader::detour(b + PUSH_PROP, PUSH_ENTRY, &[], push as *const () as usize, &ORIGINAL_PUSH) } {
        tracing::warn!(%err, "VOID phone: native banner hook failed");
        return;
    }
    // Keep the known-chainable property hook early. Leave the verified
    // text entry untouched for plugins that require its original prologue.
    if std::env::var_os("VOID_MOD_TITLE_LIST").is_none()
        && std::env::var_os("VOID_MOD_LAST").is_none()
    {
        unsafe { finish_text(b); }
    } else {
        tracing::info!("VOID phone: deferring text lookup until title plugins return");
    }
}

// Decode only complete, unconditional jumps. Never copy relative branches
// into a trampoline. The previous destination remains the fallback for lookup.
fn previous_jump(site: usize, code: &[u8]) -> Option<(usize, usize)> {
    match code {
        [0xe9, a, b, c, d, ..] => {
            let offset = i32::from_le_bytes([*a, *b, *c, *d]);
            Some((site.checked_add(5)?.checked_add_signed(offset as isize)?, 5))
        }
        [0xff, 0x25, 0, 0, 0, 0, ..] =>
            Some((usize::from_le_bytes(code.get(6..14)?.try_into().ok()?), 14)),
        [0x48, 0xb8, ..] if code.get(10..12) == Some(&[0xff, 0xe0][..]) =>
            Some((usize::from_le_bytes(code.get(2..10)?.try_into().ok()?), 12)),
        _ => None,
    }
}

fn executable(address: usize) -> bool {
    use windows_sys::Win32::System::Memory::*;
    if !is_valid_ptr(address) { return false; }
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { core::mem::zeroed() };
    let size = core::mem::size_of_val(&info);
    let read = unsafe { VirtualQuery(address as *const _, &mut info, size) };
    read == size && info.State == MEM_COMMIT && info.Protect & PAGE_GUARD == 0
        && matches!(info.Protect & 0xff, PAGE_EXECUTE | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
}

pub(super) unsafe fn finish_text(b: usize) {
    if ORIGINAL_PUSH.load(Ordering::Acquire) == 0 || ORIGINAL_TEXT.load(Ordering::Acquire) != 0 {
        return;
    }
    let site = b + TEXT_LOOKUP;
    let hook = lookup as *const () as usize;
    // Snapshot by value so the loader compares against independent bytes.
    let code = unsafe { (site as *const [u8; 14]).read_unaligned() };
    let result = if code.starts_with(TEXT_ENTRY) {
        unsafe { larp_loader::detour(site, TEXT_ENTRY, &[], hook, &ORIGINAL_TEXT) }
    } else {
        let Some((next, len)) = previous_jump(site, &code) else {
            tracing::warn!("VOID phone: unknown text lookup patch, leaving plugin untouched");
            return;
        };
        if next == hook || (site..site + code.len()).contains(&next) || !executable(next) {
            tracing::warn!("VOID phone: invalid text lookup destination, leaving plugin untouched");
            return;
        }
        ORIGINAL_TEXT.store(next, Ordering::Release);
        // SAFETY: pre-entry, same ABI. Replace only the recognized jump,
        // forwarding all non-VOID labels to the saved plugin destination.
        let installed = unsafe { larp_loader::replace(site, &code[..len], hook) };
        if installed.is_ok() {
            tracing::info!("VOID phone: chained text lookup after title plugins");
        } else {
            ORIGINAL_TEXT.store(0, Ordering::Release);
        }
        installed
    };
    if let Err(err) = result {
        tracing::warn!(%err, "VOID phone: native text hook failed");
        return;
    }
    ENABLED.store(true, Ordering::Release);
    tracing::info!("VOID phone: native home-screen title hooks installed");
}

#[cfg(test)]
mod banner_tests {
    use super::previous_jump;

    #[test]
    fn supported_text_jumps() {
        assert_eq!(previous_jump(100, &[0xe9, 15, 0, 0, 0]), Some((120, 5)));
        assert_eq!(previous_jump(100, &[0xe9, 246, 255, 255, 255]), Some((95, 5)));
        let dest = 0x7fff_1234_5678usize;
        let mut indirect = vec![0xff, 0x25, 0, 0, 0, 0];
        indirect.extend_from_slice(&dest.to_le_bytes());
        assert_eq!(previous_jump(100, &indirect), Some((dest, 14)));
        let mut absolute = vec![0x48, 0xb8];
        absolute.extend_from_slice(&dest.to_le_bytes());
        absolute.extend_from_slice(&[0xff, 0xe0]);
        assert_eq!(previous_jump(100, &absolute), Some((dest, 12)));
        absolute[11] = 0xd0;
        assert_eq!(previous_jump(100, &absolute), None);
        assert_eq!(previous_jump(100, &indirect[..13]), None);
        assert_eq!(previous_jump(100, &[0xe9]), None);
        assert_eq!(previous_jump(100, &[0xe8, 0, 0, 0, 0]), None);
    }
}
