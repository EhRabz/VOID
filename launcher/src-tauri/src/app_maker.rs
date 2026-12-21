//! App Maker registry, icon cache and live push.
//!
//! The registry at `<root>/apps/registry.json` is the IPC channel to the
//! running game: writes are atomic, the engine polls the file, applies
//! changes without a restart and answers in `<root>/apps/live-ack.json`.
//! Format v2: `{version, generation, apps:[{id, native_id, name, icon,
//! icon_key, menu}]}`. Legacy v1 (a bare draft array) still loads.
//!
//! Icons arrive as PNG data URIs (the frontend decodes PNG/JPEG/WebP via
//! canvas and re-encodes), are normalized here to 128x128 RGBA, and are
//! cached as `<sha256>.png` plus raw `<sha256>.rgba` for the engine, which
//! has no image decoder. No game files are written.
use super::{err, Launcher, Reply};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    time::{Duration, Instant},
};
use tauri::State;

/// Production gameplay enables the three previously tested phone features.
/// The diagnostic switches are separate and opt-in, and cache-only runs
/// never install the phone hooks.
pub(super) fn configure_launch(cmd: &mut std::process::Command, gameplay: bool) {
    let enabled = gameplay
        && std::env::var("VOID_APPS").ok().as_deref() != Some("0")
        && std::env::var("VOID_PHONE_PROBE").ok().as_deref() != Some("0");
    let rt_probe = std::env::var("VOID_PHONE_RT_PROBE").ok().as_deref() == Some("1");
    let events = std::env::var("VOID_PHONE_LOG_EVENTS").ok().as_deref() == Some("1");
    set_phone_env(cmd, enabled, rt_probe, events);
    // Explicit opt-out for diagnosing a native phone surface mismatch. Icons
    // and command execution remain enabled in screen-space fallback mode.
    if enabled && std::env::var("VOID_PHONE_NATIVE_SURFACE").ok().as_deref()==Some("0") {
        cmd.env("VOID_PHONE_NATIVE_SURFACE","0");
    }
}

fn set_phone_env(cmd: &mut std::process::Command, enabled: bool, rt_probe: bool, events: bool) {
    if !enabled {
        cmd.env("VOID_APPS", "0");
    }
    for key in ["VOID_PHONE_NATIVE_SURFACE", "VOID_PHONE_NATIVE_CALLS", "VOID_PHONE_ICONS"] {
        cmd.env(key, if enabled { "1" } else { "0" });
    }
    for (key, diagnostic) in [("VOID_PHONE_RT_PROBE", rt_probe), ("VOID_PHONE_LOG_EVENTS", events)] {
        if enabled && diagnostic {
            cmd.env(key, "1");
        } else {
            cmd.env_remove(key);
        }
    }
}

const PREFIX: &str = "data:image/png;base64,";
pub const ICON_SIZE: u32 = 128;
const MAX_APPS: usize = 12;

#[derive(Serialize, Deserialize, Clone)]
pub struct Draft {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub native_id: u32,
    pub name: String,
    pub icon: String,
    pub menu: String,
    #[serde(default)]
    pub icon_key: String,
}

#[derive(Serialize, Deserialize, Default)]
struct RegistryFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    generation: u64,
    #[serde(default)]
    apps: Vec<Draft>,
}

/// Same derivation as `larp_core::phone_apps::native_id_for`.
fn native_id_for(id: &str, taken: &[u32]) -> u32 {
    for salt in 0u32.. {
        let mut h: u32 = 0x811C_9DC5 ^ salt.wrapping_mul(0x0100_0193);
        for b in id.bytes() {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
        let candidate = 0x564F_0000 | (h & 0xFFFF);
        if candidate != 0x564F_0000 && !taken.contains(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

fn atomic(path: &Path, bytes: &[u8]) -> Reply<()> {
    let mut f =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing parent")?).map_err(err)?;
    f.write_all(bytes).map_err(err)?;
    f.as_file().sync_all().map_err(err)?;
    f.persist(path).map_err(err)?;
    Ok(())
}

/// Decode a PNG to RGBA8, expanding the common colour types. The frontend
/// canvas path produces RGBA/RGB; anything else is rejected with a clear
/// message instead of being silently mangled.
fn decode_rgba(bytes: &[u8]) -> Reply<(u32, u32, Vec<u8>)> {
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().map_err(err)?;
    let (width, height, color, depth) = {
        let info = reader.info();
        (info.width, info.height, info.color_type, info.bit_depth)
    };
    if width == 0 || height == 0 || width > 1024 || height > 1024 {
        return Err("Icon dimensions must be 1-1024 pixels".into());
    }
    if depth != png::BitDepth::Eight {
        return Err("Icon must be 8-bit; re-pick the image so it is re-encoded".into());
    }
    let size = reader.output_buffer_size().ok_or("Invalid PNG buffer size")?;
    if size > 8 * 1024 * 1024 {
        return Err("PNG decoded size exceeds limit".into());
    }
    let mut decoded = vec![0; size];
    reader.next_frame(&mut decoded).map_err(err)?;
    let pixels = (width * height) as usize;
    let rgba = match color {
        png::ColorType::Rgba => decoded,
        png::ColorType::Rgb => decoded
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => decoded
            .iter()
            .flat_map(|&g| [g, g, g, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => decoded
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        other => return Err(format!("Unsupported icon colour type {other:?}; re-pick the image")),
    };
    if rgba.len() != pixels * 4 {
        return Err("Icon pixel data has the wrong size".into());
    }
    Ok((width, height, rgba))
}

/// Center-crop to square and resample to ICON_SIZE with area averaging.
fn normalize_icon(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let side = width.min(height);
    let x0 = (width - side) / 2;
    let y0 = (height - side) / 2;
    let out = ICON_SIZE as usize;
    let mut result = vec![0u8; out * out * 4];
    for oy in 0..out {
        for ox in 0..out {
            // Source rectangle for this output pixel.
            let sx0 = x0 as f64 + ox as f64 * side as f64 / out as f64;
            let sx1 = x0 as f64 + (ox + 1) as f64 * side as f64 / out as f64;
            let sy0 = y0 as f64 + oy as f64 * side as f64 / out as f64;
            let sy1 = y0 as f64 + (oy + 1) as f64 * side as f64 / out as f64;
            let mut acc = [0f64; 4];
            let mut weight = 0f64;
            let mut sy = sy0.floor() as u32;
            while (sy as f64) < sy1 && sy < height {
                let wy = (sy1.min(sy as f64 + 1.0) - sy0.max(sy as f64)).max(0.0);
                let mut sx = sx0.floor() as u32;
                while (sx as f64) < sx1 && sx < width {
                    let wx = (sx1.min(sx as f64 + 1.0) - sx0.max(sx as f64)).max(0.0);
                    let w = wx * wy;
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += f64::from(rgba[i + c]) * w;
                    }
                    weight += w;
                    sx += 1;
                }
                sy += 1;
            }
            let o = (oy * out + ox) * 4;
            for c in 0..4 {
                result[o + c] = if weight > 0.0 {
                    (acc[c] / weight).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                };
            }
        }
    }
    result
}

fn encode_png(rgba: &[u8]) -> Reply<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(Cursor::new(&mut out), ICON_SIZE, ICON_SIZE);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(err)?;
        writer.write_image_data(rgba).map_err(err)?;
    }
    Ok(out)
}

fn cache_icon(dir: &Path, icon: &str) -> Reply<String> {
    if icon.is_empty() {
        return Ok(String::new());
    }
    let bytes = STANDARD
        .decode(icon.strip_prefix(PREFIX).ok_or("Expected PNG icon data")?)
        .map_err(err)?;
    if bytes.len() > 1_000_000 {
        return Err("PNG exceeds 1 MB".into());
    }
    let (width, height, rgba) = decode_rgba(&bytes)?;
    let normalized = normalize_icon(width, height, &rgba);
    let png_bytes = encode_png(&normalized)?;
    let key = format!("{:x}", Sha256::digest(&png_bytes));
    let png_path = dir.join(format!("{key}.png"));
    if fs::read(&png_path).ok().as_deref() != Some(png_bytes.as_slice()) {
        atomic(&png_path, &png_bytes)?;
    }
    let rgba_path = dir.join(format!("{key}.rgba"));
    if fs::read(&rgba_path).ok().as_deref() != Some(normalized.as_slice()) {
        atomic(&rgba_path, &normalized)?;
    }
    Ok(key)
}

fn read_registry(root: &Path) -> Reply<RegistryFile> {
    let path = root.join("apps/registry.json");
    match fs::read(&path) {
        Ok(bytes) => {
            if let Ok(file) = serde_json::from_slice::<RegistryFile>(&bytes) {
                if file.version >= 2 || !file.apps.is_empty() {
                    return Ok(file);
                }
            }
            // Legacy v1: bare array of drafts.
            let apps: Vec<Draft> = serde_json::from_slice(&bytes).map_err(err)?;
            Ok(RegistryFile { version: 1, generation: 0, apps })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RegistryFile::default()),
        Err(e) => Err(err(e)),
    }
}

/// Assign persistent ids to drafts that lack them and make native ids
/// unique. Existing ids are never changed, so tiles keep their identity
/// across renames, reorders and live pushes.
fn assign_ids(drafts: &mut [Draft]) {
    let mut taken: Vec<u32> = Vec::new();
    for (index, draft) in drafts.iter_mut().enumerate() {
        if draft.id.is_empty() || draft.id.len() > 64 {
            draft.id = format!(
                "app-{}",
                &format!("{:x}", Sha256::digest(format!("{}:{index}", draft.name).as_bytes()))[..16]
            );
        }
        if draft.native_id == 0 || taken.contains(&draft.native_id) {
            draft.native_id = native_id_for(&draft.id, &taken);
        }
        taken.push(draft.native_id);
    }
}

#[tauri::command]
pub fn app_drafts(state: State<Launcher>) -> Reply<Vec<Draft>> {
    let _lock = state.io.lock().map_err(err)?;
    let mut registry = read_registry(&state.root)?;
    assign_ids(&mut registry.apps);
    Ok(registry.apps)
}

fn save_registry(state: &Launcher, mut drafts: Vec<Draft>) -> Reply<u64> {
    if drafts.len() > MAX_APPS
        || drafts.iter().any(|d| {
            d.name.trim().is_empty()
                || d.name.chars().count() > 24
                || d.menu.len() > 524_288
                || d.icon.len() > 1_400_000
                || (!d.icon.is_empty() && !d.icon.starts_with(PREFIX))
        })
    {
        return Err("Invalid app draft".into());
    }
    let dir = state.root.join("apps");
    let icons = dir.join("icons");
    fs::create_dir_all(&icons).map_err(err)?;
    assign_ids(&mut drafts);
    for draft in &mut drafts {
        draft.icon_key = cache_icon(&icons, &draft.icon)?;
    }
    let generation = read_registry(&state.root).map(|r| r.generation + 1).unwrap_or(1);
    let file = RegistryFile { version: 2, generation, apps: drafts };
    atomic(
        &dir.join("registry.json"),
        &serde_json::to_vec_pretty(&file).map_err(err)?,
    )?;
    Ok(generation)
}

#[tauri::command]
pub fn app_save(state: State<Launcher>, drafts: Vec<Draft>) -> Reply<()> {
    let _lock = state.io.lock().map_err(err)?;
    save_registry(&state, drafts)?;
    Ok(())
}

/// Save and push to the running game, waiting briefly for its ack so the
/// UI only claims "live" when the engine actually applied the registry.
#[tauri::command]
pub fn app_live_push(state: State<Launcher>, drafts: Vec<Draft>) -> Reply<String> {
    let count = drafts.len();
    let generation = {
        let _lock = state.io.lock().map_err(err)?;
        save_registry(&state, drafts)?
    };
    let ack_path = state.root.join("apps/live-ack.json");
    let deadline = Instant::now() + Duration::from_millis(3000);
    while Instant::now() < deadline {
        if let Ok(bytes) = fs::read(&ack_path) {
            if let Ok(ack) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                if ack["generation"].as_u64() == Some(generation) {
                    if let Some(error) = ack["error"].as_str() {
                        return Err(format!("Game rejected the apps: {error}"));
                    }
                    let apps = ack["apps"].as_u64().unwrap_or(count as u64);
                    return Ok(format!(
                        "Live in game: {apps} app{} applied (generation {generation})",
                        if apps == 1 { "" } else { "s" }
                    ));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(format!(
        "Saved {count} app{} (generation {generation}). No ack from the game yet: \
         it applies live once VOID is running, or on next launch.",
        if count == 1 { "" } else { "s" }
    ))
}

#[cfg(test)]
mod tests {

    #[test]
    fn standard_phone_launch_enables_features_not_probes() {
        let mut cmd = std::process::Command::new("larp.exe");
        super::set_phone_env(&mut cmd, true, false, false);
        let env: std::collections::BTreeMap<_, _> = cmd.get_envs().map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str()))).collect();
        for key in ["VOID_PHONE_NATIVE_SURFACE", "VOID_PHONE_NATIVE_CALLS", "VOID_PHONE_ICONS"] {
            assert_eq!(env.get(key), Some(&Some("1")));
        }
        for key in ["VOID_PHONE_RT_PROBE", "VOID_PHONE_LOG_EVENTS"] {
            assert_eq!(env.get(key), Some(&None));
        }
    }

    #[test]
    fn cache_only_launch_disables_features_and_probes() {
        let mut cmd = std::process::Command::new("larp.exe");
        super::set_phone_env(&mut cmd, false, true, true);
        let env: std::collections::BTreeMap<_, _> = cmd.get_envs().map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str()))).collect();
        for key in ["VOID_APPS", "VOID_PHONE_NATIVE_SURFACE", "VOID_PHONE_NATIVE_CALLS", "VOID_PHONE_ICONS"] {
            assert_eq!(env.get(key), Some(&Some("0")));
        }
        for key in ["VOID_PHONE_RT_PROBE", "VOID_PHONE_LOG_EVENTS"] {
            assert_eq!(env.get(key), Some(&None));
        }
    }

    #[test]
    fn diagnostic_probes_can_still_be_enabled_independently() {
        let mut cmd = std::process::Command::new("larp.exe");
        super::set_phone_env(&mut cmd, true, true, false);
        let env: std::collections::BTreeMap<_, _> = cmd.get_envs().map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str()))).collect();
        assert_eq!(env.get("VOID_PHONE_RT_PROBE"), Some(&Some("1")));
        assert_eq!(env.get("VOID_PHONE_LOG_EVENTS"), Some(&None));
    }

    use super::*;

    #[test]
    fn native_ids_are_stable_and_unique() {
        let mut drafts = vec![
            Draft { id: "a".into(), native_id: 0, name: "A".into(), icon: String::new(), menu: "[]".into(), icon_key: String::new() },
            Draft { id: "b".into(), native_id: 0, name: "B".into(), icon: String::new(), menu: "[]".into(), icon_key: String::new() },
        ];
        assign_ids(&mut drafts);
        assert_ne!(drafts[0].native_id, drafts[1].native_id);
        assert_eq!(drafts[0].native_id & 0xFFFF_0000, 0x564F_0000);
        let first = drafts[0].native_id;
        assign_ids(&mut drafts);
        assert_eq!(drafts[0].native_id, first);
    }

    #[test]
    fn icon_normalization_is_square_128_rgba() {
        // 4x2 red/green split -> center crop keeps the middle columns.
        let mut rgba = Vec::new();
        for _y in 0..2 {
            for x in 0..4 {
                rgba.extend_from_slice(if x < 2 { &[255, 0, 0, 255] } else { &[0, 255, 0, 255] });
            }
        }
        let out = normalize_icon(4, 2, &rgba);
        assert_eq!(out.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert!(out.chunks_exact(4).all(|p| p[3] == 255));
        let png = encode_png(&out).unwrap();
        let (w, h, back) = decode_rgba(&png).unwrap();
        assert_eq!((w, h), (ICON_SIZE, ICON_SIZE));
        assert_eq!(back, out);
    }
}
