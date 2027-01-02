//! How much a proof may do. Everything that can take long pays for it here, whatever it is: steps, facts, terms, memory, trying values out, the solver.
//! It's work that counts and not time, so the same question always gets the same answer, on every machine.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::thread::LocalKey;

/// What the proof of one function may do. That's about 0.2 seconds, and most of them need a thousandth of it.
pub const MOST: u64 = 3_000_000;
/// Whoever waits gets the answers first that take no longer than this.
pub const QUICK: u64 = 150_000;
/// Why there's no answer if it's used up.
pub const TOO_LONG: &str = "takes too long to go through";
/// The same, if it's `alone` that had to stop it.
pub const TOO_MUCH: &str = "takes too much memory to go through";

thread_local! {
    /// One is about 0.06 microseconds where nothing else runs. Outside of a proof, nobody counts.
    static LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
    /// The same for something that's only tried: if this is used up, whatever comes out doesn't count.
    static TRIED: Cell<u64> = const { Cell::new(u64::MAX) };
}

pub fn spend(much: usize) {
    LEFT.set(LEFT.get().saturating_sub(much as u64));
    TRIED.set(TRIED.get().saturating_sub(much as u64));
}

pub fn left() -> u64 {
    if TRIED.get() == 0 { 0 } else { LEFT.get() }
}

/// From here on, everything has to come to its end quickly, and nobody may say that something is right because nothing wrong was found.
pub fn is_out() -> bool {
    left() == 0
}

/// Sets one of the two for as long as something works, also if that breaks down.
fn with<R>(which: &'static LocalKey<Cell<u64>>, most: u64, work: impl FnOnce() -> R) -> (R, u64) {
    struct Before(&'static LocalKey<Cell<u64>>, u64);
    impl Drop for Before {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    let _before = Before(which, which.replace(most));
    let result = work();
    (result, which.get())
}

/// Does something with a share of its own, whatever is left here. The second answer is how much of it was used.
pub fn apart<R>(most: u64, work: impl FnOnce() -> R) -> (R, u64) {
    let (result, left) = with(&LEFT, most, work);
    (result, most - left)
}

/// Does something that may only use up a part of what's left here. The second answer: did that part run out?
pub fn within<R>(most: u64, work: impl FnOnce() -> R) -> (R, bool) {
    let most = most.min(left());
    let (result, used) = apart(most, work);
    LEFT.set(LEFT.get().saturating_sub(used));
    (result, used == most)
}

/// Only if it doesn't take more than this. Until then, everything goes exactly as it would without it.
pub fn quickly<R>(most: u64, work: impl FnOnce() -> R) -> Option<R> {
    let (result, left) = with(&TRIED, most, work);
    (left > 0).then_some(result)
}

/// Whatever this takes, it's nobody's.
pub fn uncounted<R>(work: impl FnOnce() -> R) -> R {
    with(&LEFT, u64::MAX, || with(&TRIED, u64::MAX, work).0).0
}

/// None: the program broke down over it. In the tests of the program itself that breaks the test: for them it would only look like one more thing that
/// nobody knows, and such a fault would stay for years.
pub fn caught<R>(work: impl FnOnce() -> R) -> Option<R> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(found) => Some(found),
        Err(why) if cfg!(test) => resume_unwind(why),
        Err(_) => None,
    }
}

/// It needs something that isn't quick itself.
pub fn is_not_quick() {
    TRIED.set(0);
}

#[test]
fn each_has_its_share() {
    let ((), used) = apart(100, || {
        spend(30);
        assert_eq!((apart(5, || spend(9)).1, left()), (5, 70));
        assert_eq!((within(10, || spend(9)).1, left()), (false, 61));
        assert_eq!((within(10, || spend(11)).1, left()), (true, 51));
        assert!(quickly(9, || spend(9)).is_none() && quickly(10, || spend(9)).is_some() && quickly(10, is_not_quick).is_none());
        assert_eq!(left(), 33);
        spend(70);
        assert!(is_out());
    });
    assert!(used == 100 && !is_out());
}
