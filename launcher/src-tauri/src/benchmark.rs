//! One benchmark at a time: what holds off Play meanwhile, and how it is stopped.
use super::Reply;
use std::{path::PathBuf, process::Command, sync::{Mutex, atomic::{AtomicBool, Ordering}}};

pub(super) static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
pub(super) struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}
/// The user's own Play settings on a run's own copies of the files. `launch_inner` leaves the command in `plan`: VIrage starts the engine itself.
pub(super) struct Run {
    pub data: PathBuf,
    pub launch_ini: PathBuf,
    pub controls_ini: PathBuf,
    pub plan: Mutex<Option<Command>>,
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
