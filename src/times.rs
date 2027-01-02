//! With `HOLDS_TIMES=1`, this says on stderr what took how long: each program that gets started, and the work of all threads on something that comes in many pieces.
//! `Clock` in `core/check.rs` says the same of whole steps.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// When somebody asked for the first time. Nothing: nobody wants to know.
fn begun() -> Option<Instant> {
    static BEGUN: OnceLock<Option<Instant>> = OnceLock::new();
    *BEGUN.get_or_init(|| std::env::var_os("HOLDS_TIMES").map(|_| Instant::now()))
}

/// Says it when it's dropped.
pub struct Timed(Option<(Instant, String)>);

impl Timed {
    pub fn new(what: impl FnOnce() -> String) -> Self {
        Timed(begun().map(|_| (Instant::now(), what())))
    }

    /// Of a program: which one, and for which crate.
    pub fn program(command: &Command) -> Self {
        Self::new(|| {
            let args: Vec<_> = command.get_args().map(|one| one.to_string_lossy()).collect();
            let behind = |what: &str| args.iter().position(|one| one == what).and_then(|at| args.get(at + 1)).map_or("", |one| one);
            let asks = args.iter().find(|one| one.starts_with("-Zunpretty")).map_or("", |one| one);
            let folder = behind("--out-dir").rsplit('/').next().unwrap_or("");
            format!("{} {} {folder} {asks}", command.get_program().to_string_lossy(), if behind("--crate-name").is_empty() { args.first().map_or("", |one| one) } else { behind("--crate-name") })
        })
    }
}

impl Drop for Timed {
    fn drop(&mut self) {
        if let (Some(begun), Some((from, what))) = (begun(), &self.0) {
            eprintln!("{:9.1} ms from {:.1} on: {what}", from.elapsed().as_secs_f64() * 1000.0, (*from - begun).as_secs_f64() * 1000.0);
        }
    }
}

/// How often, how long all threads together have worked for it, and how many bytes there were.
static SUMS: Mutex<BTreeMap<&'static str, (u64, Duration, u64)>> = Mutex::new(BTreeMap::new());

/// The work of this thread until it's dropped.
pub struct Part(Option<(&'static str, Duration, u64)>);

impl Part {
    pub fn new(what: &'static str, bytes: u64) -> Self {
        Part(begun().map(|_| (what, worked(), bytes)))
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if let Some((what, from, bytes)) = self.0 {
            let mut all = SUMS.lock().unwrap_or_else(PoisonError::into_inner);
            let one = all.entry(what).or_default();
            *one = (one.0 + 1, one.1 + worked().saturating_sub(from), one.2 + bytes);
        }
    }
}

/// What has come together since the last time.
pub fn say_sums() {
    for (what, (many, time, bytes)) in std::mem::take(&mut *SUMS.lock().unwrap_or_else(PoisonError::into_inner)) {
        eprintln!("{:9.1} ms of work in all threads: {what}, {many} times, {} MB", time.as_secs_f64() * 1000.0, bytes >> 20);
    }
}

/// How long this thread has worked, without waiting.
fn worked() -> Duration {
    Duration::from_micros(crate::core::counts::cpu())
}
