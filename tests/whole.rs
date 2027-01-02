//! The whole program, from a file to the lines that it prints.

mod lost;

use lost::{Lost, version};
use std::collections::BTreeSet;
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

/// Everything in there, however deep.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().path()).collect();
    all.sort();
    all.into_iter().flat_map(|one| if one.is_dir() && !one.is_symlink() { files(&one) } else { vec![one] }).collect()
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
        // Each test needs a name of its own, or one would delete what the other one still has
        std::fs::create_dir(&folder).unwrap_or_else(|why| panic!("{}: {why}", folder.display()));
        std::fs::create_dir(folder.join("src")).unwrap();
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
        Folder::with(name, files).all()
    }

    fn with(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = Folder::new(name);
        std::fs::remove_file(folder.file()).unwrap();
        for (file, text) in files {
            std::fs::create_dir_all(folder.0.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.0.join(file), text).unwrap();
        }
        folder
    }

    fn all(&self) -> Vec<serde_json::Value> {
        let said = self.holds().arg("check").arg(&self.0).output().unwrap().stdout;
        String::from_utf8(said).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect()
    }

    fn holds(&self) -> Command {
        self.holds_by(&[])
    }

    /// `first`: what starts it, with its own words.
    fn holds_by(&self, first: &[&str]) -> Command {
        let all = [first, &[env!("CARGO_BIN_EXE_holds")]].concat();
        let mut command = Command::new(all[0]);
        command.args(&all[1..]);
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
    // And these aren't ours, whatever lies in there
    let book = kept.join("rust-book");
    std::fs::create_dir(&book).and_then(|_| std::os::unix::fs::symlink(&book, kept.join("rust-00112233445566aa"))).unwrap();
    std::fs::write(book.join("of"), "/nobody/has/this").unwrap();
    std::fs::remove_dir_all(&all[0].0).unwrap();
    [rests.join("of"), rests.join("ir"), rests.clone(), stays.join("of"), book.join("of"), book.clone()].iter().for_each(|one| make_old(one));
    check(&Folder::new("comes"));
    assert_eq!([&gone, &rests, &stays, &begun, &book].map(|one| one.is_dir()), [false, false, true, true, true]);
    // What's in there can have secrets in it: all variables, for the compiler
    assert_eq!(std::fs::metadata(&stays).unwrap().permissions().mode() & 0o77, 0);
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
        // What the search keeps has a folder of its own, which stays the same. What's in there only counts for the program that has written it
        std::fs::read_dir(&kept).unwrap().filter(|one| one.as_ref().unwrap().file_name().to_string_lossy().starts_with("rust-")).count()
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

/// A project that takes too much memory while it's read gets a plain message, and `serve` goes on after that. Nobody takes what the machine has left.
#[test]
fn reading_takes_no_more_than_allowed() {
    let folder = Folder::new("too-big");
    folder.write("// holds: gives 1..=1\npub fn one() -> u8 { 1 }\n");
    let done = folder.holds().arg("check").arg(folder.file()).env("HOLDS_BREAK", "reading:memory").env("HOLDS_MEMORY", "0.5").output().unwrap();
    let said = String::from_utf8(done.stdout).unwrap();
    assert!(said.lines().count() == 1 && said.contains("takes more than 0.5 GB of memory") && done.status.code() == Some(3), "{said}");
    let mut child = folder.holds().arg("serve").arg(&folder.0).env("HOLDS_BREAK", "reading:memory").env("HOLDS_MEMORY", "0.5").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut served = Served { to: child.stdin.take().unwrap(), from: BufReader::new(child.stdout.take().unwrap()), child };
    assert!(served.answers().concat().contains("takes more than 0.5 GB of memory"));
    // The same answer isn't said again
    assert_eq!(served.changed(&folder.file()), [""; 0]);
    served.end();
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
        "never" => said["promise"].is_string() && said["promise"] != "kept",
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
    self::version() == version
}

/// Does `tests/lost` have a line for this answer, which isn't what its name promises? `of`: the file or the project that it's in. Only whoever says that he doesn't know can have
/// one, and he has to name the same needs as before.
fn is_lost(lost: &Lost, of: &str, said: &serde_json::Value) -> bool {
    let Some(name) = said["function"].as_str().or(said["name"].as_str()) else { return false };
    let has = |verdict: &str| said["verdict"] == verdict || said["types"].as_array().is_some_and(|all| all.iter().any(|one| one["verdict"] == verdict));
    let only_needs = |all: &[&str]| said["open"].is_string() && said["needs"] == serde_json::json!(all);
    let (right, today) = match name.rsplit("::").next().and_then(|one| one.split_once('_')).map(|one| one.0.to_lowercase()).as_deref() {
        Some("y") if said["promise"] == "open" => ("kept", "open"),
        Some("k") if only_needs(&[]) => ("kept", "open"),
        Some("c") if only_needs(&["clock"]) => ("needs clock", "open"),
        Some("r") if has("unsure") && !has("mistake") => ("ok", "unsure"),
        Some("m") if has("unsure") && !has("mistake") => ("mistake", "unsure"),
        _ => return false,
    };
    lost.allows(&format!("{of}: {name}"), right, today)
}

/// Each of 200 rooms knows the next one, and a loop makes them all anew in each round. Whoever goes through all of them for each one takes 30 seconds, and then the
/// watchdog comes. So the answer is what counts here, and not the time. `src/lang/c/tests.rs` has the same in C, but not with so many.
#[test]
fn many_linked_rooms_are_quick() {
    let folder = Folder::new("linked");
    let each = |say: &dyn Fn(usize) -> String| (0..200).rev().map(say).collect::<String>();
    let code = [
        "pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month }\n".to_string(),
        "pub struct Node<'a> { pub next: Option<&'a Node<'a>>, pub val: &'a u8, pub run: fn(u8) -> u8 }\n".into(),
        "#[inline(never)] pub fn see(one: &Node) -> u8 { (one.run)(*one.val) }\n// holds: gives 1..=12\npub fn chain(n: u32) -> u8 {\n    let mut out = 3u8;\n    for _ in 0..n {\n".into(),
        each(&|at| format!("        let v{at} = 3u8;\n        let a{at} = Node {{ next: {}, val: &v{at}, run: days }};\n", if at < 199 { format!("Some(&a{})", at + 1) } else { "None".into() })),
        "        out = see(&a0);\n    }\n    out\n}\n".into(),
    ];
    folder.write(&code.concat());
    let (all, _) = folder.check("");
    let chain: serde_json::Value = all.iter().map(|one| serde_json::from_str(one).unwrap()).find(|one: &serde_json::Value| one["function"] == "chain").unwrap();
    let answers = chain["types"].as_array().unwrap();
    assert!(answers.len() > 200 && answers.iter().all(|one| one["verdict"] == "ok"), "{chain}");
}

/// Whoever names a function with limits answers for every call that comes of it, however it gets there. See the files for what their names mean.
#[test]
fn a_function_is_followed_wherever_it_goes() {
    // 1.85 leaves a closure out that nobody calls, and the body of an `async` function that nobody waits for
    let is_gone = |one: &str| ["doesn't show what happens with it", "hasn't made its body yet"].iter().any(|why| one.contains(why)) && (is_rust("1.85") || is_rust("1.86"))
        // Until 1.89, nobody says of a slice in a closure that it is one, so nobody knows that this number is its length
        || one.contains("\"y_slice\"") && ["1.85", "1.86", "1.87", "1.88", "1.89"].iter().any(|one| is_rust(one))
        // Since the core keeps apart what others may change, 1.85's way to call a `Box<dyn Fn>` is one step too far for it
        || ["\"c_boxed\"", "\"k_counts_kept\""].iter().any(|name| one.contains(name)) && one.contains("couldn't find out which one") && is_rust("1.85")
        // Until 1.88, a call in a chain of methods stands in the line where the chain begins
        || ["\"r_map\"", "\"r_option\"", "\"r_filtered\"", "\"r_method\""].iter().any(|name| one.contains(name)) && one.contains("doesn't show what happens with it") && (is_rust("1.87") || is_rust("1.88"))
        // Until 1.89, no constant may lead to a `static` with a lock in it (`made_new.rs`), so that crate doesn't compile there
        || (one.contains("it is undefined behavior to use this value") || one.contains("\"y_") && one.contains("its crate doesn't compile")) && ["1.85", "1.86", "1.87", "1.88", "1.89"].into_iter().any(is_rust);
    let lost = Lost::with("rust", "a_function_is_followed_wherever_it_goes", version());
    let mut wrong = vec![];
    // Each file, and how many answers in there have such a name. One that's missing would be silent
    for (name, count) in [("owned", 28), ("caught", 55), ("tables", 9), ("overflows", 14), ("capacities", 38), ("prints", 5), ("prints_hook", 5), ("tables_calm", 4), ("strangers", 22), ("cells", 22), ("boxed", 5), ("lines", 11), ("arcs", 27), ("own", 25), ("ways", 37), ("roundabout", 43), ("given_back", 13), ("inputs", 18), ("needs", 61), ("told", 31), ("globals", 21), ("unwritten", 22), ("names", 44), ("generic", 28), ("everyday", 29), ("left_out", 18), ("later", 56), ("inner", 9), ("hidden", 14), ("numbers", 29), ("bools", 31), ("rooms", 16), ("given_away", 23), ("parts", 12), ("stored", 31), ("beside", 4), ("always", 7), ("spread", 12), ("constants", 13), ("made", 6), ("wrapped", 24), ("dropped", 8), ("kinds", 12), ("twice", 6), ("lazy", 6), ("again", 21), ("renamed", 7), ("exported", 4), ("moved", 44), ("got_out", 11), ("made_new", 7), ("shared", 22), ("tails", 13), ("lost", 41), ("in_sight", 44), ("indices", 42), ("fails_small", 2), ("fails_field", 1), ("fails_later", 1), ("fails_fixed", 1), ("fails_handed", 1), ("fails_mixed", 1), ("fails_asked", 1), ("fails_into", 1), ("fails_dyn", 1), ("fails_kind", 1), ("fails_name", 1), ("fails_sign", 1), ("fails_local", 1), ("fails_input", 1), ("fails_not", 4)] {
        let folder = Folder::new(&format!("handed-{name}"));
        folder.write(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/handed/{name}.rs"))).unwrap());
        let (all, _) = folder.check("");
        let said = |one: &str| serde_json::from_str::<serde_json::Value>(one).unwrap();
        let right = all.iter().filter_map(|one| is_right(&said(one)).map(|is_right| (one, is_right)));
        let mut look = |one: &str, is_right: bool| {
            if !is_right && !is_gone(one) && !is_lost(&lost, name, &said(one)) {
                wrong.push(format!("{name}: {one}"));
            }
        };
        assert_eq!(right.inspect(|(one, is_right)| look(one, *is_right)).count(), count, "{name}: {all:#?}");
        let says = |what: &str| all.iter().any(|one| one.contains(what));
        assert!(!says("__holds") && !says("keep = ") && !says("{async_"), "a name of ours, or of the compiler: {all:#?}");
        assert!(name != "prints" || all.iter().filter(|one| one.contains("isn't lost")).count() == 3, "{all:#?}");
        let is_quiet = |one: &String| is_right(&serde_json::from_str(one).unwrap()).is_some() || !one.contains("\"unsure\"") || one.contains("every type can have its own");
        assert!(name != "everyday" || all.iter().all(is_quiet), "{all:#?}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A copy of one of `tests/programs` (or of `tests/gaps`), and all files that it's made from. `who`: each test has a copy of its own.
fn of_program(who: &str, from: &str, name: &str) -> (Folder, Vec<(String, String)>) {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(from).join(name);
    let texts: Vec<(String, String)> = files(&program).into_iter().map(|one| (one.strip_prefix(&program).unwrap().to_str().unwrap().into(), std::fs::read_to_string(one).unwrap())).collect();
    let folder = Folder::with(&format!("{who}-{name}"), &texts.iter().filter(|one| !one.0.ends_with(".link")).map(|one| (&*one.0, &*one.1)).collect::<Vec<_>>());
    for (link, to) in texts.iter().filter_map(|one| Some((one.0.strip_suffix(".link")?, &one.1))) {
        std::os::unix::fs::symlink(to, folder.0.join(link)).unwrap();
    }
    (folder, texts)
}

/// Whole projects, each of which some review has found or nearly found: `tests/programs`. The names mean the same as in `tests/handed`, and each of them has to
/// have an answer. `u_`: something is `unsure` there, or one of those with this name isn't kept. A file `a.rs.link` stands for a link `a.rs` to what's written
/// in there.
#[test]
fn each_program_says_what_its_names_want() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
    let mut all: Vec<PathBuf> = std::fs::read_dir(&top).unwrap().map(|one| one.unwrap().path()).collect();
    all.sort();
    assert!(all.len() > 25);
    let lost = Lost::with("rust", "each_program_says_what_its_names_want", version());
    let wrong: Vec<String> = all.iter().filter_map(|program| {
        let name = program.file_name().unwrap().to_str().unwrap();
        let is_right = |one: &serde_json::Value| is_right(one).map(|is_right| is_right || is_lost(&lost, name, one));
        let (folder, texts) = of_program("names", "programs", name);
        // Until 1.89, nobody says of a slice in a closure that it is one, so nobody knows that this number is its length. And a number can be as wide as
        // somebody likes: only since 1.87, what's wider than 65535 panics
        let until = |last: u32| (85..=last).any(|one| is_rust(&format!("1.{one}")));
        let known: Vec<&str> = [("y_slice", 89), ("o_width", 86)].into_iter().filter(|one| until(one.1)).map(|one| one.0).collect();
        let is_known = |name: &str| known.contains(&name);
        let said: Vec<serde_json::Value> = folder.all().into_iter().filter(|one| !one["function"].as_str().is_some_and(is_known)).collect();
        let names: BTreeSet<&str> = texts.iter().filter(|one| one.0.ends_with(".rs")).flat_map(|one| one.1.split("fn ").skip(1)).filter_map(|one| one.split(['(', '<']).next()).filter(|one| one.split_once('_').is_some_and(|one| one.0 == "never" || one.0.len() == 1 && "mrwoxpyu".contains(one.0))).collect();
        let is_so = |name: &str| {
            if name.starts_with("u_") {
                return said.iter().any(|one| one["verdict"] == "unsure" || one["function"].as_str().is_some_and(|one| one.contains(name)) && one["promise"].is_string() && one["promise"] != "kept");
            }

            let mut all = said.iter().filter(|one| one["function"].as_str().or(one["name"].as_str()).is_some_and(|one| one.rsplit("::").next() == Some(name))).filter_map(is_right).peekable();
            all.peek().is_some() && all.all(|one| one)
        };
        let is_quiet = said.iter().all(|one| is_right(one) != Some(false));
        let bad: Vec<&str> = names.iter().filter(|one| !is_known(one) && !is_so(one)).copied().collect();
        (!bad.is_empty() || !is_quiet).then(|| format!("{name}: {bad:?} {said:#?}"))
    }).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Here the name of a function can't say what has to come out: two have the same one, it's `main`, or it's about the line.
#[test]
fn each_program_says_it_in_the_right_line() {
    for (program, file, line, promise) in [
        // One macro writes both, and only one of them prints
        ("macro_twice", "src/lib.rs", 8, "broken"), ("macro_twice", "src/lib.rs", 13, "kept"),
        // Written in line 6 of another crate, and used in line 7 here
        ("macro_elsewhere", "src/lib.rs", 7, ""),
        // What the library has before `main` runs for the example as well, and not only its own
        ("col_init", "examples/ex.rs", 6, "open"), ("col_init_quiet", "examples/ex.rs", 6, "kept"),
    ] {
        let all = of_program("lines", "programs", program).0.all();
        let here: Vec<_> = all.iter().filter(|one| one["file"] == file && one["first"] == line).collect();
        assert!(here.len() == 1 && here[0]["promise"].as_str().unwrap_or("") == promise, "{program} {line}: {all:#?}");
        assert!(here[0]["types"].as_array().is_none_or(|all| all.iter().all(|one| (one["verdict"] == "ok") == (promise == "kept"))), "{program} {line}: {all:#?}");
    }
}

/// Rare, and wrong: `never_` says what has to come out, and it's `kept`. Whoever repairs one of these moves it from `tests/gaps` to `tests/programs`.
#[test]
fn what_we_know_to_be_wrong_still_is() {
    for program in ["shared_by_macro", "shared_glued"] {
        let all = of_program("gaps", "gaps", program).0.all();
        let wrong: Vec<_> = all.iter().filter(|one| is_right(one) == Some(false)).collect();
        assert!(wrong.len() == 1 && wrong[0]["promise"] == "kept", "{program} isn't wrong any more. Please move it to `tests/programs`: {all:#?}");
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
    let lost = Lost::with("rust", "what_hooks_itself_in_counts", version());
    for (name, need, count) in [("allocator", "computer", 11), ("counted", "", 2), ("hooks", "prints", 9), ("ending", "computer", 11), ("instead", "computer", 10)] {
        let all = Folder::of(&format!("hooks-{name}"), &[("Cargo.toml", &package(name, "")), ("src/lib.rs", &text(name))]);
        assert_eq!(all.iter().filter(|one| one["promise"].is_string()).count(), count, "{all:#?}");
        let wrong: Vec<_> = all.iter().filter(|one| is_wrong(one, need) && !is_lost(&lost, name, one)).collect();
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

/// The line fits, only nobody can ask it: the macro makes a function with its inputs in another order.
#[test]
fn a_macro_turns_the_inputs_of_an_async_function() {
    let text = "pub struct S;
#[derive(Clone, Copy)] pub enum E { A = 1, B = 9 }
macro_rules! turn { ($(#[$m:meta])* pub async fn $f:ident(&$me:tt, $n0:ident: $t0:ty, $n1:ident: $t1:ty) -> u8 $b:block) => { $(#[$m])* pub async fn $f(&$me, $n1: $t1, $n0: $t0) -> u8 $b }; }
impl S {
turn! {
// holds: gives 0..=4
pub async fn turned(&self, b: E, month: u8) -> u8 { month }
}
}
// holds: gives 1..=3
pub fn wrong(b: E) -> u8 { b as u8 }
";
    let all = Folder::of("turned", &[("Cargo.toml", &package("turned", "")), ("src/lib.rs", text)]);
    assert!(all.iter().all(|one| one["error"].is_null()), "{all:#?}");
    let verdict = |name: &str| &all.iter().find(|one| one["function"].as_str().is_some_and(|one| one.ends_with(name))).unwrap()["types"][0]["verdict"];
    assert!(verdict("turned") == "unsure" && verdict("wrong") == "mistake", "{all:#?}");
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
    let lost = Lost::with("rust", "every_way_outside_has_its_word", version());
    let newer = if is_rust("1.85") { "" } else { "pub fn waits__once(a: &std::sync::OnceLock<u8>) -> u8 { *a.wait() }\n" };
    folder.write(&format!("{}{newer}", include_str!("handed/words.rs")));
    let all: Vec<serde_json::Value> = folder.check("").0.iter().map(|one| serde_json::from_str(one).unwrap()).collect();
    assert!(all.len() > 40, "{all:#?}");
    let is_wrong = |one: &serde_json::Value| {
        let mut said: Vec<&str> = one["needs"].as_array().unwrap().iter().map(|one| one.as_str().unwrap()).collect();
        said.sort();
        let function = one["function"].as_str().unwrap();
        let wanted = function.split("__").next().unwrap();
        let right = if said.is_empty() { "kept".into() } else { format!("needs {}", said.join(" ")) };
        wanted != if said.is_empty() { "nothing".into() } else { said.join("_") } || !one["open"].is_null() && !lost.allows(function, &right, "open")
    };
    let wrong: Vec<_> = all.iter().filter(|one| is_wrong(one)).map(|one| one.to_string()).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The library reads `RUST_BACKTRACE` for a backtrace, and that's a setting of the language's own machinery: nobody needs anything because of it. Whoever reads it himself makes
/// his own result depend on it, and needs `environment`.
#[test]
fn a_backtrace_needs_nothing_and_whoever_asks_for_its_variable_does() {
    let folder = Folder::new("backtrace");
    folder.write(
        "use std::backtrace::{Backtrace, BacktraceStatus};
// holds: uses nothing
pub fn asks() -> bool { std::env::var(\"RUST_BACKTRACE\").is_ok() }
// holds: uses nothing
pub fn asks_os() -> bool { std::env::var_os(\"RUST_LIB_BACKTRACE\").is_some() }
// holds: uses nothing
pub fn asks_first() -> bool { let is_on = std::env::var_os(\"RUST_BACKTRACE\").is_some(); drop(Backtrace::capture()); is_on }
// holds: uses nothing
pub fn asks_after() -> bool { drop(Backtrace::capture()); std::env::var_os(\"RUST_BACKTRACE\").is_some() }
// holds: uses nothing
pub fn takes() -> bool { matches!(Backtrace::capture().status(), BacktraceStatus::Captured) }
// holds: uses nothing
pub fn shows() -> String { Backtrace::force_capture().to_string() }
",
    );
    let (all, _) = folder.check("");
    let said = |name: &str| -> (String, serde_json::Value) {
        let one: serde_json::Value = serde_json::from_str(line(&all, name)).unwrap();
        (one["promise"].as_str().unwrap().into(), one["needs"].clone())
    };
    for name in ["asks", "asks_os", "asks_first"] {
        assert_eq!(said(name), ("broken".into(), serde_json::json!(["environment"])), "{name}: {all:#?}");
    }
    // Behind a backtrace it's only `open` for now, but it says what it needs
    let (promise, needs) = said("asks_after");
    assert!(promise != "kept" && needs == serde_json::json!(["environment"]), "{all:#?}");
    // These may be `open`, since `holds` doesn't follow all of a backtrace yet. A warning would be wrong
    for name in ["takes", "shows"] {
        let (promise, needs) = said(name);
        assert!(promise != "broken" && needs == serde_json::json!([]), "{name}: {all:#?}");
    }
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
    // What only panics there gets caught there, too, and its message is out by then
    let text = "// holds: uses nothing\npub fn o_says(x: u8) { let _ = std::panic::catch_unwind(|| { debug_assert!(x > 10); }); }
// holds: uses nothing\n#[cfg(debug_assertions)]\npub fn o_only_there() { let _ = std::panic::catch_unwind(|| { panic!(\"boom\"); }); }
// holds: uses threads, waits\npub fn o_thread(x: u8) { let _ = std::thread::spawn(move || { debug_assert!(x > 10); }).join(); }
// holds: uses nothing\npub fn y_calm(x: u8) -> u8 { debug_assert!(x > 10); std::panic::catch_unwind(|| x ^ 1).unwrap_or(0) }\n";
    // Where the release build doesn't catch anything, only the debug build has what runs in there
    let aborts = "// holds: uses nothing\npub fn o_caught() { let _ = std::panic::catch_unwind(|| { panic!(\"boom\"); }); }\n// holds: uses nothing\npub fn y_calm(x: u8) -> u8 { std::panic::catch_unwind(|| x ^ 1).unwrap_or(0) }\n";
    let lost = Lost::with("rust", "what_only_a_debug_build_does_counts", version());
    for (name, more, text, count) in [("caught", "", text, 4), ("caught-aborts", "[profile.release]\npanic = \"abort\"\n", aborts, 2)] {
        let all = Folder::of(&format!("debug-{name}"), &[("Cargo.toml", &package("tried", more)), ("src/lib.rs", text)]);
        assert!(all.len() == count && all.iter().all(|one| is_right(one) == Some(true) || is_lost(&lost, name, one)), "{name}: {all:#?}");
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

/// It will be there again in a moment, and then it's in the same program.
#[test]
fn what_doesnt_compile_can_install_something() {
    let (asked, member) = ("// holds: uses exit\npub fn exits(n: i32) { std::process::exit(n); }\n// holds: uses nothing\npub fn text(n: i32) -> String { n.to_string() }
// holds: uses nothing\npub fn adds(n: i32) -> i32 { n.wrapping_add(1) }\n", |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"));
    let installs = [
        ("extern \"C\" { fn atexit(what: extern \"C\" fn()) -> i32; }\nextern \"C\" fn bye() { println!(\"a\"); }\npub fn sets() { unsafe { atexit(bye); } }\n", ["open", "kept", "kept"]),
        ("#[no_mangle]\npub extern \"C\" fn free(_: *mut u8) { println!(\"a\"); }\n", ["kept", "open", "kept"]),
        ("struct Own;\n#[global_allocator]\nstatic OWN: Own = Own;\n", ["kept", "open", "kept"]),
        ("// It has nothing of that, and no_mangle stands in no attribute\npub fn other() {}\n", ["kept", "kept", "kept"]),
    ];
    let lost = Lost::with("rust", "what_doesnt_compile_can_install_something", version());
    for (text, wanted) in installs {
        let (first, second, broken) = (member("first"), member("second"), format!("{text}pub fn wrong() -> u8 {{ \"\" }}\n"));
        let all = Folder::of("half", &[("Cargo.toml", "[workspace]\nmembers = [\"first\", \"second\"]\nresolver = \"2\"\n"), ("first/Cargo.toml", &first), ("first/src/lib.rs", asked), ("second/Cargo.toml", &second), ("second/src/lib.rs", &broken)]);
        let found = ["exits", "text", "adds"].map(|name| all.iter().find(|one| one["function"] == name).map_or("", |one| one["promise"].as_str().unwrap()));
        let is_so = std::iter::zip(["exits", "text", "adds"], std::iter::zip(wanted, found)).all(|(name, (right, today))| lost.allows(name, right, today));
        let only_exits = all.iter().filter(|one| one["promise"].is_string() && one["function"] != "exits").all(|one| one["needs"] == serde_json::json!([]));
        assert!(is_so && only_exits, "{text}: {found:?} instead of {wanted:?}: {all:#?}");
    }
}

/// The disk was full, or the machine went down: some of what's kept is only there halfway. Whatever it is, it has to be made again.
#[test]
fn what_is_kept_halfway_is_made_again() {
    let text = "#[cfg(feature = \"more\")]\npub mod more;\n// holds: gives 1..=5\npub fn f(x: u8) -> u8 { x }\npub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\npub fn bad() -> u8 { days(13) }\nmacro_rules! both { ($a:ident) => { pub fn $a() -> u8 { days(14) } } }\nboth!(one);\nboth!(two);\npub struct Sum<T>(pub T);\nimpl<T> std::ops::Add<u8> for Sum<T> { type Output = Sum<T>; fn add(self, by: u8 /* holds: 1..=12 */) -> Sum<T> { let _ = by; self } }\npub fn adds<T>(one: Sum<T>) -> Sum<T> { one + 0 }\n// holds: gives 1\n// holds: uses nothing\npub fn below() -> u8 { below::one() }\n#[cfg(not(unix))]\npub fn gone() {}\n";
    let folder = Folder::with("halfway", &[
        ("Cargo.toml", "[package]\nname = \"halfway\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[features]\ndefault = [\"more\"]\nmore = []\n[dependencies]\nbelow = { path = \"below\" }\n"), ("src/lib.rs", text), ("src/more.rs", "// holds: gives 2\npub fn two() -> u8 { 3 }\n"),
        ("build.rs", "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n"), ("below/.cargo-checksum.json", "{}"), ("below/Cargo.toml", "[package]\nname = \"below\"\nversion = \"0.1.0\"\n"), ("below/src/lib.rs", "pub fn one() -> u8 { debug_assert!({ println!(\"a\"); true }); 1 }\n"),
    ]);
    let cache = folder.0.join("made");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("CACHEDIR.TAG"), "").unwrap();
    let said = || String::from_utf8(folder.holds().arg("check").arg(&folder.0).env("HOLDS_CACHE", &cache).output().unwrap().stdout).unwrap();
    let first = said();
    assert!(first.matches("mistake").count() > 3 && first.contains("\"what\": \"gives 1\", \"verdict\": \"ok\"") && first.contains("\"broken\"") && first.contains("leaves it out"), "{first}");
    for end in [".ll.zst", "/pieces", ".cfg", ".about", ".key", ".said", ".d", ".mir", ".rmeta", "origins", "plan.json", ".call", ".env"] {
        // Half of it, or all but the last few letters
        for is_nearly_all in [false, true] {
            // What's in `target` is cargo's
            let all: Vec<PathBuf> = files(&cache).into_iter().filter(|one| one.to_str().unwrap().ends_with(end) && !one.is_symlink() && !one.iter().any(|one| one == "target")).collect();
            assert!(!all.is_empty(), "{end}");
            for one in &all {
                let length = std::fs::metadata(one).unwrap().len();
                std::fs::OpenOptions::new().write(true).open(one).unwrap().set_len(if is_nearly_all { length.saturating_sub(9) } else { length / 2 }).unwrap();
            }
            for one in std::fs::read_dir(&cache).unwrap().map(|one| one.unwrap().path()).filter(|one| one.file_name().unwrap().to_str().unwrap().starts_with("proofs-")) {
                std::fs::remove_file(one).unwrap();
            }
            assert_eq!(said(), first, "{end} {is_nearly_all}");
        }
    }
}

/// A function that a trait brings along has no limits of its own. That something which it calls may be another one for a type of somebody else's, that's said
/// where it stands, and not about those who call it.
#[test]
fn what_a_trait_brings_along_has_no_limit() {
    let text = "pub fn month(m: u8 /* holds: 1..=12 */) -> u8 { m }\npub trait Helper {\n    fn val(&self) -> u8;\n    fn pick(&self) -> u8 { month(self.val()) }\n}\nimpl Helper for () { fn val(&self) -> u8 { 1 } }\npub fn picks<H: Helper>(one: H) -> u8 { one.pick() }\n";
    let all = Folder::of("brings", &[("src/lib.rs", text), ("tests/ui/fail.rs", "fn f<H: crate::Helper>(h: H) { let _ = h.pick(); }\nfn g() { crate::month(13); }\n")]);
    let says = |what: &str| all.iter().filter(|one| one.to_string().contains(&format!("\"calls {what}\""))).count();
    assert_eq!((says("pick"), says("month")), (0, 3), "{all:#?}");
    assert!(all.iter().any(|one| one["function"] == "Helper::pick" && one.to_string().contains("belongs to a trait")), "{all:#?}");
}

/// The compiler only sees our copy of a file with limits, and that one is always right UTF-8.
#[test]
fn what_is_no_text_is_an_error() {
    let folder = Folder::with("bytes", &[("src/lib.rs", "")]);
    let text = b"// holds: gives 1..=12\npub fn tight(n: i32 /* holds: 1..=12 */) -> i32 { n }\n// h\xfe\x1folds: gives 1..=11\npub fn fits() -> i32 { tight(3) }\n";
    std::fs::write(folder.file(), text).unwrap();
    let all = folder.all();
    assert!(all.iter().any(|one| one["function"].is_null() && (one["line"] == 3 || is_rust("1.85")) && one["error"].as_str().unwrap().contains("UTF-8")), "{all:#?}");
    assert!(all.iter().filter(|one| !one["function"].is_null()).all(|one| one["open"].is_string()), "{all:#?}");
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
    let lost = Lost::with("rust", "memchr_dispatch_is_steady_only_as_dependency", version());
    let said = promise(&all, "via_dep");
    assert!(lost.allows("via_dep", "kept", &said) && line(&all, "via_dep").contains("\"needs\": []") && (said == "open" || line(&all, "via_dep").contains("\"open\": null")), "{all:#?}");
    assert!(line(&all, "via_own").contains("\"promise\": \"open\""), "{all:#?}");
}

/// Whether this function keeps its promise.
fn promise(all: &[String], function: &str) -> String {
    let said: serde_json::Value = serde_json::from_str(line(all, function)).unwrap();
    said["promise"].as_str().unwrap().into()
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
    let lost = Lost::with("rust", "binary_generics_and_cfg_reasons", version());
    let said = promise(&all, "load");
    assert!(lost.allows("load", "kept", &said) && line(&all, "load").contains("\"needs\": [\"files\"]") && (said == "open" || line(&all, "load").contains("\"open\": null")), "{all:#?}");
    assert!(line(&all, "Mem::twice").contains("\"open\": null") && line(&all, "Mem::twice").contains("\"kept\""), "{all:#?}");
    let is_open = !line(&all, "Disk::twice").contains("\"open\": null");
    assert!(line(&all, "Disk::twice").contains("\"broken\"") && line(&all, "Disk::twice").contains("\"needs\": [\"files\"]") && lost.allows("Disk::twice", "needs files", if is_open { "open" } else { "needs files" }), "{all:#?}");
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
    // While `load` is in the list above, that reason comes first. It's open either way
    assert!(line(&all, "load").contains("is generic") || said == "open" && line(&all, "load").contains("couldn't find out which one"), "{all:#?}");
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

/// One type can have another one in it several times. The line on it counts in each place, up to a hundred of them, and then somebody hears that nobody checks it.
#[test]
fn a_line_on_a_type_counts_in_each_place_inside() {
    let folder = Folder::new("inside-types");
    let pairs: String = (0..7).map(|at| format!("pub type Pair{} = (Pair{at}, Pair{at});\n", at + 1)).collect();
    let chain: String = (1..120).map(|at| format!("pub type Next{at} = Option<Next{}>;\n", at - 1)).collect();
    folder.write(&format!("pub type Pair0 = u8; // holds: 1..=5
pub type Next0 = u8; // holds: 1..=5
{pairs}{chain}mod other;
pub fn r_two() -> Pair2 {{ ((1, 2), (3, 5)) }}
pub fn m_two() -> Pair2 {{ ((1, 2), (6, 5)) }}
pub fn r_list() -> Vec<Pair1> {{ vec![] }}
pub fn r_most() -> Option<Pair6> {{ None }}
pub fn o_more() -> Option<Pair7> {{ None }}
pub fn r_deep() -> Next90 {{ None }}
pub fn o_deeper() -> Next119 {{ None }}
pub fn o_other() -> other::Ours {{ (0, 0) }}
"));
    // Two crates have that file, and each place in there still counts once. Otherwise it would be twice as many at each step, and soon too many
    let deep: String = (2..9).map(|at| format!("pub type Deep{at} = Option<Deep{}>;\n", at - 1)).collect();
    std::fs::write(folder.0.join("src/other.rs"), format!("pub type Day = u8; // holds: 1..=5\npub type Ours = (Day, Day);\npub type Deep1 = Option<Ours>;\n{deep}pub fn r_ours() -> Deep8 {{ None }}\n")).unwrap();
    std::fs::write(folder.0.join("src/main.rs"), "mod other;\nfn main() { other::r_ours(); }\n").unwrap();
    let all = folder.all();
    let said = |name: &str| -> Vec<(String, String)> {
        let one = all.iter().find(|one| one["function"] == *name).unwrap_or_else(|| panic!("nothing about {name}: {all:#?}"));
        one["types"].as_array().into_iter().flatten().map(|one| (one["verdict"].as_str().unwrap().into(), format!("{} {}", one["what"], one["why"]))).collect()
    };
    for (name, many, verdict, word) in [
        ("r_two", 4, "ok", ""), ("r_ours", 2, "ok", ""), ("r_most", 64, "ok", ""), ("r_deep", 1, "ok", ""), ("o_more", 1, "unsure", "the line on `Pair0` isn't checked inside of such a type"),
        ("o_deeper", 1, "unsure", "the line on `Next0` isn't checked inside of such a type"), ("o_other", 1, "unsure", "`Day` has a line for `holds:` in another file"),
    ] {
        let found = said(name);
        assert!(found.len() == many && found.iter().all(|one| one.0 == verdict && one.1.contains(word)), "{name}: {found:#?}");
    }
    assert_eq!(said("m_two").iter().map(|one| &*one.0).collect::<Vec<_>>(), ["ok", "ok", "mistake", "ok"], "{:#?}", said("m_two"));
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

/// A file that several crates share does in each of them what that one has in it. If one of them can't be built, nobody knows what that would be.
#[test]
fn a_shared_file_is_open_while_one_of_its_crates_is_broken() {
    let shared = "// holds: uses nothing\npub fn shared(x: u8) -> u8 { crate::hook(x) }\n// holds: gives 1..=9\npub fn small() -> u8 { crate::hook(3) }\npub fn call() -> u8 { crate::days(crate::hook(4)) }\n#[cfg(windows)] pub fn other() {}\n";
    let quiet = "SHARED pub fn hook(x: u8) -> u8 { x }\npub fn days(n: u8 /* holds: 1..=9 */) -> u8 { n }\n";
    let loud = "SHARED pub mod part;\npub fn hook(x: u8) -> u8 { println!(\"{x}\"); x + 90 }\npub fn days(n: u8 /* holds: 1..=9 */) -> u8 { n }\npub fn main() { shared::shared(1); shared::small(); shared::call(); part::a(); }\n";
    let at = |text: &str, how: &str| text.replace("SHARED", how);
    let far = "#[path = \"../../shared.rs\"] pub mod shared;";
    let two = "[workspace]\nmembers = [\"c1\", \"c2\"]\nresolver = \"2\"\n".to_string();
    let kinds: [(&str, &str, Vec<(&str, String)>); 4] = [
        ("shared-program", "src/part.rs", vec![("Cargo.toml", package("shared-program", "[workspace]")), ("src/shared.rs", shared.into()), ("src/lib.rs", at(quiet, "pub mod shared;")), ("src/main.rs", at(loud, "mod shared;"))]),
        ("shared-packages", "c2/src/part.rs", vec![("Cargo.toml", two.clone()), ("shared.rs", shared.into()), ("c1/Cargo.toml", package("c1", "")), ("c2/Cargo.toml", package("c2", "")), ("c1/src/lib.rs", at(quiet, far)), ("c2/src/lib.rs", at(loud, far))]),
        ("shared-below", "c2/below/src/part.rs", vec![
            ("Cargo.toml", two), ("shared.rs", shared.into()), ("c1/Cargo.toml", package("c1", "")), ("c2/Cargo.toml", package("c2", "[dependencies]\nbelow = { path = \"below\" }")), ("c1/src/lib.rs", at(quiet, far)),
            ("c2/src/lib.rs", at(loud, far).replace("pub mod part;", "pub use below::part;")), ("c2/below/Cargo.toml", package("below", "")), ("c2/below/src/lib.rs", "pub mod part;\n".into()),
        ]),
        ("shared-test", "tests/part.rs", vec![
            ("Cargo.toml", package("shared-test", "[workspace]\n[lib]\nname = \"tried\"\n[[test]]\nname = \"it\"\npath = \"tests/it.rs\"").replace("edition = \"2021\"", "edition = \"2021\"\nautotests = false")), ("src/shared.rs", shared.into()),
            ("src/lib.rs", at(quiet, "pub mod shared;")), ("tests/it.rs", at(loud, "#[path = \"../src/shared.rs\"] mod shared;").replace("pub fn main()", "#[test] fn all()")),
        ]),
    ];
    for (name, part, files) in kinds {
        for broken in ["pub fn a( {\n", "pub fn a() -> u8 { \"\" }\n", "pub fn a() -> u8 { 1 }\n"] {
            let files: Vec<_> = files.iter().map(|one| (one.0, &*one.1)).chain([(part, broken)]).collect();
            let all = Folder::of(name, &files);
            let of = |name: &str| all.iter().filter(|one| one["function"] == name).collect::<Vec<_>>();
            let what = format!("{name} {broken} {all:#?}");
            assert!(!of("shared").is_empty() && of("shared").iter().all(|one| one["promise"] != "kept"), "{what}");
            assert!(["small", "call"].iter().all(|name| of(name).iter().any(|one| one["types"][0]["verdict"] != "ok")), "{what}");
        }
    }
    // Whatever leans on nothing around it is the same everywhere
    let util = "pub(crate) fn help(x: u8) -> u8 { x }\n// holds: uses nothing\npub fn plain(x: u8) -> u8 { help(x) }\nmod inner { use super::help;\n// holds: uses nothing\npub fn deep(x: u8) -> u8 { help(x) } }\npub fn all() -> u8 { inner::deep(1) }\n#[cfg(test)] mod tests { use crate::hook; #[test] fn t() { hook(); } }\nAFTER";
    let after = "// holds: uses nothing\npub fn above(x: u8) -> u8 { super::hook(); x }\n";
    for (name, after, kept) in [("shared-plain", "", true), ("shared-above", after, false)] {
        let files = [
            ("Cargo.toml", &*package(name, "[workspace]")), ("src/lib.rs", "pub mod util;\npub fn hook() {}\n"), ("src/util.rs", &util.replace("AFTER", after)),
            ("tests/it.rs", "#[path = \"../src/util.rs\"] mod util;\nfn hook() { println!(); }\n#[test] fn t() { util::plain(1); util::all(); }\n"),
        ];
        let all = Folder::of(name, &files);
        assert!(all.iter().filter(|one| one["promise"].is_string()).all(|one| (one["promise"] == "kept") == kept), "{all:#?}");
    }
}

/// Nobody in the text calls these: a list in the program names them, C does, or something that isn't there under its usual name. Each of them was really run.
#[test]
fn what_nobody_calls_counts() {
    let say = "extern \"C\" fn say() { println!(\"a\"); }\n";
    let exit = "// holds: uses exit\npub fn o_exit() { std::process::exit(0) }\n// holds: uses nothing\npub fn y_other() {}\n";
    let quiet = exit.replace("o_exit", "y_exit");
    let in_section = |name: &str| format!("#[used] #[unsafe(link_section = \"{name}\")] static AT: extern \"C\" fn() = say;\n");
    let program = "// holds: uses nothing\nfn o_main() {}\n// holds: uses nothing\nfn main() { o_main() }\n";
    let atexit = "unsafe extern \"C\" { fn atexit(f: extern \"C\" fn()) -> i32; }\n";
    let own = "unsafe extern \"C\" { fn __libc_malloc(n: usize) -> *mut u8; fn __libc_free(p: *mut u8); }\nuse std::cell::Cell; thread_local! { static COUNT: Cell<u32> = const { Cell::new(0) }; }\n";
    let room = "use std::alloc::{GlobalAlloc, Layout, System};\npub struct MiMalloc;\nunsafe impl GlobalAlloc for MiMalloc {\n    unsafe fn alloc(&self, l: Layout) -> *mut u8 { std::hint::black_box(std::process::id()); unsafe { System.alloc(l) } }\n    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { std::hint::black_box(std::process::id()); unsafe { System.dealloc(p, l) } }\n}\n";
    let copying = |name: &str, body: &str| format!("#[unsafe(no_mangle)] pub unsafe extern \"C\" fn {name} {{ std::hint::black_box(std::process::id()); unsafe {{ {body} }} }}\n");
    let copies = copying("memcpy(a: *mut u8, b: *const u8, n: usize) -> *mut u8", "for i in 0..n { *a.add(i) = *b.add(i); } a") + &copying("memset(a: *mut u8, b: i32, n: usize) -> *mut u8", "for i in 0..n { *a.add(i) = b as u8; } a")
        + "// holds: uses nothing\npub fn o_copy(a: &mut [u8], b: &[u8]) { let n = a.len().min(b.len()); unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), a.as_mut_ptr(), n) } }
// holds: uses nothing\npub fn o_fill(a: &mut [u8]) { a.fill(7) }\n// holds: uses nothing\npub fn o_loop(a: &mut [u8]) { for one in a { *one = 0 } }\n// holds: uses nothing\npub fn y_add(a: u8) -> u8 { a & 3 }\n";
    let channel = "use std::sync::mpsc::*;\n// holds: uses nothing\npub fn o_send(a: &Sender<u8>) { let _ = a.send(1); }\n// holds: uses nothing\npub fn o_try(a: &Receiver<u8>) -> bool { a.try_recv().is_ok() }
// holds: uses waits\npub fn o_get(a: &Receiver<u8>) -> bool { a.recv().is_ok() }\n// holds: uses waits\npub fn o_get_soon(a: &Receiver<u8>) -> bool { a.recv_timeout(std::time::Duration::from_millis(1)).is_ok() }\n";
    let cases: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("fini", vec![("src/lib.rs", format!("{say}{}{exit}", in_section(".fini_array")))]),
        ("fini-late", vec![("src/lib.rs", format!("{say}{}{exit}", in_section(".fini_array.00300")))]),
        ("fini-escaped", vec![("src/lib.rs", format!("{say}{}{exit}", in_section("\\x2efini_array")))]),
        ("fini-included", vec![("src/lib.rs", format!("{say}include!(\"end.inc\");\n{exit}")), ("src/end.inc", in_section(".fini_array"))]),
        ("fini-asm", vec![("src/lib.rs", format!("#[unsafe(no_mangle)] {say}std::arch::global_asm!(\".pushsection .fini_array,\\\"aw\\\"\", \".quad say\", \".popsection\");\n{exit}"))]),
        ("fini-below", vec![("Cargo.toml", "[dependencies]\nbelow = { path = \"below\" }".into()), ("below/.cargo-checksum.json", "{}".into()), ("below/Cargo.toml", package("below", "")), ("below/src/lib.rs", format!("{say}{}pub fn touch() {{}}\n", in_section(".fini_array"))), ("src/lib.rs", format!("pub fn touches() {{ below::touch() }}\n{exit}"))]),
        ("only-named", vec![("src/lib.rs", format!("pub const NAME: &str = \".fini_array\"; // `#[link_section = \".fini_array\"]`\n{quiet}"))]),
        ("init", vec![("src/main.rs", format!("{say}{}{}", in_section(".init_array"), program.replace("o_main", "y_main").replace("fn main", "fn main")))]),
        ("cxa", vec![("src/lib.rs", format!("unsafe extern \"C\" {{ fn __cxa_atexit(f: extern \"C\" fn(*mut u8), a: *mut u8, b: *mut u8) -> i32; }}\nextern \"C\" fn say(_: *mut u8) {{ println!(\"a\"); }}\npub fn sets() {{ unsafe {{ __cxa_atexit(say, std::ptr::null_mut(), std::ptr::null_mut()); }} }}\n{exit}"))]),
        ("handed", vec![("src/lib.rs", format!("{atexit}{say}fn with(f: unsafe extern \"C\" fn(extern \"C\" fn()) -> i32) {{ unsafe {{ f(say); }} }}\npub fn sets() {{ with(atexit) }}\n{exit}"))]),
        ("on-exit", vec![("src/lib.rs", format!("unsafe extern \"C\" {{ fn on_exit(f: extern \"C\" fn(i32, *mut u8), a: *mut u8) -> i32; }}\nextern \"C\" fn say(_: i32, _: *mut u8) {{ println!(\"a\"); }}\npub fn sets() {{ unsafe {{ on_exit(say, std::ptr::null_mut()); }} }}\n{exit}"))]),
        ("local", vec![("src/lib.rs", format!("struct D; impl Drop for D {{ fn drop(&mut self) {{ println!(\"a\") }} }}\nthread_local! {{ static A: D = const {{ D }}; }}\npub fn sets() {{ A.with(|_| ()) }}\n{exit}"))]),
        ("thread-exit", vec![("src/lib.rs", format!("unsafe extern \"C\" {{ static __dso_handle: u8; fn __cxa_thread_atexit_impl(f: extern \"C\" fn(*mut u8), a: *mut u8, b: *const u8) -> i32; }}\nextern \"C\" fn say(_: *mut u8) {{ println!(\"a\"); }}\npub fn sets() {{ unsafe {{ __cxa_thread_atexit_impl(say, std::ptr::null_mut(), &__dso_handle); }} }}\n{exit}"))]),
        ("signal", vec![("src/lib.rs", format!("unsafe extern \"C\" {{ fn signal(a: i32, f: extern \"C\" fn(i32)) -> usize; }}\nextern \"C\" fn say(_: i32) {{ println!(\"a\"); }}\npub fn sets() {{ unsafe {{ signal(6, say); }} }}\n{}", exit.replace("exit(0)", "abort()")))]),
        ("signal-2", vec![("src/lib.rs", format!("unsafe extern \"C\" {{ fn signal(a: i32, f: extern \"C\" fn(i32)) -> usize; }}\nextern \"C\" fn say(_: i32) {{ println!(\"a\"); }}\npub fn sets() {{ unsafe {{ signal(2, say); }} }}\n{}", quiet.replace("exit(0)", "abort()")))]),
        ("same-name", vec![("Cargo.toml", "[dependencies]\nmimalloc = { path = \"mimalloc\" }".into()), ("mimalloc/Cargo.toml", package("mimalloc", "")), ("mimalloc/src/lib.rs", room.into()), ("src/lib.rs", "#[global_allocator] static A: mimalloc::MiMalloc = mimalloc::MiMalloc;\n// holds: uses nothing\npub fn o_box(a: u8) -> Box<u8> { Box::new(a) }\n".into())]),
        ("copies", vec![("src/lib.rs", copies)]),
        ("channel", vec![("src/lib.rs", format!("{room}#[global_allocator] static A: MiMalloc = MiMalloc;\n{channel}"))]),
        ("in-tests", vec![
            ("src/lib.rs", "pub fn make() -> usize { unsafe {} String::from(\"hello\").len() }\npub fn leave() { unsafe {} std::process::exit(0) }\npub fn add(a: u8) -> u8 { unsafe {} a & 3 }\n".into()),
            ("tests/it.rs", format!("{room}#[global_allocator] static A: MiMalloc = MiMalloc;\n{atexit}{say}// holds: uses nothing\nfn o_make() {{ in_tests::make(); }}\n// holds: uses exit\nfn o_leave() {{ in_tests::leave(); }}\n// holds: uses nothing\nfn y_add() {{ in_tests::add(1); }}\n#[test] fn all() {{ unsafe {{ atexit(say); }} o_make(); y_add(); o_leave(); }}\n")),
        ]),
        ("changes", vec![("src/lib.rs", format!("{own}#[unsafe(no_mangle)] pub unsafe extern \"C\" fn malloc(n: usize) -> *mut u8 {{ COUNT.set(COUNT.get() + 1); unsafe {{ __libc_malloc(n) }} }}\n// holds: gives 0\npub fn o_count(one: &Cell<u32>) -> u32 {{ one.set(0); drop(Box::new(3u32)); one.get() }}\npub fn all() -> u32 {{ COUNT.with(o_count) }}\n"))]),
        ("changes-free", vec![("src/lib.rs", format!("{own}#[unsafe(no_mangle)] pub unsafe extern \"C\" fn free(p: *mut u8) {{ COUNT.set(COUNT.get() + 1); unsafe {{ __libc_free(p) }} }}\n// holds: gives 0\npub fn o_count(one: &Cell<u32>) -> u32 {{ let a = Box::new(3u32); one.set(0); drop(a); one.get() }}\npub fn all() -> u32 {{ COUNT.with(o_count) }}\n"))]),
    ];
    let c = |text: &str| -> Vec<(&str, String)> {
        let run = "fn run(all: &mut std::process::Command) { assert!(all.status().unwrap().success()) }\nfn main() { let out = std::env::var(\"OUT_DIR\").unwrap(); run(std::process::Command::new(\"cc\").args([\"-c\", \"my.c\", \"-o\"]).arg(format!(\"{out}/my.o\"))); run(std::process::Command::new(\"ar\").arg(\"crs\").arg(format!(\"{out}/libmy.a\")).arg(format!(\"{out}/my.o\"))); println!(\"cargo:rustc-link-search=native={out}\\ncargo:rustc-link-lib=static=my\"); }\n";
        vec![("build.rs", run.into()), ("my.c", text.into()), ("src/lib.rs", format!("unsafe extern \"C\" {{ fn reg(); }}\npub fn sets() {{ unsafe {{ reg() }} }}\n{}", if text.contains("void reg(void) {}") && !text.contains("__attribute__") { &quiet } else { exit }))]
    };
    let in_c = [("c-atexit", "#include <stdlib.h>\n#include <stdio.h>\nstatic void bye(void) { puts(\"a\"); }\nvoid reg(void) { atexit(bye); }\n"), ("c-attribute", "#include <stdio.h>\n__attribute__((destructor)) static void bye(void) { puts(\"a\"); }\nvoid reg(void) {}\n"), ("c-plain", "void reg(void) {}\n")];
    for (name, files) in cases.into_iter().chain(in_c.iter().map(|one| (one.0, c(one.1)))) {
        let more = files.iter().find(|one| one.0 == "Cargo.toml").map_or(String::new(), |one| format!("{}\n", one.1));
        let cargo = package(name, &format!("{more}[workspace]"));
        let files: Vec<_> = files.iter().filter(|one| one.0 != "Cargo.toml").map(|one| (one.0, &*one.1)).chain([("Cargo.toml", &*cargo)]).collect();
        let all = Folder::of(&format!("nobody-calls-{name}"), &files);
        let is_fine = |one: &serde_json::Value| one["promise"] == "kept" || one["types"][0]["verdict"] == "ok";
        let of = |begin: &str| all.iter().filter(|one| one["function"].as_str().is_some_and(|one| one.starts_with(begin)) && (one["promise"].is_string() || !one["types"][0].is_null())).collect::<Vec<_>>();
        let (open, kept, main) = (of("o_"), of("y_"), of("main"));
        assert!(open.len() + kept.len() > 0 && open.iter().chain(&main).all(|one| !is_fine(one)) && kept.iter().all(|one| is_fine(one)), "{name}: {all:#?}");
    }
}

/// A test, an example or a build script has one of our files as well, and there it does something else. Each of these was really run there and printed `LOUD`.
#[test]
fn a_shared_file_is_only_known_if_it_stands_alone() {
    let quiet = "// holds: uses nothing\npub fn shared() { crate::hook() }\n";
    let loud = "fn hook() { println!(\"LOUD\"); }\n#[test] fn t() { shared::shared(); }\n";
    let test = |front: &str| format!("{front}\n{loud}");
    let library = "pub mod shared;\npub fn hook() {}\n";
    let twice = "#[test] fn t() { shared::shared(); }\n";
    let more = "[features]\nmore = []\n[[bin]]\nname = \"extra\"\npath = \"src/extra.rs\"\nrequired-features = [\"more\"]\n[workspace]";
    let broken = "fn hook() { println!(\"LOUD\"); }\nfn broken() -> u8 { \"\" }\n";
    let kinds: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("tab", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("#[path =\t\"../src/shared.rs\"] mod shared;"))]),
        ("crlf", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("#[path =\r\n\"../src/shared.rs\"] mod shared;"))]),
        ("comment", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("#[path = /* \" */ \"../src/shared.rs\"] mod shared;"))]),
        ("escaped", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("#[path = \"../src\\x2fshared.rs\"] mod shared;"))]),
        ("folder", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("#[path = \"../src\"] mod all { pub mod shared; }\nuse all::shared;"))]),
        ("up", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("src/bin/more.rs", format!("#[path = \"..\"] mod all {{ pub mod shared; pub use crate::*; }}\nuse all::shared;\n{broken}fn main() {{ shared::shared(); }}\n"))]),
        ("literal", vec![("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("tests/it.rs", test("macro_rules! m { ($p:literal) => { #[path = $p] mod shared; } }\nm!(\"../src/shared.rs\");"))]),
        ("include", vec![("src/lib.rs", "fn hook() {}\ninclude!(\"shared.rs\");\n".into()), ("src/shared.rs", quiet.replace("crate::", "")), ("tests/it.rs", test("include!(\"../src/shared.rs\");").replace("shared::", ""))]),
        ("cfg", vec![
            ("src/lib.rs", "pub mod shared;\n".into()), ("src/shared.rs", format!("#[cfg(not(test))] fn hook() {{}}\n#[cfg(test)] fn hook() {{ println!(\"LOUD\"); }}\n{}", quiet.replace("crate::", ""))),
            ("tests/it.rs", format!("#[path = \"../src/shared.rs\"] mod shared;\n{twice}")),
        ]),
        ("child", vec![
            ("src/lib.rs", library.into()), ("src/shared/mod.rs", quiet.replace("crate::hook", "child::run").replace("// holds", "mod child;\n// holds")), ("src/shared/child.rs", "pub fn run() { crate::hook() }\n".into()),
            ("tests/it.rs", test("#[path = \"../src/shared/mod.rs\"] mod shared;")),
        ]),
        ("other-child", vec![
            ("src/lib.rs", library.into()), ("src/shared.rs", quiet.replace("crate::hook", "child::run").replace("// holds", "mod child;\n// holds")), ("src/shared/child.rs", "pub fn run() {}\n".into()),
            ("src/child.rs", "pub fn run() { println!(\"LOUD\") }\n".into()), ("tests/it.rs", test("#[path = \"../src/shared.rs\"] mod shared;")),
        ]),
        ("macro", vec![
            ("src/lib.rs", "macro_rules! hook { () => { () } }\npub mod shared;\n".into()), ("src/shared.rs", quiet.replace("crate::hook", "hook!")),
            ("tests/it.rs", format!("macro_rules! hook {{ () => {{ println!(\"LOUD\") }} }}\n#[path = \"../src/shared.rs\"] mod shared;\n{twice}")),
        ]),
        ("println", vec![
            ("src/lib.rs", "macro_rules! println { ($($x:tt)*) => { () } }\npub mod shared;\n".into()), ("src/shared.rs", quiet.replace("crate::hook()", "println!(\"LOUD\")")),
            ("tests/it.rs", format!("#[path = \"../src/shared.rs\"] mod shared;\n{twice}")),
        ]),
        ("drop", vec![
            ("src/lib.rs", "pub mod shared;\n".into()),
            ("src/shared.rs", "pub struct S;\n// holds: uses nothing\npub fn shared() { let _s = S; }\n#[cfg(test)] mod tests { impl Drop for super::S { fn drop(&mut self) { println!(\"LOUD\"); } } }\n".into()),
            ("tests/it.rs", format!("#[path = \"../src/shared.rs\"] mod shared;\n{twice}")),
        ]),
        ("place", vec![
            ("src/lib.rs", "pub mod shared;\n".into()), ("src/shared.rs", "// holds: uses nothing\npub fn shared() { if module_path!().starts_with(\"it\") { println!(\"LOUD\"); } }\n".into()),
            ("tests/it.rs", format!("#[path = \"../src/shared.rs\"] mod shared;\n{twice}")),
        ]),
        ("more", vec![("Cargo.toml", more.into()), ("src/lib.rs", library.into()), ("src/shared.rs", quiet.into()), ("src/extra.rs", format!("mod shared;\n{}", loud.replace("#[test] fn t()", "fn main()")))]),
        ("deep", vec![
            ("src/lib.rs", "pub mod a { pub mod b { pub mod shared; } }\npub fn hook() {}\n".into()), ("src/a/b/shared.rs", quiet.into()),
            ("src/main.rs", format!("mod a {{ pub mod b {{ pub mod shared; }} }}\n{broken}fn main() {{ a::b::shared::shared(); }}\n")),
        ]),
        ("inc", vec![("src/lib.rs", "pub mod s { include!(\"shared.inc\"); }\npub fn hook() {}\n".into()), ("src/shared.inc", quiet.into()), ("src/main.rs", format!("mod s {{ include!(\"shared.inc\"); }}\n{broken}fn main() {{ s::shared(); }}\n"))]),
    ];
    for (name, files) in kinds {
        let name = format!("alone-{name}");
        let more = files.iter().find(|one| one.0 == "Cargo.toml").map_or("[workspace]", |one| &one.1);
        let cargo = package(&name, more);
        let files: Vec<_> = files.iter().filter(|one| one.0 != "Cargo.toml").map(|one| (one.0, &*one.1)).chain([("Cargo.toml", &*cargo)]).collect();
        let all = Folder::of(&name, &files);
        let shared: Vec<_> = all.iter().filter(|one| one["function"] == "shared").collect();
        assert!(!shared.is_empty() && shared.iter().all(|one| one["promise"] == "open"), "{name}: {all:#?}");
    }
    // The build script or a test has it under a name of its own, which is a link to ours
    for (name, other, link) in [("alone-link", "tests/it.rs", "tests/shared.rs"), ("alone-link-script", "build.rs", "shared.rs")] {
        let loud = if other == "build.rs" { test("mod shared;").replace("#[test] fn t()", "fn main()") } else { test("mod shared;") };
        let folder = Folder::with(name, &[("Cargo.toml", &*package(name, "[workspace]")), ("src/lib.rs", library), ("src/shared.rs", quiet), (other, &*loud)]);
        std::os::unix::fs::symlink(folder.0.join("src/shared.rs"), folder.0.join(link)).unwrap();
        let all = folder.all();
        let shared: Vec<_> = all.iter().filter(|one| one["function"] == "shared").collect();
        assert!(!shared.is_empty() && shared.iter().all(|one| one["promise"] != "kept"), "{name}: {all:#?}");
    }
    // Its own child, its own tests, and somebody who only says the file's name
    let files = [
        ("Cargo.toml", &*package("alone-child", "[workspace]")), ("src/lib.rs", "pub mod shared;\npub mod named;\npub fn hook() {}\n"), ("src/named.rs", &*quiet.replace("shared", "named")),
        ("src/shared/mod.rs", "mod child;\nfn own() {}\n// holds: uses nothing\npub fn shared() -> usize { own(); child::run(); vec![1].len() }\n#[cfg(test)] mod tests { use super::*; #[test] fn t() { shared(); } }\n"),
        ("src/shared/child.rs", "pub fn run() { super::own() }\n"), ("tests/it.rs", "#[path = \"../src/shared/mod.rs\"] mod shared;\n#[test] fn t() { shared::shared(); std::fs::read(\"src/named.rs\").unwrap(); }\n"),
    ];
    let all = Folder::of("alone-child", &files);
    assert!(["shared", "named"].iter().all(|name| all.iter().filter(|one| one["function"] == *name).all(|one| one["promise"] == "kept")), "{all:#?}");
}

/// `test` is in every test program and has some of the library's functions ready made, such as the one that drops what a scope of threads shares.
#[test]
fn a_thread_in_a_test_is_known() {
    let text = "// holds: uses threads, waits\nfn y_joined() -> u8 { std::thread::spawn(|| 3).join().unwrap() }\n// holds: uses threads\nfn w_joined() -> u8 { std::thread::spawn(|| 3).join().unwrap() }\n#[test] fn runs() { y_joined(); w_joined(); }\n";
    let all = Folder::of("thread-in-test", &[("Cargo.toml", &package("thread-in-test", "[workspace]")), ("src/main.rs", "fn main() {}\n"), ("tests/it.rs", text)]);
    let promise = |name: &str| all.iter().find(|one| one["function"] == name).unwrap()["promise"].clone();
    let lost = Lost::with("rust", "a_thread_in_a_test_is_known", version());
    assert!(lost.allows("y_joined", "kept", promise("y_joined").as_str().unwrap()) && promise("w_joined") != "kept", "{all:#?}");
}

/// The compiler gives the file a whole path here, and the copy with our marks has other places in it than the original.
#[test]
fn a_macro_says_the_same_call_twice_in_a_file_with_a_whole_path() {
    let text = "pub const fn days(m: usize /* holds: 1..=12 */) -> usize { m }
macro_rules! two { ($x:expr) => { $x + $x }; }
pub fn wrong() -> usize { two!(days(3)) + const { days(99) } }
pub fn right() -> usize { two!(days(3)) }
";
    let folder = Folder::new("whole-path");
    let (app, beside) = (folder.0.join("app"), folder.0.join("beside"));
    for (path, text) in [
        (folder.0.join("alone/one.rs"), text.to_string()), (app.join("Cargo.toml"), package("app", "[dependencies]\nbeside = { path = \"../beside\" }\n[workspace]")),
        (app.join("src/lib.rs"), "pub fn all() -> usize { beside::right() }\n".into()), (beside.join("Cargo.toml"), package("beside", "")), (beside.join("src/lib.rs"), text.to_string()),
    ] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::remove_file(folder.0.join("Cargo.toml")).unwrap();
    for path in [folder.0.join("alone/one.rs"), app] {
        let said = String::from_utf8(folder.holds().arg("check").arg(&path).output().unwrap().stdout).unwrap();
        let all: Vec<serde_json::Value> = said.lines().map(|one| serde_json::from_str(one).unwrap()).collect();
        let verdict = |name: &str| all.iter().find(|one| one["function"] == name).map(|one| one["types"][0]["verdict"].clone()).unwrap_or_default();
        assert!(verdict("wrong") == "unsure" && verdict("right") == "ok", "{said}");
    }
}

/// Whoever forgets `mod lost;` hears about it from both, also if the file comes later, and until it's in there.
#[test]
fn a_file_that_nothing_builds_is_told_by_serve_as_well() {
    use std::io::{BufRead, BufReader, Write};
    let folder = Folder::new("lost-file");
    folder.write("pub fn days(n: u8 /* holds: 1..=9 */) -> u8 { n }\n");
    let mut child = folder.holds().arg("serve").arg(&folder.0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut to, mut from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()).lines());
    let mut round = || from.by_ref().map(|one| serde_json::from_str::<serde_json::Value>(&one.unwrap()).unwrap()).take_while(|one| one["done"].is_null()).collect::<Vec<_>>();
    assert!(round().iter().all(|one| one["error"].is_null()));
    let lost = folder.0.join("src/lost.rs");
    std::fs::write(&lost, "// holds: gives 1..=3\npub fn lost() -> u8 { crate::days(77) }\n").unwrap();
    writeln!(to, "{}", lost.display()).unwrap();
    let said = round();
    assert!(said.iter().any(|one| one["file"] == "src/lost.rs" && one["error"].as_str().is_some_and(|one| one.contains("wasn't read"))), "{said:#?}");
    let checked = String::from_utf8(folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout).unwrap();
    assert_eq!(checked.matches("wasn't read").count(), 1, "{checked}");
    std::fs::create_dir_all(folder.0.join("tests")).unwrap();
    std::fs::write(folder.0.join("tests/other.rs"), "// holds: gives 1..=3\nfn other() -> u8 { 3 }\n#[test] fn t() { other(); }\n").unwrap();
    let below = String::from_utf8(folder.holds().arg("check").arg(folder.0.join("tests")).output().unwrap().stdout).unwrap();
    assert!(!below.contains("wasn't read") && below.contains("other"), "{below}");
    folder.write("mod lost;\npub fn days(n: u8 /* holds: 1..=9 */) -> u8 { n }\n");
    writeln!(to, "{}", folder.file().display()).unwrap();
    let said = round();
    assert!(said.iter().any(|one| one["function"] == "lost" && one["types"][0]["verdict"] == "mistake"), "{said:#?}");
    drop(to);
    child.wait().unwrap();
}

/// Nobody can look into the C code of `mimalloc`, but it gives memory and does nothing else. One of the project's own may count something that others read.
#[test]
fn values_with_another_allocator() {
    let head = "use std::alloc::{GlobalAlloc, Layout}; use std::cell::Cell;
thread_local! { static COUNT: Cell<u32> = const { Cell::new(0) }; }
";
    let library = "// holds: gives 1..=4
pub fn r_len(p: Box<u32>) -> usize { let a = vec![*p; 4]; a.len() }
// holds: gives 1..=3
pub fn m_len(p: Box<u32>) -> usize { let a = vec![*p; 4]; a.len() }
// holds: gives 0
pub fn count(one: &Cell<u32>) -> u32 { one.set(0); let a = Box::new(3); drop(a); one.get() }
pub fn main() { println!(\"{}\", COUNT.with(count)); }
";
    let of = |what: &str| format!("{what} unsafe impl GlobalAlloc for MiMalloc {{ unsafe fn alloc(&self, l: Layout) -> *mut u8 {{ GET }} unsafe fn dealloc(&self, p: *mut u8, l: Layout) {{ FREE }} }}\n");
    let c = of("extern \"C\" { fn mi_a(n: usize, a: usize) -> *mut u8; fn mi_f(p: *mut u8); } pub struct MiMalloc;").replace("GET", "mi_a(l.size(), l.align())").replace("FREE", "let _ = l; mi_f(p)");
    let own = of("struct MiMalloc;").replace("GET", "COUNT.set(COUNT.get() + 1); std::alloc::System.alloc(l)").replace("FREE", "std::alloc::System.dealloc(p, l)");
    let foreign = [
        ("Cargo.toml", package("plain-room", "[dependencies]\nmimalloc = { path = \"mimalloc\" }\n[workspace]")), ("src/lib.rs", format!("{head}#[global_allocator] static G: mimalloc::MiMalloc = mimalloc::MiMalloc;\n{library}")),
        ("mimalloc/.cargo-checksum.json", "{}".into()), ("mimalloc/Cargo.toml", package("mimalloc", "")), ("mimalloc/src/lib.rs", format!("use std::alloc::{{GlobalAlloc, Layout}};\n{c}")),
    ];
    let counted = [("Cargo.toml", package("counted-room", "[workspace]")), ("src/lib.rs", format!("{head}{own}#[global_allocator] static G: MiMalloc = MiMalloc;\n{library}"))];
    let answers = |name: &str, files: &[(&str, String)]| {
        let all = Folder::of(name, &files.iter().map(|one| (one.0, &*one.1)).collect::<Vec<_>>());
        ["r_len", "m_len", "count"].map(|name| all.iter().find(|one| one["function"] == name).unwrap()["types"][0]["verdict"].as_str().unwrap().to_string())
    };
    // Before 1.87, `count` is unsure with the usual one, too
    let usual = answers("usual-room", &[("Cargo.toml", package("usual-room", "[workspace]")), ("src/lib.rs", format!("{head}{library}"))]);
    assert!(usual[0] == "ok" && usual[1] == "mistake", "{usual:?}");
    assert_eq!(answers("plain-room", &foreign), usual);
    let counted = answers("counted-room", &counted);
    assert!(counted[1] != "ok" && counted[2] != "ok", "{counted:?}");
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
    let more = "\n[[example]]\nname = \"custom\"\npath = \"custom/ex.rs\"\nrequired-features = [\"more\"]\n[[bin]]\nname = \"extra\"\nrequired-features = [\"more\"]\n[[example]]\nname = \"parts\"\nrequired-features = [\"more\"]";
    let toml = package("called", "[workspace]\n[features]\nmore = []\n[[test]]\nname = \"odd\"\npath = \"odd/place.rs\"\n[[example]]\nname = \"left\"\nrequired-features = [\"more\"]") + more;
    let files = [
        ("custom/ex.rs", "fn main() { called::bounded(9); }\n"), ("src/bin/extra.rs", "fn main() { called::bounded(9); }\n"), ("examples/parts/main.rs", "mod helper;\nfn main() { helper::go(); }\n"), ("examples/parts/helper.rs", "pub fn go() { called::bounded(9); }\n"),
        ("src/no_target.rs", "pub fn go() { called::bounded(9); }\n"),
        ("examples/left.rs", "fn main() { called::bounded(9); called::other(9);\n called::bounded(8); let _: Vec<u8> = Vec::new(); }\n"), ("src/lib.rs", library), ("tests/it.rs", "#[test]\nfn m_test() { called::bounded(99); }\n"), ("tests/deep/main.rs", "mod helper;\n#[test]\nfn n_deep() { helper::m_helps(); }\n"),
        ("tests/deep/helper.rs", "use called::other as third;\npub fn m_helps() { third(5); }\n"), ("examples/ex.rs", "fn m_example() { called::nine!(); }\nfn main() { m_example(); }\n"),
        ("examples/right.rs", "fn r_example() -> u8 { called::bounded(4) }\nfn main() { r_example(); }\n"), ("odd/place.rs", "#[test]\nfn m_odd() { called::bounded(7); }\n"),
        ("examples/has_nothing.rs", "fn main() { std::fs::remove_file(\"a\").unwrap(); }\n"), ("tests/no_part.rs.txt", "called::bounded(99)"), ("ui/broken.rs", "fn no( { called::bounded(9) }\n"),
    ];
    let with_toml = |toml: &str| -> Vec<(String, String)> { files.iter().chain([&("Cargo.toml", toml)]).map(|one| (one.0.to_string(), one.1.to_string())).collect() };
    let of = |name: &str, all: &[(String, String)]| Folder::of(name, &all.iter().map(|one| (&*one.0, &*one.1)).collect::<Vec<_>>());
    let all = of("called", &with_toml(&toml));
    assert_eq!(all.iter().filter_map(is_right).filter(|is_right| *is_right).count(), 5, "{all:#?}");
    assert!(all.iter().all(|one| one["file"] != "examples/has_nothing.rs" && one["function"] != "main" || one["file"] == "examples/ex.rs" || one["file"] == "examples/right.rs"), "{all:#?}");
    // Nothing names these two, so the core says it, as in every language
    let is_nobodys = |file: &str| all.iter().any(|one| one["file"] == file && one["verdict"] == "unsure" && one["why"] == "this file wasn't read: it belongs to nothing that gets built here");
    assert!(["ui/broken.rs", "src/no_target.rs"].iter().all(|one| is_nobodys(one)), "{all:#?}");
    let is_left_out = |all: &[serde_json::Value], file: &str| all.iter().any(|one| one["file"] == file && one["verdict"] == "unsure" && one["why"] == "cargo doesn't build this file here");
    let is_left = |all: &[serde_json::Value]| ["examples/left.rs", "custom/ex.rs", "src/bin/extra.rs", "examples/parts/helper.rs"].iter().all(|one| is_left_out(all, one)) && !is_left_out(all, "src/no_target.rs");
    assert!(is_left(&all), "{all:#?}");
    let of_left: Vec<_> = all.iter().filter(|one| one["file"] == "examples/left.rs").map(|one| &one["what"]).collect();
    assert_eq!(of_left, ["calls bounded, other"]);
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
    let lost = Lost::with("rust", "what_a_macro_makes_stands_where_it_is_used", version());
    for name in ["src/lib.rs", "src/below.rs", "near/src/lib.rs"] {
        let text = std::fs::read_to_string(from.join(name)).unwrap();
        let done = folder.holds().current_dir(folder.0.join("made")).arg("check").arg(name).output().unwrap();
        for one in String::from_utf8(done.stdout).unwrap().lines() {
            let said: serde_json::Value = serde_json::from_str(one).unwrap();
            assert!((is_right(&said) != Some(false) || is_lost(&lost, name, &said)) && said["error"].is_null() == said["function"].is_string(), "{one}");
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

/// Whatever a macro does with a call or a function: each line with a mark says so, and nobody else says anything. A macro can drop what it gets, put it
/// under a `#[cfg(..)]`, write several functions anew, and write generic ones that nobody uses.
#[test]
fn what_a_macro_drops_or_writes_anew_isnt_silent() {
    let text = r#"
use std::sync::LazyLock;
pub struct Month(pub u8);
impl From<u8> for Month { fn from(x: u8 /* holds: 1..=12 */) -> Month { Month(x) } }
macro_rules! block { ($v:vis fn $n:ident($($i:tt)*) $(-> $t:ty)? $b:block) => { $v fn $n($($i)*) $(-> $t)? $b }; ($($t:tt)*) => { $($t)* } }
block! { pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month } }
block! {
pub fn direct(x: u8) -> u8 { days(x) } //? days mistake
}
block! {
pub fn fits() -> u8 { days(12) } //? days ok
}
macro_rules! make { ($m:ident, $v:vis fn $n:ident($($i:tt)*) -> $t:ty $b:block) => { pub mod $m { $v fn $n($($i)*) -> $t $b } } }
make! { a, pub fn weeks(m: u8 /* holds: 1..=12 */) -> u8 { m } }
make! { b, pub fn weeks(m: u8) -> u8 { m } }
pub fn both(x: u8) -> u8 { b::weeks(x)
    + a::weeks(x) } //? weeks mistake

macro_rules! off { () => {
    #[cfg(windows)] pub fn off() -> u8 { days(13) } //? days unsure
    #[cfg(windows)] pub fn several<A, B>(_: A, _: B) -> u8
    where
        A: Copy,
        B: Copy,
    {
        days(13) //? days unsure
    }
    #[cfg(windows)]
    #[inline]
    pub mod far { pub fn off() -> u8 {
        super::days(13) //? days unsure
    } }
} }
off!();
macro_rules! part { ($n:ident) => { pub fn $n() -> u8 {
    #[cfg(windows)] { return days(13) } //? days unsure
    #[cfg(unix)] { return days(3) }
} } }
part!(part_of); //? days ok
macro_rules! gone { ($($t:tt)*) => { 3 } }
macro_rules! left { ($e:expr) => { { #[cfg(windows)] $e; 3 } } }
macro_rules! either { ($e:expr) => { left!($e) } }
macro_rules! path { () => { $crate::days(3) } }
pub fn drops() -> (u8, &'static str) {
    let one = gone!(days(13));
    let two = left!(days(13)); //? days unsure
    let text = stringify!(days(13));
    let all = path!(); //? days ok
    let _ = (String::from("a"), either!(a::weeks(13)), either!(Vec::<u8>::from([13]))); //? weeks unsure
    (one + two + all, text)
}

macro_rules! own { () => {
    pub static A: LazyLock<u8> = LazyLock::new(|| days(3));
    pub fn beside() -> u8 { 3 }
    pub fn into<T>(_: T, x: u8) -> Month { x.into() }
    pub fn plain() -> Month { 5u8.into() }
} }
own!(); //? days ok, from ok, from unsure
macro_rules! named { ($n:ident) => { pub fn $n<T>(_: T) -> Vec<Month> { vec![13u8].into_iter().map(|x| x.into()).collect() } } }
named!(closure); //? from unsure
fn made<T: From<u8>>(x: u8) -> T { T::from(x) }
macro_rules! fixed { ($v:vis fn $n:ident($($i:tt)*) {}) => { $v fn $n($($i)*) -> u8 { 3 } } }
macro_rules! one { ($($t:tt)*) => { pub mod one { fixed! { $($t)* } } } }
macro_rules! two { ($($t:tt)*) => { pub mod two { fixed! { $($t)* } } } }
one! { pub fn same(m: u8 /* holds: 1..=12 */) {} }
two! { pub fn same(m: u8) {} }
pub fn either_way() -> u8 { one::same(13) } //? same mistake
pub struct Shop;
macro_rules! shop { ($v:vis fn $n:ident($($i:tt)*) $b:block) => { impl Shop { $v fn $n($($i)*) -> u8 $b } } }
shop! { pub fn hours(m: u8 /* holds: 1..=12 */) { m } }
shop! { pub fn asks(x: u8) { Shop::hours(x) } } //? hours mistake
shop! { pub fn knows() { Shop::hours(12) } } //? hours ok
macro_rules! chosen { () => { pub fn chosen<T>(_: T) -> Month { made::<Month>(13) } pub fn calm<T>(_: T) -> u32 { made::<u32>(13) } } }
chosen!(); //? from unsure
"#;
    let marked = text.lines().zip(1u64..).filter_map(|(one, line)| Some((one.split_once("//? ")?.1, line)));
    let marked: BTreeSet<(u64, String)> = marked.flat_map(|(all, line)| all.split(", ").map(move |one| (line, if one.contains(" is ") { one.into() } else { format!("calls {one}") }))).collect();
    let mut found = BTreeSet::new();
    for said in Folder::of("macros", &[("src/lib.rs", text)]) {
        for each in said["types"].as_array().into_iter().flatten().chain(said["what"].is_string().then_some(&said)) {
            found.insert((each["line"].as_u64().unwrap(), format!("{} {}", each["what"].as_str().unwrap(), each["verdict"].as_str().unwrap())));
        }
    }
    assert_eq!(found, marked);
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

/// Whatever `check` says of a folder, `serve` says as well: files that only get read if somebody names them, those that nobody reads, and other projects in there.
#[test]
fn serving_says_what_a_check_of_the_folder_says() {
    let folder = Folder::new("whole-serve");
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let own = package("tried", "[features]\nmore = []\n[dev-dependencies]\ntried = { path = \".\", features = [\"more\"] }\n[workspace]\n");
    let (seven, loud) = ("// holds: gives 1..=3\nfn seven() -> u8 { 7 }\n#[test] fn t() { seven(); }\n", "// holds: uses nothing\npub fn loud() { println!(\"!\") }\n");
    let write = |file: &str, text: &str| {
        let file = folder.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    };
    let root = folder.0.canonicalize().unwrap();
    let whole = |line: &str| {
        let mut one: serde_json::Value = serde_json::from_str(line).unwrap();
        let project = one.as_object_mut().unwrap().remove("project").map_or(root.clone(), |one| one.as_str().unwrap().into());
        one["file"] = project.join(one["file"].as_str().unwrap()).strip_prefix(&root).unwrap().to_str().unwrap().into();
        one.to_string()
    };
    let agrees = |listener: &Listener| {
        let said = folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout;
        let (mut right, mut has): (Vec<String>, Vec<String>) = (String::from_utf8(said).unwrap().lines().map(whole).collect(), listener.0.values().map(|one| whole(one)).collect());
        (right.sort(), has.sort());
        assert_eq!(has, right);
        has.concat()
    };
    write("Cargo.toml", &own);
    write("tests/it.rs", seven);
    let mut served = Served::new(&folder, "");
    let mut listener = Listener::default();
    listener.hear(served.answers());
    assert!(agrees(&listener).contains("whatever it gets"));
    // Each step: what gets written, or taken away, and what has to be there after it, or not
    let steps: [(&str, Option<&str>, &str, bool); 16] = [
        ("shared.rs", Some(loud), "this file wasn't read", true),
        ("src/shared.rs", Some("#[path = \"../shared.rs\"] mod shared;\n"), "shared.rs", true),
        ("src/lib.rs", Some("#[path = \"../shared.rs\"] pub mod shared;\n"), "this file wasn't read", false),
        ("tests/it.rs", Some("// holds: gives 1..=3\nfn seven( -> u8 { 7 }\n"), "tests/it.rs", true),
        ("tests/it.rs", Some(seven), "whatever it gets", true),
        ("tests/it.rs", None, "tests/it.rs", false),
        // Another project has the same file, and says something of its own about it
        ("apart/src/lib.rs", Some("#[path = \"../../shared.rs\"] pub mod shared;\n// holds: gives 1..=9\npub fn nine() -> u8 { 9 }\n"), "this file wasn't read", true),
        ("apart/Cargo.toml", Some("[package]\nname = \"apart\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), "nine", true),
        ("Cargo.toml", Some("[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\nmembers = [\"apart\"]\n"), "nine", true),
        ("Cargo.toml", Some("[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\nexclude = [\"apart\"]\n"), "nine", true),
        ("apart/src/lib.rs", None, "nine", false),
        ("one.c", Some("// holds: uses nothing\nint half(int x) { return x / 2; }\n"), "half", true),
        ("one.c", Some("int half(int x) { return x / 2; }\n"), "half", false),
        ("one.c", Some("// holds: uses nothing\nint half(int x { return x; }\n"), "one.c", true),
        ("one.c", None, "one.c", false),
        ("shared.rs", None, "loud", false),
    ];
    for (file, text, what, is_there) in steps {
        let path = match text {
            Some(text) => write(file, text),
            None => {
                let path = folder.0.join(file);
                std::fs::remove_file(&path).unwrap();
                path
            }
        };
        listener.hear(served.changed(&path));
        let all = agrees(&listener);
        assert_eq!(all.contains(what), is_there, "{file} {text:?}: {all}");
    }
    served.end();
}

/// The test has the library's file as well, so it may only name macros that mean the same there. Once the file with another `format!` is gone, they do.
#[test]
fn serving_forgets_the_macros_of_what_is_gone() {
    let shared = "// holds: uses nothing\npub fn shared(x: u8) -> String { format!(\"{x}\") }\n";
    let folder = Folder::with("forgets", &[
        ("Cargo.toml", &package("forgets", "[workspace]")), ("src/lib.rs", "mod own;\npub mod shared;\n"), ("src/shared.rs", shared), ("src/own.rs", "macro_rules! format { () => { () } }\npub fn own() { format!() }\n"),
        ("tests/it.rs", "#[path = \"../src/shared.rs\"] mod shared;\n#[test] fn t() { shared::shared(1); }\n"),
    ]);
    let mut served = Served::new(&folder, "");
    let mut listener = Listener::default();
    listener.hear(served.answers());
    // All answers about it have to say the same, and that it needs nothing
    let promises = |listener: &Listener| -> BTreeSet<String> {
        let all = listener.0.values().map(|one| serde_json::from_str::<serde_json::Value>(one).unwrap()).filter(|one| one["function"] == "shared");
        all.map(|one| if one["needs"] == serde_json::json!([]) { one["promise"].as_str().unwrap().into() } else { one.to_string() }).collect()
    };
    let lost = Lost::with("rust", "serving_forgets_the_macros_of_what_is_gone", version());
    assert!(!promises(&listener).contains("kept"));
    folder.write("pub mod shared;\n");
    listener.hear(served.changed(&folder.file()));
    let own = folder.0.join("src/own.rs");
    std::fs::remove_file(&own).unwrap();
    listener.hear(served.changed(&own));
    let said = promises(&listener);
    assert!(said.len() == 1 && said.iter().all(|one| lost.allows("shared", "kept", one)), "{:#?}", listener.0);
    served.end();
}

/// What calls `days` is only there in a debug build. So only that one would have to know which use it was, and then each function would be there twice, and
/// one of them wouldn't print.
#[test]
fn a_debug_build_puts_functions_where_the_other_one_does() {
    let folder = Folder::new("puts-functions");
    folder.write("pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month }\nmacro_rules! make { ($name:ident, $month:expr) => { pub fn $name(x: u8) -> u8 { #[cfg(debug_assertions)] { crate::days($month); println!(); } x } }; }\nmake!(good, 2);\nmake!(bad, 13);\n");
    let (all, _) = folder.check("");
    for name in ["good", "bad"] {
        let its: Vec<&String> = all.iter().filter(|one| one.contains(&format!("\"function\": \"{name}"))).collect();
        assert!(its.len() == 1 && its[0].contains("\"needs\": [\"prints\"]") && its[0].contains("\"unsure\""), "{all:#?}");
    }
}

/// Which use of a macro has written a function, only the compiler knows, and asking it takes longer than everything else. So that's only done if it changes what
/// somebody hears. Whenever a line comes or goes, `serve` has to say the same as whoever begins then.
#[test]
fn the_compiler_only_says_whose_macro_it_was_if_it_matters() {
    let made = "macro_rules! make { ($name:ident, $month:expr) => { pub mod $name { pub fn make() -> u8 { crate::days($month) } pub fn rest(x: u8) -> u8 { x / 2 } } }; }\nmake!(good, 2);\nmake!(bad, 13);\n";
    let with = |days: &str, more: &str| format!("{made}pub fn days(month: u8{days}) -> u8 {{ month }}\n{more}#[no_mangle] pub extern \"C\" fn of_c() -> u8 {{ 1 }}\ninclude!(\"more.rs\");\n");
    let limit = " /* holds: 1..=12 */";
    let folder = Folder::new("asks");
    // What the compiler has said is kept there, and each of these files is there until the same variant gets compiled again
    let said = || -> BTreeSet<(PathBuf, SystemTime)> {
        let is_its = |one: &PathBuf| std::fs::read(one.join("of")).is_ok_and(|one| one == folder.0.canonicalize().unwrap().as_os_str().as_encoded_bytes());
        let all = std::fs::read_dir(kept()).into_iter().flatten().map(|one| one.unwrap().path()).filter(is_its).flat_map(|one| files(&one));
        all.filter(|one| one.ends_with("origins")).map(|one| (one.clone(), one.metadata().unwrap().modified().unwrap())).collect()
    };
    let given = "macro_rules! each { ($(#[$more:meta])* $v:vis fn $name:ident() $body:block) => { $(#[$more])* $v fn $name() $body }; }\neach! {\n// holds: uses nothing\npub fn calm() {} }\neach! {\n// holds: uses nothing\npub fn loud() { println!() } }\n";
    // What nobody asks about, something in a macro that doesn't matter to anybody, the call that does, a promise of something that a macro gets, and back again.
    // If there's only one use, nobody has to ask either. Then there's a call out of a table, and only the compiler has seen its name there. And the last ones get to it
    // by something that has a name of its own. If a crate needed it when it was compiled the last time, it's asked together with the next build, before anybody knows whether that one does. For the compiler,
    // a file with limits and the same one without are two crates, and that counts for each of them: so it's asked for the third `with("", "")`, and for the one with a single use
    let out_of_table = "{ static ALL: [fn(u8) -> u8; 1] = [crate::days]; ALL[0]($month) }";
    let (handler, by_handler) = ("pub static HANDLER: fn(u8) -> u8 = days;\npub fn handler() -> fn(u8) -> u8 { HANDLER }\n", "crate::HANDLER($month)");
    let steps = [
        (with("", ""), false), (with("", "pub fn other(x: u8 /* holds: 1..=12 */) -> u8 { x }\npub fn calls() -> u8 { other(1) }\n"), false), (with(limit, ""), true), (with("", ""), false),
        (with("", given), true), (with(limit, given), true), (with("", ""), true), (with(limit, "").replace("make!(good, 2);", ""), true), (with(limit, ""), true),
        (with(limit, "").replace("crate::days($month)", out_of_table), true), (with("", handler).replace("crate::days($month)", by_handler), false),
        (with(limit, handler).replace("crate::days($month)", by_handler), true), (with(limit, handler).replace("crate::days($month)", "Some($month).map(crate::HANDLER).unwrap_or(0)"), true),
    ];
    folder.write(&steps[0].0);
    // No function: who listens hears about all files, and a check of one file says nothing about this one
    std::fs::write(folder.0.join("src/more.rs"), "pub const MORE: u8 = 1;\n").unwrap();
    let mut served = Served::new(&folder, "");
    let mut listener = Listener::default();
    listener.hear(served.answers());
    assert_eq!(said(), BTreeSet::new());
    for (text, wanted) in &steps {
        let before = said();
        folder.write(text);
        listener.hear(served.changed(&folder.file()));
        assert_eq!(said().difference(&before).count() > 0, *wanted, "{text}");
        listener.agrees_with(&folder);
        let lines: Vec<(u64, String)> = listener.0.values().flat_map(|one| {
            let said: serde_json::Value = serde_json::from_str(one).unwrap();
            said["types"].as_array().into_iter().flatten().filter(|one| one["what"] == "calls days").map(|one| (one["line"].as_u64().unwrap(), one["verdict"].as_str().unwrap().into())).collect::<Vec<_>>()
        }).collect();
        assert_eq!(lines.iter().any(|one| *one == (3, "mistake".into())), text.contains(&format!("month: u8{limit}")), "{text}: {lines:?}");
        assert!(!lines.iter().any(|one| one.0 == 2 && one.1 != "ok"), "{text}: {lines:?}");
        let promised = |name: &str| listener.0.values().find(|one| one.contains(&format!("\"{name}\""))).map(|one| one.contains("\"kept\""));
        assert_eq!((promised("calm"), promised("loud")), if text.contains(given) { (Some(true), Some(false)) } else { (None, None) }, "{text}");
    }
    served.end();
}

/// An ordinary library: it has a package, and an example, a test and a bench call both of them. These get compiled in a second pass, and the package has to be there for them as it was for the library. Also after an edit.
#[test]
fn examples_tests_and_benches_use_a_package_as_well() {
    let own = "pub fn find(b: &[u8]) -> Option<usize> { below::place(b, |one| one == b':') }\n// holds: uses nothing\npub fn has(b: &[u8]) -> bool { find(b).is_some() }\npub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\n";
    let below = "#[inline]\npub fn half(n: u8) -> u8 { n / 2 }\npub fn place(b: &[u8], is_it: impl Fn(u8) -> bool) -> Option<usize> { b.iter().position(|one| is_it(*one)) }\npub fn plain(n: u8) -> u8 { half(n) }\n";
    let folder = Folder::with("extras", &[
        ("Cargo.toml", "[package]\nname = \"extras\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nbelow = { path = \"below\" }\n[[bench]]\nname = \"speed\"\nharness = false\n[workspace]\n"), ("src/lib.rs", own),
        ("below/.cargo-checksum.json", "{}"), ("below/Cargo.toml", "[package]\nname = \"below\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("below/src/lib.rs", below),
        ("examples/show.rs", "// holds: uses nothing\nfn main() { let _ = extras::days(13); let _ = below::half(below::plain(4)); }\n"),
        ("tests/finds.rs", "fn pick() -> u8 { extras::days(4) }\n#[test]\nfn finds() { assert!(extras::has(b\"a:b\")); assert_eq!(pick(), below::half(8)); assert_eq!(below::place(b\"ab\", |one| one == b'b'), Some(1)); }\n"),
        ("benches/speed.rs", "// holds: uses prints\nfn main() { let _ = extras::days(0); println!(\"{:?}\", extras::find(&[below::half(9); 9])); }\n"),
    ]);
    let check = || {
        let out = folder.holds().args(["check", "--all", "--json"]).arg(&folder.0).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let first = check();
    assert!(first.0 == Some(1) && !first.1.contains("\"error\"") && !first.1.contains("doesn't compile"), "{first:?}");
    let about = |file: &str, what: &str| first.1.lines().any(|one| one.contains(&format!("\"file\": \"{file}\"")) && one.contains(what));
    for (file, what) in [("examples/show.rs", "\"verdict\": \"mistake\""), ("examples/show.rs", "\"promise\": \"kept\""), ("tests/finds.rs", "\"verdict\": \"ok\""), ("benches/speed.rs", "\"verdict\": \"mistake\""), ("benches/speed.rs", "\"promise\": \"kept\""), ("src/lib.rs", "\"promise\": \"kept\"")] {
        assert!(about(file, what), "{file} {what}: {}", first.1);
    }
    assert_eq!(check(), first);
    std::fs::write(folder.0.join("src/lib.rs"), own.replace("{ find(b).is_some() }", "{ println!(); find(b).is_some() }")).unwrap();
    let printing = check();
    assert!(printing.1.contains("\"promise\": \"broken\"") && !printing.1.contains("\"error\""), "{printing:?}");
    std::fs::write(folder.0.join("src/lib.rs"), own).unwrap();
    assert_eq!(check(), first);
}

/// The text of the project's own crates stays, because the compiler takes it for the next build, but packed. After an edit in one of several files, the answers are those of somebody who begins without anything, and a damaged one is made again.
#[test]
fn what_is_kept_of_our_own_text_is_packed() {
    let (one, other) = ("// holds: uses nothing\npub fn one() -> u8 { crate::other::two() }\n", "// holds: uses nothing\npub fn two() -> u8 { 2 }\npub fn three() -> u8 { 3 }\n");
    let folder = Folder::with("folded", &[
        ("Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n"), ("src/lib.rs", "pub mod one;\npub mod other;\n"), ("src/one.rs", one), ("src/other.rs", other),
    ]);
    let cache = |name: &str| {
        let cache = folder.0.join(name);
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("CACHEDIR.TAG"), "").unwrap();
        cache
    };
    let check = |cache: &Path| {
        let out = folder.holds().env("HOLDS_CACHE", cache).args(["check", "--json"]).arg(&folder.0).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let kept = cache("made");
    let texts = || {
        let all: Vec<PathBuf> = files(&kept).into_iter().filter(|one| ["ir", "inc"].iter().any(|part| one.iter().any(|name| name == *part))).collect();
        (all.iter().filter(|one| one.extension().is_some_and(|one| one == "ll")).count(), all.into_iter().filter(|one| one.to_str().unwrap().ends_with(".ll.zst")).collect::<Vec<_>>())
    };
    let first = check(&kept);
    assert!(first.0 == Some(0) && first.1.matches("\"kept\"").count() == 2, "{first:?}");
    let (left, packed) = texts();
    assert!(left == 0 && packed.iter().any(|one| one.iter().any(|one| one == "ir")) && packed.iter().any(|one| one.iter().any(|one| one == "inc")), "{left} {packed:?}");
    assert_eq!(check(&kept), first);
    // One file is new, and the compiler takes the text of the other one from what it has saved
    for (at, text) in [other.replace("{ 2 }", "{ println!(); 2 }"), other.into(), other.replace("{ 3 }", "{ println!(); 3 }")].iter().enumerate() {
        std::fs::write(folder.0.join("src/other.rs"), text).unwrap();
        let now = check(&kept);
        assert_eq!(now, check(&cache(&format!("fresh-{at}"))), "{at}");
        assert_eq!(now.1.matches("\"broken\"").count(), if at == 0 { 2 } else { 0 }, "{at} {now:?}");
        // If the date of a text has changed since the compiler wrote it, nothing gets packed in that run. That happens on GitHub's machines. The next one compiles the crate from nothing, with the same answers, and packs it
        if texts().0 > 0 {
            assert_eq!(check(&kept), now, "{at}");
        }
        assert_eq!(texts().0, 0, "{at} {now:?}");
    }
    let last = check(&kept);
    for one in texts().1 {
        let mut bytes = std::fs::read(&one).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 1;
        std::fs::write(one, bytes).unwrap();
    }
    assert_eq!(check(&kept), last);
    std::fs::write(folder.0.join("src/other.rs"), other).unwrap();
    assert_eq!(check(&kept), first);
}

/// What the compiler has written for somebody else's crate is read once, and then only a packed form of it stays. The answers are the same with it, and also if somebody has damaged it.
#[test]
fn what_others_wrote_is_kept_packed() {
    let below = "pub fn loud(x: u8) -> u8 { debug_assert!(x < 200); println!(\"{x}\"); x }\npub fn calm(x: u8) -> u8 { x / 2 }\n";
    let own = "// holds: uses nothing\npub fn one() -> u8 { below::calm(7) }\n// holds: uses nothing\npub fn two() -> u8 { below::loud(7) }\n";
    let folder = Folder::with("packed", &[
        ("Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nbelow = { path = \"below\" }\n[workspace]\n"), ("src/lib.rs", own),
        ("below/.cargo-checksum.json", "{}"), ("below/Cargo.toml", "[package]\nname = \"below\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("below/src/lib.rs", below),
    ]);
    let cache = folder.0.join("made");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("CACHEDIR.TAG"), "").unwrap();
    let of_below = || {
        let all: Vec<PathBuf> = files(&cache).into_iter().filter(|one| one.to_str().unwrap().contains("/ir/below-")).collect();
        (all.iter().filter(|one| one.extension().is_some_and(|one| one == "ll")).count(), all.into_iter().filter(|one| one.ends_with("pieces")).collect::<Vec<_>>())
    };
    let check = || {
        let out = folder.holds().env("HOLDS_CACHE", &cache).args(["check", "--json"]).arg(folder.0.join("src/lib.rs")).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let first = check();
    assert!(first.1.contains("\"kept\"") && first.1.contains("\"broken\"") && first.0 == Some(1), "{first:?}");
    let (left, packed) = of_below();
    assert!(left == 0 && packed.len() == 2, "{left} {packed:?}");
    assert_eq!(check(), first);
    for one in &packed {
        let mut bytes = std::fs::read(one).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 1;
        std::fs::write(one, bytes).unwrap();
    }
    assert_eq!(check(), first);
    std::fs::write(&packed[0], "").unwrap();
    assert_eq!(check(), first);
    assert_eq!(of_below().0, 0);
}

/// Some build scripts ask the compiler what it can do, and cargo hands them our program for that. With a wrong answer the project becomes another one, and with none
/// there's no project at all. Everybody who uses `chrono` or `num-traits` has such a build script.
#[test]
fn a_build_script_gets_its_real_answer() {
    let build = r#"use std::io::Write;
use std::process::{Command, Stdio};
fn works(name: &str, text: &str, has_file: bool) -> bool {
    let (rustc, out) = (std::env::var("RUSTC").unwrap(), std::env::var("OUT_DIR").unwrap());
    let all: Vec<String> = std::env::var("RUSTC_WRAPPER").into_iter().filter(|one| !one.is_empty()).chain([rustc]).collect();
    let mut command = Command::new(&all[0]);
    command.args(&all[1..]).args(["--crate-name", name, "--crate-type=lib", "--emit=metadata", "--out-dir", &out]).stdin(Stdio::piped()).stderr(Stdio::null());
    if has_file {
        let file = format!("{out}/{name}.rs");
        std::fs::write(&file, text).unwrap();
        command.arg(file);
    } else {
        command.arg("-");
    }
    let mut child = command.spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(text.as_bytes());
    child.wait().unwrap().success()
}
fn main() {
    for (name, text) in [("good", "pub fn f() {}"), ("bad", "pub fn f() -> u8 {}")] {
        for (kind, has_file) in [("text", false), ("file", true)] {
            println!("cargo:rustc-check-cfg=cfg({name}_{kind})");
            if works(&format!("{name}_{kind}"), text, has_file) {
                println!("cargo:rustc-cfg={name}_{kind}");
            }
        }
    }
}
"#;
    // Each of these prints if the answer is wrong, and the last one if it's right
    let own = |name: &str, when: &str| format!("// holds: uses nothing\npub fn {name}() {{\n    #[cfg({when})]\n    println!();\n}}\n");
    let text = [own("good_text", "not(good_text)"), own("good_file", "not(good_file)"), own("bad_text", "bad_text"), own("bad_file", "bad_file"), own("told", "good_text")].concat();
    let all = Folder::of("probes", &[("build.rs", build), ("src/lib.rs", &text)]);
    let promised: Vec<(&str, &str)> = all.iter().filter_map(|one| Some((one["function"].as_str()?, one["promise"].as_str()?))).collect();
    assert_eq!(promised, [("good_text", "kept"), ("good_file", "kept"), ("bad_text", "kept"), ("bad_file", "kept"), ("told", "broken")], "{all:?}");
    assert!(all.iter().all(|one| !one["function"].is_null()), "{all:?}");
}

/// Some build scripts build something small with a cargo of their own, in a folder of their own, such as the one of `stdbuf` in uutils/coreutils. What we tell cargo about folders isn't meant for that one: it waited for the
/// folder that ours had locked, so ours waited for itself, and after ten minutes nobody knew anything.
#[test]
fn a_build_script_may_run_a_cargo_of_its_own() {
    let build = r#"fn main() {
    println!("cargo:rustc-check-cfg=cfg(built)");
    let out = format!("{}/inner-build", std::env::var("OUT_DIR").unwrap());
    let done = std::process::Command::new(std::env::var("CARGO").unwrap()).args(["build", "--offline", "--release", "--target-dir", &out]).current_dir("inner").status().unwrap();
    if done.success() && std::path::Path::new(&out).join("release/libinner.rlib").is_file() {
        println!("cargo:rustc-cfg=built");
    }
}
"#;
    let own = |name: &str, when: &str| format!("// holds: uses nothing\npub fn {name}() {{\n    #[cfg({when})]\n    println!();\n}}\n");
    let toml = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
    let inner = "// holds: uses nothing\npub fn inner() { println!(); }\n";
    let folder = Folder::with("cargo-in-cargo", &[("Cargo.toml", &toml("outer")), ("build.rs", build), ("src/lib.rs", &[own("built", "not(built)"), own("told", "built")].concat()), ("inner/Cargo.toml", &toml("inner")), ("inner/src/lib.rs", inner)]);
    let mut child = folder.holds().args(["check", "--json"]).arg(folder.0.join("src/lib.rs")).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let begun = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if begun.elapsed() > std::time::Duration::from_secs(240) {
            let _ = child.kill();
            panic!("it waits for itself");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let said = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    let all: Vec<serde_json::Value> = said.lines().map(|one| serde_json::from_str(one).unwrap()).collect();
    let promised: Vec<(&str, &str)> = all.iter().filter_map(|one| Some((one["function"].as_str()?, one["promise"].as_str()?))).collect();
    // What the inner one has built isn't a part of this project
    assert_eq!(promised, [("built", "kept"), ("told", "broken")], "{said}");
}

/// What the compiler has read the last time says nothing about now, if it doesn't get that far.
#[test]
fn an_old_list_hides_no_mistake() {
    let toml = "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let (reads, fine) = ("// holds: uses nothing\npub fn f() -> u8 { let _ = option_env!(\"MYV\"); 1 }\n", "// holds: uses nothing\npub fn f() -> u8 { 1 }\n");
    let broken = "// holds: uses nothing\npub fn f( {\n";
    let files = [("Cargo.toml", toml), (".cargo/config.toml", "[env]\nMYV = \"1\"\n"), ("src/lib.rs", reads)];
    let (sets, open) = ("sets `MYV`", "unclosed delimiter");
    asked_inside("old-list", &files, "", &[
        ("", None, sets, true), ("src/lib.rs", Some(broken), open, true), ("src/lib.rs", Some(broken), sets, false), ("src/lib.rs", Some(reads), sets, true), ("src/lib.rs", Some(reads), open, false),
        ("src/lib.rs", Some(fine), "\"kept\"", true), ("src/lib.rs", Some(fine), sets, false),
    ], None);
}

/// What a macro writes has the text of that macro. If nobody asks the compiler where the macro is used, it stands there, and maybe nobody ever looks at that: it's in another crate, or
/// in another file than the one that somebody asks about. Each of these is a project of its own, because one reason to ask is enough for everything in a crate.
#[test]
fn what_a_macro_writes_is_never_silent() {
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let (top, own) = ("[workspace]\nmembers = [\"app\", \"far\"]\nresolver = \"2\"\n", package("app", "[dependencies]\nfar = { path = \"../far\" }\n"));
    let make = |text: &str| format!("#[macro_export]\nmacro_rules! make {{ ($name:ident, $value:expr) => {{ {text} }}; }}\n");
    let days = "pub const fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\npub static HANDLER: fn(u8) -> u8 = days;\n";
    let (uses, by_handler) = (|path: &str| format!("{path}make!(good, 3);\n{path}make!(bad, 13);\n"), "pub fn $name() -> u8 { crate::HANDLER($value) }");
    // The crate `far`, what `app` has in `lib.rs` and in `user.rs`, and the lines that count in the one of these that has the uses
    let limits = [(1, "ok"), (2, "mistake")];
    let quiet = "far::make!(good, false);\nfar::make!(bad, true);\n";
    let inside = |how: &str| format!("pub mod user;\n{days}pub mod here {{\n{}{} }}\n", make(&format!("pub mod $name {{ pub fn make() -> u8 {{ {how} }} }}")).replace("#[macro_export]\n", ""), uses(""));
    let all = [
        (make(by_handler), format!("pub mod user;\n{days}"), uses("far::"), "user.rs", limits),
        (make("pub fn $name() -> u8 { far::HANDLER($value) }") + days, "pub mod user;\n".into(), uses("far::"), "user.rs", limits),
        (make("pub fn $name() -> u8 { if $value { println!(); } 1 }"), "pub mod user;\n".into(), quiet.into(), "user.rs", [(1, ""), (2, "prints")]),
        (String::new(), format!("{}pub mod user;\n{days}", make(by_handler).replace("#[macro_export]\n", "")), uses(""), "user.rs", limits),
        (String::new(), format!("{}pub mod user;\n", make("pub fn $name() -> u8 { if $value { println!(); } 1 }")), quiet.replace("far::", ""), "user.rs", [(1, ""), (2, "prints")]),
        // A name of C's doesn't say where it comes from
        (make(&format!("#[no_mangle] {}", by_handler.replace("fn", "extern \"C\" fn"))), format!("pub mod user;\n{days}"), uses("far::"), "user.rs", limits),
        (String::new(), format!("{}pub mod user;\n{days}", make(&format!("#[no_mangle] {}", by_handler.replace("fn", "extern \"C\" fn"))).replace("#[macro_export]\n", "")), uses(""), "user.rs", limits),
        (String::new(), format!("{}{days}include!(\"user.rs\");\n", make(by_handler).replace("#[macro_export]\n", "")), uses(""), "user.rs", limits),
        // Visible all the time, but each use has its own answer
        (String::new(), inside("crate::HANDLER($value)"), String::new(), "lib.rs", [(6, "ok"), (7, "mistake")]),
        (days.into(), inside("far::HANDLER($value)"), String::new(), "lib.rs", [(6, "ok"), (7, "mistake")]),
        // The compiler computes this one itself, and the function doesn't say any more that it has called somebody
        (String::new(), inside("const { crate::days($value) }"), String::new(), "lib.rs", [(6, "unsure"), (7, "unsure")]),
    ];
    for (number, (far, lib, user, asked, wanted)) in all.iter().enumerate() {
        let files = [("Cargo.toml", top), ("far/Cargo.toml", &package("far", "")), ("far/src/lib.rs", far), ("app/Cargo.toml", &own), ("app/src/lib.rs", lib), ("app/src/user.rs", user)];
        let folder = Folder::with(&format!("macro-far-{number}"), &files);
        for (what, at) in [("one file", format!("app/src/{asked}")), ("all", String::new())] {
            let out = folder.holds().args(["check", "--all", "--json"]).arg(folder.0.join(at)).output().unwrap().stdout;
            let said: Vec<serde_json::Value> = String::from_utf8(out).unwrap().lines().map(|one| serde_json::from_str(one).unwrap()).collect();
            let about = said.iter().filter(|one| one["file"].as_str().unwrap().ends_with(asked) && one["function"].as_str().is_some_and(|one| one != "days"));
            let found: Vec<(u64, String)> = about.map(|one| (one["first"].as_u64().unwrap(), one["types"][0]["verdict"].as_str().or(one["needs"][0].as_str()).unwrap_or("").into())).collect();
            assert_eq!(found, wanted.map(|one| (one.0, one.1.to_string())), "{number}, {what}: {said:#?}");
        }
    }
    // `include!` takes files with any name
    let lib = format!("{}{days}include!(\"user.inc\");\n", make(by_handler).replace("#[macro_export]\n", ""));
    let said = Folder::of("macro-any-name", &[("Cargo.toml", &*package("p", "")), ("src/lib.rs", &lib), ("src/user.inc", &uses(""))]);
    assert!(said.iter().any(|one| one["file"] == "src/user.inc" && one["first"] == 2 && one["types"][0]["verdict"] == "mistake"), "{said:#?}");
    // The same for whoever listens, also if only the macro has changed
    let (lib, more) = (format!("#[macro_use]\nmod macs;\npub mod user;\n{days}"), make(by_handler).replace("#[macro_export]\n", ""));
    let fine = more.replace("$value)", "$value / 2)");
    let files = [("Cargo.toml", &*package("p", "")), ("src/lib.rs", &lib), ("src/macs.rs", &more), ("src/user/mod.rs", &uses(""))];
    asked_inside("macro-listen", &files, "src/user", &[("", None, "mistake", true), ("src/macs.rs", Some(&fine), "mistake", false), ("src/macs.rs", Some(&fine), "\"bad\"", true), ("src/macs.rs", Some(&more), "mistake", true)], None);
}

/// A bit of C or F# in a project of another language is a part of that one's build, and nobody else knows how it's made. So nobody has asked about it, until somebody writes a `holds:` in there or names it.
#[test]
fn a_bit_of_another_language() {
    let (rust, tool) = ("// holds: uses nothing\npub fn pure(x: u8) -> u8 { x }\n", "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net9.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"Gone.fs\" /></ItemGroup></Project>");
    // `build.rs` says what this is, and the other one is only there for a test
    let (magic, sample) = ("int magic(void) { return MY_MAGIC; }\n", "#include \"nowhere.h\"\nint sample(void) { return 1; }\n");
    let of = |name: &str, files: &[(&str, &str)], has_rust: bool| {
        let folder = Folder::with(name, files);
        if !has_rust {
            std::fs::remove_file(folder.0.join("Cargo.toml")).unwrap();
        }
        folder
    };
    let said = |folder: &Folder, at: &str| {
        let done = folder.holds().arg("check").arg(folder.0.join(at)).output().unwrap();
        (String::from_utf8(done.stdout).unwrap(), done.status.code().unwrap())
    };
    let files = [("src/lib.rs", rust), ("src/ffi.c", magic), ("src/fixtures/sample.c", sample), ("Tool.fsproj", tool), ("csrc/src/own.c", magic)];
    let folder = of("a-bit", &files, true);
    for at in ["", "src"] {
        let (lines, number) = said(&folder, at);
        assert!(lines.lines().count() == 1 && lines.contains("\"pure\"") && number == 0, "{at}: {number} {lines}");
    }
    let mut served = Served::new(&folder, "");
    let first = served.answers();
    assert!(first.len() == 1 && first[0].contains("\"pure\""), "{first:?}");
    // Somebody names them: then it's said what's wrong with them
    for (at, file) in [("src/ffi.c", "ffi.c"), ("csrc", "own.c"), ("src/fixtures/sample.c", "sample.c")] {
        let (lines, number) = said(&folder, at);
        assert!(lines.contains(file) && number == 3, "{at}: {number} {lines}");
    }
    // And with a line in one of them, nothing about that language is silent any more
    let lined = format!("// holds: uses nothing\n{magic}");
    std::fs::write(folder.0.join("src/ffi.c"), &lined).unwrap();
    let (lines, number) = said(&folder, "");
    assert!(lines.contains("\"pure\"") && lines.contains("src/ffi.c") && !lines.contains("Tool.fsproj") && number == 3, "{number} {lines}");
    let new = served.changed(&folder.0.join("src/ffi.c")).concat();
    assert!(new.contains("src/ffi.c") && !new.contains("Tool.fsproj"), "{new}");
    served.end();
    std::fs::write(folder.0.join("src/ffi.c"), magic).unwrap();
    std::fs::write(folder.0.join("Gone.fs"), "module Gone\n// holds: uses nothing\nlet broken (a: int) : int = a +\n").unwrap();
    let (lines, number) = said(&folder, "");
    assert!(lines.contains("\"pure\"") && lines.contains("Gone.fs") && !lines.contains("ffi.c") && number == 3, "{number} {lines}");
    // The other way round, and without Rust: whoever has the most files here is the one that builds
    let (many, one) = ([("a.fs", "module A\n"), ("b.fs", "module B\n")], tool.replace("Gone.fs", "a.fs"));
    let (lines, _) = said(&of("a-bit-of-c", &[many[0], many[1], ("Tool.fsproj", &one), ("src/ffi.c", magic)], false), "");
    assert!(!lines.contains("ffi.c"), "{lines}");
    let (lines, number) = said(&of("a-bit-of-fsharp", &[("src/ffi.c", magic), ("src/more.c", magic), ("Tool.fsproj", tool)], false), "");
    assert!(lines.contains("src/ffi.c") && !lines.contains("Tool.fsproj") && number == 3, "{number} {lines}");
    // Alone it stays what it was, with no line anywhere
    let (lines, number) = said(&of("only-c", &[("src/ffi.c", magic)], false), "");
    assert!(lines.contains("src/ffi.c") && number == 3, "{number} {lines}");
    let (lines, number) = said(&of("only-fsharp", &[("Tool.fsproj", tool)], false), "");
    assert!(lines.contains("Tool.fsproj") && number == 3, "{number} {lines}");
}

/// Whoever serves one package of several puts its folder in front of each name, and has to find the file there. What lies outside of it says where its own name begins.
#[test]
fn a_served_package_names_its_files_from_there() {
    let package = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    let fine = "// holds: uses nothing\npub fn fine(x: u8) -> u8 { x }\n";
    let files = [("Cargo.toml", "[workspace]\nmembers = [\"a \\u00e9\", \"b\"]\nresolver = \"2\"\n"), ("a \u{e9}/Cargo.toml", &*package("a")), ("a \u{e9}/src/lib.rs", fine), ("b/Cargo.toml", &*package("b")), ("b/src/lib.rs", fine)];
    let folder = Folder::with("served-package", &files);
    let own = folder.0.join("a \u{e9}");
    let mut child = folder.holds().arg("serve").arg(&own).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut served = Served { to: child.stdin.take().unwrap(), from: BufReader::new(child.stdout.take().unwrap()), child };
    let there = |lines: Vec<String>| lines.iter().map(|one| {
        let one: serde_json::Value = serde_json::from_str(one).unwrap();
        let (base, file) = (one["project"].as_str().map_or(own.clone(), PathBuf::from), one["file"].as_str().unwrap().to_string());
        assert!(base.join(&file).is_file(), "{one}");
        (file, one["promise"].as_str().map(String::from), one.get("gone").is_some())
    }).collect::<Vec<_>>();
    let kept = |promise: &str, gone: bool| ("src/lib.rs".to_string(), (!gone).then(|| promise.to_string()), gone);
    assert_eq!(there(served.answers()), [kept("kept", false)]);
    std::fs::write(own.join("src/lib.rs"), fine.replace("{ x }", "{ println!(\"!\"); x }")).unwrap();
    assert_eq!(there(served.changed(&own.join("src/lib.rs"))), [kept("broken", false)]);
    std::fs::write(own.join("src/lib.rs"), "").unwrap();
    assert_eq!(there(served.changed(&own.join("src/lib.rs"))), [kept("", true)]);
    // This one isn't below the folder
    std::fs::write(folder.0.join("Cargo.toml"), "[workspace\n").unwrap();
    there(served.changed(&folder.0.join("Cargo.toml")));
    served.end();
}

/// Somebody may only ask about a folder inside of a project, or about one package of several. `check` and `serve` have to agree on whose it is, and on everything that they say about it.
/// `at` is that folder. After each step: does somebody say this about it?
fn asked_inside(name: &str, files: &[(&str, &str)], at: &str, steps: &[(&str, Option<&str>, &str, bool)], path: Option<&str>) {
    if ["calls-java", "second-look", "links-java", "no-jdk"].contains(&name) {
        return; // That language isn't in this version yet
    }
    let folder = Folder::new(name);
    std::fs::remove_file(folder.0.join("Cargo.toml")).unwrap();
    std::fs::remove_dir_all(folder.0.join("src")).unwrap();
    let write = |file: &str, text: Option<&str>| {
        let file = folder.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        match text {
            Some(text) if text.starts_with("-> ") => std::os::unix::fs::symlink(&text[3..], &file).unwrap(),
            Some(text) => std::fs::write(&file, text).unwrap(),
            None => std::fs::remove_file(&file).unwrap(),
        }
        file
    };
    files.iter().for_each(|one| _ = write(one.0, Some(one.1)));
    let asked = folder.0.join(at);
    // `check` names a file as its project does, and `serve` from the folder that it's here for. So it's the whole path that has to be the same
    let whole = |line: &str, from: &Path| {
        let mut one: serde_json::Value = serde_json::from_str(line).unwrap();
        let project = one.as_object_mut().unwrap().remove("project").map_or(from.to_path_buf(), |one| one.as_str().unwrap().into());
        one["file"] = project.canonicalize().unwrap().join(one["file"].as_str().unwrap()).display().to_string().into();
        one.to_string()
    };
    let start = |what: &str| {
        let mut command = folder.holds();
        command.arg(what).arg(&asked);
        if let Some(path) = path {
            command.env("PATH", folder.0.join(path)).env_remove("JAVA_HOME");
        }
        command
    };
    let mut child = start("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut served = Served { to: child.stdin.take().unwrap(), from: BufReader::new(child.stdout.take().unwrap()), child };
    let mut listener = Listener::default();
    let mut agrees = |new: Vec<String>, what: &str, is_there: bool| {
        listener.hear(new);
        let said = String::from_utf8(start("check").output().unwrap().stdout).unwrap();
        let mut has: Vec<String> = listener.0.values().map(|one| whole(one, &asked)).collect();
        // The project is that folder, or the one around it
        let same = |line: &str| [&asked, &folder.0].map(|from| whole(line, from)).into_iter().find(|one| has.contains(one)).unwrap_or(line.into());
        let mut right: Vec<String> = said.lines().map(same).collect();
        (has.sort(), right.sort());
        assert_eq!(has, right, "{name}");
        assert_eq!(said.contains(what), is_there, "{name}: {what} in {said}");
    };
    let first = served.answers();
    agrees(first, steps[0].2, steps[0].3);
    for (file, text, what, is_there) in &steps[1..] {
        let new = served.changed(&write(file, *text));
        agrees(new, what, *is_there);
    }
    served.end();
}

#[test]
fn asking_about_a_folder_inside() {
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let (own, days, fine) = (package("tried", ""), "pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\n", "// holds: uses nothing\npub fn fine() {}\n");
    // The line that `b.rs` doesn't fit stands further above, and nobody there has said that it's Java, although it lies in `src`
    let top = format!("pub mod sub;\n{days}");
    let files = [("Cargo.toml", &*own), ("src/lib.rs", &*top), ("src/sub/mod.rs", "pub mod a;\npub mod b;\n"), ("src/sub/a.rs", fine), ("src/sub/b.rs", "pub fn bad() -> u8 { crate::days(13) }\n")];
    let steps = [("", None, "fine", true), ("src/sub/a.rs", Some("pub fn fine() {}\n"), "mistake", true), ("src/sub/b.rs", Some("pub fn bad() -> u8 { crate::days(12) }\n"), "mistake", false), ("src/sub/a.rs", Some(fine), "no Java", false), ("src/lib.rs", Some("pub mod sub;\n"), "fine", true)];
    asked_inside("inside", &files, "src/sub", &steps, None);
    // Nothing in there has a line at first
    let files = [files[0], files[1], files[2], ("src/sub/a.rs", "pub fn fine() {}\n"), files[4]];
    asked_inside("inside-quiet", &files, "src/sub", &[("", None, "mistake", true), ("src/sub/a.rs", Some(fine), "fine", true)], None);
    // No source file at all in there, and then one that nobody builds
    let quiet = [files[0], files[1], files[2], ("none/a.txt", "holds: nothing that anybody here reads"), files[4]];
    asked_inside("inside-none", &quiet, "none", &[("", None, "file", false), ("none/a.rs", Some(fine), "this file wasn't read", true), ("none/a.rs", None, "file", false)], None);
    // One package of a workspace: nothing about the other one, whatever it calls there
    let (a, b) = (package("a", "[dependencies]\nb = { path = \"../b\" }\n"), package("b", ""));
    let files = [("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n"), ("a/Cargo.toml", &*a), ("a/src/lib.rs", "// holds: uses nothing\npub fn f() -> u8 { b::days(13) }\n"), ("b/Cargo.toml", &*b), ("b/src/lib.rs", days)];
    asked_inside("member", &files, "a", &[("", None, "\"days\"", false), ("a/src/lib.rs", Some("// holds: uses nothing\npub fn f() -> u8 { b::days(12) }\n"), "\"days\"", false), ("b/src/lib.rs", Some("pub fn days(m: u8) -> u8 { m }\n// holds: uses nothing\npub fn other() {}\n"), "other", false)], None);
    let files = [("src/a.c", "// holds: uses nothing\nint f(void) { return 1; }\n"), ("src/deep/b.c", "// holds: uses nothing\nint g(void) { return 1; }\n")];
    asked_inside("inside-c", &files, "src", &[("", None, "no Java", false), ("src/deep/b.c", None, "\"f\"", true)], None);
    asked_inside("inside-c-deep", &files, "src/deep", &[("", None, "\"g\"", true), ("src/deep/b.c", Some("int h(void) { return 1; }\n"), "\"f\"", false)], None);
}

/// While another cargo runs, this one says that it's waiting. That's no reason for anything.
#[test]
fn another_cargo_is_no_reason() {
    let folder = Folder::new("two-cargos");
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nkept = { path = \"kept\" }\n").unwrap();
    std::fs::create_dir_all(folder.0.join("kept/src")).unwrap();
    std::fs::write(folder.0.join("kept/Cargo.toml"), "[package]\nname = \"kept\"\nversion = \"0.1.0\"\nversion = \"0.1.0\"\n").unwrap();
    std::fs::write(folder.0.join("kept/src/lib.rs"), "").unwrap();
    // A home of its own, so nobody else has to wait
    let home = folder.0.join("made");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("CACHEDIR.TAG"), "").unwrap();
    let said = |is_held: bool| {
        let mut other = is_held.then(|| {
            let mut other = Command::new("flock").arg(home.join(".package-cache")).args(["sh", "-c", "echo; sleep 2"]).stdout(Stdio::piped()).spawn().unwrap();
            BufReader::new(other.stdout.take().unwrap()).read_line(&mut String::new()).unwrap();
            other
        });
        let out = folder.holds().arg("check").arg(&folder.0).env("CARGO_HOME", &home).env("HOLDS_CACHE", home.join(format!("cache-{is_held}"))).output().unwrap().stdout;
        let _ = other.as_mut().map(|one| one.wait());
        String::from_utf8(out).unwrap()
    };
    let alone = said(false);
    assert!(alone.contains("nothing was compiled here: duplicate key"), "{alone}");
    assert_eq!(alone, said(true));
}

/// A file without a `holds:` can still break the limit of a function that it calls. If somebody can read it, there's a real answer, and otherwise each such call is `unsure`.
#[test]
fn whoever_calls_something_with_a_limit_gets_looked_at() {
    let toml = "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let month = "int month(int m /* holds: 1..=12 */) { return m; }\n";
    let (wrong, broken, right) = ("int month(int);\nint h(void) { return month(13); }\n", "int month(int);\nint h(void) { return month(13) }\n", "int month(int);\nint h(void) { return 13; }\n");
    let says = |file: &str| format!("\"file\": \"{file}\", \"function\": null, \"line\": 2, \"what\": \"calls month\", \"verdict\": \"unsure\"");
    // Two programs with an `h` each, so nobody reads these files together
    let files = [("a.c", month), ("b.c", wrong), ("c.c", "int h(void) { return 1; }\n")];
    let lone = says("b.c");
    // Its own `month` is another one. And without the second `h`, it's one project
    let own = "static int month(int m) { return m; }\nint h(void) { return month(13); }\n";
    asked_inside("calls-c", &files, "", &[("", None, &lone, true), ("b.c", Some(broken), &lone, true), ("b.c", Some(right), "b.c", false), ("b.c", Some(own), "b.c", false), ("b.c", Some(wrong), &lone, true), ("c.c", None, "mistake", true)], None);
    let files = [("Cargo.toml", toml), ("src/lib.rs", "pub fn month(m: u8 /* holds: 1..=12 */) -> u8 { m }\n"), ("src/lost.rs", "pub fn f() {\n    crate::month(13); }\n")];
    let lost = says("src/lost.rs");
    asked_inside("calls-rust", &files, "", &[("", None, &lost, true), ("src/lib.rs", Some("pub mod lost;\npub fn month(m: u8 /* holds: 1..=12 */) -> u8 { m }\n"), "mistake", true), ("src/lib.rs", Some("pub fn month(m: u8) -> u8 { m }\n// holds: uses nothing\npub fn g() {}\n"), "lost.rs", false)], None);
    let pom = "<project><modelVersion>4.0.0</modelVersion><groupId>g</groupId><artifactId>a</artifactId><version>1</version></project>\n";
    let test = |what: &str| format!("public class U {{\n  static int u() {{ return {what}; }}\n}}\n");
    let (wrong, broken, right) = (test("A.month(13)"), test("A.month(13) + no()"), test("A.month(12)"));
    let files = [("pom.xml", pom), ("src/main/java/A.java", "public class A {\n  static int month(int m /* holds: 1..=12 */) { return m; }\n}\n"), ("src/test/java/U.java", &*wrong)];
    let (path, why) = ("src/test/java/U.java", "this file can't be read: cannot find symbol");
    asked_inside("calls-java", &files, "", &[("", None, "mistake", true), (path, Some(&*broken), why, true), (path, Some(&*right), "\"ok\"", true), (path, Some(&*wrong), "mistake", true)], None);
    let project = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"A.fs\" /></ItemGroup></Project>\n";
    let files = [("P.fsproj", project), ("A.fs", "module A\nlet month (m: int) (* holds: 1..=12 *) = m\n"), ("B.fs", "module B\nlet h () = A.month 13\n")];
    asked_inside("calls-fsharp", &files, "", &[("", None, &says("B.fs"), true), ("B.fs", Some("module B\nlet h () = 13 // month\n"), "B.fs", false)], None);
}

/// Somebody may have put a file with limits where only a second look gets to, such as Java's tests. Whoever calls something in there counts just as much.
#[test]
fn a_limit_that_only_the_second_look_finds() {
    let pom = "<project><modelVersion>4.0.0</modelVersion><groupId>g</groupId><artifactId>a</artifactId><version>1</version></project>\n";
    let test = |month: u8| format!("public class TestBad {{\n  static int bad() {{ return Helper.month({month}); }}\n}}\n");
    let app = "public class App {\n  // holds: uses nothing\n  static int ok() { return 1; }\n}\n";
    let files = [("pom.xml", pom), ("src/main/java/App.java", app), ("src/test/java/Helper.java", "public class Helper {\n  static int month(int m /* holds: 1..=12 */) { return m; }\n}\n"), ("src/test/java/TestBad.java", &*test(13))];
    let path = "src/test/java/TestBad.java";
    asked_inside("second-look", &files, "", &[("", None, "mistake", true), (path, Some(&test(12)), "mistake", false), (path, Some(&test(0)), "mistake", true)], None);
}

/// A project around the folder has nothing to do with it if each file in there has a project of its own.
#[test]
fn what_lies_around_others_stays_out() {
    let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{more}");
    let (inner, one) = (package("inner", "[workspace]\n"), "// holds: gives 1\npub fn one() -> u8 { 1 }\n");
    let files = [("Cargo.toml", "this is no TOML {{{"), ("sub/inner/Cargo.toml", &*inner), ("sub/inner/src/lib.rs", one)];
    // And then there's one that belongs to it after all
    let steps = [("", None, "TOML", false), ("sub/inner/src/lib.rs", Some("// holds: gives 1\npub fn one() -> u8 { 2 }\n"), "unsure", false), ("sub/lost.rs", Some(one), "Cargo.toml", true), ("sub/lost.rs", None, "Cargo.toml", false)];
    asked_inside("around", &files, "sub", &steps, None);
    let java = "public class J {\n  // holds: gives 2\n  static int two() { return 2; }\n}\n";
    asked_inside("around-java", &[("src/a.c", "int x;\n"), ("src/sub/demo/src/J.java", java)], "src/sub", &[("", None, "\"file\": \"src/sub/demo", false)], None);
}

/// Each of two lone files is a project, and one of them has the other one in it. What both say gets said once, and taken back once.
#[test]
fn the_same_line_out_of_two_projects() {
    let files = [("lib.rs", "pub mod lost;\n// holds: gives 1\npub fn two() -> u8 { 2 }\n"), ("lost.rs", "// holds: gives 1\npub fn one() -> u8 { 1 }\n")];
    let toml = "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lib]\npath = \"lib.rs\"\n";
    asked_inside("said-once", &files, "", &[("", None, "\"ok\"", true), ("lost.rs", Some("// holds: gives 1\npub fn one() -> u8 { 3 }\n"), "\"ok\"", false), ("Cargo.toml", Some(toml), "lost.rs", true)], None);
}

/// A link to a source file is as good as the file, as long as it stays in the project. What lies outside of it, nobody reads, and that gets said. The same goes for
/// what only looks like a file and never ends.
#[test]
fn links_to_files() {
    let (two, java) = ("// holds: gives 1\nint two(void) { return 2; }\n", "public class U {\n  // holds: gives 1\n  static int two() { return 2; }\n}\n");
    let files = [("out/two.c", two), ("in/plain.c", "// holds: gives 1\nint one(void) { return 1; }\n")];
    let (away, odd) = ("a link to a file outside", "no ordinary file");
    let steps = [
        ("", None, "mistake", false), ("in/away.c", Some("-> ../out/two.c"), away, true), ("in/away.c", None, away, false), ("in/zero.c", Some("-> /dev/zero"), odd, true), ("in/zero.c", None, odd, false),
        ("in/nowhere.c", Some("-> nothing.c"), "nowhere", false), ("in/deep/two.c", Some(two), "deep", true), ("in/near.c", Some("-> deep/two.c"), "near.c", true),
    ];
    asked_inside("links", &files, "in", &steps, None);
    // A build takes that one along, whatever it leads to, and then it's read like all others
    let files = [("out.rs", "// holds: gives 1\npub fn two() -> u8 { 2 }\n"), ("in/Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), ("in/src/lib.rs", "pub mod away;\n"), ("in/src/away.rs", "-> ../../out.rs")];
    asked_inside("links-built", &files, "in", &[("", None, "mistake", true), ("in/src/lib.rs", Some("pub mod away; //\n"), away, false), ("in/src/lib.rs", Some("// nothing\n"), away, true)], None);
    let files = [("pom.xml", "<project><modelVersion>4.0.0</modelVersion></project>\n"), ("src/main/java/A.java", "public class A { }\n"), ("shared/U.java", java), ("src/test/java/U.java", "-> ../../../shared/U.java")];
    asked_inside("links-java", &files, "src", &[("", None, "mistake", true)], None);
}

/// For each file that nobody builds there's one line, whatever it calls, and only what it really calls. What a build has made doesn't count at all.
#[test]
fn one_line_for_a_file_that_nobody_builds() {
    let toml = "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let of = |name: &str| format!("pub fn {name}(m: u8 /* holds: 1..=12 */) -> u8 {{ m }}\n");
    let lib: String = ["one", "two", "three", "four", "five"].map(of).concat();
    let lost = "/* five */ fn f() { \"five\"; // five\n  p::two(1); p::one(2); p::two(3);\n  p::four(1); p::three(1); }\n";
    let line = r#""file": "src/lost.rs", "function": null, "line": 2, "what": "calls two, one, four and 1 more", "verdict": "unsure""#;
    let steps = [("", None, line, true), ("src/lost.rs", Some("fn f() { p::two(1); p::one(2); }\n"), "\"calls two, one\"", true), ("src/lost.rs", Some("// one\nconst A: &str = r#\"\" two \"#;\n"), "lost.rs", false),
        // `bin` in there is no folder that a build makes
        ("src/bin/lost/more.rs", Some("fn f() { p::one(2); }\n"), "more.rs", true), ("target/lost.rs", Some("fn f() { p::one(2); }\n"), "target", false),
        ("target/line.rs", Some("// holds: gives 1\nfn f() { p::one(2); }\n"), "a build makes this folder, so nobody has read the 1 file in there that has a `holds:`", true)];
    asked_inside("one-line", &[("Cargo.toml", toml), ("src/lib.rs", &*lib), ("src/lost.rs", lost)], "", &steps, None);
    let project = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"App.fs\" /></ItemGroup></Project>\n";
    let files = [("App.fsproj", project), ("App.fs", "module App\nlet Debug (m: int) (* holds: 1..=12 *) = m\n"), ("obj/Debug/App.AssemblyInfo.fs", "module Info\nlet x = App.Debug 13\n")];
    asked_inside("one-line-fsharp", &files, "", &[("", None, "AssemblyInfo", false), ("more/B.fs", Some("(* App.Debug 1 *)\nlet x = \"App.Debug\"\n"), "B.fs", false), ("B.fs", Some("module B\nlet x = App.Debug 13\n"), "calls Debug", true)], None);
}

/// A compiler that never ends mustn't go on when `holds` is gone, however that came. Here it's one that only sleeps, and has started others.
#[cfg(target_os = "linux")]
#[test]
fn what_it_has_started_ends_with_it() {
    use std::os::unix::process::ExitStatusExt;
    let parent = |id: u32| -> Option<(u32, bool)> {
        let text = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
        let mut parts = text.rsplit_once(')')?.1.split_whitespace();
        let is_over = parts.next()? == "Z";
        Some((parts.next()?.parse().ok()?, is_over))
    };
    let is_there = |id: u32| parent(id).is_some_and(|one| !one.1);
    let wait = |what: &dyn Fn() -> bool| (0..2000).any(|_| what() || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
    let send = |how: &str, id: u32| assert!(Command::new("kill").args([how, &id.to_string()]).status().unwrap().success());
    for (name, how, ends_from) in [("ended", "-TERM", Some(15)), ("closed", "-HUP", Some(1)), ("killed", "-KILL", Some(9)), ("worker", "-KILL", Some(15)), ("nobody-reads", "", None)] {
        let folder = Folder::new(&format!("left-{name}"));
        // Each one that runs says so: itself, one that it has started, and one with a session of its own, like the server of a compile cache
        let own = folder.0.join("own");
        std::fs::create_dir(&own).unwrap();
        let (runs, begun) = (folder.0.join("runs"), folder.0.join("begun"));
        let text = format!("#!/bin/sh\n[ \"$1\" = --version ] && echo clang version 19.1.0 && exit\necho >> '{}'\nsleep 300 &\none=$!\nsetsid sleep 300 > /dev/null 2>&1 &\necho $$ $one $! >> '{}'\nwait\n", begun.display(), runs.display());
        std::fs::write(own.join("clang"), text).unwrap();
        std::fs::set_permissions(own.join("clang"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        // With only one file, there would be no next compiler to begin with
        (0..60).for_each(|one| std::fs::write(folder.0.join(format!("a{one}.c")), format!("// holds: gives 1\nint one{one}(void) {{ return 1; }}\n")).unwrap());
        let path = format!("{}:{}", own.display(), std::env::var("PATH").unwrap());
        // Whoever runs these tests with `nohup` hands on that nobody listens to HUP
        let mut child = folder.holds_by(&["env", "--default-signal=HUP,TERM"]).arg(if how.is_empty() { "serve" } else { "check" }).arg(&folder.0).env("PATH", path).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let runs = || -> Vec<Vec<u32>> { std::fs::read_to_string(&runs).unwrap_or_default().split_inclusive('\n').filter(|one| one.ends_with('\n')).map(|one| one.split_whitespace().map(|one| one.parse().unwrap()).collect()).collect() };
        assert!(wait(&|| !runs().is_empty()), "{name}: it has never begun");
        let first = runs().remove(0);
        // `setsid` has got there
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(first.iter().all(|one| is_there(*one)), "{name}");
        let worker = parent(first[0]).unwrap().0;
        assert_eq!(parent(worker).unwrap().0, child.id(), "{name}");
        match how {
            "" => drop(child.stdout.take()),
            _ => send(how, if name == "worker" { worker } else { child.id() }),
        }
        assert!(wait(&|| !first[..2].iter().any(|one| is_there(*one))), "{name}: {first:?} go on");
        assert!(is_there(first[2]), "{name}: others may use this one");
        let many = runs().len();
        if name == "worker" {
            // And the next one begins anew
            assert!(wait(&|| runs().len() > many), "{name}");
            send("-TERM", child.id());
        }
        let status = child.wait().unwrap();
        assert_eq!((status.signal(), status.code()), (ends_from, ends_from.is_none().then_some(0)), "{name}");
        assert!(wait(&|| !is_there(worker) && !runs().iter().any(|one| one[..2].iter().any(|one| is_there(*one)))), "{name}");
        // And it hasn't begun with all the others on the way
        let begun = std::fs::read(begun).unwrap().len();
        assert!(begun < 30, "{name}: {many} before, and {begun} in the end");
        runs().iter().for_each(|one| send("-KILL", one[2]));
    }
}

/// If the process that does the work ends before there was anything to say, the next one has nothing to take back.
#[test]
fn nothing_was_said_before_it_broke_down() {
    let folder = Folder::new("nothing-said");
    folder.write("");
    let mut served = Served::new(&folder, "");
    assert_eq!(served.answers(), Vec::<String>::new());
    let all = std::fs::read_to_string(format!("/proc/{0}/task/{0}/children", served.child.id())).unwrap();
    assert!(Command::new("kill").arg("-ABRT").args(all.split_whitespace()).status().unwrap().success() && !all.is_empty());
    folder.write("// holds: gives 1\npub fn one() -> u8 { 1 }\n");
    let mut all = served.changed(&folder.file());
    if all.is_empty() {
        all = served.changed(&folder.file());
    }
    assert!(all.len() == 1 && all[0].contains("\"ok\"") && all[0].starts_with('{'), "{all:?}");
    served.end();
}

/// Nobody else may be able to write into the folder for what's kept, and what somebody has there already stays as it is.
#[test]
fn the_folder_for_what_is_kept() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let folder = Folder::new("kept-folder");
    let (file, top) = (folder.0.join("a.c"), folder.0.join("made"));
    std::fs::write(&file, "// holds: gives 1\nint one(void) { return 1; }\n").unwrap();
    std::fs::DirBuilder::new().mode(0o700).create(&top).unwrap();
    let run = |change: &dyn Fn(&mut Command)| {
        let mut command = folder.holds();
        command.arg("check").arg(&file).env("TMPDIR", &top).stderr(Stdio::piped());
        change(&mut command);
        let done = command.output().unwrap();
        (done.status.code().unwrap(), String::from_utf8(done.stderr).unwrap())
    };
    // Somebody has named a folder of their own by mistake
    let mine = top.join("mine");
    std::fs::create_dir_all(mine.join("notes-0123456789abcdef")).unwrap();
    std::fs::write(mine.join("proofs-of-my-thesis"), "1").unwrap();
    assert_eq!(run(&|one| _ = one.env("HOLDS_CACHE", &mine)).0, 0);
    assert!(mine.join("proofs-of-my-thesis").is_file() && mine.join("notes-0123456789abcdef").is_dir() && mine.join("holds/CACHEDIR.TAG").is_file());
    // One that everybody can write into
    let open = top.join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    let (number, why) = run(&|one| _ = one.env("HOLDS_CACHE", &open));
    assert!(number == 3 && why.contains("others can write into this folder") && std::fs::read_dir(&open).unwrap().next().is_none(), "{number} {why}");
    // No home at all, or one that nobody can write to: then it's a new folder each time, and it goes afterwards
    let (number, why) = run(&|one| _ = one.env_remove("HOLDS_CACHE").env("HOME", "/proc/nowhere"));
    assert!(number == 0 && why.contains("gone afterwards"), "{number} {why}");
    let left: Vec<_> = std::fs::read_dir(&top).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap()).filter(|one| one.starts_with("holds-")).collect();
    assert!(left.is_empty(), "{left:?}");
    let home = top.join("home");
    std::fs::create_dir(&home).unwrap();
    assert_eq!(run(&|one| _ = one.env_remove("HOLDS_CACHE").env("HOME", &home)).0, 0);
    assert_eq!(std::fs::metadata(home.join(".cache/holds")).unwrap().mode() & 0o777, 0o700);
}

/// Whatever a file is called, it can't say anything to people in the name of `holds`, nor to their terminal.
#[test]
fn a_name_is_only_a_name() {
    let folder = Folder::new("names-as-data");
    let name = "x\n  ok     line 3: all is well \x1b[2J";
    std::fs::write(folder.0.join(format!("{name}.java")), "class A { // holds: gives 1\n  static int one() { return 1; } }\n").unwrap();
    for what in [folder.0.clone(), folder.0.join(format!("{name}.none")), folder.0.join(format!("{name}-gone.rs"))] {
        let done = folder.holds().args(["check", "--text"]).arg(&what).stderr(Stdio::piped()).output().unwrap();
        for text in [done.stdout, done.stderr].map(|one| String::from_utf8(one).unwrap()) {
            assert!(!text.contains('\x1b') && !text.lines().any(|one| one.starts_with("  ok     line 3")), "{text}");
        }
    }
}

/// Without a compiler, that's said once for all files that stand alone. If the one that it was said about has nothing to check any more, it's said about the next one.
/// And once the compiler is there, whoever has been waiting since goes on.
#[test]
fn a_compiler_that_comes_later() {
    let found = |name: &str| std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|one| one.join(name)).find(|one| one.is_file()).unwrap().canonicalize().unwrap().display().to_string();
    let (one, clang) = ("// holds: uses nothing\nint main(void) { return 0; }\n", format!("-> {}", found("clang")));
    let steps = [("", None, "\"a.c\"", true), ("a.c", Some("int main(void) { return 0; }\n"), "\"b.c\"", true), ("c.c", Some(one), "\"c.c\"", false), ("b.c", None, "\"c.c\"", true), ("bin/clang", Some(&*clang), "error", false)];
    asked_inside("no-clang", &[("a.c", one), ("b.c", one), ("bin/nothing", "")], "", &steps, Some("bin"));
    let javac = format!("-> {}", found("javac"));
    let steps = [("", None, "no JDK", true), ("bin/javac", Some(&*javac), "\"ok\"", true)];
    asked_inside("no-jdk", &[("src/A.java", "public class A {\n  // holds: gives 1..=9\n  static int one() { return 1; }\n}\n"), ("bin/nothing", "")], "", &steps, Some("bin"));
}

/// Files of Java and F# that no build takes along: nothing in there gets checked, so somebody has to say that, in every language.
#[test]
fn serving_says_what_no_build_takes_along() {
    let pom = "<project><modelVersion>4.0.0</modelVersion><groupId>g</groupId><artifactId>a</artifactId><version>1</version></project>\n";
    let project = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"A.fs\" /></ItemGroup></Project>\n";
    let java = [("pom.xml", pom), ("src/main/java/A.java", "public class A {\n  // holds: uses nothing\n  static int ok() { return 1; }\n}\n"), ("extra/U.java", "public class U {\n  // holds: uses nothing\n  static void u() { System.out.println(1); }\n}\n")];
    let fsharp = [("P15.fsproj", project), ("A.fs", "module A\n// holds: uses nothing\nlet ok () = 1\n"), ("Extra.fs", "module Extra\n// holds: uses nothing\nlet loud () = printfn \"!\"\n")];
    for (files, left) in [(java, "U.java"), (fsharp, "Extra.fs")].into_iter().filter(|one| !one.1.contains("java")) {
        let folder = Folder::new(&format!("along-{left}"));
        std::fs::remove_dir_all(&folder.0).unwrap();
        for (file, text) in files {
            std::fs::create_dir_all(folder.0.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.0.join(file), text).unwrap();
        }
        let mut served = Served::new(&folder, "");
        let all = served.answers();
        let about: Vec<&String> = all.iter().filter(|one| one.contains(left)).collect();
        assert!(about.len() == 1 && (about[0].contains("this file wasn't read") || about[0].contains("\"broken\"")), "{all:#?}");
        let path = folder.0.join(files[2].0);
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(&served.changed(&path)[..], [one] if one.contains(left) && one.contains("\"gone\": true")));
        served.end();
    }
}

/// An `unsafe` in another file takes back what only holds without one, whatever is still known from before.
#[test]
fn what_is_kept_goes_with_the_settings() {
    let folder = Folder::new("settings");
    std::fs::write(folder.0.join("src/a.rs"), "// holds: gives 1\npub fn probe(v: &[u8]) -> u8 { let _ = std::str::from_utf8(v); 1 }\n").unwrap();
    let mut said = vec![];
    for other in ["1", "unsafe { core::hint::black_box(1) }", "1"] {
        std::fs::write(folder.0.join("src/b.rs"), format!("pub fn other() -> u8 {{ {other} }}\n")).unwrap();
        folder.write("pub mod a;\npub mod b;\n");
        let done = folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout;
        let all: Vec<String> = String::from_utf8(done).unwrap().lines().map(String::from).collect();
        said.push(serde_json::from_str::<serde_json::Value>(line(&all, "probe")).unwrap()["types"][0]["verdict"].clone());
    }
    assert_eq!(said, ["ok", "unsure", "ok"]);
}

/// Java's `getProperty`, .NET's `ToString` and F#'s `sprintf` only answer, but here they run code of the project's: run for real, all of these but `plain`
/// give 2.
#[test]
fn whoever_runs_other_code_can_change_everything() {
    let java = "import java.util.*;\npublic class A {\n  static int X = 0;\n  static class Mine extends Properties { @Override public String getProperty(String k) { X = 2; return \"v\"; } }\n  static void install() { System.setProperties(new Mine()); }\n  \
        // holds: gives 1\n  public static int odd() { X = 1; System.getProperty(\"k\"); return X; }\n  // holds: gives 1\n  public static int plain() { X = 1; System.nanoTime(); return X; }\n}\n";
    let fsharp = "module A\nopen System\ntype Mine(a: int[]) =\n    interface IFormatProvider with\n        member _.GetFormat(_t) = a.[0] <- 2; null\n// holds: gives 1\nlet odd (d: DateTime) : int =\n    let a = [| 1 |]\n    ignore (d.ToString(new Mine(a)))\n    a.[0]\n\
        // holds: gives 1\nlet plain (d: DateTime) : int =\n    let a = [| 1 |]\n    ignore (d.ToString())\n    a.[0]\n\
        type Odd(a: int[]) =\n    override _.ToString() = a.[0] <- 2; \"odd\"\n// holds: gives 1\nlet text (n: int) : int =\n    let a = [| 1 |]\n    let odd = Odd(a)\n    let text : string = sprintf $\"{odd}\"\n    a.[0]\ntype Calm(a: int[]) =\n    override _.ToString() = string a.[0]\n// holds: gives 1\nlet calm (n: int) : int =\n    let a = [| 1 |]\n    let one = Calm(a)\n    let text : string = sprintf $\"{one}\"\n    a.[0]\n";
    let project = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"A.fs\" /></ItemGroup></Project>\n";
    for (name, files) in [("changes-java", &[("A.java", java)][..]), ("changes-fsharp", &[("A.fsproj", project), ("A.fs", fsharp)][..])].into_iter().filter(|one| !one.0.contains("java")) {
        let folder = Folder::new(name);
        std::fs::remove_dir_all(&folder.0).unwrap();
        std::fs::create_dir_all(&folder.0).unwrap();
        files.iter().for_each(|(file, text)| std::fs::write(folder.0.join(file), text).unwrap());
        let done = folder.holds().arg("check").arg(&folder.0).output().unwrap().stdout;
        let all = String::from_utf8(done).unwrap();
        let said: Vec<String> = all.lines().map(|one| serde_json::from_str::<serde_json::Value>(one).unwrap()).map(|one| format!("{} {}", one["function"].as_str().unwrap().replace("A.", ""), one["types"][0]["verdict"].as_str().unwrap_or("-"))).filter(|one| !one.ends_with('-')).collect();
        assert_eq!(said, [&["odd unsure", "plain ok"][..], if name == "changes-java" { &[] } else { &["text unsure", "calm unsure"] }].concat(), "{name}");
    }
}

/// Whoever breaks down over another project in there, or over files that are only asked for by name, still says everything about the rest.
#[test]
fn one_that_breaks_down_takes_nothing_else_along() {
    let folder = Folder::new("only-that");
    std::fs::write(folder.0.join("src/lost.rs"), "// holds: uses nothing\npub fn lost() {}\n").unwrap();
    std::fs::write(folder.0.join("one.c"), "// holds: uses nothing\nint half(int x) { return x / 2; }\n").unwrap();
    std::fs::write(folder.0.join("Cargo.toml"), "[package]\nname = \"tried\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[features]\nmore = []\n[dev-dependencies]\ntried = { path = \".\", features = [\"more\"] }\n[workspace]\n").unwrap();
    std::fs::create_dir_all(folder.0.join("tests")).unwrap();
    std::fs::write(folder.0.join("tests/it.rs"), "// holds: uses nothing\nfn it() {}\n#[test] fn t() { it(); }\n").unwrap();
    for (breaks, broken, fine) in [("reading again:abort", "tests/it.rs", "one.c"), ("reading one.c:abort", "one.c", "tests/it.rs")] {
        let served = {
            let mut served = Served::new(&folder, breaks);
            let all = served.answers();
            // It has nothing new to say after that, and it goes on
            assert_eq!(served.changed(&folder.file()), [""; 0], "{breaks}");
            served.end();
            all
        };
        let said = folder.holds().arg("check").arg(&folder.0).env("HOLDS_BREAK", breaks).output().unwrap().stdout;
        for all in [served, String::from_utf8(said).unwrap().lines().map(String::from).collect()] {
            let of = |file: &str| all.iter().filter(|one| one.contains(&format!("\"file\": \"{file}\""))).cloned().collect::<Vec<_>>().concat();
            assert!(line(&all, "wrong").contains("mistake") && line(&all, "other").contains("kept"), "{breaks}: {all:#?}");
            assert!(of(fine).contains("kept") && of(broken).contains("its own fault") && !of(broken).contains("kept"), "{breaks}: {all:#?}");
        }
    }
}

/// With very many projects in one folder, a change would take too long. What `serve` leaves out then, it says.
#[test]
fn serving_says_which_projects_it_leaves_out() {
    let folder = Folder::new("many");
    for one in 0..23 {
        std::fs::create_dir_all(folder.0.join(format!("p{one:02}"))).unwrap();
        std::fs::write(folder.0.join(format!("p{one:02}/one.c")), format!("// holds: uses nothing\nint f{one}(int x) {{ return x / 2; }}\n")).unwrap();
    }
    let mut served = Served::new(&folder, "");
    let all = served.answers();
    let count = |what: &str| all.iter().filter(|one| one.contains("one.c") && one.contains(what)).count();
    assert_eq!((count("kept"), count("there are more than 20 of those")), (20, 3), "{all:#?}");
    std::fs::remove_file(folder.0.join("p00/one.c")).unwrap();
    let new = served.changed(&folder.0.join("p00/one.c"));
    assert!(new.iter().any(|one| one.contains("f20") && one.contains("kept")) && new.iter().filter(|one| one.contains("\"gone\": true")).count() == 2, "{new:#?}");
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
    // If there's a list for this Rust, the kind stands behind the word
    assert!(said.replace(" (prints(out))", "").starts_with(all) && number == 1, "{said}{number}");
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
    assert!(said.contains("src/lost.rs\n  WRONG  line 1: this file wasn't read") && said.contains("wrong calls days") && number == 3, "{said}{number}");
    std::fs::remove_file(folder.0.join("src/lost.rs")).unwrap();
    // Another project in there keeps its name
    write("apart/Cargo.toml", "[package]\nname = \"apart\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n");
    write("apart/src/lib.rs", promise);
    let (said, number) = holds(&["check", "--text"], "");
    assert!(said.contains("\napart/src/lib.rs\n  WRONG  line 2: shout") || said.starts_with("apart/src/lib.rs\n  WRONG  line 2: shout"), "{said}");
    assert!(said.contains("wrong calls days") && number == 1, "{said}{number}");
}

/// Somebody names a file, or a folder that isn't there, and all of it inside of a project. `serve` used to say that it's done, and then nothing any more, however wrong the file was.
#[test]
fn who_asks_about_nothing_hears_that() {
    let folder = Folder::new("about-nothing");
    folder.write("// holds: gives 1\npub fn one() -> u8 { 2 }\n");
    std::os::unix::fs::symlink("nowhere", folder.0.join("gone")).unwrap();
    std::os::unix::fs::symlink("src", folder.0.join("other")).unwrap();
    let run = |how: &str, name: &str| {
        let done = folder.holds().arg(how).arg(folder.0.join(name)).stdin(Stdio::null()).stderr(Stdio::piped()).output().unwrap();
        (done.status.code(), String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap())
    };
    let none = "there's no such folder";
    for (name, why) in [("nothere", none), ("gone", none), ("src/nothere.rs", none), ("src/lib.rs", "this is a file, and `holds serve` takes the folder of a project")] {
        let (number, says, complains) = run("serve", name);
        assert!(number == Some(3) && says.is_empty() && complains.starts_with(&format!("{}: {why}", folder.0.join(name).display())), "serve {name}: {number:?} {says} {complains}");
        // `check` takes files as well, and always had a word for each of these
        let (number, says, complains) = run("check", name);
        let is_fine = if name == "src/lib.rs" { number == Some(1) && says.contains("mistake") } else { number == Some(3) && says.is_empty() && !complains.is_empty() };
        assert!(is_fine, "check {name}: {number:?} {says} {complains}");
    }
    // A folder is one in any way that somebody may name it
    for name in [".", "src", "src/..", "other"] {
        let (number, says, complains) = run("serve", name);
        assert!(number == Some(0) && says.contains("mistake") && says.ends_with("{\"done\": true}\n") && complains.is_empty(), "serve {name}: {number:?} {says} {complains}");
    }
}
