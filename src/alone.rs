//! If this program breaks down, that may only cost the function it was busy with. So a second process does the work, and says in shared memory
//! what it's doing. If it dies, a new one begins: it takes the functions that were in work then one after the other, and whichever makes it die
//! again gets an answer that says so. The same goes for what never ends, and for what takes too much memory: `core::work` and the limits beside it stop
//! nearly all of that much earlier, and always at the same point, but eight big proofs at once may still be too much together.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

const PLACES: usize = 64;
/// How often it begins again for the same answers.
const MOST_TIMES: usize = 100;
/// And how long it goes on with that.
const MOST_TIME: std::time::Duration = std::time::Duration::from_secs(120);

#[repr(C)]
struct Shared {
    /// What each thread is busy with, or 0.
    busy: [AtomicU64; PLACES],
    /// It waits for the next line, and all answers so far are out.
    is_waiting: AtomicU64,
    /// How often it has got so far.
    rounds: AtomicU64,
    /// It ended because it took too much memory.
    is_full: AtomicU64,
}

/// What a process knows about those before it.
#[derive(Clone, Default, Debug)]
pub struct Before {
    /// These have made one break down.
    pub guilty: Vec<u64>,
    /// These have taken too much memory, each of them alone.
    pub greedy: Vec<u64>,
    /// These were in work when one broke down, so each has to be the only one now.
    pub suspects: Vec<u64>,
    /// That didn't help, so there's only one at a time.
    pub is_slow: bool,
    /// It has gone on like that for a long time. What isn't proven by now won't be.
    pub is_late: bool,
    /// It breaks down each time, and not over a function: nobody can say anything about the project as it is.
    pub is_hopeless: bool,
    /// The last one had given all answers already.
    pub is_quiet: bool,
}

static SHARED: OnceLock<&'static Shared> = OnceLock::new();
static BEFORE: OnceLock<Before> = OnceLock::new();

pub fn before() -> &'static Before {
    BEFORE.get_or_init(Before::default)
}

/// How often each thread has begun with something new, or come back to something, and which one that is.
static TURNS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
static THREADS: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];

/// How much memory it had when the proofs began. That's what the project itself needs, however big it is.
static AT_FIRST: AtomicUsize = AtomicUsize::new(0);

/// From here on, it works on another project, or on another state of it.
pub fn begins() {
    AT_FIRST.store(room(), Ordering::SeqCst);
}

/// A part of the answers is out, and nobody has to find them again.
pub fn is_further() {
    let _ = SHARED.get().map(|one| one.rounds.fetch_add(1, Ordering::SeqCst));
}

/// How many bytes of real memory this process has.
pub fn room() -> usize {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    text.split(' ').nth(1).and_then(|one| one.parse::<usize>().ok()).unwrap_or(0) * 4096
}

/// Everything here counts what it does and ends in time. If something forgets to, this ends the process, as if it had broken down.
fn watch() {
    let is_test = cfg!(debug_assertions) && std::env::var_os("HOLDS_BREAK").is_some();
    // Longer than anything takes. Only its own time counts: with many others on this machine, it may not have got any
    let ticks_of_time = if is_test { 10 } else { 100 };
    let most_time = ticks_of_time * 5 * 4;
    // With a big project, there has to be something left for the proofs
    let (most, least) = if is_test { (300 << 20, 150 << 20) } else { (1900 << 20, 1000 << 20) };
    let mut before = [(0, 0, 0); PLACES];
    for tick in 1u64.. {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let Some(shared) = SHARED.get() else { return };
        if room() > most.max(AT_FIRST.load(Ordering::SeqCst) + least) && shared.busy.iter().any(|one| one.load(Ordering::SeqCst) != 0) {
            shared.is_full.store(1, Ordering::SeqCst);
            std::process::abort();
        }
        if tick % ticks_of_time != 0 {
            continue;
        }
        let used: Vec<_> = (0..PLACES).map(|at| if shared.busy[at].load(Ordering::SeqCst) == 0 { (0, false) } else { time_of(THREADS[at].load(Ordering::SeqCst)) }).collect();
        // They may wait for each other, but not all of them
        let is_still = std::iter::zip(&before, &used).all(|(old, new)| !new.1 && new.0 <= old.1);
        for (at, (turn, time, sum)) in before.iter_mut().enumerate() {
            let now = TURNS[at].load(Ordering::SeqCst);
            let more = if is_still { ticks_of_time * 5 } else { used[at].0.saturating_sub(*time) };
            *sum = if shared.busy[at].load(Ordering::SeqCst) != 0 && now == *turn { *sum + more } else { 0 };
            (*turn, *time) = (now, used[at].0);
            if *sum >= most_time {
                // It's this one, and none of the others
                shared.busy.iter().enumerate().filter(|one| one.0 != at).for_each(|one| one.1.store(0, Ordering::SeqCst));
                std::process::abort();
            }
        }
    }
}

/// How much time this thread has had, in hundredths of a second, and whether it wants more.
fn time_of(thread: u64) -> (u64, bool) {
    let text = std::fs::read_to_string(format!("/proc/self/task/{thread}/stat")).unwrap_or_default();
    // Its name comes before that, and can have anything in it
    let all: Vec<&str> = text.rsplit(')').next().unwrap_or_default().split_whitespace().collect();
    let number = |at: usize| all.get(at).and_then(|one| one.parse::<u64>().ok()).unwrap_or(0);
    (number(11) + number(12), all.first() == Some(&"R"))
}

/// It's still with the same thing, but it has got further.
pub fn goes_on() {
    TURNS[PLACE.with(|one| *one)].fetch_add(1, Ordering::Relaxed);
}

fn place() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let at = NEXT.fetch_add(1, Ordering::Relaxed) % PLACES;
    // `PROCESS/task/THREAD`
    let link = std::fs::read_link("/proc/thread-self").unwrap_or_default();
    THREADS[at].store(link.file_name().and_then(|one| one.to_str()?.parse().ok()).unwrap_or(0), Ordering::SeqCst);
    at
}
thread_local!(static PLACE: usize = place());

/// Says that this thread is busy with this, as long as `work` takes.
pub fn busy<R>(with: u64, work: impl FnOnce() -> R) -> R {
    let at = PLACE.with(|one| *one);
    let place = SHARED.get().map(|one| &one.busy[at]);
    // While it works on one function, it may have to look at another one first
    let before = place.map(|one| one.swap(with, Ordering::SeqCst));
    TURNS[at].fetch_add(1, Ordering::SeqCst);
    let result = work();
    place.inspect(|one| one.store(before.unwrap_or(0), Ordering::SeqCst));
    TURNS[at].fetch_add(1, Ordering::SeqCst);
    result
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
    let mut before = Before::default();
    // Since somebody last got an answer: how often it broke down, over no function, and over several at once
    let (mut times, mut without_reason, mut together) = (0, 0, 0);
    let mut since = std::time::Instant::now();
    loop {
        shared.busy.iter().chain([&shared.is_waiting, &shared.rounds, &shared.is_full]).for_each(|one| one.store(0, Ordering::SeqCst));
        // Nothing else runs in this process, so the new one can go on with everything as it is
        match unsafe { fork() } {
            -1 => return work(),
            0 => {
                // Nobody would read what it says without the first one: 1 is "tell me when my parent dies", 9 ends it
                // 4 and 0: no picture of its memory if it breaks down. Writing that takes longer than beginning again
                unsafe { prctl(1, 9) };
                unsafe { prctl(4, 0) };
                let _ = (SHARED.set(shared), BEFORE.set(before));
                std::thread::spawn(watch);
                std::process::exit(work());
            }
            child => {
                let mut status = 0;
                while unsafe { waitpid(child, &mut status, 0) } == -1 {
                    if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                        return crate::core::answer::BROKEN;
                    }
                }
                let (signal, number) = (status & 0x7f, status >> 8 & 0xff);
                // Rust ends with 101 after a mistake of its own that nobody has caught
                if signal == 0 && number != 101 {
                    return number;
                }
            }
        }
        let busy: Vec<u64> = shared.busy.iter().map(|one| one.load(Ordering::SeqCst)).filter(|one| *one != 0).collect();
        before.is_quiet = shared.is_waiting.load(Ordering::SeqCst) != 0;
        if shared.rounds.load(Ordering::SeqCst) != 0 {
            (times, without_reason, together) = (0, 0, 0);
            (before.is_slow, before.is_late, before.is_hopeless) = (false, false, false);
            since = std::time::Instant::now();
        }
        if before.is_hopeless {
            return crate::core::answer::BROKEN;
        }
        times += 1;
        match busy[..] {
            _ if before.is_quiet => {}
            [] => without_reason += 1,
            [one] if shared.is_full.load(Ordering::SeqCst) == 0 => before.guilty.push(one),
            // Others before it may have left all of that behind. So it gets a process where it's the first one
            [one] if before.suspects.contains(&one) => before.greedy.push(one),
            [one] => before.suspects.push(one),
            _ => {
                together += 1;
                before.suspects.extend(busy);
            }
        }
        before.is_slow = together > 2;
        before.is_hopeless = without_reason > 1 || times > MOST_TIMES || before.is_late;
        before.is_late = times > 3 && since.elapsed() > MOST_TIME;
    }
}
