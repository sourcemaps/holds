//! The one place that starts a program for Rust's part: cargo and the compiler, and what belongs to watching them. What they read and run comes from the
//! project, so they get watched: a source file can be a pipe that nobody writes into, a macro can double itself until the memory is full, and `include_bytes!("/dev/zero")` never
//! ends. An ordinary build would hang there as well, but nobody has asked for a build.

use std::collections::{BTreeMap, HashSet};
use std::ffi::{OsStr, OsString};
#[cfg(target_os = "linux")]
use std::ffi::{c_int, c_ulong};
use std::io::{Error, ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, Once, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// What one of them may have.
struct Limits {
    /// Bytes for each one that it starts, or a third of the machine if that's more.
    memory: u64,
    /// For all of them that run at the same time: three quarters of the machine.
    together: u64,
    /// Hundredths of a second that all processors together may work for it.
    work: u64,
    /// What it may print. All of that stays in memory.
    print: u64,
    /// What it may write, however little it reads. `[1; 1 << 32]` is a text of many gigabytes for LLVM.
    text: u64,
    /// How often it may be seen doing nothing before somebody says that nothing comes any more.
    waits: u32,
    /// How often somebody looks at all. One that does a little every now and then would go on for ever.
    looks: u32,
}

/// An hour of work, two minutes of waiting, six hours in all.
const USUAL: Limits = Limits { memory: 10 << 30, together: u64::MAX, work: 360_000, print: 1 << 30, text: 2 << 30, waits: 1200, looks: 216_000 };
/// A large project needs more than a small one. For each byte of source, the compiler writes 20 to 35 bytes for large libraries, and 350 for `holds` itself.
const FOR_EACH_BYTE: u64 = 2_000;
/// From here on, somebody looks at how much room is left on the disk.
const MUCH: u64 = 100 << 20;
const STEP: Duration = Duration::from_millis(100);
/// So many steps one of them may want to open a pipe that nobody writes into.
const MOST_AT_PIPE: u32 = 20;
/// So many steps somebody still listens when the program is over, and something that it has started holds on to what it prints into.
const MOST_LEFT: u32 = 10;

/// Cargo, the compiler, or a program of the system. It's never one that lies in the project, however somebody has set their PATH. Cargo and the compiler
/// in there may be rustup's, and those would first get whatever the project's `rust-toolchain.toml` asks for, such as the sources of the library, and bring
/// the whole toolchain up to date for it. Asking changes nothing on this machine.
pub fn tool(program: impl AsRef<OsStr>, folder: &Path) -> Command {
    let mut command = Command::new(program);
    // If a compiler with something unlocked crashes, it would write about that into the folder where it runs
    command.current_dir(folder).envs([("RUSTUP_AUTO_INSTALL", "0"), ("RUSTC_ICE", "0")]).stdin(Stdio::null());
    if let Some(path) = std::env::var_os("PATH").as_deref().and_then(fixed) {
        command.env("PATH", path);
    }
    command
}

/// The PATH without what depends on the folder that somebody is in. With `.` in there, a project could have a `cargo` of its own. Nothing: it has none of that.
fn fixed(path: &OsStr) -> Option<OsString> {
    let (fixed, others): (Vec<_>, Vec<_>) = std::env::split_paths(path).partition(|one| one.is_absolute());
    std::env::join_paths(fixed).ok().filter(|_| !others.is_empty())
}

/// What gets watched.
pub struct Watched<'a> {
    limits: Limits,
    /// What it writes: files, or folders with everything in them.
    to: &'a [&'a Path],
    /// How many bytes of source it has read by now, if it says that.
    reads: &'a dyn Fn() -> u64,
    /// All the work that was done when it began to wait.
    work: u64,
    waits: u32,
    at_pipe: u32,
    looks: u32,
    /// See `until`.
    is_over: Option<&'a AtomicBool>,
}

impl Default for Watched<'_> {
    fn default() -> Self {
        let limits = Limits { memory: USUAL.memory.max(of_machine() / 3), together: of_machine() / 4 * 3, ..USUAL };
        Watched { limits, to: &[], reads: &|| 0, work: 0, waits: 0, at_pipe: 0, looks: 0, is_over: None }
    }
}

/// In `VmRSS:    1234 kB`
fn kilobytes(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|one| one.strip_prefix(name)?.trim_start_matches(':').trim().split(' ').next()?.parse().ok())
}

/// How much there is in these. A file with two names counts once: the compiler gives some of its files another one, to have them the next time.
pub fn size_of(all: &[&Path]) -> u64 {
    let (mut size, mut todo, mut seen) = (0, all.iter().map(|one| one.to_path_buf()).collect::<Vec<_>>(), HashSet::new());
    while let Some(one) = todo.pop() {
        let Ok(about) = one.symlink_metadata() else { continue };
        if about.is_dir() {
            todo.extend(std::fs::read_dir(one).into_iter().flatten().flatten().map(|one| one.path()));
        } else if about.nlink() < 2 || seen.insert((about.dev(), about.ino())) {
            size += about.len();
        }
    }
    size
}

/// How much room is left there. Nothing if this system doesn't say it.
fn room_at(path: &Path) -> Option<u64> {
    let path = std::path::absolute(path).ok()?;
    let out = tool("df", Path::new("/")).arg("-Pk").arg(path.ancestors().find(|one| one.exists())?).stderr(Stdio::null()).output().ok()?;
    // `/dev/md3 920M 718M 155M 83% /`, with plain numbers. The names of the disk and of the place can have anything in them
    let text = String::from_utf8_lossy(&out.stdout);
    let parts: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let at = parts.iter().position(|one| one.strip_suffix('%').is_some_and(|one| one.parse::<u32>().is_ok()))?;
    parts[..at].last()?.parse::<u64>().ok().map(|one| one << 10)
}

/// What all of them that run now have for themselves, by the first one's id.
static MEMORY: Mutex<BTreeMap<u32, u64>> = Mutex::new(BTreeMap::new());

/// It's in that list for as long as this is there.
struct Listed(u32);

impl Drop for Listed {
    fn drop(&mut self) {
        MEMORY.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.0);
    }
}

/// If somebody kills the first process of `holds`, `below.rs` ends whatever hangs below the other one, which is this one. But a program whose own parent is over hangs
/// below the first one by then, as with many that a build script starts, and nobody would find it any more. From now on those belong to this one.
fn adopt() {
    static ONCE: Once = Once::new();
    #[cfg(target_os = "linux")]
    ONCE.call_once(|| {
        unsafe extern "C" {
            fn prctl(what: c_int, value: c_ulong) -> c_int;
        }
        unsafe { prctl(36, 1) };
    });
}

/// How much memory this machine has, or a container allows.
fn of_machine() -> u64 {
    static ALL: OnceLock<u64> = OnceLock::new();
    *ALL.get_or_init(|| {
        let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        // `0::/user.slice/run-1.scope`: each of these folders may have a limit
        let group = read("/proc/self/cgroup").lines().find_map(|one| one.strip_prefix("0::")).unwrap_or("").to_string();
        let limits = Path::new(&group).ancestors().filter_map(|one| read(&format!("/sys/fs/cgroup{}/memory.max", one.display())).trim().parse().ok());
        limits.chain(kilobytes(&read("/proc/meminfo"), "MemTotal").map(|one| one << 10)).min().unwrap_or(u64::MAX)
    })
}

/// Do all of them together have more than that, and this one more than its part of it?
fn too_full(id: u32, own: u64, most: u64) -> bool {
    let mut all = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    all.insert(id, own);
    all.values().sum::<u64>() > most && own > most / all.len() as u64
}

/// Does it want to open a pipe that nobody else has open?
fn is_at_pipe(id: u32) -> bool {
    let threads = std::fs::read_dir(format!("/proc/{id}/task")).into_iter().flatten().flatten();
    threads.filter_map(|one| std::fs::read_to_string(one.path().join("wchan")).ok()).any(|one| one == "wait_for_partner")
}

/// All that this one has started, and they themselves, and so on.
fn with_others(id: u32) -> Vec<u32> {
    let (mut all, mut at) = (vec![id], 0);
    while let Some(id) = all.get(at) {
        let threads = std::fs::read_dir(format!("/proc/{id}/task")).into_iter().flatten().flatten();
        let below: Vec<u32> = threads.filter_map(|one| std::fs::read_to_string(one.path().join("children")).ok()).flat_map(|one| one.split(' ').filter_map(|one| one.trim().parse().ok()).collect::<Vec<_>>()).collect();
        all.extend(below);
        at += 1;
    }
    all
}

impl<'a> Watched<'a> {
    /// It waits for the compilers that it has started, and maybe for another cargo.
    pub fn of_cargo() -> Self {
        let usual = Self::default();
        Watched { limits: Limits { waits: 5 * USUAL.waits, ..usual.limits }, ..usual }
    }

    /// It writes only there. `reads`: how many bytes of source it has read by now.
    pub fn writing(to: &'a [&'a Path], reads: &'a dyn Fn() -> u64) -> Self {
        Watched { to, reads, ..Self::default() }
    }

    /// It also ends as soon as somebody says there that nobody needs it any more.
    pub fn until(self, is_over: &'a AtomicBool) -> Self {
        Watched { is_over: Some(is_over), ..self }
    }

    /// Nothing, too, if this system can't say it.
    fn strange(&mut self, all: &[u32]) -> Option<String> {
        let read = |what: &str| std::fs::read_to_string(format!("/proc/{what}")).unwrap_or_default();
        let (mut work, mut memory, mut is_running) = (0, 0, false);
        for id in all {
            let about = read(&format!("{id}/status"));
            let own = kilobytes(&about, "RssAnon").or_else(|| kilobytes(&about, "VmRSS")).unwrap_or(0) << 10;
            if own > self.limits.memory {
                return Some(format!("it was stopped, because it wanted more than {} GB of memory", self.limits.memory >> 30));
            }
            memory += own;
            // Its name can have anything in it, also a `)`
            let stat = read(&format!("{id}/stat"));
            let parts: Vec<&str> = stat.rsplit_once(')').map_or("", |one| one.1).split_whitespace().collect();
            let number = |at: usize| parts.get(at).and_then(|one| one.parse::<u64>().ok()).unwrap_or(0);
            let own = number(11) + number(12);
            if own > self.limits.work {
                return Some("it was stopped, because it came to no end".into());
            }
            // All others wait, or somebody has stopped them, or they're over and nobody has asked how that was
            is_running |= parts.first().is_none_or(|one| *one == "R");
            // With those that it has waited for
            work += own + number(13) + number(14);
        }
        if all.first().is_some_and(|one| too_full(*one, memory, self.limits.together)) {
            return Some("it was stopped, because it wanted more memory than there is".into());
        }
        // Whoever looks again and again whether something is there does a little, too: a thousandth of the time is nothing. But one that can't run because of
        // others doesn't wait
        if work > self.work + u64::from(self.waits / 100) {
            (self.work, self.waits) = (work, 0);
        } else {
            self.waits = if is_running { self.waits.saturating_sub(20) } else { self.waits + 1 };
        }
        self.at_pipe = if !is_running && all.iter().any(|one| is_at_pipe(*one)) { self.at_pipe + 1 } else { 0 };
        if self.at_pipe > MOST_AT_PIPE {
            return Some("it was stopped, because one of the files is a pipe, and nobody writes into it".into());
        }
        if self.waits > self.limits.waits {
            return Some("it was stopped, because it only waited".into());
        }
        self.looks += 1;
        if self.looks > self.limits.looks {
            return Some("it was stopped, because it came to no end".into());
        }
        if self.looks.is_multiple_of(10) { self.too_much() } else { None }
    }

    /// Nobody can read any amount of text, and no project may fill the disk, however large it says that it is.
    fn too_much(&self) -> Option<String> {
        let written = size_of(self.to);
        let giga = |one: u64| one as f64 / (1u64 << 30) as f64;
        if written > self.limits.text {
            let most = self.limits.text + (self.reads)().saturating_mul(FOR_EACH_BYTE);
            if written > most {
                return Some(format!("it was stopped, because it wrote more than {:.0} GB, and that's too much for a source of this size", giga(most)));
            }
        }
        // Others write at the same time. If each of them stops here, there's always something left
        let left = self.to.first().filter(|_| written > MUCH).and_then(|one| room_at(one))?;
        (written > left).then(|| format!("it was stopped, because it wrote {:.1} GB, and there's only room for {:.1} GB more on the disk", giga(written), giga(left)))
    }

    /// As `Command::output`. But it's over when the program is: what that one has started may go on for ever, and hold on to what both print into.
    pub fn output(mut self, command: &mut Command) -> std::io::Result<Output> {
        adopt();
        let _timed = crate::times::Timed::program(command);
        let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let _listed = Listed(child.id());
        // Nobody sends anything, but both are gone as soon as there's nothing more to read
        let (begun, done) = channel::<()>();
        let (out, err) = (listen(child.stdout.take(), self.limits.print, begun.clone()), listen(child.stderr.take(), self.limits.print, begun));
        let (mut is_read, mut pause, mut looked, mut left) = (false, Duration::from_micros(100), Instant::now(), 0);
        let status = loop {
            if is_read {
                std::thread::sleep(pause);
                pause = STEP.min(pause * 2);
            } else {
                is_read = done.recv_timeout(STEP) == Err(RecvTimeoutError::Disconnected);
            }
            if let Some(status) = child.try_wait()? {
                left += 1;
                if is_read || left > MOST_LEFT {
                    break status;
                }
            } else if looked.elapsed() >= STEP {
                looked = Instant::now();
                let all = with_others(child.id());
                let is_over = self.is_over.is_some_and(|one| one.load(Ordering::Relaxed)).then(|| "it was stopped, because nobody needs it any more".into());
                if let Some(why) = is_over.or_else(|| self.strange(&all)) {
                    stop(&mut child);
                    return Err(Error::other(why));
                }
            }
        };
        // Nobody writes that much in no time
        if self.looks > 5 && let Some(why) = self.too_much() {
            return Err(Error::other(why));
        }
        let all_of = |text: Arc<Mutex<Vec<u8>>>| std::mem::take(&mut *text.lock().unwrap_or_else(PoisonError::into_inner));
        Ok(Output { status, stdout: all_of(out), stderr: all_of(err) })
    }
}

/// Ends it, with everything that it has started.
fn stop(child: &mut Child) {
    let send = |what: &str, all: &[u32]| _ = tool("kill", Path::new("/")).args(["-s", what, "--"]).args(all.iter().map(u32::to_string)).stderr(Stdio::null()).status();
    let mut all = vec![];
    for _ in 0..10 {
        let now = with_others(child.id());
        if now == all {
            break;
        }
        // What stands still starts nothing new
        send("STOP", &now);
        all = now;
    }
    send("KILL", &all);
    let _ = child.kill();
    // One that waits for a disk doesn't hear that, and then nobody waits for it in turn
    for _ in 0..50 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(STEP / 5);
    }
}

/// What's printed there, as far as it has come. `begun`: gone when that's all.
fn listen(from: Option<impl Read + Send + 'static>, most: u64, begun: Sender<()>) -> Arc<Mutex<Vec<u8>>> {
    let text = Arc::new(Mutex::new(vec![]));
    let own = text.clone();
    // Another program may keep this open for as long as it likes
    crate::threads::let_run(move || {
        let (_begun, mut part) = (begun, vec![0; 1 << 16]);
        let Some(mut from) = from.map(|one| one.take(most)) else { return };
        loop {
            match from.read(&mut part) {
                Ok(0) => break,
                Ok(many) => own.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(&part[..many]),
                Err(why) if why.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    });
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(text: &str) -> Command {
        let mut command = tool("sh", Path::new("/"));
        command.args(["-c", text]);
        command
    }

    /// Gone at the end, whatever comes out.
    struct Started(Child);

    impl Started {
        fn new(text: &str) -> Self {
            Started(sh(text).spawn().unwrap())
        }

        /// Waits until there are so many of them, one is in this state, and the others don't run any more. Gives them.
        fn all_in(&self, state: &str, count: usize) -> Vec<u32> {
            for _ in 0..400 {
                let all = with_others(self.0.id());
                let is_in = |state: &str| all.iter().any(|id| std::fs::read_to_string(format!("/proc/{id}/stat")).is_ok_and(|one| one.rsplit_once(") ").is_some_and(|one| one.1.starts_with(state))));
                if all.len() == count && is_in(state) && (state == "R" || !is_in("R")) {
                    return all;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("it's never in {state}");
        }
    }

    impl Drop for Started {
        fn drop(&mut self) {
            // Once it's over, somebody else may get its number
            if matches!(self.0.try_wait(), Ok(None)) {
                stop(&mut self.0);
            }
        }
    }

    #[test]
    fn nothing_is_left_of_what_gets_stopped() {
        let marks = std::env::temp_dir().join(format!("holds-marks-{}", std::process::id()));
        std::fs::write(&marks, "").unwrap();
        // While somebody looks for what they have started, they start more, and each of those leaves a mark a little later
        let many = format!("(at=0; while [ $at -lt 20000 ]; do (sleep 0.3; echo >> {}) & at=$((at + 1)); done)", marks.display());
        let mut busy = Started::new(&format!("{many} & {many} & wait"));
        let size = || std::fs::metadata(&marks).unwrap().len();
        while size() == 0 {
            std::thread::sleep(STEP);
        }
        stop(&mut busy.0);
        std::thread::sleep(STEP);
        let before = size();
        std::thread::sleep(10 * STEP);
        assert_eq!(size(), before);
        std::fs::remove_file(marks).unwrap();
    }

    #[test]
    fn what_only_waits_gets_stopped() {
        // It sleeps, and so does what it has started. Or somebody has stopped it, or a part of it is over and nobody has asked for that
        for (text, state, count) in [("sleep 100; true", "S", 2), ("sleep 100 & kill -STOP $$", "T", 2), ("true & exec sleep 100", "Z", 2)] {
            let mut started = Started::new(text);
            let all = started.all_in(state, count);
            let mut one = Watched { waits: USUAL.waits - 1, work: 1000, at_pipe: MOST_AT_PIPE, ..Watched::default() };
            assert_eq!(one.strange(&all), None, "{text}");
            assert!(one.strange(&all).is_some_and(|why| why.contains("only waited")), "{text}");
            assert_eq!(Watched { waits: USUAL.waits, work: 1000, ..Watched::of_cargo() }.strange(&all), None, "{text}");
            stop(&mut started.0);
            assert!(started.0.try_wait().unwrap().is_some(), "{text}");
        }
        // This one has worked for a while. If it does a little every now and then, it still waits
        let started = Started::new("at=0; while [ $at -lt 400000 ]; do at=$((at + 1)); done; kill -STOP $$");
        let all = started.all_in("T", 1);
        let mut first = Watched::default();
        assert!(first.strange(&all).is_none() && first.work > 13);
        let after = |more: u64| Watched { waits: USUAL.waits, work: first.work - more, ..Watched::default() }.strange(&all);
        assert!(after(12).is_some() && after(13).is_none());
    }

    #[test]
    fn nobody_waits_long_at_a_pipe() {
        let folder = std::env::temp_dir().join(format!("holds-pipe-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(Command::new("mkfifo").arg(folder.join("pipe")).status().unwrap().success());
        let begun = Instant::now();
        let why = Watched::default().output(tool("sh", &folder).args(["-c", "cat pipe; true"]));
        assert!(why.is_err_and(|why| why.to_string().contains("is a pipe")) && begun.elapsed() < Duration::from_secs(60));
        // Somebody writes, if only after a while
        let done = Watched::default().output(tool("sh", &folder).args(["-c", "(sleep 0.5; echo one > pipe) & cat pipe"])).unwrap();
        assert_eq!(done.stdout, b"one\n");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_takes_too_much_gets_stopped() {
        let id = std::process::id();
        let with = |limits: Limits| Watched { limits, ..Watched::default() };
        let started = Started::new("while :; do :; done");
        let all = started.all_in("R", 1);
        std::thread::sleep(Duration::from_millis(500));
        // It may not get to run just now
        assert_eq!(Watched { waits: USUAL.waits, work: 1000, ..Watched::default() }.strange(&all), None);
        assert!(with(Limits { work: 1, ..USUAL }).strange(&all).is_some_and(|why| why.contains("no end")));
        assert!(Watched { looks: USUAL.looks, ..Watched::default() }.strange(&all).is_some_and(|why| why.contains("no end")));
        let why = with(Limits { work: 1, ..USUAL }).output(&mut sh("while :; do :; done"));
        assert!(why.is_err_and(|why| why.to_string().contains("no end")));
        assert!(with(Limits { memory: 1 << 10, ..USUAL }).strange(&[id]).is_some_and(|why| why.contains("of memory")));
        // Two that are only on the list: the small one isn't the reason
        let _listed = [Listed(0), Listed(1)];
        assert!(!too_full(0, 1 << 20, 1 << 40) && too_full(1, 1 << 60, 1 << 40) && !too_full(0, 1 << 20, 1 << 40));
        assert!(with(Limits { together: 1 << 10, ..USUAL }).strange(&[id]).is_some_and(|why| why.contains("more memory than there is")));
        // A file with nothing in it can be as long as it likes
        let folder = std::env::temp_dir().join(format!("holds-watch-{id}"));
        std::fs::create_dir_all(folder.join("in")).unwrap();
        std::fs::File::create(folder.join("in/one")).unwrap().set_len(USUAL.text + 1).unwrap();
        let writing = |to: &[&Path], reads: u64| Watched { looks: 9, ..Watched::writing(to, &|| reads) }.strange(&[]);
        assert!(writing(&[&folder], 0).is_some_and(|why| why.contains("wrote more than 2 GB")));
        // Both names of the same file, and then another one
        std::fs::hard_link(folder.join("in/one"), folder.join("two")).unwrap();
        assert_eq!(size_of(&[&folder.join("in"), &folder.join("two"), &folder.join("none")]), USUAL.text + 1);
        std::fs::write(folder.join("three"), "three").unwrap();
        assert_eq!(size_of(&[&folder]), USUAL.text + 6);
        // A large source may become a large text, but nobody gets more than there's left
        assert_eq!(writing(&[&folder], 1), None);
        std::fs::File::create(folder.join("four")).unwrap().set_len(1 << 42).unwrap();
        assert!(writing(&[&folder], 1).is_some_and(|why| why.contains("too much for a source of this size")));
        assert!(writing(&[&folder], 1 << 40).is_some_and(|why| why.contains("only room for")));
        assert_eq!(writing(&[], u64::MAX), None);
        assert!(room_at(&folder.join("none/at/all")).is_some_and(|one| one > 0));
        // It can be over right after that, and before somebody looks again
        let why = Watched::writing(&[&folder.join("five")], &|| 0).output(tool("sh", &folder).args(["-c", "sleep 2; truncate -s 3G five"]));
        assert!(why.is_err_and(|why| why.to_string().contains("wrote more than 2 GB")));
        // What it prints stays in memory, so nobody listens for ever
        let done = with(Limits { print: 3, ..USUAL }).output(&mut sh("echo one")).unwrap();
        assert_eq!((done.status.code(), &*done.stdout), (Some(0), &b"one"[..]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_program_is_over_when_it_ends() {
        let done = Watched::default().output(&mut sh("echo one; echo two >&2; exit 3")).unwrap();
        assert_eq!((done.status.code(), &*done.stdout, &*done.stderr), (Some(3), &b"one\n"[..], &b"two\n"[..]));
        // Something else still holds on to what it prints into
        let begun = Instant::now();
        let done = Watched::default().output(&mut sh("sleep 97 & echo $!")).unwrap();
        assert!(done.status.success() && begun.elapsed() < Duration::from_secs(60));
        Command::new("kill").arg(String::from_utf8_lossy(&done.stdout).trim()).status().unwrap();
        // It has let go of that itself, and it isn't over
        let done = Watched::default().output(&mut sh("exec >&- 2>&-; sleep 0.3; exit 4")).unwrap();
        assert_eq!(done.status.code(), Some(4));
        let begun = Instant::now();
        let why = Watched { limits: Limits { waits: 3, ..USUAL }, ..Watched::default() }.output(&mut sh("exec >&- 2>&-; exec sleep 97"));
        assert!(why.is_err_and(|why| why.to_string().contains("only waited")) && begun.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn programs_lie_in_folders_that_stay_the_same() {
        let of = |path: &str| fixed(OsStr::new(path)).map(|one| one.into_string().unwrap());
        assert_eq!(of("/usr/bin:/bin"), None);
        assert_eq!(of(".:/usr/bin:tools:/bin:"), Some("/usr/bin:/bin".into()));
    }
}
