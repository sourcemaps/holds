//! `.c` files of the project that nobody compiles here. Without a `compile_commands.json`, these are all that lie neither beside the build file nor below `src`
//! (`build::plan`), whatever a `Makefile` says about `lib` and `util`. Calls to their functions are open anyway. But whoever calls `strdup` doesn't show that `util/text.c` has one
//! of its own, and the linker takes that one. The same with an `atexit` in there. So their texts are read (`unread.rs`), and what they may do to the library
//! counts for everybody, and nothing else does. That only ever turns a known answer into an open one, and the reason names the file.

use super::build::{self, Order};
use super::options::Options;
use super::unread::{self, Headers, Unread};
use super::{Stamp, make, stamp};
use crate::core::check::in_parallel;
use crate::core::form::Text;
use crate::lang::plain;
use crate::lang::walk::Walk;
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Switched off for 0.0.7: then nobody looks for these files, and none of them counts for anything, as in 0.0.6-pre.1. Most of them are stand-ins for other systems, and they made too
/// many answers open: git lost 340 of 1,227, by a `malloc` for Windows in `compat/`. What's wrong without it is rare: an own `malloc` or `strdup` in `lib` goes unnoticed, and so does an `atexit`.
/// Whoever switches it on again also takes the `#[ignore` with this number away in `tests.rs`, and `what_nobody_compiles_counts_for_nothing`.
const COUNTS: bool = false;

/// So many folders are looked into, and so many files read: a limit that has a name. Somebody may have a lone file in a folder with everything else that they own, and without any build file
/// nobody has a program of that size. Reading 4,000 files takes some seconds.
const MOST: usize = 4_000;
const MOST_ALONE: usize = 400;

/// Keeps what it has read, as long as none of these files is another one.
#[derive(Default)]
pub struct Beyond {
    known: FxHashMap<PathBuf, (Vec<(PathBuf, Option<Stamp>)>, Unread)>,
    /// Links that lead out of the project, to a `.c` file or to a folder with one. Nobody follows them, so they may have anything in them.
    closed: Vec<Unread>,
}

/// Where the rest of the program may lie: here, or in the project around this folder, if a build file there leads down to it. Each folder can have a `CMakeLists.txt` of its own, and the
/// program is all of them together. But one that says nothing about this folder is for something else, such as in a folder with many projects. Without any build file, nobody looks further up:
/// there, somebody may have a hundred other projects, and hearing about those helps nobody. The second one: is there such a build file?
fn around(folder: &Path) -> (PathBuf, bool) {
    let (mut found, mut is_built, mut below) = (folder, false, None);
    for one in folder.ancestors() {
        if make::has_one(one) && below.is_none_or(|name: &OsStr| make::leads_to(one, &name.to_string_lossy())) {
            (found, is_built) = (one, true);
        }
        below = one.file_name();
        // Whoever looks from above doesn't get in here either
        if one.join(".git").exists() || !goes_into(one) {
            break;
        }
    }
    (found.into(), is_built)
}

/// `util/own.c`, and `../own.c` if it lies further up.
fn shown(file: &Path, folder: &Path) -> String {
    let all = folder.ancestors().enumerate().find_map(|(up, one)| Some("../".repeat(up) + &file.strip_prefix(one).ok()?.display().to_string()));
    all.unwrap_or_else(|| file.display().to_string())
}

fn goes_into(folder: &Path) -> bool {
    !folder.file_name().is_some_and(|one| one.as_encoded_bytes().starts_with(b".")) && !plain::is_made(folder)
}

impl Beyond {
    /// Reads again what has changed. `orders`: what gets compiled. `is_read`: has a compiled file taken it in? `kept`: what's in there is ours.
    pub fn look(&mut self, root: &Path, orders: &[Order], is_read: impl Fn(&Path) -> bool, kept: &Path) {
        if !COUNTS {
            return;
        }
        let folder = if root.is_dir() { root } else { root.parent().unwrap_or(root) };
        let (around, is_built) = around(folder);
        // Nothing says that a lone file is a part of anything, whatever lies around it
        let is_alone = !is_built && !root.is_dir();
        if is_alone || build::commands(root).is_some() || build::commands(&around).is_some() {
            *self = Beyond::default();
            return;
        }
        let (folders, most) = (Cell::new(0), if is_built { MOST } else { MOST_ALONE });
        // Without a build file that leads there, a project in here is another one
        let is_another = |one: &Path| !is_built && (one.join(".git").exists() || make::has_one(one));
        let goes_into = |one: &Path| {
            folders.set(folders.get() + 1);
            // The first one may be hidden itself
            folders.get() <= most && (one == around || goes_into(one) && !is_another(one)) && !one.starts_with(kept)
        };
        let (mut files, mut headers) = (vec![], Headers::default());
        let is_source = |one: &Path| one.extension().is_some_and(|one| one == "c");
        // What lies beside a lone file is a program of its own, or else `flat.rs` has taken them together
        let is_beyond = |one: &Path| is_source(one) && !is_read(one) && (root.is_dir() || one.parent() != Some(folder));
        let mut walk = Walk::new(&around, &around, &goes_into);
        for one in &mut walk {
            if is_beyond(&one) {
                if files.len() < most {
                    files.push(one);
                }
            } else {
                headers.add(one);
            }
        }
        walk.closed.sort();
        let closed = walk.closed.into_iter().filter(|one| if one.is_dir() { Walk::new(one, one, &goes_into).any(|one| is_source(&one)) } else { is_beyond(one) });
        self.closed = closed.map(|one| Unread::anything(Some(shown(&one, folder).into()))).collect();
        // `-DHOOK=atexit` counts for them as well
        let all = orders.iter().flat_map(|one| [&one.options].into_iter().chain(&one.sometimes));
        let words: BTreeSet<String> = all.flat_map(|one| one.folders().map(|one| format!("-I{}", one.display())).chain(one.behind("-D").map(|one| format!("-D{one}")))).collect();
        let words: Vec<String> = words.into_iter().collect();
        let options = Options::of(&words, folder);
        let is_same = |all: &[(PathBuf, Option<Stamp>)]| all.iter().all(|one| stamp(&one.0) == one.1);
        let (known, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|one| self.known.get(one).is_some_and(|one| is_same(&one.0)));
        let read = in_parallel(&files, |file| {
            let order = Order { file: file.clone(), folder: folder.into(), options: options.clone(), sometimes: vec![] };
            let mut asked = vec![];
            let unread = unread::read_beyond(&order, shown(file, folder).into(), &headers, &mut asked);
            asked.sort();
            asked.dedup();
            let asked = asked.into_iter().map(|one| { let now = stamp(&one); (one, now) }).collect();
            (asked, unread)
        });
        self.known.retain(|one, _| known.contains(one));
        self.known.extend(std::iter::zip(files, read));
    }

    /// Those that may do something to the library, always in the same order.
    pub fn all(&self) -> Vec<&Unread> {
        let mut all: Vec<(&PathBuf, &Unread)> = self.known.iter().map(|one| (one.0, &one.1.1)).collect();
        all.sort_by_key(|one| one.0);
        all.into_iter().map(|one| one.1).chain(&self.closed).collect()
    }
}

/// Why nobody knows something because of such a file. `what`: what it does.
pub fn why(file: &str, what: &str) -> Text {
    format!("`{file}` isn't read here, and {what}. With a `compile_commands.json`, it is").into()
}
