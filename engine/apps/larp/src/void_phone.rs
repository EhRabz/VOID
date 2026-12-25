//! VOID App Maker native phone runtime (1.0.5).
//!
//! Registers one home-screen tile per custom app from the launcher
//! registry (live-pushed, see `watch_registry`), intercepts focus/select
//! so a custom app opens VOID's menu instead of a stock screen, and
//! executes validated commands on the title thread. Tile ABI adapted
//! from VISF 0.1.17 (GPL-3.0-or-later); menu model, registry and command
//! validation live in `larp_core::phone_apps`.
#[path = "void_phone_native.rs"]
mod native_calls;
#[path = "void_phone_trainer.rs"]
mod trainer_calls;
#[path = "void_phone_icons.rs"]
mod icons;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicUsize, Ordering};
static BASE: AtomicUsize = AtomicUsize::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static REFRESH: AtomicUsize = AtomicUsize::new(0);
static EVENT: AtomicUsize = AtomicUsize::new(0);
fn base()->usize { BASE.load(Ordering::Acquire) }
fn is_valid_ptr(p:usize)->bool { p>=0x10000 && p<0x0000_7fff_ffff_0000 }
unsafe fn rd<T:Copy>(p:usize)->Option<T>{ if !is_valid_ptr(p){return None;} Some(unsafe{(p as *const T).read_unaligned()}) }
pub const RVA_UI_ITEM_CREATOR_FULL_REFRESH: usize = 0x0100_C570;
pub const ENTRY_UI_ITEM_CREATOR_FULL_REFRESH: &[u8] = &[
    0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x4C, 0x8D, 0x74, 0x24, 0x28,
];
pub const RVA_UI_SCRIPT_EVENT_PUSH: usize = 0x01B9_6760;
pub const ENTRY_UI_SCRIPT_EVENT_PUSH: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x78, 0x01, 0x00, 0x00,
];
pub const RVA_UI_ITEM_CREATOR_CREATE_ITEM: usize = 0x0199_8390;
pub const ENTRY_UI_ITEM_CREATOR_CREATE_ITEM: &[u8] =
    &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x41, 0x8A, 0x58, 0x28];
pub const RVA_UI_GET_CONTAINER_IFACE_ID: usize = 0x0066_A3D0;
pub const ENTRY_UI_GET_CONTAINER_IFACE_ID: &[u8] = &[0x8B, 0x05, 0x12, 0xA7, 0x30, 0x06, 0x89, 0x01, 0xC3];
pub const RVA_PAR_REGISTER_STATIC: usize = 0x00C8_84B0;
pub const ENTRY_PAR_REGISTER_STATIC: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCB];
pub const RVA_CREATE_PAR_DATAMODEL_NODE: usize = 0x014E_7310;
pub const ENTRY_CREATE_PAR_DATAMODEL_NODE: &[u8] = &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28];
pub const RVA_PAR_DATAMODEL_BIND: usize = 0x01B1_8240;
pub const ENTRY_PAR_DATAMODEL_BIND: &[u8] = &[
    0x48, 0x89, 0x91, 0xB8, 0x04, 0x00, 0x00, 0x4C, 0x89, 0x81, 0xC0, 0x04, 0x00, 0x00,
];
pub const RVA_UI_DATAMODEL_REGISTER_ROOT: usize = 0x01B1_8260;
pub const ENTRY_UI_DATAMODEL_REGISTER_ROOT: &[u8] =
    &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x50, 0x48, 0x83, 0x3A, 0x00];
pub const RVA_REQUEST_UIAPP_TRANSITION: usize = 0x044D_0A50;
pub const ENTRY_REQUEST_UIAPP_TRANSITION: &[u8] =
    &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x89, 0xD6, 0x89, 0xCF];
pub const RVA_HASH64_NS: usize = 0x04F6_6800;
pub const ENTRY_HASH64_NS: &[u8] = &[0x89, 0xC8, 0x48, 0x8B, 0x0D, 0x27, 0x85, 0xA9, 0x04];
pub const RVA_UI_PATH_DATA_CONTEXT_VTABLE: usize = 0x0631_8D70;
pub const RVA_UI_DATAMODEL_MGR_PTR: usize = 0x09E2_4DA8;
pub const RVA_PAR_MANAGER_PTR: usize = 0x0ABC_D240;
pub const RVA_PAR_ATTR_BINDING_RW: usize = 0x0686_4BD0;
pub const RVA_PAR_ATTR_BINDING_RW_VTABLE: usize = 0x061B_5A60;
pub const HASH_UI_HOMESCREEN_APP: u32 = 0x5AF9_E133;
pub const HASH_HOMESCREEN_DYNAMIC_APP_LIST: u32 = 0x5BB4_C195;
const HASH_CELLPHONE_APP_ID: u32 = 0x6F05_0917;
const HASH_APP_TILED_TEX_ID: u32 = 0xB650_AEA9;
const HASH_IS_APP_ENABLED: u32 = 0xEA35_08CA;
const HASH_NOTIFICATION_VISIBLE: u32 = 0xF43E_B017;
const HASH_TRIGGER_PULSE_ANIM: u32 = 0x5FEF_3696;
pub const HASH_FIELD_HOME_TILE: u32 = 0xE677_E183;
const PAR_TYPE_BOOL: u8 = 0x00;
const PAR_TYPE_INT32: u8 = 0x05;
const PAR_TYPE_STRING: u8 = 0x0B;
const PAR_TYPE_STRUCT: u8 = 0x0C;
const PAR_STR_SUBTYPE_HASH32: u8 = 0x07;
const PAR_STR_SUBTYPE_HASH64: u8 = 0x0E;
const PAR_STRUCT_SUBTYPE_EMBEDDED: u8 = 0x00;
const HASH_STRUCT_HOME_TILE: u32 = 0x564f_4901;
const HASH_ROOT: u32 = 0x564f_4902;
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct ParMemberSimpleData {
    extra_attributes: u64,
    extra_data: u64,
    offset: u64,
    name_hash: u32,
    par_type: u8,
    par_subtype: u8,
    flags: u16,
    visit_flags: u16,
    extra_flags: u16,
    init_value: f64,
}

impl ParMemberSimpleData {
    const fn new(name_hash: u32, par_type: u8, init_value: f64) -> Self {
        Self {
            extra_attributes: 0,
            extra_data: 0,
            offset: 0,
            name_hash,
            par_type,
            par_subtype: 0,
            flags: 0x0001,
            visit_flags: 0xFFFF,
            extra_flags: 0,
            init_value,
        }
    }
}

#[repr(C, packed)]
#[derive(Copy, Clone)]
struct ParMemberStringData {
    extra_attributes: u64,
    extra_data: u64,
    offset: u64,
    name_hash: u32,
    par_type: u8,
    par_subtype: u8,
    flags: u16,
    visit_flags: u16,
    extra_flags: u16,
    max_len: u32,
}

impl ParMemberStringData {
    const fn new(name_hash: u32, par_subtype: u8, extra_flags: u16) -> Self {
        Self {
            extra_attributes: 0,
            extra_data: 0,
            offset: 0,
            name_hash,
            par_type: PAR_TYPE_STRING,
            par_subtype,
            flags: 0x0001,
            visit_flags: 0xFFFF,
            extra_flags,
            max_len: 0,
        }
    }
}

#[repr(C, packed)]
#[derive(Copy, Clone)]
struct ParMemberStructData {
    extra_attributes: u64,
    extra_data: u64,
    offset: u64,
    name_hash: u32,
    par_type: u8,
    par_subtype: u8,
    flags: u16,
    visit_flags: u16,
    extra_flags: u16,
    structure_ptr: u64,
    _reserved: [u8; 20],
}

impl ParMemberStructData {
    const fn new_embedded(name_hash: u32) -> Self {
        Self {
            extra_attributes: 0,
            extra_data: 0,
            offset: 0,
            name_hash,
            par_type: PAR_TYPE_STRUCT,
            par_subtype: PAR_STRUCT_SUBTYPE_EMBEDDED,
            flags: 0x0001,
            visit_flags: 0xFFFF,
            extra_flags: 0,
            structure_ptr: 0,
            _reserved: [0u8; 20],
        }
    }
}

#[repr(C, packed)]
struct ParStructureStaticData<const N: usize> {
    par_struct: usize,
    blob_ptr: usize,
    struct_name_hash: u32,
    struct_size: u32,
    flags: u16,
    member_offsets: [u32; N],
}

#[repr(C, align(8))]
struct UiDataModelPathBuf {
    span_ptr: usize,
    span_len: usize,
    hashes: [u32; 48],
    count: i32,
    _pad: i32,
}

impl UiDataModelPathBuf {
 fn empty()->Self { Self { span_ptr:0, span_len:0, hashes:[0;48], count:0, _pad:0 } }
    fn pair(h0: u32, h1: u32) -> Self {
        let mut hashes = [0u32; 48];
        hashes[0] = h0;
        hashes[1] = h1;
        Self {
            span_ptr: 0,
            span_len: 2,
            hashes,
            count: 2,
            _pad: 0,
        }
    }

    #[inline]
    fn fix_span_ptr(&mut self) {
        self.span_ptr = self.hashes.as_ptr() as usize;
    }
}

#[repr(C, align(8))]
struct PathDataContext {
    vtable: usize,
    refcount: u32,
    _pad: u32,
    path: UiDataModelPathBuf,
}

#[repr(C, align(8))]
struct UiItemDesc {
    _unused: [usize; 3],
    data_context: usize,
    template_hash: u32,
    _pad: u32,
    is_selected: u8,
    _pad2: [u8; 7],
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct SharedPtr16 {
    ptr: usize,
    ctrl: usize,
}

struct SyncCell<T>(UnsafeCell<T>);
unsafe impl<T> Sync for SyncCell<T> {}
impl<T> SyncCell<T> {
    const fn new(v: T) -> Self {
        Self(UnsafeCell::new(v))
    }
    #[inline]
    fn get(&self) -> *mut T {
        self.0.get()
    }
}

#[repr(C, align(8))]
#[derive(Copy, Clone)]
struct HomeTileData {
    cellphone_app_id: u32,
    is_app_enabled: i32,
    app_tiled_tex_id: u64,
    notification_visible: u8,
    trigger_pulse_anim: u8,
    _pad: [u8; 6],
}

#[repr(C, packed)]
struct HomeTileBlob {
    blob_flags: u8,
    member_count: u16,
    rel_offsets: [u16; 5],
    m_app_id: ParMemberStringData,
    m_tex_id: ParMemberStringData,
    m_enabled: ParMemberSimpleData,
    m_notif: ParMemberSimpleData,
    m_pulse: ParMemberSimpleData,
}

impl HomeTileBlob {
    const fn new() -> Self {
        Self {
            blob_flags: 0,
            member_count: 5,
            rel_offsets: [
                core::mem::offset_of!(Self, m_app_id) as u16,
                core::mem::offset_of!(Self, m_tex_id) as u16,
                core::mem::offset_of!(Self, m_enabled) as u16,
                core::mem::offset_of!(Self, m_notif) as u16,
                core::mem::offset_of!(Self, m_pulse) as u16,
            ],
            m_app_id: ParMemberStringData::new(HASH_CELLPHONE_APP_ID, PAR_STR_SUBTYPE_HASH32, 0x0000),
            m_tex_id: ParMemberStringData::new(HASH_APP_TILED_TEX_ID, PAR_STR_SUBTYPE_HASH64, 0x0002),
            m_enabled: ParMemberSimpleData::new(HASH_IS_APP_ENABLED, PAR_TYPE_INT32, 1.0),
            m_notif: ParMemberSimpleData::new(HASH_NOTIFICATION_VISIBLE, PAR_TYPE_BOOL, 0.0),
            m_pulse: ParMemberSimpleData::new(HASH_TRIGGER_PULSE_ANIM, PAR_TYPE_BOOL, 0.0),
        }
    }
}

static HOME_TILE_STATIC: SyncCell<ParStructureStaticData<5>> = SyncCell::new(ParStructureStaticData {
    par_struct: 0,
    blob_ptr: 0,
    struct_name_hash: HASH_STRUCT_HOME_TILE,
    struct_size: core::mem::size_of::<HomeTileData>() as u32,
    flags: 0x0180,
    member_offsets: [
        core::mem::offset_of!(HomeTileData, cellphone_app_id) as u32,
        core::mem::offset_of!(HomeTileData, app_tiled_tex_id) as u32,
        core::mem::offset_of!(HomeTileData, is_app_enabled) as u32,
        core::mem::offset_of!(HomeTileData, notification_visible) as u32,
        core::mem::offset_of!(HomeTileData, trigger_pulse_anim) as u32,
    ],
});

fn get_ui_datamodel_mgr(b: usize) -> Option<usize> {
    let mgr = unsafe { rd::<usize>(b + RVA_UI_DATAMODEL_MGR_PTR)? };
    if !is_valid_ptr(mgr) {
        return None;
    }
    if unsafe { rd::<u8>(mgr + 0x82B10) } != Some(1) {
        return None;
    }
    Some(mgr)
}

unsafe fn register_par_structure<const N: usize>(
    b: usize,
    static_data: *mut ParStructureStaticData<N>,
    blob_ptr: *mut u8,
    rw_attr_ptr: usize,
) -> Option<usize> {
    unsafe {
        let count = core::ptr::read_unaligned(blob_ptr.add(1) as *const u16) as usize;
        debug_assert_eq!(count, N);
        for i in 0..count {
            let rel_off = core::ptr::read_unaligned(blob_ptr.add(3 + i * 2) as *const u16) as usize;
            core::ptr::write_unaligned(blob_ptr.add(rel_off) as *mut u64, rw_attr_ptr as u64);
        }
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*static_data).blob_ptr), blob_ptr as usize);
    }
    let register_static: unsafe extern "win64" fn(usize, usize) -> usize =
        unsafe { core::mem::transmute(b + RVA_PAR_REGISTER_STATIC) };
    let par_struct = unsafe { register_static(static_data as usize, 0) };
    is_valid_ptr(par_struct).then_some(par_struct)
}

unsafe fn bind_and_register_node(
    b: usize,
    ui_mgr: usize,
    root_hash: u32,
    par_struct: usize,
    cpp_struct: usize,
    own_slot: *mut SharedPtr16,
) -> bool {
    let create_node: unsafe extern "win64" fn(*mut SharedPtr16, *const u32) =
        unsafe { core::mem::transmute(b + RVA_CREATE_PAR_DATAMODEL_NODE) };
    let mut sp = SharedPtr16::default();
    let hash_val = root_hash;
    unsafe { create_node(&mut sp, &hash_val) };
    if !is_valid_ptr(sp.ptr) || !is_valid_ptr(sp.ctrl) {
        return false;
    }

    let bind_node: unsafe extern "win64" fn(usize, usize, usize, u32) =
        unsafe { core::mem::transmute(b + RVA_PAR_DATAMODEL_BIND) };
    unsafe { bind_node(sp.ptr, cpp_struct, par_struct, 0) };
    unsafe { *own_slot = sp };

    let strong_ref = unsafe { &*((sp.ctrl + 8) as *const AtomicI32) };
    strong_ref.fetch_add(1, Ordering::AcqRel);
    let mut sp_iface = SharedPtr16 {
        ptr: sp.ptr + 8,
        ctrl: sp.ctrl,
    };
    let register_root: unsafe extern "win64" fn(usize, *mut SharedPtr16) =
        unsafe { core::mem::transmute(b + RVA_UI_DATAMODEL_REGISTER_ROOT) };
    unsafe { register_root(ui_mgr, &mut sp_iface) };
    true
}

unsafe fn read_node_path(node: usize) -> Option<(u32, u32, u32, i32)> {
    if !is_valid_ptr(node) {
        return None;
    }
    let vt = unsafe { rd::<usize>(node)? };
    if !is_valid_ptr(vt) {
        return None;
    }
    let get_path_fn = unsafe { rd::<usize>(vt + 0x80)? };
    if !is_valid_ptr(get_path_fn) {
        return None;
    }
    let mut buf = UiDataModelPathBuf::empty();
    let f: unsafe extern "win64" fn(usize, *mut UiDataModelPathBuf) =
        unsafe { core::mem::transmute(get_path_fn) };
    unsafe { f(node, &mut buf) };
    if buf.count >= 3 {
        Some((buf.hashes[0], buf.hashes[1], buf.hashes[2], buf.count))
    } else if buf.count == 2 {
        Some((buf.hashes[0], buf.hashes[1], 0, 2))
    } else if buf.count == 1 {
        Some((buf.hashes[0], 0, 0, 1))
    } else {
        None
    }
}

/// Resolves `target_container` from `target_ui_obj` using the exact `0x14100C58B..0x14100C599` sequence.
unsafe fn query_target_container(b: usize, target_ui_obj: usize) -> Option<usize> {
    if !is_valid_ptr(target_ui_obj) {
        return None;
    }
    let mut iface_id = 0u32;
    let get_iface: unsafe extern "win64" fn(*mut u32) =
        unsafe { core::mem::transmute(b + RVA_UI_GET_CONTAINER_IFACE_ID) };
    unsafe { get_iface(&mut iface_id) };
    let vt = unsafe { rd::<usize>(target_ui_obj)? };
    if !is_valid_ptr(vt) {
        return None;
    }
    let qi = unsafe { rd::<usize>(vt + 8)? };
    if !is_valid_ptr(qi) {
        return None;
    }
    let qi_fn: unsafe extern "win64" fn(usize, *const u32) -> usize = unsafe { core::mem::transmute(qi) };
    let container = unsafe { qi_fn(target_ui_obj, &iface_id) };
    is_valid_ptr(container).then_some(container)
}



#[repr(C, packed)]
struct RootBlob {
    flags: u8,
    count: u16,
    offsets: [u16; 1],
    tile: ParMemberStructData,
}
static ROOT_BLOB: SyncCell<RootBlob> = SyncCell::new(RootBlob {
    flags: 0,
    count: 1,
    offsets: [5],
    tile: ParMemberStructData::new_embedded(HASH_FIELD_HOME_TILE),
});
static ROOT_STATIC: SyncCell<ParStructureStaticData<1>> = SyncCell::new(ParStructureStaticData {
    par_struct: 0,
    blob_ptr: 0,
    struct_name_hash: HASH_ROOT,
    struct_size: core::mem::size_of::<HomeTileData>() as u32,
    flags: 0x0180,
    member_offsets: [0],
});
static TILE_BLOB: SyncCell<HomeTileBlob> = SyncCell::new(HomeTileBlob::new());

const MAX_TILES: usize = larp_core::phone_apps::MAX_APPS;
const ROOT_HASH_BASE: u32 = 0x564F_5000;
static TILES: SyncCell<[HomeTileData; MAX_TILES]> = SyncCell::new(
    [HomeTileData {
        cellphone_app_id: 0,
        is_app_enabled: 0,
        app_tiled_tex_id: 0,
        notification_visible: 0,
        trigger_pulse_anim: 0,
        _pad: [0; 6],
    }; MAX_TILES],
);
static OWN: SyncCell<[SharedPtr16; MAX_TILES]> =
    SyncCell::new([SharedPtr16 { ptr: 0, ctrl: 0 }; MAX_TILES]);
/// Native id bound to each slot, 0 = free. Slots are never unbound once
/// registered (the title owns the node); removal disables the tile and
/// stops injecting it, which is the safe cleanup.
static SLOT_APP: [AtomicU32; MAX_TILES] = [const { AtomicU32::new(0) }; MAX_TILES];
static SLOT_BOUND: [AtomicBool; MAX_TILES] = [const { AtomicBool::new(false) }; MAX_TILES];
static SCHEMAS: AtomicBool = AtomicBool::new(false);
static SCHEMA_ATTEMPTED: AtomicBool = AtomicBool::new(false);
static ROOT_SCHEMA: AtomicUsize = AtomicUsize::new(0);
static STOCK_TEX: AtomicU64 = AtomicU64::new(0);
static FOCUSED_APP: AtomicU32 = AtomicU32::new(0);

#[path = "void_phone_banner.rs"]
mod native_banner;

fn root_hash(slot: usize) -> u32 {
    ROOT_HASH_BASE + slot as u32
}

/// Register the tile/root PAR schemas once. Same schema the 1.2.0 probe
/// proved; each app gets its own root node (distinct root hash) bound to
/// its own tile data, so names/ids never alias between apps.
unsafe fn ensure_schemas(b: usize) -> Option<usize> {
    if SCHEMAS.load(Ordering::Acquire) {
        return Some(ROOT_SCHEMA.load(Ordering::Acquire));
    }
    let mgr = get_ui_datamodel_mgr(b)?;
    let _ = mgr;
    if !unsafe { rd::<usize>(b + RVA_PAR_MANAGER_PTR) }.is_some_and(is_valid_ptr) {
        return None;
    }
    let rw = b + RVA_PAR_ATTR_BINDING_RW;
    if unsafe { rd::<usize>(rw) } != Some(b + RVA_PAR_ATTR_BINDING_RW_VTABLE) {
        return None;
    }
    if SCHEMA_ATTEMPTED.swap(true, Ordering::AcqRel) {
        return None;
    }
    let hash: unsafe extern "win64" fn(u32, *const i8) -> u64 =
        unsafe { core::mem::transmute(b + RVA_HASH64_NS) };
    // Placeholder stock texture for every tile until the phone render
    // target is identified (see VOID_PHONE_RT_PROBE); the custom icon is
    // normalized/cached by the launcher and shown in the app menu header
    // data. No stock texture is overwritten.
    STOCK_TEX.store(unsafe { hash(2, c"APP_ICON_CRYPTO".as_ptr()) }, Ordering::Release);
    let Some(tile) =
        (unsafe { register_par_structure(b, HOME_TILE_STATIC.get(), TILE_BLOB.get().cast(), rw) })
    else {
        tracing::warn!("VOID phone: tile schema failed");
        return None;
    };
    unsafe {
        core::ptr::write_unaligned(
            core::ptr::addr_of_mut!((*ROOT_BLOB.get()).tile.structure_ptr),
            tile as u64,
        )
    };
    let Some(root) =
        (unsafe { register_par_structure(b, ROOT_STATIC.get(), ROOT_BLOB.get().cast(), rw) })
    else {
        tracing::warn!("VOID phone: root schema failed");
        return None;
    };
    ROOT_SCHEMA.store(root, Ordering::Release);
    unsafe { native_banner::register_schema(b, rw); }
    SCHEMAS.store(true, Ordering::Release);
    tracing::info!("VOID phone: PAR schemas registered");
    Some(root)
}

/// Bind (once) and refresh the tile data for one slot.
unsafe fn sync_slot(b: usize, mgr: usize, root_schema: usize, slot: usize, app: &larp_core::phone_apps::AppDef) -> bool {
    let bound = SLOT_APP[slot].load(Ordering::Acquire);
    if bound != app.native_id {
        if SLOT_BOUND[slot].load(Ordering::Acquire) {
            // Slot was bound to a removed app; its node still points at this
            // tile data, so reusing the slot for a new app is exactly the
            // live-update path. Root hash stays with the slot.
            tracing::info!(
                slot,
                old = format_args!("{bound:#x}"),
                new = format_args!("{:#x}", app.native_id),
                "VOID phone: tile slot reassigned"
            );
        } else {
            let ok = unsafe {
                bind_and_register_node(
                    b,
                    mgr,
                    root_hash(slot),
                    root_schema,
                    TILES.get().cast::<HomeTileData>().add(slot) as usize,
                    &mut *OWN.get().cast::<SharedPtr16>().add(slot),
                )
            };
            if !ok {
                tracing::warn!(slot, app = %app.name, "VOID phone: root bind failed");
                return false;
            }
        }
        SLOT_BOUND[slot].store(true, Ordering::Release);
        SLOT_APP[slot].store(app.native_id, Ordering::Release);
    }
    let tile = unsafe { &mut *TILES.get().cast::<HomeTileData>().add(slot) };
    tile.cellphone_app_id = app.native_id;
    tile.is_app_enabled = 1;
    let custom_icon = icons::key(&app.icon_key);
    tile.app_tiled_tex_id = custom_icon.unwrap_or_else(|| STOCK_TEX.load(Ordering::Acquire));
    if std::env::var_os("VOID_PHONE_LOG_EVENTS").is_some() {
        tracing::info!(slot, app = %app.name, icon_key = %app.icon_key,
            tiled_tex_id = format_args!("{:#x}", tile.app_tiled_tex_id), native_icon = custom_icon.is_some(),
            "VOID phone: home tile image binding");
    }
    tile.notification_visible = 0;
    tile.trigger_pulse_anim = 0;
    true
}

thread_local! {
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

unsafe extern "win64" fn refresh(creator: usize, node: usize, target: usize) -> u32 {
    unsafe {
        let orig: unsafe extern "win64" fn(usize, usize, usize) -> u32 =
            core::mem::transmute(REFRESH.load(Ordering::Acquire));
        let ret = orig(creator, node, target);
        if !READY.load(Ordering::Acquire) || BUSY.with(|c| c.get()) {
            return ret;
        }
        if !matches!(
            read_node_path(node),
            Some((HASH_UI_HOMESCREEN_APP, HASH_HOMESCREEN_DYNAMIC_APP_LIST, _, _))
        ) {
            return ret;
        }
        larp_core::phone_apps::note_homescreen();
        let registry = larp_core::phone_apps::registry_snapshot();
        if registry.apps.is_empty() {
            for slot in 0..MAX_TILES {
                if SLOT_APP[slot].swap(0, Ordering::AcqRel) != 0 {
                    (*TILES.get().cast::<HomeTileData>().add(slot)).is_app_enabled = 0;
                }
            }
            FOCUSED_APP.store(0, Ordering::Release);
            native_banner::clear();
            return ret;
        }
        let b = base();
        let focused = FOCUSED_APP.load(Ordering::Acquire);
        if focused != 0 {
            if let Some(app) = registry.app_by_native(focused) {
                native_banner::focus(&app.name);
            } else {
                FOCUSED_APP.store(0, Ordering::Release);
                native_banner::clear();
            }
        }
        BUSY.with(|c| c.set(true));
        if let Some(container) = query_target_container(b, target) {
            if let (Some(root_schema), Some(mgr)) = (ensure_schemas(b), get_ui_datamodel_mgr(b)) {
                let count = rd::<u32>(container + 0x16c).unwrap_or(u32::MAX);
                let mut injected = 0u32;
                for (slot, app) in registry.apps.iter().enumerate().take(MAX_TILES) {
                    if count + injected >= 32 {
                        tracing::warn!("VOID phone: home container full at {count}, skipping {}", app.name);
                        break;
                    }
                    if !sync_slot(b, mgr, root_schema, slot, app) {
                        continue;
                    }
                    let mut ctx = PathDataContext {
                        vtable: b + RVA_UI_PATH_DATA_CONTEXT_VTABLE,
                        refcount: 1,
                        _pad: 0,
                        path: UiDataModelPathBuf::pair(root_hash(slot), HASH_FIELD_HOME_TILE),
                    };
                    ctx.path.fix_span_ptr();
                    let desc = UiItemDesc {
                        _unused: [0; 3],
                        data_context: &ctx as *const _ as usize,
                        template_hash: 0,
                        _pad: 0,
                        is_selected: 0,
                        _pad2: [0; 7],
                    };
                    let create: unsafe extern "win64" fn(usize, usize, *const UiItemDesc, u32) =
                        core::mem::transmute(b + RVA_UI_ITEM_CREATOR_CREATE_ITEM);
                    create(creator, container, &desc, count + injected);
                    injected += 1;
                }
                // Disable slots whose app was removed by a live push.
                for slot in registry.apps.len()..MAX_TILES {
                    if SLOT_APP[slot].load(Ordering::Acquire) != 0 {
                        (*TILES.get().cast::<HomeTileData>().add(slot)).is_app_enabled = 0;
                        SLOT_APP[slot].store(0, Ordering::Release);
                    }
                }
                tracing::info!(
                    "VOID phone: injected {injected}/{} custom tiles at index {count} (container now {:?})",
                    registry.apps.len(),
                    rd::<u32>(container + 0x16c)
                );
            }
        }
        BUSY.with(|c| c.set(false));
        ret
    }
}

const EVENT_FOCUS: u32 = 0x9847_50E7;
const EVENT_SELECT: u32 = 0xB841_988C;
const EVENT_SELECT_ALT_A: u32 = 0xE15D_E0A1;
const EVENT_SELECT_ALT_B: u32 = 0x9C7D_AD63;

unsafe extern "win64" fn event(mgr: usize, channel: u32, ptr: usize) {
    unsafe {
        let orig: unsafe extern "win64" fn(usize, u32, usize) =
            core::mem::transmute(EVENT.load(Ordering::Acquire));
        if !READY.load(Ordering::Acquire) || BUSY.with(|c| c.get()) {
            orig(mgr, channel, ptr);
            return;
        }
        if matches!(channel, 0xC44A_10D7 | 0xF8B7_61CE) {
            if let (Some(e), Some(h)) = (rd::<u32>(ptr), rd::<u32>(ptr + 8)) {
                if std::env::var_os("VOID_PHONE_LOG_EVENTS").is_some() {
                    tracing::info!(
                        channel = format_args!("{channel:#x}"),
                        event = format_args!("{e:#x}"),
                        arg = format_args!("{h:#x}"),
                        menu_open = larp_core::phone_apps::menu_open(),
                        "VOID phone: event"
                    );
                }
                let registry = larp_core::phone_apps::registry_snapshot();
                let is_custom = |id: u32| registry.app_by_native(id).is_some();
                if e == EVENT_FOCUS {
                    if is_custom(h) {
                        FOCUSED_APP.store(h, Ordering::Release);
                        native_banner::focus(&registry.app_by_native(h).unwrap().name);
                        tracing::info!(app = format_args!("{h:#x}"), name = %registry.app_by_native(h).unwrap().name, "VOID phone: custom tile focused");
                        return;
                    }
                    FOCUSED_APP.store(0, Ordering::Release);
                    native_banner::clear();
                }
                // Clear the override on native exit/pocket events; other apps keep their own names.
                if matches!(e, 0x728E_4B44 | 0xBF6F_79CF | 0xDE4D_21CB | 0x15CA_731E)
                    || matches!(h, 0x728E_4B44 | 0xBF6F_79CF | 0xDE4D_21CB | 0x15CA_731E)
                {
                    FOCUSED_APP.store(0, Ordering::Release);
                    native_banner::clear();
                    if larp_core::phone_apps::menu_open() { larp_core::phone_apps::close_app(); }
                    orig(mgr, channel, ptr);
                    return;
                }
                let focused = FOCUSED_APP.load(Ordering::Acquire);
                let selected = if is_custom(h) && (e == EVENT_SELECT || matches!(e, EVENT_SELECT_ALT_A | EVENT_SELECT_ALT_B)) {
                    Some(h)
                } else if focused != 0
                    && is_custom(focused)
                    && (matches!(e, EVENT_SELECT_ALT_A | EVENT_SELECT_ALT_B)
                        || matches!(h, EVENT_SELECT_ALT_A | EVENT_SELECT_ALT_B)
                        || (e == EVENT_SELECT && (h == 0 || h == EVENT_SELECT)))
                {
                    Some(focused)
                } else {
                    None
                };
                if let Some(native_id) = selected {
                    if larp_core::phone_apps::menu_open() {
                        return;
                    }
                    match larp_core::phone_apps::open_app(native_id) {
                        Some(name) => {
                            native_banner::clear();
                            tracing::info!(%name, "VOID phone: custom app opened (no stock transition)");
                            return;
                        }
                        None => {
                            tracing::warn!(
                                app = format_args!("{native_id:#x}"),
                                "VOID phone: select for unknown custom app, passing through"
                            );
                        }
                    }
                }
                // Forward lifecycle and other native events. GameInput
                // owns the menu buttons, not the title's entire event bus.
            }
        }
        orig(mgr, channel, ptr);
    }
}

// ---------------------------------------------------------------------------
// Command execution (title update thread: called from hooks::ingame_ticking)
// ---------------------------------------------------------------------------

/// Globals for the supported build, from `larp_game::hooks::Weather`
/// (clock layout in `weather.rs`: hour at clock+0x10).
mod title {
    pub const CLOCK: usize = 0xAB5_CDC0;
    pub const CLOCK_PAUSED_FLAG: usize = 0x7F0_28B3;
    pub const CLOCK_DIRTY: usize = 0x7F0_28E9;
    pub const CLOCK_MS_ACCUMULATOR: usize = 0x7F0_28EC;
    pub const CLEAR_FORCED_WEATHER: usize = 0x237_0E70;
    pub const OVERRIDE_TYPE_IDX: usize = 0xAB4_6418;
}

pub(crate) fn tick_commands() {
    if READY.load(Ordering::Acquire) { trainer_calls::tick(); }
    // Direct trainer requests are never consumed by the script interpreter hook.
    if READY.load(Ordering::Acquire) && larp_core::phone_apps::commands_pending() {
        for command in larp_core::phone_apps::drain_trainer_commands() {
            let action = match command {
                larp_core::phone_apps::Command::Trainer(action) => action,
                larp_core::phone_apps::Command::TeleportWaypoint => larp_core::phone_apps::TrainerAction::WaypointTeleport,
                _ => continue,
            };
            {
                let status = trainer_calls::execute(action).unwrap_or_else(|e| e);
                tracing::info!(?action, %status, "VOID trainer: command result");
                larp_core::phone_apps::set_status(status);
            }
        }
    }
    // A native hook owns the queue while installed. If no valid script context
    // becomes available, reject queued actions instead of calling on the wrong thread.
    static WAIT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if native_calls::installed() {
        let mut wait = WAIT.lock().unwrap_or_else(|e| e.into_inner());
        if !larp_core::phone_apps::commands_pending() { *wait = None; return; }
        if wait.get_or_insert_with(std::time::Instant::now).elapsed().as_secs() < 5 { return; }
        *wait = None;
        tracing::warn!("VOID phone native bridge: no valid script context for 5 seconds");
    }
    process_commands(false);
}
pub(super) fn tick_commands_on_script() { process_commands(true); }
fn process_commands(on_script: bool) {
    if !READY.load(Ordering::Acquire) { return; }
    if !larp_core::phone_apps::commands_pending() { return; }
    for command in larp_core::phone_apps::drain_commands() {
        let status = execute_command(&command, on_script);
        tracing::info!(command = %command.describe(), %status, "VOID phone: command result");
        larp_core::phone_apps::set_status(status);
    }
}

// Shared by App Maker and AutoBench; execute in the same script context.
pub(super) fn execute_command(command: &larp_core::phone_apps::Command, on_script: bool) -> String {
    use larp_core::phone_apps::Command;
    let b = base();
    match command {
        Command::Notify(message) => message.clone(),
        Command::SetTime { hour, minute, second } => {
            // Direct CClock write + dirty flag, the fields the native
            // setter chain updates (catalog note for SET_CLOCK_TIME).
            unsafe {
                let clock = b + title::CLOCK;
                ((clock + 0x10) as *mut i32).write_unaligned(i32::from(*hour));
                ((clock + 0x14) as *mut i32).write_unaligned(i32::from(*minute));
                ((clock + 0x18) as *mut i32).write_unaligned(i32::from(*second));
                ((clock + 0x1C) as *mut i32).write_unaligned(0);
                ((b + title::CLOCK_MS_ACCUMULATOR) as *mut i32).write_unaligned(0);
                ((b + title::CLOCK_DIRTY) as *mut u8).write_volatile(1);
            }
            format!("Time set to {hour:02}:{minute:02}")
        }
        Command::FreezeTime(enabled) => {
            unsafe {
                ((b + title::CLOCK_PAUSED_FLAG) as *mut u8)
                    .write_volatile(u8::from(*enabled));
            }
            if *enabled { "Time frozen".into() } else { "Time resumed".into() }
        }
        Command::ClearWeather => {
            unsafe {
                let clear: unsafe extern "win64" fn() -> u64 =
                    core::mem::transmute(b + title::CLEAR_FORCED_WEATHER);
                let _ = clear();
                ((b + title::OVERRIDE_TYPE_IDX) as *mut i32).write_unaligned(-1);
            }
            "Weather override cleared".into()
        }
        other if on_script => native_calls::execute(other).unwrap_or_else(|e| e),
        other => {
            tracing::warn!(
                command = %other.describe(),
                "VOID phone: command requires the experimental native script bridge"
            );
            format!("{}: native script bridge unavailable", other.describe())
        }
    }
}

// ---------------------------------------------------------------------------
// Registry watcher: live push IPC. The launcher atomically writes
// registry.json; this thread polls it, applies changes without a restart,
// and writes live-ack.json + a stdout line the launcher surfaces.
// ---------------------------------------------------------------------------

fn apps_path() -> std::path::PathBuf {
    if let Some(path) = std::env::var_os("VOID_APPS_PATH") {
        return std::path::PathBuf::from(path);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return std::path::PathBuf::from(local).join("VOID").join("apps").join("registry.json");
    }
    std::path::PathBuf::from("apps").join("registry.json")
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn write_ack(path: &std::path::Path, generation: u64, apps: usize, warnings: &[String], error: Option<&str>) {
    let Some(dir) = path.parent() else { return };
    let _ = std::fs::create_dir_all(dir);
    let warnings_json = warnings
        .iter()
        .map(|w| format!("{:?}", w))
        .collect::<Vec<_>>()
        .join(",");
    let error_json = error.map(|e| format!("{:?}", e)).unwrap_or_else(|| "null".into());
    let body = format!(
        "{{\"generation\":{generation},\"apps\":{apps},\"warnings\":[{warnings_json}],\"error\":{error_json},\"pid\":{}}}",
        std::process::id()
    );
    let tmp = dir.join("live-ack.json.tmp");
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("live-ack.json"));
    }
}

fn watch_registry() {
    let path = apps_path();
    tracing::info!(path = %path.display(), "VOID phone: watching App Maker registry");
    let mut last_hash: Option<u64> = None;
    loop {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let hash = content_hash(&bytes);
                if last_hash != Some(hash) {
                    last_hash = Some(hash);
                    match std::str::from_utf8(&bytes)
                        .map_err(|e| e.to_string())
                        .and_then(larp_core::phone_apps::parse_registry)
                    {
                        Ok(registry) => {
                            let generation = registry.generation;
                            let apps = registry.apps.len();
                            let warnings = registry.warnings.clone();
                            for warning in &warnings {
                                tracing::warn!(%warning, "VOID phone: registry warning");
                            }
                            for app in &registry.apps {
                                tracing::info!(app_id = %app.id, native_id = format_args!("{:#x}", app.native_id), name = %app.name, icon_key = %app.icon_key, "VOID phone: app mapping");
                            }
                            if native_calls::script_installed() {
                                if let Some(dir) = path.parent() { icons::queue(&registry, dir); }
                            }
                            larp_core::phone_apps::set_registry(registry);
                            write_ack(&path, generation, apps, &warnings, None);
                            println!("VOID_APPS applied generation={generation} apps={apps}");
                            tracing::info!(generation, apps, "VOID phone: registry applied (live)");
                        }
                        Err(error) => {
                            tracing::warn!(%error, "VOID phone: registry rejected, keeping last good apps");
                            write_ack(&path, 0, larp_core::phone_apps::app_count(), &[], Some(&error));
                            println!("VOID_APPS rejected error={error}");
                        }
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if last_hash.take().is_some() {
                    larp_core::phone_apps::set_registry(Default::default());
                    write_ack(&path, 0, 0, &[], None);
                    println!("VOID_APPS applied generation=0 apps=0");
                }
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "VOID phone: registry read failed");
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

pub(crate) fn finish_banner(b: usize) {
    if READY.load(Ordering::Acquire) && b == base() {
        // SAFETY: called only by the pre-entry callback for this mapped image.
        unsafe { native_banner::finish_text(b); }
    }
}

pub fn install(hash: &str, b: usize) {
    tracing::info!("VOID phone: App Maker runtime 1.0.5 initializing");
    // The AFK environment bridge must work even with App Maker disabled.
    if hash == "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93"
        && native_calls::benchmark_enabled()
    {
        BASE.store(b, Ordering::Release);
        native_calls::install(b);
    }
    if std::env::var("VOID_PHONE_PROBE").ok().as_deref() == Some("0")
        || std::env::var("VOID_APPS").ok().as_deref() == Some("0")
    {
        tracing::info!("VOID phone: explicitly disabled");
        return;
    }
    if hash != "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93" {
        tracing::warn!("VOID phone: unsupported game hash");
        return;
    }
    unsafe {
        let check = |rva: usize, entry: &[u8], name: &str| -> bool {
            let ok = core::slice::from_raw_parts((b + rva) as *const u8, entry.len()) == entry;
            if !ok {
                tracing::warn!("VOID phone: ABI mismatch {name}");
            }
            ok
        };
        if !check(RVA_UI_ITEM_CREATOR_FULL_REFRESH, ENTRY_UI_ITEM_CREATOR_FULL_REFRESH, "UI_ITEM_CREATOR_FULL_REFRESH")
            || !check(RVA_UI_SCRIPT_EVENT_PUSH, ENTRY_UI_SCRIPT_EVENT_PUSH, "UI_SCRIPT_EVENT_PUSH")
            || !check(RVA_UI_ITEM_CREATOR_CREATE_ITEM, ENTRY_UI_ITEM_CREATOR_CREATE_ITEM, "UI_ITEM_CREATOR_CREATE_ITEM")
            || !check(RVA_UI_GET_CONTAINER_IFACE_ID, ENTRY_UI_GET_CONTAINER_IFACE_ID, "UI_GET_CONTAINER_IFACE_ID")
            || !check(RVA_PAR_REGISTER_STATIC, ENTRY_PAR_REGISTER_STATIC, "PAR_REGISTER_STATIC")
            || !check(RVA_CREATE_PAR_DATAMODEL_NODE, ENTRY_CREATE_PAR_DATAMODEL_NODE, "CREATE_PAR_DATAMODEL_NODE")
            || !check(RVA_PAR_DATAMODEL_BIND, ENTRY_PAR_DATAMODEL_BIND, "PAR_DATAMODEL_BIND")
            || !check(RVA_UI_DATAMODEL_REGISTER_ROOT, ENTRY_UI_DATAMODEL_REGISTER_ROOT, "UI_DATAMODEL_REGISTER_ROOT")
            || !check(RVA_REQUEST_UIAPP_TRANSITION, ENTRY_REQUEST_UIAPP_TRANSITION, "REQUEST_UIAPP_TRANSITION")
            || !check(RVA_HASH64_NS, ENTRY_HASH64_NS, "HASH64_NS")
        {
            return;
        }
        BASE.store(b, Ordering::Release);
        if let Err(e) = larp_loader::detour(
            b + RVA_UI_ITEM_CREATOR_FULL_REFRESH,
            ENTRY_UI_ITEM_CREATOR_FULL_REFRESH,
            &[],
            refresh as *const () as usize,
            &REFRESH,
        ) {
            tracing::warn!("VOID phone: refresh hook {e}");
            return;
        }
        if let Err(e) = larp_loader::detour(
            b + RVA_UI_SCRIPT_EVENT_PUSH,
            ENTRY_UI_SCRIPT_EVENT_PUSH,
            &[],
            event as *const () as usize,
            &EVENT,
        ) {
            tracing::warn!("VOID phone: event hook {e}");
            return;
        }
        larp_hle::phone_hold::verify(b);
        larp_hle::phone_hold::install();
        native_banner::install(b);
        icons::install(b);
        native_calls::install(b);
        READY.store(true, Ordering::Release);
        std::thread::spawn(watch_registry);
        tracing::info!("VOID phone: App Maker runtime installed");
    }
}
