//! `.c` files side by side, with no `Makefile` and no `src`: one program, or several with common parts, or only files that lie there together? If two of them
//! have a function of the same name, they aren't one program. And if none uses anything that another one has, each may as well stand alone. But nobody has to
//! name a file that changes the library for all of them: one with a `malloc` of its own, or with an `atexit`. So if that one could be in a program with any of them, they're looked at together.

use super::source::{self, Kind};
use super::{Stamp, build, later, stamp, unread};
use crate::lang::walk::Walk;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Each file of a folder asks the same question.
static KNOWN: Mutex<Option<(PathBuf, Vec<(PathBuf, Option<Stamp>)>, bool)>> = Mutex::new(None);

/// Headers in this folder that no other file here takes in. Each one stands alone.
pub fn unused_headers(folder: &Path) -> Vec<PathBuf> {
    let all = Walk::new(folder, folder, &|_| false);
    let all: Vec<(PathBuf, source::Read)> = all.map(|one| (one.clone(), source::read("", &String::from_utf8_lossy(&super::text_of(&one).0)))).collect();
    let taken: FxHashSet<PathBuf> = all.iter().flat_map(|one| &one.1.included).map(|one| build::clean(&folder.join(one))).collect();
    all.into_iter().map(|one| one.0).filter(|one| one.extension().is_some_and(|one| one == "h") && !taken.contains(one)).collect()
}

/// Do the files in this folder belong together?
pub fn is_one(folder: &Path) -> bool {
    let mut files = build::beside(folder);
    if files.is_empty() || super::make::has_one(folder) || build::has_sources(folder) {
        return false;
    }
    files.sort();
    let files: Vec<_> = files.into_iter().map(|one| (one.clone(), stamp(&one))).collect();
    let Ok(mut known) = KNOWN.lock() else { return false };
    match &*known {
        Some((old, all, is_one)) if old == folder && *all == files => *is_one,
        _ => {
            let is_one = belong(folder, &files);
            *known = Some((folder.into(), files, is_one));
            is_one
        }
    }
}

fn belong(folder: &Path, files: &[(PathBuf, Option<Stamp>)]) -> bool {
    let reads: Vec<_> = files.iter().map(|one| source::read("", &String::from_utf8_lossy(&super::text_of(&one.0).0))).collect();
    let mut firm: FxHashMap<&str, usize> = FxHashMap::default();
    let mut weak: FxHashSet<&str> = FxHashSet::default();
    let is_main = |at: usize| reads[at].heads.iter().any(|one| one.kind == Kind::Body && one.name == "main");
    let order = |at: usize| build::Order { file: files[at].0.clone(), folder: folder.into(), options: Default::default(), sometimes: vec![] };
    let names = |at: usize| reads[at].heads.iter().filter(|one| one.kind == Kind::Body && one.is_public && !one.is_weak && one.name != "main").map(|one| &*one.name);
    // Two with the same function are never in one program
    let goes_with_one = |at: usize| {
        let own: FxHashSet<&str> = names(at).collect();
        (0..files.len()).any(|other| other != at && !names(other).any(|one| own.contains(one)))
    };
    let for_all = || (0..files.len()).any(|at| !is_main(at) && later::counts_for_all(&unread::read(&order(at))) && goes_with_one(at));
    let mut is_apart = false;
    for (at, read) in reads.iter().enumerate() {
        for one in read.heads.iter().filter(|one| one.kind == Kind::Body && one.is_public && one.name != "main") {
            if one.is_weak {
                weak.insert(&one.name);
            } else {
                is_apart |= firm.insert(&one.name, at).is_some_and(|old| old != at);
            }
        }
    }
    if is_apart {
        return for_all();
    }
    // Two with a `main` are never in the same program
    let uses = |(at, read): (usize, &source::Read)| read.source.words.iter().any(|one| firm.get(&*one.0).is_some_and(|other| *other != at && !(is_main(at) && is_main(*other))));
    let includes = |read: &source::Read| read.included.iter().any(|one| folder.join(one).is_file());
    weak.iter().any(|one| firm.contains_key(one)) || reads.iter().enumerate().any(uses) || reads.iter().any(includes) || for_all()
}
