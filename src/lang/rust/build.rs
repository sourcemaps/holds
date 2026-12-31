//! Compiles one crate to LLVM IR with the project's own `rustc`, unless nothing has changed since the last time.

use super::plan::{Call, Kept, Plan, hash, stem_of, tool};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// Some compiler here doesn't know `-Zthreads`. Nothing but time depends on it.
static NO_THREADS: AtomicBool = AtomicBool::new(false);

/// A copy of the project's files, some of them with something of ours in them.
#[derive(Clone)]
pub struct Copy {
    pub folder: PathBuf,
    /// What it's a copy of.
    pub of: PathBuf,
    /// Another number for other texts.
    pub mark: u64,
}

pub struct How<'a> {
    pub plan: &'a Plan,
    pub call: &'a Call,
    pub kept: &'a Kept<'a>,
    pub is_debug: bool,
    pub copy: Option<Copy>,
    /// Operators in generic code only show there.
    pub with_mir: bool,
    pub changed: &'a [PathBuf],
}

#[derive(Clone, Default)]
pub struct Made {
    /// Where the pieces of LLVM IR are.
    pub units: Vec<PathBuf>,
    pub mir: PathBuf,
    /// Everything that was read for it.
    pub sources: Vec<PathBuf>,
    /// Those that didn't come out of the copy: those that are the same there, and those of which something names the whole path.
    pub not_copied: Vec<PathBuf>,
    pub said: Vec<Said>,
    /// What other crates need of it.
    pub for_others: PathBuf,
    /// Nothing had to be compiled.
    pub is_old: bool,
}

/// What the compiler has said about a place.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Said {
    pub code: String,
    pub what: String,
    /// Nothing if it's about no place.
    pub file: PathBuf,
    pub from: usize,
    pub line: u32,
    /// Where the macro is used that it comes from.
    pub used: Option<(PathBuf, u32)>,
}

pub fn stamp(path: &Path) -> u64 {
    // Not when it was written, because anybody can set that: this time moves with every change, also with that of the other one
    let Ok(one) = std::fs::metadata(path) else { return 0 };
    let time = one.ctime().wrapping_mul(1_000_000_000).wrapping_add(one.ctime_nsec()) as u64;
    (time ^ one.ino().wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_add(one.len()) | 1
}

/// Without `.` and `..`
pub fn direct(path: &Path) -> PathBuf {
    path.components().fold(PathBuf::new(), |mut all, one| {
        match one {
            Component::CurDir => {}
            Component::ParentDir => drop(all.pop()),
            one => all.push(one),
        }
        all
    })
}

/// As the compiler has opened them. With a link in front of it, `..` leads somewhere else than the name says.
fn names_in(list: &Path, folder: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(list).unwrap_or_default();
    text.lines().filter_map(|one| one.strip_suffix(':')).map(|one| folder.join(one.replace("\\ ", " "))).collect()
}

/// What the list says that the compiler writes about the files it has read.
pub fn sources_in(list: &Path, folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = names_in(list, folder).iter().map(|one| direct(one)).collect();
    all.sort();
    all.dedup();
    all
}

impl Copy {
    pub fn real(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.folder).map_or(path.into(), |one| self.of.join(one))
    }

    pub fn inside(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.of).map_or(path.into(), |one| self.folder.join(one))
    }
}

impl How<'_> {
    fn name(&self) -> String {
        format!("{}{}{}", self.call.stem, if self.copy.is_some() { "+lines" } else { "" }, if self.is_debug { "+debug" } else { "" })
    }

    fn folder(&self) -> PathBuf {
        self.copy.as_ref().map_or(self.call.folder.clone(), |one| one.inside(&self.call.folder))
    }

    fn sources(&self) -> Vec<PathBuf> {
        self.read_from().into_iter().map(|one| self.copy.as_ref().map_or(one.clone(), |copy| copy.real(&one))).collect()
    }

    fn read_from(&self) -> Vec<PathBuf> {
        sources_in(&self.kept.join("ir").join(self.name() + ".d"), &self.folder())
    }

    /// The same text only comes out again if all of this is the same, and the sources.
    fn key(&self, used: &FxHashMap<String, PathBuf>) -> String {
        let args = hash(format!("{:?} {:?}", self.call.args, self.call.env).as_bytes());
        let mut key = format!("{} {args} {} {} {}\n", stamp(&self.plan.rustc), self.plan.only_debug_unwinds, self.with_mir, self.copy.as_ref().map_or(0, |one| one.mark));
        // Macros, and what cargo has made for them
        let files = self.call.args.iter().filter_map(|one| one.split_once('=')).map(|one| Path::new(one.1)).filter(|one| one.is_absolute());
        for one in files.chain(self.call.uses.iter().filter_map(|one| used.get(one).map(PathBuf::as_path))) {
            key += &format!("{} {}\n", stamp(one), one.display());
        }
        key
    }

    fn said(&self, text: &str, is_error: bool) -> Vec<Said> {
        let real = |name: &str| {
            let path = direct(&self.folder().join(name));
            self.copy.as_ref().map_or(path.clone(), |copy| copy.real(&path))
        };
        let one = |one: Value| {
            let (what, code) = (one["message"].as_str()?, one["code"]["code"].as_str().unwrap_or(""));
            if is_error && (one["level"] != "error" || what.starts_with("aborting due to")) || !is_error && !WANTED.contains(&code) {
                return None;
            }
            let all = one["spans"].as_array()?;
            let span = all.iter().find(|one| one["is_primary"] == true).or(all.first());
            let number = |span: &Value, what: &str| span[what].as_u64().unwrap_or(0) as usize;
            let mut outer = span;
            while let Some(next) = outer.map(|one| &one["expansion"]["span"]).filter(|one| one.is_object()) {
                outer = Some(next);
            }
            let place = |span: &Value| (real(span["file_name"].as_str().unwrap_or("")), number(span, "line_start") as u32);
            let (file, line) = span.map_or_else(Default::default, place);
            let is_by_macro = span.is_some_and(|one| one["expansion"].is_object());
            // If a crate is missing, the notes say what isn't installed, and how to get it
            let notes = one["children"].as_array().into_iter().flatten().filter(|_| code == "E0463").filter_map(|one| one["message"].as_str());
            let what = std::iter::once(what).chain(notes).collect::<Vec<_>>().join("; ");
            Some(Said { code: code.into(), what, file, line, from: span.map_or(0, |one| number(one, "byte_start")), used: outer.filter(|_| is_by_macro).map(place) })
        };
        text.lines().filter_map(|line| one(serde_json::from_str(line).ok()?)).collect()
    }

    /// The lines with one of `WANTED`, and whether only a fresh run can tell how often one of them is there. Most can only be there once.
    /// `has_each`: the compiler doesn't leave out what it has said before.
    fn wanted<'a>(&self, text: &'a str, has_each: bool) -> (Vec<&'a str>, bool) {
        let (mut seen, mut is_unsure) = (FxHashSet::default(), false);
        let mut repeated: FxHashMap<String, Vec<(usize, usize)>> = FxHashMap::default();
        let mut may_be_twice = |span: &Value| {
            let (file, place) = (span["file_name"].as_str().unwrap_or(""), span["byte_start"].as_u64().unwrap_or(0) as usize);
            let read = || super::read::repeated(&std::fs::read_to_string(self.folder().join(file)).unwrap_or_default());
            span["expansion"].is_object() || repeated.entry(file.into()).or_insert_with(read).iter().any(|one| one.0 < place && place < one.1)
        };
        let counts = |line: &&str| {
            let one: Value = serde_json::from_str(line).unwrap_or_default();
            let is_twice = !seen.insert(format!("{} {}", one["message"], one["spans"]));
            let may_be = (is_twice || !has_each) && may_be_twice(&one["spans"][0]);
            is_unsure |= may_be;
            !is_twice || may_be
        };
        let all = text.lines().filter(|one| WANTED.iter().any(|code| one.contains(code))).filter(counts).collect();
        (all, is_unsure)
    }

    /// What's set for `cfg(..)`, such as `unix` or `feature="std"`.
    pub fn set(&self) -> FxHashSet<String> {
        let (file, key) = (self.kept.join("ir").join(self.name() + ".cfg"), self.key(&FxHashMap::default()));
        let old = std::fs::read_to_string(&file).ok().and_then(|one| Some(one.strip_prefix(&key)?.to_string()));
        let text = old.unwrap_or_else(|| {
            let mut command = tool(&self.plan.rustc, &self.call.folder);
            command.args(self.args(&FxHashMap::default())).args(["--print", "cfg"]).envs(self.call.env.iter().map(|one| (&one.0, &one.1)));
            let text = command.output().map(|one| String::from_utf8_lossy(&one.stdout).into_owned()).unwrap_or_default();
            let _ = std::fs::create_dir_all(self.kept.join("ir")).and_then(|_| std::fs::write(&file, key + &text));
            text
        });
        text.lines().map(String::from).collect()
    }

    /// `used`: the crates that this one uses, by their stems. Error: what the compiler has said.
    pub fn run(&self, used: &FxHashMap<String, PathBuf>) -> Result<Made, Vec<Said>> {
        // For a crate with macros, versions before 1.87 or so want whole libraries of all that it uses, although nobody links it here
        let wants_whole = |all: &Vec<Said>| all.iter().any(|one| one.what.contains("required to be available in rlib format"));
        self.run_with(used, false).or_else(|all| if wants_whole(&all) { self.run_with(used, true) } else { Err(all) })
    }

    fn run_with(&self, used: &FxHashMap<String, PathBuf>, is_whole: bool) -> Result<Made, Vec<Said>> {
        let ir = self.kept.join("ir");
        let file = |end: &str| ir.join(self.name() + end);
        let (folder, list, said, key) = (file(""), file(".d"), file(".said"), file(".key"));
        let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
        let made = |is_old: bool| {
            let mut units: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.extension().is_some_and(|one| one == "ll")).collect();
            units.sort();
            let not_copied = self.copy.as_ref().map_or(vec![], |copy| {
                let is_there = |one: &&PathBuf| copy.folder.canonicalize().is_ok_and(|folder| one.canonicalize().is_ok_and(|one| one.starts_with(folder)));
                names_in(&list, &self.folder()).iter().filter(|one| !is_there(one)).map(|one| copy.real(&direct(one))).collect()
            });
            Made { not_copied, units, mir: file(".mir"), sources: self.sources(), said: self.said(&read(&said), false), for_others: for_others(self.kept, self.call, self.is_debug), is_old }
        };
        let for_others = for_others(self.kept, self.call, self.is_debug);
        // What the compiler finds now may be something else when it's done
        let now = self.key(used);
        let with_sources = |all: &[PathBuf]| now.clone() + &all.iter().map(|one| format!("{} {}\n", stamp(one), one.display())).collect::<String>();
        if let Ok(old) = std::fs::read_to_string(&key) {
            let sources = self.sources();
            let is_same = !sources.iter().any(|one| self.changed.contains(one)) && (!self.call.is_used || self.call.is_linked || for_others.is_file());
            if is_same && old == with_sources(&sources) && has_same_env(&read(&list), &self.call.env) {
                return Ok(made(true));
            }
        }
        let fail = |what: String| vec![Said { what, code: String::new(), file: PathBuf::new(), from: 0, line: 0, used: None }];
        let _ = std::fs::remove_file(&key);
        let _ = std::fs::remove_dir_all(&folder);
        for one in [&folder, for_others.parent().unwrap_or(&folder)] {
            std::fs::create_dir_all(one).map_err(|why| fail(format!("{}: {why}", one.display())))?;
        }
        if self.is_debug {
            let _ = std::fs::remove_file(&for_others); // it may only be a link to the other one
        }
        let begun = SystemTime::now();
        let mut args = self.args(used);
        if is_whole {
            self.make_whole(&mut args, &folder);
        }
        let mut emit = format!("--emit=llvm-ir,dep-info={}", list.display());
        if self.call.is_used && !self.call.is_linked {
            emit += &format!(",metadata={}", for_others.display());
        }
        let mir = format!("mir={}", file(".mir").display());
        let saved = self.kept.join("inc").join(self.name());
        let is_first = !saved.is_dir();
        // Threads need `RUSTC_BOOTSTRAP`. If the next build came without it, the compiler would throw away all that it has saved, so that stays the same.
        // But it also unlocks `#![feature(..)]`, and then something would compile here that doesn't otherwise. (A comment can stand before the bracket.)
        let asks_for_features = read(&self.call.source).split("feature").skip(1).any(|one| one.trim_start().starts_with(['(', '/']));
        let command = |is_unlocked: bool, emit: String| {
            let mut command = tool(&self.plan.rustc, &self.folder());
            command.args(&args).env_remove("RUSTC_WRAPPER").env_remove("RUSTC_BOOTSTRAP").envs(self.call.env.iter().map(|one| (&one.0, &one.1)));
            command.arg(emit).arg("--out-dir").arg(&folder).stdin(self.kept.held());
            if is_unlocked {
                command.env("RUSTC_BOOTSTRAP", "1");
            }
            command
        };
        let output = |command: &mut Command| command.output().map_err(|why| fail(format!("rustc: {why}")));
        let run = |is_unlocked: bool, has_threads: bool| {
            let has_mir = self.with_mir && is_unlocked;
            let mut command = command(is_unlocked, if has_mir { format!("{emit},{mir}") } else { emit.clone() });
            command.args(has_mir.then_some(SPANS)).args(is_unlocked.then_some(EACH)).args(self.call.is_ours.then(|| format!("-Cincremental={}", saved.display())));
            if has_threads {
                command.arg(format!("-Zthreads={}", std::thread::available_parallelism().map_or(4, |one| one.get()).min(16)));
            }
            output(&mut command)
        };
        let mut is_unlocked = self.call.is_ours && !asks_for_features && !NO_THREADS.load(Ordering::Relaxed);
        let mut out = run(is_unlocked, is_unlocked && is_first)?;
        if is_unlocked && !out.status.success() && ["-Z", "threads", "internal compiler error"].iter().any(|one| String::from_utf8_lossy(&out.stderr).contains(one)) {
            NO_THREADS.store(true, Ordering::Relaxed);
            is_unlocked = false;
            out = run(false, false)?;
        }
        // It compiles as it is, and only what else it says needs to be unlocked
        if self.with_mir && !is_unlocked && out.status.success() {
            let second = output(command(true, format!("--emit={mir}")).arg(SPANS))?;
            if !second.status.success() {
                out = second;
            }
        }
        // With what's saved from the last time, it says some things twice after a change. Only a fresh run can tell whether they are there twice
        if self.call.is_ours && !(is_unlocked && is_first) && out.status.success() && self.wanted(&String::from_utf8_lossy(&out.stderr), is_unlocked).1 {
            let fresh = file(".fresh");
            let second = output(command(true, format!("--emit=metadata={}", fresh.display())).arg(EACH))?;
            out = if second.status.success() { second } else { out };
            let _ = std::fs::remove_file(fresh);
        }
        let text = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            let mut all = self.said(&text, true);
            // With threads, the compiler says them in any order. The first one is the reason for everything else, and it has to be the same one each time
            all.sort_by(|a, b| (&a.file, a.line, a.from, &a.what).cmp(&(&b.file, b.line, b.from, &b.what)));
            all.dedup_by(|a, b| (&a.file, a.from, &a.what) == (&b.file, b.from, &b.what));
            return Err(if all.is_empty() { fail(format!("rustc didn't work: {}", text.lines().last().unwrap_or(""))) } else { all });
        }
        let _ = std::fs::write(&said, self.wanted(&text, true).0.join("\n"));
        // Whatever somebody has changed since then isn't in there for sure
        let sources = self.sources();
        if !self.is_debug {
            let has_debug = !self.call.is_ours && sources.iter().any(|one| says_debug(one));
            let _ = std::fs::write(ir.join(format!("{}.files", self.call.stem)), sources.iter().map(|one| format!("{}\n", one.display())).collect::<String>());
            let _ = std::fs::write(ir.join(format!("{}.debug", self.call.stem)), if has_debug { "yes" } else { "no" });
            let _ = std::fs::write(ir.join(format!("{}.safe", self.call.stem)), if sources.iter().all(|one| says_nothing_unsafe(one)) { "yes" } else { "no" });
        }
        let is_new = |one: &PathBuf| std::fs::metadata(one).is_ok_and(|one| SystemTime::UNIX_EPOCH + Duration::new(one.ctime().max(0) as u64, one.ctime_nsec() as u32) + Duration::from_millis(5) > begun);
        if !sources.iter().any(is_new) {
            let _ = std::fs::write(&key, with_sources(&sources));
        }
        Ok(made(false))
    }

    /// A library that only has what's in the `.rmeta` is whole enough.
    fn make_whole(&self, args: &mut Vec<String>, folder: &Path) {
        let near = for_others(self.kept, self.call, self.is_debug).with_file_name("");
        for one in std::fs::read_dir(&near).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.extension().is_some_and(|one| one == "rmeta")) {
            let data = std::fs::read(&one).unwrap_or_default();
            let head = format!("!<arch>\n{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", "lib.rmeta/", 0, 0, 0, 644, data.len());
            let _ = std::fs::write(whole(&one, folder), [head.as_bytes(), &data, &b"\n"[..data.len() % 2]].concat());
        }
        let named = args.iter().filter_map(|one| one.split_once('=')).filter(|one| Path::new(one.1).starts_with(&near) && !one.0.starts_with('-'));
        let more: Vec<String> = named.flat_map(|one| ["--extern".into(), format!("{}={}", one.0, whole(Path::new(one.1), folder).display())]).collect();
        args.extend(more);
        args.push(format!("-Ldependency={}", folder.display()));
    }

    /// Everything except for what has to come out.
    fn args(&self, used: &FxHashMap<String, PathBuf>) -> Vec<String> {
        let option = |name: &str, is_on: bool| format!("-C{name}={}", if is_on { "on" } else { "off" });
        // Cargo may say something else about these behind it
        let mut args = vec![option("debug-assertions", self.is_debug), option("overflow-checks", self.is_debug)];
        let is_not_ours = |one: &str| {
            let for_release = ["debug-assertions", "overflow-checks"].iter().any(|name| one.starts_with(name));
            OURS.iter().any(|name| one.starts_with(name)) || self.is_debug && (for_release || self.plan.only_debug_unwinds && one.starts_with("panic="))
        };
        let mut all = self.call.args.iter().peekable();
        while let Some(one) = all.next() {
            let has_value = ["--emit", "--out-dir", "--cap-lints", "--error-format", "--json"];
            if one == "-C" && all.peek().is_some_and(|next| is_not_ours(next)) || has_value.contains(&&**one) {
                all.next();
            } else if one.strip_prefix("-C").is_some_and(|one| !one.is_empty() && is_not_ours(one)) || has_value.iter().any(|name| one.strip_prefix(name).is_some_and(|rest| rest.starts_with('='))) {
            } else if one == "--crate-type" && all.peek().is_some_and(|one| *one != "proc-macro") {
                // A program would want what it uses as a whole, and not only what it's called
                args.push("--crate-type=lib".into());
                all.next();
            } else if args.last().is_some_and(|one| one == "--extern") && let Some(other) = stem_of(one).and_then(|one| used.get(one)) {
                args.push(format!("{}={}", one.split('=').next().unwrap_or(""), other.display()));
            } else if self.call.folder.join(one) == self.call.source && let Some(copy) = &self.copy {
                args.push(if Path::new(one).is_absolute() { copy.inside(Path::new(one)).display().to_string() } else { one.clone() });
            } else {
                args.push(one.clone());
            }
        }
        let for_others = for_others(self.kept, self.call, self.is_debug);
        if let Some(folder) = for_others.parent() {
            args.push(format!("-Ldependency={}", folder.display()));
        }
        if let Some(copy) = &self.copy {
            args.push(format!("--remap-path-prefix={}={}", copy.folder.display(), copy.of.display()));
        }
        if self.call.is_ours && !self.is_debug {
            args.extend(WANTED.map(|one| format!("--force-warn={one}")));
        }
        let fixed = [
            "-Copt-level=0", "-Cdebuginfo=2", "-Clink-dead-code=yes", "-Ccollapse-macro-debuginfo=yes", "-Csymbol-mangling-version=v0", "-Clto=off",
            "-Cembed-bitcode=no", "-Cno-prepopulate-passes", "--cap-lints=allow", "--error-format=json", "--json=diagnostic-short",
        ];
        args.extend(fixed.map(String::from));
        args.push(format!("-Ccodegen-units={}", if self.call.is_ours { 64 } else { 16 }));
        args
    }
}

fn whole(library: &Path, folder: &Path) -> PathBuf {
    folder.join(library.file_name().unwrap_or_default()).with_extension("rlib")
}

/// Usually it says the same about the same place only once, even if a macro has written that place twice.
const EACH: &str = "-Zdeduplicate-diagnostics=no";

/// The lines of everything that comes out before LLVM IR.
const SPANS: &str = "-Zmir-include-spans=yes";

/// What other crates need of this one.
fn for_others(kept: &Path, call: &Call, is_debug: bool) -> PathBuf {
    kept.join(if is_debug { "made+debug" } else { "made" }).join(format!("lib{}.rmeta", call.stem))
}

/// Puts a crate that's the same in a debug build to the others there. The compiler may only find one of each.
pub fn same_in_debug(kept: &Path, call: &Call) -> Option<PathBuf> {
    let (from, to) = (for_others(kept, call, false), for_others(kept, call, true));
    if std::fs::read_link(&to).ok().as_ref() != Some(&from) {
        std::fs::create_dir_all(to.parent()?).ok()?;
        let _ = std::fs::remove_file(&to);
        std::os::unix::fs::symlink(&from, &to).ok()?;
    }
    from.is_file().then_some(to)
}

/// All files that this crate had when it was compiled the last time.
pub fn files_of(kept: &Path, call: &Call) -> Vec<PathBuf> {
    std::fs::read_to_string(kept.join(format!("ir/{}.files", call.stem))).unwrap_or_default().lines().map(PathBuf::from).filter(|one| one.extension().is_some_and(|one| one == "rs")).collect()
}

/// A debug build may do something else with this file.
pub fn says_debug(file: &Path) -> bool {
    std::fs::read(file).is_ok_and(|one| memchr::memmem::find(&one, b"debug_assert").is_some())
}

/// Nothing in this file can make anything undefined. A function under another one's name can do that without `unsafe`, in older editions.
pub fn says_nothing_unsafe(file: &Path) -> bool {
    let words = ["unsafe", "no_mangle", "export_name", "link_section"];
    let Ok(bytes) = std::fs::read(file) else { return false };
    if !words.iter().any(|one| memchr::memmem::find(&bytes, one.as_bytes()).is_some()) {
        return true;
    }
    super::read::has_no_word(&String::from_utf8_lossy(&bytes), &words)
}

/// The same for everything that this crate was made from.
pub fn is_safe(kept: &Path, call: &Call) -> bool {
    std::fs::read_to_string(kept.join(format!("ir/{}.safe", call.stem))).is_ok_and(|one| one == "yes")
}

/// Somebody else's crate has something in it that a debug build may do differently.
pub fn has_debug(kept: &Path, call: &Call) -> bool {
    std::fs::read_to_string(kept.join(format!("ir/{}.debug", call.stem))).is_ok_and(|one| one == "yes")
}

/// What gets asked with `copy.rs`: who mentions something, and whether a number is too big for its type. And which macros nobody uses.
const WANTED: [&str; 4] = ["deprecated", "overflowing_literals", "unused_macros", "unused_macro_rules"];

/// These are ours to say.
const OURS: [&str; 13] = [
    "incremental=", "debuginfo=", "opt-level=", "codegen-units=", "lto", "embed-bitcode=", "strip", "split-debuginfo=", "linker-plugin-lto", "link-dead-code", "save-temps",
    "linker=", "symbol-mangling-version=",
];

/// `env!("NAME")` and the like. The list of the sources says what was in there.
fn has_same_env(list: &str, own: &[(String, String)]) -> bool {
    list.lines().filter_map(|one| one.strip_prefix("# env-dep:")).all(|one| {
        let (name, old) = one.split_once('=').map_or((one, None), |one| (one.0, Some(one.1)));
        let now = own.iter().find(|one| one.0 == name).map(|one| one.1.clone()).or_else(|| std::env::var(name).ok());
        now.map(|one| one.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")).as_deref() == old
    })
}
