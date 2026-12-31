//! The language part for Rust. `plan`: what cargo wants to have compiled. `read`: the text. `rounds`: compiles it all (`build`), asks the compiler what the
//! text alone doesn't say (`copy`, `calls`), and reads what comes out (`units`, `types`). `list`: what people see of it. `library`, `system`, `bodies`:
//! what Rust's own library does.

mod bodies;
mod build;
mod calls;
mod copy;
mod library;
mod list;
mod memory;
mod plan;
mod read;
mod rounds;
mod system;
mod types;
mod units;

use super::*;
use crate::core::check::Clock;
use crate::core::lines::may_be_in;
use bodies::StdBodies;
use plan::{Kept, Plan};
use rustc_hash::FxHashSet;
use std::collections::BTreeSet;
use std::fs::File;
use rounds::{Compiled, Rounds};

pub struct Rust;

impl Language for Rust {
    fn has(&self, file: &Path) -> bool {
        file.extension().is_some_and(|one| one == "rs")
    }

    fn is_in(&self, folder: &Path) -> bool {
        folder.join("Cargo.toml").is_file()
    }

    fn project_of(&self, file: &Path) -> Option<PathBuf> {
        file.ancestors().skip(1).find(|one| one.join("Cargo.toml").is_file()).map(plan::workspace_of)
    }

    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project> {
        // Another version of this program may plan and compile it in another way
        let program = std::env::current_exe().map_or(0, |one| build::stamp(&one));
        let mark = plan::hash(format!("{} {program} {:016x}", root.display(), plan::hash_of_env()).as_bytes());
        // Cargo runs somewhere else, and gets some of these paths
        let _ = std::fs::create_dir_all(kept);
        let kept = kept.canonicalize().or(std::path::absolute(kept)).unwrap_or(kept.into()).join(format!("rust-{mark:016x}"));
        if !kept.join(plan::OF).is_file() {
            plan::begin_in(&kept, root);
        }
        let part = |kept: PathBuf, has_extra| Part { root: root.into(), kept, has_extra, plan: Err(String::new()), library: None, known: units::Known::default(), reads: FxHashMap::default(), names: FxHashSet::default(), missed: vec![] };
        Box::new(Rusty { usual: part(kept.clone(), false), extra: part(kept.join("extra"), true), had_extra: false })
    }
}

/// Examples and tests get built only if somebody asks about one of their files, or if one of them names something with a line. That happens somewhere
/// else, so nobody can tell from the other answers whether it has ever happened.
struct Rusty {
    usual: Part,
    extra: Part,
    /// The last look at the whole project needed `extra`, so the next one probably needs it, too.
    had_extra: bool,
}

struct Part {
    root: PathBuf,
    kept: PathBuf,
    has_extra: bool,
    plan: Result<Plan, String>,
    library: Option<Library>,
    known: units::Known,
    reads: FxHashMap<PathBuf, Arc<read::Read>>,
    /// Whoever names one of these may use something with a line.
    names: FxHashSet<String>,
    /// What has changed since it was looked at.
    missed: Vec<PathBuf>,
}

/// Rust's own library.
struct Library {
    /// Where it lies, and a number that changes with its toolchain.
    of: (PathBuf, u64),
    /// Without what's strange in this project.
    outside: FxHashMap<Text, Outside>,
    ways: library::Ways,
    bodies: Arc<dyn Bodies>,
}

impl Project for Rusty {
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look {
        let lock = plan::lock(&self.usual.kept);
        self.extra.missed.extend_from_slice(changed);
        self.usual.prepare(&lock, changed);
        let Rusty { usual, extra, had_extra } = self;
        // The examples and tests get compiled on top of what's there
        let plan = usual.plan.as_ref().ok().cloned();
        let more = |extra: &mut Part| {
            extra.prepare(&lock, &[]);
            let new = extra.plan.as_ref().ok().zip(plan.as_ref()).and_then(|(own, usual)| own.on_top_of(usual));
            (new.is_some(), extra.look(&lock, named, new))
        };
        let (look, early) = std::thread::scope(|scope| {
            let early = (named.is_empty() && *had_extra).then(|| scope.spawn(|| more(extra)));
            (usual.look(&lock, named, None), early.and_then(|one| one.join().ok()))
        });
        let has = |look: &Look, file: &PathBuf| look.sources.iter().any(|one| usual.root.join(&*one.file) == *file);
        if !usual.root.is_dir() || look.troubles.iter().any(|one| !one.is_note && one.line == 0) || !named.is_empty() && named.iter().all(|one| has(&look, one)) {
            return look;
        }
        let wanted = if named.is_empty() { usual.wanted(&look) } else { vec![] };
        if named.is_empty() {
            *had_extra = !wanted.is_empty();
            if wanted.is_empty() {
                return look;
            }
        }
        let (is_on_top, more) = early.unwrap_or_else(|| more(extra));
        if !named.is_empty() {
            let is_better = named.iter().any(|one| !has(&look, one) && has(&more, one));
            return if !is_better { look } else if is_on_top { usual.joined(look, more, extra, |_| true) } else { more };
        }
        let is_known = |one: &Trouble| one.is_note || look.troubles.iter().any(|other| (&other.file, other.line, &other.what) == (&one.file, one.line, &one.what));
        let why = more.troubles.iter().find(|one| !is_known(one)).map(|one| format!("the examples and tests don't get built: {}", one.what.lines().next().unwrap_or("")));
        let why = why.or_else(|| (!is_on_top).then(|| "with the examples and tests, cargo builds the project with other features".into()));
        let Some(why) = why else { return usual.joined(look, more, extra, |file| wanted.iter().any(|one| &*one.file == file)) };
        let (built, mut look): (FxHashSet<&Text>, Look) = (more.sources.iter().map(|one| &one.file).collect(), look);
        // Whoever asks about the whole project asks about each file with a line once more
        for read in wanted.iter().filter(|one| built.contains(&one.file) && !may_be_in(&one.text)) {
            look.loose.extend(read.naming(&usual.names).map(|(name, line)| Loose { file: read.file.clone(), line, name: None, what: format!("calls {name}"), why: why.as_str().into() }));
        }
        look
    }
}

impl Part {
    /// The files of our packages that the build doesn't have, and that have a line or name something with one.
    fn wanted(&self, look: &Look) -> Vec<Arc<read::Read>> {
        let Some(plan) = self.plan.as_ref().ok().filter(|_| self.root.is_dir()) else { return vec![] };
        let seen: FxHashSet<PathBuf> = look.sources.iter().map(|one| plan.base.join(&*one.file)).collect();
        let packages: BTreeSet<&PathBuf> = plan.calls.iter().filter(|one| one.is_ours && one.is_member).map(|one| &one.package).collect();
        let mut found = vec![];
        for folder in packages {
            let is_its = |one: &PathBuf| one.ancestors().skip(1).find(|one| one.join("Cargo.toml").is_file()) == Some(folder);
            for path in plan::rust_files(folder).into_iter().filter(|one| !seen.contains(one) && is_its(one)) {
                let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap_or_default()).into_owned();
                if may_be_in(&text) || self.names.iter().any(|one| text.contains(one)) {
                    let read = read::read(&path.strip_prefix(&plan.base).unwrap_or(&path).display().to_string(), &text);
                    found.extend((may_be_in(&text) || read.naming(&self.names).next().is_some()).then(|| Arc::new(read)));
                }
            }
        }
        found
    }

    /// What's in `more` about other files than those in `look` comes in, too. Nothing that's said about these changes.
    fn joined(&self, mut look: Look, mut more: Look, extra: &Part, counts: impl Fn(&str) -> bool) -> Look {
        let seen: FxHashSet<Text> = look.sources.iter().map(|one| one.file.clone()).collect();
        let is_new = |file: &Text| !seen.contains(file) && counts(file);
        let has_limits = |one: &&Listed| one.limits.iter().any(|one| matches!(one.on, On::Input(_)));
        let limited = look.functions.iter().chain(&more.functions).filter(has_limits).flat_map(|one| &one.bodies);
        let old: FxHashSet<&Text> = look.units.iter().flat_map(|unit| unit.functions.iter().filter(|one| one.is_ours).map(|one| unit.name(one.symbol))).collect();
        let index = list::Index::new(more.units.clone());
        let calls_some: FxHashSet<Text> = index.leading_to(limited, |_, _| true).into_iter().cloned().collect();
        // What's generic or a trait's own in one of the old files can have a new body, for a type that only a test has. Whoever calls that has to keep to its
        // limits. What it calls itself would be another answer about an old file, so then the core is told nothing about it, and says so at the call
        let is_new_body = |one: &&Text| index.has(one) && !old.contains(one);
        let is_clear = |one: &Listed| !one.limits.iter().any(|one| matches!((&one.on, &one.fits), (On::Input(_), Fits::Unknown(_))));
        let mut untold: FxHashMap<Text, String> = FxHashMap::default();
        let instances: Vec<Listed> = more.functions.iter().filter(|one| seen.contains(&one.file) && !one.only_needs).filter(has_limits).filter_map(|one| {
            let (bodies, others): (Vec<Text>, Vec<Text>) = one.bodies.iter().filter(is_new_body).cloned().partition(|body| is_clear(one) && !calls_some.contains(body));
            untold.extend(others.into_iter().map(|body| (body, one.last_name().to_string())));
            let limits = one.limits.iter().filter(|one| matches!(one.on, On::Input(_))).cloned().collect();
            (!bodies.is_empty()).then(|| Listed { bodies, limits, file: one.file.clone(), name: format!("{}(for a test)", one.name), is_value: true, ..Listed::default() })
        }).collect();
        let own: FxHashSet<&Text> = instances.iter().flat_map(|one| &one.bodies).collect();
        if look.is_safe && !more.is_safe && let Ok(plan) = &extra.plan {
            let gets_there = list::gets_to_unsafe(&index, &more.functions, plan, &extra.kept, &seen);
            let asks = |one: &Listed| !one.limits.is_empty() || one.uses.is_some() || one.bodies.iter().any(|one| calls_some.contains(one));
            std::iter::zip(&mut more.functions, gets_there).filter(|one| one.1 && is_new(&one.0.file) && asks(one.0)).for_each(|one| _ = one.0.hidden.get_or_insert_with(|| "it may get to something `unsafe`".into()));
        }
        // The compiler writes a `main` of its own that calls each test, and those answer for themselves
        let listed: FxHashSet<&Text> = more.functions.iter().flat_map(|one| &one.bodies).collect();
        let with_tests: FxHashSet<&PathBuf> = extra.plan.iter().flat_map(|plan| &plan.calls).filter(|one| one.args.iter().any(|one| one == "--test")).map(|one| &one.source).collect();
        let is_harness = |file: &Text, name: &Text| with_tests.contains(&self.root.join(&**file)) && !listed.contains(name) && library::path_of(name).split("::").skip(1).eq(["main"]);
        let mut units = more.units;
        if let (Some(library), Ok(plan)) = (&self.library, &self.plan) {
            // Those of the tests have been told about their own ones already
            let own: Vec<Text> = look.units.iter().flat_map(|unit| unit.functions.iter().map(|one| unit.name(one.symbol))).filter(|one| memory::is_own(one)).cloned().collect();
            memory::hand_on(&mut units, &library.ways, &library::foreign_defined(&plan.foreign), own);
        }
        for unit in &mut units {
            let is_quiet = |unit: &Unit, one: &crate::core::form::Function| {
                let (name, file) = (unit.name(one.symbol), &unit.files[one.place.file as usize]);
                one.is_ours && (seen.contains(file) && !own.contains(name) && !old.contains(name) || is_harness(file, name))
            };
            let quiet: Vec<usize> = unit.functions.iter().enumerate().filter(|one| is_quiet(unit, one.1)).map(|one| one.0).collect();
            if !quiet.is_empty() {
                let unit = Arc::make_mut(unit);
                quiet.into_iter().for_each(|at| unit.functions[at].is_ours = false);
            }
        }
        // The core only looks for names in the text, and a macro may have written this one
        for one in more.functions.iter().filter(|one| is_new(&one.file)) {
            let Some(source) = more.sources.iter().find(|source| source.file == one.file) else { continue };
            let is_written = |name: &str| source.words.iter().any(|word| *word.0 == *name && (one.first..=one.last).contains(&word.1));
            let called: BTreeSet<&String> = one.bodies.iter().flat_map(|body| index.names_in(body)).filter_map(|name| untold.get(&name)).filter(|name| !is_written(name)).collect();
            let why = "a macro has written this, and nobody can tell what happens there";
            look.loose.extend(called.into_iter().map(|name| Loose { file: one.file.clone(), line: one.first, name: Some(one.name.clone()), what: format!("calls {name}"), why: why.into() }));
        }
        drop(old);
        look.functions.extend(instances);
        look.functions.extend(more.functions.iter().filter(|one| is_new(&one.file)).cloned());
        look.loose.extend(more.loose.into_iter().filter(|one| is_new(&one.file)));
        look.troubles.extend(more.troubles.into_iter().filter(|one| is_new(&one.file)));
        look.sources.extend(more.sources.into_iter().filter(|one| is_new(&one.file)));
        look.units.extend(units);
        if let (Some(library), Ok(plan)) = (&self.library, &self.plan) {
            look.outside = library.outside_of(&look.units, &plan.foreign);
            memory::tell(&mut look);
        }
        look
    }

    /// Finds out what cargo wants to have compiled.
    fn prepare(&mut self, lock: &Option<File>, changed: &[PathBuf]) {
        self.missed.extend_from_slice(changed);
        let kept = Kept { folder: self.kept.clone(), lock };
        if !self.plan.as_ref().is_ok_and(|one| one.is_right(&self.missed)) {
            self.plan = Plan::of(&self.root, &kept, self.has_extra, &self.missed);
        }
    }

    /// `prepare` comes first. `plan`: another one than its own.
    fn look(&mut self, lock: &Option<File>, named: &[PathBuf], plan: Option<Plan>) -> Look {
        let changed = &std::mem::take(&mut self.missed)[..];
        let kept = Kept { folder: self.kept.clone(), lock };
        let mut look = Look { shown: Some(library::shown), tables_are_open: true, crashes_plainly: Some(library::crashes_plainly), ..Look::default() };
        let about: Text = if self.root.is_file() { self.root.file_name().unwrap_or_default().to_string_lossy().into() } else { "Cargo.toml".into() };
        let trouble = |what: String| Trouble { file: about.clone(), line: 0, what, is_note: false };
        let plan = match plan.map_or_else(|| self.plan.clone(), Ok) {
            Ok(plan) => plan,
            Err(why) => {
                self.list_unbuilt(&mut look, &kept, named, &why);
                look.troubles.push(trouble(why));
                return look;
            }
        };
        look.troubles.extend(plan.trouble.clone().map(trouble));
        // Nobody has to wait for the library: it gets read while the compiler runs
        let of = (plan.libdir.clone(), build::stamp(&plan.rustc));
        let begun = self.library.as_ref().is_none_or(|one| one.of != of).then(|| {
            let folder = plan.libdir.clone();
            std::thread::spawn(move || library::read(&folder))
        });
        let mut clock = Clock::new();
        let mut rounds = Rounds::new(&plan, &kept, changed, &self.known, &mut self.reads);
        let Compiled { mut crates, others, debug, left_out } = rounds.run();
        clock.say("  the compiler");
        self.names = rounds.names_with_lines(&crates);
        list::list(&mut look, &rounds, &mut crates, &debug, &left_out);
        list::list_unbuilt(&mut look, &rounds, &left_out);
        clock.say("  what people see");
        self.known.forget();
        let debug = std::iter::zip(debug.0, debug.2).filter(|one| !one.1).map(|one| one.0);
        look.units = crates.into_iter().filter(|one| !plan.known.contains(&one.call.stem)).flat_map(|one| one.units).chain(others).chain(debug).collect();
        if let Some((outside, ways, index)) = begun.and_then(|one| one.join().ok()).filter(|one| !one.0.is_empty()) {
            self.library = Some(Library { of: of.clone(), outside, ways, bodies: Arc::new(StdBodies::new(plan.sysroot.clone(), index)) });
        }
        match self.library.as_ref().filter(|one| one.of == of) {
            Some(library) => {
                memory::hand_on(&mut look.units, &library.ways, &library::foreign_defined(&plan.foreign), vec![]);
                look.outside = library.outside_of(&look.units, &plan.foreign);
            memory::tell(&mut look);
                look.bodies = Some(library.bodies.clone());
            }
            None => look.troubles.push(trouble("there's no `rustc` here, or it has no library".into())),
        }
        clock.say("  what Rust's own library does");
        look
    }

    /// All files, or those that somebody has named.
    fn list_unbuilt(&mut self, look: &mut Look, kept: &Kept, named: &[PathBuf], why: &str) {
        let first = why.lines().next().unwrap_or("");
        let (head, rest) = first.split_once(": ").unwrap_or((first, ""));
        let why: Text = format!("nothing was compiled here: {}", if head.starts_with("error") { rest } else { head }).into();
        let plan = Plan { base: if self.root.is_dir() { self.root.clone() } else { self.root.with_file_name("") }, ..Plan::default() };
        let all = if !named.is_empty() { named.to_vec() } else if self.root.is_file() { vec![self.root.clone()] } else { plan::rust_files(&self.root) };
        let mut rounds = Rounds::new(&plan, kept, &[], &self.known, &mut self.reads);
        let reads: Vec<_> = all.iter().map(|one| (rounds.read(one), why.clone())).collect();
        list::list_unbuilt(look, &rounds, &reads);
    }
}

impl Library {
    /// Everything that has no body in these pieces. `foreign`: what the project brings along itself is no function of the system, whatever it's called.
    fn outside_of(&self, units: &[Arc<Unit>], foreign: &[PathBuf]) -> Arc<FxHashMap<Text, Outside>> {
        let foreign = library::foreign_defined(foreign);
        let mut table = self.outside.clone();
        table.retain(|name, _| foreign.is_empty() || !foreign.contains(name));
        for unit in units {
            for one in unit.symbols.iter().filter(|one| one.is == crate::core::form::Is::Elsewhere || one.name.contains("unchecked")) {
                library::add_strange(&mut table, &one.name, &foreign);
            }
            for one in unit.functions.iter().filter(|one| !one.is_ours) {
                library::add_std_override(&mut table, unit.name(one.symbol), &unit.files[one.place.file as usize]);
            }
        }
        library::add_caught(&mut table, units, &self.ways.panicking);
        Arc::new(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::answer::Answer;
    use crate::core::ask::Verdict;
    use crate::core::check::answers;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(label: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("holds-rust-test-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
        fn write(&self, rel: &str, content: &str) -> PathBuf {
            let p = self.0.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&p, content).unwrap();
            p
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn check_files(root: &Path, kept: &Path, files: &[PathBuf]) -> (Look, Vec<Answer>) {
        let mut proj = Rust.open(root, kept);
        let look = proj.look(files, &[]);
        let ans = answers(&look);
        (look, ans)
    }

    fn find_ans<'a>(all: &'a [Answer], name: &str) -> &'a Answer {
        all.iter().find(|a| a.function == name).unwrap_or_else(|| panic!("missing function `{name}`"))
    }

    #[test]
    fn unit_ir_has_no_core_faults() {
        let tmp = TempDir::new("faults");
        let suite = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/rust/suite");
        let files = vec![
            suite.join("src/lib.rs"),
            suite.join("src/values.rs"),
            suite.join("src/functional.rs"),
            suite.join("src/effects.rs"),
        ];
        let (look, _) = check_files(&suite, &tmp.0, &files);
        assert!(look.troubles.is_empty(), "unexpected troubles: {:?}", look.troubles);
        assert!(!look.units.is_empty());
        for unit in &look.units {
            let bad = crate::core::faults::faults(unit);
            assert!(bad.is_empty(), "IR faults in unit: {bad:?}");
        }
    }

    #[test]
    fn workspace_root_and_cross_crate_limits() {
        let tmp = TempDir::new("workspace");
        let ws = tmp.0.join("ws");
        let kept = tmp.0.join("cache");
        tmp.write("ws/Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"crates/ignored\"]\nresolver = \"2\"\n");
        tmp.write("ws/crates/corelib/Cargo.toml", "[package]\nname = \"corelib\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        let f_core = tmp.write(
            "ws/crates/corelib/src/lib.rs",
            "// holds: gives 1..=12\npub fn clamp_month(m: u8) -> u8 { m.clamp(1, 12) }\npub fn need_month(m: u8 /* holds: 1..=12 */) -> u8 { m }\n",
        );
        tmp.write(
            "ws/crates/app/Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\ncorelib = { path = \"../corelib\" }\n",
        );
        let f_app = tmp.write(
            "ws/crates/app/src/lib.rs",
            "pub fn ok_call(m: u8) -> u8 { corelib::need_month(corelib::clamp_month(m)) }\npub fn bad_call(m: u8) -> u8 { corelib::need_month(m) }\n",
        );
        tmp.write("ws/crates/ignored/Cargo.toml", "[package]\nname = \"ignored\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        let f_ign = tmp.write("ws/crates/ignored/src/lib.rs", "pub fn alone() {}\n");

        assert_eq!(Rust.project_of(&f_core), Some(ws.clone()));
        assert_eq!(Rust.project_of(&f_app), Some(ws.clone()));
        assert_eq!(Rust.project_of(&f_ign), Some(ws.join("crates/ignored")));

        let (_, ans) = check_files(&ws, &kept, &[f_core, f_app]);
        assert!(matches!(find_ans(&ans, "ok_call").types.as_slice(), [one] if one.verdict == Verdict::Ok));
        assert!(matches!(find_ans(&ans, "bad_call").types.as_slice(), [one] if matches!(one.verdict, Verdict::Mistake(_))));
    }

    #[test]
    fn helpers_handle_raw_idents_destructured_params_collisions_and_recovery() {
        let tmp = TempDir::new("helpers");
        let pkg = tmp.0.join("pkg");
        let kept = tmp.0.join("cache");
        tmp.write("pkg/Cargo.toml", "[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
        let f_lib = tmp.write(
            "pkg/src/lib.rs",
            r#"pub mod no_nl;
pub mod __holds_pat_0 { pub fn out_0() -> bool { true } }
// holds: gives Some(1..=5)
pub fn after_collision(x: u8) -> Option<u8> { Some(x % 5 + 1) }
pub fn r#match(r#type: u8 /* holds: 1..=5 */) -> Option<u8> /* holds: Some(1..=5) */ { Some(r#type) }
// holds: gives Some(1..=12)
pub fn destructured((a, _b): (u8, u8)) -> Option<u8> { Some(a) }
// holds: gives NoSuchType
pub fn bad_pattern(x: u8) -> u8 { x }
"#,
        );
        let f_no_nl = tmp.write("pkg/src/no_nl.rs", "pub fn tail_pat(x: u8) -> Option<u8> /* holds: Some(1..=5) */ { Some(x) }");

        let (look, ans) = check_files(&pkg, &kept, &[f_lib, f_no_nl]);
        assert!(look.troubles.iter().any(|t| t.line == 8), "expected trouble for bad pattern: {:?}", look.troubles);
        assert!(find_ans(&ans, "out_0").open.is_none());
        assert!(matches!(find_ans(&ans, "after_collision").types.as_slice(), [one] if one.verdict == Verdict::Ok));
        assert!(matches!(find_ans(&ans, "match").types.as_slice(), [one] if one.verdict == Verdict::Ok));
        assert!(matches!(find_ans(&ans, "destructured").types.as_slice(), [one] if matches!(one.verdict, Verdict::Mistake(_))));
        assert!(matches!(find_ans(&ans, "tail_pat").types.as_slice(), [one] if matches!(one.verdict, Verdict::Mistake(_))));
    }

    #[test]
    fn decides_by_definition_never_by_name_appearance() {
        let tmp = TempDir::new("spoof");
        let pkg = tmp.0.join("pkg");
        let kept = tmp.0.join("cache");
        tmp.write("pkg/Cargo.toml", "[package]\nname = \"spoof\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
        let f_lib = tmp.write(
            "pkg/src/lib.rs",
            r#"mod fake { pub mod std { pub mod fs { pub fn read_to_string(_: &str) -> String { String::new() } } } }
// holds: uses nothing
pub fn fake_std_ok() -> String { fake::std::fs::read_to_string("x") }
pub fn panic_log() { let _ = ::std::fs::read_to_string("/etc/hostname"); }
// holds: uses nothing
pub fn calls_panic_log() { panic_log(); }
pub fn unreachable_unchecked(x: u8) -> u8 { let _ = ::std::env::var("HOME"); x }
// holds: uses nothing
pub fn calls_fake_unreachable(x: u8) -> u8 { unreachable_unchecked(x) }
#[no_mangle]
pub extern "C" fn strlen(s: *const u8) -> usize { let _ = ::std::env::var("HOME"); s as usize }
// holds: uses nothing
pub fn calls_my_strlen(p: *const u8) -> usize { strlen(p) }
"#,
        );
        let (_, ans) = check_files(&pkg, &kept, &[f_lib]);
        assert_eq!(find_ans(&ans, "fake_std_ok").promise(), Some("kept"));
        assert_eq!(find_ans(&ans, "calls_panic_log").promise(), Some("broken"));
        assert_eq!(find_ans(&ans, "calls_fake_unreachable").promise(), Some("broken"));
        assert_eq!(find_ans(&ans, "calls_my_strlen").promise(), Some("broken"));
    }
}
