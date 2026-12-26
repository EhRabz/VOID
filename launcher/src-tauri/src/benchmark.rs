//! One benchmark at a time: what holds off Play meanwhile, and how it is stopped.
use super::{Config, Reply, err};
use std::{fs, path::PathBuf, process::Command, sync::{Mutex, atomic::{AtomicBool, Ordering}}};

pub(super) static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
pub(super) struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}
/// The user's own Play settings on a run's own copies of the files. For Classic, `launch_inner` leaves the command in `plan`: VIrage starts the engine
/// itself. For the native engine: `native::for_benchmark`.
pub(super) struct Run {
    pub data: PathBuf,
    pub launch_ini: PathBuf,
    pub controls_ini: PathBuf,
    pub plan: Mutex<Option<Command>>,
}
impl Run {
    /// The launcher's settings, for the game's F10 menu.
    pub(super) fn write_ini(&self, config: &Config) -> Reply<()> {
        let mut text = format!("profile={}\n", config.profile);
        for (k, v) in &config.values {
            text.push_str(&format!("{k}={v}\n"));
        }
        for (k, v) in &config.optional {
            text.push_str(&format!("{k}={}\n", u8::from(*v)));
        }
        fs::write(&self.launch_ini, text).map_err(err)
    }
}
/// Holds off Play, updates and cache changes until the guard is dropped.
pub(super) fn begin() -> Reply<Guard> {
    if ACTIVE.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return Err("A benchmark is already running".into());
    }
    CANCEL.store(false, Ordering::Release);
    Ok(Guard)
}
pub(super) fn cancelled() -> bool {
    CANCEL.load(Ordering::Acquire)
}
#[tauri::command]
pub(super) fn benchmark_stop() -> Reply<()> {
    CANCEL.store(true, Ordering::Release);
    Ok(())
}
