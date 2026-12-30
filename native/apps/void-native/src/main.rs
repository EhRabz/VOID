//! The game as a Windows program of its own (`../../game`, from Hustler by CoinTosser and Darner by TrustNo1, GPL-3.0-or-later): makes that program from
//! the player's own copy of the game and starts it. VOID's launcher runs this one beside the game, as it runs `larp.exe` for the Classic engine.
//!
//! In the native folder lie:
//!
//! - `void_native.dll`, `void-native-make.exe` and `render.pipelines`, the list of the engine's pipelines, which this program carries ([`parts`]), and
//!   Microsoft's `D3D12\D3D12Core.dll`, which is VOID's;
//! - `render.pack`, made once from the game's files ([`making`]);
//! - `void-game.exe`, the game's program, made by `void-native-make.exe` whenever it would be another one.
//!
//! What this card's driver makes of the pipelines goes into the cache folder before play ([`prepare`]).
//!
//! `void-native run <the game's exe> <native folder> <data folder> <cache folder> <VOID's bin folder> <the game's log>`; `warm` instead of `run` ends
//! before the game starts. What it prints is for the launcher: `VOID_WARM step=1 steps=2 done=5 total=10` moves its bar, `VOID_NATIVE_CANNOT <why>` says why there is no game (exit code [`CANNOT`]), and
//! everything else is for the log. It ends when the game does, with the game's exit code; whoever ends it ends the game ([`Job`]).

mod card;
mod making;
mod parts;
mod prepare;
mod programs;

use std::cell::Cell;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Windows reads both when it loads Direct3D (`build.rs` exports them): the runtime the native program will use is the one the card is asked with.
/// (The path is seen from this program's folder, VOID's `bin`.)
#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKVersion: u32 = 620;
#[repr(transparent)]
pub struct Text(*const u8);
// SAFETY: it points at a constant.
unsafe impl Sync for Text {}
#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKPath: Text = Text(c".\\D3D12\\".as_ptr().cast());

/// The build of the game this is for: the BLAKE3 of its executable (`../../game`'s `title::BUILD`).
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The program made: NVIDIA's profile goes by this name.
const PROGRAM: &str = "void-game.exe";
/// What the program's log says once all of ours is in place.
const BEGINS: &str = "everything is in place; the game begins";
/// There is no native game on this PC, or not yet; the launcher says why.
const CANNOT: u8 = 3;

/// Prints a line. (The launcher may be gone, and its end of the pipe with it: no reason to end the game.)
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn main() -> ExitCode {
    let given: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let what = given.first().and_then(|what| what.to_str()).unwrap_or_default();
    match (what, &given[given.len().min(1)..]) {
        ("card", []) => {
            say(&card::look());
            ExitCode::SUCCESS
        }
        ("run" | "warm", [game, folder, data, cache, bin, log]) => {
            let at = Places { game, folder, data, cache, bin, log };
            match run(&at, what == "run") {
                Ok(code) => ExitCode::from(code),
                Err(why) => {
                    say(&format!("VOID_NATIVE_CANNOT {}", format!("{why:#}").replace(['\r', '\n'], " ")));
                    ExitCode::from(CANNOT)
                }
            }
        }
        _ => {
            say("void-native run|warm <the game's exe> <native folder> <data folder> <cache folder> <bin folder> <log>");
            ExitCode::from(2)
        }
    }
}

struct Places<'a> {
    game: &'a Path,
    folder: &'a Path,
    data: &'a Path,
    cache: &'a Path,
    bin: &'a Path,
    log: &'a Path,
}

impl Places<'_> {
    /// Gives the game's program its folders.
    fn around(&self, run: &mut Command) -> Result<()> {
        run.current_dir(self.folder)
            .env("DARNER_GAME_DIR", self.game.parent().context("the game's folder")?)
            .env("DARNER_DATA_DIR", self.data)
            .env("DARNER_CACHE_DIR", self.cache)
            .env("DARNER_HOME", self.folder)
            .env("DARNER_DLSS_PATH", self.bin.join("dlss"))
            .env("DARNER_FSR_PATH", self.bin.join("fsr"))
            .env("VOID_STREAMLINE_PATH", self.bin.join("streamline"));
        Ok(())
    }
}

/// Tells the launcher's bar how far one of the steps is: at the first word, at the end, and once a second between.
struct Bar {
    step: usize,
    steps: usize,
    said: Cell<Option<Instant>>,
}

impl Bar {
    fn new(step: usize, steps: usize) -> Bar {
        Bar { step, steps, said: Cell::new(None) }
    }

    fn at(&self, done: u64, total: u64) {
        if total == 0 || done < total && self.said.get().is_some_and(|then| then.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.said.set(Some(Instant::now()));
        say(&format!("VOID_WARM step={} steps={} done={} total={total}", self.step, self.steps, done.min(total)));
    }
}

/// How many threads warm the shaders, as the game's program counts: 1 is all of the processor's but two.
fn threads(asked: Option<&str>) -> usize {
    asked.and_then(|n| n.trim().parse::<usize>().ok()).filter(|n| *n > 0).map_or(1, |n| n.max(2))
}

/// `play`: and starts the game then.
fn run(at: &Places, play: bool) -> Result<u8> {
    let program = at.folder.join(PROGRAM);
    if runs(&program) {
        bail!("the game is running already");
    }
    let bytes = std::fs::read(at.game).with_context(|| format!("reading {}", at.game.display()))?;
    let build = blake3::hash(&bytes).to_hex();
    drop(bytes);
    if build.as_str() != BUILD {
        bail!("this is another version of the game than the native engine is for (its BLAKE3 is {build})");
    }
    // (Before anything is made: all that is started from here on ends with this process.)
    let job = Job::new()?;
    let said = card::ask()?;
    if let Some(reach) = &said.reach {
        say(&format!("native         Resizable BAR: {reach}"));
    }
    let card = said.card?;
    say(&format!("native         {card}"));
    if let Some(why) = &said.copies {
        say(&format!("native         what the processor writes goes to the card by copies, which is slower. {why}."));
    }
    let written = parts::write(at.folder, parts::PARTS)?;
    if !written.is_empty() {
        say(&format!("native         wrote {} to {}", written.join(", "), at.folder.display()));
    }
    parts::write_one(at.folder, &parts::GIVEN)?;
    parts::runtime(at.folder, &at.bin.join("D3D12"))?;
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    let put = parts::cpp_runtime(at.folder, at.game.parent().context("the game's folder")?, &system)?;
    if !put.is_empty() {
        say(&format!("native         Windows lacks {}: the game's own go beside its program", put.join(", ")));
    }
    // (Its programs are made for one kind of card, and again when another is put in.)
    let made_for = format!("{build} {}", card::kind(&card));
    let named = |what: &str| at.log.with_file_name(format!("{}-{what}.log", at.log.file_stem().unwrap_or_default().to_string_lossy()));
    let pipelines = prepare::Job { program: program.clone(), threads: threads(std::env::var("VOID_NATIVE_THREADS").ok().as_deref()), log: Some(named("pipelines")), card, cache: at.cache.to_owned() };
    let packs = !making::missing(at.folder, &made_for, &making::STEPS).is_empty();
    // (Another pack is another reason to look at the pipelines.)
    let compiles = packs || !pipelines.is_done();
    let steps = usize::from(packs) + usize::from(compiles);
    if packs {
        say("native         the game's shaders are converted for this graphics card now; this is done once");
        let bar = Bar::new(1, steps);
        making::all(at.game, at.folder, &made_for, &making::STEPS, &|done, total| bar.at(done, total))?;
    }
    make_program(at, &program)?;
    // (`false`: the game looks itself whether something is missing, which takes it no time when nothing is.)
    let mut unfinished = false;
    if compiles {
        let bar = Bar::new(steps, steps);
        let why = match pipelines.no_room() {
            Some(why) => Some(why),
            None => match pipelines.compile(&|other| at.around(other), &|done, total| bar.at(done, total)) {
                Ok(true) => None,
                Ok(false) => Some("some could not be made; the next start looks again".into()),
                Err(why) => Some(format!("{why:#}")),
            },
        };
        if let Some(why) = why {
            say(&format!("native         not every shader was warmed before play: {why}"));
            unfinished = true;
        }
    }
    if !play {
        if unfinished {
            bail!("not every shader could be warmed");
        }
        say("native         every shader is ready");
        return Ok(0);
    }
    let mut game = Command::new(&program);
    at.around(&mut game)?;
    if unfinished {
        // (It would only try the same once more, in a window of its own.)
        game.env("DARNER_PC_RENDER_PREPARE", "0");
    }
    // (Not our pipes: the game may outlive the launcher.)
    game.env("DARNER_LOG_FILE", at.log).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let _ = std::fs::remove_file(at.log);
    let game = game.spawn().with_context(|| format!("starting {}", program.display()))?;
    say("VOID_NATIVE_STARTED");
    let mut tail = Tail::new(at.log);
    let ended = watch(game, &job, &program, &mut tail)?;
    if !ended.success() && !tail.begun {
        bail!("the game ended while starting: {}", tail.cannot.unwrap_or_else(|| ended.to_string()));
    }
    Ok(code(ended))
}

/// The game's exit code, as far as one byte goes: a crash is never taken for an end that went well, nor for [`CANNOT`].
fn code(ended: ExitStatus) -> u8 {
    match ended.code() {
        Some(0) => 0,
        _ => 1,
    }
}

/// Has `void-native-make.exe` write the game's program, which it does only if that is not there as it should be.
fn make_program(at: &Places, program: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let made = Command::new(at.folder.join(parts::MAKER))
        .arg("pc-program")
        .args([at.game, program])
        .arg(concat!("VOID ", env!("CARGO_PKG_VERSION")))
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .context("making the game's Windows program")?;
    if !made.status.success() {
        bail!("the game's Windows program was not made: {}", String::from_utf8_lossy(&made.stderr).trim());
    }
    Ok(())
}

/// Waits until the game has ended, and its next start with it: the menu's "restart" starts the program anew and ends the old one.
fn watch(mut game: std::process::Child, job: &Job, program: &Path, tail: &mut Tail) -> Result<ExitStatus> {
    let ended = loop {
        if let Some(ended) = game.try_wait()? {
            break ended;
        }
        tail.read();
        std::thread::sleep(Duration::from_millis(250));
    };
    tail.read();
    while job.busy() && runs(program) {
        tail.read();
        std::thread::sleep(Duration::from_millis(250));
    }
    tail.read();
    Ok(ended)
}

/// The game's log, line by line as it grows, for the launcher's.
struct Tail {
    path: PathBuf,
    at: u64,
    rest: Vec<u8>,
    begun: bool,
    cannot: Option<String>,
}

impl Tail {
    fn new(path: &Path) -> Tail {
        Tail { path: path.to_owned(), at: 0, rest: Vec::new(), begun: false, cannot: None }
    }

    fn read(&mut self) {
        let Ok(mut file) = std::fs::File::open(&self.path) else { return };
        // (A restart may begin the file anew.)
        if file.metadata().is_ok_and(|m| m.len() < self.at) {
            self.at = 0;
            self.rest.clear();
        }
        let mut new = Vec::new();
        if file.seek(SeekFrom::Start(self.at)).is_err() || file.read_to_end(&mut new).is_err() {
            return;
        }
        self.at += new.len() as u64;
        self.rest.extend(new);
        while let Some(end) = self.rest.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.rest.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end();
            self.begun |= line.contains(BEGINS);
            if let Some((_, why)) = line.split_once("the game cannot start: ") {
                self.cannot = Some(why.trim().to_owned());
            }
            say(line);
        }
    }
}

/// This process and all it starts: they end when this process does.
struct Job(HANDLE);

impl Job {
    fn new() -> Result<Job> {
        // SAFETY: plain creations; the structure is the one the call is told of, and as long as it says.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(std::io::Error::last_os_error()).context("a job for the game");
            }
            let job = Job(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32);
            if set == 0 || AssignProcessToJobObject(job.0, GetCurrentProcess()) == 0 {
                return Err(std::io::Error::last_os_error()).context("a job for the game");
            }
            Ok(job)
        }
    }

    /// Whether anybody but this process is left.
    fn busy(&self) -> bool {
        // SAFETY: a structure of the size the query writes.
        unsafe {
            let mut now: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let asked = QueryInformationJobObject(self.0, JobObjectBasicAccountingInformation, (&raw mut now).cast(), size_of_val(&now) as u32, std::ptr::null_mut());
            asked != 0 && now.ActiveProcesses > 1
        }
    }
}

impl Drop for Job {
    /// (Not closed: this process is in it, and would end here instead of with its exit code.)
    fn drop(&mut self) {}
}

/// Whether the program is running: Windows lets nobody write a file that is.
fn runs(program: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new().write(true).open(program).is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
}

/// Whole or not at all: under another name first, then in the place of what is there.
fn put(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut part = to.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, to)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

fn inflate(packed: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(packed.len() * 3);
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut out)?;
    Ok(out)
}

/// The bytes free for this user on the disk of a folder that is there.
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    // SAFETY: a path with its end, and a number to write to; the other two are not asked for.
    let known = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut bytes, std::ptr::null_mut(), std::ptr::null_mut()) };
    (known != 0).then_some(bytes)
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of a test's own, gone with it.
    pub(super) struct Scratch(pub(super) PathBuf);

    impl Scratch {
        pub(super) fn new(name: &str) -> Scratch {
            let at = std::env::temp_dir().join(format!("void-native-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            Scratch(at)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_program_runs_only_while_it_does() {
        let at = Scratch::new("runs");
        let program = at.0.join("wait.exe");
        assert!(!runs(&program));
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        std::fs::copy(system, &program).unwrap();
        assert!(!runs(&program));
        let mut child = Command::new(&program).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        assert!(runs(&program));
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn the_log_says_whether_the_game_began_and_why_it_could_not() {
        let at = Scratch::new("tail");
        let log = at.0.join("game.log");
        let mut tail = Tail::new(&log);
        tail.read();
        std::fs::write(&log, "INFO one\nERROR darner_pc::start: the game cannot st").unwrap();
        tail.read();
        assert!(tail.cannot.is_none() && !tail.begun);
        std::fs::write(&log, "INFO one\nERROR darner_pc::start: the game cannot start: there is no card\nINFO gone\n").unwrap();
        tail.read();
        assert_eq!(tail.cannot.as_deref(), Some("there is no card"));
        // Begun anew by a restart.
        std::fs::write(&log, format!("INFO {BEGINS}\n")).unwrap();
        tail.read();
        assert!(tail.begun);
    }

    #[test]
    fn one_worker_is_not_taken_for_all_of_them() {
        assert_eq!([None, Some("auto"), Some("0"), Some("1"), Some("8")].map(threads), [1, 1, 1, 2, 8]);
    }

    #[test]
    fn the_exit_code_is_nought_only_for_an_end_that_went_well() {
        let ends = |with: &str| code(Command::new("cmd").args(["/c", "exit", with]).status().unwrap());
        assert_eq!([ends("0"), ends("1"), ends("3"), ends("-1073741819")], [0, 1, 1, 1]);
    }
}
