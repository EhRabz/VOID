//! Reports of how the game ran: a summary and the whole log after each session if the player allowed that once, and those of the last session when the
//! player sends them. One that did not get out (VOID was closed, there was no net) goes out when VOID opens the next time. They go to the service in `reports-service`, which files them in a private repository; its address is in
//! `reports-address.txt` (none in it: nothing can be sent, and nobody is asked). Names of Windows users are left out of all of it, also of what Copy log copies.
use std::{fs, io::{Cursor, Write}, path::{Path, PathBuf}, sync::{Mutex, PoisonError, atomic::{AtomicBool, Ordering}}, time::{Duration, SystemTime, UNIX_EPOCH}};
use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use crate::{Launcher, Reply, err};

/// As much of a log goes into a report (an hour of play is some 7 MB, and a tenth of that when packed; the service takes 11 MB), and as much on the
/// clipboard (Discord makes a file of a long text, of 10 MB at most).
const SENT: usize = 80 << 20;
const COPIED: usize = 8 << 20;
/// And as much of what was written down of crashes (one is some 3 KB).
const CRASHES: usize = 1 << 20;

/// Where reports go, if this build has a service.
fn address() -> Option<&'static str> {
    let said = include_str!("../reports-address.txt").lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    said.starts_with("https://").then_some(said)
}

/// The player stopped the session in the launcher: that is no crash.
pub(crate) static STOPPED: AtomicBool = AtomicBool::new(false);

/// A session and how it ended. It stands in the list of those that wait ([`waiting`]) from its beginning until its report is out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Session {
    /// The name of its log.
    log: String,
    /// VOID saw it end. If not, VOID or the whole PC stopped before.
    over: bool,
    code: Option<i32>,
    stopped: bool,
    minutes: f64,
}

/// Sessions whose reports are not out yet, the oldest first, as `change` leaves them. (In a file: VOID may be closed at any time.)
fn waiting(root: &Path, change: impl FnOnce(&mut Vec<Session>)) -> Vec<Session> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let file = root.join("launcher").join("reports-waiting.json");
    let mut list: Vec<Session> = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let before = list.clone();
    change(&mut list);
    if list.is_empty() { let _ = fs::remove_file(&file); }
    else if list != before { if let Ok(text) = serde_json::to_vec(&list) { let _ = fs::write(&file, text); } }
    list
}

fn no_longer(root: &Path, log: &str) { waiting(root, |list| list.retain(|s| s.log != log)); }

fn name(path: &Path) -> String { path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()) }

/// The newest log of a session.
fn newest(root: &Path) -> Option<PathBuf> {
    let logs = fs::read_dir(root.join("logs")).ok()?.filter_map(Result::ok).map(|e| e.path());
    // (Their names begin with the time in milliseconds, of 13 digits.)
    logs.filter(|p| p.extension().is_some_and(|x| x == "log") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("void-"))).max()
}

fn read(path: &Path) -> Reply<String> { Ok(String::from_utf8_lossy(&fs::read(path).map_err(err)?).into_owned()) }

/// `text` with `<user>` for the name behind each `\Users\`, whichever separators and however many there are, and for the profile folder's own name where
/// that whole folder is written (it need not be under `Users`).
fn without_names(text: &str, profile: Option<&str>) -> String {
    let sep = ['/', '\\'];
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let mut rest = line;
        // (Only ASCII changes its case here, so places in the two are the same.)
        while let Some(at) = rest.to_ascii_lowercase().find("users") {
            let (before, after) = (&rest[..at], &rest[at + 5..]);
            let name = after.trim_start_matches(sep);
            let end = name.find(['/', '\\', '"', '\'', '<', '>', '|', ':', '*', '?', '\r', '\n', '\t', ',', ';', ')', ']']).unwrap_or(name.len());
            let is_path = before.ends_with(sep) && name.len() < after.len() && end > 0;
            out.push_str(&rest[..rest.len() - if is_path { name.len() } else { after.len() }]);
            rest = if is_path { out.push_str("<user>"); &name[end..] } else { after };
        }
        out.push_str(rest);
    }
    let Some(profile) = profile.map(|p| p.trim_end_matches(sep)).filter(|p| p.len() > 3) else { return out };
    let Some((above, _)) = profile.rsplit_once(sep) else { return out };
    for (from, to) in [(profile.to_owned(), format!("{above}\\<user>")), (profile.replace('\\', "/"), format!("{}/<user>", above.replace('\\', "/"))), (profile.replace('\\', "\\\\"), format!("{}\\\\<user>", above.replace('\\', "\\\\")))] {
        out = out.replace(&from, &to);
    }
    out
}

fn clean(text: &str) -> String { without_names(text, std::env::var("USERPROFILE").ok().as_deref()) }

/// The longest part of `text` from its start, or its end, of at most `most` bytes and whole lines.
fn start_of(text: &str, most: usize) -> &str {
    if text.len() <= most { return text }
    let at = (0..=most).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
    &text[..text[..at].rfind('\n').map_or(at, |i| i + 1)]
}
fn end_of(text: &str, most: usize) -> &str {
    if text.len() <= most { return text }
    let at = (text.len() - most..text.len()).find(|&i| text.is_char_boundary(i)).unwrap_or(text.len());
    &text[text[at..].find('\n').map_or(at, |i| at + i + 1)..]
}

/// A log of at most about `most` bytes: its start, its end, and of what lies between the lines that warn.
fn shortened(text: &str, most: usize) -> String {
    if text.len() <= most { return text.to_owned() }
    let first = start_of(text, most / 4);
    let last = end_of(&text[first.len()..], most / 2);
    let between = &text[first.len()..text.len() - last.len()];
    let warns: String = between.split_inclusive('\n').filter(|l| [" WARN ", " ERROR ", "panicked"].iter().any(|w| l.contains(w))).collect();
    format!("{first}\n[VOID] {} KB are left out here. The warnings among them:\n{}\n[VOID] The end of the log:\n{last}", between.len() >> 10, start_of(&warns, most / 4))
}

/// Seconds since 1970 of a line that begins with a time such as `2026-12-26T03:24:16.006844Z`.
fn time_of(line: &str) -> Option<f64> {
    let (day, rest) = line.split_once('T')?;
    let clock = rest.split_once('Z')?.0;
    let mut date = day.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (date.next()??, date.next()??, date.next()??);
    let mut time = clock.split(':').map(|n| n.parse::<f64>().ok());
    let (h, min, s) = (time.next()??, time.next()??, time.next()??);
    if !(1970..3000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None }
    // Days from the civil calendar, with years that begin in March.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 719_469;
    Some(days as f64 * 86_400.0 + h * 3600.0 + min * 60.0 + s)
}

/// The number `text` begins with.
fn number(text: &str) -> Option<f64> {
    let text = text.trim_start();
    text[..text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len())].parse().ok()
}
fn after<'a>(line: &'a str, words: &str) -> Option<&'a str> { line.split_once(words).map(|(_, rest)| rest) }

/// How a log's first line ends when its session only warms the shaders.
pub(crate) const WARMING: &str = " | Warming only";

/// What a log says of its session.
#[derive(Default, Debug, PartialEq)]
struct Facts { native: bool, card: String, bar: String, started: bool, cannot: Option<String>, warmed: bool, only_warmed: bool, warm_minutes: Option<f64>, fps: Option<f64>, average: Option<f64>, stutters: usize, bad: usize, over_memory: usize, looks: usize }

/// `began`: when the session's log was made, in seconds since 1970.
fn facts(log: &str, began: Option<f64>) -> Facts {
    let mut f = Facts::default();
    let (mut rates, mut first, mut last_long): (Vec<f64>, Option<f64>, f64) = (Vec::new(), None, f64::MIN);
    let mut played = false;
    for line in log.lines() {
        if line.starts_with("[VOID] Session ") { (f.native, f.only_warmed) = (line.contains("Native engine"), line.ends_with(WARMING)); }
        else if let Some(card) = line.strip_prefix("native ").filter(|l| l.contains(", driver ")) { if f.card.is_empty() { f.card = card.trim().to_owned(); } }
        else if let Some(bar) = line.strip_prefix("native ").and_then(|l| l.trim_start().strip_prefix("Resizable BAR: ")) { if f.bar.is_empty() { f.bar = bar.trim().to_owned(); } }
        else if line.starts_with("VOID_WARM ") { f.warmed |= !played; }
        else if line == "VOID_NATIVE_STARTED" { (f.started, played) = (true, true); }
        else if let Some(why) = line.strip_prefix("VOID_NATIVE_CANNOT ") { f.cannot = Some(why.to_owned()); }
        else if let Some(said) = after(line, "::frames: long frame ") {
            let (Some(at), Some(ms), Some(usual)) = (time_of(line), after(said, ": ").and_then(number), after(said, "usual ").and_then(number)) else { continue };
            // (The first two minutes are the loading.)
            if ms < 50.0 || ms < 2.0 * usual || first.is_none_or(|first| at < first + 120.0) { continue }
            if at - last_long > 1.0 { f.stutters += 1; f.bad += usize::from(ms >= 250.0); }
            last_long = at;
        }
        else if let Some(said) = after(line, "::frames: ").filter(|s| s.contains(" fps, ")) {
            let (Some(at), Some(rate)) = (time_of(line), number(said)) else { continue };
            if at < *first.get_or_insert(at) + 120.0 { continue }
            rates.push(rate);
            if let Some((used, room)) = after(said, "generated ones; ").or(after(said, "; ")).and_then(|m| Some((number(m)?, number(after(m, " of ")?)?))) {
                f.looks += 1;
                f.over_memory += usize::from(used > room);
            }
        }
    }
    if f.warmed { f.warm_minutes = began.zip(first).map(|(began, first)| (first - began) / 60.0).filter(|m| (0.0..600.0).contains(m)); }
    rates.sort_by(f64::total_cmp);
    f.fps = rates.get(rates.len() / 2).copied();
    // (Menus run at many times the game's rate, and are left out.)
    if let Some(fps) = f.fps { rates.retain(|r| *r <= 2.0 * fps); }
    f.average = (!rates.is_empty()).then(|| rates.iter().sum::<f64>() / rates.len() as f64);
    f
}

/// How it went, in the word the service files it under.
fn kind(f: &Facts, ended: &Session) -> &'static str {
    match ended.code {
        _ if ended.stopped => "ok",
        _ if f.cannot.is_some() => "nostart",
        Some(0) => "ok",
        _ if f.native && !f.started && !f.only_warmed => "nostart",
        _ => "crash",
    }
}

fn summary(f: &Facts, log: &str, ended: Option<&Session>) -> String {
    let mut out = format!("VOID {}\nEngine: {}\n", env!("CARGO_PKG_VERSION"), if f.native { "Native" } else { "Classic" });
    let mut say = |name: &str, what: String| out.push_str(&format!("{name}: {what}\n"));
    // (Two reports with the same one are of the same session.)
    say("Log", log.to_owned());
    if !f.card.is_empty() { say("Card", f.card.clone()); }
    if !f.bar.is_empty() { say("Resizable BAR", f.bar.clone()); }
    if let Some(e) = ended {
        say("Ended", match e.code { _ if !e.over => "unseen, VOID or the PC stopped first".into(), _ if e.stopped => "stopped in the launcher".into(), Some(0) => "normally".into(), Some(c) => format!("with {:#010X}", c as u32), None => "without a code".into() });
        say("Minutes", format!("{:.1}", e.minutes));
    }
    if let Some(why) = &f.cannot { say("Could not start", why.clone()); }
    if f.only_warmed { say("Only warmed shaders", "yes".into()); }
    if let Some(m) = f.warm_minutes { say("Minutes until the picture, with a warm-up", format!("{m:.1}")); }
    if let Some((fps, average)) = f.fps.zip(f.average) { say("Average frame rate", format!("{average:.1} (middle {fps:.1})")); say("Stutters", format!("{}, {} of them 250 ms or longer", f.stutters, f.bad)); }
    if f.looks > 0 { say("Over the card's memory", format!("{} % of the time", 100 * f.over_memory / f.looks)); }
    out
}

/// When a log was begun, by its name.
fn began(path: &Path) -> Option<f64> { path.file_name()?.to_str()?.strip_prefix("void-")?.split('-').next()?.parse::<f64>().ok().map(|ms| ms / 1000.0) }

/// The log of the program that warmed the shaders for a session of the native engine, at most `most` bytes of it. It has a file of its own, which the
/// next warming writes anew: it counts if it was written while this session ran.
fn warming(path: &Path, f: &Facts, most: usize) -> String {
    let there = || {
        if !(f.native && f.warmed) { return None }
        let own = path.with_file_name("native").join("game-pipelines.log");
        let when = |of: &Path| fs::metadata(of).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|t| t.as_secs_f64());
        let (written, last) = (when(&own)?, when(path)?);
        if written < began(path)? || written > last + 60.0 { return None }
        read(&own).ok()
    };
    there().map_or(String::new(), |log| format!("\n[VOID] The log of the shader warming before play:\n{}", shortened(&log, most)))
}

/// What both engines wrote down of the crashes between `from` and `to` (seconds since 1970), at most `most` bytes of it. Every session adds to that one
/// file; a session's log may end without a word of its crash.
fn crashes(data: &Path, from: Option<f64>, to: f64, most: usize) -> String {
    let Some((from, text)) = from.zip(read(&data.join("7952987A").join("crashes.log")).ok()) else { return String::new() };
    let mut out = String::new();
    let mut ours = false;
    for line in text.split_inclusive('\n') {
        // (Each begins with a line such as `unix time 1798698228, process 416`, in whole seconds.)
        if let Some(at) = line.strip_prefix("unix time ").and_then(number) { ours = (from - 1.0..=to).contains(&at); }
        if ours { out.push_str(line); }
    }
    start_of(&out, most).to_owned()
}

/// The first of the crashes ([`crashes`]) in a line for the summary.
fn cause(crashes: &str) -> String {
    crashes.lines().nth(1).map_or(String::new(), |l| format!("Crash: {}\n", l.trim_start_matches("larp: ")))
}

fn with_title(crashes: &str) -> String { if crashes.is_empty() { String::new() } else { format!("\n[VOID] The crashes of this session:\n{crashes}") } }

/// A text as a zip file with it alone in it.
fn packed(text: &str) -> Reply<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("void-log.txt", zip::write::SimpleFileOptions::default()).map_err(err)?;
    zip.write_all(text.as_bytes()).map_err(err)?;
    Ok(zip.finish().map_err(err)?.into_inner())
}

fn send(kind: &str, engine: &str, text: &str) -> Reply<()> {
    let to = address().ok_or("This build of VOID has no address for reports.")?;
    // (The service only hands it on: it may not work long enough to turn a log into this itself, or to look into it for the rest.)
    let to = format!("{to}?version={}&engine={engine}&kind={kind}", env!("CARGO_PKG_VERSION"));
    let body = base64::engine::general_purpose::STANDARD.encode(packed(text)?);
    let client = reqwest::blocking::Client::builder().https_only(true).timeout(Duration::from_secs(180)).user_agent("VOID").build().map_err(err)?;
    let said = client.post(to).header("content-type", "text/plain").body(body).send().map_err(|e| if e.is_connect() || e.is_timeout() { "The report service can't be reached. Try again later.".to_owned() } else { err(e.without_url()) })?;
    match said.status().as_u16() {
        200..=299 => Ok(()),
        429 => Err("Too many reports at once. Try again in a minute.".into()),
        code => Err(format!("The report service did not take it ({code}).")),
    }
}

fn engine(f: &Facts) -> &'static str { if f.native { "native" } else { "classic" } }

/// A session begins, with this log. `allowed`: what the player said to reports ("on", or something else).
pub(crate) fn begins(root: &Path, allowed: &str, log: &Path) {
    if address().is_some() && allowed == "on" { waiting(root, |list| list.push(Session { log: name(log), ..Default::default() })); }
}

/// Notes that the session that runs is over.
fn over(root: &Path, code: Option<i32>, stopped: bool) -> Option<Session> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let mut it = None;
    waiting(root, |list| if let Some(s) = list.last_mut().filter(|s| !s.over) {
        let minutes = began(Path::new(&s.log)).map_or(0.0, |began| (now - began) / 60.0);
        (s.over, s.code, s.stopped, s.minutes) = (true, code, stopped, minutes);
        it = Some(s.clone());
    });
    it
}

/// VOID is closed, and the game with it, or it ended by itself just before. The report goes out when VOID opens again.
pub(crate) fn closing(root: &Path, code: Option<i32>) { over(root, code, STOPPED.load(Ordering::Relaxed)); }

/// Sends the report of a session, which waits no longer then. What came of it, for the Console; nothing if there was nothing to send.
fn report(root: &Path, data: &Path, mut session: Session) -> Option<String> {
    let path = root.join("logs").join(&session.log);
    let Ok(log) = read(&path) else { no_longer(root, &session.log); return None };
    let began = began(&path);
    if !session.over {
        let last = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        session.minutes = began.zip(last).map_or(0.0, |(began, last)| (last.as_secs_f64() - began) / 60.0);
    }
    let f = facts(&log, began);
    // (Nothing was missing.)
    if f.only_warmed && !f.warmed && session.code == Some(0) { no_longer(root, &session.log); return None }
    // (If the PC stopped, the log's last line may be older than the crash.)
    let crashes = crashes(data, began, began.unwrap_or(0.0) + session.minutes * 60.0 + 15.0, CRASHES);
    let text = format!("{}{}\n{}{}{}", summary(&f, &session.log, Some(&session)), cause(&crashes), shortened(&log, SENT), warming(&path, &f, SENT / 4), with_title(&crashes));
    Some(match send(kind(&f, &session), engine(&f), &clean(&text)) {
        Ok(()) => { no_longer(root, &session.log); format!("[VOID] Report sent: {}", session.log) }
        Err(e) => format!("[VOID] No report was sent: {e} VOID tries again when it opens next."),
    })
}

/// A session that has a log is over. If the player allowed reports when it began, one goes out beside everything else.
pub(crate) fn ended(app: &AppHandle, code: Option<i32>) {
    let (root, data) = { let state = app.state::<Launcher>(); (state.root.clone(), state.data.clone()) };
    let stopped = STOPPED.swap(false, Ordering::Relaxed);
    let Some(session) = over(&root, code, stopped) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        // (What the game said last is still on its way into the log.)
        std::thread::sleep(Duration::from_secs(2));
        if let Some(line) = report(&root, &data, session) { let _ = app.emit("void-log", line); }
    });
}

/// VOID opens: what waits from before goes out now, if the player still allows it. (Not beside another VOID, whose game may be running.)
pub(crate) fn catch_up(app: &AppHandle) {
    /// The service takes five a minute, and a session may end meanwhile.
    const AT_ONCE: usize = 4;
    if address().is_none() { return }
    let (root, data) = { let state = app.state::<Launcher>(); (state.root.clone(), state.data.clone()) };
    let list = waiting(&root, |_| ());
    if list.is_empty() { return }
    if crate::load_config(&root).reports != "on" { waiting(&root, Vec::clear); return }
    let app = app.clone();
    std::thread::spawn(move || {
        if crate::updater::no_running().is_err() { return }
        // (The window has to be there for the Console.)
        std::thread::sleep(Duration::from_secs(5));
        for session in list.into_iter().rev().take(AT_ONCE) {
            if let Some(line) = report(&root, &data, session) { let _ = app.emit("void-log", line); }
        }
    });
}

/// Whether this build can send reports.
#[tauri::command] pub(crate) fn reports_can() -> bool { address().is_some() }

/// The newest log for the clipboard.
#[tauri::command] pub(crate) async fn log_text(app: AppHandle) -> Reply<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State<Launcher> = app.state();
        let path = newest(&state.root).ok_or("There is no log yet. Play once with Save session logs on.")?;
        let log = read(&path)?;
        let warmed = warming(&path, &facts(&log, began(&path)), COPIED / 4);
        // (The newest log is of the last session: what was written down since is of that one.)
        let crashes = with_title(&crashes(&state.data, began(&path), f64::MAX, CRASHES));
        Ok(clean(&format!("{}{warmed}{crashes}", shortened(&log, COPIED - warmed.len() - crashes.len()))))
    }).await.map_err(err)?
}

/// Sends the newest log because the player asks for it.
#[tauri::command] pub(crate) async fn log_send(app: AppHandle) -> Reply<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State<Launcher> = app.state();
        let path = newest(&state.root).ok_or("There is no log yet. Play once with Save session logs on.")?;
        let log = read(&path)?;
        let f = facts(&log, began(&path));
        let name = name(&path);
        let crashes = crashes(&state.data, began(&path), f64::MAX, CRASHES);
        send("sent", engine(&f), &clean(&format!("{}{}\n{}{}{}", summary(&f, &name, None), cause(&crashes), shortened(&log, SENT), warming(&path, &f, SENT / 4), with_title(&crashes))))?;
        // (It need not go out a second time. While it is still played it does: there will be more in it.)
        waiting(&state.root, |list| list.retain(|s| s.log != name || !s.over));
        Ok(())
    }).await.map_err(err)?
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn names_are_left_out() {
        let of = |t: &str| without_names(t, Some(r"D:\Profiles\Ann Lee"));
        assert_eq!(of(r"C:\Users\Ann Lee\AppData and c:/users/bob/x"), r"C:\Users\<user>\AppData and c:/users/<user>/x");
        assert_eq!(of(r#"{"a":"C:\\Users\\Zoë\\b"}"#), r#"{"a":"C:\\Users\\<user>\\b"}"#);
        assert_eq!(of("at \\\\?\\C:\\Users\\bob\nnext"), "at \\\\?\\C:\\Users\\<user>\nnext");
        assert_eq!(of(r"D:\Profiles\Ann Lee\x D:/Profiles/Ann Lee/y"), r"D:\Profiles\<user>\x D:/Profiles/<user>/y");
        assert_eq!(of("3 users of it, Users"), "3 users of it, Users");
    }
    #[test] fn a_long_log_keeps_its_ends_and_warnings() {
        let mut log = String::from("first\n");
        for i in 0..4000 { log.push_str(&format!("line {i} é\n")); if i == 2000 { log.push_str("x  WARN here\n"); } }
        log.push_str("last\n");
        let short = shortened(&log, 8000);
        assert!(short.starts_with("first\n") && short.ends_with("last\n") && short.contains(" WARN here") && short.len() < 9000, "{}", short.len());
        assert_eq!(shortened("a\n", 10), "a\n");
    }
    #[test] fn a_session_waits_until_its_report_is_out() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("launcher")).unwrap();
        let there = || waiting(root.path(), |_| ());
        let begin = |log: &str| { waiting(root.path(), |l| l.push(Session { log: log.into(), ..Default::default() })); };
        assert!(there().is_empty() && over(root.path(), Some(0), false).is_none());
        begin("void-1798255440000-1.log");
        assert!(!there()[0].over, "the PC may stop now");
        let first = over(root.path(), Some(0), false).unwrap();
        assert!(first.over && first.code == Some(0) && first.minutes != 0.0 && there() == [first.clone()]);
        assert!(over(root.path(), Some(1), true).is_none(), "it ends once");
        begin("void-1798255450000-1.log");
        closing(root.path(), Some(-5));
        assert!(there()[1].code == Some(-5) && there()[0] == first);
        no_longer(root.path(), &first.log);
        assert_eq!(there().len(), 1);
        // (Its log is gone: nobody can send it.)
        assert!(report(root.path(), root.path(), there()[0].clone()).is_none() && there().is_empty());
        assert!(!root.path().join("launcher/reports-waiting.json").exists());
        let unseen = Session { log: "a".into(), ..Default::default() };
        assert_eq!(kind(&Facts { native: true, started: true, ..Default::default() }, &unseen), "crash");
        assert!(summary(&Facts::default(), "a", Some(&unseen)).contains("Ended: unseen"));
    }
    #[test] fn a_packed_log_is_whole() {
        let log: String = (0..5000).map(|i| format!("line {i} é\n")).collect();
        let packed = packed(&log).unwrap();
        assert!(packed.starts_with(b"PK\x03\x04") && packed.len() < log.len() / 2, "{}", packed.len());
        let mut zip = zip::ZipArchive::new(Cursor::new(packed)).unwrap();
        assert_eq!(std::io::read_to_string(zip.by_index(0).unwrap()).unwrap(), log);
    }
    #[test] fn the_warmings_log_goes_along_with_its_session() {
        let root = tempfile::tempdir().unwrap();
        let logs = root.path().join("logs");
        fs::create_dir_all(logs.join("native")).unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
        let of = |ms: u128| { let path = logs.join(format!("void-{ms}-1.log")); fs::write(&path, "x").unwrap(); path };
        let (this, later) = (of(now - 60_000), of(now + 60_000));
        let f = Facts { native: true, warmed: true, ..Default::default() };
        assert_eq!(warming(&this, &f, 100), "", "there is none");
        fs::write(logs.join("native").join("game-pipelines.log"), "why it failed\n").unwrap();
        assert!(warming(&this, &f, 100).ends_with("\nwhy it failed\n"));
        assert_eq!(warming(&later, &f, 100), "", "of an earlier session");
        assert_eq!(warming(&this, &Facts { native: true, ..Default::default() }, 100), "", "nothing was warmed");
    }
    #[test] fn a_sessions_own_crashes_go_along() {
        let data = tempfile::tempdir().unwrap();
        let of = |from, to| crashes(data.path(), from, to, CRASHES);
        assert_eq!(of(Some(0.0), f64::MAX), "", "there is none");
        assert_eq!((cause(""), with_title("")), (String::new(), String::new()));
        fs::create_dir_all(data.path().join("7952987A")).unwrap();
        let one = |at: u32, what: &str| format!("unix time {at}, process 7\nlarp: unhandled exception {what}\n  #0  void-game.exe+0x1\n\n");
        let (a, b, c) = (one(1000, "a"), one(2000, "b"), one(3000, "c"));
        fs::write(data.path().join("7952987A").join("crashes.log"), format!("{a}{b}{b}{c}")).unwrap();
        assert_eq!(of(Some(1500.0), 2015.0), format!("{b}{b}"));
        assert_eq!(of(Some(2000.9), 2015.0), format!("{b}{b}"), "whole seconds");
        assert_eq!(of(Some(2500.0), f64::MAX), c);
        assert_eq!((of(Some(1100.0), 1900.0), of(None, f64::MAX)), (String::new(), String::new()));
        assert_eq!(cause(&format!("{b}{c}")), "Crash: unhandled exception b\n");
        assert!(with_title(&b).ends_with(&b) && crashes(data.path(), Some(0.0), f64::MAX, a.len() + 5) == a);
    }
    #[test] fn a_log_says_how_it_went() {
        assert_eq!(time_of("1970-01-02T00:00:01.5Z x"), Some(86_401.5));
        assert_eq!(time_of("2026-12-26T03:24:16.0Z x"), Some(1_798_255_456.0));
        let line = |s: u32, what: &str| format!("2026-12-26T03:{:02}:{:02}.000000Z  INFO darner_pc::render::frames: {what}\n", 24 + s / 60, s % 60);
        let mut log = String::from("[VOID] Session x | series-x | Native engine\nnative         Resizable BAR: on, through Windows\nnative         NVIDIA GeForce RTX 3080 Ti, driver 1, programs for nvidia-32\nVOID_WARM step=1 steps=1 done=1 total=2\nVOID_NATIVE_STARTED\n");
        for s in (0..400).step_by(5) { log += &line(s, "31.0 fps, 32.3 ms a frame, the longest 50.3 ms; 62 fps with generated ones; 8237 of 10421 MiB on the card, 1684 beside it"); }
        for s in [20, 200, 200, 300] { log += &line(s, "long frame 5: 300.0 ms, usual 30.0; the longest of each kind: buffers 1 ms (1)"); }
        let f = facts(&log, Some(1_798_255_440.0 - 600.0));
        assert_eq!((f.average, f.bar.as_str()), (Some(31.0), "on, through Windows"));
        assert_eq!((f.native, f.started, f.fps, f.stutters, f.bad, f.over_memory), (true, true, Some(31.0), 2, 2, 0));
        assert!(f.looks > 40 && f.card.starts_with("NVIDIA") && f.warm_minutes == Some(10.0), "{f:?}");
        let end = |code, stopped| Session { over: true, code: Some(code), stopped, ..Default::default() };
        assert_eq!([kind(&f, &end(0, false)), kind(&f, &end(-5, false)), kind(&f, &end(1, true)), kind(&Facts { native: true, ..Default::default() }, &end(1, false))], ["ok", "crash", "ok", "nostart"]);
    }
}
