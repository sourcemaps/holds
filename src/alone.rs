//! The one guard for whatever never ends, breaks down, or eats the memory, in every language and every part. A second process does the work, and says in shared memory what each of its
//! threads is busy with. One thread in it (`watch`) looks at all the others, whether they've said something or not. If one of them gets no further, or if the process breaks down or is full,
//! the process ends, and the first one begins a new one, which leaves out what was to blame and says so. That works wherever the fault is, and nobody has to be able to stop in the middle.
//!
//! **What "gets no further" means.** Nobody can tell what takes an hour from what never ends. So there's a limit for each kind of thing, far above what any of them has ever needed
//! (`most_time` has the measured numbers), and it counts the time that a thread has really worked, not the clock: on a busy machine nothing ends sooner. Nearly everything stops much
//! earlier by itself, at the same point on every machine, since `core::work` and the limits beside it count what they do. The guard is for what they miss.
//!
//! **What the others have to do:** nothing, so that everything ends. But only if somebody says what it's about, that one can be left out alone: `on` for a file, `follows` for a function in
//! the search, `busy` for a proof. Without that, it's the whole project. Threads that help with it say so with `along`.

#[cfg(target_os = "linux")]
use crate::below;
use crate::core::check::BROKE_DOWN;
use crate::core::work::{TOO_MUCH, caught};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// So many threads can say what they're busy with at the same time. Another one counts as somebody who has said nothing.
const PLACES: usize = 64;
/// How often it begins again for the same answers, and how often before it only takes what's known already. No clock: a busy machine would get other answers.
const MOST_TIMES: usize = 100;
const MANY_TIMES: usize = 20;

/// What a thread can be busy with.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u64)]
enum Kind {
    /// Nobody has said anything about it.
    Nothing,
    Proof,
    /// It waits for a search through the whole project, for which others work.
    Search,
    /// One function in that search.
    Function,
    File,
}

#[repr(C)]
struct Place {
    /// What it's busy with, or 0.
    with: AtomicU64,
    /// A `Kind`.
    kind: AtomicU64,
    /// How many bytes that has.
    size: AtomicU64,
    /// How much memory there was when it began with it.
    room: AtomicU64,
    /// This is why the process had to end.
    is_to_blame: AtomicU64,
}

#[repr(C)]
struct Shared {
    places: [Place; PLACES],
    /// It waits for the next line, and all answers so far are out.
    is_waiting: AtomicU64,
    /// How often it has got so far.
    rounds: AtomicU64,
    /// Why it has ended itself: a `Why`, or 0 if it just broke down.
    why: AtomicU64,
    /// Which project it reads, or has read last.
    reads: AtomicU64,
    /// A thread went over its limit that hasn't said what it's busy with.
    is_nobodys: AtomicU64,
}

/// Why something gets left out.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u64)]
pub enum Why {
    BrokeDown,
    Full,
    NoEnd,
    /// It takes long, and somebody waits for the others. So they come first, and then this one gets all the time that it may have.
    Later,
    /// All others are through, and now it's the turn of those.
    Again,
}

impl Why {
    fn read(one: u64) -> Self {
        [Why::BrokeDown, Why::Full, Why::NoEnd, Why::Later, Why::Again][(one as usize).min(4)]
    }

    /// For the answer about a function.
    #[expect(dead_code, reason = "nobody says yet why a function was left out")]
    pub fn text(self) -> &'static str {
        match self {
            Why::BrokeDown => BROKE_DOWN,
            Why::Full => TOO_MUCH,
            Why::NoEnd => "this program didn't get through here within its limit, so nobody knows",
            Why::Later | Why::Again => "this program is still busy with it",
        }
    }

    /// For a file, behind its name or "this file".
    #[expect(dead_code, reason = "nobody says yet why a file was left out")]
    pub fn unread(self) -> &'static str {
        match self {
            Why::BrokeDown => "wasn't read: this program broke down over it, and that's its own fault",
            Why::Full => "wasn't read: it takes more memory than this program allows itself here. `HOLDS_MEMORY=32` allows 32 GB",
            Why::NoEnd => "wasn't read: this program didn't get through it within its limit. It may never come to an end there, and that's its own fault",
            Why::Later | Why::Again => "wasn't read: this program is still busy with it",
        }
    }

    /// For a whole project.
    pub fn of(self, what: &str) -> String {
        match self {
            Why::BrokeDown => format!("this program broke down while it read {what}, and that's its own fault"),
            Why::Full => {
                let most = most_memory() as f64 / GIGA;
                format!("{what} takes more than {most:.1} GB of memory, and that's the most this program allows itself here. `HOLDS_MEMORY=32` allows 32 GB")
            }
            Why::NoEnd => format!("this program didn't get through {what} within its limit, so it was left out. It may never come to an end there, and that's its own fault"),
            Why::Later | Why::Again => format!("this program is still busy with {what}"),
        }
    }
}

/// What a process knows about those before it.
#[derive(Clone, Default, Debug)]
pub struct Before {
    /// These have made one break down, or never came to an end.
    pub guilty: Vec<u64>,
    /// These have taken too much memory, each of them alone.
    pub greedy: Vec<u64>,
    /// The same ones, and why.
    left_out: Vec<(u64, Why)>,
    /// These were in work when one broke down, so each has to be the only one now.
    pub suspects: Vec<u64>,
    /// That didn't help, so there's only one at a time.
    pub is_slow: bool,
    /// There was too much memory in a search, and only one thread at a time can show which function that was.
    pub is_single: bool,
    /// It has begun again many times. What isn't proven by now won't be.
    pub is_late: bool,
    /// The last one had given all answers already.
    pub is_quiet: bool,
    /// It breaks down each time over one of these projects, and not over a part of it: nobody can say anything about them as they are. 0: it wasn't in any project.
    hopeless: Vec<(u64, Why)>,
    /// These take long, so the others come first this time.
    postponed: Vec<u64>,
    /// These had to wait once already, and don't have to again.
    have_waited: Vec<u64>,
}

static SHARED: OnceLock<&'static Shared> = OnceLock::new();
static BEFORE: OnceLock<Before> = OnceLock::new();

pub fn before() -> &'static Before {
    BEFORE.get_or_init(Before::default)
}

/// The thread at each place, or 0. How often it has begun with something new or got further. And how people call what it's busy with.
static THREADS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
static TURNS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
static NAMES: [Mutex<String>; PLACES] = [const { Mutex::new(String::new()) }; PLACES];
/// The same for the whole process, for the threads that say nothing. And the project that it's about.
static STEPS: AtomicU64 = AtomicU64::new(0);
static PROJECT: Mutex<String> = Mutex::new(String::new());

/// How much memory it had when the proofs began. That's what the project itself needs, however big it is.
static AT_FIRST: AtomicUsize = AtomicUsize::new(0);

/// From here on, it works on another project, or on another state of it.
pub fn begins() {
    AT_FIRST.store(room(), Ordering::SeqCst);
    step("");
}

/// From here on, the whole process does something else. `what`: for the tests, which can make it break down there.
pub fn step(what: &str) {
    measured();
    STEPS.fetch_add(1, Ordering::SeqCst);
    #[cfg(debug_assertions)]
    if !what.is_empty() {
        break_down(what);
    }
    let _ = what;
}

/// From here on, it reads this. An answer: that's hopeless, and why.
pub fn reads_project(what: u64, name: &str) -> Option<Why> {
    step("");
    name.clone_into(&mut PROJECT.lock().unwrap_or_else(PoisonError::into_inner));
    let _ = SHARED.get().map(|one| one.reads.store(what, Ordering::SeqCst));
    // After a change, it may go better
    let is_new = SHARED.get().is_some_and(|one| one.rounds.load(Ordering::SeqCst) != 0);
    before().hopeless.iter().find(|one| one.0 == what && !is_new).map(|one| one.1)
}

/// The same for whoever only wants to know whether it's because of the memory.
pub fn reads(what: u64) -> Option<bool> {
    reads_project(what, "").map(|one| one == Why::Full)
}

/// Those before it never got as far as to a project, or not any further after the last one: then nobody knows more than that, and this is why.
#[expect(dead_code, reason = "nobody says yet why there was no project at all")]
pub fn nowhere() -> Option<Why> {
    before().hopeless.iter().find(|one| one.0 == 0).map(|one| one.1)
}

/// A part of the answers is out, and nobody has to find them again.
pub fn is_further() {
    step("");
    let _ = SHARED.get().map(|one| (one.reads.store(0, Ordering::SeqCst), one.rounds.fetch_add(1, Ordering::SeqCst)));
}

/// Somebody waits for each answer, and can use some of them before the others. So whatever takes long may wait until the others are through.
static IS_SERVING: AtomicBool = AtomicBool::new(false);

#[expect(dead_code, reason = "nobody says yet that somebody waits for each answer")]
pub fn serves() {
    IS_SERVING.store(true, Ordering::SeqCst);
}

/// Something had to wait, so these aren't all answers, and some of them may only be open because of that.
pub fn is_postponed() -> bool {
    !before().postponed.is_empty()
}

/// Everybody else is through. A new process begins with what had to wait.
#[expect(dead_code, reason = "nobody says yet that all others are through")]
pub fn goes_back() {
    if let Some(shared) = SHARED.get().filter(|_| is_postponed()) {
        end(shared, Why::Again);
    }
}

const GIGA: f64 = (1u64 << 30) as f64;

/// So many bytes it may have at most, whatever it's doing. `HOLDS_MEMORY=32` allows 32 GB, and otherwise it's half of what the machine has, but no more than 16.
/// A container, or what else limits the memory of this process, may allow less. Then this has to come first, or the process just gets killed.
pub fn most_memory() -> usize {
    static MOST: OnceLock<usize> = OnceLock::new();
    *MOST.get_or_init(|| {
        let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        let wanted = std::env::var("HOLDS_MEMORY").ok().and_then(|one| one.trim().parse::<f64>().ok()).filter(|one| *one > 0.0);
        let total = in_memory(&read("/proc/meminfo"), "MemTotal:").unwrap_or(usize::MAX);
        let mut most = wanted.map_or((16.0 * GIGA) as usize, |one| (one * GIGA) as usize).min(if wanted.is_some() { total } else { total / 2 });
        // `0::/user.slice/run-1.scope`: each of these folders may have a limit
        let groups = read("/proc/self/cgroup");
        let mut group = groups.lines().find_map(|one| one.strip_prefix("0::")).unwrap_or("").trim_end_matches('/');
        loop {
            if let Ok(limit) = read(&format!("/sys/fs/cgroup{group}/memory.max")).trim().parse::<usize>() {
                most = most.min(limit / 10 * 9);
            }
            let Some((above, _)) = group.rsplit_once('/') else { return most };
            group = above;
        }
    })
}

/// `MemTotal:  131072 kB` as bytes.
fn in_memory(text: &str, name: &str) -> Option<usize> {
    text.lines().find_map(|one| one.strip_prefix(name))?.trim().strip_suffix(" kB")?.parse::<usize>().ok().map(|one| one << 10)
}

/// Gives back to the system what this process has freed. The allocator keeps that, in case that somebody wants it again, and it has many stores, so that the threads don't wait for each other: what one thread frees in its store is no use for the others.
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            safe fn malloc_trim(keep: usize) -> std::ffi::c_int;
        }
        malloc_trim(0);
    }
}

/// How many bytes of real memory this process has.
pub fn room() -> usize {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    text.split(' ').nth(1).and_then(|one| one.parse::<usize>().ok()).unwrap_or(0) * 4096
}

/// How much a thread may work on one thing, in hundredths of a second. `size`: how many bytes that thing has, and for a step of a project how many this process has read so far.
///
/// Each is at least twenty times what the largest real thing of its kind took, out of the 553 projects of `tests/rebuild` (1 January 2027, on a machine with half as much again to do as it
/// has processors for). Whoever changes something here or adds larger projects asks again: `tests/rebuild/limits.py` says which one comes nearest to each of them.
///
/// | | the largest real one | seconds | limit | times |
/// |---|---|---|---|---|
/// | a file, up to 1 MB | `shared.c`, 25 KB | 0.17 | 60 | 364 |
/// | a file, larger | what clang makes from Oniguruma's `regparse.c`, 5.7 MB | 0.62 | 210 | 338 |
/// | a function in the search | `for_each` over the standard library's slices | 2.8 | 60 | 21 |
/// | a proof | in zstd | 0.83 | 20 | 24 |
/// | a step of a whole project | an F# project with a library for JSON | 3.9 | 120 | 31 |
/// | the search, apart from its functions | a program with the library `regex` | 0.24 | 120 | 494 |
fn most_time(kind: Kind, size: u64) -> u64 {
    const SECOND: u64 = 100;
    let mega = size >> 20;
    let most = match kind {
        Kind::Proof => 20 * SECOND,
        Kind::Function => 60 * SECOND,
        Kind::File => (60 + 30 * mega) * SECOND,
        Kind::Nothing | Kind::Search => (120 + 10 * mega) * SECOND,
    };
    if is_test() { most / 20 } else { most }
}

/// So much work on one thing is long for somebody who waits, in hundredths of a second.
const LONG: u64 = 1000;
/// The same for the tests.
fn long() -> u64 {
    if is_test() { LONG / 20 } else { LONG }
}
/// So often, a second apart, nobody in here or below has done anything at all: then nothing will come any more. Proofs wait for nobody but each other.
const MOST_STILL: u64 = 60;
const MOST_STILL_PROOFS: u64 = 10;
/// The same if it waits for a program that it has started. Each language has a limit for that itself, and this one is for what they miss.
const MOST_STILL_BELOW: u64 = 900;

/// Only if somebody breaks it on purpose: then nobody wants to wait for the real limits.
fn is_test() -> bool {
    static IS_TEST: OnceLock<bool> = OnceLock::new();
    *IS_TEST.get_or_init(|| cfg!(debug_assertions) && std::env::var_os("HOLDS_BREAK").is_some())
}

/// What `watch` knows about a thread.
#[derive(Default)]
struct Seen {
    turn: u64,
    /// What it had worked when this turn began, and the last time somebody looked.
    begun: u64,
    last: u64,
    is_told: bool,
    /// It's over its limit.
    is_over: bool,
}

/// Looks at all others, and ends the process if one of them gets no further or if there's too much memory.
fn watch() {
    let own = own_thread();
    let ticks = if is_test() { 4 } else { 20 };
    // With a big project, there has to be something left for the proofs
    let (most, least) = if is_test() { (300 << 20, 150 << 20) } else { (1900 << 20, 1000 << 20) };
    let (mut seen, mut still): (HashMap<u64, Seen>, u64) = (HashMap::new(), 0);
    // What the programs that it has started had done the last time
    let mut there = (0, 0);
    // Those that had begun with something when the first one went over its limit, and with which turn
    let mut others: Option<HashMap<u64, u64>> = None;
    for tick in 1u64.. {
        std::thread::sleep(std::time::Duration::from_millis(50));
        #[cfg(target_os = "linux")]
        if below::told() != 0 {
            below::end_with_all();
        }
        let Some(shared) = SHARED.get() else { return };
        let is_waiting = || shared.is_waiting.load(Ordering::SeqCst) != 0;
        let kinds = || shared.places.iter().map(|one| one.kind.load(Ordering::SeqCst));
        // Reading a big project may take more than a proof, and so may the search for needs. While it waits for the next line, it doesn't grow
        let is_proving = kinds().any(|one| one == Kind::Proof as u64) && kinds().all(|one| one != Kind::Search as u64);
        let limit = if is_proving { most.max(AT_FIRST.load(Ordering::SeqCst) + least).min(most_memory()) } else { most_memory() };
        if room() > limit && !is_waiting() {
            // What nobody uses any more doesn't count
            give_back();
            if room() > limit {
                end(shared, Why::Full);
            }
        }
        if tick % ticks != 0 {
            continue;
        }
        #[cfg(target_os = "linux")]
        if !is_waiting() && below::is_unheard() {
            below::end_with_all();
        }
        let (read, steps) = (bytes_read(), STEPS.load(Ordering::SeqCst));
        let all: Vec<(u64, u64, bool)> = threads().into_iter().filter(|one| *one != own).map(|one| (one, time_of(one))).map(|(one, (time, is_running))| (one, time, is_running)).collect();
        seen.retain(|one, _| all.iter().any(|other| other.0 == *one));
        let (mut is_still, mut is_over, mut left) = (!is_waiting(), false, false);
        for &(thread, time, is_running) in &all {
            let at = THREADS.iter().position(|one| one.load(Ordering::SeqCst) == thread);
            let kind = at.map_or(Kind::Nothing, |at| kind_of(&shared.places[at]));
            // Whoever has said nothing gets further when the whole process does
            let turn = at.map_or(0, |at| TURNS[at].load(Ordering::SeqCst)) + if kind == Kind::Nothing { steps } else { 0 };
            let one = seen.entry(thread).or_insert(Seen { turn, begun: time, last: time, ..Seen::default() });
            let has_worked = is_running || time > one.last;
            is_still &= !has_worked;
            if one.turn != turn || is_waiting() {
                *one = Seen { turn, begun: one.last, ..Seen::default() };
            }
            one.last = time;
            let (work, size) = (time.saturating_sub(one.begun), at.filter(|_| kind == Kind::File).map_or(read, |at| shared.places[at].size.load(Ordering::SeqCst)));
            let most = most_time(kind, size);
            // A large project may take long, and that's nobody's fault
            if work >= if matches!(kind, Kind::File | Kind::Function) { long() } else { most / 2 } && !one.is_told {
                one.is_told = true;
                tell(kind, at, work, most);
                let old = before();
                let may_wait = |at: usize| !old.have_waited.contains(&shared.places[at].with.load(Ordering::SeqCst));
                // Whoever has waited already is through with that, and nobody takes its time away from it
                let is_someones_turn = (0..PLACES).any(|at| !matches!(kind_of(&shared.places[at]), Kind::Nothing | Kind::Search) && !may_wait(at));
                if let Some(at) = at.filter(|at| matches!(kind, Kind::File | Kind::Function) && IS_SERVING.load(Ordering::SeqCst) && !is_waiting() && !is_someones_turn && may_wait(*at)) {
                    shared.places[at].is_to_blame.store(1, Ordering::SeqCst);
                    end(shared, Why::Later);
                }
            }
            if work >= most && !one.is_over {
                one.is_over = true;
                match at.filter(|_| kind != Kind::Nothing) {
                    Some(at) => shared.places[at].is_to_blame.store(1, Ordering::SeqCst),
                    None => shared.is_nobodys.store(1, Ordering::SeqCst),
                }
            }
            is_over |= one.is_over;
            // Somebody else is in the middle of something. Maybe that one never ends either, and nobody wants to find them one after the other
            left |= !one.is_over && has_worked && others.as_ref().is_none_or(|others| others.get(&thread) == Some(&turn));
        }
        if is_over {
            others.get_or_insert_with(|| seen.iter().map(|one| (*one.0, one.1.turn)).collect());
            if !left {
                end(shared, Why::NoEnd);
            }
        } else {
            others = None;
        }
        // While it waits for a compiler, that one's work counts as well. Rust's and C's parts look at theirs all the time anyway, and the others just wait
        let others = if is_still { below() } else { (0, 0) };
        still = if is_still && (still == 0 || others == there) { still + 1 } else { 0 };
        there = others;
        let most = if kinds().any(|one| one == Kind::Proof as u64) { MOST_STILL_PROOFS } else { MOST_STILL };
        if still >= most && !is_held_up() && (still >= if is_test() { MOST_STILL_BELOW / 20 } else { MOST_STILL_BELOW } || others.0 == 0) {
            // It may be each of those that are busy. If it's only one, that's it. In the search, whoever waits for the others has said so
            shared.places.iter().filter(|one| kind_of(one) == Kind::Function).for_each(|one| one.is_to_blame.store(1, Ordering::SeqCst));
            end(shared, Why::NoEnd);
        }
    }
}

fn end(shared: &Shared, why: Why) -> ! {
    shared.why.store(why as u64, Ordering::SeqCst);
    std::process::abort();
}

/// Says on the other way out, where nobody looks for answers, who takes so long.
fn tell(kind: Kind, at: Option<usize>, work: u64, most: u64) {
    let name = |one: &Mutex<String>| Some(one.try_lock().ok()?.clone()).filter(|one| !one.is_empty());
    let what = match (kind, at) {
        (Kind::File | Kind::Function | Kind::Proof, Some(at)) => name(&NAMES[at]),
        _ => name(&PROJECT),
    };
    let what = what.map_or("the project".into(), |one| crate::shown::for_people(&one));
    eprintln!("holds: {} seconds of work so far on {what} alone. After {}, it gets left out", work / 100, most / 100);
}

fn kind_of(place: &Place) -> Kind {
    let all = [Kind::Nothing, Kind::Proof, Kind::Search, Kind::Function, Kind::File];
    if place.with.load(Ordering::SeqCst) == 0 { Kind::Nothing } else { all[(place.kind.load(Ordering::SeqCst) as usize).min(4)] }
}

/// The number of this thread, as the system has it.
fn own_thread() -> u64 {
    // `PROCESS/task/THREAD`
    let link = std::fs::read_link("/proc/thread-self").unwrap_or_default();
    link.file_name().and_then(|one| one.to_str()?.parse().ok()).unwrap_or(0)
}

fn threads() -> Vec<u64> {
    std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten().filter_map(|one| one.file_name().to_str()?.parse().ok()).collect()
}

/// `/proc/self/io`, opened at the start: a process that leaves no picture of its memory behind may not open that any more, but it may go on reading it.
static IO: OnceLock<std::fs::File> = OnceLock::new();

/// So many bytes this process has read, out of files and from the programs that it has started. That's how large the project is, as far as it has got.
fn bytes_read() -> u64 {
    use std::os::unix::fs::FileExt;
    let mut text = [0; 512];
    let many = IO.get().and_then(|one| one.read_at(&mut text, 0).ok()).unwrap_or(0);
    String::from_utf8_lossy(&text[..many]).lines().find_map(|one| one.strip_prefix("rchar: ")?.trim().parse().ok()).unwrap_or(0)
}

/// Does it wait for another process to give a file free? That one may take as long as it likes.
fn is_held_up() -> bool {
    let own = std::process::id().to_string();
    // `3: -> FLOCK  ADVISORY  WRITE 4711 ...`
    std::fs::read_to_string("/proc/locks").unwrap_or_default().lines().any(|one| one.contains("->") && one.split_whitespace().nth(5) == Some(&own))
}

/// The programs that it has started, with those that they have started, and how much all of them have worked so far.
fn below() -> (usize, u64) {
    below_of("self")
}

fn below_of(whose: &str) -> (usize, u64) {
    let children = |process: &str| -> Vec<String> {
        let threads = std::fs::read_dir(format!("/proc/{process}/task")).into_iter().flatten().flatten();
        let all = threads.filter_map(|one| std::fs::read_to_string(one.path().join("children")).ok());
        all.flat_map(|one| one.split_whitespace().map(String::from).collect::<Vec<_>>()).collect()
    };
    let (mut todo, mut many, mut work) = (children(whose), 0, 0);
    while let Some(one) = todo.pop() {
        // Its own work, and that of those that it has waited for already
        let text = std::fs::read_to_string(format!("/proc/{one}/stat")).unwrap_or_default();
        work += text.rsplit(") ").next().unwrap_or("").split(' ').skip(11).take(4).filter_map(|one| one.parse::<u64>().ok()).sum::<u64>();
        many += 1;
        todo.extend(children(&one));
    }
    (many, work)
}

/// How much time this thread has had, in hundredths of a second, and whether it wants more.
fn time_of(thread: u64) -> (u64, bool) {
    let text = std::fs::read_to_string(format!("/proc/self/task/{thread}/stat")).unwrap_or_default();
    // Its name comes before that, and can have anything in it
    let all: Vec<&str> = text.rsplit(')').next().unwrap_or_default().split_whitespace().collect();
    let number = |at: usize| all.get(at).and_then(|one| one.parse::<u64>().ok()).unwrap_or(0);
    (number(11) + number(12), all.first() == Some(&"R"))
}

/// Gives a thread its place, and takes it away when it ends.
struct Own(Cell<Option<usize>>);

impl Drop for Own {
    fn drop(&mut self) {
        if let Some(at) = self.0.get() {
            measured_at(Some(at));
            let _ = SHARED.get().map(|one| one.places[at].with.store(0, Ordering::SeqCst));
            THREADS[at].store(0, Ordering::SeqCst);
        }
    }
}
thread_local!(static OWN: Own = const { Own(Cell::new(None)) });

fn place() -> Option<usize> {
    OWN.try_with(|own| {
        if own.0.get().is_none() {
            let thread = own_thread();
            let at = (0..PLACES).find(|at| THREADS[*at].compare_exchange(0, thread, Ordering::SeqCst, Ordering::SeqCst).is_ok());
            own.0.set(at);
        }
        own.0.get()
    }).ok().flatten()
}

/// What a thread is busy with.
#[derive(Clone, Default)]
struct Thing {
    with: u64,
    kind: u64,
    size: u64,
    room: u64,
    name: String,
}

impl Thing {
    fn new(kind: Kind, with: u64, size: u64, name: &str) -> Self {
        Thing { with, kind: kind as u64, size, room: room() as u64, name: name.into() }
    }

    /// The one of this thread.
    fn here() -> Self {
        let Some((at, shared)) = place().zip(SHARED.get()) else { return Thing::default() };
        let get = |one: &AtomicU64| one.load(Ordering::SeqCst);
        let one = &shared.places[at];
        Thing { with: get(&one.with), kind: get(&one.kind), size: get(&one.size), room: get(&one.room), name: NAMES[at].lock().unwrap_or_else(PoisonError::into_inner).clone() }
    }

    fn set(self) {
        let Some((at, shared)) = place().zip(SHARED.get()) else { return };
        let one = &shared.places[at];
        measured();
        // In between, it's nothing, so nobody takes one for the other
        one.with.store(0, Ordering::SeqCst);
        [(&one.kind, self.kind), (&one.size, self.size), (&one.room, self.room)].iter().for_each(|one| one.0.store(one.1, Ordering::SeqCst));
        *NAMES[at].lock().unwrap_or_else(PoisonError::into_inner) = self.name;
        one.with.store(self.with, Ordering::SeqCst);
        TURNS[at].fetch_add(1, Ordering::SeqCst);
    }

    /// This thread is busy with it as long as `work` takes, also if that breaks down.
    fn during<R>(self, work: impl FnOnce() -> R) -> R {
        struct Back(Option<Thing>);
        impl Drop for Back {
            fn drop(&mut self) {
                self.0.take().into_iter().for_each(Thing::set);
            }
        }
        // While it works on one, it may have to look at another one first
        let _back = Back(Some(Thing::here()));
        self.set();
        work()
    }
}

/// It's still with the same thing, but it has got further.
pub fn goes_on() {
    let _ = place().map(|at| TURNS[at].fetch_add(1, Ordering::Relaxed));
}

/// For whoever wants to check the limits: with `HOLDS_LIMITS=1`, it says at the end what has worked the most of each kind, in milliseconds, and how many bytes that had.
static MEASURED: Mutex<Vec<(u64, u64, u64, String)>> = Mutex::new(Vec::new());
thread_local!(static WORKED: Cell<u64> = const { Cell::new(0) });

fn is_measuring() -> bool {
    static IS_SO: OnceLock<bool> = OnceLock::new();
    *IS_SO.get_or_init(|| std::env::var_os("HOLDS_LIMITS").is_some())
}

/// This thread goes on with something else.
fn measured() {
    if is_measuring() {
        measured_at(place());
    }
}

fn measured_at(at: Option<usize>) {
    if !is_measuring() {
        return;
    }
    let now = crate::core::counts::cpu();
    let worked = now - WORKED.try_with(|one| one.replace(now)).unwrap_or(now);
    let kind = at.zip(SHARED.get()).map_or(Kind::Nothing, |(at, shared)| kind_of(&shared.places[at])) as u64;
    let mut all = MEASURED.lock().unwrap_or_else(PoisonError::into_inner);
    if all.iter().filter(|one| one.0 == kind && one.1 >= worked).count() < 3 {
        let size = at.zip(SHARED.get()).filter(|_| kind == Kind::File as u64).map_or_else(bytes_read, |(at, shared)| shared.places[at].size.load(Ordering::SeqCst));
        let name = if kind == 0 { &PROJECT } else { &NAMES[at.unwrap_or(0)] };
        all.push((kind, worked, size, name.lock().unwrap_or_else(PoisonError::into_inner).clone()));
    }
}

fn say_measured() {
    measured();
    let mut all = MEASURED.lock().unwrap_or_else(PoisonError::into_inner);
    all.sort_by_key(|one| (one.0, std::cmp::Reverse(one.1)));
    for kind in 0..5 {
        for (_, worked, size, name) in all.iter().filter(|one| one.0 == kind).take(3) {
            eprintln!("limit {} {} ms {size} bytes {name}", ["step", "proof", "search", "function", "file"][kind as usize], worked / 1000);
        }
    }
}

/// Has this to be left out, and why?
pub fn left_out(with: u64) -> Option<Why> {
    let before = before();
    before.left_out.iter().find(|one| one.0 == with).map(|one| one.1).or(before.postponed.contains(&with).then_some(Why::Later))
}

/// Says that this thread is busy with the proof of this one, as long as `work` takes.
pub fn busy<R>(with: u64, work: impl FnOnce() -> R) -> R {
    Thing::new(Kind::Proof, with, 0, "").during(work)
}

/// Like `busy`, for the search for needs. That isn't a proof: it goes through the whole project at once, with many threads for which this one waits. So it may have as much memory as this
/// process may have at all.
pub fn searching<R>(with: u64, work: impl FnOnce() -> R) -> R {
    SEARCH.store(with, Ordering::SeqCst);
    Thing::new(Kind::Search, with, 0, "").during(work)
}

/// The number of the search that's going on. It's another one as soon as anything in the project changes, and then each of its functions gets another chance.
static SEARCH: AtomicU64 = AtomicU64::new(0);

/// From here on, this thread looks for what this function needs. An answer: it has to be left out, and why.
#[expect(dead_code, reason = "nobody says yet which function the search is at")]
pub fn follows(name: &str) -> Option<Why> {
    let mut hasher = DefaultHasher::new();
    (SEARCH.load(Ordering::Relaxed), name).hash(&mut hasher);
    let with = hasher.finish() | 1;
    let (at, shared) = place().zip(SHARED.get())?;
    let one = &shared.places[at];
    measured();
    one.kind.store(Kind::Function as u64, Ordering::Relaxed);
    one.with.store(with, Ordering::Relaxed);
    name.clone_into(&mut NAMES[at].lock().unwrap_or_else(PoisonError::into_inner));
    TURNS[at].fetch_add(1, Ordering::Relaxed);
    let why = left_out(with);
    #[cfg(debug_assertions)]
    if why.is_none() {
        break_down(&format!("follow {name}"));
    }
    why
}

/// From here on, this thread has nothing to do until another one in the search has.
#[expect(dead_code, reason = "nobody says yet that a thread has nothing to do")]
pub fn rests() {
    measured();
    let _ = place().zip(SHARED.get()).map(|(at, shared)| shared.places[at].with.store(0, Ordering::Relaxed));
}

/// For `work` in another thread that helps this one: it's busy with the same.
#[expect(dead_code, reason = "nobody says yet that a thread helps another one")]
pub fn along<R>(work: impl Fn() -> R) -> impl Fn() -> R {
    let mut thing = Thing::here();
    if thing.kind == Kind::Search as u64 {
        thing.kind = Kind::Function as u64;
    }
    move || if thing.with == 0 { work() } else { thing.clone().during(&work) }
}

/// Works on one file, or on another part of a project that can be left out alone. An error: it has to be, and why. `text`: everything that this work depends on. If one letter
/// of it changes, it gets another chance.
#[expect(dead_code, reason = "nobody says yet which file it is at")]
pub fn on<R>(name: &str, text: &[u8], work: impl FnOnce() -> R) -> Result<R, Why> {
    // Without the name, so that the same text only has to show once that there's no end to it, whoever reads it
    let with = mark_of("", text);
    if let Some(why) = left_out(with) {
        return Err(why);
    }
    let _turn = turn(with);
    let work = || {
        #[cfg(debug_assertions)]
        {
            break_down(&format!("file {name}"));
            // So that a test can repair it
            if memchr::memmem::find(text, b"break_here").is_some() {
                break_down("marked");
                // Only in what the compiler has made from it
                if !text.starts_with(b"#") && memchr::memmem::find(text, b"target triple").is_some() {
                    break_down("marked-ir");
                }
            }
        }
        work()
    };
    let done = Thing::new(Kind::File, with, text.len() as u64, name).during(|| caught(work));
    done.ok_or(Why::BrokeDown)
}

/// Those that were at work when there was too much memory have to show one after the other which of them it was. So nobody else works while one of them does.
fn turn(with: u64) -> (Option<RwLockReadGuard<'static, ()>>, Option<RwLockWriteGuard<'static, ()>>) {
    static ALONE: RwLock<()> = RwLock::new(());
    let (before, is_first) = (before(), Thing::here().with == 0);
    let is_suspect = before.is_slow || before.suspects.contains(&with);
    ((is_first && !before.suspects.is_empty() && !is_suspect).then(|| ALONE.read().unwrap_or_else(PoisonError::into_inner)), (is_first && is_suspect).then(|| ALONE.write().unwrap_or_else(PoisonError::into_inner)))
}

fn mark_of(name: &str, what: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    (name, what).hash(&mut hasher);
    hasher.finish() | 1
}

/// Like `on`, for a part of something larger that `work` changes as it goes, such as one function of a whole program. If it breaks down in the middle of that, nobody can use the rest any
/// more, so a new process begins without this one. `what`: whatever has to change before it gets another chance.
#[expect(dead_code, reason = "nobody says yet which part it is at")]
pub fn part<R>(name: &str, what: impl Hash, size: u64, work: impl FnOnce() -> R) -> Result<R, Why> {
    let with = mark_of(name, what);
    if let Some(why) = left_out(with) {
        return Err(why);
    }
    let _turn = turn(with);
    let work = || {
        #[cfg(debug_assertions)]
        if name.contains("break_here") {
            break_down("marked-part");
        }
        work()
    };
    // What it was busy with still stands there when the process ends
    Ok(Thing::new(Kind::File, with, size, name).during(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| std::process::abort())))
}

/// Only for the tests: `HOLDS_BREAK=function:how` breaks down there.
#[cfg(debug_assertions)]
pub fn break_down(here: &str) {
    let Some(wanted) = std::env::var_os("HOLDS_BREAK") else { return };
    match wanted.to_str().and_then(|one| one.strip_prefix(here)) {
        Some(":panic") => panic!("on purpose"),
        Some(":abort") => std::process::abort(),
        Some(":forever") => loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        },
        Some(":busy") => loop {
            std::hint::black_box(0);
        },
        // Ends by itself, but not soon
        Some(":slow") => {
            let begun = time_of(own_thread()).0;
            while time_of(own_thread()).0 < begun + 200 {
                (0..1_000_000).for_each(|one| _ = std::hint::black_box(one));
            }
        }
        Some(":memory") => {
            let mut all = vec![];
            loop {
                all.push(std::hint::black_box(vec![1u8; 1 << 20]));
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        Some(":overflow") => {
            #[allow(unconditional_recursion)]
            fn deeper(one: &[u8; 4096]) -> u8 {
                let next = std::hint::black_box([one[7]; 4096]);
                deeper(&next).wrapping_add(next[3])
            }
            std::hint::black_box(deeper(&[1; 4096]));
        }
        _ => {}
    }
}

pub fn waiting(is_so: bool) {
    if is_so {
        is_further();
    }
    step("");
    let _ = SHARED.get().map(|one| one.is_waiting.store(is_so as u64, Ordering::SeqCst));
}

#[cfg(not(target_os = "linux"))]
pub fn guarded(work: impl Fn() -> i32) -> i32 {
    work()
}

/// Does the work in a process of its own, and in a new one if that breaks down.
#[cfg(target_os = "linux")]
pub fn guarded(work: impl Fn() -> i32) -> i32 {
    use std::ffi::{c_int, c_long, c_ulong, c_void};
    unsafe extern "C" {
        fn mmap(at: *mut c_void, size: usize, may: c_int, how: c_int, file: c_int, from: c_long) -> *mut c_void;
        fn fork() -> c_int;
        fn waitpid(which: c_int, status: *mut c_int, how: c_int) -> c_int;
        fn prctl(what: c_int, value: c_ulong) -> c_int;
        safe fn signal(which: c_int, what: usize) -> usize;
    }
    /// The last thing that a process does when it breaks down: it says which of its threads that was. It runs on that very thread, and after it the process ends all the same.
    extern "C" fn falls(_: c_int) {
        let at = OWN.try_with(|own| own.0.get()).ok().flatten();
        let _ = at.zip(SHARED.get()).map(|(at, shared)| shared.places[at].is_to_blame.store(1, Ordering::SeqCst));
    }
    if std::env::var_os("HOLDS_ALONE").is_some_and(|one| one == "0") {
        return work();
    }
    // To read and write, shared with the processes that come from this one, and belonging to no file
    let shared = unsafe { mmap(std::ptr::null_mut(), size_of::<Shared>(), 1 | 2, 1 | 0x20, -1, 0) };
    if shared as isize == -1 {
        return work();
    }
    // Fresh memory is all zeros, and that's what each part of it begins with
    let shared: &'static Shared = unsafe { &*(shared as *const Shared) };
    let (mut before, first) = (Before::default(), std::process::id());
    below::listen();
    let mut tries = Tries::default();
    loop {
        let places = shared.places.iter().flat_map(|one| [&one.with, &one.kind, &one.size, &one.room, &one.is_to_blame]);
        places.chain([&shared.is_waiting, &shared.rounds, &shared.why, &shared.reads, &shared.is_nobodys]).for_each(|one| one.store(0, Ordering::SeqCst));
        // Nothing else runs in this process, so the new one can go on with everything as it is
        match unsafe { fork() } {
            -1 => return work(),
            0 => {
                // Nobody would read what it says without the first one
                below::follow(first);
                // 4 and 0: no picture of its memory if it breaks down. Writing that takes longer than beginning again
                let _ = std::fs::File::open("/proc/self/io").map(|one| IO.set(one));
                unsafe { prctl(4, 0) };
                let _ = (SHARED.set(shared), BEFORE.set(before));
                // 6: what `abort` sends, and Rust does that after a stack that was too small as well
                signal(6, falls as extern "C" fn(c_int) as usize);
                let say = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |one| {
                    say(one);
                    // The others in the search would wait for ever for what this thread has in hand
                    if place().is_some_and(|at| kind_of(&shared.places[at]) == Kind::Function) {
                        std::process::abort();
                    }
                }));
                crate::threads::let_run(watch);
                let number = work();
                if is_measuring() {
                    say_measured();
                }
                std::process::exit(number);
            }
            child => {
                below::works(child);
                let mut status = 0;
                loop {
                    // -1: also those that have lost their parent and are over now. Nobody else would clear them away
                    match unsafe { waitpid(-1, &mut status, 0) } {
                        -1 if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted => return crate::core::answer::BROKEN,
                        one if one == child => break,
                        _ => {}
                    }
                }
                below::works(0);
                if below::told() != 0 {
                    below::end_all();
                    return crate::core::answer::BROKEN;
                }
                let (signal, number) = (status & 0x7f, status >> 8 & 0xff);
                // Rust ends with 101 after a mistake of its own that nobody has caught
                if signal == 0 && number != 101 {
                    return number;
                }
                // Its compilers don't know that nobody waits for them any more, and they may hold a lock that the next one needs
                below::end_all();
            }
        }
        let get = |one: &AtomicU64| one.load(Ordering::SeqCst);
        let end = End {
            why: Why::read(get(&shared.why)),
            busy: shared.places.iter().filter(|one| get(&one.with) != 0).map(|one| (get(&one.with), kind_of(one), get(&one.is_to_blame) != 0, get(&one.room) as usize)).collect(),
            is_waiting: get(&shared.is_waiting) != 0,
            rounds: get(&shared.rounds),
            reads: get(&shared.reads),
            is_nobodys: get(&shared.is_nobodys) != 0,
        };
        if !before.learn(end, &mut tries) {
            // Whoever reads this has to hear at least that there's nothing to hear
            let why = nowhere_in(&before).unwrap_or(Why::BrokeDown).of("this project");
            println!("{}", crate::core::answer::trouble_json(&crate::lang::Trouble { file: "".into(), line: 0, what: why, is_note: false }));
            return crate::core::answer::BROKEN;
        }
    }
}

/// How a process has ended.
struct End {
    why: Why,
    /// What each thread was busy with, whether that's known to be why, and how much memory there was before.
    busy: Vec<(u64, Kind, bool, usize)>,
    is_waiting: bool,
    rounds: u64,
    reads: u64,
    is_nobodys: bool,
}

/// Since somebody last got an answer: how often it broke down, over nothing that anybody has named, and over several at once.
#[derive(Default)]
struct Tries {
    times: usize,
    without_reason: usize,
    together: usize,
}

fn nowhere_in(before: &Before) -> Option<Why> {
    before.hopeless.last().map(|one| one.1)
}

impl Before {
    fn leave_out(&mut self, with: u64, why: Why) {
        if why == Why::Full { &mut self.greedy } else { &mut self.guilty }.push(with);
        self.left_out.push((with, why));
    }

    /// What the next process has to know. False: there's no use in another one.
    fn learn(&mut self, end: End, tries: &mut Tries) -> bool {
        self.is_quiet = end.is_waiting;
        if end.rounds != 0 {
            *tries = Tries::default();
            (self.is_slow, self.is_late, self.is_single) = (false, false, false);
            self.hopeless.clear();
        }
        if self.hopeless.iter().any(|one| one.0 == end.reads) {
            return false;
        }
        if let Why::Later | Why::Again = end.why {
            self.have_waited.append(&mut self.postponed);
            if end.why == Why::Later {
                self.postponed = end.busy.iter().filter(|one| one.2).map(|one| one.0).collect();
            }
            return true;
        }
        tries.times += 1;
        let to_blame: HashSet<u64> = end.busy.iter().filter(|one| one.2).map(|one| one.0).collect();
        // Those that work for a search stand for all of it, as long as nobody knows which one it was
        let searches = end.busy.iter().any(|one| one.1 == Kind::Search);
        let mut busy: Vec<(u64, usize)> = end.busy.iter().filter(|one| !searches || one.1 != Kind::Function).map(|one| (one.0, one.3)).collect();
        busy.sort_unstable();
        busy.dedup_by_key(|one| one.0);
        let functions: Vec<(u64, usize)> = end.busy.iter().filter(|one| one.1 == Kind::Function).map(|one| (one.0, one.3)).collect();
        let mut hopeless = None;
        match (end.why, &busy[..]) {
            _ if self.is_quiet => {}
            (Why::Full, _) if searches && !functions.is_empty() && !self.is_single => self.is_single = true,
            // Most of it was there before that one, so it's the search itself
            (Why::Full, _) if searches && functions.len() == 1 && functions[0].1 < most_memory() / 4 * 3 => self.leave_out(functions[0].0, Why::Full),
            (Why::BrokeDown, _) if !to_blame.is_empty() => to_blame.into_iter().for_each(|one| self.leave_out(one, Why::BrokeDown)),
            // It was left out, and that hasn't helped
            (Why::NoEnd, _) if to_blame.iter().any(|one| self.left_out.iter().any(|old| old.0 == *one)) => hopeless = Some(Why::NoEnd),
            (Why::NoEnd, _) if !to_blame.is_empty() => to_blame.into_iter().for_each(|one| self.leave_out(one, Why::NoEnd)),
            // Once is enough: that has taken long
            (Why::NoEnd, _) if end.is_nobodys && !searches => hopeless = Some(Why::NoEnd),
            // Nobody does anything any more, or it's somebody who works for the search and hasn't said for which function
            (Why::NoEnd, [(one, _)]) => self.leave_out(*one, Why::NoEnd),
            (Why::NoEnd, []) => hopeless = Some(Why::NoEnd),
            // One that has done nothing else before would take as much again
            (Why::Full, []) if end.rounds == 0 => hopeless = Some(Why::Full),
            (_, []) => tries.without_reason += 1,
            (Why::BrokeDown, [(one, _)]) => self.leave_out(*one, Why::BrokeDown),
            // Others before it may have left all of that behind. So it gets a process where it's the first one
            (Why::Full, [(one, _)]) if self.suspects.contains(one) => self.leave_out(*one, Why::Full),
            (Why::Full, [(one, _)]) => self.suspects.push(*one),
            (_, several) => {
                tries.together += 1;
                self.suspects.extend(several.iter().map(|one| one.0));
            }
        }
        self.is_slow = tries.together > 2;
        if hopeless.is_some() || tries.without_reason > 1 || tries.times > MOST_TIMES || self.is_late {
            // The others in there may still have answers
            self.hopeless.push((end.reads, hopeless.unwrap_or(end.why)));
            *tries = Tries::default();
            (self.is_slow, self.is_late) = (false, false);
        } else {
            self.is_late = tries.times > MANY_TIMES;
        }
        true
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    /// What a started program does counts, also if it's that one's own child that does it, and one that only waits does nothing.
    #[test]
    fn work_of_others_counts() {
        use std::process::{Command, Stdio};
        let mut child = Command::new("sh").args(["-c", "sh -c 'while :; do :; done' & a=$!; sleep 1000 & read line; kill $a $!"]).stdin(Stdio::piped()).spawn().unwrap();
        // Other tests may have some of their own, so there are only more of them and more work
        let wait = |what: &dyn Fn(&(usize, u64)) -> bool| (0..600).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            what(&super::below_of(&child.id().to_string()))
        });
        assert!(wait(&|one| one.0 == 2 && one.1 > 20), "{:?}", super::below_of(&child.id().to_string()));
        let all = std::fs::read_to_string(format!("/proc/{0}/task/{0}/children", child.id())).unwrap();
        let then = super::below_of(&child.id().to_string()).1;
        assert!(wait(&|one| one.1 > then + 20));
        // That ends both of them, also if something above went wrong: nobody is left at the other end then
        drop(child.stdin.take());
        child.wait().unwrap();
        // Over counts as well, even if nobody has asked for its end yet: once another test has let this process inherit whatever loses its parent (`adopt` in `watch.rs`), nobody ever does
        let is_gone = |one: &str| std::fs::read_to_string(format!("/proc/{one}/stat")).map_or(true, |one| one.rsplit_once(") ").is_some_and(|one| one.1.starts_with(['Z', 'X'])));
        assert!((0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            all.split_whitespace().all(is_gone)
        }), "{all}");
    }
}
