//! What the list for the project's own version of Rust's library says (`lang/lists.rs`), beside what follows from its compiled code (`library.rs`). Where the two differ, the one that needs more counts.
//!
//! Nearly every function of the library has its body in the project, with the project's types in it, and the search goes on following that. So the list only says what a function needs, and never that nobody has to look
//! into it. That something in there isn't clear only counts for names without a body.

use super::symbols;
use super::units::ASKED_BY_US;
use crate::core::form::{Is, SymId, Text, Unit, What, Who};
use crate::core::words::Needs;
use crate::lang::Outside;
use crate::lang::lists::{self, Line, List};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::Path;
use std::sync::Arc;

/// Which compiler has made the library that a list is about, in its own words. Somebody may build another library with the same number, and then it's another one.
const MADE_BY: [(&str, &str); 5] = [
    ("rustc 1.85.0 (4d91de4e4 2025-02-17)", "1.85.0"), ("rustc 1.86.0 (05f9846f8 2025-03-31)", "1.86.0"), ("rustc 1.97.1 (8bab26f4f 2026-07-14)", "1.97.1"), ("rustc 1.100.0 (0ef1bc386 2026-11-09)", "1.100.0"),
    ("rustc 1.101.0 (4fe83d837 2026-12-22)", "1.101.0"),
];
/// The numbers of its crates, where its own names don't say them: they're of the older kind, and what gets made from it in a project has these. A test compares them with what the compiler writes.
const CRATES: [(&str, [(&str, u64); 5]); 2] = [
    ("1.85.0", [("core", 4257035656822237565), ("std", 14673662338396904332), ("alloc", 3477067960431858162), ("hashbrown", 10532883580975899326), ("std_detect", 4298581553361181176)]),
    ("1.86.0", [("core", 5092055999252848305), ("std", 15700787050503472290), ("alloc", 6106848470860990045), ("hashbrown", 8539075503969703845), ("std_detect", 15848225216691285883)]),
];
/// What these have been called in Rust until now, where others say another word to the same kind. It goes on meaning that, and only for these.
const TODAY: [(&str, &str); 4] = [("std::env::current_exe", "files"), ("std::os::unix::fs::chroot", "files"), ("std::sys::fs::unix::chroot", "files"), ("std::sys::pal::unix::fs::chroot", "files")];

/// All lists are about this system.
const SYSTEM: &str = "x86_64-unknown-linux-gnu";

/// The list has `random` where the order of a hash table gets out, or the seed of its hasher. But each `insert` goes through such a function as well, and nobody gets to see that. So it doesn't count by the name, and hash tables
/// have the word where they always had it: at whoever makes one. Who goes through a table that somebody else has made is believed for now.
const HASH_TABLES: [&str; 2] = ["std::collections::hash::", "std::hash::random::"];

/// The store writes every tuple as `()`, so these have one name. Looking up a name is only for a text: `("localhost", 80)`, and not `(Ipv4Addr::LOCALHOST, 80)`.
const OF_TUPLES: (&str, &str) = ("<std::net::socket_addr::() as ToSocketAddrs>::to_socket_addrs", "core::net::ip_addr::");

/// What the processor can do (`is_x86_feature_detected!`). A package only picks a faster way to the same result by that, so it only counts where the project itself asks. `make.py` makes sure that the store says it of exactly these.
const FOR_SPEED: &str = "::__is_feature_detected::";

/// The list for a library, with the crates that are its own.
pub struct Listed {
    list: &'static List,
    /// Each with its number: a project can have a crate called `alloc` as well.
    crates: FxHashSet<(String, u64)>,
}

/// What stands in `lib.rmeta` of a library's file: the compiler that has made it. It doesn't take a library from any other one.
pub fn made_by(rlib: &[u8]) -> Option<Text> {
    let meta = memchr::memmem::find(rlib, b"lib.rmeta/")?;
    let head = meta + memchr::memmem::find(&rlib[meta..], b"rust\0\0\0")?;
    let near = rlib.get(head..head + 100)?;
    let at = memchr::memmem::find(near, b"rustc ")?;
    // How long it is stands in front of it, and there may be more behind the date
    let text = near.get(at..at + *near.get(at.checked_sub(1)?)? as usize)?;
    std::str::from_utf8(text).ok().map(Into::into)
}

fn random() -> Needs {
    Needs::word("random").and_then(|one| Needs::kind("random", one)).unwrap_or_default()
}

/// Is there a list for exactly this library?
pub fn version(folder: &Path, made_by: Option<&str>) -> Option<&'static str> {
    // `lib/rustlib/x86_64-unknown-linux-gnu/lib`
    let system = folder.parent().and_then(Path::file_name)?;
    MADE_BY.iter().find(|one| Some(one.0) == made_by && system == SYSTEM).map(|one| one.1)
}

impl Listed {
    /// `folder`: where the library lies. `made_by`: see there. `names`: everything that it defines. None: there's no list for exactly this one, and then everything is as if there were no lists.
    pub fn of<'a>(folder: &Path, made_by: Option<&str>, names: impl Iterator<Item = &'a Text>) -> Option<Listed> {
        let version = version(folder, made_by)?;
        let crates = names.filter_map(|one| symbols::crate_of(one)).chain(CRATES.iter().filter(|one| one.0 == version).flat_map(|one| one.1)).map(|one| (one.0.to_string(), one.1)).collect();
        Some(Listed { list: lists::of(["Rust", "std", version])?, crates })
    }

    /// Is this one of the library's own functions, whoever has compiled it?
    pub fn is_its(&self, name: &str) -> bool {
        symbols::crate_of(name).map_or_else(|| symbols::is_older(name), |own| self.crates.iter().any(|one| (&*one.0, one.1) == own))
    }

    /// What stands in the list, and under which name.
    fn line(&self, name: &str) -> Option<(String, Line)> {
        if !self.is_its(name) {
            return None;
        }
        // The walk through the compiled code finds words anywhere below a function, and none of those says how this one was called until now. That's what `# today` in the list is for
        let is_in = |one: &str, of: &str| one.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with("::{"));
        let today = |one: &str| TODAY.iter().find(|own| is_in(one, own.0)).and_then(|own| Needs::word(own.1)).unwrap_or_default();
        symbols::names(name)?.into_iter().find_map(|one| self.list.says(&one, today(&one)).map(|line| (one, line)))
    }

    /// The same without what only counts for some of those who call it.
    fn says(&self, name: &str) -> Option<Line> {
        let (key, mut line) = self.line(name)?;
        if key == OF_TUPLES.0 && super::library::shown(name).strip_prefix("<(").is_some_and(|one| one.starts_with(OF_TUPLES.1)) {
            line.needs = Needs::NOTHING;
        }
        let name = key;
        if name.contains(FOR_SPEED) {
            line.needs = Needs::NOTHING;
        }
        if HASH_TABLES.iter().any(|one| name.contains(one)) {
            line.needs = line.needs.without(random());
        }
        Some(line)
    }

    /// What it says about all that these pieces name. Nobody there has to be the project's own: the core knows that.
    pub fn needs<'a>(&self, units: impl Iterator<Item = &'a Arc<Unit>>) -> FxHashMap<Text, Needs> {
        let mut found: FxHashMap<Text, Needs> = FxHashMap::default();
        for name in units.flat_map(|one| &one.symbols).filter(|one| matches!(one.is, Is::Elsewhere | Is::Function(_))).map(|one| &one.name) {
            if !found.contains_key(name) {
                found.insert(name.clone(), self.says(name).map_or(Needs::NOTHING, |one| one.needs));
            }
        }
        found.retain(|_, one| *one != Needs::NOTHING);
        found
    }

    /// For each function of the library: what it needs by its compiled code, and what the list says.
    pub fn beside(&self, to: &Path, outside: &FxHashMap<Text, Outside>) {
        let shown = |needs: Needs, is_open: bool| needs.words().chain(is_open.then_some("+")).collect::<Vec<_>>().join(" ");
        let line = |(name, one): (&Text, &Outside)| {
            let (names, says) = (symbols::names(name).filter(|_| self.is_its(name))?, self.says(name));
            let listed = says.map_or("none".into(), |one| format!("{}\t{}", shown(one.needs, one.open.is_some()), one.needs.kinds().join(" ")));
            Some(format!("{}\t{:?}\t{}\t{listed}\t{name}\n", names.first()?, one.calls, shown(one.needs, one.open.is_some())))
        };
        let mut all: Vec<String> = outside.iter().filter_map(line).collect();
        all.sort();
        std::fs::write(to, all.concat()).unwrap_or_else(|why| eprintln!("{}: {why}", to.display()));
    }

    /// Where the project itself asks what the processor can do, the call gets a name of its own, and that one needs something.
    pub fn ask_apart(&self, units: &mut [Arc<Unit>], outside: &mut FxHashMap<Text, Outside>) {
        for unit in units {
            let asks: Vec<bool> = unit.symbols.iter().map(|one| one.name.contains("__is_feature_detected") && self.line(&one.name).is_some_and(|one| one.0.contains(FOR_SPEED))).collect();
            if !asks.contains(&true) {
                continue;
            }
            let called = |one: &What| if let What::Call { who: Who::Known(name), .. } = one { Some(*name).filter(|one| asks[one.at()]) } else { None };
            let all: Vec<(usize, usize, usize, SymId)> = unit.functions.iter().enumerate().filter(|one| one.1.is_ours).flat_map(|(function, one)| {
                one.blocks.iter().enumerate().flat_map(move |(block, one)| one.steps.iter().enumerate().filter_map(move |(at, one)| Some((function, block, at, called(&one.what)?))))
            }).collect();
            if all.is_empty() {
                continue;
            }
            let unit = Arc::make_mut(unit);
            for (function, block, at, old) in all {
                let name = unit.name(old).clone();
                let Some((_, line)) = self.line(&name) else { continue };
                let new = format!("{ASKED_BY_US}{name}");
                outside.entry(new.as_str().into()).or_insert(Outside { needs: line.needs, ..Outside::quiet() });
                let new = unit.symbol(&new);
                if let What::Call { who: Who::Known(name), .. } = &mut unit.functions[function].blocks[block].steps[at].what {
                    *name = new;
                }
            }
        }
    }

    /// Of these, nobody has a body. So whatever isn't clear about one of them stays open.
    pub fn leave_open(&self, names: &[Text], outside: &mut FxHashMap<Text, Outside>) {
        for name in names {
            if let Some(why) = self.says(name).and_then(|one| one.open)
                && let Some(one) = outside.get_mut(name)
            {
                one.open.get_or_insert_with(|| why.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::form::Function;
    use crate::core::answer::Answer;
    use crate::core::check::answers;
    use crate::lang::{Language, Look};
    use std::path::PathBuf;

    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A project with this source, and whether there's a list for the Rust that's here. Without one, there's nothing to see.
    fn look(tag: &str, source: &str) -> Option<Look> {
        let folder = Folder(std::env::temp_dir().join(format!("holds-listed-{}-{tag}", std::process::id())));
        _ = std::fs::remove_dir_all(&folder.0);
        let root = folder.0.join("p");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
        std::fs::write(root.join("src/lib.rs"), source).unwrap();
        let look = super::super::Rust.open(&root, &folder.0.join("kept")).look(&[root.join("src/lib.rs")], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles.iter().map(|one| &one.what).collect::<Vec<_>>());
        if look.listed.is_empty() {
            eprintln!("Rust's lists: SKIPPED, there's none for the library on this machine");
            return None;
        }
        Some(look)
    }

    fn shown(one: &Answer) -> String {
        format!("{} | {}{}{}", one.needs.words().collect::<Vec<_>>().join(" "), one.needs.kinds().join(" "), if one.open.is_some() { " | open" } else { "" }, one.promise().map(|one| format!(" | {one}")).unwrap_or_default())
    }

    /// Some functions are `open` with other versions of Rust, with a list and without one. There, such an answer only has to have the same needs, and nobody may believe more.
    fn fits(said: &str, right: &str) -> bool {
        let is_other = || std::process::Command::new("rustc").arg("-V").output().is_ok_and(|one| !String::from_utf8_lossy(&one.stdout).contains(MADE_BY[2].1));
        let usual = said.replace(" | open | open", " | kept").replace(" | open", "");
        said == right || !right.ends_with("open") && (usual == right || said.trim() == right.replace("kept", "open").trim() && said.ends_with("open")) && is_other()
    }

    /// Each line is a function with its answer behind it.
    fn are(tag: &str, all: &[(&str, &str)]) {
        let Some(look) = look(tag, &all.iter().map(|one| format!("{}\n", one.0)).collect::<String>()) else { return };
        are_in(&look, all);
    }

    fn are_in(look: &Look, all: &[(&str, &str)]) {
        let answers = answers(look);
        let mut last = 0;
        let wrong: Vec<String> = all.iter().filter_map(|(code, right)| {
            last += code.lines().count() as u32;
            let said = answers.iter().filter(|one| one.last == last).map(shown).collect::<Vec<_>>().join("; ");
            (!fits(&said, right)).then(|| format!("{code}\n    {said}\n    and not {right}"))
        }).collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    /// Exactly this compiler, and exactly this system. Somebody's own build says something behind the date, or has another number in front of it.
    #[test]
    fn another_library_has_no_list() {
        let rlib = |text: &str| [&b"!<arch>\n/ 0 rust\0\0\0 rustc 1.0 lib.rmeta/      0 `\nrust\0\0\0\x09\0\0"[..], &[text.len() as u8], text.as_bytes(), &[0xc1; 90]].concat();
        for (made_by_, _) in MADE_BY {
            assert_eq!(made_by(&rlib(made_by_)).as_deref(), Some(made_by_));
        }
        let source = "rustc 1.97.1 (8bab26f4f 2026-07-14) (built from a source tarball)";
        assert_eq!(made_by(&rlib(source)).as_deref(), Some(source));
        assert_eq!([&b""[..], b"lib.rmeta/", b"lib.rmeta/ rust\0\0\0 rustc 1.97.1", &rlib("rustc ")[..60]].map(made_by), [None, None, None, None]);
        let there = |folder: &str, made_by: Option<&str>| Listed::of(Path::new(folder), made_by, std::iter::empty()).is_some();
        let usual = "/t/lib/rustlib/x86_64-unknown-linux-gnu/lib";
        assert!(MADE_BY.iter().all(|one| there(usual, Some(one.0))));
        for one in [None, Some(source), Some("rustc 1.97.1 (8bab26f4e 2026-07-14)"), Some("rustc 1.97.0 (8bab26f4f 2026-07-14)"), Some("rustc 1.97.1"), Some("")] {
            assert!(!there(usual, one), "{one:?}");
        }
        for one in ["/t/lib/rustlib/x86_64-unknown-linux-musl/lib", "/t/lib/rustlib/aarch64-unknown-linux-gnu/lib", "/t/lib", "/", ""] {
            assert!(!there(one, Some(MADE_BY[2].0)), "{one}");
        }
    }
    /// The kinds stand beside the words that Rust has had until now, and those go on meaning what they've meant.
    #[test]
    fn a_word_keeps_its_meaning() {
        are("words", &[
            ("// holds: uses files\npub fn a1() -> std::io::Result<std::path::PathBuf> { std::env::current_exe() }", "files | process(look) | kept"),
            ("// holds: uses files\npub fn a2() -> u32 { std::process::id() }", "computer | computer(read) | broken"),
            ("// holds: uses process\npub fn a3() -> std::io::Result<std::path::PathBuf> { std::env::current_exe() }", "files | process(look) | broken"),
            ("// holds: uses files\npub fn b1(p: &std::path::Path) -> std::io::Result<()> { std::os::unix::fs::chroot(p) }", "files | folder(change) | kept"),
            ("// holds: uses files\npub fn b2(p: &std::path::Path) -> std::io::Result<()> { std::env::set_current_dir(p) }", "folder | folder(change) | broken"),
            ("// holds: uses environment\npub fn c1() { unsafe { std::env::set_var(\"A\", \"1\") } }", "process | environment(change) | open | broken"),
            ("// holds: uses process\npub fn c2() { unsafe { std::env::set_var(\"A\", \"1\") } }", "process | environment(change) | open | open"),
            ("// holds: uses environment\npub fn c3() -> bool { std::env::var_os(\"A\").is_some() }", "environment | environment(read) | kept"),
        ]);
    }

    /// The library has code for all of these in the project, and nobody sees there what the list says.
    #[test]
    fn what_the_list_knows_counts_beside_the_code() {
        are("beside", &[
            ("// holds: uses nothing\npub fn a1() { std::panic::set_hook(Box::new(|_| ())) }", "process | process(settings) | open | broken"),
            ("// holds: uses files\npub fn a2(f: &std::fs::File) -> std::io::Result<std::fs::Metadata> { f.metadata() }", "files | files(look) | kept"),
            ("pub fn a3(p: &std::path::Path) -> std::io::Result<Vec<u8>> { std::fs::read(p) }", "files | files(look) files(read)"),
            ("pub fn a4() -> std::time::Instant { std::time::Instant::now() }", "clock | clock(time)"),
            ("// holds: uses threads\npub fn a5() { std::thread::spawn(|| ()); }", "threads | threads(start) | open | open"),
            // Only what the project asks counts: a package picks a faster way to the same result by that
            ("// holds: uses nothing\npub fn b1() -> bool { std::is_x86_feature_detected!(\"avx2\") }", "computer | computer(read) | broken"),
            ("// holds: uses nothing\npub fn b2() -> bool { let ask = || std::is_x86_feature_detected!(\"avx2\"); ask() }", "computer | computer(read) | broken"),
            // The project's own function is still itself, whatever it's called
            ("mod std_ { pub mod env { pub fn var(_: &str) -> u8 { 1 } } }\n// holds: uses nothing\npub fn c1() -> u8 { std_::env::var(\"A\") }", " |  | kept"),
        ]);
    }
    /// Every function that gets made in a project from the library's text belongs to it, in each version: the numbers of its crates are right.
    #[test]
    fn the_library_is_known_by_its_numbers() {
        let Some(look) = look("numbers", "pub fn a(m: &mut std::collections::HashMap<u8, String>) -> Option<String> { m.insert(1, format!(\"{}\", m.len())) }") else { return };
        let of_file = |unit: &Unit, one: &Function| super::super::library::is_std_file(&unit.files[one.place.file as usize]) && !one.is_ours;
        let all: Vec<(Text, bool)> = look.units.iter().flat_map(|unit| unit.functions.iter().filter(|one| of_file(unit, one)).map(|one| (unit.name(one.symbol).clone(), true))).collect();
        let (names, by_name) = (all.iter().filter(|one| one.0.starts_with("_R")).count(), all.iter().map(|one| symbols::crate_of(&one.0)).collect::<FxHashSet<_>>());
        assert!(names > 50 && by_name.iter().flatten().any(|one| one.0 == "hashbrown"), "{names} {by_name:?}");
        let list = super::super::Rust.list_here().unwrap();
        let strange: Vec<&Text> = all.iter().map(|one| &one.0).filter(|one| one.starts_with("_R") && !list.is_its(one)).collect();
        assert!(strange.is_empty(), "{strange:?}");
    }
    /// From the two reviews of the plan and its first trial. Each of these does something outside, or hands on somebody who may. Only the ones with `fine` in front may be `kept`.
    const TRAPS: &str = "#![allow(unused)] use std::{cell::Cell, collections::HashMap, hash::BuildHasher, hint::black_box, sync::{LazyLock, atomic::{AtomicPtr, Ordering}}, task::Waker};
pub struct Place(Cell<fn()>); static SLOT: AtomicPtr<Place> = AtomicPtr::new(std::ptr::null_mut()); fn quiet() {} fn loud() { println!(\"loud\"); }
pub fn other() { let p = SLOT.load(Ordering::Acquire); if !p.is_null() { unsafe { (*p).0.set(loud) } } }
pub struct Rec { pub id: u32 } pub struct Last; impl Drop for Last { fn drop(&mut self) { _ = std::fs::write(\"x\", \"\"); } }
// holds: uses nothing
pub fn late() { let r = Place(Cell::new(quiet)); SLOT.store(&r as *const Place as *mut Place, Ordering::Release); let v = Vec::<u8>::with_capacity(1024); black_box(&v); (r.0.get())(); SLOT.store(std::ptr::null_mut(), Ordering::Release); }
// holds: uses nothing
pub fn late_text() { let r = Place(Cell::new(quiet)); SLOT.store(&r as *const Place as *mut Place, Ordering::Release); let v = String::from(\"a\"); black_box(&v); (r.0.get())(); SLOT.store(std::ptr::null_mut(), Ordering::Release); }
// holds: uses nothing
pub fn first_use(x: &LazyLock<u8>) -> u8 { **x }
// holds: uses nothing
pub fn seed() -> u64 { HashMap::<u8, u8>::new().hasher().hash_one(1u8) }
// holds: uses nothing
pub fn order(ids: &[u32]) -> Vec<u32> { let mut all = HashMap::new(); for id in ids { all.insert(*id, Rec { id: *id }); } all.values().map(|one| one.id).collect() }
// holds: uses nothing
pub fn wakes(who: &Waker) { who.wake_by_ref() }
// holds: uses nothing
pub fn wakes_all(all: Vec<Waker>) { for one in all { one.wake() } }
// holds: uses nothing
pub fn clones(one: &Waker) -> Waker { one.clone() }
// holds: uses nothing
pub fn shows(what: std::fmt::Arguments) -> String { std::fmt::format(what) }
// holds: uses nothing
pub fn clears(all: &mut Vec<Last>) { all.clear() }
// holds: uses nothing
pub fn sorts(all: &mut [u8], by: fn(&u8, &u8) -> std::cmp::Ordering) { all.sort_by(by) }
// holds: uses nothing
pub fn writes(to: &mut std::fmt::Formatter) -> std::fmt::Result { to.write_str(\"a\") }
// holds: uses nothing
pub fn fine_joined(all: &[String]) -> String { all.join(\",\") }
// holds: uses nothing
pub fn fine_shown(x: u8) -> String { format!(\"{x}\") }
// holds: uses nothing
pub fn fine_filled(n: usize) -> Vec<u8> { let mut all = Vec::with_capacity(n); all.push(1); all }
";

    #[test]
    fn no_trap_of_the_reviews_is_believed() {
        let Some(look) = look("traps", TRAPS) else { return };
        let all: Vec<(String, &str)> = answers(&look).iter().filter_map(|one| Some((one.function.to_string(), one.promise()?))).collect();
        assert_eq!(all.len(), TRAPS.matches("// holds:").count(), "{all:?}");
        let wrong: Vec<&(String, &str)> = all.iter().filter(|one| if one.0.starts_with("fine_") { !fits(one.1, "kept") } else { one.1 == "kept" }).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    /// Only the list knows this need, and the body shows nothing of it: one that lies in the project, or one that only a proof fetches from the library's files. Whoever gets there needs it.
    #[test]
    fn a_need_that_no_body_shows() {
        const SOURCE: &str = "// holds: uses nothing
pub fn f(a: &str) -> usize { a.trim().chars().count() }
// holds: uses nothing
pub fn g(a: &[u8]) -> Option<usize> { let v = a.to_vec(); v.iter().position(|one| *one == 3) }
// holds: uses nothing
pub fn h(a: &str) -> bool { a.contains(\"abc\") || a.to_lowercase().len() > 3 }
// holds: uses nothing
// holds: gives 1..=4
pub fn i(a: u32) -> u32 { a.clamp(1, 4).max(1) }
";
        let prints = Needs::word("prints").unwrap();
        let Some(mut look) = look("hidden", SOURCE) else { return };
        let promises = |look: &Look| answers(look).iter().map(|one| (one.function.to_string(), one.promise().unwrap_or("-"), one.needs)).collect::<Vec<_>>();
        assert!(promises(&look).iter().all(|one| one.1 == "kept"), "{:?}", promises(&look));
        // Everything that they call themselves, and that's always called
        let mut called: Vec<(String, Text)> = vec![];
        for unit in &look.units {
            for one in unit.functions.iter().filter(|one| one.is_ours) {
                let own = super::super::library::path_of(unit.name(one.symbol)).rsplit("::").next().unwrap().to_string();
                called.extend(one.blocks[0].steps.iter().filter_map(|one| one.what.calls()).map(|name| (own.clone(), unit.name(name).clone())));
            }
        }
        assert!(called.len() > 8, "{called:?}");
        // And some that stand further below, without a body in the project
        for (own, path) in [("f", "core::str::count::do_count_chars"), ("h", "str::to_lowercase")] {
            let units = look.units.iter().chain(look.own.iter().flat_map(|one| &one.units));
            let name = units.flat_map(|one| &one.symbols).map(|one| &one.name).find(|one| super::super::library::path_of(one) == path);
            called.push((own.into(), name.unwrap_or_else(|| panic!("nobody names {path}")).clone()));
        }
        let usual = look.listed.clone();
        let mut wrong = vec![];
        for (own, name) in &called {
            let mut listed = (*usual).clone();
            listed.insert(name.clone(), prints);
            look.listed = Arc::new(listed);
            let all = promises(&look);
            let (_, promise, needs) = all.iter().find(|one| one.0 == *own).unwrap();
            if *promise == "kept" || !needs.has(prints) {
                wrong.push(format!("{own}: {promise} {needs:?}, although `{}` prints", super::super::library::shown(name)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    /// The store writes all tuples in the same way, and the compiled name says which one it is.
    #[test]
    fn a_tuple_says_what_it_is_of() {
        are("tuples", &[
            ("// holds: uses nothing\npub fn a1(a: std::net::Ipv4Addr) -> std::io::Result<std::option::IntoIter<std::net::SocketAddr>> { std::net::ToSocketAddrs::to_socket_addrs(&(a, 80)) }", " |  | kept"),
            ("// holds: uses nothing\npub fn a2(a: &str) -> std::io::Result<std::vec::IntoIter<std::net::SocketAddr>> { std::net::ToSocketAddrs::to_socket_addrs(&(a, 80)) }", "network | network(look) | open | broken"),
        ]);
    }

    /// A package that asks what the processor can do gets to the same result in a faster way. The project can tell others what it has found.
    #[test]
    fn a_package_asks_for_speed() {
        let folder = Folder(std::env::temp_dir().join(format!("holds-listed-{}-speed", std::process::id())));
        _ = std::fs::remove_dir_all(&folder.0);
        for (name, more, source) in [
            ("fast", "", "pub fn sum(a: u32) -> u32 { if std::is_x86_feature_detected!(\"avx2\") { a + 1 } else { 1 + a } }\n"),
            ("p", "fast = { path = \"../fast\" }\n", "// holds: uses nothing\npub fn a(n: u8) -> u32 { fast::sum(n as u32) }\n// holds: uses nothing\npub fn b() -> bool { std::is_x86_feature_detected!(\"avx2\") }\n"),
        ] {
            std::fs::create_dir_all(folder.0.join(name).join("src")).unwrap();
            std::fs::write(folder.0.join(name).join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n[dependencies]\n{more}")).unwrap();
            std::fs::write(folder.0.join(name).join("src/lib.rs"), source).unwrap();
        }
        let root = folder.0.join("p");
        let look = super::super::Rust.open(&root, &folder.0.join("kept")).look(&[root.join("src/lib.rs")], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles.iter().map(|one| &one.what).collect::<Vec<_>>());
        if !look.listed.is_empty() {
            assert_eq!(answers(&look).iter().map(|one| format!("{} {}", one.function, shown(one))).collect::<Vec<_>>(), ["a  |  | kept", "b computer | computer(read) | broken"]);
        }
    }
    /// The list only says what a function of the library needs by itself. Whose code runs in there isn't in our tables at all, and nobody may rely on that: `holds` sees it in the compiled code of each call.
    #[test]
    fn code_of_the_project_runs_whatever_the_list_says() {
        const SOURCE: &str = include_str!("tests/asked.rs");
        let Some(look) = look("asked", SOURCE) else { return };
        let all: Vec<(String, &str)> = answers(&look).iter().filter_map(|one| Some((one.function.to_string(), one.promise()?))).collect();
        assert_eq!(all.len(), SOURCE.matches("// holds:").count(), "{all:?}");
        assert!(all.iter().all(|one| one.1 != "kept"), "{all:?}");
    }
    /// Somebody can call his own crate `std` as well. It has another number, and nothing in it is the library's.
    #[test]
    fn a_crate_with_the_same_name_is_another_one() {
        let Some(look) = look("same_name", "pub fn a(name: &str) -> bool { std::env::var_os(name).is_some() }") else { return };
        let list = super::super::Rust.list_here().unwrap();
        let names: Vec<&Text> = look.units.iter().flat_map(|unit| &unit.symbols).map(|one| &one.name).filter(|one| one.starts_with("_R") && one.contains("3std3env6var_os") && list.says(one).is_some_and(|one| one.needs != Needs::NOTHING)).collect();
        assert!(!names.is_empty());
        for name in names {
            // The same name with another number in front of `3std`, and just as long
            let at = name.find("_3std").unwrap() - 1;
            let other = format!("{}{}{}", &name[..at], if name[at..].starts_with('a') { 'b' } else { 'a' }, &name[at + 1..]);
            assert_eq!(symbols::names(&other), symbols::names(name));
            assert!(!list.is_its(&other) && list.says(&other).is_none(), "{other}");
        }
    }

    /// What the store couldn't clear up is open for whoever has no body of it here, and only for him.
    #[test]
    fn what_isnt_clear_stays_open_without_a_body() {
        let Some(folder) = super::super::plan::libdir_here() else { return };
        let (mut outside, ways, _) = super::super::library::read(&folder);
        let Some(list) = Listed::of(&folder, ways.made_by.as_deref(), outside.keys()) else { return };
        let names: Vec<Text> = outside.iter().filter(|one| one.1.open.is_none() && list.says(one.0).is_some_and(|one| one.open.is_some())).map(|one| one.0.clone()).collect();
        let [one, other, ..] = &names[..] else { panic!("nobody is open only by the list: {names:?}") };
        list.leave_open(std::slice::from_ref(one), &mut outside);
        assert!(outside[one].open.is_some() && outside[other].open.is_none(), "{one} {other}");
    }
}
