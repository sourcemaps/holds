//! Every thread gets started here, or by somebody who waits for it himself.
//!
//! Whoever drops the handle of a thread calls `pthread_detach`, and glibc 2.39 first lets go of the thread there and then reads its memory once more. If the thread comes to its end just then, its stack may be gone already, and the whole
//! program breaks down. That was seen five times on 1 January 2027, always with stacks of 256 MB and more (`tasks/found-swarm/detach/pause.c` holds glibc between its two steps). With `join` it can't happen. So nobody drops a handle: a
//! [`Waited`] waits by itself, and whoever may run longer than the one who has started him is held by [`let_run`]. The test below reads the sources, and finds whoever does it in another way.

use std::panic::resume_unwind;
use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};

/// A thread that somebody waits for, at the latest when this is dropped.
pub struct Waited<R>(Option<JoinHandle<R>>);

impl<R> Waited<R> {
    pub fn join(mut self) -> std::thread::Result<R> {
        self.0.take().expect("it's there until somebody has waited").join()
    }
}

impl<R> Drop for Waited<R> {
    fn drop(&mut self) {
        self.0.take().map(JoinHandle::join);
    }
}

pub fn start<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> Waited<R> {
    Waited(Some(std::thread::spawn(work)))
}

/// Nobody waits for this one. It may go on until the program ends, as somebody who reads from a pipe does that another program keeps open.
pub fn let_run(work: impl FnOnce() + Send + 'static) {
    static ALL: Mutex<Vec<JoinHandle<()>>> = Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
    let (over, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(JoinHandle::is_finished);
    over.into_iter().for_each(|one| _ = one.join());
    *all = rest;
    all.push(std::thread::spawn(work));
}

/// The same work in so many threads, and it waits for all of them.
pub fn on_many(many: usize, stack: usize, work: &(impl Fn() + Sync)) {
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..many).map(|_| Builder::new().stack_size(stack).spawn_scoped(scope, work).expect("no room for a thread")).collect();
        let all: Vec<_> = all.into_iter().map(|one| one.join()).collect();
        all.into_iter().for_each(|one| one.unwrap_or_else(|why| resume_unwind(why)));
    });
}

/// One in a thread of its own, the other one here, and it waits for both.
pub fn beside<R>(other: impl FnOnce() + Send, here: impl FnOnce() -> R) -> R {
    std::thread::scope(|scope| {
        let other = scope.spawn(other);
        let found = here();
        other.join().unwrap_or_else(|why| resume_unwind(why));
        found
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn nobody_drops_a_handle() {
        let mut todo = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
        let (mut found, mut seen) = (vec![], 0);
        while let Some(one) = todo.pop() {
            if one.is_dir() {
                todo.extend(std::fs::read_dir(one).unwrap().map(|one| one.unwrap().path()));
                continue;
            }
            if one.extension().is_none_or(|end| end != "rs") || one.ends_with("src/threads.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&one).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            for (at, line) in lines.iter().enumerate().filter(|one| !one.1.trim_start().starts_with("//")) {
                // Names of Rust's library in a text, as its part for Rust has them
                let starts = ["thread::spawn(", "spawn_scoped(", "scope.spawn(", "scope| _ = ", "all.spawn("].iter().any(|one| line.contains(one)) && !line.contains('"');
                if !starts {
                    continue;
                }
                seen += 1;
                // Whoever starts one in a `scope` keeps the handle, and waits within the next lines
                let is_kept = !line.contains("thread::spawn(") && !line.contains("_ = ") && !["scope.spawn(", "all.spawn(", "std::thread::Builder"].iter().any(|one| line.trim_start().starts_with(one));
                let waits = lines[at..].iter().take(30).any(|one| one.contains(".join()"));
                if !(is_kept && waits) {
                    found.push(format!("{}:{}: {}", one.display(), at + 1, line.trim()));
                }
            }
        }
        assert!(found.is_empty(), "these go through `threads.rs`:\n{}", found.join("\n"));
        assert!(seen > 5, "it finds nobody any more, so it looks for the wrong words");
    }

    #[test]
    fn it_waits() {
        static MANY: AtomicUsize = AtomicUsize::new(0);
        let slow = || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            MANY.fetch_add(1, Ordering::SeqCst);
        };
        drop(start(slow));
        assert_eq!(MANY.load(Ordering::SeqCst), 1);
        on_many(3, 1 << 20, &slow);
        assert_eq!(MANY.load(Ordering::SeqCst), 4);
        assert_eq!(beside(slow, || 7), 7);
        assert_eq!((MANY.load(Ordering::SeqCst), start(|| 5).join().unwrap()), (5, 5));
        let_run(slow);
        // What goes wrong in one of them goes wrong here
        assert!(std::panic::catch_unwind(|| on_many(2, 1 << 20, &|| panic!("on purpose"))).is_err());
    }
}
