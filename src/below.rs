//! If this program is made to end, whatever it has started ends with it. A compiler that never comes to an end (a macro that doubles itself, a constant that counts for ever) is
//! stopped as long as somebody here waits for it, and after that nobody would. The languages don't have to do anything for this: whatever they start is below this process,
//! however they start it, and that's what counts here.
//!
//! - `alone::guarded` has two processes. If the first one is told to end, it ends the second one, gets all that's left of that (it's their "subreaper"), and ends it.
//! - If the first one gets killed, it can't do anything any more. Then the second one hears about it, and does the same. But its threads would begin with the next
//!   compiler as soon as one is gone, so it first becomes this program anew (`end_with_all`): that ends its threads all at once, and what it has started stays below it.
//! - If somebody has started `serve` and is just gone, nobody gets told. But nobody can read any more what it says, and the second one looks for that while it works.
//! - If the second one breaks down, the first one ends what it has left behind, and begins a new one.
//!
//! What has begun a session of its own wants to stay, and others may be using it by now, such as the server of a compile cache. So that one isn't touched.
//! If both get killed at the same moment with 9, nobody is left who could do anything.

use std::ffi::{c_int, c_short, c_uint, c_ulong};
use std::os::unix::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

unsafe extern "C" {
    safe fn signal(which: c_int, what: usize) -> usize;
    safe fn raise(which: c_int) -> c_int;
    safe fn kill(whom: c_int, which: c_int) -> c_int;
    safe fn alarm(seconds: c_uint) -> c_uint;
    fn prctl(what: c_int, value: c_ulong) -> c_int;
    fn poll(one: *mut Poll, many: c_ulong, time: c_int) -> c_int;
}

#[repr(C)]
struct Poll {
    file: c_int,
    events: c_short,
    found: c_short,
}

const HANGUP: c_int = 1;
const BREAK: c_int = 2;
const KILL: c_int = 9;
const END: c_int = 15;
const STOP: c_int = 19;

/// As the only argument: end what's below this process, and nothing else. Nobody has to know it, and by hand it does nothing, because nothing is below it then.
pub const LAST: &str = "end-below";

/// What somebody has told this process to do, or 0.
static TOLD: AtomicI32 = AtomicI32::new(0);
/// The process that does the work, for the one that waits for it.
static WORKS: AtomicI32 = AtomicI32::new(0);

/// Only what's allowed in the middle of anything else: no memory, no locks.
extern "C" fn hear(which: c_int) {
    TOLD.store(which, Ordering::SeqCst);
    match WORKS.load(Ordering::SeqCst) {
        // `watch` in `alone.rs` looks at it 20 times a second. If that one doesn't run any more, this ends the process
        0 => _ = alarm(10),
        id => _ = kill(id, KILL),
    }
}

/// For the first process, before there's another one.
pub fn listen() {
    for which in [HANGUP, BREAK, END] {
        // `nohup` has said that nobody should listen to this
        if signal(which, hear as extern "C" fn(c_int) as usize) == 1 {
            signal(which, 1);
        }
    }
    // 36: whatever loses its parent down there belongs to this one from then on
    unsafe { prctl(36, 1) };
}

/// For the second one, at its beginning. `first`: the one that has made it.
pub fn follow(first: u32) {
    // 1: tell me when my parent ends
    unsafe { prctl(1, END as c_ulong) };
    if std::os::unix::process::parent_id() != first {
        std::process::exit(crate::core::answer::BROKEN);
    }
}

/// From now on, this one does the work. 0: nobody does.
pub fn works(id: c_int) {
    WORKS.store(id, Ordering::SeqCst);
    if id != 0 && told() != 0 {
        kill(id, KILL);
    }
}

/// It only works for whoever reads what it says, so it can end as soon as nobody does.
static IS_FOR_READER: AtomicBool = AtomicBool::new(false);

pub fn is_for_reader() {
    IS_FOR_READER.store(true, Ordering::SeqCst);
}

/// Nobody has the other end of this program's output any more, so nothing that it writes from now on gets through. A file and a terminal have no other end.
pub fn is_unheard() -> bool {
    let mut one = Poll { file: 1, events: 0, found: 0 };
    // 8: an error, 16: the other side has gone. Nobody has to ask for these two
    IS_FOR_READER.load(Ordering::SeqCst) && unsafe { poll(&mut one, 1, 0) } == 1 && one.found & (8 | 16) != 0
}

pub fn told() -> c_int {
    TOLD.load(Ordering::SeqCst)
}

/// Whoever has started this program can see what it has ended from.
pub fn end_as_told() {
    if told() != 0 {
        signal(told(), 0);
        raise(told());
    }
}

/// For the second one.
pub fn end_with_all() -> ! {
    // It only comes back if that isn't possible. `exe` is this program also if somebody has put a new one into its place
    let _ = std::process::Command::new("/proc/self/exe").arg(LAST).exec();
    end_all();
    std::process::abort();
}

/// Ends all that's below this process. Nothing else in it may start anything meanwhile.
pub fn end_all() {
    // Some things take a moment until they're gone, and nobody waits for one that can't go
    for _ in 0..100 {
        let mut all: Vec<c_int> = vec![];
        loop {
            let new: Vec<c_int> = below(std::process::id() as c_int).into_iter().filter(|one| !all.contains(one)).collect();
            if new.is_empty() {
                break;
            }
            // What stands still starts nothing new
            new.iter().for_each(|one| _ = kill(*one, STOP));
            all.extend(new);
        }
        if all.is_empty() {
            return;
        }
        all.iter().for_each(|one| _ = kill(*one, KILL));
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What one line of `/proc/ID/stat` says: the process above it, its session, and whether it's over already.
fn about(id: &str) -> Option<(c_int, c_int, bool)> {
    let text = std::fs::read(format!("/proc/{id}/stat")).ok()?;
    let text = String::from_utf8_lossy(&text);
    // Its name comes before that, and can have anything in it
    let mut parts = text.rsplit_once(')')?.1.split_whitespace();
    let is_over = matches!(parts.next()?, "Z" | "X");
    let (parent, _group, session) = (parts.next()?.parse().ok()?, parts.next()?, parts.next()?.parse().ok()?);
    Some((parent, session, is_over))
}

fn below(top: c_int) -> Vec<c_int> {
    let Some((_, own, _)) = about("self") else { return vec![] };
    let names = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|one| one.file_name().into_string().ok());
    let all: Vec<(c_int, c_int)> = names.filter_map(|name| Some((name.parse().ok()?, about(&name)?))).filter(|one| one.1.1 == own && !one.1.2).map(|one| (one.0, one.1.0)).collect();
    let (mut found, mut at) = (vec![top], 0);
    while let Some(parent) = found.get(at).copied() {
        found.extend(all.iter().filter(|one| one.1 == parent).map(|one| one.0));
        at += 1;
    }
    found.split_off(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn whoever_is_below() {
        // The first one starts two others, and one of them has a session of its own
        let mut child = Command::new("sh").args(["-c", "sleep 100 & setsid sleep 100 & echo $!; wait"]).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
        let (id, stays): (c_int, c_int) = (child.id() as c_int, line.trim().parse().unwrap());
        // `setsid` takes a moment to get there
        let mut all = vec![];
        for _ in 0..200 {
            all = below(id);
            if all.len() == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(all.len() == 1 && !all.contains(&stays) && below(std::process::id() as c_int).contains(&all[0]), "{all:?} {stays}");
        [id, all[0], stays].iter().for_each(|one| _ = kill(*one, KILL));
        child.wait().unwrap();
        // It's over, and nobody has asked for its end yet
        assert!(!below(std::process::id() as c_int).contains(&id));
    }
}
