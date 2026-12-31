//! The whole program, from a file to the lines that it prints.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime};

const SOURCE: &str = "pub fn days(month: u8 /* holds: 1..=12 */) -> u8 /* holds: 28..=31 */ { if month == 2 { 28 } else { 31 } }
pub fn wrong(x: u8) -> u8 { days(x) }
pub fn right(x: u8) -> u8 { days(x % 12 + 1) }
// holds: uses nothing
pub fn other(x: u8) -> u8 { x / 2 }
";

/// A folder that's gone at the end.
struct Folder(PathBuf);

/// What's kept between two calls. Nothing of that is of any use the next time, because these projects are somewhere else then.
fn kept() -> &'static Path {
    static KEPT: LazyLock<PathBuf> = LazyLock::new(|| {
        let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join("holds-kept");
        let _ = std::fs::remove_dir_all(&kept);
        kept
    });
    &KEPT
}

impl Folder {
    fn new(name: &str) -> Self {
        // A test that was killed couldn't take its folder along
        for one in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let name = one.file_name().to_string_lossy().into_owned();
            let whose = name.strip_prefix("holds-whole-").and_then(|one| one.trim_end_matches(".link").rsplit('-').next()?.parse::<u32>().ok());
            if whose.is_some_and(|one| !Path::new(&format!("/proc/{one}")).exists()) {
                let _ = if name.ends_with(".link") { std::fs::remove_file(one.path()) } else { std::fs::remove_dir_all(one.path()) };
            }
        }
        let folder = std::env::temp_dir().join(format!("holds-whole-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
        let folder = Folder(folder);
        folder.write(SOURCE);
        folder
    }

    fn file(&self) -> PathBuf {
        self.0.join("src/lib.rs")
    }

    fn write(&self, text: &str) {
        std::fs::write(self.file(), text).unwrap();
    }

    /// A project with these files, and what's said about them.
    fn of(name: &str, files: &[(&str, &str)]) -> Vec<serde_json::Value> {
        let folder = Folder::new(name);
        std::fs::remove_file(folder.file()).unwrap();
        for (file, text) in files {
            std::fs::create_dir_all(folder.0.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.0.join(file), text).unwrap();
        }
        let said = folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout;
        String::from_utf8(said).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect()
    }

    fn holds(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_holds"));
        command.env("HOLDS_CACHE", kept()).env_remove("HOLDS_BREAK").stderr(Stdio::null());
        command
    }

    fn check(&self, breaks: &str) -> (Vec<String>, i32) {
        let done = self.holds().arg("check").arg(self.file()).env("HOLDS_BREAK", breaks).output().unwrap();
        (String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect(), done.status.code().unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("link"));
    }
}

/// What's kept of projects that aren't there any more, or of crates that had another version once, would stay for ever.
#[test]
fn nothing_stays_of_what_is_gone() {
    let place = Folder::new("place");
    let kept = place.0.join("kept");
    let check = |one: &Folder| {
        let done = one.holds().env("HOLDS_CACHE", &kept).arg("check").arg(one.file()).output().unwrap();
        assert!(String::from_utf8(done.stdout).unwrap().contains("\"promise\": \"kept\""));
    };
    let of = |one: &Folder| {
        let mut all = std::fs::read_dir(&kept).unwrap().map(|one| one.unwrap().path());
        all.find(|path| std::fs::read_to_string(path.join("of")).is_ok_and(|root| Path::new(&root) == one.0)).unwrap()
    };
    let make_old = |one: &Path| std::fs::File::open(one).unwrap().set_modified(SystemTime::now() - Duration::from_secs(40 * 24 * 60 * 60)).unwrap();
    let all = ["goes", "rests", "stays"].map(Folder::new);
    all.iter().for_each(check);
    let [gone, rests, stays] = [0, 1, 2].map(|one| of(&all[one]));
    // Somebody writes the name into this one just now
    let begun = kept.join("rust-0123456789abcdef");
    std::fs::create_dir(&begun).and_then(|_| std::fs::write(begun.join("of"), "")).unwrap();
    std::fs::remove_dir_all(&all[0].0).unwrap();
    [rests.join("of"), rests.join("ir"), rests.clone(), stays.join("of")].iter().for_each(|one| make_old(one));
    check(&Folder::new("comes"));
    assert_eq!([&gone, &rests, &stays, &begun].map(|one| one.is_dir()), [false, false, true, true]);
    // The one that somebody works on begins anew, but only when cargo has to be asked again anyway
    let left = stays.join("ir/left");
    std::fs::write(&left, "").unwrap();
    check(&all[2]);
    assert!(left.is_file());
    std::fs::write(all[2].0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.2.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
    check(&all[2]);
    assert!(!left.is_file());
}

/// Another version of this program may plan and compile in another way, so it begins anew.
#[test]
fn another_program_begins_anew() {
    let folder = Folder::new("programs");
    let (usual, other, kept) = (Path::new(env!("CARGO_BIN_EXE_holds")), folder.0.join("other"), folder.0.join("kept"));
    std::fs::copy(usual, &other).unwrap();
    let all = [usual, usual, &other].map(|program| {
        assert_eq!(Command::new(program).env("HOLDS_CACHE", &kept).arg("check").arg(folder.file()).output().unwrap().status.code(), Some(1));
        std::fs::read_dir(&kept).unwrap().filter(|one| one.as_ref().unwrap().path().is_dir()).count()
    });
    assert_eq!(all, [1, 1, 2]);
}

/// Two at the same time would take away from each other what they've just written. If somebody stops one, its compilers still write for a while.
#[test]
fn only_one_at_a_time_works_in_a_kept_folder() {
    let folder = Folder::new("busy");
    let (begun, kept) = (folder.0.join("begun"), folder.0.join("kept"));
    std::fs::write(folder.0.join("build.rs"), format!("fn main() {{ std::fs::write({begun:?}, \"\").unwrap(); std::thread::sleep(std::time::Duration::from_secs(2)); }}")).unwrap();
    let start = || folder.holds().env("HOLDS_CACHE", &kept).arg("check").arg(folder.file()).stdout(Stdio::null()).spawn().unwrap();
    let mut first = start();
    while !begun.is_file() {
        assert!(first.try_wait().unwrap().is_none(), "it has ended, and cargo never came to the build script");
        std::thread::sleep(Duration::from_millis(10));
    }
    first.kill().unwrap();
    first.wait().unwrap();
    let of = std::fs::read_dir(&kept).unwrap().map(|one| one.unwrap().path().join("of")).find(|one| one.is_file()).unwrap();
    let mine = std::fs::File::open(of).unwrap();
    assert!(mine.try_lock().is_err(), "cargo is still there");
    mine.lock().unwrap();
    let mut second = start();
    std::thread::sleep(Duration::from_secs(1));
    assert!(second.try_wait().unwrap().is_none(), "it had to wait");
    mine.unlock().unwrap();
    assert_eq!(second.wait().unwrap().code(), Some(1));
}

fn line<'l>(all: &'l [String], function: &str) -> &'l str {
    all.iter().find(|one| one.contains(&format!("\"function\": \"{function}\""))).unwrap_or_else(|| panic!("nothing about {function}: {all:?}"))
}

/// Whatever goes wrong in one function, all others get their answers, and this one says what has happened.
#[test]
fn breaking_down_only_costs_its_own_function() {
    let folder = Folder::new("breaks");
    for (lines, how) in std::iter::zip(10.., ["panic", "abort", "overflow", "forever", "busy", "memory"]) {
        // In other lines, so that nothing is known from before
        folder.write(&format!("{}{SOURCE}", "\n".repeat(lines)));
        let (broken, number) = folder.check(&format!("right:{how}"));
        assert!(number == 1 && broken.len() == 4, "{how} {number} {broken:?}");
        let why = if how == "memory" { "takes too much memory to go through" } else { "broke down here" };
        assert!(line(&broken, "right").contains(why), "{how} {broken:?}");
        // Next time it may go better, so nothing of that is kept
        let (all, _) = folder.check("");
        assert!(line(&all, "right").contains("\"ok\""), "{how} {all:?}");
        assert!(line(&all, "wrong").contains("\"mistake\", \"at\": \"x = 0\""));
        for other in ["days", "wrong", "other"] {
            assert_eq!(line(&broken, other), line(&all, other), "{how}");
        }
    }
}

/// More than anybody can go through: each of the bits is a question of its own.
fn many() -> String {
    let bits: String = (0..40).map(|one| format!("if x >> {one} & 1 == 1 {{ sum = sum.rotate_left(3) ^ x / {}; }} ", one + 3)).collect();
    format!("pub fn many(x: u64) -> u64 /* holds: ..=9 */ {{ let mut sum = x; {bits} sum % 10 }}\n")
}

/// No proof may take longer than others wait for it. What it could do until then counts, so that the same question gets the same answer everywhere.
#[test]
fn each_proof_ends() {
    let folder = Folder::new("ends");
    // `again` asks what `all` was before `deep` had it, and that was once the same as after it
    folder.write(&(many() + "fn deep(all: &mut Option<u8>, n: u32) -> Option<u8> { if n == 0 { *all } else { deep(all, n - 1) } }
pub fn again(all: &mut Option<u8>, n: u32) -> u8 /* holds: 0 */ { let a = deep(all, n); let x = all.unwrap_or(0); let b = deep(all, n); let y = all.unwrap_or(0); x ^ y }
pub fn quick(x: u8) -> u8 /* holds: ..=9 */ { x % 10 }
"));
    let ask = || {
        let mut child = folder.holds().arg("check").arg(folder.file()).env("HOLDS_CACHE", folder.0.join("kept")).stdout(Stdio::piped()).spawn().unwrap();
        for _ in 0..600 {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = child.kill();
        BufReader::new(child.stdout.take().unwrap()).lines().map(Result::unwrap).collect::<Vec<_>>()
    };
    let all = ask();
    assert!(all.len() == 4, "{all:?}");
    assert!(line(&all, "many").contains(r#""verdict": "unsure", "why": "takes too long to go through""#), "{all:?}");
    assert!(line(&all, "again").contains("unsure"), "{all:?}");
    assert!(line(&all, "quick").contains(r#""verdict": "ok""#), "{all:?}");
    std::fs::remove_dir_all(folder.0.join("kept")).unwrap();
    assert_eq!(ask(), all);
}

/// Without the solver, less gets decided. Whoever has a broken installation hears that, and once it's repaired, nothing of it stays.
#[test]
fn a_missing_solver_is_named() {
    let folder = Folder::new("solver");
    folder.write("pub fn square(x: u32) -> u32 /* holds: ..=4 */ { x.wrapping_mul(x) % 8 }\npub fn plain(x: u8) -> u8 /* holds: ..=9 */ { x % 10 }\n");
    for _ in 0..2 {
        let done = folder.holds().arg("check").arg(folder.file()).env("HOLDS_CACHE", folder.0.join("kept")).env("HOLDS_Z3", "/nowhere/libz3.so").stderr(Stdio::piped()).output().unwrap();
        let (said, errors) = (String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap());
        assert!(errors.starts_with("holds: `libz3.so` can't be loaded (/nowhere/libz3.so: ") && errors.lines().count() == 1, "{errors}");
        assert!(said.contains(r#""verdict": "unsure""#) && said.contains(r#""verdict": "ok""#), "{said}");
    }
}

/// Does it say what the name of the function promises? See tests/handed for what the names mean. Nothing if it's a name without any.
fn is_right(said: &serde_json::Value) -> Option<bool> {
    // Constants have a name and no function
    let name = said["function"].as_str().or(said["name"].as_str())?;
    let (kind, _) = name.rsplit("::").next()?.split_once('_')?;
    let has = |verdict: &str| said["verdict"] == verdict || said["types"].as_array().is_some_and(|all| all.iter().any(|one| one["verdict"] == verdict));
    let is_right = match &*kind.to_lowercase() {
        "m" => has("mistake"),
        "r" => has("ok") && !has("mistake") && !has("unsure"),
        "w" => has("mistake") || has("unsure"),
        "q" => !has("mistake"),
        "n" => said["types"].is_null() && said["verdict"].is_null(),
        // needs.rs
        "k" => said["open"].is_null() && said["needs"].as_array().is_none_or(|all| all.is_empty()),
        "c" => said["open"].is_null() && said["needs"] == serde_json::json!(["clock"]),
        "o" => said["open"].is_string(),
        "x" => said["promise"] == "broken",
        "p" => said["promise"] == "open",
        "y" => said["promise"] == "kept",
        _ => return None,
    };
    // Only the first of the two lines is wrong
    let two = || said["types"].as_array().unwrap().iter().map(|one| one["verdict"].as_str().unwrap()).collect::<Vec<_>>();
    Some(is_right && !(name.starts_with("m_") && name.ends_with("two_lines") && two() != ["mistake", "ok"]))
}

fn is_rust(version: &str) -> bool {
    String::from_utf8(Command::new("rustc").arg("-V").output().unwrap().stdout).unwrap().starts_with(&format!("rustc {version}."))
}

/// Whoever names a function with limits answers for every call that comes of it, however it gets there. See the files for what their names mean.
#[test]
fn a_function_is_followed_wherever_it_goes() {
    // 1.85 leaves a closure out that nobody calls, and the body of an `async` function that nobody waits for
    let is_gone = |one: &str| ["doesn't show what happens with it", "hasn't made its body yet"].iter().any(|why| one.contains(why)) && (is_rust("1.85") || is_rust("1.86"))
        // Since the core keeps apart what others may change, 1.85's way to call a `Box<dyn Fn>` is one step too far for it
        || ["\"c_boxed\"", "\"k_counts_kept\""].iter().any(|name| one.contains(name)) && one.contains("a place that others may change") && is_rust("1.85")
        // Until 1.88, a call in a chain of methods stands in the line where the chain begins
        || ["\"r_map\"", "\"r_option\"", "\"r_filtered\"", "\"r_method\""].iter().any(|name| one.contains(name)) && one.contains("doesn't show what happens with it") && (is_rust("1.87") || is_rust("1.88"))
        // Until 1.89, no constant may lead to a `static` with a lock in it (`made_new.rs`), so that crate doesn't compile there
        || one.contains("\"y_") && one.contains("its crate doesn't compile in line 61") && ["1.85", "1.86", "1.87", "1.88", "1.89"].into_iter().any(is_rust);
    // Each file, and how many answers in there have such a name. One that's missing would be silent
    for (name, count) in [("owned", 28), ("caught", 47), ("strangers", 22), ("cells", 22), ("boxed", 5), ("lines", 11), ("arcs", 27), ("own", 25), ("ways", 37), ("roundabout", 43), ("given_back", 13), ("inputs", 18), ("needs", 61), ("told", 31), ("globals", 21), ("unwritten", 22), ("names", 42), ("generic", 28), ("everyday", 29), ("left_out", 18), ("later", 56), ("inner", 9), ("hidden", 14), ("numbers", 29), ("bools", 31), ("rooms", 16), ("given_away", 23), ("parts", 12), ("stored", 31), ("beside", 4), ("always", 7), ("spread", 12), ("constants", 13), ("made", 6), ("wrapped", 24), ("dropped", 8), ("kinds", 12), ("twice", 6), ("lazy", 6), ("again", 21), ("renamed", 7), ("exported", 3), ("moved", 44), ("got_out", 11), ("made_new", 7), ("shared", 22)] {
        let folder = Folder::new(&format!("handed-{name}"));
        folder.write(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/handed/{name}.rs"))).unwrap());
        let (all, _) = folder.check("");
        let right = all.iter().filter_map(|one| is_right(&serde_json::from_str(one).unwrap()).map(|is_right| (one, is_right)));
        assert_eq!(right.inspect(|(one, is_right)| assert!(*is_right || is_gone(one), "{name}: {one}")).count(), count, "{name}: {all:#?}");
        let says = |what: &str| all.iter().any(|one| one.contains(what));
        assert!(!says("__holds") && !says("keep = ") && !says("{async_"), "a name of ours, or of the compiler: {all:#?}");
        let is_quiet = |one: &String| is_right(&serde_json::from_str(one).unwrap()).is_some() || !one.contains("\"unsure\"") || one.contains("every type can have its own");
        assert!(name != "everyday" || all.iter().all(is_quiet), "{all:#?}");
    }
}

/// Nothing in the text calls these: the project's own allocator, a function with a name that the library calls, or what runs when a thread or the program ends.
#[test]
fn what_hooks_itself_in_counts() {
    let text = |name: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/handed/{name}.rs"))).unwrap();
    let is_wrong = |one: &serde_json::Value, need: &str| match one["function"].as_str().and_then(|one| one.split_once('_')) {
        Some(("w", name)) => !one["needs"].as_array().unwrap().iter().any(|one| one == need) && name != "take_hook" || one["promise"] == "kept",
        Some(("y", _)) => one["promise"] != "kept",
        _ => false,
    };
    for (name, need, count) in [("allocator", "computer", 11), ("counted", "", 2), ("hooks", "prints", 9), ("ending", "computer", 11), ("instead", "computer", 10)] {
        let all = Folder::of(&format!("hooks-{name}"), &[("Cargo.toml", &package(name, "")), ("src/lib.rs", &text(name))]);
        assert_eq!(all.iter().filter(|one| one["promise"].is_string()).count(), count, "{all:#?}");
        let wrong: Vec<_> = all.iter().filter(|one| is_wrong(one, need)).collect();
        assert!(wrong.is_empty(), "{name}: {wrong:#?}");
    }
    // One that only the tests have says nothing about the library
    let one = text("allocator").split("// holds:").next().unwrap().to_string() + "#[test] fn all() { of_tests::consume(String::from(\"a\")) }\n";
    let all = Folder::of("hooks-tests", &[("Cargo.toml", &package("of-tests", "")), ("src/lib.rs", "// holds: uses nothing\npub fn consume(_: String) {}\n"), ("tests/one.rs", &one)]);
    assert!(all.iter().any(|one| one["promise"] == "kept"), "{all:#?}");
}

/// Cargo tells tests and benches where the project's programs are, also those with a dash in their name (no shell knows such a variable) and those that need a
/// feature. No program has to be built for that. And if a test doesn't compile, everybody else still gets an answer.
#[test]
fn tests_know_where_the_programs_are() {
    let more = "[features]\nextra = []\n[[bin]]\nname = \"with-dash\"\npath = \"src/a.rs\"\n[[bin]]\nname = \"needs-more\"\npath = \"src/a.rs\"\nrequired-features = [\"extra\"]\n[[bench]]\nname = \"two\"\nharness = false\n";
    let main = "// holds: uses nothing\nfn kept_in() {}\nfn main() { kept_in() }\n";
    let test = |more: &str| format!("const DASH: &str = env!(\"CARGO_BIN_EXE_with-dash\");\nconst ALL: [&str; 6] = [env!(\"CARGO_BIN_EXE_be-env\"), env!(\"CARGO_BIN_EXE_needs-more\"), env!(\"CARGO_TARGET_TMPDIR\"), env!(\"CARGO_CRATE_NAME\"), env!(\"CARGO_PRIMARY_PACKAGE\"), env!(\"CARGO_PKG_NAME\")];\n\
        // holds: gives 47\nfn kept_byte() -> u8 {{ DASH.as_bytes()[0] }}\n{more}\nfn main() {{ kept_byte(); }}\n");
    let example = "// holds: gives 1..=9\nfn kept_len() -> usize { env!(\"CARGO_BIN_NAME\").len() }\nfn main() { kept_len(); }\n";
    let files = [("Cargo.toml", package("be-env", more)), ("src/lib.rs", "// holds: uses nothing\npub fn kept_lib() {}\n".into()), ("src/main.rs", main.into()), ("src/a.rs", main.into()), ("examples/three.rs", example.into()),
        ("tests/one.rs", test("#[test] fn all() { ALL; }")), ("tests/broken.rs", test("fn odd() -> u8 { \"\" }")), ("benches/two.rs", test(""))];
    let all = Folder::of("where-programs-are", &files.each_ref().map(|one| (one.0, &*one.1)));
    let is_right = |one: &&serde_json::Value| one["promise"] == "kept" || one["types"][0]["verdict"] == "ok";
    let mut right: Vec<&str> = all.iter().filter(|one| one["function"].as_str().is_some_and(|one| one.starts_with("kept"))).filter(is_right).map(|one| one["file"].as_str().unwrap()).collect();
    right.sort();
    assert_eq!(right, ["benches/two.rs", "examples/three.rs", "src/a.rs", "src/lib.rs", "src/main.rs", "tests/one.rs"], "{all:#?}");
    let errors: Vec<&str> = all.iter().filter(|one| one["error"].is_string()).map(|one| one["file"].as_str().unwrap()).collect();
    assert_eq!(errors, ["tests/broken.rs"], "{all:#?}");
}

/// `debug_assert!` makes a second build of everything. What the release build says comes first, in the order of the lines.
#[test]
fn a_debug_build_hides_no_reason() {
    let folder = Folder::new("both-builds");
    folder.write("pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\npub fn twice(x: u8) -> u8 { debug_assert!(x < 255); x }\npub fn hands(to: fn(fn(u8) -> u8)) { to(days); }\n\
        pub fn kinds<T>(_: &T) -> u8 { days(std::mem::size_of::<T>() as u8) }\npub fn uses() -> u8 { kinds(&0u8) }\npub fn two(x: u8) -> u8 {\n    let a = days(3);\n    a + days(x)\n}\n");
    let all: Vec<serde_json::Value> = folder.check("").0.iter().map(|one| serde_json::from_str(one).unwrap()).collect();
    let of = |name: &str| all.iter().find(|one| one["function"] == name).unwrap()["types"].as_array().unwrap().clone();
    assert!(of("hands")[0]["why"].as_str().unwrap().starts_with("it's handed on") && of("kinds")[0]["why"].as_str().unwrap().starts_with("is generic"), "{all:#?}");
    assert_eq!(of("two").iter().map(|one| (one["line"].as_u64().unwrap(), one["verdict"].as_str().unwrap().to_string())).collect::<Vec<_>>(), [(7, "ok".into()), (8, "mistake".into())]);
}

#[test]
fn every_way_outside_has_its_word() {
    let folder = Folder::new("words");
    let newer = if is_rust("1.85") { "" } else { "pub fn waits__once(a: &std::sync::OnceLock<u8>) -> u8 { *a.wait() }\n" };
    folder.write(&format!("{}{newer}", include_str!("handed/words.rs")));
    let all: Vec<serde_json::Value> = folder.check("").0.iter().map(|one| serde_json::from_str(one).unwrap()).collect();
    assert!(all.len() > 40, "{all:#?}");
    let is_wrong = |one: &serde_json::Value| {
        let mut said: Vec<&str> = one["needs"].as_array().unwrap().iter().map(|one| one.as_str().unwrap()).collect();
        said.sort();
        let wanted = one["function"].as_str().unwrap().split("__").next().unwrap();
        !one["open"].is_null() || wanted != if said.is_empty() { "nothing".into() } else { said.join("_") }
    };
    let wrong: Vec<_> = all.iter().filter(|one| is_wrong(one)).map(|one| one.to_string()).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Several crates, a build script, macros, and files in odd places. Nothing changes in there, and whoever only asks about one file hears the same.
#[test]
fn a_project_with_everything_in_it() {
    fn files(folder: &Path) -> Vec<(PathBuf, std::time::SystemTime)> {
        let all = std::fs::read_dir(folder).unwrap().flatten().map(|one| one.path());
        all.flat_map(|one| if one.is_dir() { files(&one) } else { vec![(one.clone(), one.metadata().unwrap().modified().unwrap())] }).collect()
    }
    let folder = Folder::new("project");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects");
    assert!(Command::new("cp").arg("-r").arg(&from).arg(folder.0.join("all")).status().unwrap().success());
    std::fs::remove_file(folder.0.join("Cargo.toml")).unwrap();
    let all = folder.0.join("all");
    let before = files(&all);
    let check = |names: &[&str]| {
        let done = folder.holds().current_dir(all.join("one")).arg("check").args(names).output().unwrap();
        String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect::<Vec<_>>()
    };
    let names = ["src/lib.rs", "src/main.rs", "src/odd name.rs", "near/src/lib.rs", "../shared/common.rs", "made/src/lib.rs", "build.rs"];
    let together = check(&names);
    let mut count = 0;
    for one in &together {
        count += is_right(&serde_json::from_str(one).unwrap()).inspect(|is_right| assert!(is_right, "{one}")).is_some() as usize;
        assert!(!one.contains("\"error\"") || one.contains("\"verdict\""), "{one}");
        assert!(!one.contains("build.rs") || !one.contains("unsure"), "nobody means `Low::new` in there: {one}");
    }
    assert_eq!(count, 40, "{together:#?}");
    for name in names {
        let alone = check(&[name]);
        // Together they come from several projects, so each line names its own. The rest is the same
        let is_same = |one: &str, other: &str| {
            let (project, rest) = other.strip_prefix(r#"{"project": ""#).and_then(|one| one.split_once(r#"", "#)).unwrap();
            let file: serde_json::Value = serde_json::from_str(other).unwrap();
            rest == &one[1..] && Path::new(project).join(file["file"].as_str().unwrap()).is_file()
        };
        assert!(!alone.is_empty() && alone.iter().all(|one| together.iter().any(|other| is_same(one, other))), "{name}: {alone:#?}");
    }
    assert_eq!(files(&all), before);
}

/// The word for it stands neither in a file of Rust that belongs to the crate, nor in the macro itself.
#[test]
fn what_only_a_debug_build_does_counts() {
    let does = "{ debug_assert!({ println!(); true }); 1 }";
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let piece = [("src/lib.rs", "// holds: uses nothing\npub fn f() -> u8 { include!(\"body.txt\") }\n".to_string()), ("src/body.txt", does.into())];
    let written = [
        ("Cargo.toml", package("tried", "[dependencies]\nmade = { path = \"made\" }\n[workspace]\n")), ("src/lib.rs", "// holds: uses nothing\npub fn f() -> u8 { made::body!() }\n".into()),
        ("made/Cargo.toml", package("made", "[lib]\nproc-macro = true\n[dependencies]\nwords = { path = \"words\" }\n")), ("made/words/Cargo.toml", package("words", "")),
        ("made/src/lib.rs", "#[proc_macro]\npub fn body(_: proc_macro::TokenStream) -> proc_macro::TokenStream { words::BODY.parse().unwrap() }\n".into()),
        ("made/words/src/lib.rs", format!("pub const BODY: &str = {does:?};\n")),
    ];
    for (name, files) in [("piece", &piece[..]), ("written", &written)] {
        let folder = Folder::new(name);
        for (path, text) in files {
            let path = folder.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let (said, number) = folder.check("");
        assert!(number == 1 && said.len() == 1 && said[0].contains("\"needs\": [\"prints\"]") && said[0].contains("\"broken\""), "{name}: {said:?}");
    }
}

/// Some of what gets asked is only for nightly compilers. That may not unlock anything in the project: what doesn't compile for others doesn't compile here.
#[test]
fn nothing_gets_unlocked() {
    let folder = Folder::new("locked");
    let code = "pub struct Ring<T>(pub Vec<T>);
impl<T> std::ops::Index<usize> for Ring<T> { type Output = T; fn index(&self, at: usize /* holds: 1.. */) -> &T { &self.0[at] } }
pub fn w_first<T>(one: &Ring<T>) -> &T { &one[0] }
// holds: gives 3
pub fn r_three() -> u8 { 3 }
";
    let check = |head: &str| {
        folder.write(&format!("{head}\n{code}"));
        folder.check("")
    };
    let (all, number) = check("#![cfg_attr(docsrs, feature(doc_cfg))]");
    assert!(all.iter().all(|one| is_right(&serde_json::from_str(one).unwrap()) != Some(false)), "{all:#?}");
    assert_eq!(number, 2);
    let (all, number) = check("#![feature(core_intrinsics)]");
    assert!(number == 3 && all.iter().any(|one| one.contains("\"error\"")) && !all.iter().any(|one| one.contains("\"ok\"")), "{all:#?}");
}

/// A `rust-toolchain.toml` can ask for something that isn't there, and rustup would get it, whoever asks. The programs here stand in front of the real
/// ones, and notice if somebody may do that.
#[test]
fn nothing_gets_installed() {
    let folder = Folder::new("installs");
    let (tools, one) = (folder.0.join("tools"), folder.0.join("one"));
    std::fs::create_dir_all(&tools).unwrap();
    for name in ["cargo", "rustc"] {
        let script = format!("#!/bin/sh\n[ \"$RUSTUP_AUTO_INSTALL\" = 0 ] || echo \"{name} $*\" >> '{0}/installs'\nPATH=\"${{PATH#'{0}':}}\" exec {name} \"$@\"\n", tools.display());
        std::fs::write(tools.join(name), script).unwrap();
        std::fs::set_permissions(tools.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // Cargo gets asked where the workspace is, and what this package needs without its tests, and the compiler what's left out
    std::fs::create_dir_all(one.join("src")).unwrap();
    std::fs::write(folder.0.join("Cargo.toml"), "[workspace]\nmembers = []\nexclude = [\"one\"]\n").unwrap();
    std::fs::write(one.join("Cargo.toml"), "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dev-dependencies]\nnobody-has-this = \"1\"\n").unwrap();
    std::fs::write(one.join("src/lib.rs"), format!("{SOURCE}#[cfg(windows)]\npub fn elsewhere() {{}}\n")).unwrap();
    let path = std::env::join_paths(std::iter::once(tools.clone()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap()))).unwrap();
    for rustc in [None, Some(tools.join("rustc"))] {
        let mut command = folder.holds();
        command.arg("check").arg(one.join("src/lib.rs")).env("PATH", &path).env_remove("RUSTUP_AUTO_INSTALL").envs(rustc.iter().map(|one| ("RUSTC", one)));
        let done = command.output().unwrap();
        assert!(done.status.code() == Some(1) && String::from_utf8_lossy(&done.stdout).lines().count() == 5, "{rustc:?} {done:?}");
        assert_eq!(std::fs::read_to_string(tools.join("installs")).unwrap_or_default(), "", "{rustc:?}");
    }
    // Whoever needs something that isn't there gets to know what
    std::fs::create_dir(one.join(".cargo")).unwrap();
    std::fs::write(one.join(".cargo/config.toml"), "[build]\ntarget = \"s390x-unknown-linux-gnu\"\n").unwrap();
    let done = folder.holds().arg("check").arg(one.join("src/lib.rs")).output().unwrap();
    assert!(done.status.code() == Some(3) && String::from_utf8_lossy(&done.stdout).contains("rustup target add s390x-unknown-linux-gnu"), "{done:?}");
}

/// Whatever isn't right with a machine or a project, there's a sentence that helps.
#[test]
fn whoever_is_new_hears_what_is_missing() {
    let (folder, lone) = (Folder::new("new"), Folder::new("lone"));
    std::fs::remove_file(lone.0.join("Cargo.toml")).unwrap();
    let tools = folder.0.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let says = |of: &Folder, path: Option<&Path>, what: &str| {
        let done = of.holds().arg("check").arg(of.file()).envs(path.iter().map(|one| ("PATH", one))).output().unwrap();
        let text = String::from_utf8(done.stdout).unwrap();
        assert!(done.status.code() == Some(3) && text.lines().count() == 5 && text.contains(what), "{what}: {text}");
    };
    says(&folder, Some(&tools), r#"{"file": "Cargo.toml", "function": null, "error": "there's no `cargo` in the PATH: `holds` needs Rust 1.85"#);
    says(&lone, Some(&tools), r#"{"file": "lib.rs", "function": null, "error": "there's no `rustc` in the PATH: `holds` needs Rust 1.85"#);
    for name in ["cargo", "rustc"] {
        std::fs::write(tools.join(name), format!("#!/bin/sh\necho '{name} 1.84.1 (0123456 2025-01-27)'\n")).unwrap();
        std::fs::set_permissions(tools.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    says(&folder, Some(&tools), "`holds` needs Rust 1.85 or later, and this is cargo 1.84.1");
    says(&lone, Some(&tools), "`holds` needs Rust 1.85 or later, and this is rustc 1.84.1");
    // An error in one file is the reason for another one, too
    std::fs::write(folder.0.join("src/other.rs"), SOURCE).unwrap();
    folder.write("mod other;\npub fn one() -> u8 { \"\" }\n");
    let done = folder.holds().arg("check").arg(folder.0.join("src/other.rs")).output().unwrap();
    let text = String::from_utf8(done.stdout).unwrap();
    assert!(done.status.code() == Some(2) && text.lines().all(|one| one.contains(r#""open": "its crate doesn't compile in line 2 of `src/lib.rs`: mismatched types""#)), "{text}");
    folder.write(SOURCE);
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nnobody-has-this = \"1\"\n[workspace]\n").unwrap();
    says(&folder, None, "\"error\": \"`cargo fetch` has to run here first: ");
    says(&folder, None, "\"open\": \"nothing was compiled here: `cargo fetch` has to run here first\"");
}

/// While somebody writes, a bracket is often missing. And a folder that a build script names can have links in it that lead back into it.
#[test]
fn nothing_goes_round_for_ever() {
    let folder = Folder::new("round");
    let ends = || {
        let mut one = folder.holds().arg("check").arg(folder.file()).stdout(Stdio::null()).spawn().unwrap();
        let begun = Instant::now();
        while one.try_wait().unwrap().is_none() {
            if begun.elapsed() > Duration::from_secs(60) {
                Command::new("pkill").args(["-P", &one.id().to_string()]).status().unwrap();
                panic!("it's still busy");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        one.wait().unwrap().code()
    };
    folder.write(&format!("{SOURCE}type F = fn(u8 -> F;\npub fn many(a: F, b: F, c: F, d: F, e: F, f: F, g: F, h: F) -> F {{ a }}\n"));
    assert_eq!(ends(), Some(3));
    folder.write(SOURCE);
    std::fs::write(folder.0.join("build.rs"), "fn main() { println!(\"cargo:rerun-if-changed=data\"); }\n").unwrap();
    std::fs::create_dir(folder.0.join("data")).unwrap();
    let _ = ["a", "b"].map(|one| std::os::unix::fs::symlink(".", folder.0.join("data").join(one)).unwrap());
    assert_eq!(ends(), Some(1));
}

/// Code that calls a function with limits, but stands in no function of the list: nobody else would say anything about it.
#[test]
fn what_belongs_to_nobody_isnt_silent() {
    let folder = Folder::new("nobody");
    folder.write("pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }\npub static LATER: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| days(13));\n");
    let (all, number) = folder.check("");
    assert!(all.iter().any(|one| one.contains(r#""function": null"#) && one.contains(r#""line": 2, "what": "calls days", "verdict": "mistake""#)), "{all:?}");
    assert_eq!(number, 1);
}

/// A piece that `include!` brings into a function gets the line of that `include!`, and generic functions aren't silent about it.
#[test]
fn included_pieces_have_the_right_lines() {
    let folder = Folder::new("included-lines");
    std::fs::write(folder.0.join("src/bad.txt"), "days(13)\n").unwrap();
    std::fs::write(folder.0.join("src/good.rs"), "days(5)\n").unwrap();
    folder.write(
        "pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn pad1() {}
pub fn pad2() {}
pub fn bad_caller() -> u8 {
    include!(\"bad.txt\")
}
pub fn good_caller() -> u8 {
    include!(\"good.rs\")
}
pub fn generic_txt<T>() -> u8 {
    include!(\"bad.txt\")
}
pub fn generic_rs<T>() -> u8 {
    include!(\"good.rs\")
}
pub static BAD_VAL: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| include!(\"bad.txt\"));
",
    );
    let done = folder.holds().current_dir(&folder.0).args(["check", "src/lib.rs", "src/good.rs"]).output().unwrap();
    let all: Vec<String> = String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect();
    assert!(line(&all, "bad_caller").contains(r#""line": 5, "what": "calls days", "verdict": "mistake""#), "{all:#?}");
    assert!(line(&all, "good_caller").contains(r#""line": 8, "what": "calls days", "verdict": "ok""#), "{all:#?}");
    assert!(line(&all, "generic_txt").contains(r#""line": 11, "what": "calls days", "verdict": "unsure""#), "{all:#?}");
    assert!(line(&all, "generic_rs").contains(r#""line": 14, "what": "calls days", "verdict": "unsure""#), "{all:#?}");
    assert!(all.iter().any(|one| one.contains(r#""name": "BAD_VAL""#) && one.contains(r#""line": 16, "what": "calls days", "verdict": "mistake""#)), "{all:#?}");
    assert!(!all.iter().any(|one| one.contains("good.rs") && one.contains("error")), "{all:#?}");
}

/// Proofs that lean on Rust's own library are kept between two calls (`StdBodies::mark`).
#[test]
fn proofs_are_kept_between_calls() {
    let folder = Folder::new("kept-proofs");
    let kept = folder.0.join("kept");
    let body = "pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }\npub fn len() -> usize { let mut s = String::from(\"ab\"); s.push('c'); days(s.len()) }\n";
    folder.write(body);
    let check = || {
        let done = folder.holds().env("HOLDS_CACHE", &kept).arg("check").arg(folder.file()).output().unwrap();
        assert_eq!(done.status.code(), Some(0), "{}", String::from_utf8_lossy(&done.stdout));
        let file = std::fs::read_dir(&kept).unwrap().map(|one| one.unwrap().path()).find(|one| one.file_name().is_some_and(|n| n.to_string_lossy().starts_with("proofs-")));
        file.map(|one| std::fs::read_to_string(one).unwrap().lines().count()).unwrap_or(0)
    };
    let first = check();
    assert!(first > 0, "no proofs were saved in {kept:?}");
    // A second call after a comment-only edit reuses the saved proof and writes nothing new
    folder.write(&format!("{body}// unchanged\n"));
    let second = check();
    assert_eq!(second, first, "expected saved proofs to be reused (first={first}, second={second})");
}

/// On Rust 1.85 and 1.86, `String::from` only mentions `__rust_no_alloc_shim_is_unstable` inside the library's own body.
#[test]
fn alloc_shim_works_on_older_rust() {
    let folder = Folder::new("alloc-shim");
    folder.write("pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }\npub fn len() -> usize { let mut s = String::from(\"ab\"); s.push('c'); days(s.len()) }\n");
    for version in ["1.85.0", "1.86.0"] {
        if !Command::new("rustc").args(["-V"]).env("RUSTUP_TOOLCHAIN", version).env("RUSTUP_AUTO_INSTALL", "0").output().is_ok_and(|o| o.status.success()) {
            let _ = writeln!(std::io::stderr(), "\nalloc_shim: SKIPPED, not installed: Rust {version}");
            continue;
        }
        let done = folder.holds().env("RUSTUP_TOOLCHAIN", version).env("RUSTUP_AUTO_INSTALL", "0").arg("check").arg(folder.file()).output().unwrap();
        let all: Vec<String> = String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect();
        assert!(done.status.code() == Some(0) && line(&all, "len").contains("\"verdict\": \"ok\""), "{version}: {all:#?}");
    }
}

/// `panic = "abort"` in release drops unwinding pads there, so needs on unwind still have to come from a debug build unless dev aborts too.
#[test]
fn panic_abort_still_checks_debug_unwinds() {
    let folder = Folder::new("panic-abort");
    let manifest = |dev_abort: bool| {
        format!("[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[profile.release]\npanic = \"abort\"\n{}[workspace]\n", if dev_abort { "[profile.dev]\npanic = \"abort\"\n" } else { "" })
    };
    folder.write("struct Guard;\nimpl Drop for Guard { fn drop(&mut self) { println!(); } }\n// holds: uses nothing\npub fn only_on_unwind(x: u8) -> u8 { let g = Guard; let r = 10 / x; std::mem::forget(g); r }\n");
    std::fs::write(folder.0.join("Cargo.toml"), manifest(false)).unwrap();
    let (all, number) = folder.check("");
    assert!(number == 1 && line(&all, "only_on_unwind").contains("\"needs\": [\"prints\"]") && line(&all, "only_on_unwind").contains("\"broken\""), "{all:#?}");
    std::fs::write(folder.0.join("Cargo.toml"), manifest(true)).unwrap();
    let (all, number) = folder.check("");
    assert!(number == 0 && line(&all, "only_on_unwind").contains("\"needs\": []") && line(&all, "only_on_unwind").contains("\"kept\""), "{all:#?}");
    // In a `Drop` that runs during unwind, `!std::thread::panicking()` is never true, so it must not be called `broken`
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n").unwrap();
    folder.write("struct G;\nimpl Drop for G { fn drop(&mut self) { if !std::thread::panicking() { println!(); } } }\n// holds: uses nothing\npub fn always_unwinds() { let _g = G; panic!(); }\n");
    let (all, _) = folder.check("");
    assert!(!line(&all, "always_unwinds").contains("\"broken\""), "{all:#?}");
}

/// `memchr`'s dispatch table is steady when used as a dependency, and still open in the crate itself.
#[test]
fn memchr_dispatch_is_steady_only_as_dependency() {
    let folder = Folder::new("memchr-dispatch");
    let body = "use std::sync::atomic::{AtomicPtr, Ordering};\nfn real(x: u8) -> u8 { x }\nstatic FN: AtomicPtr<()> = AtomicPtr::new(real as *mut ());\npub fn run(x: u8) -> u8 { let f: fn(u8) -> u8 = unsafe { std::mem::transmute(FN.load(Ordering::Relaxed)) }; f(x) }\n";
    // Fetched dependency whose path contains `memchr` and ends in `/src/arch/x86_64/memchr.rs`
    std::fs::create_dir_all(folder.0.join("memchr-dep/src/arch/x86_64")).unwrap();
    std::fs::write(folder.0.join("memchr-dep/.cargo-checksum.json"), "{}").unwrap();
    std::fs::write(folder.0.join("memchr-dep/Cargo.toml"), "[package]\nname = \"memchr_dep\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").unwrap();
    std::fs::write(folder.0.join("memchr-dep/src/lib.rs"), "pub mod arch { pub mod x86_64 { pub mod memchr; } }\n").unwrap();
    std::fs::write(folder.0.join("memchr-dep/src/arch/x86_64/memchr.rs"), body).unwrap();
    // Same code inside the root package itself (must stay open!)
    std::fs::create_dir_all(folder.0.join("src/arch/x86_64")).unwrap();
    std::fs::write(folder.0.join("src/arch/x86_64/memchr.rs"), body).unwrap();
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nmemchr_dep = { path = \"memchr-dep\" }\n[workspace]\n").unwrap();
    folder.write("mod arch { pub mod x86_64 { pub mod memchr; } }\n// holds: uses nothing\npub fn via_dep(x: u8) -> u8 { memchr_dep::arch::x86_64::memchr::run(x) }\n// holds: uses nothing\npub fn via_own(x: u8) -> u8 { arch::x86_64::memchr::run(x) }\n");
    let (all, _) = folder.check("");
    assert!(line(&all, "via_dep").contains("\"open\": null") && line(&all, "via_dep").contains("\"kept\""), "{all:#?}");
    assert!(line(&all, "via_own").contains("\"promise\": \"open\""), "{all:#?}");
}

/// Binary crates have no callers outside of themselves, so instantiated non-`const` generic functions and trait defaults can close
/// unless they carry a closure or a type-dispatched call to a limited function; uncalled, `const`, and library ones stay open, and
/// `#[cfg(..)]` / `#[test]` reasons win over `is generic`.
#[test]
fn binary_generics_and_cfg_reasons() {
    let folder = Folder::new("bin-generics");
    std::fs::remove_file(folder.0.join("src/lib.rs")).unwrap();
    let main = folder.0.join("src/main.rs");
    std::fs::write(
        &main,
        "use std::path::Path;
pub const fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub struct M(u8);
impl From<u8> for M { fn from(m: u8 /* holds: 1..=12 */) -> M { M(m) } }
trait Store {
    fn get(&self) -> u8;
    // holds: uses nothing
    fn twice(&self) -> u8 { self.get().saturating_mul(2) }
}
struct Mem(u8);
impl Store for Mem { fn get(&self) -> u8 { self.0 } }
struct Disk;
impl Store for Disk { fn get(&self) -> u8 { std::fs::read(\"a\").map_or(0, |v| v.len() as u8) } }
// holds: uses files
fn load<P: AsRef<Path>>(p: P) -> bool { std::fs::read(p).is_ok() }
// holds: uses nothing
fn uncalled<P: AsRef<Path>>(p: P) -> bool { std::fs::read(p).is_ok() }
const fn c_pick<const N: u8>() -> u8 { days(N) }
const BAD_CONST: u8 = c_pick::<13>();
fn via_into<T: Into<M>>(x: T) -> u8 { x.into().0 }
fn keep<F: Fn(u8) -> u8 + 'static>(f: F) -> Box<dyn Fn(u8) -> u8> { f(3); Box::new(f) }
#[cfg(test)] fn test_generic<T>(x: T) -> T { x }
#[cfg(windows)] fn win_generic<T>(x: T) -> T { x }
fn call_via_into() -> u8 { via_into::<u8>(13) }
fn call_keep() -> Box<dyn Fn(u8) -> u8> { keep(|x| days(x)) }
fn main() {
    let _ = load(\"a.txt\");
    let _ = (Mem(1).twice(), Disk.twice());
    let _ = c_pick::<1>() + BAD_CONST;
    let _ = call_via_into();
    let _ = call_keep();
}
",
    )
    .unwrap();
    let done = folder.holds().arg("check").arg(&main).output().unwrap();
    let all: Vec<String> = String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect();
    assert!(line(&all, "load").contains("\"open\": null") && line(&all, "load").contains("\"kept\""), "{all:#?}");
    assert!(line(&all, "Mem::twice").contains("\"open\": null") && line(&all, "Mem::twice").contains("\"kept\""), "{all:#?}");
    assert!(line(&all, "Disk::twice").contains("\"open\": null") && line(&all, "Disk::twice").contains("\"broken\""), "{all:#?}");
    assert!(!all.iter().any(|one| one.contains("\"Store::twice\"")), "phantom open trait entry should be gone: {all:#?}");
    assert!(line(&all, "uncalled").contains("\"promise\": \"open\""), "{all:#?}");
    assert!(line(&all, "c_pick").contains("is generic"), "{all:#?}");
    assert!(line(&all, "call_via_into").contains("\"what\": \"calls from\", \"verdict\": \"mistake\""), "{all:#?}");
    assert!(line(&all, "call_keep").contains("\"what\": \"calls days\", \"verdict\": \"unsure\""), "{all:#?}");
    assert!(line(&all, "test_generic").contains("\"open\": \"only tests have it\""), "{all:#?}");
    assert!(line(&all, "win_generic").contains("leaves it out"), "{all:#?}");
    // In a library crate, instantiated generics and trait defaults stay open
    std::fs::remove_file(&main).unwrap();
    folder.write(
        "use std::path::Path;
pub trait Store { fn get(&self) -> u8; fn twice(&self) -> u8 { self.get() } }
pub struct Mem(pub u8);
impl Store for Mem { fn get(&self) -> u8 { self.0 } }
pub fn load<P: AsRef<Path>>(p: P) -> bool { std::fs::read(p).is_ok() }
pub fn use_both() -> (bool, u8) { (load(\"a.txt\"), Mem(1).twice()) }
#[cfg(test)] pub fn test_generic<T>(x: T) -> T { x }
",
    );
    let (all, _) = folder.check("");
    assert!(line(&all, "load").contains("is generic"), "{all:#?}");
    assert!(line(&all, "Store::twice").contains("belongs to a trait"), "{all:#?}");
    assert!(line(&all, "test_generic").contains("\"open\": \"only tests have it\""), "{all:#?}");
}

/// What gets put into a copy has to work there, wherever a file lies and however it's written. If it can't, nothing gets lost.
#[test]
fn a_copy_fits_every_project() {
    let text = "pub fn some(x: Option<u8> /* holds: None | Some(1..=5) */) -> u8 { x.unwrap_or(1) }
pub fn m_some() -> u8 { some(Some(6)) }
pub fn r_some() -> u8 { some(Some(5)) }
pub type Month = u8 /* holds: 1..=12 */;
pub const fn month(x: Month) -> u8 { x }
pub fn m_month() -> u8 { month(0) }
pub fn r_month() -> u8 { month(12) }
pub const M_CONST: u8 = month(13);
";
    let folder = Folder::new("copies");
    let right = |folder: &Folder, what: &str| {
        let done = folder.holds().arg("check").arg(&folder.0).output().unwrap();
        let all: Vec<serde_json::Value> = String::from_utf8(done.stdout).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect();
        assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 5], "{what}: {all:#?}");
    };
    folder.write(&format!("\u{feff}{text}"));
    right(&folder, "a mark in front");
    folder.write(&text.replace('\n', "\r\n"));
    right(&folder, "lines from Windows");
    // The way to this one leads through a folder in which nothing changes
    folder.write("#[path = \"../more/thing.rs\"] pub mod thing;\n");
    std::fs::create_dir(folder.0.join("more")).unwrap();
    std::fs::write(folder.0.join("more/thing.rs"), text).unwrap();
    right(&folder, "beside src");
    std::fs::remove_dir_all(folder.0.join("more")).unwrap();
    let cargo = folder.0.join("Cargo.toml");
    std::fs::write(&cargo, std::fs::read_to_string(&cargo).unwrap().replace("2021", "2015")).unwrap();
    folder.write(text);
    right(&folder, "the first edition");
    // Here nothing can be put in: rustc wants the whole path. Nobody may get left out, and nobody hears that it's fine
    folder.write("include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/whole.rs\"));\n");
    std::fs::write(folder.0.join("src/whole.rs"), text).unwrap();
    let all = String::from_utf8(folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout).unwrap();
    for (name, said) in [("m_some", "unsure"), ("r_some", "unsure"), ("m_month", "mistake"), ("r_month", "ok"), ("M_CONST", "unsure")] {
        assert!(all.lines().any(|one| one.contains(&format!("\"{name}\"")) && one.contains(&format!("\"verdict\": \"{said}\""))), "{name}: {all}");
    }
}

/// `mod shared;` in a library and in a program beside it, or twice in the same one: it's still the same text, and each place in there counts once.
#[test]
fn a_file_can_belong_to_several() {
    let folder = Folder::new("several-crates");
    folder.write("mod shared;\n#[path = \"shared.rs\"] pub mod again;\n");
    std::fs::write(folder.0.join("src/main.rs"), "mod shared;\nfn main() { shared::r_days(3); }\n").unwrap();
    let shared = "pub struct S(pub u8);
impl S { pub const fn days(x: u8 /* holds: 1..=12 */) -> u8 { x } }
pub fn m_days() -> u8 { S::days(13) }
pub fn r_days(x: u8) -> u8 { S::days(x % 12 + 1) }
pub fn m_two() -> [u8; 2] { [S::days(1), S::days(13)] }
pub fn r_two() -> [u8; 2] { [S::days(1), S::days(12)] }
pub const R_CONST: u8 = S::days(12);
";
    std::fs::write(folder.0.join("src/shared.rs"), shared).unwrap();
    let check = || String::from_utf8(folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect::<Vec<serde_json::Value>>();
    let all = check();
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 5], "{all:#?}");
    // Nobody names these, and MIR shows them, once for each crate
    folder.write("mod shared;\n");
    std::fs::write(folder.0.join("src/shared.rs"), "pub struct S;
impl std::ops::Add<u8> for S { type Output = u8; fn add(self, x: u8 /* holds: 1..=12 */) -> u8 { x } }
pub fn m_add() -> u8 { S + 13 }
pub fn r_days(x: u8) -> u8 { S + (x % 12 + 1) }
").unwrap();
    let all = check();
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 2], "{all:#?}");
}

/// An attribute can write everything anew that it stands at. Then the compiler has all of it in that line, and it's still the function in the text.
#[test]
fn an_attribute_writes_everything_anew() {
    let folder = Folder::new("anew");
    folder.write("use mac::*;
pub fn days(x: u8 /* holds: 1..=12 */) -> u8 { x }
#[anew]
pub fn few(x: u8 /* holds: 1..=5 */) -> u8 {
    days(x)
}
pub fn m_few() -> u8 { few(6) }
pub fn r_few() -> u8 { few(5) }
pub struct Shelf;
#[anew]
impl Shelf {
    pub fn m_here(&self) -> u8 { days(0) }
    // holds: uses nothing
    pub fn x_says(&self) { println!() }
    pub fn few(&self, x: u8 /* holds: 1..=5 */) -> u8 {
        days(x)
    }
}
pub fn m_shelf() -> u8 { Shelf.few(6) }
pub fn r_shelf() -> u8 { Shelf.few(5) }
#[anew]
pub mod inner {
    pub mod deep {
        pub fn few(x: u8 /* holds: 1..=5 */) -> u8 { x }
    }
}
pub fn m_deep() -> u8 { inner::deep::few(6) }
#[anew]
pub fn outside() -> u8 {
    fn small(x: u8 /* holds: 1..=5 */) -> u8 { x }
    fn m_in() -> u8 { small(6) }
    fn r_in() -> u8 { small(5) }
    m_in() + r_in()
}
");
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"anew\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nmac = { path = \"mac\" }\n").unwrap();
    std::fs::create_dir_all(folder.0.join("mac/src")).unwrap();
    std::fs::write(folder.0.join("mac/Cargo.toml"), "[package]\nname = \"mac\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lib]\nproc-macro = true\n").unwrap();
    std::fs::write(folder.0.join("mac/src/lib.rs"), "extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro_attribute]\npub fn anew(_: TokenStream, all: TokenStream) -> TokenStream { all.to_string().parse().unwrap() }\n").unwrap();
    let said = folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout;
    let all: Vec<serde_json::Value> = String::from_utf8(said).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect();
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 9], "{all:#?}");
}

fn package(name: &str, more: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}\n")
}

/// An attribute can put inputs in front of the others, or change their order, and nobody can read that anywhere.
#[test]
fn an_attribute_moves_the_inputs() {
    let main = "use changes::*;
#[front] pub fn w_same(x: u8 /* holds: 0..=4 */) -> u8 { x }
#[front]
// holds: gives 0..=4
pub fn r_front(x: u8 /* holds: 0..=4 */) -> u8 { x }
pub fn m_calls() -> u8 { r_front(0, 9) }
pub fn r_calls() -> u8 { r_front(9, 0) }
#[front]
// holds: gives 0..=4
pub fn w_front(x: u8 /* holds: 0..=4 */, y: u8) -> u8 { y }
#[turned]
// holds: gives 0..=4
pub fn w_turned(x: u8 /* holds: 0..=4 */, y: u8) -> u8 { y }
#[turned]
// holds: gives 0..=4
pub fn r_turned(x: u8 /* holds: 0..=4 */, y: u8) -> u8 { x }
pub fn m_calls_turned() -> u8 { r_turned(0, 9) }
pub fn r_calls_turned() -> u8 { r_turned(9, 0) }
#[other]
// holds: gives 0..=4
pub fn w_other(x: u8 /* holds: 0..=4 */) -> u8 { x }
#[kind]
// holds: gives 0..=4
pub fn o_kind(x: u8 /* holds: 0..=4 */) -> u8 { x }
pub fn uses() -> u8 { o_kind::<u8>(1) }
";
    let changes = "use proc_macro::*;
fn inputs(all: TokenStream, change: impl Fn(TokenStream) -> TokenStream) -> TokenStream {
    let mut is_done = false;
    all.into_iter().map(|one| match one {
        TokenTree::Group(one) if one.delimiter() == Delimiter::Parenthesis && !is_done => { is_done = true; Group::new(Delimiter::Parenthesis, change(one.stream())).into() }
        one => one,
    }).collect()
}
#[proc_macro_attribute] pub fn front(_: TokenStream, all: TokenStream) -> TokenStream { inputs(all, |one| \"_tag: u8,\".parse::<TokenStream>().unwrap().into_iter().chain(one).collect()) }
#[proc_macro_attribute] pub fn turned(_: TokenStream, all: TokenStream) -> TokenStream {
    inputs(all, |one| {
        let all: Vec<TokenTree> = one.into_iter().collect();
        let mut parts: Vec<Vec<TokenTree>> = all.split(|one| matches!(one, TokenTree::Punct(one) if one.as_char() == ',')).map(|one| one.to_vec()).collect();
        parts.reverse();
        parts.into_iter().flat_map(|one| one.into_iter().chain([Punct::new(',', Spacing::Alone).into()])).collect()
    })
}
/// `x` is what it gets then, and the old one is half of that.
#[proc_macro_attribute] pub fn other(_: TokenStream, all: TokenStream) -> TokenStream {
    let all = inputs(all, |_| \"x: u8\".parse().unwrap());
    all.into_iter().map(|one| match one {
        TokenTree::Group(one) if one.delimiter() == Delimiter::Brace => \"{ x.wrapping_mul(2) }\".parse::<TokenStream>().unwrap().into_iter().next().unwrap(),
        one => one,
    }).collect()
}
#[proc_macro_attribute] pub fn kind(_: TokenStream, all: TokenStream) -> TokenStream {
    let mut is_done = false;
    all.into_iter().flat_map(|one| match one {
        TokenTree::Group(ref of) if of.delimiter() == Delimiter::Parenthesis && !is_done => { is_done = true; \"<T: Copy>\".parse::<TokenStream>().unwrap().into_iter().chain([one]).collect::<Vec<_>>() }
        one => vec![one],
    }).collect()
}
";
    let toml = package("moves", "[workspace]\n[dependencies]\nchanges = { path = \"changes\" }");
    let all = Folder::of("moves", &[("Cargo.toml", &toml), ("src/lib.rs", main), ("changes/Cargo.toml", &package("changes", "[lib]\nproc-macro = true")), ("changes/src/lib.rs", changes)]);
    assert_eq!(all.iter().filter_map(is_right).filter(|is_right| *is_right).count(), 11, "{all:#?}");
}

/// An `async` one, a generic one with another name, one from an exported macro, and one behind a pointer: the crate that calls them has their bodies.
#[test]
fn what_is_inline_somewhere_else_is_called_in_many_ways() {
    let dep = "use std::{future::Future, task::{Context, Poll, Waker}};
pub fn block_on<F: Future>(all: F) -> F::Output {
    let mut all = std::pin::pin!(all);
    loop { if let Poll::Ready(one) = all.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return one; } }
}
#[inline(always)] pub async fn later(x: u8 /* holds: 1..=5 */) -> u8 { x }
pub trait Kind { fn tweak(x: u8) -> u8; }
pub struct Safe;
impl Kind for Safe { fn tweak(x: u8) -> u8 { x } }
pub fn kinds<T: Kind>(x: u8 /* holds: 0..=4 */) -> u8 { T::tweak(x) }
#[inline] pub fn few(x: u8 /* holds: 0..=4 */) -> u8 { x }
#[macro_export] macro_rules! call_few { ($e:expr) => { $crate::few($e) }; }
#[cfg_attr(not(feature = \"off\"), deprecated)] #[inline(always)] pub fn marked(x: u8 /* holds: 0..=5 */) -> u8 { x }
";
    let app = "pub use dep::kinds as other;
pub fn m_later(x: u8 /* holds: 1..=9 */) -> u8 { dep::block_on(dep::later(x)) }
pub fn r_later(x: u8 /* holds: 1..=4 */) -> u8 { dep::block_on(dep::later(x)) }
pub fn m_kinds(x: u8 /* holds: 0..=5 */) -> u8 { other::<dep::Safe>(x) }
pub fn r_kinds(x: u8 /* holds: 0..=4 */) -> u8 { other::<dep::Safe>(x) }
pub fn m_macro(x: u8 /* holds: 0..=5 */) -> u8 { dep::call_few!(x) }
pub fn r_macro(x: u8 /* holds: 0..=4 */) -> u8 { dep::call_few!(x) }
const CONST: fn(u8) -> u8 = |v| dep::few(v);
static STATIC: fn(u8) -> u8 = |v| dep::few(v);
pub fn m_const(x: u8 /* holds: 0..=5 */) -> u8 { CONST(x) }
pub fn r_const(x: u8 /* holds: 0..=4 */) -> u8 { CONST(x) }
pub fn m_static(x: u8 /* holds: 0..=5 */) -> u8 { STATIC(x) }
pub fn r_static(x: u8 /* holds: 0..=4 */) -> u8 { STATIC(x) }
";
    let all = Folder::of("inline-ways", &[("Cargo.toml", "[workspace]\nmembers = [\"dep\", \"app\"]\nresolver = \"2\"\n"), ("dep/Cargo.toml", &package("dep", "[features]\noff = []")), ("dep/src/lib.rs", dep),
        ("app/Cargo.toml", &package("app", "[dependencies]\ndep = { path = \"../dep\" }")), ("app/src/lib.rs", app)]);
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 10], "{all:#?}");
}

/// A macro that takes nothing but a plain function can't get a mark of ours. That's no reason to know less about the rest, or to take `mod` for a call of `r#mod`.
#[test]
fn one_function_without_a_mark() {
    let main = "pub mod other;
#[derive(Clone, Copy, PartialEq)] pub enum E { A, B }
macro_rules! only { (pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { pub fn $n($p: u8) -> u8 $b }; }
only! { pub fn few(x: u8 /* holds: 0..=4 */) -> u8 { x } }
only! { pub fn r#mod(x: u8 /* holds: 0..=4 */) -> u8 { x } }
// holds: gives E::A
pub fn r_kind(e: E /* holds: E::A */) -> E { e }
// holds: gives E::A
pub fn m_kind(e: E) -> E { e }
pub fn m_calls() -> E { r_kind(E::B) }
";
    let other = "pub use crate::few as third;
pub use crate::few;
pub fn m_third() -> u8 { third(7) }
pub fn r_third() -> u8 { third(1) }
pub fn m_few() -> u8 { few(7) }
pub fn m_mod() -> u8 { crate::r#mod(7) }
pub fn r_mod() -> u8 { crate::r#mod(1) }
";
    let all = Folder::of("no-mark", &[("Cargo.toml", &package("no_mark", "[workspace]")), ("src/lib.rs", main), ("src/other.rs", other)]);
    assert!(all.iter().filter_map(is_right).collect::<Vec<_>>() == [true; 8] && all.iter().all(|one| one["function"].is_string()), "{all:#?}");
}

/// Nothing in these files says `holds:`, but they call something that does.
#[test]
fn tests_and_examples_count_like_programs() {
    let library = "// holds: gives 1..=5
pub fn bounded(x: u8 /* holds: 0..=4 */) -> u8 { x + 1 }
#[macro_export] macro_rules! nine { () => { $crate::bounded(9) }; }
pub use bounded as other;
";
    let toml = package("called", "[workspace]\n[features]\nmore = []\n[[test]]\nname = \"odd\"\npath = \"odd/place.rs\"");
    let files = [
        ("src/lib.rs", library), ("tests/it.rs", "#[test]\nfn m_test() { called::bounded(99); }\n"), ("tests/deep/main.rs", "mod helper;\n#[test]\nfn n_deep() { helper::m_helps(); }\n"),
        ("tests/deep/helper.rs", "use called::other as third;\npub fn m_helps() { third(5); }\n"), ("examples/ex.rs", "fn m_example() { called::nine!(); }\nfn main() { m_example(); }\n"),
        ("examples/right.rs", "fn r_example() -> u8 { called::bounded(4) }\nfn main() { r_example(); }\n"), ("odd/place.rs", "#[test]\nfn m_odd() { called::bounded(7); }\n"),
        ("examples/has_nothing.rs", "fn main() { std::fs::remove_file(\"a\").unwrap(); }\n"), ("tests/no_part.rs.txt", "called::bounded(99)"), ("ui/broken.rs", "fn no( { called::bounded(9) }\n"),
    ];
    let with_toml = |toml: &str| -> Vec<(String, String)> { files.iter().chain([&("Cargo.toml", toml)]).map(|one| (one.0.to_string(), one.1.to_string())).collect() };
    let of = |name: &str, all: &[(String, String)]| Folder::of(name, &all.iter().map(|one| (&*one.0, &*one.1)).collect::<Vec<_>>());
    let all = of("called", &with_toml(&toml));
    assert_eq!(all.iter().filter_map(is_right).filter(|is_right| *is_right).count(), 5, "{all:#?}");
    assert!(all.iter().all(|one| one["file"] != "examples/has_nothing.rs" && one["file"] != "ui/broken.rs" && one["function"] != "main" || one["file"] == "examples/ex.rs" || one["file"] == "examples/right.rs"), "{all:#?}");
    // Built in another way, nobody knows whether the rest is still the same. And one that doesn't compile is no reason to say nothing about the rest
    let mut broken = with_toml(&toml);
    broken.push(("tests/broken.rs".into(), "fn no() { called::bounded(9); nothing(); }\n".into()));
    let other = with_toml(&format!("{toml}\n[dev-dependencies]\ncalled = {{ path = \".\", features = [\"more\"] }}"));
    for (name, files) in [("called-broken", broken), ("called-other", other)] {
        let all = of(name, &files);
        assert!(all.iter().any(|one| one["function"] == "bounded" && one["open"].is_null() && one["types"][0]["verdict"] == "ok"), "{all:#?}");
        let says = |file: &str| all.iter().any(|one| one["file"] == file && one["verdict"] == "unsure");
        assert!(["tests/it.rs", "tests/deep/helper.rs", "examples/ex.rs", "examples/right.rs", "odd/place.rs"].iter().all(|one| says(one)), "{all:#?}");
    }
}

/// The library's answers are the same with and without them, whatever a build script says and writes, and whatever kinds and packages only a test has.
#[test]
fn tests_and_examples_change_nothing_about_the_library() {
    let toml = package("same", "[dev-dependencies]\nstrange = { path = \"strange\" }\n[workspace]\nexclude = [\"strange\"]\n");
    let build = "fn main() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let text = format!(\"pub const NOW: u128 = {now};\\n// holds: gives 0..=4\\npub fn made(x: u8 /* holds: 0..=4 */) -> u8 {{ x }}\\n\");
    std::fs::write(std::path::Path::new(&std::env::var(\"OUT_DIR\").unwrap()).join(\"made.rs\"), text).unwrap();
    println!(\"cargo:rustc-cfg=small\\ncargo:rustc-check-cfg=cfg(small)\\ncargo:rustc-env=LIMIT=four\\ncargo:rerun-if-changed=build.rs\");
}
";
    let library = "include!(concat!(env!(\"OUT_DIR\"), \"/made.rs\"));
#[cfg(small)] pub fn sized(x: u8 /* holds: 0..=2 */) -> u8 { x }
#[cfg(not(small))] pub fn sized(x: u8 /* holds: 0..=200 */) -> u8 { x }
// holds: gives 4..=4
pub fn length() -> usize { env!(\"LIMIT\").len() }
pub fn m_library() -> u8 { made(50) + sized(3) }
pub trait Go { fn go(&self) -> u8; fn twice(&self, x: u8 /* holds: 1..=2 */) -> u8 { made(self.go()) * x } fn once(&self, x: u8 /* holds: 1..=2 */) -> u8 { self.go() + x } }
pub struct Own;
impl Go for Own { fn go(&self) -> u8 { 1 } }
// holds: uses nothing
pub fn any<T: Go>(one: T, x: u8 /* holds: 1..=2 */) -> u8 { one.go() + x }
// holds: gives 0..=4
pub fn through<T: Go>(one: T) -> u8 { made(one.go()) }
pub fn library() -> u8 { any(Own, 1) + through(Own) + Own.twice(1) + Own.once(1) }
// holds: gives 1..=100
pub fn size(text: &str) -> u32 { if let Ok(n) = text.trim().parse::<u32>() { if (1..=100).contains(&n) { return n; } } 20 }
// holds: gives 1..=100
pub fn page(text: &str) -> u32 { size(text) }
// holds: uses nothing
pub fn steps(mut n: u32) -> u32 { let mut all = 0; while n > 1 { n = if n % 2 == 0 { n / 2 } else { n.wrapping_mul(3) + 1 }; all += 1; } all }
";
    let test = "use same::*;
struct Mine;
impl Go for Mine { fn go(&self) -> u8 { println!(); strange::raw(&77) } }
#[test] fn m_test() { made(9); }
#[test] fn r_test() { made(4); }
#[test] fn m_kind() { any(Mine, 3); }
#[test] fn m_trait() { Mine.once(3); }
#[test] fn w_trait() { Mine.once(2); }
struct Plain;
impl Go for Plain { fn go(&self) -> u8 { 2 } }
#[test] fn r_plain() { Plain.once(2); }
#[test] fn m_plain() { any(Plain, 3); }
#[test] fn w_twice() { Mine.twice(3); }
#[test] fn w_through() { through(Mine); }
#[test] fn w_raw() { made(strange::raw(&3)); }
#[test] fn w_macro() { made(strange::first!([3u8, 4])); }
#[test] fn w_other() { made(strange::other!([3u8, 4])); }
#[test] fn r_safe() { made(3); }
";
    let folder = Folder::new("same");
    let write = |file: &str, text: &str| {
        std::fs::create_dir_all(folder.0.join(file).parent().unwrap()).unwrap();
        std::fs::write(folder.0.join(file), text).unwrap();
    };
    let (raw, small) = ("pub fn raw(one: &u8) -> u8 { unsafe { *(one as *const u8) } }\n#[macro_export] macro_rules! other { ($all:expr) => { $crate::first!($all) }; }\n#[macro_export] macro_rules! first { ($all:expr) => { unsafe { *$all.get_unchecked(0) } }; }\n", package("strange", ""));
    [("Cargo.toml", &*toml), ("build.rs", build), ("src/lib.rs", library), ("strange/Cargo.toml", &small), ("strange/src/lib.rs", raw)].iter().for_each(|one| write(one.0, one.1));
    let is_theirs = |one: &serde_json::Value| one["file"].as_str().is_some_and(|one| one.starts_with("tests/") || one.starts_with("examples/"));
    let look = |cache: &str| {
        let said = folder.holds().arg("check").arg(&folder.0).env("HOLDS_CACHE", folder.0.join(cache)).output().unwrap().stdout;
        // What a script writes lies in the cache
        let said = String::from_utf8(said).unwrap().replace(&folder.0.join(cache).canonicalize().unwrap().display().to_string(), "");
        let own = |one: &serde_json::Value| one["file"].as_str().unwrap().rsplit("/out/").next().unwrap().to_string();
        let all = said.lines().map(|one| serde_json::from_str::<serde_json::Value>(one).unwrap());
        let (theirs, mut library): (Vec<_>, Vec<_>) = all.partition(is_theirs);
        library.iter_mut().for_each(|one| one["file"] = own(one).into());
        library.sort_by_key(|one| one.to_string());
        (library, theirs)
    };
    let (before, _) = look(".one");
    let verdict = |name: &str, at: usize| before.iter().find(|one| one["function"] == name).unwrap()["types"][at]["verdict"].clone();
    assert!(verdict("m_library", 0) == "mistake" && verdict("m_library", 1) == "mistake" && verdict("made", 0) == "ok" && verdict("length", 0) == "ok" && verdict("size", 0) == "ok", "{before:#?}");
    let mut served = Served::new(&folder, "");
    served.answers();
    write("tests/it.rs", test);
    write("examples/ex.rs", "fn main() { same::made(9); }\n");
    let new: Vec<serde_json::Value> = served.changed(&folder.0.join("tests/it.rs")).iter().map(|one| serde_json::from_str(one).unwrap()).collect();
    assert!(new.iter().all(is_theirs), "{new:#?}");
    served.end();
    // What's kept from before, nothing that's kept, and what's kept from there
    for cache in [".one", ".two", ".two"] {
        let (after, theirs) = look(cache);
        assert_eq!(before, after);
        let right: Vec<bool> = theirs.iter().filter_map(is_right).collect();
        assert!(!right.contains(&false) && right.len() >= 9, "{theirs:#?}");
        let has_answer = |name: &str| theirs.iter().any(|one| one["function"] == name && one["types"].as_array().is_some_and(|all| !all.is_empty()));
        assert!(theirs.iter().all(|one| one["function"].is_string()), "{theirs:#?}");
        assert!(["w_twice", "w_through", "w_raw", "w_macro", "w_other", "main"].iter().all(|one| has_answer(one)), "{theirs:#?}");
    }
    std::fs::remove_file(folder.0.join("tests/it.rs")).unwrap();
    std::fs::remove_file(folder.0.join("examples/ex.rs")).unwrap();
    assert_eq!(before, look(".two").0);
}

/// What's in a library as well as in a program can get kinds that nobody here knows. So can what tests reach through another name or a macro.
#[test]
fn a_program_doesnt_know_every_kind() {
    let shared = "pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub fn w_shared<T>(_: &T) -> usize { days(core::mem::size_of::<T>()) }
";
    let all = Folder::of("shared-kinds", &[("src/shared.rs", shared), ("src/lib.rs", "pub mod shared;\n"), ("src/main.rs", "mod shared; fn main() { shared::w_shared(&0u8); }\n")]);
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true], "{all:#?}");
    let main = "use std::mem::size_of;
pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub fn w_alias<T>(_: &T) -> usize { days(size_of::<T>()) }
use crate::w_alias as other;
pub fn w_macro<T>(_: &T) -> usize { days(size_of::<T>()) }
macro_rules! call { () => { w_macro(&[0u8; 20]) }; }
pub struct Boxed<T>(T);
use Boxed as B;
impl<T> std::ops::Add<u8> for Boxed<T> { type Output = usize; fn add(self, _: u8) -> usize { days(size_of::<T>()) } }
trait Way { fn way(&self) {}
    fn all_ways(&self) { self.way(); } }
use Way as OtherWay;
impl Way for u8 {}
pub fn r_free<T>(_: &T) -> usize { days(size_of::<T>()) }
trait Later { async fn o_later(&self) { std::fs::read(\"x\").ok(); } }
impl Later for u8 {}
fn main() { let _ = (w_alias(&0u8), w_macro(&0u8), Boxed(1u8) + 1, 1u8.way(), r_free(&1u8), 1u8.o_later()); }
#[cfg(test)] mod tests { use super::*; struct Bad; impl OtherWay for Bad { fn way(&self) { println!(); } }
  #[test] fn all() { super::other(&[0u8; 20]); call!(); B([0u8; 20]) + 1; Bad.all_ways(); } }
";
    let all = Folder::of("other-names", &[("src/main.rs", main)]);
    let add = all.iter().find(|one| one["function"] == "Boxed::add").unwrap();
    assert!(add["open"].is_string() && !add.to_string().contains("\"ok\""), "{all:#?}");
    let ways = all.iter().find(|one| one["function"] == "Way::all_ways").unwrap();
    assert!(ways["open"].is_string(), "{all:#?}");
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 4], "{all:#?}");
}

/// Safe text can't make anything undefined, but it can call what does: in a piece of text, in somebody else's crate, or from a macro that writes it.
#[test]
fn whoever_uses_something_unsafe_isnt_safe() {
    let lib = |what: &str| format!("pub fn small(x: u8 /* holds: 1..=10 */) -> u8 {{ x }}
pub fn w_null(k: u8) -> u8 {{
    let x = 1u8;
    let p: *const u8 = if k == 0 {{ std::ptr::null() }} else {{ &x }};
    {what};
    small(1)
}}
");
    let cargo = |more: &str| package("tried", &format!("[dependencies]\n{more}\n[workspace]\n"));
    let macros = "extern crate proc_macro;
#[proc_macro] pub fn look(_: proc_macro::TokenStream) -> proc_macro::TokenStream { format!(\"{} {{ std::ptr::read(p) }}\", concat!(\"un\", \"safe\")).parse().unwrap() }
";
    let other = "#[allow(clippy::not_unsafe_ptr_arg_deref)] pub fn look(p: *const u8) -> u8 { unsafe { std::ptr::read(p) } }\n";
    let projects = [
        ("unsafe-piece", vec![("src/lib.rs", lib("include!(\"piece.inc\")")), ("src/piece.inc", "{ let _ = unsafe { std::ptr::read(p) }; }\n".into())]),
        ("unsafe-macro", vec![("src/lib.rs", lib("let _ = mac::look!()")), ("Cargo.toml", cargo("mac = { path = \"mac\" }")), ("mac/Cargo.toml", package("mac", "[lib]\nproc-macro = true")), ("mac/src/lib.rs", macros.into())]),
        ("unsafe-crate", vec![("src/lib.rs", lib("other::look(p)")), ("Cargo.toml", cargo("other = \"0.1.0\"")), ("vendor/other/Cargo.toml", package("other", "")), ("vendor/other/.cargo-checksum.json", "{\"files\":{}}".into()),
            ("vendor/other/src/lib.rs", other.into()), (".cargo/config.toml", "[source.crates-io]\nreplace-with = \"near\"\n[source.near]\ndirectory = \"vendor\"\n".into())]),
    ];
    for (name, files) in projects {
        let all = Folder::of(name, &files.iter().map(|one| (one.0, &*one.1)).collect::<Vec<_>>());
        assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true], "{all:#?}");
    }
}

/// The compiler says nothing if a function calls itself, and a generic one leaves some calls to whoever chooses its types. That's no reason to be silent.
#[test]
fn whatever_the_compiler_leaves_out_gets_an_answer() {
    let all = Folder::of("says-again", &[("src/lib.rs", include_str!("handed/again.rs"))]);
    for (at, line) in include_str!("handed/again.rs").lines().enumerate().filter(|one| one.1.contains("fn w_") || one.1.contains("self.runs(99) }")) {
        let is_said = |one: &serde_json::Value| one["types"].as_array().is_some_and(|all| all.iter().any(|one| one["line"] == at + 1));
        assert!(all.iter().any(is_said), "{line}: {all:#?}");
    }
    // With a feature that only some builds have, the compiler is asked in another way
    let all = Folder::of("features-twice", &[("src/lib.rs", &format!("#![cfg_attr(nightly_docs, feature(doc_cfg))]\n{}", include_str!("handed/twice.rs")))]);
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 6], "{all:#?}");
    let lib = "pub struct Wrap(pub u8);
impl std::ops::Add<u8> for Wrap { type Output = u8; fn add(self, r: u8 /* holds: 1..=12 */) -> u8 { self.0 / 2 + r } }
pub fn add<T: std::ops::Add<u8>>(x: T) -> T::Output { x + 99 }
";
    let files = [("src/lib.rs", "pub fn w_other<U>(w: near::Wrap, _: U) -> u8 { near::add(w) }"), ("near/src/lib.rs", lib), ("near/Cargo.toml", &package("near", "")), ("Cargo.toml", &package("tried", "[dependencies]\nnear = { path = \"near\" }\n[workspace]"))];
    let all = Folder::of("other-crate", &files);
    assert!(all.iter().any(|one| one["function"] == "w_other" && one["types"][0]["verdict"] == "unsure"), "{all:#?}");
}

/// A generic function that a macro writes, and that nobody uses, is in no compiled program. What it calls gets an answer where the macro is used.
#[test]
fn a_macro_writes_something_generic() {
    let near = "pub struct Sum<T>(pub T);
impl<T> std::ops::Add<u8> for Sum<T> { type Output = Sum<T>; fn add(self, by: u8 /* holds: 1..=12 */) -> Sum<T> { let _ = by; self } }
#[macro_export] macro_rules! far { ($n:ident) => { pub fn $n<T>(one: $crate::Sum<T>) -> $crate::Sum<T> { one + 0 } }; }
#[macro_export] macro_rules! two { () => { $crate::far!(w_two); }; }
";
    let lib = r#"pub struct Sum<T>(pub T);
impl<T> std::ops::Add<u8> for Sum<T> { type Output = Sum<T>; fn add(self, by: u8 /* holds: 1..=12 */) -> Sum<T> { let _ = by; self } }
pub struct Month(pub u8);
impl From<u8> for Month { fn from(m: u8 /* holds: 1..=12 */) -> Month { Month(m) } }
pub struct Lim(pub u8);
impl Drop for Lim {
    // holds: self.0 is 1..=12
    fn drop(&mut self) {}
}
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
macro_rules! adds { () => { pub fn w_adds<T>(one: Sum<T>) -> Sum<T> { one + 0 } }; }
adds!(); // w_
macro_rules! any { ($n:ident) => { pub fn $n<T: std::ops::Add<u8>>(one: T) -> T::Output { one + 0 } }; }
any!(w_any); // w_
macro_rules! into { () => { pub fn w_into<T: Into<Month>>(one: T) -> Month { one.into() } }; }
into!(); // w_
macro_rules! drops { () => { pub fn w_drops<T>(one: T) { drop(one) } }; }
drops!(); // w_
macro_rules! named { () => { pub fn w_named<T>(_: T) -> u8 { days(0) } }; }
named!(); // w_
macro_rules! inner { () => { pub fn w_inner<T>(one: Sum<T>) -> Sum<T> { one + 0 } }; }
macro_rules! outer { () => { inner!(); }; }
outer!(); // w_
macro_rules! method { ($t:ty) => { impl<T> Way<T> for $t { fn way(one: Sum<T>) -> Sum<T> { one + 0 } } }; }
pub trait Way<T> { fn way(one: Sum<T>) -> Sum<T>; }
method!(u8); // w_
macro_rules! plain { ($n:ident, $v:expr) => { pub fn $n(one: Sum<u8>) -> Sum<u8> { let _ = String::new(); one + $v } }; }
plain!(r_plain, 3);
plain!(m_plain, 13);
macro_rules! converts { () => { pub fn r_converts() -> Month { 3u8.into() } }; }
converts!(); // r_
macro_rules! nothing { () => { pub fn w_list<T>(x: Vec<T>) -> usize { x.len() } } }
nothing!(); // w_
macro_rules! nothing_there { () => { pub fn quiet(x: &[Month]) -> usize { x.len() } } }
nothing_there!();
macro_rules! lists { () => { pub fn r_list(x: Vec<String>) -> Option<Month> { let _ = x.into_iter().map(|x| x.len()).collect::<Vec<_>>(); Some(3u8.into()) } }; }
lists!(); // r_
near::far!(w_far); // w_
near::two!(); // w_
pub mod below { near::far!(w_deep); } // w_
"#;
    let all = Folder::of("writes-generic", &[("src/lib.rs", lib), ("near/src/lib.rs", near), ("Cargo.toml", &package("tried", "[dependencies]\nnear = { path = \"near\" }\n[workspace]\n")), ("near/Cargo.toml", &package("near", ""))]);
    let here = || all.iter().filter(|one| one["file"] == "src/lib.rs");
    let loose = here().filter(|one| one["function"].is_null() && one["verdict"] == "unsure").map(|one| one["line"].as_u64().unwrap() as usize).collect::<std::collections::BTreeSet<_>>();
    let wanted = lib.lines().enumerate().filter(|one| one.1.ends_with("// w_")).map(|one| one.0 + 1).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(loose, wanted, "{all:#?}");
    let right = here().filter_map(is_right).collect::<Vec<_>>();
    assert_eq!(right, [true; 4], "{all:#?}");
    let quiet = here().find(|one| one["function"] == "quiet").unwrap();
    assert!(quiet["types"].is_null(), "{quiet}");
}

/// What's generic or `#[inline]` in a crate gets compiled in those that use it, and that's where the values are.
#[test]
fn another_crate_has_the_body() {
    let near = "#[inline(always)] pub fn always(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[inline] pub fn inline(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn plain(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn generic<T>(m: u8 /* holds: 1..=12 */, _: T) -> u8 { m }
pub struct Of<T>(pub T);
impl<T: Copy> Of<T> { pub fn method(&self, m: u8 /* holds: 1..=12 */) -> T { inline(m % 12 + 1); self.0 } }
// holds: gives 1..=12
#[inline] pub fn gives(x: u8) -> u8 { x % 12 + 1 }
pub fn m_size<T>(_: &T) -> u8 { plain(size_of::<T>() as u8) }
pub async fn later<T>(m: u8 /* holds: 1..=12 */, _: T) -> u8 { m }
#[macro_export] macro_rules! call { ($x:expr) => { $crate::inline($x) }; }
pub trait Named { fn named(&self, m: u8 /* holds: 1..=12 */) -> u8 { (|| m)() } }
";
    let middle = "pub use near::inline as other; #[inline] pub fn r_through(x: u8) -> u8 { near::inline(near::gives(x)) }
pub fn r_middle<T: Copy>(x: T) -> T { near::Of(x).method(3) }
";
    let lib = "pub fn r_always() -> u8 { near::always(5) }
pub fn m_always() -> u8 { near::always(99) }
pub fn r_inline(x: u8) -> u8 { near::inline(x % 12 + 1) }
pub fn m_inline(x: u8) -> u8 { near::inline(x) }
pub fn r_generic() -> u8 { near::generic(5, 1u8) }
pub fn m_generic() -> u8 { near::generic(0, 1u8) }
pub fn r_method() -> u8 { near::Of(1).method(5) }
pub fn m_method() -> u8 { near::Of(1).method(50) }
pub fn r_gives(x: u8) -> u8 { near::always(near::gives(x)) }
pub fn r_macro() -> u8 { near::call!(7) }
pub fn m_macro() -> u8 { near::call!(77) }
pub fn r_other() -> u8 { middle::other(7) }
pub fn m_other() -> u8 { middle::other(77) }
pub fn sizes() -> u8 { near::m_size(&[0u8; 20]) + middle::r_through(200) + middle::r_middle(3) }
struct Own; impl near::Named for Own {}
pub fn r_named() -> u8 { near::Named::named(&Own, 3) }
pub fn m_named() -> u8 { near::Named::named(&Own, 33) }
pub fn w_later() { let _ = near::later(99, 1u8); }
";
    let near_by = |name: &str, all: &[&str]| package(name, &format!("[dependencies]\n{}{}", all.iter().map(|one| format!("{one} = {{ path = \"{}{one}\" }}\n", if name == "tried" { "" } else { "../" })).collect::<String>(), if name == "tried" { "[workspace]" } else { "" }));
    let all = Folder::of("bodies", &[("src/lib.rs", lib), ("near/src/lib.rs", near), ("middle/src/lib.rs", middle), ("Cargo.toml", &near_by("tried", &["near", "middle"])), ("near/Cargo.toml", &near_by("near", &[])), ("middle/Cargo.toml", &near_by("middle", &["near"]))]);
    let size = all.iter().find(|one| one["function"] == "m_size").unwrap();
    assert!(size.to_string().contains("mistake") && size["open"].is_string(), "{size}");
    let middle = all.iter().find(|one| one["function"] == "r_middle").unwrap();
    assert!(middle["types"][0]["verdict"] == "unsure", "{middle}");
    let right = all.iter().filter(|one| one["function"] != "r_middle").filter_map(is_right).collect::<Vec<_>>();
    assert_eq!(right, [true; 18], "{all:#?}");
}

/// What a trait has for all types may not fit for one that somebody else brings along, unless this is a program or nobody else can have the trait.
#[test]
fn a_trait_of_a_library_is_for_others() {
    let text = include_str!("handed/others.rs");
    let all = Folder::of("others", &[("src/lib.rs", text)]);
    let entries = |all: &[serde_json::Value], is_ours: bool| -> Vec<(String, String)> {
        let functions = all.iter().filter_map(|one| Some((one["function"].as_str()?.split_once("::")?, one["types"].to_string())));
        functions.filter(|one| (one.0.0 == "u8") == is_ours && one.0.1.contains('_')).map(|one| (one.0.1.into(), one.1)).collect()
    };
    let count = text.matches("fn w_").count() + text.matches("fn r_").count() + text.matches("fn m_").count();
    assert_eq!(entries(&all, false).len(), count, "{all:#?}");
    for (name, says) in entries(&all, false) {
        assert!(says == "null" && !name.starts_with("w_") || says.contains("unsure") && name.starts_with("w_"), "{name}: {says}");
    }
    for (name, says) in entries(&all, true) {
        assert_eq!(says.contains("\"ok\""), !name.starts_with("m_") && name != "w_generic", "{name}: {says}");
    }
    let values: Vec<_> = all.iter().filter(|one| one["line"] == 25 || one["line"] == 26).map(|one| (one["name"].as_str().unwrap(), one["verdict"].as_str().unwrap())).collect();
    assert_eq!(values, [("W_SIZE", "unsure"), ("R_FIXED", "ok")]);
    let all = Folder::of("own-traits", &[("src/main.rs", &format!("{text}\nfn main() {{ all() }}"))]);
    assert!(entries(&all, false).iter().all(|one| !one.1.contains("every type can have its own")) && entries(&all, true).len() == count, "{all:#?}");
}

/// A macro can add functions to a type of the library, if a type of ours has something to do with it.
#[test]
fn what_a_macro_adds_to_the_library_is_ours() {
    let lib = "pub struct Mine(pub u8);
macro_rules! make { () => {
    impl From<Mine> for Vec<u8> { fn from(_: Mine) -> Self { std::fs::read(\"x\").unwrap() } }
    impl PartialEq<Mine> for String { fn eq(&self, _: &Mine) -> bool { println!(); true } }
    #[derive(Clone, PartialEq, Debug, Default, Hash)] pub struct Other(pub Vec<u8>);
} }
make!();
";
    let all = Folder::of("added", &[("src/lib.rs", lib)]);
    let needs = all.iter().map(|one| format!("{} {}", one["function"], one["needs"])).collect::<Vec<_>>();
    assert_eq!(needs, ["\"String::eq\" [\"prints\"]", "\"Vec::from\" [\"files\"]"], "{all:#?}");
}

/// Somebody's own `derive` isn't the compiler's, whatever trait it's for. And a closure that an attribute has written is a part of the function around it.
#[test]
fn what_a_program_writes_belongs_somewhere() {
    let lib = "pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[derive(Clone, mac::MyDefault, Debug)]
pub struct S(pub u8);
#[mac::wrap_mod]
pub mod m {
    pub fn first(x: u8) -> u8 { if x >= 1 && x <= 12 { crate::days(x) } else { 1 } }
    pub fn second(x: u8) -> u8 { x.wrapping_add(1) }
    pub fn m_third(x: u8) -> u8 { crate::days(x) }
}
";
    let all = Folder::of("mac-writes", &[("src/lib.rs", lib), ("Cargo.toml", &package("tried", "[dependencies]\nmac = { path = \"mac\" }\n[workspace]")), ("mac/Cargo.toml", &package("mac", "[lib]\nproc-macro = true")), ("mac/src/lib.rs", include_str!("handed/writes/macros.rs"))]);
    let default = all.iter().find(|one| one["function"] == "S::default").unwrap();
    assert!(default["needs"] == serde_json::json!(["files"]) && default["types"][0]["verdict"] != "ok", "{all:#?}");
    assert!(!all.iter().any(|one| one["function"].is_null() || one["function"].as_str().unwrap().contains("clone")), "{all:#?}");
    let says = |name: &str| all.iter().find(|one| one["function"] == name).unwrap()["types"].to_string();
    assert!(says("second") == "null" && says("m_third").contains("mistake") && !says("first").contains("mistake"), "{all:#?}");
}

/// An attribute can write something generic, and nobody sees that in the text.
#[test]
fn an_attribute_writes_kinds() {
    let macros = "extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_attribute] pub fn more(_: TokenStream, one: TokenStream) -> TokenStream {
    let mut all: TokenStream = \"pub trait Has { fn has(&self); }
impl Has for u8 { fn has(&self) {} }
pub fn w_size<T>(_: &T) -> usize { days(std::mem::size_of::<T>()) }
pub fn o_has<T: Has>(x: &T) { x.has() }
pub struct Around<T>(pub T);
impl<T> Around<T> { pub const W_VALUE: fn(u8) -> usize = |_| days(std::mem::size_of::<T>()); }\".parse().unwrap();
    all.extend(one);
    all
}
";
    let lib = "pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
#[mac::more]
pub struct Here;
pub fn all() -> usize { o_has(&1u8); w_size(&1u8) + (Around::<u8>::W_VALUE)(1) }
";
    let all = Folder::of("kinds-of-attributes", &[("src/lib.rs", lib), ("Cargo.toml", &package("tried", "[dependencies]\nmac = { path = \"mac\" }\n[workspace]")), ("mac/Cargo.toml", &package("mac", "[lib]\nproc-macro = true")), ("mac/src/lib.rs", macros)]);
    assert_eq!(all.iter().filter_map(is_right).collect::<Vec<_>>(), [true; 2], "{all:#?}");
    assert!(!all.iter().any(|one| one["first"] == 2 && one.to_string().contains("\"ok\"")), "{all:#?}");
}

/// Tests can hand kinds of their own to what's generic in a program, and nobody compiles them here. So those aren't all known.
#[test]
fn kinds_that_only_tests_have() {
    let folder = Folder::new("kinds-of-tests");
    std::fs::remove_file(folder.file()).unwrap();
    let main = folder.0.join("src/main.rs");
    let text = "trait Out { fn out(&self);
    // holds: uses nothing
    fn thrice(&self) { self.out() } }
impl Out for u8 { fn out(&self) {} }
// holds: uses nothing
fn show<T: Out>(t: T) { inner(t) }
// holds: uses nothing
fn inner<T: Out>(t: T) { t.out() }
// holds: uses nothing
fn alone<T: Out>(t: T) { t.out() }
struct Has<T: Out>(T);
impl<T: Out> Drop for Has<T> {
    // holds: uses nothing
    fn drop(&mut self) { self.0.out() } }
struct Around<T: Out>(Has<T>);
fn main() { show(1u8); alone(1u8); 1u8.thrice(); drop(Around(Has(1u8))); }
#[cfg(test)] mod tests;
";
    let open = |all: &[String], name: &str| line(all, name).contains("\"promise\": \"open\"");
    let check = |tests: &str| {
        std::fs::write(&main, if tests.is_empty() { text.replace("mod tests;", "mod tests { use super::*; #[test] fn a() { show(1u16); } }") } else { text.to_string() }).unwrap();
        std::fs::write(folder.0.join("src/tests.rs"), tests).unwrap();
        let done = folder.holds().arg("check").arg(&main).output().unwrap();
        String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect::<Vec<_>>()
    };
    let all = check("");
    assert!(open(&all, "show") && open(&all, "inner") && !open(&all, "alone"), "{all:#?}");
    let kind = "use super::*; impl Out for u16 { fn out(&self) { println!(\"x\") } }";
    let all = check(&format!("{kind} #[test] fn a() {{ show(1u16); 1u16.thrice(); }}"));
    assert!(open(&all, "show") && open(&all, "inner") && open(&all, "Out::thrice") && !open(&all, "alone") && !open(&all, "Has::drop"), "{all:#?}");
    let all = check(&format!("{kind} #[test] fn a() {{ drop(Around(todo!())) }}"));
    assert!(!open(&all, "show") && open(&all, "Has::drop") && !open(&all, "alone"), "{all:#?}");
}

/// Async closures (`async |x| ..`), `#[export_name = ".."]` (including `unsafe(..)` / `cfg_attr(..)`),
/// and user-`#[deprecated]` type aliases with `holds:` lines are neither wrong `ok`, disconnected, nor silent.
#[test]
fn async_closures_export_name_and_deprecated_aliases() {
    let folder = Folder::new("hunt-repairs");
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[workspace]\n").unwrap();
    folder.write(
        "#[unsafe(export_name = \"c_days_sym\")]
pub extern \"C\" fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[cfg_attr(unix, unsafe(export_name = \"c_bad_sym\"))]
// holds: uses nothing
pub extern \"C\" fn bad_exported() { let _ = std::fs::read(\"a\"); }
pub fn call_days_bad() -> u8 { days(13) }
pub fn call_days_ok() -> u8 { days(5) }
pub fn async_cl_bad() -> impl std::ops::AsyncFn(u8) -> u8 { async |x: u8| days(x) }
pub fn async_cl_cap_bad(k: u8) -> impl std::ops::AsyncFn(u8) -> u8 { async move |x: u8| days(x.wrapping_add(k)) }
pub fn async_cl_ok() -> impl std::ops::AsyncFn(u8) -> u8 { async |x: u8| days(x % 12 + 1) }
// holds: uses nothing
pub fn async_cl_file_only() -> impl std::ops::AsyncFn() { async || { let _ = std::fs::read(\"a\"); } }
mod inner {
    #[deprecated(note = \"old\")]
    pub type OldMonth = u8; // holds: 1..=12
    pub fn takes(m: OldMonth) -> u8 { m }
}
pub use inner::OldMonth as Renamed;
pub fn dep_bad(x: u8) -> u8 { inner::takes(x) }
pub fn dep_ok(x: u8) -> u8 { inner::takes(x % 12 + 1) }
pub fn takes_renamed(m: Renamed) -> u8 { m }
pub fn renamed_bad(x: u8) -> u8 { takes_renamed(x) }
pub fn renamed_ok(x: u8) -> u8 { takes_renamed(x % 12 + 1) }
",
    );
    let (all, _) = folder.check("");
    assert!(line(&all, "bad_exported").contains("\"needs\": [\"files\"]") && line(&all, "bad_exported").contains("\"broken\""), "{all:#?}");
    assert!(!all.iter().any(|one| one.contains("\"c_days_sym\"") || one.contains("\"c_bad_sym\"")), "duplicate exported symbol entry: {all:#?}");
    assert!(line(&all, "call_days_bad").contains("\"verdict\": \"mistake\""), "{all:#?}");
    assert!(line(&all, "call_days_ok").contains("\"verdict\": \"ok\""), "{all:#?}");
    assert!(line(&all, "async_cl_bad").contains("\"verdict\": \"unsure\""), "{all:#?}");
    assert!(line(&all, "async_cl_cap_bad").contains("\"verdict\": \"unsure\""), "{all:#?}");
    // Rust 1.85.0 doesn't emit LLVM IR for unpolled `async |..|` bodies at all, so `census` makes `async_cl_ok` `unsure` there.
    let is_185 = Command::new("rustc").arg("-V").env("RUSTUP_AUTO_INSTALL", "0").output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).starts_with("rustc 1.85."));
    assert!(line(&all, "async_cl_ok").contains(if is_185 { "\"verdict\": \"unsure\"" } else { "\"verdict\": \"ok\"" }), "{all:#?}");
    assert!(line(&all, "async_cl_file_only").contains("\"kept\""), "{all:#?}");
    assert!(line(&all, "dep_bad").contains("\"verdict\": \"mistake\""), "{all:#?}");
    assert!(line(&all, "dep_ok").contains("\"verdict\": \"ok\""), "{all:#?}");
    assert!(line(&all, "renamed_bad").contains("\"verdict\": \"mistake\""), "{all:#?}");
    assert!(line(&all, "renamed_ok").contains("\"verdict\": \"ok\""), "{all:#?}");
}

/// A function that a macro writes stands where the macro is used, also in another file or crate. So whoever checks that file hears about it.
#[test]
fn what_a_macro_makes_stands_where_it_is_used() {
    let folder = Folder::new("made");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects/made");
    assert!(Command::new("cp").arg("-r").args([&from, &from.with_file_name("outer")]).arg(&folder.0).status().unwrap().success());
    std::fs::remove_file(folder.0.join("Cargo.toml")).unwrap();
    let mut count = 0;
    for name in ["src/lib.rs", "src/below.rs", "near/src/lib.rs"] {
        let text = std::fs::read_to_string(from.join(name)).unwrap();
        let done = folder.holds().current_dir(folder.0.join("made")).arg("check").arg(name).output().unwrap();
        for one in String::from_utf8(done.stdout).unwrap().lines() {
            let said: serde_json::Value = serde_json::from_str(one).unwrap();
            assert!(is_right(&said) != Some(false) && said["error"].is_null() == said["function"].is_string(), "{one}");
            if said["function"].is_null() {
                assert!(said["name"] == "M_LOCAL", "{one}");
                count += 1;
                continue;
            }
            let short = said["function"].as_str().unwrap().rsplit("::").next().unwrap().split(':').next().unwrap();
            let first = said["first"].as_u64().unwrap() as usize;
            assert!(text.lines().nth(first - 1).unwrap().contains(short), "{one}");
            assert!(said["types"].as_array().into_iter().flatten().all(|one| one["line"] == first), "{one}");
            // The same line of a macro for two types, and only one of them is right
            if let Some(owner) = said["function"].as_str().unwrap().strip_suffix("::u_has").or(said["function"].as_str().unwrap().strip_suffix("::u_tie")) {
                assert_eq!(said["types"][0]["verdict"], if ["B", "[u8; 3]"].contains(&owner) { "ok" } else { "mistake" }, "{one}");
            }
            count += short.contains('_') as usize;
        }
    }
    assert_eq!(count, 22);
}

/// Files that hang on something that this build leaves out: tests, other systems, features. They say why, and what they call gets an answer.
#[test]
fn files_that_get_left_out_say_so() {
    let folder = Folder::new("left-out");
    folder.write("pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }
#[cfg(test)] mod checks;
#[cfg(windows)] #[path = \"other name.rs\"] pub mod other;
#[cfg(unix)] pub mod own;
#[cfg(not(unix))] pub mod own;
");
    let write = |name: &str, text: &str| {
        let path = folder.0.join("src").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("checks.rs", "mod deep;\n#[test]\nfn calls() { crate::days(13); }\n#[test]\nfn quiet() {}\nfn helps(a: u8 /* holds: 1..=3 */) { crate::days(a); }\n#[test]\nfn asks() { helps(4); }\n");
    write("checks/deep.rs", "#[test]\nfn inside() { crate::days(14); }\n");
    write("other name.rs", "pub fn there(a: u8) -> u8 { crate::days(a) }\npub fn quiet() {}\n");
    write("own.rs", "// holds: gives 3\npub fn here() -> u8 { 3 }\n");
    let check = |names: &[&str]| {
        let done = folder.holds().current_dir(&folder.0).arg("check").args(names).output().unwrap();
        (String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect::<Vec<_>>(), done.status.code().unwrap())
    };
    for (name, functions, why) in [("src/checks.rs", vec!["calls", "quiet", "helps", "asks"], "only tests have it"), ("src/checks/deep.rs", vec!["inside"], "only tests have it"), ("src/other name.rs", vec!["there", "quiet"], "`#[cfg(windows)]` leaves it out")] {
        let (all, number) = check(&[name]);
        assert!(number == 2 && all.len() == functions.len(), "{all:#?}");
        for one in functions {
            let said = line(&all, one);
            assert!(said.contains(&format!("\"open\": \"{why}\"")) && (one == "quiet" || said.contains(&format!("\"verdict\": \"unsure\", \"why\": \"{why}\""))), "{said}");
        }
    }
    assert!(matches!(&check(&["src/own.rs"]), (all, 0) if line(all, "here").contains("\"ok\"")));
}

/// Whoever asks about a file hears about each function in it, whatever the build does with it. Since Rust 1.100, cargo puts everything into other folders.
#[test]
fn every_function_has_an_answer() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for version in [None, Some("1.101.0")] {
        let run = |program: &str, args: &[PathBuf]| Command::new(program).args(args).envs(version.map(|one| ("RUSTUP_TOOLCHAIN", one))).env("RUSTUP_AUTO_INSTALL", "0").env("HOLDS_CACHE", kept()).output().unwrap();
        if !run("rustc", &["-V".into()]).status.success() {
            let _ = writeln!(std::io::stderr(), "\nevery function: SKIPPED, not installed: Rust {}", version.unwrap_or_default());
            continue;
        }
        let done = run("python3", &[tests.join("count.py"), env!("CARGO_BIN_EXE_holds").into(), tests.join("projects/every"), tests.join("projects/one"), tests.join("projects/member")]);
        let said = String::from_utf8(done.stdout).unwrap();
        assert!(done.status.success() && !said.contains("an error"), "{version:?} {said}{}", String::from_utf8_lossy(&done.stderr));
    }
}

/// However somebody writes the way to a file, the answer is the same. And whoever asks about a file that belongs to nothing gets told so.
#[test]
fn a_named_file_always_has_an_answer() {
    let folder = Folder::new("named");
    let plain = folder.check("").0;
    let link = folder.0.with_extension("link");
    std::os::unix::fs::symlink(&folder.0, &link).unwrap();
    std::fs::write(folder.0.join("src/alone.rs"), "pub fn alone() {}\n").unwrap();
    std::fs::write(folder.0.join("src/empty.rs"), "").unwrap();
    std::os::unix::fs::symlink("alone.rs", folder.0.join("src/other.rs")).unwrap();
    let check = |from: &Path, name: &str| {
        let done = folder.holds().current_dir(from).args(["check", name]).output().unwrap();
        (String::from_utf8(done.stdout).unwrap().lines().map(String::from).collect::<Vec<_>>(), done.status.code().unwrap())
    };
    let same = [(&folder.0, "src/lib.rs"), (&folder.0, "./src/../src/lib.rs"), (&folder.0.join("src"), "../src/lib.rs"), (&link, "src/lib.rs")];
    let through_link = format!("{}/src/lib.rs", link.display());
    for (from, name) in same.into_iter().chain([(&folder.0, &*through_link)]) {
        assert_eq!(check(from, name).0, plain, "{name}");
    }
    for name in ["src/alone.rs", "src/empty.rs", "src/other.rs"] {
        let (said, number) = check(&folder.0, name);
        assert!(number == 3 && said.len() == 1 && said[0].contains(name) && said[0].contains("\"error\""), "{said:?}");
    }
    std::fs::remove_file(link).unwrap();
    // What's kept can also lie beside whoever asks
    let done = folder.holds().current_dir(folder.0.join("src")).env("HOLDS_CACHE", "kept").args(["check", "lib.rs"]).output().unwrap();
    assert_eq!(String::from_utf8(done.stdout).unwrap().lines().collect::<Vec<_>>(), plain);
    let done = folder.holds().current_dir(folder.0.join("src")).env("HOLDS_CACHE", "../src/../kept").args(["check", "lib.rs"]).output().unwrap();
    assert_eq!(String::from_utf8(done.stdout).unwrap().lines().collect::<Vec<_>>(), plain);
}

/// What was true before a change isn't said after it, neither by `serve` nor from what `check` has kept.
#[test]
fn every_change_counts() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let done = Command::new("python3").arg(tests.join("edits.py")).args(["watched", "scripts", "toolchain", "library in C", "locked", "panic abort", "included piece", "called"]).env("HOLDS", env!("CARGO_BIN_EXE_holds")).output().unwrap();
    // Everybody shall see that, also if the rest is fine, and then only `print!` and the like are swallowed
    String::from_utf8_lossy(&done.stdout).lines().filter(|one| one.contains("SKIPPED")).for_each(|one| _ = writeln!(std::io::stderr(), "\n{one}"));
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
}

struct Served {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
}

impl Served {
    fn new(folder: &Folder, breaks: &str) -> Self {
        let mut child = folder.holds().arg("serve").arg(&folder.0).env("HOLDS_BREAK", breaks).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        Served { to: child.stdin.take().unwrap(), from: BufReader::new(child.stdout.take().unwrap()), child }
    }

    /// Everything up to the next `done`.
    fn answers(&mut self) -> Vec<String> {
        let mut all = vec![];
        loop {
            let mut line = String::new();
            assert!(self.from.read_line(&mut line).unwrap() > 0, "it ended after {all:?}");
            if line.trim() == "{\"done\": true}" {
                return all;
            }
            all.push(line.trim().into());
        }
    }

    fn changed(&mut self, path: &Path) -> Vec<String> {
        writeln!(self.to, "{}", path.display()).unwrap();
        self.answers()
    }

    fn end(mut self) {
        drop(self.to);
        assert_eq!(self.child.wait().unwrap().code(), Some(0));
    }
}

/// What takes long comes last, wherever it stands in the file. And it's all there before it says that it's done.
#[test]
fn nobody_waits_for_a_slow_one() {
    let folder = Folder::new("waits");
    let rest = "pub fn quick(x: u8) -> u8 /* holds: ..=9 */ { x % 10 }\npub fn plain(x: u8) -> u8 { x / 2 }\n";
    folder.write(&(many() + rest));
    let mut served = Served::new(&folder, "");
    let has = |one: &str, name: &str| one.contains(&format!("\"function\": \"{name}\""));
    let all = served.answers();
    assert!(all.len() == 3 && has(&all[2], "many"), "{all:?}");
    folder.write(&format!("\n{}{}", many(), rest.replace("plain", "other")));
    let all = served.changed(&folder.file());
    assert!(all.len() == 4 && has(&all[3], "many") && has(&all[2], "plain") && all[2].contains("\"gone\": true"), "{all:?}");
    // Now it's known from before
    folder.write(&format!("\n{}{rest}", many()));
    let all = served.changed(&folder.file());
    assert!(all.len() == 2 && all.iter().any(|one| has(one, "plain")), "{all:?}");
    served.end();
}

/// Somebody who listens to `serve` and only knows what they've been told.
#[derive(Default)]
struct Listener(std::collections::BTreeMap<String, String>);

impl Listener {
    fn hear(&mut self, new: Vec<String>) {
        for one in new {
            let mut said: serde_json::Value = serde_json::from_str(&one).unwrap();
            let is_gone = said.as_object_mut().unwrap().remove("gone").is_some();
            let about = if said["function"].is_null() { said.to_string() } else { format!("{} {}", said["file"], said["function"]) };
            let old = if is_gone { self.0.remove(&about) } else { self.0.insert(about, one.clone()) };
            assert!(!is_gone || old.is_some(), "never said before: {one}");
        }
    }

    fn agrees_with(&self, folder: &Folder) {
        let (mut known, mut fresh): (Vec<&String>, Vec<String>) = (self.0.values().collect(), folder.check("").0);
        (known.sort(), fresh.sort());
        assert_eq!(known, fresh.iter().collect::<Vec<_>>(), "{}", std::fs::read_to_string(folder.file()).unwrap());
    }
}

/// After every change, all that was said so far has to be what a fresh check says, and nothing more.
#[test]
fn serving_ends_where_a_fresh_check_does() {
    let folder = Folder::new("serves");
    let mut served = Served::new(&folder, "");
    let mut listener = Listener::default();
    listener.hear(served.answers());
    assert_eq!(listener.0.len(), 4);
    let steps = [
        SOURCE.replace("% 12 + 1", "% 13"),
        SOURCE.replace("x / 2", "{ println!(); x }"),
        SOURCE.replace("28..=31", "28..=30"),
        SOURCE.replace("pub fn other", "pub fn other("),
        SOURCE.into(),
        format!("\n\n{SOURCE}"),
        SOURCE.replace("right", "renamed"),
        SOURCE.replace("28..=31", "28..="),
        format!("\n{}", SOURCE.replace("28..=31", "28..=")),
        // Three with one name: whoever listens has to be able to tell them apart
        format!("{SOURCE}pub mod a {{ pub fn right() {{}} }}\npub mod b {{ pub fn right() {{ println!() }} }}\n"),
        "pub fn alone() {}\n".into(),
        SOURCE.into(),
    ];
    for text in steps {
        folder.write(&text);
        let new = served.changed(&folder.file());
        assert!(!new.is_empty());
        listener.hear(new);
        listener.agrees_with(&folder);
    }
    // Nothing has changed
    assert_eq!(served.changed(&folder.file()), [""; 0]);
    served.end();
}

/// Others lean on this one, and they only lose what they leaned on.
#[test]
fn whoever_leans_on_a_broken_one_goes_on() {
    let folder = Folder::new("leans");
    folder.write("// holds: gives 1..=12
pub fn month(day: u32) -> u8 { (day / 31 % 12) as u8 + 1 }
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { 31 - month % 2 }
pub fn both(day: u32) -> u8 { days(month(day)) }
");
    for how in ["panic", "abort"] {
        let (all, _) = folder.check(&format!("month:{how}"));
        assert!(line(&all, "month").contains("broke down here"), "{all:?}");
        assert!(!line(&all, "both").contains("broke down here"), "{all:?}");
    }
}

#[test]
fn serving_goes_on_after_breaking_down() {
    for (how, why) in [("abort", "broke down here"), ("memory", "takes too much memory")] {
        let folder = Folder::new("goes-on");
        let mut served = Served::new(&folder, &format!("later:{how}"));
        let mut listener = Listener::default();
        listener.hear(served.answers());
        // The one that breaks down over this change is also the one that would have said what's gone
        folder.write(&format!("{}pub fn later(x: u8) -> u8 {{ days(x % 12 + 1) }}\n", SOURCE.replace("right", "renamed")));
        let new = served.changed(&folder.file());
        assert!(line(&new, "later").contains(why), "{new:?}");
        assert!(line(&new, "right").ends_with("\"gone\": true}"), "{new:?}");
        listener.hear(new);
        folder.write(SOURCE);
        listener.hear(served.changed(&folder.file()));
        listener.agrees_with(&folder);
        assert_eq!(served.changed(&folder.file()), [""; 0]);
        served.end();
    }
}

/// Without a file, it's everything below this folder: also tests, other projects, and what nobody builds. `cargo holds` says the same.
#[test]
fn a_whole_project() {
    let folder = Folder::new("all");
    let write = |file: &str, text: &str| {
        let file = folder.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let promise = "// holds: uses nothing\npub fn shout() { println!(\"!\") }\n";
    write("tests/loud.rs", promise);
    write("made/CACHEDIR.TAG", "");
    write("made/no.rs", promise);
    write(".hidden/no.rs", promise);
    let run = |command: &mut Command, args: &[&str], at: &str| {
        let done = command.args(args).current_dir(folder.0.join(at)).env("HOLDS_CACHE", kept()).env_remove("HOLDS_BREAK").output().unwrap();
        (String::from_utf8(done.stdout).unwrap(), done.status.code().unwrap())
    };
    let holds = |args: &[&str], at: &str| run(&mut folder.holds(), args, at);
    let (said, number) = holds(&["check", "--text"], "");
    // Cargo would write one, and nothing may change in the project. How to tell it differs from version to version
    assert!(!folder.0.join("Cargo.lock").exists());
    let all = "src/lib.rs\n  WRONG  line 2: wrong calls days: that doesn't fit, for example with x = 0\n\ntests/loud.rs\n  WRONG  line 2: shout breaks its promise: it prints\n\n";
    assert!(said.starts_with(all) && number == 1, "{said}{number}");
    assert_eq!(run(&mut Command::new(env!("CARGO_BIN_EXE_cargo-holds")), &["holds", "--text"], ""), (said.clone(), 1));
    assert_eq!(run(&mut Command::new(env!("CARGO_BIN_EXE_cargo-holds")), &["holds", "check", "--text", "."], ""), (said, 1));
    // Only what's below, and the lines of one project don't name it
    let (said, number) = holds(&["check"], "tests");
    assert!(!said.contains("\"project\"") && said.starts_with(r#"{"file": "tests/loud.rs", "function": "shout""#) && number == 1, "{said}{number}");
    write("none/a.txt", "holds: nothing that anybody here reads");
    let (said, number) = holds(&["check", "--text"], "none");
    assert!(said.contains("No `holds:` comments") && number == 0, "{said}{number}");
    write("src/lost.rs", promise);
    let (said, number) = holds(&["check", "--text"], "src");
    assert!(said.contains("src/lost.rs\n  WRONG  this file wasn't read") && said.contains("wrong calls days") && number == 3, "{said}{number}");
    std::fs::remove_file(folder.0.join("src/lost.rs")).unwrap();
    // Another project in there keeps its name
    write("apart/Cargo.toml", "[package]\nname = \"apart\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
    write("apart/src/lib.rs", promise);
    let (said, number) = holds(&["check", "--text"], "");
    assert!(said.contains("\napart/src/lib.rs\n  WRONG  line 2: shout") || said.starts_with("apart/src/lib.rs\n  WRONG  line 2: shout"), "{said}");
    assert!(said.contains("wrong calls days") && number == 1, "{said}{number}");
}
