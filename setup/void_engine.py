from pathlib import Path
import shader_build
from cold_pipeline import patch_pipeline
import headless_warm
import warning_cleanup
import sm610
import hashlib, json, os, re, shutil, subprocess, sys, time, urllib.request, zipfile

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / 'bin' / 'larp.exe'
BACKUP = ROOT / 'setup' / 'original' / 'larp.exe'
MARKER = ROOT / 'setup' / 'engine.json'
WORK = ROOT / 'setup' / 'engine-build'
COMMIT = 'a52133514dc98c47967c915f0180b2de70d8b831'
ORIGINAL = '707489256d31344c0f3e9d31e070d7f6362219eb52a646494078483cd64a155b'
LOOK = 'crates/larp-hle/src/settings/look.rs'
MENU = 'crates/larp-hle/src/settings/menu.rs'
DLSS = 'crates/larp-gpu/src/dlss.rs'
MOUSE = 'crates/larp-hle/src/modules/gameinput/mouse.rs'
VEHICLE = 'crates/larp-hle/src/vehicle.rs'
SETTINGS = 'crates/larp-hle/src/settings.rs'
LIFECYCLE = 'crates/larp-hle/src/modules/lifecycle.rs'
CARDZONES = 'crates/larp-gpu/src/cardzones.rs'
MIPS = 'crates/larp-gpu/src/mips.rs'
HOST = 'crates/larp-gpu/src/host.rs'
PERF = 'crates/larp-gpu/src/overlay/perf.rs'
OVERLAY = 'crates/larp-gpu/src/overlay.rs'
SMALL = 'crates/larp-gpu/src/overlay/painted/small.rs'
BUILD_RS = 'apps/larp/build.rs'
PIPELINE_MAKE = 'crates/larp-gpu/src/pipeline/make.rs'
WARM_MAIN = 'apps/larp/src/main.rs'
WARM_RUN = 'apps/larp/src/run.rs'
WARM_GPU = 'crates/larp-gpu/src/pipeline.rs'
WARM_HLE = 'crates/larp-hle/src/lib.rs'
CLEAN_EXTRA = 'crates/larp-hle/src/settings/extra.rs'
CLEAN_FILE = 'crates/larp-hle/src/settings/file.rs'
CLEAN_GUARD = 'apps/larp/src/heap_events/view_guard.rs'
SM_AGILITY = 'apps/larp/src/agility.rs'
SM_REPLACE = 'crates/larp-gpu/src/shader_replace.rs'
HASHES = {VEHICLE:'422f6eb6dacc317321833c113ddcd6df3a460648', SM_AGILITY:'9bd96e3c45d179537afddc1903a31683dc93b891', SM_REPLACE:'9ab6fcd8d27711119b5174a5a367905ebd0a40bd', 'crates/larp-hle/src/settings/extra.rs':'f8aeca4aa8dc3c953ca56320144e8d0ec40894fa', 'crates/larp-hle/src/settings/file.rs':'a336a48e22887ba53f757bbd94a356ad8012dc70', 'apps/larp/src/heap_events/view_guard.rs':'e955c75deadf9eaeb5d23acb50af8484d30b0df5', WARM_MAIN:'d263b530b8feb95ae9516c6a674c73d1d2699ab7', WARM_RUN:'fa3905053a0b0f6118491012939a765dffc54408', WARM_GPU:'648a981b1c81184896e70952bd532b08239e5429', WARM_HLE:'5216b97b0338f5c2ba9a5014b3214464937e5b9d', PIPELINE_MAKE:'b757cb10c8a188377528b4bab507e8dac051247e', BUILD_RS:'2329f6fe5eb650e9c4d94f325b57097652137529', PERF:'fbecd2c2685cd8ce382a189496bf0eb58ff56a0e', OVERLAY:'98a15af76778d4fe275169199bad4b6db425b97f', SMALL:'0bae023f7658adecf0f539a542fb23bd64377784', HOST:'a543e0c84b7fc81f1d3c91cfc1ada28e458672fd', MIPS:'999ec4634fc3adae75d437a65c11f5c5f9d8119f', CARDZONES:'9221835fc974a6cc8ac1ebfd6af30fdcb128f59c', LOOK:'8a9db65c5bf1afec6dcd70e800f9678b6707d3fa', MENU:'4e41c3f47cf60a2375c5d4d864785367836a66b1', DLSS:'2556fcefa90c47a23ad225e12c02e4dfdced299b', MOUSE:'92a27a16ce657a5d870502d3f154aa87f3a304a2', SETTINGS:'82cbe9fa25e863edb012f98211174a8d671d004d', LIFECYCLE:'32ab5612b497c01bcd547bc60297582a1820dba9'}

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def blob(b): return hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()
def swap(s, a, b):
    if s.count(a) != 1: raise RuntimeError('Unexpected source anchor: '+a[:100])
    return s.replace(a,b,1)


def skin(s):
    # Only the existing paint/view functions and constants; no settings or input changes.
    palette = {'PLUM_TL':'(0x08, 0x08, 0x08)', 'PLUM_BL':'(0x00, 0x00, 0x00)', 'PLUM_TR':'(0x08, 0x08, 0x08)', 'PLUM_BR':'(0x00, 0x00, 0x00)', 'WHITE':'(0xF5, 0xF5, 0xF5)', 'IVORY':'(0x65, 0xFF, 0x35)', 'LILAC':'(0x65, 0xFF, 0x35)', 'INK':'(0x00, 0x00, 0x00)', 'PINK':'(0x65, 0xFF, 0x35)', 'DIM':'(0x85, 0x85, 0x85)'}
    for k,v in palette.items():
        s,n = re.subn(r'(const '+k+r': Rgb = )\([^;]+\);',lambda m:m[1]+v+';',s)
        if n != 1: raise RuntimeError('Unexpected palette '+k)
    s=swap(s,'title: t("look.title").to_owned(),','title: "VOID  /  SETTINGS".to_owned(),')
    s=swap(s,'const TITLE_FACE: &str = "Bahnschrift SemiBold Condensed";', 'const TITLE_FACE: &str = "Segoe UI Semibold";')
    s=swap(s,'const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";', 'const HEAD_FACE: &str = "Segoe UI Semibold";')
    s=swap(s,'const BODY_FACE: &str = "Verdana";', 'const BODY_FACE: &str = "Segoe UI";')
    # Tabs: flat dark tabs, green active tab. Keep existing scroll and hit geometry.
    s=swap(s,'(geo.s(15.0), geo.s(6.0), geo.s(6.0), geo.s(56.0))','(geo.s(15.0), geo.s(6.0), geo.s(0.0), geo.s(56.0))')
    s=swap(s,'WHITE, if active { 1.0 } else { 0.16 }, !active, |px, py|', 'if active { PINK } else { (0x1D, 0x1D, 0x1D) }, 1.0, true, |px, py|')
    # Dark settings rows with green selection border, as in the launcher.
    s=swap(s,'''                let ink = if picked { INK } else if *dim { DIM } else { WHITE };
                if picked {
                    c.gradient(geo.x(lx0), geo.y(y0 + 2.0), geo.x(lx1), geo.y(y1 - 2.0), IVORY, LILAC);
                } else {
                    c.rect(geo.x(lx0), geo.y(y1) - line_t, geo.x(950.0), geo.y(y1), WHITE, 0.18, false);
                }''','''                let ink = if *dim { DIM } else { WHITE };
                let fill = if picked { (0x1D, 0x1D, 0x1D) } else { (0x11, 0x11, 0x11) };
                let edge = if picked { PINK } else { (0x29, 0x29, 0x29) };
                c.rect(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx1), geo.y(y1 - 3.0), fill, 1.0, true);
                c.outline(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx1), geo.y(y1 - 3.0), line_t, edge, 1.0);
                if picked {
                    c.rect(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx0 + 4.0), geo.y(y1 - 3.0), PINK, 1.0, true);
                }''')
    s=swap(s,'let ink = if picked { INK } else if dim { DIM } else { WHITE };','let ink = if dim { DIM } else { WHITE };')
    s=swap(s,'let track = if on { PINK } else if picked { (0xB9, 0xA6, 0xBE) } else { (0x8F, 0x7B, 0x96) };','let track = if dim { (0x29, 0x29, 0x29) } else if on { PINK } else if picked { (0x48, 0x48, 0x48) } else { (0x29, 0x29, 0x29) };')
    s=swap(s,'c.disc(cx, mid, r, IVORY);','c.disc(cx, mid, r, if on && !dim { INK } else { WHITE });')
    # Dropdown/selector field: retain the original arrows and choice counts.
    s=swap(s,'            let left = geo.x(arrow_right - 36.0);','''            let field_left = geo.x(570.0).max(label_end + geo.s(12.0)).min(geo.x(850.0));
            c.rect(field_left, mid - geo.s(22.0), geo.x(948.0), mid + geo.s(22.0), (0x08, 0x08, 0x08), 1.0, true);
            c.outline(field_left, mid - geo.s(22.0), geo.x(948.0), mid + geo.s(22.0), geo.s(1.0).max(1.0), if picked { PINK } else { (0x48, 0x48, 0x48) }, 1.0);
            let left = geo.x(arrow_right - 36.0);''')
    s=swap(s,'let room = (end - label_end - geo.s(40.0)).max(geo.s(200.0));','let room = (end - field_left - geo.s(10.0)).max(0.0);')
    s=swap(s,'c.fitted(label, label_font, geo.s(520.0))','c.fitted(label, label_font, geo.s(490.0))')
    # Help surface and reset modal use the same launcher palette.
    s=swap(s,'    let mut hy = top;','''    c.rect(geo.x(hx0 - 25.0), geo.y(top - 16.0), geo.x(hx1 + 18.0), geo.y(1000.0), (0x11, 0x11, 0x11), 1.0, true);
    c.outline(geo.x(hx0 - 25.0), geo.y(top - 16.0), geo.x(hx1 + 18.0), geo.y(1000.0), line_t, (0x29, 0x29, 0x29), 1.0);
    let mut hy = top;''')
    s=swap(s,'            c.text(geo.x(hx0 + 26.0), geo.y(hy), o, if *current { help_strong } else { help_font }, if *current { IVORY } else { WHITE });','''            let font = if *current { help_strong } else { help_font };
            let shown = c.fitted(o, font, geo.s(hx1 - hx0 - 30.0));
            c.text(geo.x(hx0 + 26.0), geo.y(hy), &shown, font, if *current { IVORY } else { WHITE });''')
    s=s.replace('(0x72, 0x3A, 0x60)', '(0x08, 0x08, 0x08)')
    return s

def batch_only(s):
    # Preserve the original painter, input hooks and non-menu game logic.
    s=swap(s,'    Opt(usize),','    Batch(usize),\n    Opt(usize),')
    def replace_between(text, start, end, replacement):
        a=text.index(start); b=text.index(end,a)
        return text[:a]+replacement+'\n\n'+text[b:]
    s=replace_between(s,'fn tabs(s: &State) -> Vec<Tab> {','fn rows(tab: &Tab)',(ROOT/'setup'/'void_menu_batch.rs').read_text(encoding='utf-8'))
    s=replace_between(s,'fn values_of(s: &State, item: &Item)', "/// A row's control at the right of the list.", (ROOT/'setup'/'void_menu_actions.rs').read_text(encoding='utf-8'))
    s=replace_between(s,'fn view(s: &State) -> View {','fn opt_of<', (ROOT/'setup'/'void_menu_view.rs').read_text(encoding='utf-8'))
    # Row labels now carry a description and application status.
    s=swap(s,'Row { label: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },','Row { label: String, description: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },')
    s=swap(s,'Line::Row { label, value, values, control, dim, pending }','Line::Row { label, description, value, values, control, dim, pending }')
    s=swap(s,'c.text(geo.x(lx0 + 16.0), mid, &label, label_font, ink);','c.text(geo.x(lx0 + 16.0), mid - geo.s(15.0), &label, label_font, ink);\n                let small = (BODY_FACE, geo.px(17.0), 400);\n                let detail = c.fitted(description, small, geo.s(510.0));\n                c.text(geo.x(lx0 + 16.0), mid + geo.s(15.0), &detail, small, DIM);')
    s=swap(s,'label: label.into(),\n            value: "b".into(),','label: label.into(),\n            description: "Example".into(),\n            value: "b".into(),')
    return s

def dlss_live(s):
    # Preset selection is an atomic request. Reuse existing dispatch/feature lifetime.
    s=swap(s,'fn preset_name(preset: u32) -> String {',"""static VOID_PRESET_REQUEST: AtomicU32 = AtomicU32::new(0);
static VOID_PRESET_ACTIVE: AtomicU32 = AtomicU32::new(0);
fn void_preset(ngx: &Ngx) -> u32 {
    let p = VOID_PRESET_REQUEST.load(Relaxed);
    if p == 0 { ngx.preset } else { p }
}
pub fn void_live_preset(p: u32) -> bool {
    if NGX.get().is_none() || upscaler() != DLSS || !(10..=13).contains(&p) { return false; }
    VOID_PRESET_REQUEST.store(p, Relaxed);
    true
}
pub fn void_active_preset() -> Option<String> {
    let p = VOID_PRESET_ACTIVE.load(Relaxed);
    (p != 0).then(|| preset_name(p))
}
pub fn void_live_scale(scale: f64) -> bool {
    if !live() || !wanted() || upscaler() == OWN { return false; }
    ask_scale(scale); true
}
pub fn void_live_upscaler(which: &str) -> bool {
    let u = match which { "dlss" => DLSS, "fsr" => FSR, "dittosr" => DITTO, "off" => OWN, _ => return false };
    if !live() || !wanted() || !ready(u) { return false; }
    ask_upscaler(Some(u)); true
}
pub fn void_upscaler() -> Option<&'static str> {
    match upscaler() { DLSS => Some("dlss"), FSR => Some("fsr"), DITTO => Some("dittosr"), OWN => Some("off"), _ => None }
}
pub fn void_scale() -> Option<f32> {
    let t = TAKEN.load(Relaxed); if t == NOT_TAKEN { None } else { Some(f32::from_bits(t as u32)) }
}
pub fn void_can_live() -> bool { live() && wanted() }
pub fn void_can_preset() -> bool { NGX.get().is_some() && upscaler() == DLSS }
fn preset_name(preset: u32) -> String {""")
    s=swap(s,'    history: History,\n    /// Render and output size','    history: History,\n    void_preset: u32,\n    /// Render and output size')
    s=swap(s,'refused: Mutex<Option<([u32; 2], [u32; 2], bool)>>','refused: Mutex<Option<([u32; 2], [u32; 2], bool, u32)>>')
    s=swap(s,'    auto_exposure: bool,\n) -> Option<Feature>', '    auto_exposure: bool,\n    selected_preset: u32,\n) -> Option<Feature>')
    s=swap(s,'map.set_u32(hint, ngx.preset);','map.set_u32(hint, selected_preset);')
    s=swap(s,'preset = preset_name(ngx.preset),','preset = preset_name(selected_preset),')
    s=swap(s,'        history: History::default(),\n        render,','        history: History::default(),\n        void_preset: selected_preset,\n        render,')
    s=swap(s,'            let fits = slot.as_ref().is_some_and(|f| {','            let selected_preset = void_preset(ngx);\n            let size_fits = slot.as_ref().is_some_and(|f| {')
    s=swap(s,'            let asked = (wanted_render, upscale, auto_exposure);','            let fits = size_fits && slot.as_ref().is_some_and(|f| f.void_preset == selected_preset);\n            let asked = (wanted_render, upscale, auto_exposure, selected_preset);')
    s=swap(s,'            } else if *refused == Some(asked) {\n                (None, slot.take())','            } else if *refused == Some(asked) {\n                if size_fits { (slot.clone(), None) } else { (None, slot.take()) }')
    s=swap(s,'make_feature(ngx, ctx, raw, wanted_render, upscale, auto_exposure)','make_feature(ngx, ctx, raw, wanted_render, upscale, auto_exposure, selected_preset)')
    s=swap(s,'                let feature = made.map(Arc::new);\n                let old = std::mem::replace(&mut *slot, feature.clone());\n                (feature, old)',"""                let feature = made.map(Arc::new);
                if feature.is_none() && size_fits {
                    tracing::warn!("VOID: requested DLSS preset failed; retaining the previous feature");
                    (slot.clone(), None)
                } else {
                    let old = std::mem::replace(&mut *slot, feature.clone());
                    (feature, old)
                }""")
    s=swap(s,'        crate::cardzones::own(list, "layer: upscaler (DLSS)");','        VOID_PRESET_ACTIVE.store(feature.void_preset, Relaxed);\n        crate::cardzones::own(list, "layer: upscaler (DLSS)");')
    return s

def menu_only(s):
    s=swap(s,'value(s, "style").as_deref() != Some("new")','false')
    s=swap(s, '    if !classic(s) && super::look::show(s) {\n        return;\n    }\n    show_classic(s);', '    if !super::look::show(s) {\n        overlay::hide();\n        println!("VOID F10: overlay unavailable; press Escape to close.");\n    }')
    return s


def mouse_look(s):
    # Paint-time hit regions use the actual measured tab/row/option/foot geometry.
    # A generation stamp prevents an obsolete render callback from publishing stale regions.
    s=swap(s,'// ---------------------------------------------------------------- painting', (ROOT/'setup'/'void_menu_mouse.rs').read_text(encoding='utf-8')+'\n// ---------------------------------------------------------------- painting')
    s=swap(s,'    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint(&v, w, h)));','    let generation=clear_mouse_hits();\n    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint_interactive(&v, w, h, Some(generation))));')
    s=swap(s,'fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {','''fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    paint_interactive(v,w,h,None)
}
fn paint_interactive(v: &View, w:u32,h:u32,generation:Option<u64>) -> Option<(u32,u32,Vec<[u8;4]>)> {
    let mut hits:Vec<HitRect>=Vec::new();''')
    s=swap(s,'        let active = i == v.tab;','        add_hit(&mut hits,w,h,x0.max(room0),ty0,x1.min(room1),ty1,MouseHit::Tab(i));\n        let active = i == v.tab;')
    s=swap(s,'                let picked = i == v.picked;','''                let row=counter.1-1;
                let a=geo.x(lx0);let b=geo.x(lx1);let ytop=geo.y(y0);let ybottom=geo.y(y1);
                let field=geo.x(570.0);
                add_hit(&mut hits,w,h,a,ytop,field,ybottom,MouseHit::Row(v.tab,row,0));
                if matches!(control,Control::Switch(_)) {
                    add_hit(&mut hits,w,h,field,ytop,b,ybottom,MouseHit::Row(v.tab,row,CONFIRM));
                } else {
                    add_hit(&mut hits,w,h,field,ytop,geo.x(870.0),ybottom,MouseHit::Row(v.tab,row,CONFIRM));
                    add_hit(&mut hits,w,h,geo.x(870.0),ytop,geo.x(907.0),ybottom,MouseHit::Row(v.tab,row,LEFT));
                    add_hit(&mut hits,w,h,geo.x(907.0),ytop,b,ybottom,MouseHit::Row(v.tab,row,RIGHT));
                }
                let picked = i == v.picked;''')
    s=swap(s,'            if v.choosing == Some(n) {','            add_hit(&mut hits,w,h,geo.x(hx0),geo.y(hy-19.0),geo.x(hx1),geo.y(hy+19.0),MouseHit::Option(n));\n            if v.choosing == Some(n) {')
    s=swap(s,'        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);','''        let old_right=right;
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        let action=match *key {'Y'=>RESET_ALL,'X'=>RESET,'T'=>NEXT_PAGE,'A'=>CONFIRM,_=>BACK};
        add_hit(&mut hits,w,h,right,foot_mid-geo.s(24.0),old_right,foot_mid+geo.s(24.0),MouseHit::Action(action));''')
    s=swap(s,'    if v.ask_reset {\n        c.rect(0.0, 0.0, w as f32, h as f32,','    if v.ask_reset {\n        hits.clear();\n        c.rect(0.0, 0.0, w as f32, h as f32,')
    s=swap(s,"        right = foot_button(&mut c, geo, right, foot_mid, &v.words.no, 'B', v.pad, foot_px);\n        right -= geo.s(36.0);\n        foot_button(&mut c, geo, right, foot_mid, &v.words.yes, 'A', v.pad, foot_px);",'''        let no_right=right;
        right = foot_button(&mut c, geo, right, foot_mid, &v.words.no, 'B', v.pad, foot_px);
        add_hit(&mut hits,w,h,right,foot_mid-geo.s(24.0),no_right,foot_mid+geo.s(24.0),MouseHit::Action(BACK));
        right -= geo.s(36.0);
        let yes_left=foot_button(&mut c, geo, right, foot_mid, &v.words.yes, 'A', v.pad, foot_px);
        add_hit(&mut hits,w,h,yes_left,foot_mid-geo.s(24.0),right,foot_mid+geo.s(24.0),MouseHit::Action(CONFIRM));''')
    s=swap(s,'    Some((w, h, c.finish()))','    if let Some(generation)=generation { let mut m=mouse_hits();if m.generation==generation {m.rects=hits;} }\n    Some((w, h, c.finish()))')
    return s

def mouse_menu(s):
    s=swap(s,'    if pressed & FIRST_PERSON != 0','    if !s.menu.open && pressed & TOGGLE == 0 && pressed & FIRST_PERSON != 0')
    s=swap(s,'    if act != 0 {\n        act_on(s, act);\n        if s.menu.open {\n            show(s);\n        }\n    }\n    true','''    if act != 0 {
        act_on(s, act);
        if s.menu.open { show(s); }
    } else if super::look::take_mouse_action(s) && s.menu.open {
        show(s);
    }
    true''')
    s=swap(s,'    s.menu.open = false;\n    s.menu.look.choosing = None;', '    s.menu.open = false;\n    super::look::close_mouse(s);\n    s.menu.look.choosing = None;')
    return s

def void_control_metadata(s):
    marker = '\n];'
    start = s.index('pub(crate) const CONTROLS:')
    at = s.index(marker, start)
    return s[:at] + '\n' + "    ControlMeta { key: \"confirm\", aliases: &[], label: \"Confirm (A)\", default_text: \"Enter\" },\n    ControlMeta { key: \"cancel\", aliases: &[], label: \"Cancel (B)\", default_text: \"Backspace\" },\n    ControlMeta { key: \"pause\", aliases: &[], label: \"Pause (Start)\", default_text: \"P\" },\n    ControlMeta { key: \"map\", aliases: &[], label: \"Map (Start)\", default_text: \"M\" }," + s[at:]



def void_camera_mouse(s):
    # Keep one settings source; publish delay to the existing camera hook.
    s=swap(s,'    VEHICLE_AUTO_CENTER_MODE.store(s.vehicle_auto_center as u8, Ordering::Relaxed);\n    crate::vehicle::set_auto_center_mode(s.vehicle_auto_center);','''    let camera_mode = if s.vehicle_auto_center == AutoCenterMode::On {AutoCenterMode::Auto} else {s.vehicle_auto_center};
    VEHICLE_AUTO_CENTER_MODE.store(camera_mode as u8, Ordering::Relaxed);
    crate::vehicle::void_set_auto_center_delay(void_camera_delay_from(&s.entries));
    crate::vehicle::set_auto_center_mode(camera_mode);''')
    s=swap(s,'        let profile = infer_profile(&custom);','''        // Legacy native "on" becomes delayed recenter; explicit off stays off.
        if auto_center == AutoCenterMode::On { auto_center = AutoCenterMode::Auto; }
        let profile = infer_profile(&custom);''')
    s=swap(s,'pub(crate) fn set_vehicle_auto_center_mode(mode: AutoCenterMode) -> Result<PathBuf, String> {','''fn void_camera_delay_from(entries: &HashMap<String,String>) -> f32 {
    entries.get("vehicle_auto_center_delay").and_then(|v|v.parse::<f32>().ok())
        .filter(|v|v.is_finite()).unwrap_or(1.5).clamp(0.0,10.0)
}
pub(crate) fn void_camera_delay() -> f32 {
    void_camera_delay_from(&store().lock().unwrap_or_else(|e|e.into_inner()).entries)
}
pub(crate) fn void_set_camera_delay(delay:f32) -> Result<PathBuf,String> {
    let delay=if delay.is_finite(){delay.clamp(0.0,10.0)}else{1.5};
    mutate_and_save(|s| {
        let value=format!("{delay:.1}");
        s.entries.insert("vehicle_auto_center_delay".into(),value.clone());
        s.raw_text=upsert_ini_key(&s.raw_text,"vehicle_auto_center_delay",&[],&value);
    })
}
pub(crate) fn set_vehicle_auto_center_mode(mode: AutoCenterMode) -> Result<PathBuf, String> {
    let mode=if mode==AutoCenterMode::On{AutoCenterMode::Auto}else{mode};''')
    return s

def void_camera_vehicle(s):
    s=swap(s,'const AUTO_CENTER_IDLE_DELAY_US: u64 = 1_500_000;','''static AUTO_CENTER_IDLE_DELAY_US: AtomicU64 = AtomicU64::new(1_500_000);
pub(crate) fn void_set_auto_center_delay(seconds:f32) {
    AUTO_CENTER_IDLE_DELAY_US.store((seconds.clamp(0.0,10.0)*1_000_000.0).round() as u64,Ordering::Relaxed);
}''')
    s=swap(s,'< AUTO_CENTER_IDLE_DELAY_US','< AUTO_CENTER_IDLE_DELAY_US.load(Ordering::Relaxed)')
    s=swap(s,'let hook_auto_center = ac_mode != AutoCenterMode::On || crate::mousehook::active();','let hook_auto_center = true; // install the verified hook at startup even when disabled')
    s=swap(s,'        AutoCenterMode::Off => AutoCenterMode::On,\n            AutoCenterMode::On => AutoCenterMode::Auto,','        AutoCenterMode::Off => AutoCenterMode::Auto,\n            AutoCenterMode::On => AutoCenterMode::Auto,')
    s=swap(s,'        assert_eq!(cycle_auto_center(), AutoCenterMode::On);','''        assert_eq!(cycle_auto_center(), AutoCenterMode::Auto);
        void_set_auto_center_delay(3.0);
        assert!(should_bypass_auto_center_at(AutoCenterMode::Auto, 1_000_000, 3_999_999));
        assert!(!should_bypass_auto_center_at(AutoCenterMode::Auto, 1_000_000, 4_000_000));
        void_set_auto_center_delay(0.0);
        assert!(!should_bypass_auto_center_at(AutoCenterMode::Auto, 1_000_000, 1_000_000));
        void_set_auto_center_delay(1.5);''')
    return s

def void_profile_storage(s):
    # Existing Classic PC profiles default to driving if no explicit value exists.
    s=swap(s, '        if let Some(v) = custom.get("keyboard_driving") {', '''        if !custom.contains_key("keyboard_driving") && infer_profile(&custom) == Profile::Classic {
            keyboard_driving = true;
        }
        if let Some(v) = custom.get("keyboard_driving") {''')
    # Startup-only setting, save it when explicitly selecting the Classic profile.
    s=swap(s, '        apply_profile_to(&mut s.raw_text, &mut s.entries, p);\n        s.profile = p;\n    })\n}', '''        apply_profile_to(&mut s.raw_text, &mut s.entries, p);
        s.profile = p;
        if p == Profile::Classic {
            s.keyboard_driving = true;
            s.entries.insert("keyboard_driving".to_owned(), "1".to_owned());
            s.raw_text = upsert_ini_key(&s.raw_text, "keyboard_driving", &[], "1");
        }
    })
}''')
    s=swap(s,'fn apply_profile_to(raw_text: &mut String, entries: &mut HashMap<String, String>, p: Profile) {','''fn apply_profile_to(raw_text: &mut String, entries: &mut HashMap<String, String>, p: Profile) {
    let current = infer_profile(entries);
    if p == current { return; }
    if current == Profile::Custom {
        for m in CONTROLS {
            let value = std::iter::once(m.key).chain(m.aliases.iter().copied())
                .find_map(|k| entries.get(k)).cloned().unwrap_or_else(||m.default_text.to_owned());
            let backup = format!("void_custom_{}", m.key);
            entries.insert(backup.clone(), value.clone());
            *raw_text = upsert_ini_key(raw_text, &backup, &[], &value);
        }
    }
    if p == Profile::Custom {
        let names = binding_key_names();
        *raw_text = remove_ini_keys(raw_text, &names);
        entries.retain(|k, _| !names.contains(&k.as_str()));
        for m in CONTROLS {
            let backup = format!("void_custom_{}", m.key);
            let value = entries.get(&backup).cloned().unwrap_or_else(||void_classic_binding(m.key).to_owned());
            entries.insert(m.key.to_owned(), value.clone());
            *raw_text = upsert_ini_key(raw_text, m.key, m.aliases, &value);
        }
    }''')
    s=swap(s,'pub(crate) fn rebind_control(control_key: &str, raw_vk: u8)', '''fn void_prepare_custom(s: &mut LiveStore) {
    if s.profile != Profile::Custom {
        apply_profile_to(&mut s.raw_text, &mut s.entries, Profile::Custom);
        s.profile = Profile::Custom;
    }
}
pub(crate) fn void_classic_binding(key: &str) -> &'static str {
    CLASSIC_PRESET.iter().find(|(k,_)| *k == key).map(|(_,v)| *v)
        .or_else(||CONTROLS.iter().find(|m|m.key==key).map(|m|m.default_text)).unwrap_or("none")
}
pub(crate) fn void_reset_custom() -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        let names = binding_key_names();
        s.raw_text = remove_ini_keys(&s.raw_text, &names);
        s.entries.retain(|k,_| !names.contains(&k.as_str()) && !k.starts_with("void_custom_"));
        for m in CONTROLS {
            let value = void_classic_binding(m.key);
            let backup = format!("void_custom_{}",m.key);
            s.entries.insert(m.key.to_owned(),value.to_owned());
            s.entries.insert(backup.clone(),value.to_owned());
            s.raw_text = upsert_ini_key(&s.raw_text,m.key,m.aliases,value);
            s.raw_text = upsert_ini_key(&s.raw_text,&backup,&[],value);
        }
        mark_custom(s);
    })
}
pub(crate) fn rebind_control(control_key: &str, raw_vk: u8)''')
    for name in ['pub(crate) fn rebind_control(', 'pub(crate) fn clear_control(']:
        start=s.index(name)
        at=s.index('mutate_and_save(|s| {',start)+len('mutate_and_save(|s| {')
        s=s[:at]+'\n        void_prepare_custom(s);'+s[at:]
    return s

def void_control_diagram(s):
    s=swap(s,'    help_title: String,','    diagram: Option<(String, usize, Vec<(String, String)>)>,\n    help_title: String,')
    s=swap(s,'            help_title: "T".into(),','            diagram: None,\n            help_title: "T".into(),')
    start=s.index('    let (hx0, hx1):')
    end=s.index('    // The foot:',start)
    return s[:start]+'    if let Some((profile, context, bindings)) = &v.diagram {\n'+(ROOT/'setup'/'void_control_diagram.rs').read_text(encoding='utf-8')+'\n    } else {\n'+s[start:end]+'    }\n'+s[end:]


def mouse_window(s):
    s=swap(s,'#[cfg(windows)]\npub fn handle_window_message(', (ROOT/'setup'/'void_menu_mouse_window.rs').read_text(encoding='utf-8')+'\n#[cfg(windows)]\npub fn handle_window_message(')
    s=swap(s,'    use windows_sys::Win32::UI::WindowsAndMessaging as wm;\n\n    if !mnk_enabled() {','    use windows_sys::Win32::UI::WindowsAndMessaging as wm;\n\n    if void_menu_mouse(hwnd,message,wparam,lparam) {return true;}\n    if !mnk_enabled() {')
    s=swap(s,'    if !CAPTURED.load(Ordering::Acquire) {\n        return;\n    }\n    let mut raw = std::mem::MaybeUninit::<RAWINPUT>::zeroed();','    if crate::settings::is_open() || !CAPTURED.load(Ordering::Acquire) {\n        return;\n    }\n    let mut raw = std::mem::MaybeUninit::<RAWINPUT>::zeroed();')
    return s

def mouse_exports(s):
    return swap(s,'mod look;','mod look;\npub(crate) use look::{void_mouse_click,void_mouse_wheel,void_mouse_back};')

def mouse_lifecycle(s):
    # Do not let Alt+Enter change the game's display while the overlay owns input.
    return swap(s,'    if larp_gpu::alt_enter(hwnd, message, wparam, lparam) {','    if !crate::settings::is_open() && larp_gpu::alt_enter(hwnd, message, wparam, lparam) {')

def forge_timing(s):
    s=swap(s,'const PROBE_EVERY: u64 = 8;', 'fn probe_every() -> u64 {\n    static RATE: OnceLock<u64> = OnceLock::new();\n    *RATE.get_or_init(|| match std::env::var("VOID_FORGE_PROBES").ok().as_deref() {\n        Some("64") => 64,\n        _ => 8,\n    })\n}')
    s=swap(s,'% PROBE_EVERY == 0','% probe_every() == 0')
    s=swap(s,'(read.ticks, read.stretches) = (read.ticks * PROBE_EVERY, read.stretches * PROBE_EVERY);','let probe_rate = probe_every();\n        (read.ticks, read.stretches) = (read.ticks * probe_rate, read.stretches * probe_rate);')
    s=swap(s,'by one in {PROBE_EVERY} measured','by one in {probe_rate} measured')
    return s

def restore():
    if not BACKUP.is_file() or sha(BACKUP) != ORIGINAL: raise RuntimeError('Verified original backup not found.')
    tmp=BIN.with_suffix('.restore'); shutil.copy2(BACKUP,tmp); os.replace(tmp,BIN)
    MARKER.unlink(missing_ok=True)
    print('Original VOID runtime restored.')

def recall_audit(s):
    s=swap(s, 'pub(crate) fn take() -> Vec<Op> {\n    std::mem::take(&mut *OPS.lock().unwrap_or_else(|e| e.into_inner()))\n}', 'pub(crate) fn take() -> Vec<Op> {\n    let ops = std::mem::take(&mut *OPS.lock().unwrap_or_else(|e| e.into_inner()));\n    recall_audit::observe(&ops);\n    ops\n}')
    s=swap(s, 'fn add(i: usize, n: u64) {', 'fn add(i: usize, n: u64) {\n    recall_audit::note(i, n);')
    s=swap(s, 'pub(crate) fn line(frames: f64) {', 'pub(crate) fn line(frames: f64) {\n    recall_audit::line();')
    return s + '\n' + (ROOT/'setup'/'recall_audit.rs').read_text(encoding='utf-8')

def adaptive_residency(s):
    s=swap(s, '    by_name: HashMap<Name, Stored>,', '    by_name: HashMap<Name, Stored>,\n    recall_history: Option<recall_residency::History>,')
    s=swap(s, '    fn find(&mut self, name: Name, key: &[u32; 14], texinfo: usize) -> Option<(Arc<Hosted>, Option<Arc<Hashes>>)> {\n        let Some(s) = self.by_name.get_mut(&name) else {', '    fn find(&mut self, name: Name, key: &[u32; 14], texinfo: usize) -> Option<(Arc<Hosted>, Option<Arc<Hashes>>)> {\n        let Some(s) = self.by_name.get_mut(&name) else {\n            if recall_residency::enabled() { self.recall_history.get_or_insert_with(recall_residency::History::new).request(name, crate::frame::current(), true); }')
    s=swap(s, '        if s.users == 0 {\n            self.kept.remove(&s.since);', '        if recall_residency::enabled() { self.recall_history.get_or_insert_with(recall_residency::History::new).request(name, crate::frame::current(), false); }\n        if s.users == 0 {\n            self.kept.remove(&s.since);')
    s=swap(s, '        let (_, name) = self.kept.pop_first()?;\n        let s = self.by_name.remove(&name)?;', '        // Choose only from the existing kept index. Preserve every ownership and budget rule.\n        let name = if recall_residency::enabled() {\n            let (&oldest, &first) = self.kept.first_key_value()?;\n            let mut chosen = (oldest, first);\n            let mut considered = 1;\n            let mut old_score = 0;\n            let mut best = 0;\n            if let (Some(history), Some(entry)) = (&self.recall_history, self.by_name.get(&first)) {\n                old_score = history.score(first, frame, entry.bytes);\n                best = old_score;\n                if recall_residency::adaptive() && entry.users == 0 && entry.since == oldest && best > 0 {\n                    for (&tick, &candidate) in self.kept.iter().skip(1).take(recall_residency::WINDOW - 1) {\n                        let Some(entry) = self.by_name.get(&candidate).filter(|s| s.users == 0 && s.since == tick) else {continue};\n                        considered += 1;\n                        let score = history.score(candidate, frame, entry.bytes);\n                        if score < best {chosen = (tick, candidate); best = score;}\n                        if best == 0 {break}\n                    }\n                }\n            }\n            recall_residency::decision(considered, chosen.0 != oldest, old_score, best);\n            self.kept.remove(&chosen.0)?;\n            chosen.1\n        } else { self.kept.pop_first()?.1 };\n        let s = self.by_name.remove(&name)?;\n        if recall_residency::enabled() { self.recall_history.get_or_insert_with(recall_residency::History::new).evict(name, frame, s.bytes); }')
    s=swap(s, '    recall_audit::line();', '    recall_audit::line();\n    recall_residency::line();')
    return s + '\n' + (ROOT/'setup'/'recall_residency.rs').read_text(encoding='utf-8')

def schedule_host(s):
    s=swap(s,'    waited: Mutex<[u64; 2]>,','    waited: Mutex<[u64; 2]>,\n    void_completed: [std::sync::atomic::AtomicU64; 2],')
    s=swap(s,'            waited: Mutex::new([0; 2]),','            waited: Mutex::new([0; 2]),\n            void_completed: [const { std::sync::atomic::AtomicU64::new(0) }; 2],')
    s=swap(s,'''        // SAFETY: a plain query.
        if value <= waited[queue] || unsafe { self.fences[crate::queues::other(queue)].GetCompletedValue() } >= value {
            return false;
        }''','''        use void_schedule::{self as vs, Mode};
        let mode = vs::mode();
        if value <= waited[queue] {
            vs::note(mode,queue,vs::ALREADY_WAITED,why);
            return false;
        }
        let cached = if mode == Mode::Memo {self.void_completed[queue].load(Ordering::Relaxed)} else {0};
        if mode == Mode::Memo && value <= cached {
            vs::note(mode,queue,vs::MEMO,why);
            return false;
        }
        // SAFETY: a plain query of the other queue's private monotonic fence.
        let completed = unsafe { self.fences[crate::queues::other(queue)].GetCompletedValue() };
        vs::note(mode,queue,vs::QUERIES,why);
        if mode == Mode::Memo {
            self.void_completed[queue].store(vs::remember(cached,completed),Ordering::Relaxed);
        }
        if completed >= value {
            vs::note(mode,queue,vs::COMPLETED,why);
            return false;
        }''')
    s=swap(s,'        waited[queue] = value;\n        crate::queues::waited(queue, why);','        waited[queue] = value;\n        void_schedule::note(mode,queue,void_schedule::WAIT,why);\n        crate::queues::waited(queue, why);')
    s=swap(s,'        self.signalled[queue].store(value, Ordering::Release);\n        Ok(value)','        self.signalled[queue].store(value, Ordering::Release);\n        void_schedule::signalled(queue);\n        Ok(value)')
    s=swap(s,'            self.with_queue(queue, |q| unsafe { q.ExecuteCommandLists(lists) });','            self.with_queue(queue, |q| unsafe { q.ExecuteCommandLists(lists) });\n            void_schedule::sent(queue,lists.len());')
    s=swap(s,'                self.with_queue(queue, |q| unsafe { q.ExecuteCommandLists(&lists[start..end]) });','                self.with_queue(queue, |q| unsafe { q.ExecuteCommandLists(&lists[start..end]) });\n                void_schedule::sent(queue,end-start);')
    return s + '\n' + (ROOT/'setup'/'schedule.rs').read_text(encoding='utf-8')

def schedule_line(s):
    return swap(s,'    recall_residency::line();','    recall_residency::line();\n    crate::host::void_schedule::line();')


def void_perf(s):
    s=swap(s, '            let mut rows = vec![Row { band: Band::Head, spans: head }];', '''            let mut rows = vec![
                Row { band: Band::Plain, spans: vec![span(0, super::VOID_VERSION, Tone::Rgb([101, 255, 53]))] },
                Row { band: Band::Plain, spans: vec![span(0, "GPU", Tone::Dim)] },
                Row { band: Band::Plain, spans: vec![span(2, super::void_gpu(), Tone::Value)] },
                Row { band: Band::Plain, spans: vec![span(0, "CPU", Tone::Dim)] },
                Row { band: Band::Plain, spans: vec![span(2, super::void_cpu(), Tone::Value)] },
                line("Resolution", super::void_resolution(), Tone::Value),
                Row { band: Band::Head, spans: head },
            ];''')
    return s + "\nstatic VOID_OUTPUT: AtomicU64 = AtomicU64::new(0);\n\npub(super) fn void_output(w: u32, h: u32) {\n    VOID_OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);\n}\n\npub(super) fn void_resolution() -> String {\n    let size = VOID_OUTPUT.load(Ordering::Relaxed);\n    if size == 0 { return \"Pending\".into(); }\n    format!(\"{} x {}\", size >> 32, size as u32)\n}\n\npub(super) fn void_cpu() -> &'static str {\n    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();\n    NAME.get_or_init(|| {\n        #[cfg(target_arch = \"x86_64\")]\n        {\n            use std::arch::x86_64::__cpuid;\n            if __cpuid(0x80000000).eax >= 0x80000004 {\n                let mut bytes = Vec::with_capacity(48);\n                for leaf in 0x80000002..=0x80000004 {\n                    let r = __cpuid(leaf);\n                    for v in [r.eax, r.ebx, r.ecx, r.edx] {\n                        bytes.extend_from_slice(&v.to_le_bytes());\n                    }\n                }\n                let name = String::from_utf8_lossy(&bytes);\n                let name = name.trim_matches('\\0').trim();\n                if !name.is_empty() { return name.to_owned(); }\n            }\n        }\n        \"Unknown CPU\".into()\n    })\n}\n\npub(super) fn void_gpu() -> &'static str {\n    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();\n    if let Some(name) = NAME.get() { return name; }\n    if let Some(name) = crate::host::host_if_initialized().and_then(|host| host.void_adapter_name()) {\n        return NAME.get_or_init(|| name);\n    }\n    \"Unknown GPU (no pre-mod match)\"\n}\n\npub(super) const VOID_VERSION: &str = concat!(\"VOID V\", env!(\"VOID_RELEASE_VERSION\"));\n"

def void_overlay(s):
    return swap(s, '        let texel = texel(format)?;\n        let buffers:', '        super::perf::void_output(width, height);\n        let texel = texel(format)?;\n        let buffers:')

def void_small(s):
    # Keep the compact panel as one line: add the version before the existing metrics.
    return swap(s, '        (format!("{:.0}", s.fps), 600, O_WHITE),', '        (super::super::perf::VOID_VERSION.into(), 600, [101, 255, 53]),\n        (format!("{:.0}", s.fps), 600, O_WHITE),')

def void_host(s):
    s=swap(s, '    pub(crate) fn adapter_memory(&self) -> u64 {', '''    pub(crate) fn void_adapter_name(&self) -> Option<String> {
        // Match the real rendering device to the pre-mod snapshot, not a
        // post-hook description or the first GPU in the machine.
        let luid = unsafe { self.device.GetAdapterLuid() };
        let adapters = VOID_PHYSICAL_ADAPTERS.get()?;
        adapters.iter().find(|a| a.0 == luid.HighPart && a.1 == luid.LowPart)
            .map(|a| a.2.clone())
    }

    pub(crate) fn adapter_memory(&self) -> u64 {''')
    return s + '''
// Immutable physical adapter descriptions, collected before any optional mods
// or NVAPI queries. No device creation, GPU selection or MFG policy changes.
static VOID_PHYSICAL_ADAPTERS: OnceLock<Vec<(i32, u32, String)>> = OnceLock::new();

pub(crate) fn void_capture_physical_adapters() {
    VOID_PHYSICAL_ADAPTERS.get_or_init(|| {
        let mut adapters = Vec::new();
        // Enumerate all adapters, not just the high-performance preference.
        // SAFETY: DXGI factory and adapter queries return owned COM objects.
        unsafe {
            if let Ok(factory) = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)) {
                let mut index = 0u32;
                while let Ok(adapter) = factory.EnumAdapters1(index) {
                    index += 1;
                    let Ok(desc) = adapter.GetDesc1() else { continue };
                    if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 { continue; }
                    let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                    let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_owned();
                    if name.is_empty() { continue; }
                    let luid = desc.AdapterLuid;
                    tracing::info!(gpu = %name, luid_high = luid.HighPart, luid_low = luid.LowPart, "VOID pre-mod GPU snapshot");
                    adapters.push((luid.HighPart, luid.LowPart, name));
                }
            }
        }
        adapters
    });
}
'''

def clean_classic(s):
    # These rendering-only helpers were made unreachable by menu_only in prior releases.
    def cut(start,end):
        nonlocal s
        a=s.index(start);b=s.index(end,a);s=s[:a]+s[b:]
    cut('/// Words / characters of ', 'pub(super) fn setting_label')
    cut('fn title_row(', '/// The menu as it stands,')
    cut('/// The classic panel for the menu as it stands.', '#[cfg(test)]')
    s=swap(s,'use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};','use larp_gpu::overlay;')
    for line in ['const COLUMNS: u16 = 76;','const LABEL_AT: u16 = 2;','const VALUE_AT: u16 = 34;','const WHEN_AT: u16 = 60;','/// Rows of the selected option\'s description.\nconst ABOUT_ROWS: usize = 2;','/// Rows of when its change takes effect.\nconst EFFECT_ROWS: usize = 2;']:
        s=swap(s,line+'\n','')
    return s

def shader_build_patch(s):
    s=swap(s,'let mut command = Command::new(dxc);', '''let mut command = Command::new(std::env::var_os("VOID_DXC_PYTHON").expect("VOID shader cache Python"));
    command.arg(std::env::var_os("VOID_DXC_WRAPPER").expect("VOID shader cache wrapper")).arg(dxc);''')
    s=swap(s,'    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))','''    if std::fs::read(&part).ok() == std::fs::read(to).ok() {
        return std::fs::remove_file(&part).map_err(|e| format!("{}: {e}", part.display()));
    }
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))''')
    # Recheck content keys on each build-script execution, not mtime.
    s=swap(s,'if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {\n                continue;\n            }','')
    s=swap(s,'if modified(&to).is_some_and(|made| Some(made) >= from && Some(made) >= include) {\n                    continue;\n                }','')
    s=swap(s,'if modified(&to) < from','if std::fs::read(&to).ok() != std::fs::read(path).ok()')
    s=swap(s,'let mut include = None;\n    newest_include(&shaders, &mut include);','')
    s=swap(s,'let from = modified(path);','')
    a=s.index('fn modified(');b=s.index('fn dxc()',a);s=s[:a]+s[b:]
    s=swap(s,'use std::time::SystemTime;\n','')
    s=swap(s,'println!("cargo:rerun-if-env-changed=LARP_DXC_JOBS");','''println!("cargo:rerun-if-env-changed=LARP_DXC_JOBS");
    for key in ["VOID_SHADER_INPUTS","VOID_DXC_IDENTITIES","VOID_DXC_WRAPPER","VOID_SM610_AVAILABLE","VOID_DXC_CACHE"] {
        println!("cargo:rerun-if-env-changed={key}");
    }''')
    a=s.index('fn dxc_6_10(');b=s.index('fn parallel_jobs()',a)
    s=s[:a]+'''fn dxc_6_10(_base: &Path) -> Option<PathBuf> {
    if std::env::var("VOID_SM610_AVAILABLE").as_deref() != Ok("1") { return None; }
    std::env::var_os("DXC_6_10").map(PathBuf::from)
}

'''+s[b:]
    # Report the real missing capability once instead of once per shader variant.
    s=swap(s,'let mut active_jobs = Vec::with_capacity(jobs.len());','''if need_6_10 && compiler_6_10.is_none() {
            println!("cargo:warning=SM 6.10 unavailable: using upstream SM 6.6 fallback; set DXC_6_10 to a compatible compiler.");
        }
        let mut active_jobs = Vec::with_capacity(jobs.len());''')
    s=swap(s,'''                    println!(
                        "cargo:warning={}: no shader model 6.10 compile (set DXC_6_10 to dxc 1.10 or newer)",
                        job.0.display()
                    );''','')
    return s

def perf_cache_stats(s):
    s=swap(s,'pub(crate) fn second(busy_percent: Option<f64>, copied_mb: f64) {','''pub(crate) fn second(busy_percent: Option<f64>, copied_mb: f64) {
    static TICKS: AtomicU64 = AtomicU64::new(0);
    if TICKS.fetch_add(1, Ordering::Relaxed) % 10 == 0 {
        let (hits, misses) = crate::shader_cache::counts();
        let [made, loaded, making, waiting] = crate::pipeline::host_counts();
        let (active, rate, cap, memory_cap, physical_mib, commit_mib, deferred) = crate::pipeline::make::void_progress_stats();
        tracing::info!(hits, misses, made, loaded, making, waiting, active, rate_per_s = rate as f64 / 10.0, cap, memory_cap, physical_mib, commit_mib, deferred, "VOID shader/pipeline cache");
    }''')
    return swap(s,'            let [made, loaded, making, waiting] = crate::pipeline::host_counts();','''            let (hits, misses) = crate::shader_cache::counts();
            rows.push(line("Shader cache H/M", format!("{hits}/{misses}"), Tone::Value));
            let (active, rate, cap, memory_cap, physical_mib, commit_mib, _) = crate::pipeline::make::void_progress_stats();
            rows.push(line("Compile jobs/s", format!("{:.1}", rate as f64 / 10.0), Tone::Value));
            rows.push(line("Compile workers", format!("{active}/{cap} (RAM cap {memory_cap})"), Tone::Value));
            rows.push(line("RAM/commit free MiB", format!("{physical_mib}/{commit_mib}"), Tone::Value));
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();''')

def archive_prefix(z):
    roots={n.split('/',1)[0] for n in z.namelist() if n}
    if len(roots)!=1: raise RuntimeError('Unexpected source archive root')
    prefix=next(iter(roots))
    if not prefix.endswith(COMMIT): raise RuntimeError('Source archive revision mismatch')
    return prefix

def recipe_revision():
    return hashlib.sha256(Path(__file__).read_bytes()+(ROOT/'launcher'/'package.json').read_bytes()+b''.join((ROOT/'setup'/n).read_bytes() for n in ('void_menu_batch.rs','void_menu_actions.rs','void_menu_view.rs','void_control_diagram.rs','void_menu_mouse.rs','void_menu_mouse_window.rs','recall_audit.rs','recall_residency.rs','schedule.rs','shader_build.py','cold_pipeline.py','headless_warm.py','warning_cleanup.py','sm610.py'))).hexdigest()

def install():
    started = time.monotonic()
    if os.name != 'nt': raise RuntimeError('Run on Windows.')
    if not BIN.is_file(): raise RuntimeError('Extract the complete VOID package first.')
    if len(sys.argv)>1 and sys.argv[1]=='restore': return restore()
    current = sha(BIN)
    revision = recipe_revision()
    profile=os.environ.get('VOID_ENGINE_PROFILE','release')
    if profile not in ('release','dist','fast'): raise ValueError('Unknown engine profile')
    if current != ORIGINAL and (not BACKUP.is_file() or sha(BACKUP) != ORIGINAL):
        raise RuntimeError('Original VOID executable could not be verified. Extract into a fresh directory.')
    if not shutil.which('cargo'): raise RuntimeError('Rust and MSVC build tools required.')
    WORK.mkdir(parents=True,exist_ok=True)
    archive=WORK/'source.zip'
    if not archive.exists():
        print('Downloading pinned source...',flush=True)
        tmp=archive.with_suffix('.download')
        with urllib.request.urlopen(urllib.request.Request('https://codeload.github.com/larpalpatin/LarpCeption/zip/'+COMMIT,headers={'User-Agent':'VOID-Engine'}),timeout=90) as r,tmp.open('wb') as f: shutil.copyfileobj(r,f)
        tmp.replace(archive)
    source=WORK/('VOID-engine-'+COMMIT)
    # Archive directory name is upstream metadata only; local files use VOID names.
    with zipfile.ZipFile(archive) as z:
        prefix=archive_prefix(z)
        if not source.is_dir():
            import tempfile
            with tempfile.TemporaryDirectory(prefix='void-source-',dir=WORK) as temp:
                dest=Path(temp)
                for n in z.namelist():
                    if not (dest/n).resolve().is_relative_to(dest.resolve()): raise RuntimeError('Unsafe source archive')
                z.extractall(dest)
                (dest/prefix).rename(source)
        originals={p:z.read(prefix+'/'+p).replace(b'\r\n',b'\n') for p in HASHES}
    for p,b in originals.items():
        if blob(b)!=HASHES[p]: raise RuntimeError('Pinned source mismatch: '+p)
    patched={WARM_MAIN:headless_warm.warm_main(originals[WARM_MAIN].decode()),WARM_RUN:originals[WARM_RUN].decode()+headless_warm.RUN,WARM_GPU:originals[WARM_GPU].decode()+headless_warm.GPU,WARM_HLE:originals[WARM_HLE].decode()+'\npub use larp_gpu::pipeline::{void_warm_init, void_warm_shader, void_warm_pipelines};\n',PIPELINE_MAKE:patch_pipeline(originals[PIPELINE_MAKE].decode())+headless_warm.MAKE,BUILD_RS:shader_build_patch(originals[BUILD_RS].decode()),PERF:perf_cache_stats(void_perf(originals[PERF].decode())),OVERLAY:void_overlay(originals[OVERLAY].decode()),SMALL:void_small(originals[SMALL].decode()),HOST:void_host(schedule_host(originals[HOST].decode())),MIPS:schedule_line(adaptive_residency(recall_audit(originals[MIPS].decode()))),CARDZONES:forge_timing(originals[CARDZONES].decode()),LOOK:mouse_look(batch_only(skin(originals[LOOK].decode()))),MENU:clean_classic(mouse_menu(menu_only(originals[MENU].decode()))),DLSS:dlss_live(originals[DLSS].decode()),MOUSE:mouse_window(originals[MOUSE].decode()),SETTINGS:mouse_exports(originals[SETTINGS].decode()),LIFECYCLE:mouse_lifecycle(originals[LIFECYCLE].decode())}
    patched[LOOK]=void_control_diagram(warning_cleanup.look(patched[LOOK]))
    patched[MENU]=warning_cleanup.menu(patched[MENU]) + """\n pub(super) fn void_begin_rebind(s: &mut State, control_idx: usize) {\n    if control_idx >= mouse::CONTROLS.len() {return;}\n    mouse::set_capturing_rebind(true);\n    s.menu.rebind = Some(Rebind {control_idx, wait_release:true});\n    s.menu.note=Some("Press a key or Mouse3/4/5. Esc cancels; Delete clears.".into());\n}\n"""
    patched[SETTINGS]=warning_cleanup.settings(patched[SETTINGS])
    patched[MOUSE]=void_camera_mouse(void_profile_storage(void_control_metadata(warning_cleanup.mouse(patched[MOUSE]))))
    patched[VEHICLE]=void_camera_vehicle(originals[VEHICLE].decode())
    patched[PIPELINE_MAKE]=warning_cleanup.pipeline(patched[PIPELINE_MAKE])
    patched[CLEAN_EXTRA]=warning_cleanup.extra(originals[CLEAN_EXTRA].decode())
    patched[CLEAN_FILE]=warning_cleanup.file(originals[CLEAN_FILE].decode())
    patched[CLEAN_GUARD]=warning_cleanup.view_guard(originals[CLEAN_GUARD].decode())
    # Async lab uses only the original five-context layout or the verified
    # eight-worker non-async layout. Never enable async on expanded workers.
    patched[WARM_RUN]=swap(patched[WARM_RUN], '    crate::subrender::recording_threads(&hash, image.base());', '''    crate::subrender::recording_threads(&hash, image.base());
    void_async_lab(&hash, image.base()).map_err(anyhow::Error::msg)?;''')
    patched[WARM_RUN]+='''
// Guard the requested experiment against silent fallback on an unsupported
// game build. Inspect the exact title instructions before it starts running.
fn void_async_lab(hash: &str, base: usize) -> Result<(), String> {
    let Ok(mode) = std::env::var("VOID_ASYNC_LAB") else { return Ok(()) };
    let (workers, enabled): (u32, bool) = match mode.as_str() {
        "5-on" => (5, true), "5-off" => (5, false), "8-off" => (8, false),
        _ => return Err("Unknown async lab mode".into()),
    };
    let s = larp_game::hooks::hooks(hash).and_then(|h| h.subrender)
        .ok_or("Async lab: unsupported game build")?;
    if std::env::var("LARP_SUBRENDER_WORKERS").ok().and_then(|v| v.parse::<u32>().ok()) != Some(workers) {
        return Err("Async lab: recording worker request does not match mode".into());
    }
    let mut count = s.count.old.to_vec();
    let n = count.len() - 4;
    count[n..].copy_from_slice(&workers.to_le_bytes());
    let mut switch = s.async_compute.old.to_vec();
    let last = switch.len() - 1;
    if workers == 8 { switch[last] = 0; }
    // SAFETY: hash-matched mapped title, verified instruction lengths,
    // no title thread has started.
    unsafe {
        if std::slice::from_raw_parts((base + s.count.rva) as *const u8, count.len()) != count.as_slice() {
            return Err("Async lab: worker-count patch did not match; refusing invalid capture".into());
        }
        if std::slice::from_raw_parts((base + s.async_compute.rva) as *const u8, switch.len()) != switch.as_slice() {
            return Err("Async lab: unexpected async switch bytes; refusing invalid capture".into());
        }
        if workers == 5 && !enabled {
            let mut off = switch.clone();
            off[last] = 0;
            larp_loader::patch(base + s.async_compute.rva, &switch, &off)
                .map_err(|e| format!("Async lab: disabling stock async failed: {e}"))?;
        }
    }
    tracing::info!(workers, async_compute=enabled, context_slots_required=if enabled {workers*2+1} else {workers+1}, "VOID async lab: verified title startup instructions");
    Ok(())
}
'''
    patched[WARM_MAIN]=sm610.main(patched[WARM_MAIN])
    # Capture physical adapter names after the host-name guard but before
    # menu_choices (NVAPI can load proxies), mods::load_all or Streamline.
    patched[WARM_MAIN]=swap(patched[WARM_MAIN], '            let host = execute.then(host_name::apply);', '''            let host = execute.then(host_name::apply);
            if execute { larp_hle::void_capture_physical_adapters(); }''')
    patched[WARM_GPU]+='\npub fn void_capture_physical_adapters() { crate::host::void_capture_physical_adapters(); }\n'
    patched[WARM_HLE]+='\npub use larp_gpu::pipeline::void_capture_physical_adapters;\n'
    patched[HOST]=sm610.host(patched[HOST])
    patched[WARM_GPU]=sm610.pipeline(patched[WARM_GPU])
    patched[WARM_HLE]+='\npub use larp_gpu::pipeline::void_sm610_probe;\n'
    patched[SM_AGILITY]=sm610.agility(originals[SM_AGILITY].decode())
    patched[SM_REPLACE]=sm610.shader_replace(originals[SM_REPLACE].decode())
    changed = 0
    for p,s in patched.items():
        dest=source/p
        data=s.encode()
        if not dest.exists() or dest.read_bytes()!=data:
            dest.write_bytes(data)
            changed += 1
    print(f'Engine source: {changed} changed, {len(patched)-changed} reused.',flush=True)
    env=os.environ.copy()
    for k in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','VOID_BUILD_ID'): env.pop(k,None)
    env['CARGO_TARGET_DIR']=str(WORK/'target')
    env['VOID_RELEASE_VERSION']=json.loads((ROOT/'launcher'/'package.json').read_text(encoding='utf-8'))['version']
    shader_id=shader_build.configure(source,WORK,env)
    if MARKER.is_file() and BACKUP.is_file() and sha(BACKUP) == ORIGINAL:
        try:
            marker = json.loads(MARKER.read_text(encoding='utf-8'))
            if not os.environ.get('VOID_FORCE_ENGINE_BUILD') and marker.get('binary') == current and marker.get('revision') == revision and marker.get('profile') == profile and marker.get('shader_build_id') == shader_id and not os.environ.get('VOID_RECHECK_SHADERS'):
                print('Engine cache hit: verified executable and recipe unchanged.'); return
        except (ValueError, OSError): pass
    if profile=='fast': env['CARGO_PROFILE_RELEASE_LTO']='off'
    print(f'Compiling VOID engine: {profile} profile. Original executable remains in place until build succeeds.',flush=True)
    if os.environ.get('VOID_FORCE_ENGINE_BUILD'):
        subprocess.run(['cargo','clean'],cwd=source,env=env,check=True)
    args=['--profile','dist'] if profile=='dist' else ['--release']
    build_start=time.monotonic()
    subprocess.run(['cargo','build',*args,'--locked','--timings','-p','larp'],cwd=source,env=env,check=True)
    shader_build.report(WORK)
    print(f'Cargo engine build wall time: {time.monotonic()-build_start:.1f}s',flush=True)
    new=WORK/'target'/('dist' if profile=='dist' else 'release')/'larp.exe'
    if not new.is_file() or new.stat().st_size<1000000: raise RuntimeError('Build output missing.')
    if BACKUP.exists() and sha(BACKUP)!=ORIGINAL: raise RuntimeError('Existing backup differs from original; refusing to overwrite.')
    if not BACKUP.exists():
        BACKUP.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(BIN,BACKUP)
    tmp=BIN.with_suffix('.new'); shutil.copy2(new,tmp); os.replace(tmp,BIN)
    MARKER.write_text(json.dumps({'binary':sha(BIN),'revision':revision,'recall_audit':1,'recall_residency':1,'schedule':1,'version':env['VOID_RELEASE_VERSION'],'original':ORIGINAL,'profile':profile,'shader_build_id':shader_id}),encoding='utf-8')
    print(f'Engine installed in {time.monotonic()-started:.1f}s. Original executable preserved.')

if __name__=='__main__':
    try: install()
    except (Exception,KeyboardInterrupt) as e:
        import traceback
        traceback.print_exc()
        print('VOID engine build failed:',e,file=sys.stderr)
        sys.exit(1)
