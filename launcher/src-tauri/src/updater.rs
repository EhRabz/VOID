//! GitHub update check and detached source-build installer.
use super::{err, Launcher, Reply};
use std::{fs, path::Path, process::{Command, Stdio}};
use tauri::{AppHandle, State};
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn python(root: &Path, args: &[&str], detached: bool) -> Reply<Option<serde_json::Value>> {
    for (program, first) in [("py", Some("-3")), ("python", None)] {
        let mut cmd = Command::new(program);
        if let Some(a) = first { cmd.arg(a); }
        cmd.arg(root.join("setup/update.py")).args(args).current_dir(root);
        #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(if detached { 0x00000010 } else { 0x08000000 }); }
        if detached {
            // New console remains open during compilation; worker waits for this launcher to exit.
            match cmd.spawn() { Ok(_) => return Ok(None), Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue, Err(e) => return Err(err(e)) }
        } else {
            cmd.stdin(Stdio::null());
            match cmd.output() {
                Ok(o) if o.status.success() => return serde_json::from_slice(&o.stdout).map(Some).map_err(err),
                Ok(o) => return Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(err(e)),
            }
        }
    }
    Err("Python 3 is required for source updates. Install the VOID build prerequisites.".into())
}
#[tauri::command]
pub(super) async fn update_check(state: State<'_, Launcher>) -> Reply<serde_json::Value> {
    let root = state.root.clone();
    tauri::async_runtime::spawn_blocking(move || python(&root, &["check", VERSION], false)?.ok_or_else(|| "Missing update response".into())).await.map_err(err)?
}
#[tauri::command]
pub(super) fn update_install(app: AppHandle, state: State<Launcher>, version: String, commit: String) -> Reply<()> {
    let mut child = state.child.lock().map_err(err)?;
    if let Some(p) = child.as_mut() { if p.try_wait().map_err(err)?.is_none() { return Err("Stop the game before installing an update.".into()); } }
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) || version.len() > 32 || !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') { return Err("Invalid update version or commit".into()); }
    let area = state.root.join(".void-update");
    fs::create_dir_all(&area).map_err(err)?;
    let pending = area.join("pending");
    fs::OpenOptions::new().create_new(true).write(true).open(&pending).map_err(|_| "Another update is pending. See .void-update for recovery information.".to_owned())?;
    let pid = std::process::id().to_string();
    if let Err(e) = python(&state.root, &["apply", VERSION, &version, &commit, &pid], true) { let _ = fs::remove_file(&pending); return Err(e); }
    drop(child);
    app.exit(0);
    Ok(())
}
