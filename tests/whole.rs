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
    for (lines, how) in std::iter::zip(10.., ["panic", "abort", "overflow", "forever", "memory"]) {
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
        "y" => said["promise"] == "kept",
        _ => return None,
    };
    // Only the first of the two lines is wrong
    let two = || said["types"].as_array().unwrap().iter().map(|one| one["verdict"].as_str().unwrap()).collect::<Vec<_>>();
    Some(is_right && !(name.starts_with("m_") && name.ends_with("two_lines") && two() != ["mistake", "ok"]))
}

fn is_1_85() -> bool {
    Command::new("rustc").arg("-V").output().unwrap().stdout.starts_with(b"rustc 1.85")
}

/// Whoever names a function with limits answers for every call that comes of it, however it gets there. See the files for what their names mean.
#[test]
fn a_function_is_followed_wherever_it_goes() {
    // 1.85 leaves a closure out that nobody calls, and the body of an `async` function that nobody waits for
    let is_gone = |one: &str| ["doesn't show what happens with it", "hasn't made its body yet"].iter().any(|why| one.contains(why)) && is_1_85();
    // Each file, and how many answers in there have such a name. One that's missing would be silent
    for (name, count) in [("own", 19), ("ways", 37), ("roundabout", 43), ("given_back", 13), ("inputs", 18), ("needs", 58), ("told", 31), ("globals", 21), ("unwritten", 22), ("names", 42), ("generic", 28), ("everyday", 29), ("left_out", 18), ("later", 56), ("inner", 9), ("hidden", 14), ("numbers", 23), ("bools", 30), ("rooms", 16), ("given_away", 23), ("parts", 12), ("stored", 31)] {
        let folder = Folder::new(&format!("handed-{name}"));
        folder.write(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/handed/{name}.rs"))).unwrap());
        let (all, _) = folder.check("");
        let right = all.iter().filter_map(|one| is_right(&serde_json::from_str(one).unwrap()).map(|is_right| (one, is_right)));
        assert_eq!(right.inspect(|(one, is_right)| assert!(*is_right || is_gone(one), "{name}: {one}")).count(), count, "{name}: {all:#?}");
        let says = |what: &str| all.iter().any(|one| one.contains(what));
        assert!(!says("__holds") && !says("keep = ") && !says("{async_"), "a name of ours, or of the compiler: {all:#?}");
        let is_quiet = |one: &String| is_right(&serde_json::from_str(one).unwrap()).is_some() || !one.contains("\"unsure\"");
        assert!(name != "everyday" || all.iter().all(is_quiet), "{all:#?}");
    }
}

#[test]
fn every_way_outside_has_its_word() {
    let folder = Folder::new("words");
    let newer = if is_1_85() { "" } else { "pub fn waits__once(a: &std::sync::OnceLock<u8>) -> u8 { *a.wait() }\n" };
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
    ["a", "b"].map(|one| std::os::unix::fs::symlink(".", folder.0.join("data").join(one)).unwrap());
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
}

/// What was true before a change isn't said after it, neither by `serve` nor from what `check` has kept.
#[test]
fn every_change_counts() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let done = Command::new("python3").arg(tests.join("edits.py")).args(["watched", "scripts", "toolchain", "library in C", "locked"]).env("HOLDS", env!("CARGO_BIN_EXE_holds")).output().unwrap();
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
