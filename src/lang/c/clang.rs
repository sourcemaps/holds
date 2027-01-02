//! Finds `clang`, and runs it so that it always comes back. What it reads belongs to somebody else: a header can be a pipe that nobody ever writes into, and
//! a few lines with `#define` can become more text than any machine has room for.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Before version 15, clang wrote addresses with the type of what lies there, and nobody here reads that.
const OLDEST: u32 = 15;
/// All tests run with this one and with those before it. A later one may say something in a new way, and nobody would know what gets lost.
const NEWEST: u32 = 23;
/// Since then, it says where somebody asks for a NaN or for infinity though the project has promised that there are none.
pub const SAYS_NAN: u32 = 18;
/// What later ones do in another way, unless they're asked to do it like those before. And since which version they can be asked.
const LATER: [(u32, &[&str]); 4] = [
    (SAYS_NAN, &["-Werror=unknown-warning-option", "-Wnan-infinity-disabled"]),
    // For them, `int *` and `float *` are different kinds of things, with names of their own
    (19, &["-fno-pointer-tbaa"]),
    // Two more numbers at each place
    (21, &["-gno-key-instructions"]),
    // What stands in the brackets of a macro would have its own place, and then nobody here could tell what the macro does with it
    (22, &["-Xclang", "-debug-info-macro-expansion-loc"]),
];

/// So many seconds of its own may it work on one file. Ordinary ones take less than one, and the biggest ones about half a minute.
const MOST_WORK: u64 = 300;
/// So long may it wait for something without doing anything.
const MOST_WAIT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 15 });
/// If nobody can say what it does, as on macOS: so long in all.
const MOST_TIME: Duration = Duration::from_secs(900);
/// Nobody reads more than that. A header of zeros, a few gigabytes long, makes a warning of each.
const MOST_SAID: u64 = 16 << 20;

/// The first `clang` in the folders of `PATH`. One that doesn't begin with `/` is another folder each time, and maybe the project's own.
fn program() -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let is_one = |one: &PathBuf| std::fs::metadata(one).is_ok_and(|one| one.is_file() && one.permissions().mode() & 0o111 != 0);
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|one| one.is_absolute()).map(|one| one.join("clang")).find(is_one)
}

/// The compiler that gets used.
#[derive(Clone)]
pub struct Clang {
    program: PathBuf,
    /// Of LLVM. Apple counts in its own way.
    pub version: u32,
    /// What it says about itself.
    pub name: String,
}

/// Is there a clang that can be used? Otherwise, what's needed.
pub fn find() -> Result<Clang, String> {
    static FOUND: Mutex<Option<Clang>> = Mutex::new(None);
    let mut found = FOUND.lock().unwrap_or_else(|one| one.into_inner());
    if let Some(one) = &*found {
        return Ok(one.clone());
    }
    let Some(program) = program() else { return Err(needs("there's no `clang` in any folder of `PATH`")) };
    let run = |words: &[&str]| Command::new(&program).args(words).current_dir("/").stdin(Stdio::null()).output();
    let ran = run(&["--version"]).map_err(|why| needs(&format!("`clang` can't be started: {why}")))?;
    let (said, wrong) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    let name = said.lines().next().unwrap_or("").trim();
    let version = match usable(name) {
        _ if !ran.status.success() => return Err(needs(&format!("`clang --version` breaks down: `{name}`, `{}`", wrong.lines().next().unwrap_or("")))),
        // Then what it knows says how new it is
        Ok(_) if name.starts_with("Apple ") => {
            let knows = |words: &[&str]| run(&[words, &["-x", "c", "-fsyntax-only", "/dev/null"]].concat()).is_ok_and(|one| one.status.success());
            LATER.iter().rev().find(|one| knows(one.1)).map_or(LATER[0].0 - 1, |one| one.0)
        }
        one => one?,
    };
    Ok(found.insert(Clang { version, name: name.into(), program }).clone())
}

/// `why`: what's wrong with what's there.
fn needs(why: &str) -> String {
    format!("clang {OLDEST} or newer is needed for C, up to {NEWEST}, and {why}. On Debian and Ubuntu, `apt install clang-19` and then `PATH=/usr/lib/llvm-19/bin:$PATH` give you one, on Fedora `dnf install clang`, and on macOS `xcode-select --install`")
}

/// `Debian clang version 14.0.6`: which one is this, if it can be used?
fn usable(said: &str) -> Result<u32, String> {
    match said.split_once("version ").and_then(|one| one.1.split(|one: char| !one.is_ascii_digit()).next()?.parse().ok()) {
        Some(one @ OLDEST..=NEWEST) => Ok(one),
        Some(one) if one < OLDEST => Err(needs(&format!("this one is too old: `{said}`"))),
        Some(_) => Err(needs(&format!("this one is so new that nobody has tried it yet: `{said}`"))),
        None => Err(needs(&format!("`clang --version` doesn't say which one this is: `{said}`"))),
    }
}

/// Runs it in this folder, which has to be one of ours that goes away again: if it breaks down, it may leave something there. Did it go well, and what has it said?
/// An error: it couldn't be started, or it had to be stopped.
pub fn run(folder: &Path, words: impl FnOnce(&mut Command)) -> Result<(bool, String), String> {
    let clang = find()?;
    let mut command = Command::new(clang.program);
    command.current_dir(folder).env("TMPDIR", folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    command.args(LATER.iter().filter(|one| one.0 <= clang.version).flat_map(|one| one.1));
    words(&mut command);
    let mut child = command.spawn().map_err(|why| format!("clang: {why}"))?;
    let (pid, mut said) = (child.id(), vec![]);
    let from = child.stderr.take();
    let stopped = std::thread::scope(|scope| {
        let (done, is_done) = channel();
        let watch = scope.spawn(move || watch(pid, &is_done));
        // It ends when nobody can write there any more, so that's when it's done. Nobody has asked for its end yet, so its number is still its own
        let _ = from.map(|one| one.take(MOST_SAID).read_to_end(&mut said));
        let says_too_much = said.len() as u64 == MOST_SAID;
        if says_too_much {
            all_of(pid).into_iter().for_each(end);
        }
        drop::<std::sync::mpsc::Sender<()>>(done);
        watch.join().ok().flatten().or(says_too_much.then(|| "clang has more to say about this than anybody reads, so it was stopped".into()))
    });
    let end = child.wait();
    match stopped {
        Some(why) => Err(why),
        None => end.map(|one| (one.success(), String::from_utf8_lossy(&said).into_owned())).map_err(|why| format!("clang: {why}")),
    }
}

/// Everything that runs now: all of them together may only take so much.
static RUNNING: Mutex<Vec<u32>> = Mutex::new(vec![]);

/// Stops it if it has to be, and says why.
fn watch(pid: u32, is_done: &Receiver<()>) -> Option<String> {
    let running = || RUNNING.lock().unwrap_or_else(|one| one.into_inner());
    running().push(pid);
    let (begun, mut worked, mut since) = (Instant::now(), 0, Instant::now());
    let why = loop {
        if is_done.recv_timeout(Duration::from_millis(100)) != Err(RecvTimeoutError::Timeout) {
            break None;
        }
        let Some(now) = State::of(pid) else {
            if begun.elapsed() > MOST_TIME { break Some(format!("clang took more than {} minutes for this, so it was stopped", MOST_TIME.as_secs() / 60)) } else { continue }
        };
        if now.work != worked || !now.is_waiting {
            (worked, since) = (now.work, Instant::now());
        }
        if now.work > MOST_WORK * 100 {
            break Some(format!("clang took more than {} minutes for this, so it was stopped", MOST_WORK / 60));
        }
        if since.elapsed() > MOST_WAIT {
            break Some("clang waits for something that never comes, so it was stopped: one of the files that this one takes in may be a pipe or a device".into());
        }
        let most = crate::alone::most_memory();
        let others = running().clone();
        // The one that takes the most of it is to blame
        if now.room > most / 16 && others.iter().filter(|one| **one != pid).filter_map(|one| State::of(*one)).try_fold(now.room, |all, one| (one.room <= now.room).then_some(all + one.room)).is_some_and(|all| all > most) {
            break Some(format!("clang took more than {:.1} GB of memory for this, so it was stopped", now.room as f64 / (1u64 << 30) as f64));
        }
    };
    running().retain(|one| *one != pid);
    if why.is_some() {
        all_of(pid).into_iter().for_each(end);
    }
    why
}

/// What a process does, together with those that it has started: `clang` may be a script, or `ccache`.
struct State {
    /// In hundredths of a second.
    work: u64,
    is_waiting: bool,
    /// Its real memory, in bytes.
    room: usize,
}

impl State {
    fn of(pid: u32) -> Option<State> {
        let mut found: Option<State> = None;
        for one in all_of(pid) {
            let Ok(text) = std::fs::read_to_string(format!("/proc/{one}/stat")) else { continue };
            // Its name comes before that, and can have anything in it
            let all: Vec<&str> = text.rsplit(')').next().unwrap_or_default().split_whitespace().collect();
            let number = |at: usize| all.get(at).and_then(|one| one.parse::<u64>().ok()).unwrap_or(0);
            let all = found.get_or_insert(State { work: 0, is_waiting: true, room: 0 });
            all.work += number(11) + number(12);
            all.is_waiting &= text.rsplit(')').next().is_some_and(|one| one.trim_start().starts_with('S'));
            all.room += number(21) as usize * 4096;
        }
        found
    }
}

/// It and all that come from it.
fn all_of(pid: u32) -> Vec<u32> {
    let (mut found, mut at) = (vec![pid], 0);
    while let Some(one) = found.get(at).copied().filter(|_| at < 100) {
        let below = std::fs::read_to_string(format!("/proc/{one}/task/{one}/children")).unwrap_or_default();
        found.extend(below.split_whitespace().filter_map(|one| one.parse::<u32>().ok()));
        at += 1;
    }
    found
}

fn end(pid: u32) {
    unsafe extern "C" {
        fn kill(pid: std::ffi::c_int, signal: std::ffi::c_int) -> std::ffi::c_int;
    }
    // 9 ends it, whatever it's doing
    unsafe { kill(pid as i32, 9) };
}

#[test]
fn which_clang() {
    let all = [("clang version 23.1.8 (https://github.com/llvm/llvm-project 8bd1f7f)", 23), ("Ubuntu clang version 18.1.3 (1ubuntu1)", 18), ("Apple clang version 17.0.0 (clang-1700.0.13.3)", 17), ("clang version 20.0.0git", 20)];
    for (said, right) in all {
        assert_eq!(usable(said), Ok(right));
    }
    let new = format!("clang version {}.0.0git", NEWEST + 1);
    for (said, why) in [("Debian clang version 14.0.6", "too old"), (&new, "so new"), ("clang version 240.1.0", "so new"), ("clang", "doesn't say"), ("", "doesn't say")] {
        assert!(usable(said).is_err_and(|one| one.contains(why) && one.contains("clang 15 or newer is needed for C, up to 23")), "{said}");
    }
    assert!(find().unwrap().program.is_absolute());
}
