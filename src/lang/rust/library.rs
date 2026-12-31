//! What each function of Rust's own library needs. That follows from its compiled files (`.rlib`, ELF for x86-64): each function has a section of its
//! own there, and a list of all the names that it mentions. Whoever mentions something may call it.

use super::super::{Does, Outside};
use super::bodies::{BitcodeIndex, BitcodeLoc};
use super::system::{self, Asker};
use super::list::Index;
use crate::core::form::{Text, Unit};
use crate::core::words::Needs;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// How a name is written: `std::fs::File::open` for `<std::fs::File>::open` and `<std::fs::File as Read>::read`, without what stands in angles.
pub fn path_of(symbol: &str) -> String {
    let name = shown(symbol);
    let mut text = &name[..];
    // older names have the type in the middle: alloc::str::<impl alloc::borrow::ToOwned for str>::to_owned
    if let Some(at) = text.find("::<impl ") {
        text = &text[at + 2..];
    }
    if let Some(inside) = text.strip_prefix('<') {
        let close = close_angle(inside);
        let (head, behind) = (&inside[..close], &inside[(close + 1).min(inside.len())..]);
        let head = head.strip_prefix("impl ").map_or(head, |one| one.split_once(" for ").map_or(one, |one| one.1));
        let own = top_level(head, " as ").map_or(head, |at| &head[..at]);
        let own = own.trim_start_matches(['&', '*', ' ']).trim_start_matches("mut ").trim_start_matches("dyn ").trim_start_matches("const ");
        return without_angles(own) + &without_angles(behind);
    }
    without_angles(text)
}

/// Where the angle closes that was open before this text.
pub fn close_angle(text: &str) -> usize {
    let mut depth = 1;
    for (at, one) in text.bytes().enumerate() {
        depth += (one == b'<') as i32 - (one == b'>' && !text[..at].ends_with(['-', '='])) as i32;
        if depth == 0 {
            return at;
        }
    }
    text.len()
}

/// Where this stands in no angles.
pub fn top_level(text: &str, what: &str) -> Option<usize> {
    text.match_indices(what).map(|one| one.0).find(|&at| text[..at].matches('<').count() == text[..at].matches('>').count() - text[..at].matches("->").count())
}

fn without_angles(text: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0);
    for (at, one) in text.char_indices() {
        let closes = one == '>' && !text[..at].ends_with(['-', '=']);
        if one == '<' && out.ends_with("::") && depth == 0 {
            out.truncate(out.len() - 2);
        }
        depth += (one == '<') as i32;
        if depth == 0 {
            out.push(one);
        }
        depth -= (closes && depth > 0) as i32;
    }
    out
}

/// As people write it.
pub fn shown(symbol: &str) -> String {
    let symbol = symbol.strip_prefix("__dbg:").unwrap_or(symbol);
    format!("{:#}", rustc_demangle::demangle(symbol))
}

/// Does this path begin with that one? Only whole words count.
fn is_in(path: &str, what: &str) -> bool {
    path.strip_prefix(what).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}

/// `Vec<u8>::reserve`: a list of bytes has no function in it, and gets none with a call like this. `<Vec<u8> as Write>::write_fmt` gets one.
fn is_list_of_bytes(name: &str) -> bool {
    let own = name.strip_prefix("<alloc::vec::Vec<u8>>::").or(name.strip_prefix("<alloc::raw_vec::RawVec<u8>>::"));
    own.is_some_and(|one| !one.contains('<')) || name == "<alloc::raw_vec::RawVec<u8> as core::ops::drop::Drop>::drop"
}

#[derive(Default)]
struct Kind {
    crashes: bool,
    /// It does more than one thing, and for the caller it's this one.
    whole: Option<Needs>,
    asker: Asker,
    /// Ends the program. If the library does that by itself, it's like a crash.
    aborts: bool,
    /// Gets threads ready, and what each of them keeps. It only prints before it gives up.
    only_gives_up: bool,
    prints: bool,
    /// See `HOOKS`.
    is_of_others: bool,
}

/// Only a crash gets to these. What the library does after that, such as printing a message, isn't what the function does.
const CRASHES: [&str; 12] = [
    "core::panicking", "std::panicking", "panic_unwind", "panic_abort", "core::option::unwrap_failed", "core::option::expect_failed", "core::result::unwrap_failed",
    "alloc::alloc::handle_alloc_error", "std::alloc::rust_oom", "std::rt::cleanup", "std::rt::thread_cleanup", "alloc::raw_vec::handle_error",
];
/// These stand in the same modules, but they run what they get, or only ask.
const NO_CRASHES: [&str; 4] = ["std::panicking::catch_unwind", "std::panicking::try", "std::panicking::panicking", "std::panicking::panic_count"];
/// Others may have said what happens at a crash. These give that function back, or throw it away with everything that belongs to it.
const HOOKS: [&str; 4] = ["std::panicking::set_hook", "std::panicking::take_hook", "std::alloc::set_alloc_error_hook", "std::alloc::take_alloc_error_hook"];
const CRASHES_OF_THE_COMPILER: [&str; 6] = [
    "rust_begin_unwind", "rust_panic", "__rust_start_panic", "__rust_drop_panic", "__rust_foreign_exception", "__rust_alloc_error_handler",
];

/// `name`: with all its types. `path`: without them.
fn kind_of(name: &str, path: &str) -> Kind {
    let own = path.strip_prefix("__rustc::").unwrap_or(path);
    let has = |all: &[&str]| all.iter().any(|one| is_in(path, one));
    // The path of something in one of these modules, such as `std::sys::..::process::..`, anywhere in the name
    let talks_of = |top: &str, word: &str| {
        name.split(|one: char| !(one.is_alphanumeric() || one == '_' || one == ':')).filter(|one| is_in(one, top)).any(|one| word.is_empty() || one.split("::").any(|one| one == word))
    };
    let word = |one| Some(Needs::word(one).unwrap_or_default());
    let both = |one, two| Some(Needs::word(one).unwrap_or_default() | Needs::word(two).unwrap_or_default());
    let last = path.rsplit("::").next().unwrap_or("");
    let whole = if has(&["std::sys::random"]) {
        word("random") // it opens a file if the system has no random numbers of its own
    } else if has(&["std::env::args", "std::env::args_os", "std::env::Args", "std::env::ArgsOs", "std::sys::args"]) {
        word("arguments")
    } else if (is_in(path, "std::io::stdio::Stdin") || is_in(path, "std::io::stdio::StdinLock"))
        && matches!(last, "read" | "read_line" | "read_exact" | "read_to_end" | "read_to_string" | "read_vectored" | "fill_buf")
    {
        word("keyboard")
    } else if is_in(path, "std::process::exit") {
        word("exit")
    } else if (is_in(path, "std::thread") || is_in(path, "std::sys")) && last == "available_parallelism" {
        word("computer")
    } else if is_in(path, "std::thread::id") && last == "new" {
        Some(Needs::NOTHING)
    } else if (is_in(path, "std::sys::thread") || is_in(path, "std::sys::pal") && path.contains("::thread::")) && matches!(last, "new" | "join") && path.contains("::Thread::") {
        if last == "join" { both("threads", "waits") } else { word("threads") }
    } else if is_in(path, "std::sys") && path.contains("::thread::") && last == "set_name" || is_in(path, "std::thread") && last == "new_current" {
        // How a thread gets ready. Nobody outside notices any of that
        Some(Needs::NOTHING)
    } else if has(&["std::sync", "std::sys::sync", "std::thread"]) && ["wait", "wait_force", "park"].contains(&last) {
        word("waits") // until somebody else says so. Locks don't count
    } else if has(&["std::sys::sync", "std::thread"]) && ["wait_timeout", "wait_optional_timeout", "park_timeout"].contains(&last) {
        both("waits", "clock")
    } else if is_in(path, "std::process") || is_in(path, "std::sys") && path.contains("::process::") {
        match last {
            "output" | "status" | "wait" | "wait_with_output" => both("programs", "waits"),
            "spawn" | "exec" | "try_wait" | "do_exec" | "posix_spawn" => word("programs"),
            _ => None,
        }
    } else {
        None
    };
    let asker = if talks_of("std::io::stdio", "") || talks_of("std::sys", "stdio") {
        Asker::Terminal
    } else if talks_of("std::process", "") || talks_of("std::sys", "process") || talks_of("std::sys", "pipe") || talks_of("std::pipe", "") || talks_of("std::io::pipe", "") {
        Asker::Programs
    } else if talks_of("std::net", "") || talks_of("std::sys", "net") || talks_of("std::os", "net") {
        Asker::Network
    } else if talks_of("std::fs", "") || talks_of("std::sys", "fs") || talks_of("std::os", "fs") {
        Asker::Files
    } else {
        Asker::Anybody
    };
    Kind {
        crashes: has(&CRASHES) && !has(&NO_CRASHES) && !has(&HOOKS) || CRASHES_OF_THE_COMPILER.contains(&own) || path.ends_with("::debug_assert_fd_is_open"), whole, asker,
        aborts: is_in(path, "std::process::abort") || is_in(path, "std::sys") && path.ends_with("::abort_internal"),
        only_gives_up: ["std::sys::thread_local", "std::thread", "std::rt"].iter().any(|one| is_in(path, one)) || name.contains("::abort_on_dtor_unwind::"),
        prints: asker == Asker::Terminal || path.ends_with("::io::Write::write_fmt"),
        is_of_others: has(&HOOKS),
    }
}

#[derive(Default)]
struct Pieces {
    /// One for each section of each file, and behind those of a file its further names: the compiler keeps the same code only once, also if it's for
    /// a file in one place and for the network in another.
    names: Vec<String>,
    links: Vec<(u32, u32)>,
    /// What isn't in the same file, by name.
    outer: Vec<(u32, String)>,
    place: FxHashMap<String, u32>,
}

/// What functions of the library may get to, although they need nothing for it.
pub struct Ways {
    pub panicking: FxHashSet<Text>,
    /// The names in C that the library calls and hasn't got itself, or that any program may have a function of its own for.
    pub system: FxHashSet<Text>,
    folder: PathBuf,
    graph: OnceLock<Pieces>,
}

impl Ways {
    /// The functions of the library that may call one of these. What a crash does on its way isn't what the function does. Few projects ask for that, so the
    /// library is only read once more if one does.
    pub fn leading_to(&self, is_end: impl Fn(&str) -> bool) -> Vec<Text> {
        let pieces = self.graph.get_or_init(|| pieces(&self.folder, &mut BitcodeIndex::default()));
        let crashes = |path: &str| CRASHES.iter().any(|one| is_in(path, one)) && !NO_CRASHES.iter().any(|one| is_in(path, one));
        let mut found: FxHashSet<u32> = pieces.outer.iter().filter(|one| is_end(&one.1)).map(|one| one.0).chain(pieces.place.iter().filter(|one| is_end(one.0)).map(|one| *one.1)).collect();
        let mut above: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
        let outer = pieces.outer.iter().filter_map(|(from, name)| Some((*from, *pieces.place.get(name)?)));
        pieces.links.iter().copied().chain(outer).for_each(|(from, to)| above.entry(to).or_default().push(from));
        let mut todo: Vec<u32> = found.iter().copied().collect();
        while let Some(one) = todo.pop() {
            if !crashes(&path_of(&pieces.names[one as usize])) {
                todo.extend(above.get(&one).into_iter().flatten().copied().filter(|from| found.insert(*from)));
            }
        }
        pieces.place.iter().filter(|one| found.contains(one.1)).map(|one| one.0.as_str().into()).collect()
    }
}

fn system_names(pieces: &Pieces) -> FxHashSet<Text> {
    pieces.outer.iter().map(|one| &one.1).filter(|one| !one.starts_with("_R") && !one.starts_with("__rust") && !one.is_empty()).map(|one| one.as_str().into()).collect()
}

/// `folder`: where the toolchain has its `.rlib` files. Also builds the `.llvmbc` index for on-demand body loading.
pub fn read(folder: &Path) -> (FxHashMap<Text, Outside>, Ways, BitcodeIndex) {
    let mut bitcode = BitcodeIndex::default();
    let pieces = pieces(folder, &mut bitcode);
    let ways = Ways { panicking: panicking(&pieces), system: system_names(&pieces), folder: folder.to_path_buf(), graph: OnceLock::new() };
    (summed(pieces), ways, bitcode)
}

fn pieces(folder: &Path, bitcode: &mut BitcodeIndex) -> Pieces {
    let mut pieces = Pieces::default();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect();
    paths.sort();
    for one in paths {
        let name = one.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if name.ends_with(".rlib") && !["libtest-", "libproc_macro-", "libgetopts-", "libsysroot-", "librustc_driver", "libprofiler", "libpanic_abort-"].iter().any(|other| name.starts_with(other)) {
            let bytes = std::fs::read(&one).unwrap_or_default();
            // All of them: the compiler puts what several crates need, such as `RawVecInner::try_allocate_in`, into whichever it likes. Only `panic_abort`
            // has other bodies for what's in `panic_unwind`, too
            let at = bitcode.files.len();
            bitcode.files.push(one);
            archive(&bytes, &mut pieces, Some((&mut *bitcode, at)));
        }
    }
    pieces
}

/// Symbols defined by project-supplied static/shared C libraries (`-L`/`-l`/`-Clink-arg`).
pub fn foreign_defined(files: &[PathBuf]) -> FxHashSet<Text> {
    let mut pieces = Pieces::default();
    for path in files {
        let Ok(all) = std::fs::read(path) else { continue };
        if all.starts_with(b"!<arch>\n") {
            archive(&all, &mut pieces, None);
        } else if all.starts_with(b"\x7fELF") {
            object(&all, 0, &mut pieces, None);
        }
    }
    pieces.place.into_keys().map(Into::into).collect()
}

fn archive(all: &[u8], pieces: &mut Pieces, mut bc: Option<(&mut BitcodeIndex, usize)>) {
    let mut at = 8;
    while at + 60 <= all.len() {
        let size: usize = std::str::from_utf8(&all[at + 48..at + 58]).ok().and_then(|one| one.trim().parse().ok()).unwrap_or(usize::MAX / 2);
        let body_off = at + 60;
        let Some(body) = all.get(body_off..body_off + size) else { return };
        if body.starts_with(b"\x7fELF") {
            let sub = bc.as_mut().map(|(idx, f)| (&mut **idx, *f));
            object(body, body_off as u64, pieces, sub);
        }
        at += 60 + size + (size & 1);
    }
}

fn number(all: &[u8], at: usize, size: usize) -> usize {
    all.get(at..at + size).map_or(0, |one| one.iter().rev().fold(0, |sum, one| sum << 8 | *one as usize))
}

fn text_at(all: &[u8], at: usize) -> String {
    let rest = all.get(at..).unwrap_or(&[]);
    String::from_utf8_lossy(&rest[..memchr::memchr(0, rest).unwrap_or(0)]).into()
}

fn object(all: &[u8], archive_off: u64, pieces: &mut Pieces, bc: Option<(&mut BitcodeIndex, usize)>) {
    let first = pieces.names.len();
    let (heads, many, shstrndx) = (number(all, 40, 8), number(all, 60, 2), number(all, 62, 2));
    let head = |section: usize, at: usize, size: usize| number(all, heads + 64 * section + at, size);
    // Find `.llvmbc` section if indexing bitcode.
    let bc_loc = bc.as_ref().and_then(|(_, file_idx)| {
        if shstrndx >= many {
            return None;
        }
        let shstr = head(shstrndx, 24, 8);
        for sec in 0..many {
            let name_off = head(sec, 0, 4);
            if text_at(all, shstr + name_off) == ".llvmbc" {
                let off = head(sec, 24, 8) as u64;
                let sz = head(sec, 32, 8) as u64;
                if sz > 0 {
                    return Some(BitcodeLoc { file: *file_idx, offset: archive_off + off, size: sz });
                }
            }
        }
        None
    });
    pieces.names.resize(first + many, String::new());
    // a list of names: 24 bytes each, and their texts are in another section
    let Some(list) = (0..many).find(|one| head(*one, 4, 4) == 2 || head(*one, 4, 4) == 11) else { return };
    let (symbols, texts) = (head(list, 24, 8), head(head(list, 40, 4), 24, 8));
    let symbol = |at: usize| {
        let from = symbols + 24 * at;
        (text_at(all, texts + number(all, from, 4)), number(all, from + 4, 1), number(all, from + 6, 2))
    };
    let is_here = |section: usize| section > 0 && section < 0xff00;
    let mut bc_index = bc.map(|(idx, _)| idx);
    let mut further: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
    for (name, about, section) in (0..head(list, 32, 8) / 24).map(symbol).filter(|one| is_here(one.2)) {
        let mut at = first + section;
        if about & 15 == 2 && pieces.names[at].is_empty() {
            pieces.names[at] = name.clone();
        } else if about & 15 == 2 && pieces.names[at] != name {
            at = pieces.names.len();
            pieces.names.push(name.clone());
            further.entry(section).or_default().push(at);
        }
        if about >> 4 != 0 && !name.is_empty() {
            // functions, and what lies in memory: 1, or 6 if each thread has its own
            if matches!(about & 15, 1 | 2 | 6)
                && let (Some(loc), Some(idx)) = (bc_loc, bc_index.as_deref_mut())
            {
                idx.symbols.entry(name.as_str().into()).or_insert(loc);
            }
            pieces.place.entry(name).or_insert(at as u32);
        }
    }
    let none = vec![];
    for notes in (0..many).filter(|one| head(*one, 4, 4) == 4) {
        let about = head(notes, 44, 4);
        if head(about, 8, 8) & 2 == 0 {
            continue; // it isn't there while the program runs
        }
        for at in 0..head(notes, 32, 8) / 24 {
            let (name, _, section) = symbol(number(all, head(notes, 24, 8) + 24 * at + 12, 4));
            let to = further.get(&section).unwrap_or(&none).iter().copied().find(|one| pieces.names[*one] == name).unwrap_or(first + section);
            for &from in further.get(&about).unwrap_or(&none).iter().chain([&(first + about)]) {
                if is_here(section) { pieces.links.push((from as u32, to as u32)) } else { pieces.outer.push((from as u32, name.clone())) }
            }
        }
    }
}

/// A crash that gets to the function that others may have set, or that prints a message.
fn is_panic(path: &str) -> bool {
    CRASHES.iter().any(|one| is_in(path, one)) && !NO_CRASHES.iter().any(|one| is_in(path, one)) && !is_quiet(path)
}

/// Whatever panics in these doesn't count for whoever calls them. Some end the program, or nobody hears about it, or they have made sure of it just before, or
/// something has to be wrong with the machine: there's no more memory, or no more threads. A new thread catches its own panics, and only an unstable
/// `add_spawn_hook` puts something in front of it.
fn is_quiet(path: &str) -> bool {
    let is_any = |all: &[&str]| all.iter().any(|one| is_in(path, one));
    let last = path.rsplit("::").next().unwrap_or("");
    is_any(&["alloc::raw_vec", "alloc::alloc", "std::alloc", "std::io::stdio", "std::rt", "std::sys::thread", "std::sys::pal", "std::thread::spawnhook", "std::sync::mpmc::waker", "panic_unwind", "panic_abort", "core::unicode"])
        || is_any(&["core::panicking", "std::panicking", "std::panic"]) && ["nounwind", "cannot_unwind", "in_cleanup", "resume_unwind", "without_hook", "::cleanup"].iter().any(|one| path.contains(one))
        || is_any(&["std::sync::mpsc"]) && ["send", "try_send", "recv", "try_recv", "recv_timeout"].contains(&last)
        || is_any(&["std::thread"]) && last.starts_with("spawn")
        || is_any(&["core::slice::iter"]) && ["len", "size_hint"].contains(&last)
        || ["__rust_try", "str::to_lowercase", "str::to_uppercase"].contains(&path)
        || is_any(&["core::ptr::non_null"]) && ["sub_ptr", "offset_from_unsigned"].contains(&last)
        || is_number(path) && last == "from_str"
}

/// These have checks of their own that never fail. What they call for the project may still panic.
const SURE: [&str; 11] = [
    "core::slice::iter::Iter", "core::slice::iter::IterMut", "alloc::vec::spec_from_iter_nested", "alloc::vec::Vec::extend_trusted", "alloc::vec::Vec::from_iter", "alloc::vec::into_iter::IntoIter",
    "alloc::sync", "alloc::rcs::arc", "std::sync::mpmc", "std::sync::mpsc", "alloc::string::String::push",
];

/// The first ones never give the second ones anything that these would panic about. Others may.
const SURE_OF: [(&str, &str); 5] = [
    ("alloc::sync", "core::sync::atomic"), ("alloc::rcs::arc", "core::sync::atomic"), ("std::sync::poison", "core::sync::atomic"), ("std::sync::mpmc", "core::sync::atomic"), ("alloc::string::String::push", "core::char::methods"),
];

/// `is_end`: whether `one` is something that panics itself, or something ready-made that may.
fn is_sure(by: &str, one: &str, is_end: bool) -> bool {
    let path = path_of(by);
    is_end && SURE.iter().any(|one| is_in(&path, one)) || SURE_OF.iter().any(|(by, to)| is_in(&path, by) && is_in(&path_of(one), to))
}

/// Sorting panics if somebody compares in a way that can't be right. Here nobody compares but the library.
fn sorts_plainly(by: &str) -> bool {
    let whole = shown(by);
    let kind = whole.split("::<").nth(1).and_then(|one| one.split([',', '>']).next()).unwrap_or("");
    whole.starts_with("core::slice::sort::") && !whole.contains("{closure") && (is_number(kind) || ["char", "bool", "&str", "alloc::string::String"].contains(&kind))
}

/// Something that belongs to `u8` or `isize`.
fn is_number(path: &str) -> bool {
    let kind = path.split("::").next().unwrap_or("");
    ["usize", "isize"].contains(&kind) || kind.len() <= 4 && kind.starts_with(['u', 'i']) && kind.len() > 1 && kind[1..].bytes().all(|one| one.is_ascii_digit())
}

/// These get too big a number in a program with overflow checks, as every debug build is one.
fn may_overflow(name: &str) -> bool {
    let is_near = ["arith", "accum", "3abs", "3pow", "9next_"].iter().any(|one| name.contains(one));
    let whole = if is_near { shown(name) } else { return false };
    let path = path_of(name);
    is_number(&path) && (["::ops::arith::", "::iter::traits::accum::"].iter().any(|one| whole.contains(one)) || ["abs", "pow", "next_multiple_of", "next_power_of_two"].iter().any(|one| path.ends_with(&format!("::{one}"))))
}

/// The functions of the library that may panic.
fn panicking(pieces: &Pieces) -> FxHashSet<Text> {
    let paths: Vec<String> = pieces.names.iter().map(|one| path_of(one)).collect();
    let mut above: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    let outer = pieces.outer.iter().filter_map(|(from, name)| Some((*from, *pieces.place.get(name)?)));
    pieces.links.iter().copied().chain(outer).for_each(|(from, to)| above.entry(to).or_default().push(from));
    let mut todo: Vec<u32> = (0..paths.len() as u32).filter(|one| is_panic(&paths[*one as usize])).collect();
    let mut found: FxHashSet<u32> = todo.iter().copied().collect();
    while let Some(one) = todo.pop() {
        for &from in above.get(&one).into_iter().flatten() {
            if !is_quiet(&paths[from as usize]) && found.insert(from) {
                todo.push(from);
            }
        }
    }
    pieces.place.iter().filter(|one| found.contains(one.1)).map(|one| one.0.as_str().into()).collect()
}

/// Whoever catches a panic comes back after the message is out, or after somebody's own function has run instead (`std::panic::set_hook`).
/// `panicking`: what may panic in the library.
pub fn add_caught(table: &mut FxHashMap<Text, Outside>, units: &[Arc<Unit>], panicking: &FxHashSet<Text>) {
    let caught: Vec<&Text> = units.iter().flat_map(|unit| &unit.symbols).map(|one| &one.name).filter(|one| one.starts_with(super::units::CAUGHT)).collect();
    if caught.is_empty() {
        return;
    }
    let index = Index::new(units.to_vec());
    let is_one = |name: &&Text| panicking.contains(*name) || (name.contains("panicking") || name.contains("_failed")) && is_panic(&path_of(name));
    // Dropping what somebody else has thrown does whatever that does, and that has been said there
    let is_drop = |name: &Text| name.contains("drop_") && ["core::ptr::drop_in_place", "core::ptr::drop_glue"].contains(&&*path_of(name));
    let unknown: Vec<&Text> = index.calling_unknown().filter(|one| !is_drop(one) && !(one.contains("rust_try") && is_quiet(&path_of(one)))).chain(index.calculating()).collect();
    let counts = |by: &Text, one: &Text| {
        let may_be = ["5slice4iter", "spec_from_iter", "extend_trusted", "9from_iter", "9into_iter", "5alloc4sync", "3rcs3arc", "4mpmc", "4mpsc", "6poison", "4push"].iter().any(|word| by.contains(word));
        let is_checked = may_be && is_sure(by, one, is_one(&one));
        let is_lock = by.contains("6unwrap") && by.contains("4mpmc") && shown(by).contains("MutexGuard<std::sync::mpmc::"); // nobody else can get at these locks
        !is_checked && !is_lock && !(by.contains("5slice4sort") && sorts_plainly(by)) && !(["spawn", "from_str", "rust_try", "cleanup", "unicode", "len", "size_hint", "4mpsc", "4mpmc", "sub_ptr", "offset_from"].iter().any(|word| by.contains(word)) && is_quiet(&path_of(by)))
    };
    let mut may_panic = index.leading_to(index.named().filter(|one| is_one(one) || may_overflow(one)).chain(unknown.iter().copied()), counts);
    may_panic.extend(unknown);
    for name in caught {
        let catches: Text = name[super::units::CAUGHT.len()..].into();
        // `scope` throws it again, and what the last one to drop the answer of a thread does is to end the program
        let is_again = ["std::thread::scoped::scope<", "::Packet<"].iter().any(|one| shown(&catches).split("AssertUnwindSafe<").nth(1).is_some_and(|by| by.trim_start_matches('<').starts_with("std::thread::") && by.contains(one) && !by.contains("spawn_unchecked")));
        let runs = index.naming(&catches).iter().flat_map(|one| index.names_in(one)).filter(|one| path_of(one).ends_with("::do_call"));
        let is_so = !is_again && runs.into_iter().any(|one| may_panic.contains(&one));
        let open = is_so.then(|| "catches a panic: before that its message gets printed, or whatever others have set for it runs".into());
        table.insert(name.clone(), Outside { open, calls_handed: false, does: Does::Nothing, ..Outside::default() });
    }
}

fn summed(pieces: Pieces) -> FxHashMap<Text, Outside> {
    let paths: Vec<String> = pieces.names.iter().map(|one| path_of(one)).collect();
    let kinds: Vec<Kind> = std::iter::zip(&pieces.names, &paths).map(|(name, path)| kind_of(&shown(name), path)).collect();
    let mut needs: Vec<Needs> = kinds.iter().map(|one| one.whole.unwrap_or_default()).collect();
    let mut open: Vec<Option<Text>> = kinds.iter().map(|one| one.is_of_others.then(|| "works with a function that others have set".into())).collect();
    let is_closed = |one: u32| kinds[one as usize].crashes || kinds[one as usize].whole.is_some();
    let mut links: Vec<(u32, u32)> = pieces.links;
    for (from, name) in pieces.outer.iter().filter(|one| !is_closed(one.0) && !one.1.is_empty()) {
        if let Some(to) = pieces.place.get(name) {
            links.push((*from, *to));
        } else if does(name).is_none() && !CRASHES_OF_THE_COMPILER.contains(&path_of(name).trim_start_matches("__rustc::")) {
            match system::need(name, kinds[*from as usize].asker, true) {
                Some(more) => needs[*from as usize] |= more,
                None => drop(open[*from as usize].get_or_insert_with(|| format!("calls `{}`, and nobody here knows what that is for", shown(name)).into())),
            }
        }
    }
    links.retain(|(from, to)| {
        let (a, b) = (&kinds[*from as usize], &kinds[*to as usize]);
        let gives_up = b.aborts && !a.aborts || a.only_gives_up && b.prints;
        from != to && !is_closed(*from) && !b.crashes && !gives_up
    });
    links.sort_unstable();
    links.dedup();
    let mut has_changed = true;
    while std::mem::take(&mut has_changed) {
        for &(from, to) in &links {
            let more = needs[from as usize] | needs[to as usize];
            if more != needs[from as usize] || open[from as usize].is_none() && open[to as usize].is_some() {
                needs[from as usize] = more;
                open[from as usize] = open[from as usize].take().or(open[to as usize].clone());
                has_changed = true;
            }
        }
    }
    let mut table = FxHashMap::default();
    // What bodies of the library call for memory, even if nothing in the project does
    for (_, name) in &pieces.outer {
        if let Some(does) = does(name) {
            table.entry(name.as_str().into()).or_insert(Outside { does, ..Outside::default() });
        }
    }
    for (name, at) in pieces.place {
        let at = at as usize;
        let path = &paths[at];
        // Gives whoever catches a crash what was thrown, or asks whether this thread is unwinding: neither is known from globals
        let answers = is_in(path, "std::panicking") && path.ends_with("::cleanup") || is_panicking_check(path);
        let does = if kinds[at].crashes { Does::Crashes } else if answers { Does::Answers } else { does(&name).unwrap_or(Does::Anything) };
        let no_handed = is_in(path, "std::sys::sync::rwlock")
            || is_in(path, "std::sys::sync::mutex")
            || is_in(path, "std::sys::sync::condvar")
            || is_in(path, "std::sys::thread_parking")
            || is_in(path, "std::sys::pal") && path.contains("::futex::")
            || is_in(path, "std::time")
            || is_in(path, "std::sync::poison::Flag")
            || is_in(path, "alloc::raw_vec::RawVecInner")
            || is_list_of_bytes(&shown(&name));
        // Nobody can see here which of them call what they're handed, so all of them may unless known not to
        let one = Outside { needs: needs[at], open: open[at].clone(), calls_handed: does == Does::Anything && !no_handed, does, ..Outside::default() };
        table.insert(name.into(), one);
    }
    for one in ["llvm.memcpy", "memcpy", "memmove", "memset", "bcmp", "memcmp", "strlen"] {
        table.entry(one.into()).or_insert(Outside { does: if one.ends_with("cmp") { Does::ComparesBytes } else { Does::Anything }, ..Outside::default() });
    }
    table
}

/// Names in the compiled project that mean something special, or that the library doesn't define: the compiler's own, or the system's.
/// `foreign`: symbols defined by the project's own C libraries, which must not be mistaken for libc.
pub fn add_strange(table: &mut FxHashMap<Text, Outside>, name: &Text, foreign: &FxHashSet<Text>) {
    if &**name == QUIET {
        table.insert(name.clone(), Outside { calls_handed: false, does: Does::Anything, ..Outside::default() });
    }
    if name.contains("unreachable_unchecked") && path_of(name) == "core::hint::unreachable_unchecked" {
        table.insert(name.clone(), Outside { does: Does::Undefined, ..Outside::default() });
    }
    if table.contains_key(name) || foreign.contains(name) {
        return;
    }
    let does = does(name);
    // Most of them are the project's own functions in another piece, and none of those is the system's
    if does.is_none() && name.starts_with("_R") {
        return;
    }
    let is_intrinsic = name.starts_with("llvm.");
    let open = ["signal", "sigaction", "pthread_getspecific"].contains(&&**name).then(|| "gives back something that others have set".into());
    match does.as_ref().map(|_| Needs::NOTHING).or(system::need(name, Asker::Anybody, false)) {
        Some(needs) => drop(table.insert(name.clone(), Outside { needs, calls_handed: does.is_none() && !is_intrinsic, does: does.unwrap_or_default(), open, ..Outside::default() })),
        None => {}
    }
}

/// Stands for what the library does for its own threads: `std::env::var_os("RUST_MIN_STACK")` when one begins.
pub const QUIET: &str = "holds::quiet";

/// True if this source file belongs to Rust's own standard library.
pub fn is_std_file(file: &str) -> bool {
    file.starts_with("/rustc/") || file.starts_with("library/")
}

/// Overrides for monomorphized functions of Rust's own library (verified by their `/rustc/` source path, never by name alone).
pub fn add_std_override(table: &mut FxHashMap<Text, Outside>, name: &Text, file: &str) {
    let may_be = ["mpsc", "mpmc", "thread_local", "panicking", "panic_count"].iter().any(|one| name.contains(one));
    if !may_be || !is_std_file(file) {
        return;
    }
    let path = path_of(name);
    let last = path.rsplit("::").next().unwrap_or("");
    if is_in(&path, "std::sync::mpsc") || is_in(&path, "std::sync::mpmc") {
        let needs = match last {
            // There's always room in a channel without a limit
            "send" if path == "std::sync::mpsc::Sender::send" => Needs::NOTHING,
            "send" | "recv" => Needs::word("waits").unwrap(),
            "try_send" | "try_recv" => Needs::NOTHING,
            "recv_timeout" | "recv_deadline" | "send_timeout" | "send_deadline" => Needs::word("clock").unwrap() | Needs::word("waits").unwrap(),
            _ => return,
        };
        table.insert(name.clone(), Outside { needs, ..Outside::default() });
    } else if is_in(&path, "std::sys::thread_local") && (last == "abort" || path.contains("DtorUnwindGuard")) {
        table.insert(name.clone(), Outside { does: Does::Crashes, ..Outside::default() });
    } else if is_panicking_check(&path) {
        // Whether this thread is currently unwinding isn't tracked in the panic counter global
        table.insert(name.clone(), Outside { does: Does::Answers, ..Outside::default() });
    }
}

fn is_panicking_check(path: &str) -> bool {
    matches!(path, "std::thread::panicking" | "std::thread::functions::panicking" | "std::panicking::panicking") || is_in(path, "std::panicking::panic_count")
}

/// The compiler's names for getting memory. They may stand with a crate of their own in front.
pub fn does(symbol: &str) -> Option<Does> {
    let name = if symbol.starts_with("__rust_") { symbol.into() } else if symbol.contains("___rustc") { path_of(symbol) } else { return None };
    Some(match name.trim_start_matches("__rustc::") {
        "__rust_alloc" => Does::Room { size: 0, is_zero: false, may_fail: true },
        "__rust_alloc_zeroed" => Does::Room { size: 0, is_zero: true, may_fail: true },
        "__rust_realloc" => Does::Resizes { at: 0, size: 3, may_fail: true },
        "__rust_dealloc" => Does::Frees(0),
        "__rust_no_alloc_shim_is_unstable" | "__rust_no_alloc_shim_is_unstable_v2" => Does::Nothing,
        _ => return None,
    })
}

/// A panic brings along a text, unless somebody has thrown something else with `panic_any`, `resume_unwind` or an old `panic!(x)`.
pub fn crashes_plainly(symbol: &str) -> bool {
    let path = path_of(symbol);
    let is_in = |what: &str| path.starts_with(what);
    is_in("core::") || is_in("alloc::") || is_in("std::") && !["std::panicking::", "std::panic::", "std::rt::"].into_iter().any(is_in)
}
