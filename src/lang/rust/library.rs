//! What each function of Rust's own library needs. That follows from its compiled files (`.rlib`, ELF for x86-64): each function has a section of its
//! own there, and a list of all the names that it mentions. Whoever mentions something may call it.

use super::super::{Calls, Does, Gets, Has, Items, Keeps, List, Outside, Runs, Writes};
use super::bodies::{BitcodeIndex, BitcodeLoc};
use super::build::MADE;
use super::system::{self, Asker};
use super::list::Index;
use super::room;
use super::told::{Line, Lines};
use super::units::DEBUG;
use crate::core::check::Clock;
use crate::core::form::{Text, Type, Unit};
use crate::core::words::Needs;
use crate::lang::walk;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// How a name is written: `std::fs::File::open` for `<std::fs::File>::open` and `<std::fs::File as Read>::read`, without what stands in angles.
///
/// The tables ask for the same names again and again, for each that leads to another one, and reading a long name takes longer than all the rest of that. So they stay here.
pub fn path_of(symbol: &str) -> String {
    const MOST: usize = 20_000;
    static KNOWN: [Mutex<FxHashMap<Box<str>, Box<str>>>; 64] = [const { Mutex::new(FxHashMap::with_hasher(FxBuildHasher)) }; 64];
    let known = || KNOWN[(FxBuildHasher.hash_one(symbol) >> 32) as usize % KNOWN.len()].lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(path) = known().get(symbol) {
        return path.to_string();
    }
    let path = path_in(symbol);
    let mut all = known();
    // Whoever serves a project all day sees many names that never come back
    if all.len() >= MOST {
        all.clear();
    }
    all.insert(symbol.into(), path.as_str().into());
    path
}

fn path_in(symbol: &str) -> String {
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

pub fn without_angles(text: &str) -> String {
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
    let symbol = super::units::plain_name(symbol.strip_prefix(DEBUG).unwrap_or(symbol));
    // A name of ours can stand around one from the debug build
    let symbol = symbol.strip_prefix(DEBUG).unwrap_or(symbol);
    format!("{:#}", rustc_demangle::demangle(symbol))
}

/// Does this path begin with that one? Only whole words count.
fn is_in(path: &str, what: &str) -> bool {
    path.strip_prefix(what).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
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
    /// What time it is can come out of this one. Whoever else in the library looks at a clock only wants to know when it has waited long enough.
    tells_time: bool,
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
    } else if has(&["std::sync", "std::sys::sync", "std::thread"]) && ["wait", "wait_force", "park", "wait_timeout", "wait_optional_timeout", "park_timeout"].contains(&last) {
        word("waits") // until somebody else says so, or for some time. Locks don't count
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
        // `name`: what `get_or_init(Instant::now)` becomes gives back the time, too
        tells_time: !is_in(path, "std") || talks_of("std::time", "") || talks_of("std::sys", "time"),
    }
}

#[derive(Default, Clone)]
struct Pieces {
    /// One for each section of each file, and behind those of a file its further names: the compiler keeps the same code only once, also if it's for
    /// a file in one place and for the network in another.
    names: Vec<String>,
    links: Vec<(u32, u32)>,
    /// What isn't in the same file, by name.
    outer: Vec<(u32, String)>,
    place: FxHashMap<String, u32>,
    /// Those that call something of which only the running program knows what it is.
    calling_unknown: Vec<u32>,
    /// Sections with data in them, and no address of anything at the start: the linker would have to put that in, and here it has nothing to do. `true`: nobody can write there either.
    plain: FxHashMap<u32, bool>,
    /// Of those in `calling_unknown`: the whole section has one single call through memory, to the function that lies so many bytes behind what a register says. What's in a register itself doesn't count.
    calls_behind: FxHashMap<u32, u8>,
    made_by: Option<Text>,
}

/// What functions of the library may get to, although they need nothing for it.
pub struct Ways {
    pub panicking: FxHashSet<Text>,
    /// These get to a call of which only the running program knows where it leads, such as one for something `dyn`.
    pub calling_unknown: FxHashSet<Text>,
    /// The names in C that the library calls and hasn't got itself, or that any program may have a function of its own for.
    pub system: FxHashSet<Text>,
    /// See `listed::made_by`.
    pub made_by: Option<Text>,
    graph: Pieces,
    /// In there: who calls each of them.
    above: OnceLock<FxHashMap<u32, Vec<u32>>>,
}

impl Ways {
    /// The functions of the library that may call one of these. What a crash does on its way isn't what the function does.
    pub fn leading_to(&self, is_end: impl Fn(&str) -> bool) -> Vec<Text> {
        let pieces = &self.graph;
        let crashes = |path: &str| CRASHES.iter().any(|one| is_in(path, one)) && !NO_CRASHES.iter().any(|one| is_in(path, one));
        let mut found: FxHashSet<u32> = pieces.outer.iter().filter(|one| is_end(&one.1)).map(|one| one.0).chain(pieces.place.iter().filter(|one| is_end(one.0)).map(|one| *one.1)).collect();
        let above = self.above.get_or_init(|| {
            let mut above: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
            let outer = pieces.outer.iter().filter_map(|(from, name)| Some((*from, *pieces.place.get(name)?)));
            pieces.links.iter().copied().chain(outer).for_each(|(from, to)| above.entry(to).or_default().push(from));
            above
        });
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
    let ways = Ways { panicking: panicking(&pieces), calling_unknown: calling_unknown(&pieces), system: system_names(&pieces), made_by: pieces.made_by.clone(), graph: pieces.clone(), above: OnceLock::new() };
    (summed(pieces), ways, bitcode)
}

fn pieces(folder: &Path, bitcode: &mut BitcodeIndex) -> Pieces {
    let mut pieces = Pieces::default();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect();
    paths.sort();
    for one in paths {
        let name = one.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if name.ends_with(".rlib") && !["libproc_macro-", "libsysroot-", "librustc_driver", "libprofiler", "libpanic_abort-"].iter().any(|other| name.starts_with(other)) {
            let bytes = walk::read_up_to(&one, MADE).unwrap_or_default();
            // All of them: the compiler puts what several crates need, such as `RawVecInner::try_allocate_in`, into whichever it likes. Only `panic_abort`
            // has other bodies for what's in `panic_unwind`, too
            let at = bitcode.files.len();
            bitcode.files.push(one);
            if name.starts_with("libstd-") {
                pieces.made_by = super::listed::made_by(&bytes);
            }
            archive(&bytes, &mut pieces, Some((&mut *bitcode, at)));
        }
    }
    pieces
}

/// Symbols defined by project-supplied static/shared C libraries (`-L`/`-l`/`-Clink-arg`).
pub fn foreign_defined(files: &[PathBuf]) -> FxHashSet<Text> {
    let mut pieces = Pieces::default();
    for path in files {
        // What nobody gets to the end of, no linker does either
        let Ok(all) = walk::read_up_to(path, MADE) else { continue };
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

/// Is this a library that a program only loads when it begins?
pub fn is_shared(all: &[u8]) -> bool {
    all.starts_with(b"\x7fELF") && number(all, 16, 2) == 3
}

/// Its sections, and how many bytes each of them has.
pub fn sections(all: &[u8]) -> Vec<(String, usize)> {
    let (heads, many, names) = (number(all, 40, 8), number(all, 60, 2), number(all, 62, 2));
    let head = |section: usize, at: usize, size: usize| number(all, heads + 64 * section + at, size);
    (0..many).map(|one| (text_at(all, head(names, 24, 8) + head(one, 0, 4)), head(one, 32, 8))).collect()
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
    // 4, 9 and the long one: all the ways to tell the linker where an address belongs, and `44` says in which section
    let has_address: FxHashSet<usize> = (0..many).filter(|one| matches!(head(*one, 4, 4), 4 | 9 | 0x4000_0014)).map(|one| head(one, 44, 4)).collect();
    // 2: it's there while the program runs, 4: it's code, 1: somebody may write there
    let is_plain = |one: &usize| head(*one, 8, 8) & (2 | 4) == 2 && !has_address.contains(one);
    pieces.plain.extend((0..many).filter(is_plain).map(|one| ((first + one) as u32, head(one, 8, 8) & 1 == 0)));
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
    for section in (0..many).filter(|one| head(*one, 8, 8) & 4 != 0) {
        let (at, size) = (head(section, 24, 8), head(section, 32, 8));
        if all.get(at..at + size).is_some_and(calls_unknown) {
            let those = || further.get(&section).into_iter().flatten().copied().chain([first + section]).map(|one| one as u32);
            pieces.calling_unknown.extend(those());
            if let Some(far) = only_behind(&all[at..at + size]) {
                pieces.calls_behind.extend(those().map(|one| (one, far)));
            }
        }
    }
    let none = vec![];
    for notes in (0..many).filter(|one| head(*one, 4, 4) == 4) {
        let about = head(notes, 44, 4);
        if head(about, 8, 8) & 2 == 0 {
            continue; // it isn't there while the program runs
        }
        for at in 0..head(notes, 32, 8) / 24 {
            let note = head(notes, 24, 8) + 24 * at;
            let (name, _, section) = symbol(number(all, note + 12, 4));
            // `call *NAME(%rip)`. 9, 41 and 42: NAME stands in the list of names. Otherwise it's a variable, and what's in there may have changed
            let place = head(about, 24, 8) + number(all, note, 8);
            if head(about, 8, 8) & 4 != 0 && !matches!(number(all, note + 8, 4), 9 | 41 | 42) && matches!(all.get(place - 2..place), Some([0xff, 0x15 | 0x25])) {
                pieces.calling_unknown.extend(further.get(&about).into_iter().flatten().copied().chain([first + about]).map(|one| one as u32));
            }
            let to = further.get(&section).unwrap_or(&none).iter().copied().find(|one| pieces.names[*one] == name).unwrap_or(first + section);
            for &from in further.get(&about).unwrap_or(&none).iter().chain([&(first + about)]) {
                if is_here(section) { pieces.links.push((from as u32, to as u32)) } else { pieces.outer.push((from as u32, name.clone())) }
            }
        }
    }
}

/// `call *0x18(%rax)`, or a jump like that at the end of a function. The bytes may also be part of something else, and that's fine: it's never one too few.
/// With an address of its own (`5` below) it's a name from the list of names. `add %rcx,%rax; jmp *%rax` is a `match` with a table.
fn calls_unknown(code: &[u8]) -> bool {
    memchr::memchr_iter(0xff, code).any(|at| {
        let Some(&how) = code.get(at + 1) else { return false };
        let is_match = || {
            let is_high = at > 0 && code[at - 1] == 0x41;
            let before = &code[..at - is_high as usize];
            how >> 6 == 3 && before.last_chunk().is_some_and(|[wide, add, to]| wide & 0xfa == 0x48 && (wide & 1 == 1) == is_high && *add == 1 && to >> 6 == 3 && to & 7 == how & 7)
        };
        [2, 4].contains(&(how >> 3 & 7)) && how & 0xc7 != 5 && !(how >> 3 & 7 == 4 && is_match())
    })
}

/// `call *0x20(%rax)`, and no other one through memory: how far behind. As in `calls_unknown`, bytes that only look like one count as well, and then it's None.
fn only_behind(code: &[u8]) -> Option<u8> {
    let mut found = None;
    for at in memchr::memchr_iter(0xff, code) {
        let Some(&how) = code.get(at + 1) else { continue };
        // 3: what's in the register itself. 1: one byte says how far behind, and with 4 there's another byte in front of that
        match how >> 6 {
            _ if ![2, 4].contains(&(how >> 3 & 7)) || how & 0xc7 == 5 => {}
            3 => {}
            1 => {
                let far = *code.get(at + 2 + (how & 7 == 4) as usize)?;
                if found.replace(far).is_some_and(|other| other != far) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    found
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
    is_any(&["alloc::raw_vec", "alloc::alloc", "std::alloc", "std::io::stdio", "std::rt", "std::sys::thread", "std::sys::pal", "std::sys::io::error", "std::sys::sync::futex", "std::thread::spawnhook", "std::sync::mpmc::waker", "panic_unwind", "panic_abort", "core::unicode"])
        || is_any(&["core::panicking", "std::panicking", "std::panic"]) && ["nounwind", "cannot_unwind", "in_cleanup", "resume_unwind", "without_hook", "::cleanup"].iter().any(|one| path.contains(one))
        || is_any(&["std::sync::mpsc"]) && ["send", "try_send", "recv", "try_recv", "recv_timeout"].contains(&last)
        || is_any(&["std::thread"]) && last.starts_with("spawn")
        || is_any(&["std::thread::Packet", "std::thread::lifecycle::Packet"]) && last == "drop"
        || is_any(&["core::slice::iter"]) && ["len", "size_hint"].contains(&last)
        || ["__rust_try", "str::to_lowercase", "str::to_uppercase", "std::time::Instant::now", "std::time::SystemTime::now"].contains(&path)
        || is_any(&["core::ptr::non_null"]) && ["sub_ptr", "offset_from_unsigned"].contains(&last)
        || is_number(path) && last == "from_str"
}

/// These have checks of their own that never fail. What they call for the project may still panic.
const SURE: [&str; 13] = [
    "core::slice::iter::Iter", "core::slice::iter::IterMut", "alloc::vec::spec_from_iter_nested", "alloc::vec::Vec::extend_trusted", "alloc::vec::Vec::from_iter", "alloc::vec::into_iter::IntoIter",
    "alloc::sync", "alloc::rcs::arc", "std::sync::mpmc", "std::sync::mpsc", "alloc::string::String::push", "std::io::error::repr_bitpacked", "core::io::error::repr",
];

/// The first ones never give the second ones anything that these would panic about. Others may.
const SURE_OF: [(&str, &str); 4] = [("alloc", "core::sync::atomic"), ("std", "core::sync::atomic"), ("core::io::error", "core::sync::atomic"), ("alloc::string::String::push", "core::char::methods")];

/// `is_end`: whether `one` is something that panics itself, or something ready-made that may.
fn is_sure(by: &str, one: &str, is_end: bool) -> bool {
    let path = path_of(by);
    // `encode_utf8(&mut [0; 4])` in the one that all those have who write none of their own
    let writes_char = || by.contains("10write_char") && super::units::is_default(by) && is_in(&path_of(one), "core::char::methods");
    // Only somebody's own `write` could say that it has written more than it got
    let writes_all = || is_end && by.contains("9write_all") && super::units::is_default(by) && ["std", "alloc", "core"].iter().any(|one| is_in(&path, one));
    writes_char() || writes_all() || is_end && SURE.iter().any(|one| is_in(&path, one)) || SURE_OF.iter().any(|(by, to)| is_in(&path, by) && is_in(&path_of(one), to))
}

/// Sorting panics if somebody compares in a way that can't be right. Here nobody compares but the library.
fn sorts_plainly(by: &str) -> bool {
    let whole = shown(by);
    let kind = whole.split("::<").nth(1).and_then(|one| one.split([',', '>']).next()).unwrap_or("");
    whole.starts_with("core::slice::sort::") && !whole.contains("{closure") && (is_number(kind) || ["char", "bool", "&str", "alloc::string::String"].contains(&kind))
}

/// Something that belongs to `u8` or `isize`.
pub fn is_number(path: &str) -> bool {
    let kind = path.split("::").next().unwrap_or("");
    ["usize", "isize"].contains(&kind) || kind.len() <= 4 && kind.starts_with(['u', 'i']) && kind.len() > 1 && kind[1..].bytes().all(|one| one.is_ascii_digit())
}

/// These get too big a number in a program with overflow checks, as every debug build is one. In the library they're marked with
/// `#[rustc_inherit_overflow_checks]`, and `what_may_overflow_is_known` asks the compiler for them. What only adds one for each step (`enumerate`, `count`,
/// `position`) would need centuries to get there.
fn may_overflow(name: &str) -> bool {
    if !["arith", "accum", "abs", "pow", "next_", "3bit", "4Step"].iter().any(|one| name.contains(one)) {
        return false;
    }
    let path = path_of(name);
    let last = path.rsplit("::").next().unwrap_or("");
    let of = |all: &[&str]| all.iter().any(|one| shown(name).contains(one));
    is_number(&path)
        && (of(&["::ops::arith::", "::iter::traits::accum::", "::ops::bit::Shl", "::ops::bit::Shr"]) || of(&["::iter::range::Step"]) && ["forward", "backward"].contains(&last)
            || ["abs", "pow", "next_multiple_of", "next_power_of_two"].contains(&last))
}

/// The functions of the library that may panic by themselves.
fn panicking(pieces: &Pieces) -> FxHashSet<Text> {
    // How the library shows its own types is right. What it calls there for others counts by itself, see `calling_unknown`. But a width can be too big (`rt`)
    let shows = |path: &str| path.ends_with("::fmt") || is_in(path, "core::fmt") && !is_in(path, "core::fmt::rt") || only_shows(path);
    leading_to(pieces, |path, _| is_panic(path), |path| !is_quiet(path) && !shows(path))
}

/// These only panic if a `fmt` does that, or if it says that something is wrong when nothing is: `x.to_string()`, `format!`, `write!` into something of `std::io`.
fn only_shows(path: &str) -> bool {
    ["alloc::fmt::format", "std::io::default_write_fmt", "std::io::Write::write_fmt"].iter().any(|one| is_in(path, one)) || path.ends_with("::spec_to_string") || path.ends_with("::write_fmt")
}

/// Nobody can hand these anything `dyn`: what they call that way is the system, by an address in a register. Looked up in the library's text (1.97), where among
/// all of `std::sys` only `Once::call` and what begins a thread or a program take something of the project. Since 1.100 an `io::Error` is in `core`, and asks
/// the system by a table (`OsFunctions`) that only `std` can set.
const ONLY_THE_SYSTEM: [&str; 15] = [
    "core::io::error::Error::is_interrupted", "core::io::error::Error::kind",
    "std::sys::sync::mutex", "std::sys::sync::rwlock", "std::sys::sync::condvar", "std::sys::thread_parking", "std::sys::fs", "std::sys::net", "std::sys::paths",
    "std::fs", "std::env", "std::net", "std::os", "std::thread::thread", "std::sync::barrier",
];

fn calling_unknown(pieces: &Pieces) -> FxHashSet<Text> {
    let all: FxHashSet<u32> = pieces.calling_unknown.iter().copied().collect();
    // Nobody hears about it if printing fails, but what gets printed there may be the project's own, and has its own way to say it
    let counts = |path: &str| (!is_quiet(path) || is_in(path, "std::io::stdio")) && !CRASHES.iter().any(|one| is_in(path, one)) && (path.ends_with("::fmt") || !ONLY_THE_SYSTEM.iter().any(|one| is_in(path, one)));
    leading_to(pieces, |path, one| all.contains(&one) && counts(path), counts)
}

/// `counts`: whether it says anything about a function that it names one of these.
fn leading_to(pieces: &Pieces, is_end: impl Fn(&str, u32) -> bool, counts: impl Fn(&str) -> bool) -> FxHashSet<Text> {
    let paths: Vec<String> = pieces.names.iter().map(|one| path_of(one)).collect();
    let mut above: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    let outer = pieces.outer.iter().filter_map(|(from, name)| Some((*from, *pieces.place.get(name)?)));
    pieces.links.iter().copied().chain(outer).for_each(|(from, to)| above.entry(to).or_default().push(from));
    let mut todo: Vec<u32> = (0..paths.len() as u32).filter(|one| is_end(&paths[*one as usize], *one)).collect();
    let mut found: FxHashSet<u32> = todo.iter().copied().collect();
    while let Some(one) = todo.pop() {
        for &from in above.get(&one).into_iter().flatten() {
            if counts(&paths[from as usize]) && found.insert(from) {
                todo.push(from);
            }
        }
    }
    pieces.place.iter().filter(|one| found.contains(one.1)).map(|one| one.0.as_str().into()).collect()
}

/// Whoever catches a panic comes back after the message is out, or after somebody's own function has run instead (`std::panic::set_hook`).
///
/// Printing only panics if nobody can take what's printed, as with a full disk or behind `| head`. The panic's message is one more thing that's printed then,
/// unless the project has set something else. Gives the functions that catch such a panic and no other one.
pub fn add_caught(table: &mut FxHashMap<Text, Outside>, units: &[Arc<Unit>], ways: &Ways, sizes: impl FnOnce() -> room::Sizes) -> Vec<Text> {
    let panicking = &ways.panicking;
    let caught: Vec<&Text> = units.iter().flat_map(|unit| &unit.symbols).map(|one| &one.name).filter(|one| one.starts_with(super::units::CAUGHT)).collect();
    if caught.is_empty() {
        return vec![];
    }
    let mut clock = Clock::new();
    let (index, sizes) = (Index::new(units.to_vec()), sizes());
    clock.say_from(100, "        where each name stands");
    let is_one = |name: &&Text| panicking.contains(*name) || (name.contains("panicking") || name.contains("_failed")) && is_panic(&path_of(name));
    let is_drop = |name: &Text| name.contains("drop_") && ["core::ptr::drop_in_place", "core::ptr::drop_glue"].contains(&&*path_of(name));
    // Dropping something `dyn` runs what a table says, and that may be any of those that a table here has. The library also calls out of tables: in 1.101, an
    // `io::Error` with something of the project in it drops that where nobody sees its body
    let (dropping, unknown): (Vec<&Text>, Vec<&Text>) = index.calling_unknown().filter(|one| !(one.contains("rust_try") && is_quiet(&path_of(one)) || one.contains("2io5error") && ONLY_THE_SYSTEM.iter().any(|of| is_in(&path_of(one), of)))).partition(|one| is_drop(one));
    // What gets shown goes to a `dyn Write`, and that one comes out of a table that's here, or out of one of the library's own
    let writes = |one: &&Text| one.contains("3fmt") && is_in(&path_of(one), "core::fmt") && index.is_std(one);
    let (mut writing, unknown): (Vec<&Text>, Vec<&Text>) = unknown.into_iter().partition(writes);
    let unknown: Vec<&Text> = unknown.into_iter().chain(index.calculating()).chain(index.asking_for_room(&sizes)).collect();
    // A name with a 0 in it panics where the thread begins. `std::thread::spawn` gets there as well, but without a name, and `is_quiet` leaves that out.
    // What runs in the new thread stands in closures of these in 1.85 and 1.86, and knows nothing of that
    let begins = |path: &str| path.strip_prefix("std::thread::").and_then(|one| one.strip_prefix("Builder::").or(one.strip_prefix("builder::Builder::"))).is_some_and(|one| ["spawn", "spawn_scoped", "spawn_unchecked"].contains(&one));
    let is_named = |one: &Text| one.contains("Builder") && begins(&path_of(one));
    let is_shower = |one: &Text| ["6format", "write_fmt", "to_string"].iter().any(|word| one.contains(word)) && only_shows(&path_of(one)) && index.is_std(one);
    let is_failure = |one: &Text| ["6expect", "6unwrap", "_failed", "panic"].iter().any(|word| one.contains(word));
    let is_run = |one: &Text| (one.contains("7do_call") || one.contains("8do_catch")) && path_of(one).starts_with("std::panicking::");
    let counts = |by: &Text, one: &Text| {
        // What panics in there doesn't get out: the function that begins a thread doesn't panic, whatever the thread does. In 1.85 and 1.86, what runs there has
        // tables in the project's own pieces, and the hooks that it can have only a nightly can set
        let is_begun = one.contains("spawn_unchecked_") && { let path = path_of(one); path.starts_with("std::thread::Builder::") && path.ends_with("::spawn_unchecked_::{closure#1}") };
        if is_shower(by) && is_failure(one) || is_run(one) || is_begun || one.contains("9spawnhook") {
            return false;
        }
        let may_be = ["5slice4iter", "spec_from_iter", "extend_trusted", "9from_iter", "9into_iter", "5alloc4sync", "3rcs3arc", "4mpmc", "4mpsc", "6poison", "4push", "11decode_repr", "10write_char", "9write_all"].iter().any(|word| by.contains(word)) || one.contains("6atomic");
        // `&all[n..]` can be a function of its own, and only the library can write one of these
        let is_checked = may_be && is_sure(by, one, is_one(&one) || one.contains("10SliceIndex"));
        let is_lock = by.contains("6unwrap") && by.contains("4mpmc") && shown(by).contains("MutexGuard<std::sync::mpmc::"); // nobody else can get at these locks
        !is_checked && !is_lock && !(by.contains("5slice4sort") && sorts_plainly(by)) && !(["spawn", "from_str", "rust_try", "cleanup", "unicode", "len", "size_hint", "4mpsc", "4mpmc", "sub_ptr", "offset_from", "6Packet"].iter().any(|word| by.contains(word)) && is_quiet(&path_of(by)))
    };
    let mut may_panic = index.leading_to(index.named().filter(|one| is_one(one) || may_overflow(one) || sizes.may_ask_for_any(one) || room::says_any_number(one) || is_named(one)).chain(unknown.iter().copied()), counts);
    may_panic.extend(unknown);
    clock.say_from(100, "        who leads to a panic");
    // What the library calls without saying its name: what somebody has handed on, in a table or like the `fmt` in `format_args!`. If one of these panics, whoever
    // may call it does as well, and that can be one of these again
    let handed: Vec<Text> = index.handed().into_iter().filter(|one| !is_run(one)).collect();
    let (only_drops, asking): (Vec<&Text>, Vec<&Text>) = index.named().filter(|one| ways.calling_unknown.contains(*one) && !index.has(one)).partition(|one| is_drop(one) || ["::drop", "::drop_slow"].iter().any(|end| path_of(one).ends_with(end)));
    let drops: Vec<&Text> = dropping.into_iter().chain(only_drops).collect();
    // Whoever prints or makes a text knows where that goes, and only calls what shows something: `<Row as Display>::fmt`. So does the library's own `fmt`
    // In 1.85 and 1.86, a number's is called `core::fmt::num::<impl core::fmt::LowerHex for u8>::fmt`
    let shows = |one: &Text| one.contains("3fmt") && { let name = shown(one); name.ends_with("::fmt") && [" as core::fmt::", "<impl core::fmt::"].iter().any(|what| name.contains(what)) };
    let (more, asking): (Vec<&Text>, Vec<&Text>) = asking.into_iter().partition(|one| !shows(one) && writes(one));
    writing.extend(more);
    let (showing, asking): (Vec<&Text>, Vec<&Text>) = asking.into_iter().partition(|one| shows(one) || ["std::io::stdio", "alloc::fmt::format"].iter().any(|of| is_in(&path_of(one), of)));
    // If what somebody writes into panics, that's whoever has called `write` with it, and not each `fmt` that writes into something
    let into: FxHashSet<&Text> = writing.iter().filter(|one| !shows(one)).copied().collect();
    clock.say_from(100, "        what gets handed on");
    let fails = super::fails::may_fail(&index);
    clock.say_from(100, "        whether something that's shown fails");
    if fails {
        let all: Vec<&Text> = index.named().filter(|one| is_shower(one)).collect();
        may_panic.extend(index.leading_to(all.iter().copied(), counts));
        may_panic.extend(all);
    }
    let mut before = 0;
    while std::mem::replace(&mut before, may_panic.len()) < may_panic.len() {
        let bad: Vec<&Text> = handed.iter().filter(|one| may_panic.contains(one) || is_one(one)).collect();
        let of_drops = drops.iter().filter(|_| bad.iter().any(|one| is_drop(one)));
        let of_shown = showing.iter().chain(&writing).filter(|_| bad.iter().any(|one| shows(one)));
        let more: Vec<&Text> = of_drops.chain(of_shown).chain(asking.iter().filter(|_| !bad.is_empty())).copied().collect();
        if bad.iter().any(|one| one.contains("3fmt") && shown(one).contains(" as core::fmt::Write>::")) {
            may_panic.extend(index.leading_to(into.iter().copied(), |by, one| counts(by, one) && !(into.contains(one) && shows(by))));
            may_panic.extend(into.iter().copied());
        }
        may_panic.extend(index.leading_to(more.iter().copied(), counts));
        may_panic.extend(more);
    }
    clock.say_from(100, "        who leads to one of those");
    let printing = index.leading_to(index.named().filter(|one| one.contains("print") && ["std::io::stdio::_print", "std::io::stdio::_eprint"].contains(&&*path_of(one))), counts);
    let has_hook = index.named().any(|one| one.contains("set_hook") && path_of(one) == HOOKS[0]);
    let mut only_printing = vec![];
    for name in caught {
        let catches: Text = name[super::units::CAUGHT.len()..].into();
        // `scope` throws it again, and what the last one to drop the answer of a thread does is to end the program
        let is_again = ["std::thread::scoped::scope<", "::Packet<"].iter().any(|one| shown(&catches).split("AssertUnwindSafe<").nth(1).is_some_and(|by| by.trim_start_matches('<').starts_with("std::thread::") && by.contains(one) && !by.contains("spawn_unchecked")));
        let runs: Vec<Text> = index.naming(&catches).iter().flat_map(|one| index.names_in(one)).filter(|one| path_of(one).ends_with("::do_call")).collect();
        // If nobody can say what runs in there, it may panic as well
        let prints = runs.iter().any(|one| printing.contains(one));
        let is_so = !is_again && (runs.is_empty() || runs.iter().any(|one| may_panic.contains(one)) || prints && (has_hook || fails));
        only_printing.extend((prints && !is_so && !is_again).then_some(catches));
        let open = is_so.then(|| "catches a panic: before that its message gets printed, or whatever others have set for it runs".into());
        table.insert(name.clone(), Outside { open, does: Does::Nothing, ..Outside::quiet() });
    }
    only_printing
}

/// What functions of the library do with what they're handed.
#[derive(Clone, Copy)]
enum How {
    /// They only work with it, call what lies in there at most while they run, and forget it again.
    Quiet,
    /// The same, but somebody else may get to do something until they come back: they take locks, wait, or ask the system.
    LetsOthersRun,
    /// They have it called later on, by another thread or when this one ends.
    Later,
    /// They put together a message from what they're handed, and then they give up.
    Fails,
    /// They give back memory, and change nothing that anybody still looks at.
    Frees,
    /// They get memory, and give the address of that.
    Allocates,
    /// Arithmetic that the machine can't do, for the compiler.
    Computes,
    /// They set or give what a hook is: somebody else calls that, or has put it there.
    Hooks,
}
use How::*;

/// By the module that they're in: the last one that fits. Somebody has looked at all of these. Whatever isn't here, such as a module that only a later version of Rust has, is open until
/// somebody has.
const MANNERS: &[(How, &[&str])] = &[
    (Quiet, &["core", "alloc", "hashbrown", "memchr", "compiler_builtins", "gimli", "addr2line", "miniz_oxide", "adler2", "object", "rustc_demangle", "cfg_if", "libc", "__rustc"]),
    (LetsOthersRun, &[
        "std::backtrace", "std::backtrace_rs", "std::env", "std::fs", "std::io", "std::net", "std::os", "std::process", "std::random", "std::rt", "std::sync", "std::thread", "std::time",
        "std::sys::args", "std::sys::env", "std::sys::exit", "std::sys::fd", "std::sys::fs", "std::sys::io", "std::sys::net", "std::sys::pal", "std::sys::paths", "std::sys::pipe", "std::sys::process",
        "std::sys::random", "std::sys::stdio", "std::sys::sync", "std::sys::thread", "std::sys::thread_local", "std::sys::time",
    ]),
    // To print takes a lock as well. But nobody can tell by that whether another thread has come that far
    (Quiet, &[
        "std::ascii", "std::collections", "std::error", "std::ffi", "std::hash", "std::num", "std::path", "std::io::cursor", "std::io::error", "std::io::impls", "std::io::util", "std::io::stdio",
        "std::panicking::catch_unwind", "std::panicking::panic_count", "std::panicking::panicking", "std::sync::poison::Flag",
        "std::sys::alloc", "std::sys::backtrace", "std::sys::helpers", "std::sys::os_str", "std::sys::path", "std::sys::personality",
    ]),
    (LetsOthersRun, &["std::io::stdio::Stdin", "std::io::stdio::StdinLock", "std::io::stdio::StdinRaw"]),
    (Quiet, &["std::panic::PanicHookInfo", "std::panicking::panic_handler", "std::panicking::payload_as_str", "std_detect"]),
    (Frees, &["alloc::alloc::Global::deallocate", "alloc::alloc::Global::deallocate_impl", "alloc::alloc::Global::deallocate_impl_runtime", "alloc::raw_vec::RawVecInner::deallocate", "alloc::raw_vec::RawVec::drop"]),
    (Allocates, &["alloc::alloc::Global::alloc_impl", "alloc::alloc::Global::alloc_impl_runtime"]),
    (Fails, &["core::panicking", "alloc::alloc::handle_alloc_error", "alloc::raw_vec::capacity_overflow", "alloc::raw_vec::handle_error"]),
    (Later, &["std::sys::thread::unix::Thread::new", "std::sys::pal::unix::thread::Thread::new", "std::sys::thread_local::destructors"]),
];
/// `Hooks`, although their module is quiet otherwise.
const KEEPS: [&str; 10] = [
    "std::io::stdio::set_output_capture", "std::io::stdio::try_set_output_capture", "std::io::stdio::OUTPUT_CAPTURE", "std::thread::spawnhook", "std::rt::at_exit",
    // The handle of a thread, where a thread waits for a channel, and who answers for `io::Error` since 1.100
    "std::thread::current::set_current", "std::thread::set_current", "std::sync::mpmc::waker::Waker", "std::sync::mpmc::waker::SyncWaker", "core::io::error::os_functions::set_functions",
];

/// Variables of the library that change, and that its generic functions look into from a project. There's no function in any of them, and if something that they say comes from outside, then the
/// one who looks also calls whoever has asked for it. Somebody has read all of them (`tests/rebuild/claims/rust.md`). Behind each stands what's in there, if there's a word for it.
const VARIABLES: [(&str, &str); 10] = [
    ("std::panicking::panic_count::GLOBAL_PANIC_COUNT", ""), ("std_detect::detect::cache::CACHE", ""), ("std::hash::random::RandomState::new::KEYS", "random"), ("std::thread::current::CURRENT", ""),
    ("std::thread::current::id::ID", ""), ("std::io::stdio::stderr::INSTANCE", ""), ("std::sync::mpmc::waker::current_thread_id::DUMMY", ""), ("std::sync::mpmc::context::Context::with::CONTEXT", ""),
    // It has the second name since 1.101
    ("alloc::sync::STATIC_INNER_SLICE", ""), ("alloc::rcs::arc::STATIC_INNER_SLICE", ""),
];

/// What does somebody need who looks into this variable of the library? `plain`: see `Pieces`. What's in there counts as the whole world's anyway, so whoever calls something from there stays open.
///
/// What nobody can write, and what has no address in it, is the same bytes in each program: that says nothing about the outside, and there's no function in it. All others have to be in the list, since the
/// library may keep there what it has asked the system for, such as the arguments, or a function that somebody has set, such as the hook for crashes.
fn of_variable(path: &str, plain: Option<bool>) -> Outside {
    let listed = VARIABLES.iter().find(|one| is_in(path, one.0)).map(|one| one.1);
    match (plain, listed) {
        (Some(true), _) => Outside { writes: Writes::Nothing, ..Outside::quiet() },
        (Some(false), Some(word)) => Outside { needs: Needs::word(word).unwrap_or_default(), writes: Writes::Nothing, ..Outside::quiet() },
        _ => Outside::unasked(),
    }
}

/// They write the signs of a number, or any other bytes, into room that somebody hands them.
const PUT_BYTES: [&str; 5] = ["core::io::borrowed_buf::BorrowedCursor::write", "core::num::flt2dec", "core::num::imp::flt2dec", "core::num::fmt", "core::num::imp::fmt"];

/// What these throw is what somebody has handed them, and whoever catches that finds it (`crashes_plainly`). Before that, the hook gets to see it, and that one may be from anybody: it can change what's in there.
/// By the whole path: what stands inside of them comes back. The last three are what the others lead to, and have other names in 1.85.
const THROWS: [&str; 7] = [
    "std::panicking::begin_panic", "std::panic::panic_any", "std::panic::resume_unwind", "std::panicking::resume_unwind", "std::panicking::panic_with_hook", "std::panicking::rust_panic_with_hook",
    "std::panicking::rust_panic_without_hook",
];
/// These ask no hook and print nothing: they only count, and hand the box on to whoever catches it. Nobody looks into it before that (`rust_panic_without_hook` in `std/src/panicking.rs`).
const ASK_NO_HOOK: [&str; 3] = ["std::panic::resume_unwind", "std::panicking::resume_unwind", "std::panicking::rust_panic_without_hook"];
/// These stand where the crashes do, and come back.
const COME_BACK: [&str; 3] = ["std::panicking::payload_as_str", "std::panicking::panic_handler::FormatStringPayload", "std::panicking::panic_handler::StaticStrPayload"];
/// They only get numbers, or nothing at all, and say a fixed text with them: read in the library's text, and by the whole path, since `core::panicking::assert_failed` shows what it's handed.
/// Lines and files: `tests/rebuild/claims/rust.tsv`.
const WITH_NUMBERS: [&str; 26] = [
    "core::option::unwrap_failed", "core::num::overflow_panic", "core::num::imp::overflow_panic", "core::num::int_log10::panic_for_nonpositive_argument", "core::num::imp::int_log10::panic_for_nonpositive_argument",
    "core::num::int_sqrt::panic_for_negative_argument", "core::num::imp::int_sqrt::panic_for_negative_argument", "core::num::from_ascii_radix_panic",
    "core::char::methods::encode_utf8_raw::do_panic", "core::char::methods::encode_utf16_raw::do_panic", "core::slice::copy_from_slice_impl::len_mismatch_fail", "[T]::copy_from_slice::len_mismatch_fail",
    "core::slice::index::slice_start_index_len_fail", "core::slice::index::slice_end_index_len_fail", "core::slice::index::slice_index_order_fail", "core::slice::sort::shared::smallsort::panic_on_ord_violation",
    "alloc::vec::Vec::insert::assert_failed", "alloc::vec::Vec::insert_mut::assert_failed", "alloc::vec::Vec::remove::assert_failed", "alloc::vec::Vec::swap_remove::assert_failed", "alloc::vec::Vec::split_off::assert_failed",
    "core::cell::panic_already_borrowed", "core::cell::panic_already_mutably_borrowed", "core::cell::lazy::panic_poisoned", "std::sync::lazy_lock::panic_poisoned", "std::thread::local::panic_access_error",
];
/// They get a text, and nothing else but numbers. It's printed before the destructors of whoever crashes run, so others may have read by then what's in it.
const WITH_TEXT: [&str; 7] = [
    "core::panicking::panic", "core::panicking::panic_nounwind", "core::panicking::panic_nounwind_nobacktrace", "core::option::expect_failed", "core::str::slice_error_fail", "core::str::slice_error_fail_rt",
    "core::str::slice_error_fail_ct",
];
/// Whatever they show goes through a function that lies in what they're handed: `Display::fmt` of a text, or one of the project's. The search runs that one, and its own line says that others get to hear the text.
const WITH_ARGUMENTS: [&str; 5] = [
    "core::panicking::panic_fmt", "core::panicking::panic_nounwind_fmt", "core::panicking::const_panic_fmt", "core::panicking::assert_failed", "core::panicking::assert_failed_inner",
];

/// They hand on what they get, and look at nothing that lies behind it. `write` reads its own template, which the compiler has written, and of each argument the two words: the address of the value, and the `fmt`
/// that gets it. All that it calls is that `fmt` and the `write_str` of where the text goes, and it has no variables (`core/src/fmt/mod.rs`, and the machine code of five versions). `format_inner` makes a new text
/// around that, and if it crashes, then with a text of its own. Who in there looks at the value has a line of its own: `<str as Display>::fmt`, or the project's.
///
/// `_print` and `_eprint` copy that text into the buffer of the standard output, and nobody in the program gets it back from there.
const HANDS_ON: [&str; 4] = ["core::fmt::write", "alloc::fmt::format::format_inner", "std::io::stdio::_print", "std::io::stdio::_eprint"];

/// Where a `RawVec` has the address of its items, and its capacity: what a `Vec` and a `String` begin with. Then comes how many there are. `add_lists` looks whether it's still like that.
const ADDRESS_AT: u8 = 8;
const ROOM_AT: u8 = 0;
/// These give a list new room, and do nothing else with anything that they get.
const LISTS: &[(&[&str], List)] = &[
    (
        &[
            "alloc::raw_vec::RawVec::grow_one", "alloc::raw_vec::RawVecInner::grow_one", "alloc::raw_vec::RawVecInner::grow_amortized", "alloc::raw_vec::RawVecInner::grow_exact",
            "alloc::raw_vec::RawVecInner::reserve::do_reserve_and_handle", "alloc::raw_vec::RawVecInner::reserve", "alloc::raw_vec::RawVecInner::try_reserve",
            "alloc::raw_vec::RawVecInner::reserve_exact", "alloc::raw_vec::RawVecInner::try_reserve_exact", "alloc::raw_vec::RawVecInner::shrink", "alloc::raw_vec::RawVecInner::shrink_unchecked",
            "alloc::vec::Vec::reserve", "alloc::string::String::try_reserve", "alloc::string::String::try_reserve_exact",
        ],
        List { address_at: ADDRESS_AT, numbers_at: &[ROOM_AT], items: Items::Same },
    ),
    // They give it, so the first input says where it belongs
    (&["alloc::string::String::clone"], List { address_at: ADDRESS_AT, numbers_at: &[ROOM_AT, 16], items: Items::Of(1) }),
    (&["str::to_lowercase", "str::to_uppercase"], List { address_at: ADDRESS_AT, numbers_at: &[ROOM_AT, 16], items: Items::Behind(1) }),
    // A `Result`: a number says whether it's a list
    (&["alloc::raw_vec::RawVecInner::try_allocate_in"], List { address_at: 8 + ADDRESS_AT, numbers_at: &[0, 8 + ROOM_AT], items: Items::Nothing }),
];

/// The language's own types stand in no module.
const OWN_TYPES: [&str; 20] = [
    "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f16", "f32", "f64", "f128", "fn",
];

/// The module that says how this function does things.
fn module_of(name: &str, path: &str) -> String {
    let own = |one: &str| one.starts_with(['[', '(', '!']) || OWN_TYPES.iter().any(|own| one.strip_prefix(own).is_some_and(|rest| !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_')));
    let inside = name.strip_prefix('<').map(|inside| &inside[..close_angle(inside)]);
    match inside {
        // `<<Box<dyn Error> as From<String>>::from::StringError as Display>::fmt`: something that stands inside of another function
        Some(inside) if path.starts_with("::") => path_of(&inside[..top_level(inside, " as ").unwrap_or(inside.len())]),
        // `<u8 as Display>::fmt` stands where the trait does, and `<u8>::pow` doesn't do anything that others could see
        Some(inside) if own(path) => top_level(inside, " as ").map_or("core".into(), |at| path_of(&inside[at + 4..])),
        _ if own(path) => "core".into(),
        _ => path.into(),
    }
}

/// Does this one of those that fail get nothing but numbers and the place in the code? Then its message calls nobody. The others get something with a `Debug` or `Display` of its own. Whoever isn't in here,
/// such as one that only a later version of Rust has, counts as one of those.
fn only_gets_numbers(last: &str) -> bool {
    const NAMES: [&str; 10] = ["panic_explicit", "panic_bounds_check", "panic_misaligned_pointer_dereference", "panic_null_pointer_dereference", "panic_invalid_enum_construction", "panic_cannot_unwind", "panic_in_cleanup",
        "handle_alloc_error", "handle_error", "capacity_overflow"];
    NAMES.contains(&last) || last.starts_with("panic_const_") || last.starts_with("slice_") && last.ends_with("_fail")
}

/// By its name, this one only says what has gone wrong, and crashes.
fn gives_up(path: &str) -> bool {
    let last = path.rsplit("::").next().unwrap_or("");
    ["panic_", "from_ascii_radix_panic"].iter().any(|one| last.starts_with(one)) || path.contains("::overflow_panic::") || last.contains("_fail") || last == "capacity_overflow"
}

/// The number of one's own thread is another one for each that calls, and there's no word for that yet, in any language. Until somebody has decided it, nobody here says that it needs nothing.
const OWN_NUMBER: [&str; 2] = ["std::thread::Thread::id", "std::thread::thread::Thread::id"];

fn asks_own_number() -> Outside {
    Outside::open("asks for the number of its thread, and there's no word for that yet")
}

fn manners(name: &str, path: &str) -> Outside {
    if let Some((_, list)) = LISTS.iter().find(|one| one.0.contains(&path)) {
        // How long the new text is depends on what's in the old one. The others only copy
        let keeps = if matches!(list.items, Items::Behind(_)) { Keeps::Bytes } else { Keeps::Nothing };
        return Outside { writes: Writes::List(*list), has: Has::Empty, keeps, by_types: true, ..Outside::quiet() };
    }
    if OWN_NUMBER.contains(&path) {
        return asks_own_number();
    }
    if WITH_NUMBERS.iter().any(|one| is_in(path, one)) {
        return Outside { writes: Writes::Nothing, by_types: true, ..Outside::quiet() };
    }
    if WITH_TEXT.contains(&path) {
        return Outside { writes: Writes::Nothing, keeps: Keeps::Bytes, by_types: true, ..Outside::quiet() };
    }
    let path = &*module_of(name, path);
    let last = path.rsplit("::").next().unwrap_or("");
    let fits = |one: &&(How, &[&str])| one.1.iter().any(|one| is_in(path, one));
    // Only what the compiler calls by itself has no module, and what C's own library has, which says itself what it does
    let known = if KEEPS.iter().any(|one| is_in(path, one)) { Some(Hooks) } else if !path.contains("::") && path.starts_with("__") { Some(Computes) } else { MANNERS.iter().rev().find(fits).map(|one| one.0) };
    if THROWS.contains(&path) {
        return Outside { calls: Calls::Now, writes: Writes::Nothing, keeps: Keeps::Everything, by_types: true, ..Outside::quiet_with_functions() };
    }
    let known = if gives_up(path) && !matches!(known, None | Some(Hooks)) { Some(Fails) } else { known };
    // Nobody has to do anything for a byte before its memory goes
    let known = if name == "<alloc::vec::Vec<u8> as core::ops::drop::Drop>::drop" { Some(Frees) } else { known };
    // They put bytes into the room that they're handed, whatever that is: from outside, or the signs of a number
    let puts = ["read", "recv", "peek", "fill", "getrandom"].iter().any(|one| last.starts_with(one)) || ["copy_within", "format_into", "_fmt"].contains(&last) || PUT_BYTES.iter().any(|one| is_in(path, one));
    let writes = if puts { Writes::Anything } else { Writes::Typed };
    // They all may look at what they're handed, and what they say then is worked out from that: `from_utf8` tells of each byte whether it's below 128, and somebody may find an address that way
    let keeps = Keeps::Bytes;
    let said = match known {
        None => return c_library().get(name).cloned().unwrap_or_else(Outside::unasked),
        Some(Quiet) => Outside { calls: Calls::Now, writes, keeps, ..Outside::quiet_with_functions() },
        Some(LetsOthersRun) => Outside { calls: Calls::Now, writes, keeps, is_alone: false, ..Outside::quiet_with_functions() },
        Some(Later) => Outside { calls: Calls::Always, keeps: Keeps::Everything, is_alone: false, ..Outside::quiet_with_functions() },
        Some(Fails) if only_gets_numbers(last) => Outside { writes: Writes::Nothing, ..Outside::quiet() },
        // What they say gets printed: `unwrap_failed` has a text and something with a `Debug`
        Some(Fails) => Outside { calls: Calls::Now, writes: Writes::Nothing, keeps: if WITH_ARGUMENTS.contains(&path) { Keeps::Nothing } else { keeps }, ..Outside::quiet_with_functions() },
        Some(Frees) => Outside { writes: Writes::Nothing, ..Outside::quiet() },
        Some(Allocates) => Outside { writes: Writes::Nothing, has: Has::Empty, ..Outside::quiet() },
        // `__udivmoddi4` writes the rest where the third input leads to, and everybody can call it by its name
        Some(Computes) => Outside { writes: Writes::Anything, keeps: Keeps::Bytes, ..Outside::quiet_with_functions() },
        Some(Hooks) => Outside { calls: Calls::Always, writes: Writes::Anything, keeps: Keeps::Everything, has: Has::Anything, is_alone: false, ..Outside::quiet_with_functions() },
    };
    // All of this is safe Rust on the outside: an address that somebody has made a number of is only a number for it
    Outside { by_types: true, ..said }
}

/// Somebody in this project, or in what it depends on, hands functions to C's library that run later on: `signal`, `fopencookie`, `register_printf_specifier`. Whoever sets those off calls them.
/// In C it's the same, see `c/later.rs`. Most of `exit`, `fork` and the signals is shown to the search itself (`memory::hand_on`).
pub fn add_handlers(table: &mut FxHashMap<Text, Outside>, units: &[Arc<Unit>]) {
    super::super::c::settle_elsewhere(units, table, super::memory::is_followed);
}

/// What C's own library says about its functions.
fn c_library() -> &'static FxHashMap<Text, Outside> {
    static ALL: OnceLock<FxHashMap<Text, Outside>> = OnceLock::new();
    ALL.get_or_init(super::super::c::system::library)
}

/// A list's own function that the library keeps to itself, so that it has no entry in the table.
pub fn of_list(name: &str) -> Option<Outside> {
    let path = path_of(name);
    LISTS.iter().any(|one| one.0.contains(&&*path)).then(|| manners(&shown(name), &path))
}

/// If a list looks different from how `LISTS` says it, they write whatever they have.
pub fn add_lists(table: &mut FxHashMap<Text, Outside>, units: &[Arc<Unit>]) {
    let is_other = |one: &Type| matches!(one, Type::List { size: 24, address_at, count_at, room_at: Some(room_at), .. } if (*address_at, *count_at, *room_at) != (ADDRESS_AT as u64, 16, ROOM_AT as u64));
    if units.iter().any(|unit| unit.types.iter().any(is_other)) {
        table.values_mut().filter(|one| matches!(one.writes, Writes::List(_))).for_each(|one| *one = Outside { writes: Writes::Typed, has: Has::Functions, ..one.clone() });
    }
}

/// What the system does when somebody in the library gets to it, and so he does that as well, whatever his line says. The worst of each counts.
#[derive(Clone, Copy, PartialEq)]
struct Effect {
    calls: Calls,
    writes: Writes,
    keeps: Keeps,
    is_alone: bool,
    /// Is there a call in there of which only the running program knows where it leads?
    hidden: Hidden,
}

/// The worst one comes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hidden {
    Any,
    /// Only what an `io::Error` has to do when it goes. If nobody hands one in, the system has made it, and there's nothing in it.
    Error,
    No,
}

/// What these call that way is the system, or a closure of the library's own, whose table stands in the one that calls them. Nobody outside gets to hand them a function: read in the library's text (1.97.1).
/// 1.85 and 1.86 have them in other places.
const HIDES_ITS_OWN: [&str; 16] = [
    "std::sys::sync::mutex", "std::sys::sync::rwlock", "std::sys::sync::condvar", "std::sys::thread_parking", "std::sys::fs", "std::sys::net", "std::sys::paths", "std::sys::env",
    "std::sys::helpers::small_c_string", "core::ffi::c_str::CStr::from_bytes_with_nul", "std::sys::pal::unix::fs", "std::sys::pal::unix::os", "std::sys::pal::unix::net", "std::sys::pal::unix::sync",
    "std::sys::pal::common::small_c_string",
    // Up to 1.86, it drops the error that `getenv` has just made right in there
    "std::env::_var_os",
];
/// These are handed a closure, and call it. In the library it's one of its own, and its name stands in the one that hands it over. But if that one's body is in the project, it has to be found from there.
const TAKE_A_CLOSURE: [&str; 3] = ["std::sys::helpers::small_c_string", "std::sys::pal::common::small_c_string", "std::sys::fs::with_native_path"];
/// The first four make a list of what stands in the environment or behind the program's name, and get nothing but the room for it. The others take the next text out of that list and give it away:
/// `self.inner.next().map(|s| s.into_string().unwrap())` in `std/src/env.rs`. None of them shows an address of what it's handed. With `Bytes`, the one of the list got out, and as others may have a turn
/// there, whatever lies in it was anybody's. What's in the texts is known to everybody anyway: `Needs` says that it comes from outside.
const LISTS_FROM_OUTSIDE: [&str; 8] = [
    "std::env::vars", "std::env::vars_os", "std::env::args", "std::env::args_os", "std::env::Args::next", "std::env::Args::next_back", "std::env::Vars::next", "std::env::VarsOs::next",
];
/// They're handed a path, bytes, or a file of the library's own, and nothing with a function in it. So whoever they call through a register is the system's `read` or `write`, whose address they've got from the linker's
/// list of names. And what they drop by way of a table is an `io::Error` that they've just made from the system's number, before they try again. Read in the library's text, and followed
/// through the machine code of five versions. The library's own `default_read_to_end` is there only for a file, a `FileDesc` and the standard input.
///
/// Since 1.100 they ask `OS_FUNCTIONS` what a number of the system means. That's the library's own table: they compare it with `std`'s, and set it to that one first if it's another.
const ONLY_THEIR_OWN_ERRORS: [&str; 10] = [
    "std::fs::OpenOptions::_open", "std::fs::write::inner", "std::fs::read::inner", "std::fs::read_to_string::inner", "std::io::default_read_to_end", "std::io::default_read_to_end::small_probe_read", "alloc::io::read::default_read_to_end",
    "alloc::io::read::default_read_to_end::small_probe_read", "std::sys::fd::unix::FileDesc::read_to_end", "std::sys::pal::unix::fd::FileDesc::read_to_end",
];
/// Nobody hands an `io::Error` to one of these, or anything that has one in it.
const WITHOUT_ERRORS: [&str; 13] = [
    "std::fs", "std::env", "std::net", "std::path", "std::sys::fs", "std::sys::env", "std::sys::net", "std::sys::paths", "std::sys::path", "std::sys::fd", "std::os::unix::net", "std::sys::pal::unix::fs", "std::sys::pal::unix::os",
];
/// What the system writes for these lands in a room of their own, and nobody gets that from them: the text for an error, or a number that says how far they've come. Read in the library's text.
const IN_OWN_ROOM: [&str; 2] = ["std::io::stdio::_print", "std::io::stdio::_eprint"];
/// They're handed nothing but numbers and a lock. If the system doesn't know what time it is, they show the error that they've just made from its number, and nobody else has put anything in there:
/// `cvt(clock_gettime(..)).unwrap()` in `std/src/sys/pal/unix/time.rs`.
const ONLY_ASKS_THE_CLOCK: [&str; 5] = [
    "std::time::Instant::now", "std::time::Instant::elapsed", "std::time::SystemTime::now", "std::time::SystemTime::elapsed", "std::sys::sync::condvar::futex::Condvar::wait_timeout",
];
/// Nobody hands these anything but a length of time, and all that they work with is the handle of their own thread: there's no function of the project that they could call. `nanosleep` itself stands in
/// a register up to 1.86. `std/src/thread/functions.rs`, and `std::thread` without `functions` up to 1.86.
const ONLY_GET_A_TIME: [&str; 7] = [
    "std::thread::sleep", "std::thread::sleep_ms", "std::thread::sleep_until", "std::thread::park", "std::thread::park_timeout", "std::thread::park_timeout_ms", "std::thread::yield_now",
];
/// Takes nothing, and gives two numbers that the system has rolled. So nobody hands it a function, and it has none to give.
const RANDOM_KEYS: &str = "std::sys::random::linux::hashmap_random_keys";
/// Calls its closure, and nobody else: the function at 32 behind the third input, with the second one. `summed` looks whether that's still so.
const ONCE: &str = "std::sys::sync::once::futex::Once::call";
const ONCE_AT: u8 = 32;

/// C says what any program may do with these. The library only hands them what's its own: numbers, a function of its own, the place where it waits. What it hands on for somebody else stands in `MANNERS`.
/// Read for 1.97.1, by its name or by its number in all five versions, see `tests/rebuild/claims/rust.md`.
const WITH_ITS_OWN: [&str; 10] = ["fcntl", "ioctl", "syscall", "dlsym", "sigaltstack", "sigaction", "signal", "pthread_key_create", "pthread_setspecific", "__cxa_thread_atexit_impl"];
/// They belong to whoever calls them: what he looks at and where he writes is his own affair. See `manners`.
const PART_OF_IT: [&str; 9] = ["memcpy", "memmove", "memset", "memcmp", "bcmp", "strlen", "__tls_get_addr", "__dso_handle", "__errno_location"];

impl Effect {
    const NOTHING: Effect = Effect { calls: Calls::Nobody, writes: Writes::Nothing, keeps: Keeps::Nothing, is_alone: true, hidden: Hidden::No };

    /// `name`: one of the system's. Whoever C says nothing about does anything, but he still only calls what he got from the library.
    fn of(name: &str) -> Effect {
        if does(name).is_some() || PART_OF_IT.contains(&name) || name.starts_with("_Unwind_") || name.ends_with("___dso_handle") || CRASHES_OF_THE_COMPILER.contains(&path_of(name).trim_start_matches("__rustc::")) {
            return Effect::NOTHING;
        }
        if WITH_ITS_OWN.contains(&name) {
            return Effect { is_alone: false, ..Effect::NOTHING };
        }
        match c_library().get(name) {
            Some(one) if !one.is_unasked() => Effect { calls: one.calls, writes: one.writes.of_another(), keeps: one.keeps, is_alone: one.runs_alone(), ..Effect::NOTHING },
            _ => Effect { writes: Writes::Anything, keeps: Keeps::Everything, is_alone: false, ..Effect::NOTHING },
        }
    }

    fn and(self, other: Effect) -> Effect {
        Effect { calls: self.calls.min(other.calls), writes: self.writes.min(other.writes), keeps: self.keeps.min(other.keeps), is_alone: self.is_alone && other.is_alone, hidden: self.hidden.min(other.hidden) }
    }
}

fn summed(pieces: Pieces) -> FxHashMap<Text, Outside> {
    summed_with(pieces, super::told::lines())
}

fn summed_with(pieces: Pieces, lines: &Lines) -> FxHashMap<Text, Outside> {
    let paths: Vec<String> = pieces.names.iter().map(|one| path_of(one)).collect();
    let told: Vec<Option<&Line>> = pieces.names.iter().map(|one| lines.get(&*super::told::usual(&shown(one)))).collect();
    let mut kinds: Vec<Kind> = std::iter::zip(&pieces.names, &paths).map(|(name, path)| kind_of(&shown(name), path)).collect();
    // Then it's that for whoever calls it in the library as well
    std::iter::zip(&mut kinds, &told).for_each(|(kind, line)| kind.whole = line.and_then(|line| line.needs).or(kind.whole));
    let mut needs: Vec<Needs> = kinds.iter().map(|one| one.whole.unwrap_or_default()).collect();
    let mut open: Vec<Option<Text>> = kinds.iter().map(|one| one.is_of_others.then(|| "works with a function that others have set".into())).collect();
    let is_closed = |one: u32| kinds[one as usize].crashes || kinds[one as usize].whole.is_some();
    let clock = Needs::word("clock").unwrap_or_default();
    let as_meant = |by: u32, needs: Needs| if needs.has(clock) && !kinds[by as usize].tells_time { needs.without(clock) | Needs::WAITS } else { needs };
    let mut links: Vec<(u32, u32)> = pieces.links;
    for (from, name) in pieces.outer.iter().filter(|one| !is_closed(one.0) && !one.1.is_empty()) {
        if let Some(to) = pieces.place.get(name) {
            links.push((*from, *to));
        } else if does(name).is_none() && !CRASHES_OF_THE_COMPILER.contains(&path_of(name).trim_start_matches("__rustc::")) {
            match system::need(name, kinds[*from as usize].asker, true) {
                Some(more) => needs[*from as usize] |= as_meant(*from, more),
                None => drop(open[*from as usize].get_or_insert_with(|| format!("calls `{}`, and nobody here knows what that is for", shown(name)).into())),
            }
        }
    }
    // Some only need one word for all that they do. But what the system does in there happens all the same
    let mut effects = vec![Effect::NOTHING; kinds.len()];
    for (from, name) in pieces.outer.iter().filter(|one| !kinds[one.0 as usize].crashes && !one.1.is_empty()) {
        match pieces.place.get(name) {
            Some(to) => links.push((*from, *to)),
            None => effects[*from as usize] = effects[*from as usize].and(Effect::of(name)),
        }
    }
    // Dropping an `io::Error` calls what's in there, and frees its memory. So whoever gets to somebody unknown by way of it only gets to what's in the error, and the linker may have given that
    // one another name: it keeps the same code only once, and then the `Box<dyn Error>` in there is called `Box<dyn Fn(&PanicHookInfo)>`
    //
    // `Error::new` with a text makes a box of that text, and drops it again if it can't get the memory for the error around it
    let is_text = |(path, name): (&String, &String)| path.ends_with("::io::error::Error::new") && shown(name).ends_with("::new::<&str>");
    let mut drops_error: Vec<bool> = std::iter::zip(&paths, &pieces.names).map(is_text).collect();
    // These show nothing but numbers of their own. Whoever they write them to is the hook, and the search gives that one its turn itself
    let shows_numbers: Vec<bool> = paths.iter().map(|path| is_in(path, "core") && only_gets_numbers(path.rsplit("::").next().unwrap_or(""))).collect();
    for one in &pieces.calling_unknown {
        let (path, name) = (&*paths[*one as usize], &*pieces.names[*one as usize]);
        // Whoever shows something writes to somebody that others bring along, in there as well
        if HIDES_ITS_OWN.iter().any(|own| is_in(path, own)) && !path.ends_with("::fmt") {
            continue;
        }
        // Since 1.100, what's in an error goes by a destructor of its own
        let is_error = path == "core::io::error::CustomOwner::drop" || (is_in(path, "core::ptr::drop_glue") || is_in(path, "core::ptr::drop_in_place")) && ["<std::io::error::Error>", "<core::io::error::Error>"].iter().any(|what| shown(name).ends_with(what));
        drops_error[*one as usize] |= is_error;
        effects[*one as usize].hidden = if is_error || ONLY_THEIR_OWN_ERRORS.contains(&path) { Hidden::Error } else { Hidden::Any };
    }
    links.retain(|(from, to)| {
        let (a, b) = (&kinds[*from as usize], &kinds[*to as usize]);
        let gives_up = b.aborts && !a.aborts || a.only_gives_up && b.prints;
        from != to && !a.crashes && !b.crashes && !gives_up
    });
    links.sort_unstable();
    links.dedup();
    let mut has_changed = true;
    while std::mem::take(&mut has_changed) {
        for &(from, to) in &links {
            let of_them = effects[to as usize];
            let mut both = effects[from as usize].and(if shows_numbers[to as usize] { Effect { hidden: Hidden::No, ..of_them } } else { of_them });
            if drops_error[from as usize] {
                both.hidden = both.hidden.max(Hidden::Error);
            }
            has_changed |= both != effects[from as usize];
            effects[from as usize] = both;
            if is_closed(from) {
                continue;
            }
            let more = needs[from as usize] | as_meant(from, needs[to as usize]);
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
            table.entry(name.as_str().into()).or_insert(of_memory(does));
        }
    }
    for (name, at) in pieces.place {
        let at = at as usize;
        let path = &paths[at];
        // Gives whoever catches a crash what was thrown, or asks whether this thread is unwinding: neither is known from globals
        let answers = is_in(path, "std::panicking") && path.ends_with("::cleanup") || is_panicking_check(path);
        let does = if COME_BACK.iter().any(|one| is_in(path, one)) {
            Does::Anything
        } else if kinds[at].crashes || THROWS.contains(&&**path) {
            Does::Crashes
        } else if answers {
            Does::Answers
        } else {
            does(&name).unwrap_or(Does::Anything)
        };
        // Nobody can see here which of them call what they're handed, so all of them may unless known not to
        let manners = if path.is_empty() { of_variable(&path_of(&name), pieces.plain.get(&(at as u32)).copied()) } else { manners(&shown(&name), path) };
        let calls = if !matches!(does, Does::Anything | Does::Crashes) { Calls::Nobody } else { manners.calls };
        let effect = if manners.is_unasked() { Effect::NOTHING } else { effects[at] };
        // Whoever has no such call in it, and gets to nobody who has, can't call what he's handed: the machine only calls an address that stands in the code, or one from a register or from memory. And for
        // those in the code there's a name. What the system calls for him is in `calls` of the effect. But nobody has followed what happens at a crash: the message shows what's handed, with the functions
        // that come along, so whoever crashes may call them
        let can_call = match effects[at].hidden {
            _ if ONLY_GET_A_TIME.contains(&path.replace("::functions::", "::").as_str()) => false,
            _ if ASK_NO_HOOK.contains(&&**path) => false,
            _ if does == Does::Crashes || kinds[at].aborts || kinds[at].only_gives_up || gives_up(path) => true,
            _ if TAKE_A_CLOSURE.iter().any(|one| is_in(path, one)) => true,
            _ if ONLY_ASKS_THE_CLOCK.contains(&&**path) => false,
            Hidden::Any => true,
            Hidden::Error => !WITHOUT_ERRORS.iter().any(|one| is_in(path, one)),
            Hidden::No => false,
        };
        let calls = if calls == Calls::Now && !can_call && !path.is_empty() { Calls::Nobody } else { calls };
        let effect = match &**path {
            RANDOM_KEYS => Effect { is_alone: false, ..Effect::NOTHING },
            path if IN_OWN_ROOM.contains(&path) => Effect { writes: Writes::Nothing, ..effect },
            _ => effect,
        };
        let manners = if path == RANDOM_KEYS {
            Outside { has: Has::Empty, writes: Writes::Nothing, needs: manners.needs, is_alone: false, by_types: true, ..Outside::quiet() }
        } else if path == ONCE && pieces.calls_behind.get(&(at as u32)) == Some(&ONCE_AT) {
            Outside { runs: Runs::Behind(3, ONCE_AT as u16, &[Gets::Input(2), Gets::Anything]), has: Has::Empty, writes: Writes::Nothing, keeps: Keeps::Nothing, ..manners }
        } else {
            manners
        };
        // Whoever crashes lets the hook for that run, which may be anybody's, and prints. That's no line in here: the search gives others a turn itself before each crash that somebody picks up
        // (`open/rust_hook.rs`). What a message shows has called its functions by then (`payload.get()` in `std/src/panicking.rs`), so until then nobody else runs
        let one = Outside {
            needs: needs[at] | manners.needs,
            open: open[at].clone().or(manners.open.clone()),
            calls: calls.min(effect.calls),
            writes: manners.writes.min(effect.writes),
            keeps: if HANDS_ON.contains(&&**path) || LISTS_FROM_OUTSIDE.contains(&&**path) { Keeps::Nothing } else { manners.keeps.min(effect.keeps) },
            is_alone: manners.is_alone && effect.is_alone,
            does: if manners.is_unasked() { Does::Anything } else { does },
            ..manners
        };
        table.insert(name.into(), if let Some(line) = told[at] { line.on(one) } else { one });
    }
    for one in ["llvm.memcpy", "memcpy", "memmove", "memset", "bcmp", "memcmp", "strlen"] {
        // What they give is worked out from bytes, and those may be the ones of an address
        let keeps = if matches!(one, "bcmp" | "memcmp" | "strlen") { Keeps::Bytes } else { Keeps::Nothing };
        table.entry(one.into()).or_insert(Outside { does: if one.ends_with("cmp") { Does::ComparesBytes } else { Does::Anything }, keeps, ..Outside::quiet() });
    }
    table
}

/// Names in the compiled project that mean something special, or that the library doesn't define: the compiler's own, or the system's.
/// `foreign`: symbols defined by the project's own C libraries, which must not be mistaken for libc.
pub fn add_strange(table: &mut FxHashMap<Text, Outside>, name: &Text, foreign: &FxHashSet<Text>) {
    if &**name == QUIET {
        table.insert(name.clone(), Outside::quiet());
    }
    if name.contains("unreachable_unchecked") && path_of(name) == "core::hint::unreachable_unchecked" {
        table.insert(name.clone(), Outside { does: Does::Undefined, ..Outside::quiet() });
    }
    if table.contains_key(name) || foreign.contains(name) {
        return;
    }
    let does = does(name);
    // Most of them are the project's own functions in another piece, and none of those is the system's
    if does.is_none() && name.starts_with("_R") {
        return;
    }
    let open = ["signal", "sigaction", "pthread_getspecific"].contains(&&**name).then(|| "gives back something that others have set".into());
    match does.as_ref().map(|_| Needs::NOTHING).or(system::need(name, Asker::Anybody, false)) {
        Some(needs) => {
            // What the compiler calls itself only works with what it's handed. Those of C say themselves what they do and what they need, and if they don't, they're open
            let known = if let Some(does) = &does { of_memory(does.clone()) } else if name.starts_with("llvm.") { Outside::quiet() } else { c_library().get(name).cloned().unwrap_or_else(Outside::unasked) };
            table.insert(name.clone(), Outside { needs: needs | known.needs, does: does.unwrap_or_default(), open: open.or(known.open.clone()), ..known });
        }
        None => {}
    }
}

/// Stands for what the library does for its own threads: `std::env::var_os("RUST_MIN_STACK")` when one begins.
pub const QUIET: &str = "holds::quiet";

/// True if this source file belongs to Rust's own standard library.
pub fn is_std_file(file: &str) -> bool {
    file.starts_with("/rustc/") || file.starts_with("library/")
}

/// Does the library's own code go before what the table says (`claim`)? Not where the table has words for what somebody needs, or promises that he calls nobody: somebody has read that. And not where a crash gets
/// prepared, or where threads and the system come in: there, the code only says how it works, and the table what that means.
pub fn has_own_code(name: &str, claim: Option<&Outside>) -> bool {
    const PLAIN: [&str; 24] = ["core::", "alloc::", "str", "u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize", "f32", "f64", "char", "bool", "std::path", "std::ffi", "std::io::error", "std::io::cursor",
        "std::collections", "memchr", "std_detect"];
    // Only a number: how many panics are going on
    const COUNT: &str = "std::panicking::panic_count::GLOBAL_PANIC_COUNT";
    let shown = shown(name);
    let of = shown.trim_start_matches(['<', '&', '[', '(']);
    // Made for each pair of types, and the library has made some of them itself. They only add the functions that show them, and then somebody crashes who has the same words
    if super::shows::adds_who_shows(name) {
        return true;
    }
    let is_plain = PLAIN.iter().any(|one| of.starts_with(one)) && !shown.contains("panicking") && !shown.contains("handle_alloc_error");
    // Of some who call nobody, the table knows nothing else: they may write anything anywhere (`flt2dec::digits_to_dec_str`, which every `f64` goes through). Their code says what they write
    let says_little = |one: &Outside| one.writes == Writes::Anything;
    let is_told = |one: &Outside| one.needs != Needs::NOTHING || one.does == Does::Crashes || !one.is_unasked() && (one.open.is_some() || !one.calls_handed() && !says_little(one));
    (is_plain || shown == COUNT) && !claim.is_some_and(is_told)
}

/// Has this one an answer in `add_std_override`?
pub fn is_told(name: &Text, file: &str) -> bool {
    let mut table = FxHashMap::default();
    add_std_override(&mut table, name, file);
    !table.is_empty()
}

/// Overrides for monomorphized functions of Rust's own library (verified by their `/rustc/` source path, never by name alone).
pub fn add_std_override(table: &mut FxHashMap<Text, Outside>, name: &Text, file: &str) {
    if is_std_file(file) && let Some(says) = super::told::lines().get(&*super::told::usual(&shown(name))).and_then(Line::alone) {
        table.insert(name.clone(), says);
        return;
    }
    let may_be = ["mpsc", "mpmc", "thread_local", "panicking", "panic_count", "6Thread2id"].iter().any(|one| name.contains(one));
    if !may_be || !is_std_file(file) {
        return;
    }
    let path = path_of(name);
    if OWN_NUMBER.contains(&&*path) {
        table.insert(name.clone(), asks_own_number());
        return;
    }
    let last = path.rsplit("::").next().unwrap_or("");
    if is_in(&path, "std::sync::mpsc") || is_in(&path, "std::sync::mpmc") {
        let needs = match last {
            // There's always room in a channel without a limit
            "send" if path == "std::sync::mpsc::Sender::send" => Needs::NOTHING,
            "send" | "recv" | "recv_timeout" | "recv_deadline" | "send_timeout" | "send_deadline" => Needs::word("waits").unwrap(),
            "try_send" | "try_recv" => Needs::NOTHING,
            _ => return,
        };
        // Whoever sends leaves it for others, and what comes out is what others have put in
        let (keeps, has) = if last.contains("send") { (Keeps::Everything, Has::Inputs) } else { (Keeps::Nothing, Has::Anything) };
        table.insert(name.clone(), Outside { needs, calls: Calls::Nobody, is_alone: false, keeps, has, ..Outside::quiet() });
    } else if is_in(&path, "std::sys::thread_local") && (last == "abort" || path.contains("DtorUnwindGuard")) {
        table.insert(name.clone(), Outside { does: Does::Crashes, ..Outside::quiet() });
    } else if is_panicking_check(&path) {
        // Whether this thread is currently unwinding isn't tracked in the panic counter global
        table.insert(name.clone(), Outside { does: Does::Answers, ..Outside::quiet() });
    }
}

fn is_panicking_check(path: &str) -> bool {
    matches!(path, "std::thread::panicking" | "std::thread::functions::panicking" | "std::panicking::panicking") || is_in(path, "std::panicking::panic_count")
}

/// What those do. They only know where some memory begins and how much of it there is: none of them looks into it or writes there, but for the copy that one makes that gives somebody more of it.
pub fn of_memory(does: Does) -> Outside {
    let has = match does {
        Does::Room { .. } => Has::Empty,
        Does::Resizes { .. } => Has::New,
        _ => Has::Inputs,
    };
    Outside { writes: Writes::Nothing, has, does, by_types: true, ..Outside::quiet() }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything in the library that the compiler gives an overflow check for the project, with each kind of number and each way to count.
    const NUMBERS: &str = include_str!("../../../tests/handed/writes/overflows.rs");

    /// `outer -> middle -> inner -> ?`, and nobody knows that last one. `beside` has nothing to do with it.
    #[test]
    fn what_nobody_knows_is_open_for_all_callers() {
        let names = ["my::outer", "my::middle", "my::inner", "my::beside"];
        let pieces = |last: &str| Pieces {
            names: names.map(String::from).to_vec(),
            links: vec![(0, 1), (1, 2)],
            outer: vec![(2, last.into())],
            place: names.iter().enumerate().map(|(at, name)| (name.to_string(), at as u32)).collect(),
            ..Pieces::default()
        };
        let said = |last: &str| {
            let all = summed(pieces(last));
            names.map(|one| all[one].open.as_deref().map(String::from))
        };
        let why = Some("calls `somebody_from_elsewhere`, and nobody here knows what that is for".to_string());
        let (open, known) = (said("somebody_from_elsewhere"), said("getpid"));
        assert!(open[..3].iter().all(|one| *one == why) && open[3] == known[3] && !known.contains(&why), "{open:?} {known:?}");
    }

    fn of_this_compiler() -> Pieces {
        let asked = std::process::Command::new("rustc").args(["--print", "target-libdir"]).output().unwrap();
        pieces(Path::new(String::from_utf8(asked.stdout).unwrap().trim()), &mut BitcodeIndex::default())
    }

    /// The machine code says who calls something of which only the running program knows where it is, and that goes for everybody who gets there. But whoever crashes shows what he's handed, and nobody follows that.
    #[test]
    fn only_the_code_says_that_nobody_gets_called() {
        let names = [
            "std::fs::outer", "std::fs::inner", "std::fs::beside", "core::result::unwrap_failed", "core::panicking::panic_fmt", "core::option::unwrap_failed", "core::str::only_later_fail", "std::fs::with_path",
            "std::sys::fs::with_native_path", "std::sys::fs::File::fmt", "std::sys::fs::copy",
        ];
        let pieces = Pieces {
            names: names.map(String::from).to_vec(),
            links: vec![(0, 1), (2, 4), (7, 8)],
            place: names.iter().enumerate().map(|(at, name)| (name.to_string(), at as u32)).collect(),
            calling_unknown: vec![1, 8, 9, 10],
            ..Pieces::default()
        };
        let all = summed(pieces);
        let calling: Vec<&str> = names.into_iter().filter(|one| all[*one].calls == Calls::Now).collect();
        // `copy` only calls the system that way, and `with_path` hands over a closure of its own
        assert_eq!(calling, ["std::fs::outer", "std::fs::inner", "core::result::unwrap_failed", "core::panicking::panic_fmt", "core::str::only_later_fail", "std::sys::fs::with_native_path", "std::sys::fs::File::fmt"]);
    }

    /// Each of these was wrong once, or would be if its rule were missing. Programs: `tests/rebuild/open/rust_table.rs`.
    /// The finished table for this compiler, one line for each function: `HOLDS_CLAIMS=FILE ./test.sh --ignored prints_the_table_of_rust`.
    #[test]
    #[ignore = "it only prints"]
    fn prints_the_table_of_rust() {
        let to = std::env::var_os("HOLDS_CLAIMS").expect("HOLDS_CLAIMS says where the list goes");
        let table = summed(of_this_compiler());
        let mut lines: Vec<String> = table.iter().map(|(name, one)| {
            let open = one.open.as_deref().unwrap_or("-");
            format!("{}\t{}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{}\t{:?}\t{:?}\t{open}", path_of(name), shown(name), one.calls, one.runs, one.has, one.writes, one.keeps, one.is_alone, one.does, one.needs)
        }).collect();
        lines.sort();
        std::fs::write(to, format!("path\tname\tcalls\truns\thas\twrites\tkeeps\talone\tdoes\tneeds\topen\n{}\n", lines.join("\n"))).unwrap();
    }

    /// `library.tsv`: what somebody has written out there may only claim more than the compiled code shows if the line names what it leaves out. What comes back (`has`) no code says by itself,
    /// and that only numbers get written, and where, stands in `why`.
    #[test]
    fn no_line_says_less_than_the_code() {
        use super::super::told::{in_version, lines, usual};
        let said = String::from_utf8(std::process::Command::new("rustc").arg("-V").output().unwrap().stdout).unwrap();
        let version = said.trim_start_matches("rustc ").split('.').take(2).collect::<Vec<_>>().join(".");
        // What the library keeps to itself has no place in the table. It gets one here
        let read = || {
            let mut all = of_this_compiler();
            let more: Vec<(String, u32)> = all.names.iter().enumerate().filter(|one| lines().contains_key(&*usual(&shown(one.1)))).map(|(at, name)| (name.clone(), at as u32)).collect();
            more.into_iter().for_each(|(name, at)| _ = all.place.entry(name).or_insert(at));
            all
        };
        let code = summed_with(read(), &Lines::default());
        let called: Vec<(&Text, String)> = code.keys().map(|one| (one, usual(&shown(one)))).collect();
        let mut bad = Vec::new();
        for (name, line) in lines() {
            let meant: Vec<&Text> = called.iter().filter(|one| one.1 == *name).map(|one| one.0).collect();
            if meant.is_empty() {
                bad.push(format!("{name}: this compiler has no such function"));
            }
            let but: Vec<&str> = line.but.iter().filter_map(|one| in_version(one, &version)).collect();
            let named = but.iter().filter_map(|one| Needs::word(one)).fold(Needs::NOTHING, |all, one| all | one);
            let mut rest = read();
            let is_named = |more: &str| -> Vec<bool> { rest.names.iter().map(|one| but.contains(&&*(usual(&shown(one)) + more))).collect() };
            let (ends, calls_itself) = (is_named(""), is_named("*"));
            rest.links.retain(|one| !ends[one.0 as usize]);
            rest.outer.retain(|one| !ends[one.0 as usize]);
            rest.calling_unknown.retain(|one| !ends[*one as usize] && !calls_itself[*one as usize]);
            let ways = unknown_ways(&rest, name);
            let without = summed_with(rest, &Lines::default());
            for one in meant {
                let (shows, left) = (&code[one], &without[one]);
                let left_out = shows.needs.without(line.needs.unwrap_or(shows.needs)).without(named);
                if left_out != Needs::NOTHING {
                    bad.push(format!("{name}: needs {left_out:?}"));
                }
                if line.calls.is_some_and(|one| one > left.calls) {
                    bad.push(format!("{name}: calls {:?}, by way of\n    {}", left.calls, ways.join("\n    ")));
                }
                if line.writes.is_some_and(|one| one > left.writes) && left.writes < Writes::Typed {
                    bad.push(format!("{name}: writes {:?}", left.writes));
                }
                if line.keeps.is_some_and(|one| one > left.keeps) || line.is_alone.is_some_and(|one| one && !left.is_alone) {
                    bad.push(format!("{name}: keeps {:?}, is alone: {}", left.keeps, left.is_alone));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// How this function gets to a call of which only the running program knows where it leads.
    fn unknown_ways(pieces: &Pieces, name: &str) -> Vec<String> {
        let usual = |at: u32| super::super::told::usual(&shown(&pieces.names[at as usize]));
        let mut links: Vec<(u32, u32)> = pieces.links.clone();
        links.extend(pieces.outer.iter().filter_map(|(from, name)| Some((*from, *pieces.place.get(name)?))));
        let mut ways: Vec<(u32, String)> = (0..pieces.names.len() as u32).filter(|one| usual(*one) == name).map(|one| (one, usual(one))).collect();
        let mut seen: FxHashSet<u32> = ways.iter().map(|one| one.0).collect();
        let mut at = 0;
        while let Some((from, way)) = ways.get(at).cloned() {
            let more: Vec<u32> = links.iter().filter(|one| one.0 == from && !CRASHES.iter().any(|what| is_in(&path_of(&pieces.names[one.1 as usize]), what))).map(|one| one.1).filter(|one| seen.insert(*one)).collect();
            ways.extend(more.into_iter().map(|one| (one, format!("{way} > {}", usual(one)))));
            at += 1;
        }
        ways.into_iter().filter(|one| pieces.calling_unknown.contains(&one.0)).map(|one| one.1).collect()
    }

    #[test]
    fn what_the_library_does_with_what_it_gets() {
        let all = of_this_compiler();
        let names: Vec<String> = all.place.keys().cloned().collect();
        let table = summed(all);
        let of = |path: &str| {
            let found: Vec<&Outside> = names.iter().filter(|one| path_of(one) == path).map(|one| &table[&**one]).collect();
            assert!(!found.is_empty(), "{path}");
            found
        };
        // They write to whoever wants to have it, or show what somebody has made
        for path in ["std::time::Instant::fmt", "std::time::SystemTime::fmt", "std::time::SystemTimeError::fmt", "core::result::unwrap_failed", "core::panicking::panic_fmt", "core::fmt::write", "std::io::stdio::_print"] {
            assert!(of(path).iter().all(|one| one.calls == Calls::Now), "{path}");
        }
        // Somebody else gets to hear what's in there
        for path in ["core::str::converts::from_utf8", "core::option::expect_failed", "core::panicking::panic", "core::result::unwrap_failed", "str::fmt", "str::to_lowercase"] {
            assert!(of(path).iter().all(|one| one.keeps <= Keeps::Bytes), "{path}");
        }
        // All of them are still called that, in every version
        for path in LISTS_FROM_OUTSIDE {
            assert!(of(path).iter().all(|one| one.keeps == Keeps::Nothing), "{path}");
        }
        // They can't call anybody whom somebody else has brought along. Where `_open` itself has the system's function in a register (up to 1.86) or out of a list (since 1.100), all of them may stay `Now`: that's only too careful.
        // `library.tsv` has a line about `_open`, so only the compiled code by itself shows which it is
        let code = summed_with(of_this_compiler(), &Lines::default());
        let is_plain = names.iter().filter(|one| path_of(one) == "std::fs::OpenOptions::_open").all(|one| code[&**one].calls == Calls::Nobody);
        for path in ONLY_THEIR_OWN_ERRORS.iter().filter(|path| is_plain && names.iter().any(|one| path_of(one) == **path)) {
            assert!(of(path).iter().all(|one| one.calls == Calls::Nobody), "{path}");
        }
        // Whoever only hands it on doesn't say anything about it: the one who gets it does
        for path in HANDS_ON {
            assert!(of(path).iter().all(|one| (one.calls, one.keeps, one.writes) == (Calls::Now, Keeps::Nothing, Writes::Typed)), "{path}");
        }
        // Somebody else gets a turn
        for path in ["std::io::stdio::_print", "std::path::Path::is_dir", RANDOM_KEYS, "std::sys::sync::mutex::futex::Mutex::lock_contended", "std::time::Instant::now"] {
            assert!(of(path).iter().all(|one| !one.is_alone), "{path}");
        }
        // Not by a crash alone: the hook gets its turn from the search itself, whoever it is that crashes. See `tests/rebuild/open/rust_hook.rs`
        for path in ["core::panicking::panic_fmt", "core::cell::panic_already_borrowed", "core::str::slice_error_fail", "core::option::expect_failed"] {
            assert!(of(path).iter().all(|one| one.is_alone), "{path}");
        }
        for path in ["core::panicking::panic", "core::panicking::panic_bounds_check", "core::option::unwrap_failed", "core::panicking::panic_const::panic_const_div_by_zero"] {
            assert!(of(path).iter().all(|one| one.does == Does::Crashes), "{path}");
        }
        for path in THROWS.iter().filter(|one| names.iter().any(|name| path_of(name) == **one)) {
            for one in of(path) {
                let calls = if ASK_NO_HOOK.contains(path) { Calls::Nobody } else { Calls::Now };
                assert_eq!((&one.does, one.calls, one.keeps), (&Does::Crashes, calls, Keeps::Everything), "{path}");
            }
        }
        assert!(of("std::panicking::payload_as_str").iter().all(|one| one.does == Does::Anything));
        // And this is all that `Once` calls
        assert!(of(ONCE).iter().all(|one| one.runs == Runs::Behind(3, 32, &[Gets::Input(2), Gets::Anything])));
        // Whoever keeps a function for later never has a good line
        for path in KEEPS.iter().filter(|one| !one.ends_with("OUTPUT_CAPTURE")) {
            let found = names.iter().filter(|one| is_in(&path_of(one), path) && table[&***one].open.is_none());
            assert!(found.into_iter().all(|one| (table[&**one].calls, table[&**one].keeps) == (Calls::Always, Keeps::Everything)), "{path}");
        }
    }

    /// The hook for crashes, the program's arguments, a function that `memchr` has chosen: all of them lie in variables of the library, and whoever looks there stays open.
    #[test]
    fn a_variable_is_only_known_if_somebody_has_read_it() {
        let all = of_this_compiler();
        // The one without a name is from a section of its own
        let variables: Vec<(String, Option<bool>)> = all.place.iter().filter(|one| all.names[*one.1 as usize].is_empty()).map(|one| (one.0.clone(), all.plain.get(one.1).copied())).collect();
        let table = summed(all);
        let of = |name: &str| variables.iter().filter(|one| is_in(&path_of(&one.0), name)).map(|one| table[&*one.0].open.is_none()).collect::<Vec<_>>();
        for (name, word) in VARIABLES {
            // That one has two names
            let found = if name.ends_with("SLICE") { of("alloc") } else { of(name) };
            assert!(found.iter().any(|one| *one), "{name}: {found:?}");
            assert!(variables.iter().filter(|one| is_in(&path_of(&one.0), name)).all(|one| table[&*one.0].needs == Needs::word(word).unwrap_or_default()), "{name}");
        }
        assert!(of("core::unicode::unicode_data::white_space::WHITESPACE_MAP").iter().all(|one| *one));
        for name in ["std::panicking::HOOK", "std::panicking::EMPTY_PANIC", "std::thread::spawnhook::SPAWN_HOOKS"] {
            assert_eq!(of(name), [false], "{name}");
        }
        assert!(!of("memchr::arch::x86_64::memchr").is_empty() && !of("memchr::arch::x86_64::memchr").contains(&true));
        // And no other one that somebody can change
        let known: Vec<String> = variables.iter().filter(|one| one.1 != Some(true) && table[&*one.0].open.is_none()).map(|one| path_of(&one.0)).collect();
        assert!(known.iter().all(|one| VARIABLES.iter().any(|listed| is_in(one, listed.0))), "{known:#?}");
    }

    /// What C's library says about its functions goes for Rust as well, `open` and "nobody has asked yet" too.
    #[test]
    fn what_is_open_in_c_is_open_in_rust() {
        let of = |name: &str| {
            let mut table = FxHashMap::default();
            add_strange(&mut table, &name.into(), &FxHashSet::default());
            table.remove(name)
        };
        let is_open = |name: &str| of(name).is_none_or(|one| one.open.is_some());
        let (open, known) = (["dlsym", "syscall", "signal", "sigaction", "pthread_getspecific", "funopen", "somebody_from_elsewhere"], ["getpid", "strlen", "read", "llvm.memcpy"]);
        assert_eq!(open.iter().filter(|one| !is_open(one)).collect::<Vec<_>>(), Vec::<&&str>::new());
        assert_eq!(known.iter().filter(|one| is_open(one)).collect::<Vec<_>>(), Vec::<&&str>::new());
        // The project's own C has another one of the same name
        let mut table = FxHashMap::default();
        add_strange(&mut table, &"getpid".into(), &FxHashSet::from_iter(["getpid".into()]));
        assert!(table.is_empty());
    }

    /// Everything in there that has a time limit says `waits`, and nothing but what tells the time needs the clock.
    #[test]
    fn a_time_limit_needs_no_clock() {
        let asked = std::process::Command::new("rustc").args(["--print", "target-libdir"]).output().unwrap();
        let (table, ..) = read(Path::new(String::from_utf8(asked.stdout).unwrap().trim()));
        let of = |word: &str| {
            let word = Needs::word(word).unwrap();
            table.iter().filter(move |one| one.1.needs.has(word)).map(|one| shown(one.0)).filter(|one| is_in(&one.replace('<', ""), "std")).collect::<Vec<_>>()
        };
        let (clock, waits) = (of("clock"), of("waits"));
        assert!(clock.iter().all(|one| one.contains("time::")) && clock.iter().any(|one| one.contains("Instant")) && clock.iter().any(|one| one.contains("SystemTime")), "{clock:#?}");
        for one in ["TcpStream", "Condvar", "sleep", "park_timeout", "Barrier"] {
            assert!(waits.iter().any(|name| name.contains(one)), "{one}: {waits:#?}");
        }
    }

    #[test]
    fn what_may_overflow_is_known() {
        let folder = std::env::temp_dir().join(format!("holds-overflows-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("all.rs"), NUMBERS).unwrap();
        let args = ["--edition=2021", "--crate-type=lib", "-Awarnings", "-Copt-level=0", "-Coverflow-checks=on", "-Csymbol-mangling-version=v0", "--emit=llvm-ir", "-o", "all.ll", "all.rs"];
        let done = std::process::Command::new("rustc").args(args).current_dir(&folder).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        let text = std::fs::read_to_string(folder.join("all.ll")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let (mut now, mut found) = ("", std::collections::BTreeMap::new());
        for line in text.lines() {
            if line.starts_with("define") {
                now = line.split_once('@').map_or("", |one| one.1.split('(').next().unwrap_or(""));
            } else if line == "}" {
                now = ""; // names follow that nobody defines here
            } else if !now.is_empty() && line.contains("panic_const") && line.contains("_overflow") {
                found.insert(shown(now), now);
            }
        }
        // One more for each step
        let only_counts = |path: &str| path.starts_with("core::iter::adapters::") || path.starts_with("core::slice::iter::Iter") || path.contains("::Iterator::count") || path.contains("::Iterator::position");
        let unknown: Vec<_> = found.iter().filter(|one| !one.0.starts_with("all::") && !may_overflow(one.1) && !only_counts(&path_of(one.1)) && !only_counts(one.0)).collect();
        assert!(found.len() > 200 && unknown.is_empty(), "{unknown:#?}");
    }
}
