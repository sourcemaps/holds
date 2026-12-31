//! The language part for Rust. `plan`: what cargo wants to have compiled. `read`: the text. `rounds`: compiles it all (`build`), asks the compiler what the
//! text alone doesn't say (`copy`, `calls`), and reads what comes out (`units`, `types`). `list`: what people see of it. `library`, `system`, `bodies`:
//! what Rust's own library does.

mod bodies;
mod build;
mod calls;
mod copy;
mod library;
mod list;
mod plan;
mod read;
mod rounds;
mod system;
mod types;
mod units;

use super::*;
use crate::core::check::Clock;
use bodies::StdBodies;
use plan::{Kept, Plan};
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
        let kept = std::path::absolute(kept).unwrap_or(kept.into()).join(format!("rust-{mark:016x}"));
        if !kept.join(plan::OF).is_file() {
            plan::begin_in(&kept, root);
        }
        let part = |kept: PathBuf, has_extra| Part { root: root.into(), kept, has_extra, plan: None, library: None, known: units::Known::default(), reads: FxHashMap::default() };
        Box::new(Rusty { usual: part(kept.clone(), false), extra: part(kept.join("extra"), true) })
    }
}

/// Examples and tests get built only if somebody asks about one of their files, and somewhere else. So nobody can tell from the other answers whether
/// that has ever happened.
struct Rusty {
    usual: Part,
    extra: Part,
}

struct Part {
    root: PathBuf,
    kept: PathBuf,
    has_extra: bool,
    plan: Option<Plan>,
    library: Option<Library>,
    known: units::Known,
    reads: FxHashMap<PathBuf, Arc<read::Read>>,
}

/// Rust's own library.
struct Library {
    /// Where it lies, and a number that changes with its toolchain.
    of: (PathBuf, u64),
    /// Without what's strange in this project.
    outside: FxHashMap<Text, Outside>,
    bodies: Arc<dyn Bodies>,
}

impl Project for Rusty {
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look {
        let lock = plan::lock(&self.usual.kept);
        let look = self.usual.look(&lock, named, changed);
        let base = &self.usual.root;
        let has = |look: &Look, file: &PathBuf| look.sources.iter().any(|one| base.join(&*one.file) == *file);
        if !base.is_dir() || look.troubles.iter().any(|one| !one.is_note && one.line == 0) || named.iter().all(|one| has(&look, one)) {
            return look;
        }
        let more = self.extra.look(&lock, named, changed);
        if named.iter().any(|one| !has(&look, one) && has(&more, one)) { more } else { look }
    }
}

impl Part {
    fn look(&mut self, lock: &Option<File>, named: &[PathBuf], changed: &[PathBuf]) -> Look {
        let kept = Kept { folder: self.kept.clone(), lock };
        let mut look = Look { shown: Some(library::shown), tables_are_open: true, crashes_plainly: Some(library::crashes_plainly), ..Look::default() };
        let about: Text = if self.root.is_file() { self.root.file_name().unwrap_or_default().to_string_lossy().into() } else { "Cargo.toml".into() };
        let trouble = |what: String| Trouble { file: about.clone(), line: 0, what, is_note: false };
        let old = self.plan.take().filter(|one| one.is_right(changed));
        let plan = match old.map_or_else(|| Plan::of(&self.root, &kept, self.has_extra, changed), Ok) {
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
        list::list(&mut look, &rounds, &mut crates, &debug, &left_out);
        list::list_unbuilt(&mut look, &rounds, &left_out);
        clock.say("  what people see");
        self.known.forget();
        look.units = crates.into_iter().flat_map(|one| one.units).chain(others).chain(debug).collect();
        if let Some((outside, index)) = begun.and_then(|one| one.join().ok()).filter(|one| !one.0.is_empty()) {
            self.library = Some(Library { of: of.clone(), outside, bodies: Arc::new(StdBodies::new(plan.sysroot.clone(), index)) });
        }
        match self.library.as_ref().filter(|one| one.of == of) {
            Some(library) => {
                look.outside = library.outside_of(&look.units, &plan.foreign);
                look.bodies = Some(library.bodies.clone());
            }
            None => look.troubles.push(trouble("there's no `rustc` here, or it has no library".into())),
        }
        clock.say("  what Rust's own library does");
        self.plan = Some(plan);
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
