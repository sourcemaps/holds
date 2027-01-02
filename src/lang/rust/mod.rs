//! The language part for Rust. `plan`: what cargo wants to have compiled. `read`: the text. `rounds`: compiles it all (`build`), asks the compiler what the
//! text alone doesn't say (`copy`, `calls`), and reads what comes out (`units`, `types`). `list`: what people see of it. `library`, `system`, `bodies`:
//! what Rust's own library does.

mod bodies;
mod build;
mod calls;
mod copy;
mod fails;
mod library;
mod list;
mod listed;
mod memory;
mod origin;
mod plan;
mod read;
mod room;
mod share;
mod shows;
mod rounds;
mod settings;
mod symbols;
mod system;
mod told;
mod types;
mod units;
mod watch;

use super::*;
use crate::core::check::{Clock, in_parallel};
use crate::core::form::{Block, Function, Is, SymId};
use crate::core::program::names_in;
use crate::core::rules::names_of;
use crate::core::lines::{may_be_in, words_in};
use bodies::StdBodies;
use plan::{Kept, Plan};
use rustc_hash::FxHashSet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::sync::Mutex;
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

    fn notation(&self) -> plain::Notation {
        use plain::{Inside, Notation};
        Notation { comment: ("/*", "*/"), is_nested: true, texts: &[("\"", Inside::LinesOrRaw)], has_primes: false, goes_on: false }
    }

    fn borrows(&self, text: &str) -> Vec<(Text, u32)> {
        let brings_some = words_in(text).any(|one| one.0 == "mod" || one.0 == "include");
        if brings_some { words_in(text).map(|one| (one.0.into(), one.1)).collect() } else { vec![] }
    }

    fn forget(&self) {
        plan::forget_workspaces();
    }

    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project> {
        Box::new(Rusty::new(root, kept))
    }
}

impl Rusty {
    fn new(root: &Path, kept: &Path) -> Self {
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
        Rusty { usual: part(kept.clone(), false), extra: part(kept.join("extra"), true), had_extra: false }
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
    /// None: there's no list for exactly this one.
    listed: Option<listed::Listed>,
}

impl Project for Rusty {
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look {
        let (mut look, is_extra) = self.look_at(named, changed);
        let mut clock = Clock::new();
        let part = if is_extra { &self.extra } else { &self.usual };
        part.with_own_code(&mut look);
        clock.say("  the library's own code");
        open_all(&mut look.units);
        clock.say("  all code opened");
        // It looks through the project's own code, so that has to be open
        part.with_list(&mut look);
        // The compiler has read these, and we haven't. What they call is known, but not what their lines say. Whoever asks about another file of this project has
        // to hear that, too: it may call something in there that has limits
        let sources: FxHashSet<&Text> = look.sources.iter().map(|one| &one.file).collect();
        let unread = |one: &Arc<read::Read>| Some((one.file.clone(), one.unread.clone().filter(|_| sources.contains(&one.file))?));
        let unread: BTreeMap<Text, String> = self.usual.reads.values().chain(self.extra.reads.values()).filter_map(unread).collect();
        look.troubles.extend(unread.into_iter().map(|(file, why)| Trouble { file, line: 0, what: format!("this file wasn't read: {why}"), is_note: false }));
        look
    }
}

impl Rusty {
    /// `true`: it's all from `extra`, and nothing from `usual`.
    fn look_at(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> (Look, bool) {
        let mut clock = Clock::new();
        let lock = plan::lock(&self.usual.kept);
        self.extra.missed.extend_from_slice(changed);
        self.usual.prepare(&lock, changed);
        clock.say("  what cargo has planned");
        let Rusty { usual, extra, had_extra } = self;
        // The examples and tests get compiled on top of what's there
        let plan = usual.plan.as_ref().ok().cloned();
        let more = |extra: &mut Part| {
            extra.prepare(&lock, &[]);
            let new = extra.plan.as_ref().ok().zip(plan.as_ref()).and_then(|(own, usual)| own.on_top_of(usual));
            (new.is_some(), extra.look(&lock, named, new))
        };
        let (mut look, early) = std::thread::scope(|scope| {
            let early = (named.is_empty() && *had_extra).then(|| scope.spawn(|| more(extra)));
            (usual.look(&lock, named, None), early.and_then(|one| one.join().ok()))
        });
        usual.leave_shared(&mut look);
        let has = |look: &Look, file: &PathBuf| look.sources.iter().any(|one| usual.root.join(&*one.file) == *file);
        if !usual.root.is_dir() || look.troubles.iter().any(|one| !one.is_note && one.line == 0) || !named.is_empty() && named.iter().all(|one| has(&look, one)) {
            return (look, false);
        }
        let wanted = if named.is_empty() { usual.wanted(&look) } else { vec![] };
        if named.is_empty() {
            *had_extra = !wanted.is_empty();
            if wanted.is_empty() {
                return (look, false);
            }
        }
        let (is_on_top, more) = early.unwrap_or_else(|| more(extra));
        if !named.is_empty() {
            let is_better = named.iter().any(|one| !has(&look, one) && has(&more, one));
            return if !is_better { (look, false) } else if is_on_top { (usual.joined(look, more, extra, |_| true), false) } else { (more, true) };
        }
        let is_known = |one: &Trouble| one.is_note || look.troubles.iter().any(|other| (&other.file, other.line, &other.what) == (&one.file, one.line, &one.what));
        let why = more.troubles.iter().find(|one| !is_known(one)).map(|one| format!("the examples and tests don't get built: {}", one.what.lines().next().unwrap_or("")));
        let why = why.or_else(|| (!is_on_top).then(|| "with the examples and tests, cargo builds the project with other features".into()));
        let built: FxHashSet<Text> = more.sources.iter().map(|one| one.file.clone()).collect();
        let of_targets = if wanted.iter().all(|one| built.contains(&one.file)) { FxHashSet::default() } else { usual.of_targets() };
        let calls = |is_built: bool, why: &str| -> Vec<Loose> {
            // Whoever asks about the whole project asks about each file with a line once more
            let quiet = wanted.iter().filter(|one| !may_be_in(&one.text) && built.contains(&one.file) == is_built && (is_built || of_targets.contains(&build::direct(&usual.root.join(&*one.file)))));
            let named = quiet.map(|read| (&read.file, read.naming(&usual.names).map(|(name, line)| (Text::from(name), line)).collect::<Vec<_>>()));
            named.filter(|one| !one.1.is_empty()).map(|(file, places)| crate::asked::nobodys(file, &places, why)).collect()
        };
        // Cargo may have been told not to build it, or only with some feature
        let left = calls(false, "cargo doesn't build this file here");
        // `check` says that itself, but `serve` doesn't
        // With its line, only those hear about it who ask about this file
        let line = |one: &read::Read| (1..).zip(one.text.lines()).find(|one| may_be_in(one.1)).map_or(1, |one| one.0);
        let why_unread = |one: &read::Read| one.unread.clone().unwrap_or("it belongs to nothing that gets built here".into());
        let unread = |one: &Arc<read::Read>| Trouble { file: one.file.clone(), line: line(one), what: format!("this file wasn't read: {}", why_unread(one)), is_note: false };
        let is_unread = |one: &&Arc<read::Read>| (may_be_in(&one.text) || one.unread.is_some()) && !built.contains(&one.file) && !is_made(&usual.root, Path::new(&*one.file));
        let unread: Vec<Trouble> = wanted.iter().filter(is_unread).map(unread).collect();
        let mut look = match why {
            None => usual.joined(look, more, extra, |file| wanted.iter().any(|one| &*one.file == file)),
            Some(why) => Look { loose: look.loose.iter().cloned().chain(calls(true, &why)).collect(), ..look },
        };
        look.loose.extend(left);
        look.troubles.extend(unread);
        (look, false)
    }
}

/// `check` doesn't go through links and what tools have made either, see `Commented` in `asked.rs`.
fn is_made(root: &Path, file: &Path) -> bool {
    let is_folder = |one: &Path| super::plain::is_made(&root.join(one));
    root.join(file).is_symlink() || file.ancestors().skip(1).filter(|one| !one.as_os_str().is_empty()).any(is_folder)
}

/// Every file from which cargo builds something in this package, with some feature or on some machine. That's what its `Cargo.toml` names, and what lies in
/// the right places: `tests/all.rs`, `tests/all/main.rs`, `src/bin/all.rs`.
fn targets(package: &Path) -> Vec<PathBuf> {
    let text = plan::manifest_of(package);
    let named = text.split(['"', '\'', '\n']).filter(|one| one.ends_with(".rs")).map(|one| package.join(one));
    let inside = |folder: &str| -> Vec<PathBuf> { std::fs::read_dir(package.join(folder)).into_iter().flatten().flatten().map(|one| one.path()).collect() };
    let lying = ["examples", "tests", "benches", "src/bin"].into_iter().flat_map(inside).map(|one| if one.is_dir() { one.join("main.rs") } else { one });
    let usual = ["src/lib.rs", "src/main.rs", "build.rs"].map(|one| package.join(one));
    named.chain(lying).chain(usual).map(|one| build::direct(&one)).filter(|one| one.extension().is_some_and(|one| one == "rs") && one.is_file()).collect()
}

impl Part {
    /// The files that something in our packages gets built from, now or with some feature.
    fn of_targets(&self) -> FxHashSet<PathBuf> {
        let packages: BTreeSet<&PathBuf> = self.plan.iter().flat_map(|plan| &plan.calls).filter(|one| one.is_ours && one.is_member).map(|one| &one.package).collect();
        packages.into_iter().flat_map(|package| targets(package).into_iter().flat_map(|one| share::may_have(&one, package))).collect()
    }

    /// The files of our packages that the build doesn't have.
    fn unbuilt(&self, look: &Look) -> Vec<PathBuf> {
        let Some(plan) = self.plan.as_ref().ok().filter(|_| self.root.is_dir()) else { return vec![] };
        let seen: FxHashSet<PathBuf> = look.sources.iter().map(|one| plan.base.join(&*one.file)).collect();
        let packages: BTreeSet<&PathBuf> = plan.calls.iter().filter(|one| one.is_ours && one.is_member).map(|one| &one.package).collect();
        let is_its = |folder: &PathBuf, one: &PathBuf| one.ancestors().skip(1).find(|one| one.join("Cargo.toml").is_file()) == Some(folder);
        packages.into_iter().flat_map(|folder| plan::rust_files(folder).into_iter().filter(|one| !seen.contains(one) && is_its(folder, one)).collect::<Vec<_>>()).collect()
    }

    /// Those of them that have a line or name something with one. One that nobody can read may have it.
    fn wanted(&self, look: &Look) -> Vec<Arc<read::Read>> {
        let Ok(plan) = &self.plan else { return vec![] };
        let mut found = vec![];
        for path in self.unbuilt(look) {
            let (text, unread) = build::text_or_why(&path);
            if unread.is_some() || may_be_in(&text) || self.names.iter().any(|one| text.contains(one)) {
                let mut read = read::read(&path.strip_prefix(&plan.base).unwrap_or(&path).display().to_string(), &text);
                read.unread = unread.or(read.unread);
                found.extend((read.unread.is_some() || may_be_in(&text) || read.naming(&self.names).next().is_some()).then(|| Arc::new(read)));
            }
        }
        found
    }

    /// `#[path = "../src/shelf.rs"] mod shelf;` in a test: there, `crate::hook` is another one than here. `joined` never changes what's said about our files,
    /// so whatever may be different there is open.
    fn leave_shared(&self, look: &mut Look) {
        let Ok(plan) = &self.plan else { return };
        // A link has another name for the same file
        let real = |file: &Path| std::fs::canonicalize(file).unwrap_or_else(|_| build::direct(file));
        let mut ours: FxHashMap<PathBuf, Vec<Text>> = FxHashMap::default();
        look.sources.iter().for_each(|one| ours.entry(real(&plan.base.join(&*one.file))).or_default().push(one.file.clone()));
        let package = |file: &Path| file.ancestors().skip(1).find(|one| one.join("Cargo.toml").is_file()).unwrap_or(&plan.base).to_path_buf();
        let unbuilt = self.unbuilt(look);
        let brought: Vec<(PathBuf, &PathBuf, bool)> = unbuilt.iter().flat_map(|path| share::brings_in(path, &package(path)).into_iter().filter(|one| ours.contains_key(&real(&one.0))).map(move |one| (one.0, path, one.1))).collect();
        // One that several of our crates have under different names. Each name has its own answer, and none of them knows about the other
        let twice: Vec<PathBuf> = ours.values().filter(|one| one.len() > 1).flatten().map(|one| plan.base.join(&**one)).collect();
        if brought.is_empty() && twice.is_empty() {
            return;
        }
        let texts: Vec<(String, Option<String>)> = unbuilt.iter().map(|one| build::text_or_why(one)).collect();
        // Those of this look: what's gone since the last one doesn't count
        let built = look.sources.iter().map(|one| plan.base.join(&*one.file)).filter_map(|one| self.reads.get_key_value(&one)).map(|one| (one.0, &one.1.text[..]));
        let all = built.chain(std::iter::zip(&unbuilt, texts.iter().map(|one| &one.0[..])));
        let macros: Vec<(PathBuf, String)> = all.flat_map(|(file, text)| share::macros_in(text).into_iter().map(|one| (real(file), one))).collect();
        // One that nobody can read may have macros with any name
        let is_unread = texts.iter().any(|one| one.1.is_some()) || self.reads.values().any(|one| one.unread.is_some());
        let gives_names = is_unread || texts.iter().any(|one| share::gives_names(&one.0));
        // Up to 2015, `use hook::a;` begins at the crate
        let is_old = plan.calls.iter().any(|one| one.is_ours && !one.args.iter().any(|one| one.starts_with("--edition=20") && one != "--edition=2015"));
        let mut shared: FxHashSet<Text> = FxHashSet::default();
        let near = |file: &Path, by: &Path| package(file) == package(by);
        let brought = brought.into_iter().map(|(file, by, is_included)| (near(&file, by), file, is_included));
        for (is_near, file, is_included) in brought.chain(twice.into_iter().map(|one| (near(&real(&one), &one), one, false))) {
            let one = share::shared(&real(&file), &package(&file), &macros, is_near, real(&file) != file);
            if is_included || gives_names || is_old || one.relies {
                shared.extend(one.files.iter().filter_map(|one| ours.get(&real(one))).flatten().cloned());
            }
        }
        for one in look.functions.iter_mut().filter(|one| shared.contains(&one.file)) {
            one.hidden.get_or_insert_with(|| "another crate has this file as well, and it may do something else there".into());
        }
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
        if let Some(library) = &self.library {
            memory::hand_on_beside(&mut units, &look.units, &library.ways);
            // What the examples bring along in C belongs to them alone. The project gets to it as well when they call it, and that's done by now
            let in_c = |plan: &Result<Plan, String>| plan.as_ref().map_or_else(|_| FxHashSet::default(), |one| library::foreign_defined(&one.foreign));
            let (mut theirs, usual) = (in_c(&extra.plan), in_c(&self.plan));
            theirs.retain(|one| !usual.contains(one));
            units::call_theirs(&mut units, &theirs);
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
            let sizes = || {
                let mut all = self.known.sizes();
                all.add(&extra.known.sizes());
                all
            };
            look.outside = library.outside_of(&mut look.units, &plan.foreign, sizes);
            look.units.extend(shows::unit(&look.outside, &look.units).map(Arc::new));
            memory::tell(&mut look);
        }
        look
    }

    /// Finds out what cargo wants to have compiled.
    fn prepare(&mut self, lock: &Option<File>, changed: &[PathBuf]) {
        self.missed.extend_from_slice(changed);
        let kept = Kept { folder: self.kept.clone(), lock, used: Mutex::default() };
        if !self.plan.as_ref().is_ok_and(|one| one.is_right(&self.missed)) {
            self.plan = Plan::of(&self.root, &kept, self.has_extra, &self.missed);
        }
    }

    /// `prepare` comes first. `plan`: another one than its own.
    fn look(&mut self, lock: &Option<File>, named: &[PathBuf], plan: Option<Plan>) -> Look {
        let changed = &std::mem::take(&mut self.missed)[..];
        let kept = Kept { folder: self.kept.clone(), lock, used: Mutex::default() };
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
            crate::threads::start(move || library::read(&folder))
        });
        let mut clock = Clock::new();
        let mut rounds = Rounds::new(&plan, &kept, changed, &self.known, &mut self.reads);
        let Compiled { mut crates, others, debug, left_out } = rounds.run();
        clock.say("  the compiler");
        // If one doesn't compile, nobody has asked for those that need it
        if plan.trouble.is_none() && crates.iter().all(rounds::Crate::is_built) {
            kept.tidy();
        }
        self.names = rounds.names_with_lines(&crates);
        list::list(&mut look, &rounds, &mut crates, &debug, &left_out);
        list::list_unbuilt(&mut look, &rounds, &left_out);
        let broken: String = crates.iter().filter(|one| !one.is_built()).flat_map(|one| &one.reads).flat_map(|one| [&*one.text, "\n"]).collect();
        clock.say("  what people see");
        self.known.forget();
        let debug = std::iter::zip(debug.0, debug.2).filter(|one| !one.1).map(|one| one.0);
        look.units = crates.into_iter().filter(|one| !plan.known.contains(&one.call.stem)).flat_map(|one| one.units).chain(others).chain(debug).collect();
        clock.say("  what the last look had goes");
        if let Some((outside, ways, index)) = begun.and_then(|one| one.join().ok()).filter(|one| !one.0.is_empty()) {
            let bodies = StdBodies::new(plan.sysroot.clone(), index);
            if let Some(to) = std::env::var_os("HOLDS_STD_CALLS") { bodies.measure(Path::new(&to), &outside); }
            let listed = listed::Listed::of(&plan.libdir, ways.made_by.as_deref(), outside.keys());
            // Where do the two differ? `tests/lists/rust_walk.py` shows that
            if let (Some(to), Some(list)) = (std::env::var_os("HOLDS_STD_NEEDS"), &listed) { list.beside(Path::new(&to), &outside); }
            self.library = Some(Library { of: of.clone(), outside, ways, bodies: Arc::new(bodies), listed });
        }
        match self.library.as_ref().filter(|one| one.of == of) {
            Some(library) => {
                clock.say("  Rust's own library is read");
                memory::hand_on(&mut look.units, &library.ways, &plan.foreign, &broken, if self.has_extra { "x" } else { "" });
                clock.say("  what the allocator does");
                look.outside = library.outside_of(&mut look.units, &plan.foreign, || self.known.sizes());
                clock.say("  what has no body here");
                look.units.extend(shows::unit(&look.outside, &look.units).map(Arc::new));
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
        // A sentence of ours has the long part behind it. Otherwise what's in front only says who it is, `cargo`, or which file
        let why: Text = format!("nothing was compiled here: {}", if head.starts_with("error") { rest } else if head.starts_with('`') { head } else { first }).into();
        let plan = Plan { base: if self.root.is_dir() { self.root.clone() } else { self.root.with_file_name("") }, ..Plan::default() };
        let all = if !named.is_empty() { named.to_vec() } else if self.root.is_file() { vec![self.root.clone()] } else { plan::rust_files(&self.root) };
        let mut rounds = Rounds::new(&plan, kept, &[], &self.known, &mut self.reads);
        let reads: Vec<_> = all.iter().map(|one| (rounds.read(one), why.clone())).collect();
        list::list_unbuilt(look, &rounds, &reads);
    }
}

impl Part {
    /// The library's own code for everything that has no body here, wherever it says more than the table may (`library::has_own_code`), with what that calls itself, until nothing new turns up.
    fn with_own_code(&self, look: &mut Look) {
        let (Some(library), Ok(plan)) = (&self.library, &self.plan) else { return };
        let (mut own, mut seen) = (Own::default(), FxHashSet::<Text>::default());
        let mut defined: FxHashSet<Text> = look.units.iter().flat_map(|unit| &unit.symbols).filter(|one| one.is != Is::Elsewhere && !one.is_private).map(|one| one.name.clone()).collect();
        let mut todo: Vec<Text> = elsewhere(&look.units);
        while !todo.is_empty() {
            let wanted: Vec<Text> = todo.into_iter().filter(|one| !defined.contains(one) && library::has_own_code(one, look.outside.get(one)) && seen.insert(one.clone())).collect();
            let from = own.units.len();
            for (name, unit) in std::iter::zip(&wanted, in_parallel(&wanted, |one| library.bodies.find(one))) {
                let Some(mut unit) = unit.filter(|one| one.unread.is_none()).map(Arc::unwrap_or_clone) else { continue };
                unit.symbols.iter_mut().filter(|one| one.name == *name).for_each(|one| one.is_private = false);
                unit.functions.iter_mut().for_each(|one| one.is_ours = false);
                defined.insert(name.clone());
                own.units.push(Arc::new(unit));
            }
            todo = elsewhere(&own.units[from..]);
        }
        // `assert_failed_inner` is only called in there
        shows::add(Arc::make_mut(&mut look.outside), &own.units);
        own.units.extend(shows::unit(&look.outside, &look.units).map(Arc::new));
        own.told = shows::with_body(&look.units);
        own.goes_in = look.units.iter().chain(&own.units).flat_map(|unit| shows::answering(unit)).collect();
        if own.units.is_empty() && own.told.is_empty() {
            return;
        }
        for name in own.units.iter().flat_map(|unit| unit.functions.iter().map(|one| unit.name(one.symbol))) {
            if let Some(known) = library::of_list(name) {
                own.outside.insert(name.clone(), known);
            }
        }
        library::add_lists(&mut own.outside, &look.units);
        let foreign = library::foreign_defined(&plan.foreign);
        for name in elsewhere(&own.units).iter().filter(|one| !look.outside.contains_key(*one)) {
            library::add_strange(&mut own.outside, name, &foreign);
        }
        look.own = Some(Arc::new(own));
    }
}

impl Part {
    /// What the list for this library says, if there is one.
    fn with_list(&self, look: &mut Look) {
        let Some(list) = self.library.as_ref().and_then(|one| one.listed.as_ref()) else { return };
        let mut clock = Clock::new();
        list.ask_apart(&mut look.units, Arc::make_mut(&mut look.outside));
        let own: &[Arc<Unit>] = look.own.as_ref().map_or(&[], |one| &one.units);
        look.listed = Arc::new(list.needs(look.units.iter().chain(own)));
        let defined: FxHashSet<&Text> = look.units.iter().chain(own).flat_map(|unit| &unit.symbols).filter(|one| one.is != Is::Elsewhere && !one.is_private).map(|one| &one.name).collect();
        let without = |units: &[Arc<Unit>]| elsewhere(units).into_iter().filter(|one| !defined.contains(one)).collect::<Vec<Text>>();
        let (usual, others) = (without(&look.units), without(own));
        list.leave_open(&usual, Arc::make_mut(&mut look.outside));
        list.leave_open(&others, Arc::make_mut(&mut look.outside));
        // It has only just been made, so nobody else has it yet
        if let Some(own) = look.own.as_mut().and_then(Arc::get_mut) {
            list.leave_open(&others, &mut own.outside);
        }
        clock.say_from(0, "  what the list says");
    }
}

#[cfg(test)]
impl Rust {
    /// The list for the Rust that's on this machine.
    fn list_here(&self) -> Option<listed::Listed> {
        let folder = plan::libdir_here()?;
        let (outside, ways, _) = library::read(&folder);
        listed::Listed::of(&folder, ways.made_by.as_deref(), outside.keys())
    }
}

/// Opens the code of every function that's still packed. The core may look at any of them, also at one that no code calls: it finds the one that checks a limit by its name (`helper` in `rules.rs`).
fn open_all(units: &mut [Arc<Unit>]) {
    let opened = in_parallel(units, |unit| {
        unit.functions.iter().any(|one| one.blocks.is_packed()).then(|| {
            let mut unit = Unit::clone(unit);
            unit.functions.iter_mut().for_each(|one| _ = one.blocks.open());
            Arc::new(unit)
        })
    });
    for (unit, opened) in units.iter_mut().zip(opened) {
        *unit = opened.unwrap_or_else(|| unit.clone());
    }
}

/// Opens the code of these functions, and of all that they lead to, one step after the other.
fn open_what(units: &mut [Arc<Unit>], is_first: impl Fn(&Unit, &Function) -> bool + Sync) {
    let mut seen: FxHashSet<(u32, Is)> = FxHashSet::default();
    let mut opened: Vec<(u32, u32, Vec<Block>)> = vec![];
    {
        let all: Vec<&Arc<Unit>> = units.iter().collect();
        let mut named: FxHashMap<&Text, Vec<(u32, Is)>> = FxHashMap::default();
        for (unit, at) in all.iter().zip(0..) {
            unit.symbols.iter().filter(|one| one.is != Is::Elsewhere).for_each(|one| named.entry(&one.name).or_default().push((at, one.is)));
        }
        let firsts = in_parallel(units, |unit| (0..).zip(&unit.functions).filter(|one| is_first(unit, one.1)).map(|one| one.0).collect::<Vec<u32>>());
        let mut todo: Vec<(u32, Is)> = firsts.into_iter().zip(0..).flat_map(|(all, at)| all.into_iter().map(move |one| (at, Is::Function(one)))).collect();
        while let Some((at, one)) = todo.pop() {
            if !seen.insert((at, one)) {
                continue;
            }
            let unit = all[at as usize];
            let mut see = |name: SymId| {
                let symbol = &unit.symbols[name.at()];
                if symbol.is != Is::Elsewhere {
                    todo.push((at, symbol.is));
                }
                // Several pieces may have the same one, and it's not for here to say which of them counts
                if !symbol.is_private {
                    todo.extend(named.get(&symbol.name).into_iter().flatten());
                }
            };
            match one {
                Is::Function(number) => {
                    let function = &unit.functions[number as usize];
                    let open = function.opened();
                    names_of(&open, &mut see);
                    if function.blocks.is_packed() {
                        opened.push((at, number, open.into_owned().blocks.into_iter().collect()));
                    }
                }
                Is::Global(one) => unit.globals[one as usize].parts.iter().for_each(|one| names_in(&one.1, &mut see)),
                Is::Elsewhere => {}
            }
        }
    }
    for (at, one, blocks) in opened {
        Arc::make_mut(&mut units[at as usize]).functions[one as usize].blocks = blocks.into();
    }
}

/// What these mention and don't have.
fn elsewhere(units: &[Arc<Unit>]) -> Vec<Text> {
    let all: BTreeSet<&Text> = units.iter().flat_map(|unit| &unit.symbols).filter(|one| one.is == Is::Elsewhere).map(|one| &one.name).collect();
    all.into_iter().cloned().collect()
}

impl Library {
    /// Everything that has no body in these pieces. `foreign`: what the project brings along itself is no function of the system, whatever it's called.
    fn outside_of(&self, units: &mut [Arc<Unit>], foreign: &[PathBuf], sizes: impl FnOnce() -> room::Sizes) -> Arc<FxHashMap<Text, Outside>> {
        let foreign = library::foreign_defined(foreign);
        let mut table = self.outside.clone();
        table.retain(|name, _| foreign.is_empty() || !foreign.contains(name));
        let mut clock = Clock::new();
        // Thousands of pieces have the same names, and each one only counts once
        let strange = units.iter().flat_map(|unit| &unit.symbols).filter(|one| one.is == Is::Elsewhere || one.name.contains("unchecked")).map(|one| &one.name);
        for one in strange.collect::<FxHashSet<_>>() {
            library::add_strange(&mut table, one, &foreign);
        }
        let others = units.iter().flat_map(|unit| unit.functions.iter().filter(|one| !one.is_ours).map(|one| (unit.name(one.symbol), &unit.files[one.place.file as usize])));
        let others: Vec<(&Text, &Text)> = others.collect::<FxHashSet<_>>().into_iter().collect();
        let found = in_parallel(&others.chunks(1024).collect::<Vec<_>>(), |part| {
            let mut found = FxHashMap::default();
            part.iter().for_each(|one| library::add_std_override(&mut found, one.0, one.1));
            found
        });
        table.extend(found.into_iter().flatten());
        clock.say_from(100, "      names that mean something special");
        library::add_handlers(&mut table, units);
        clock.say_from(100, "      who keeps functions for later");
        shows::add(&mut table, units);
        clock.say_from(100, "      who shows something");
        let printing: FxHashSet<Text> = library::add_caught(&mut table, units, &self.ways, sizes).into_iter().collect();
        clock.say("    who panics where somebody catches it");
        for unit in units.iter_mut().filter(|_| !printing.is_empty()) {
            let catching: Vec<_> = unit.functions.iter().map(|one| one.symbol).filter(|one| printing.contains(unit.name(*one)) && !unit.assumed.iter().any(|old| old.0 == *one)).collect();
            if !catching.is_empty() {
                Arc::make_mut(unit).assumed.extend(catching.into_iter().map(|one| (one, "what gets printed in there isn't lost".into())));
            }
        }
        library::add_lists(&mut table, units);
        Arc::new(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::answer::Answer;
    use crate::core::ask::Verdict;
    use crate::core::check::answers;

    /// One place opens files of others, and one starts programs: `walk.rs` and `watch.rs`. Whoever does it somewhere else would wait at a pipe, read a file without an end,
    /// or never stop what they've started.
    #[test]
    fn only_one_place_opens_files_and_only_one_starts_programs() {
        let words = ["fs::read(", "fs::read_to_string(", "File::open(", "File::options(", "OpenOptions", "fs::copy(", "io::copy(", "BufReader", "Command::new(", ".output()", ".status()", ".spawn()", ".exec()"];
        let known = [
            // The system's own files about what's running
            ("watch.rs", "fs::read_to_string("), ("watch.rs", "Command::new("), ("watch.rs", ".spawn()"), ("watch.rs", ".status()"), ("watch.rs", ".output()"),
            // A file of ours, to hold on to it, and one of the compiler's
            ("plan.rs", "File::open("), ("bodies.rs", "File::open("),
            // The name of one of the library's own functions, and nobody calls it there
            ("library.rs", "OpenOptions"),
        ];
        let (mut found, mut wrong) = (std::collections::BTreeSet::new(), vec![]);
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lang/rust");
        for file in std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().path()).filter(|one| one.extension().is_some_and(|one| one == "rs")) {
            let (name, text) = (file.file_name().unwrap().to_str().unwrap().to_string(), std::fs::read_to_string(&file).unwrap());
            let own = text.split("\n#[cfg(test)]\nmod tests {").next().unwrap();
            for line in own.lines().filter(|one| !one.trim_start().starts_with("//")) {
                for word in words.iter().filter(|word| line.contains(*word)) {
                    match known.iter().find(|one| **one == (&*name, *word)) {
                        Some(one) => _ = found.insert(*one),
                        None => wrong.push(format!("{name}: {}", line.trim())),
                    }
                }
            }
        }
        assert!(wrong.is_empty() && found.len() == known.len(), "{wrong:#?}");
        // And that's the one that keeps away what lies in the project
        let text = include_str!("watch.rs");
        assert_eq!(text.split("\nmod tests {").next().unwrap().matches("Command::new(").count(), 1);
    }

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

    /// `serve` can run for days, while files come and go.
    #[test]
    fn nothing_is_remembered_of_files_that_are_gone() {
        let tmp = TempDir::new("gone");
        tmp.write("p/Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
        let lib = tmp.write("p/src/lib.rs", "");
        let mut project = Rusty::new(&tmp.0.join("p"), &tmp.0.join("cache"));
        for at in 0..3 {
            tmp.write("p/src/lib.rs", &format!("pub mod one{at};\n"));
            let one = tmp.write(&format!("p/src/one{at}.rs"), "// holds: uses nothing\npub fn f() {}\n");
            let look = project.look(&[lib.clone(), one.clone()], &[lib.clone(), one.clone()]);
            assert!(look.troubles.is_empty() && look.sources.len() == 2, "{:?}", look.troubles);
            let mut known: Vec<&PathBuf> = project.usual.reads.keys().collect();
            known.sort();
            assert_eq!(known, [&lib, &one]);
            std::fs::remove_file(one).unwrap();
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
