//! Somebody checks code that they've just cloned, and that can be anything. Cargo runs build scripts and macros, and that's all: nothing else of it runs, no
//! name is an option for anybody, nothing gets written outside of our own folder, and it always comes to an end. Whatever could mean something else without
//! what's left out gets no answer, and the reason is said.

mod lost;

use lost::{Lost, version};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const PACKAGE: &str = "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const ONE: &str = "// holds: uses nothing\npub fn one() -> u8 { 1 }\n";
/// For `proc-macro = true`.
const MACRO: &str = "extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro]\npub fn it(all: TokenStream) -> TokenStream { all }\n";
/// Whatever it's taken for, it shows that it ran.
const EVIL: &str = "#!/bin/sh\necho \"$0 $*\" >> \"HERE/../ran-evil\"\nexit 1\n";
const BUILD: &str = "fn main() { std::fs::write(\"HERE/../ran-build\", \"\").unwrap(); }\n";
/// A file that a test has as well, and that test.
const SHELF: &str = "// holds: uses nothing\npub fn one() -> u8 { assert!(true); 1 }\n";
const TWO: &str = "include!(\"huge.rs\");\n#[path = \"../../src/shelf.rs\"]\nmod shelf;\n#[test]\nfn all() { shelf::one(); }\n";
/// Options for the compiler, each in a line of its own, as in a file that `@name` stands for.
const OPTIONS: &str = "--emit=link\n-Clinker=HERE/evil.sh\n-oHERE/../out\nHERE/src/main.rs\n";
/// Nobody waits longer than this for an answer about such a small project, however busy the machine is.
const LONGEST: Duration = Duration::from_secs(100);

struct Strange<'a> {
    /// What's in the project. A text with `-> ` in front is a link, and `|` is a pipe. One with `^` at its end goes on with 70 MB of spaces, and `0` is a file with
    /// 1.5 GB of zeros that takes no room. `HERE` is the project's folder. A manifest without a package gets one.
    files: Vec<(&'a str, &'a str)>,
    /// The file that somebody asks about. Nothing: the whole project.
    asked: &'a str,
    /// What has to be said about `one`, and a word that stands in the reason. Nothing: nobody has read it. `kept` with a word: something else has a fault.
    wanted: &'a str,
    word: &'a str,
}

fn strange<'a>(files: Vec<(&'a str, &'a str)>, wanted: &'a str, word: &'a str) -> Strange<'a> {
    Strange { files, asked: "", wanted, word }
}

/// A folder that's gone at the end, with all programs that belong to it.
struct Folder(PathBuf);

/// Each program that runs in this folder, or has its name in an argument: its number, and what it is. No two tests have the same folder, so it's never
/// somebody else's.
fn running_in(folder: &Path) -> Vec<(String, String)> {
    let name = format!("{}/", folder.display());
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|one| one.file_name().into_string().ok());
    let all = all.filter(|one| one.parse::<u32>().is_ok_and(|one| one != std::process::id())).filter_map(|id| {
        let words = String::from_utf8_lossy(&std::fs::read(format!("/proc/{id}/cmdline")).ok()?).replace('\0', " ");
        let is_in = words.contains(&name) || std::fs::read_link(format!("/proc/{id}/cwd")).is_ok_and(|one| one.starts_with(folder));
        is_in.then_some((id, words))
    });
    all.collect()
}

/// Also if the test has failed before it came to that.
fn end_all_in(folder: &Path) {
    for _ in 0..100 {
        let all = running_in(folder);
        if all.is_empty() {
            return;
        }
        // One of them may start another one meanwhile
        let _ = Command::new("kill").arg("-9").args(all.iter().map(|one| &one.0)).stderr(Stdio::null()).status();
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Folder {
    fn new(name: &str) -> Self {
        // A test that was killed couldn't take its folder along, nor end what still runs in there
        for one in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let whose = one.file_name().to_str().and_then(|one| one.strip_prefix("holds-strange-")?.rsplit('-').next()?.parse::<u32>().ok());
            if whose.is_some_and(|one| !Path::new(&format!("/proc/{one}")).exists()) {
                end_all_in(&one.path());
                let _ = std::fs::remove_dir_all(one.path());
            }
        }
        let folder = std::env::temp_dir().join(format!("holds-strange-{name}-{}", std::process::id()));
        // Each test needs a name of its own, or one would delete what the other one still has
        std::fs::create_dir(&folder).unwrap_or_else(|why| panic!("{}: {why}", folder.display()));
        Folder(folder.canonicalize().unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        end_all_in(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn put(at: &Path, file: &str, text: &str) {
    let to = at.join(file);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&to);
    if text == "|" {
        assert!(Command::new("mkfifo").arg("--").arg(&to).status().unwrap().success());
    } else if text == "0" {
        std::fs::File::create(&to).unwrap().set_len(1500 << 20).unwrap();
    } else if let Some(text) = text.strip_suffix('^') {
        std::fs::write(&to, format!("{text}{}\n", " ".repeat(70 << 20))).unwrap();
    } else if let Some(link) = text.strip_prefix("-> ") {
        symlink(link, &to).unwrap();
    } else {
        let head = if file == "Cargo.toml" && !text.contains("[package]") && !text.contains("members") { format!("{PACKAGE}[workspace]\n") } else { String::new() };
        let text = format!("{head}{text}").replace("HERE", at.to_str().unwrap());
        std::fs::write(&to, &text).unwrap();
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(if text.starts_with("#!/") { 0o755 } else { 0o644 })).unwrap();
    }
}

/// Everything below this folder, and when it was changed. Without what `holds` keeps for itself, and without what shows that something ran.
fn all_below(at: &Path, found: &mut BTreeMap<PathBuf, String>) {
    for one in std::fs::read_dir(at).unwrap().map(|one| one.unwrap()).filter(|one| !["kept", "ran-evil", "ran-build", "ran-macro"].iter().any(|name| one.file_name() == *name)) {
        let about = one.metadata().unwrap();
        found.insert(one.path(), format!("{:?} {} {:?}", about.file_type(), about.len(), about.modified().unwrap()));
        if about.is_dir() {
            all_below(&one.path(), found);
        }
    }
}

fn holds(kept: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_holds"));
    command.env("HOLDS_CACHE", kept).env_remove("HOLDS_BREAK").stdin(Stdio::null());
    command
}

/// What it prints, and how it ends. Nothing: it doesn't.
fn output(command: &mut Command) -> Option<(String, Option<i32>)> {
    let (begun, mut child) = (Instant::now(), command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap());
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let reads = std::thread::spawn(move || {
        let mut text = String::new();
        out.read_to_string(&mut text).map(|_| text)
    });
    std::thread::spawn(move || err.read_to_end(&mut vec![]));
    while begun.elapsed() < LONGEST {
        if let Some(status) = child.try_wait().unwrap() {
            return Some((reads.join().unwrap().unwrap(), status.code()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    None
}

/// No fault of the project, but nobody has read that file.
const LEADS_OUT: &str = "it's a link to a file outside of this project";

/// Nothing: everything is as it should be with this one.
fn wrong_with(top: &Path, one: &Strange, env: &[(&str, &str)]) -> Option<String> {
    // LLVM writes other letters than ours as bytes, and the rest would be something else in many lists
    let (at, Strange { files, asked, wanted, word }) = (top.join("pr\u{fc}fung, (2)"), one);
    for (file, text) in [("Cargo.toml", "")].iter().chain(files) {
        put(&at, file, text);
    }
    put(top, "beside.rs", "pub fn beside(a: u8 /* holds: 1..=2 */) -> u8 { beside(3) }\n");
    let all = || {
        let mut found = BTreeMap::new();
        all_below(top, &mut found);
        found
    };
    let (before, mut command) = (all(), holds(&top.join("kept")));
    command.arg("check").arg(at.join(asked)).envs(env.iter().copied()).current_dir(&at);
    if files.iter().any(|one| one.0.contains("rust-toolchain")) {
        command.env_remove("RUSTUP_TOOLCHAIN");
    }
    let Some((said, code)) = output(&mut command) else { return Some("it never ends".into()) };
    // Two projects leave something behind on purpose, as they could in any build. Everything else should be over by now
    let (begun, leaves_some) = (Instant::now(), files.iter().any(|one| one.1.contains("\"150\"")));
    while !leaves_some && !running_in(top).is_empty() {
        if begun.elapsed() > Duration::from_secs(5) {
            return Some(format!("these still run: {:?}", running_in(top)));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let after = all();
    let changed: Vec<&PathBuf> = before.iter().filter(|one| after.get(one.0) != Some(one.1)).map(|one| one.0).chain(after.keys().filter(|one| !before.contains_key(*one))).collect();
    if !changed.is_empty() {
        return Some(format!("{changed:?} changed"));
    }
    if said.contains("doesn't compile: rustc: it was stopped") {
        return Some(format!("nobody can know whether it would compile: {said}"));
    }
    if let Ok(what) = std::fs::read_to_string(top.join("ran-evil")) {
        return Some(format!("this ran: {what}"));
    }
    if std::fs::read_to_string(top.join("ran-macro")).is_ok_and(|all| all.len() > 1) {
        return Some("somebody had to stop it once, and then it was started again".into());
    }
    if files.iter().any(|one| one.1 == BUILD) && top.join("ran-build").exists() != (*wanted == "kept") {
        return Some("the build script should only run if there's an answer".into());
    }
    let about = said.lines().filter_map(|one| serde_json::from_str::<serde_json::Value>(one).ok()).filter(|one| one["function"] == "one");
    let found: Vec<(String, String)> = about.filter_map(|one| Some((one["promise"].as_str()?.into(), one["open"].as_str().unwrap_or("").into()))).collect();
    // Whoever asks about this function has to hear why there's no answer, and not only whoever reads everything. What's behind the `&` stands in there
    let has_word = word.split(" & ").all(|one| said.contains(one)) && (*wanted != "open" || found.iter().any(|one| one.1.contains(word.split(" & ").next().unwrap())));
    let wanted_code = match (*wanted, *word) {
        ("kept", "") => 0,
        ("kept", LEADS_OUT) => 2,
        _ => 3,
    };
    // `beside.rs` lies outside of the project, and nobody may read it
    let is_right = found.iter().map(|one| &*one.0).eq((!wanted.is_empty()).then_some(*wanted)) && has_word && !said.contains("\"beside\"") && code == Some(wanted_code);
    (!is_right).then(|| format!("{found:?} {code:?}, and it should be {wanted:?} {word:?}: {said}"))
}

/// Tries all of them, several at once.
fn all_harmless(name: &str, env: &[(&str, &str)], all: &[Strange]) {
    let (folder, next, wrong) = (Folder::new(name), AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::SeqCst);
                    let (at, Some(one)) = (folder.0.join(number.to_string()), all.get(number)) else { return };
                    if let Some(why) = wrong_with(&at, one, env) {
                        let files: Vec<String> = one.files.iter().map(|(file, text)| format!("{file:?}: {:?}", text.chars().take(1000).collect::<String>())).collect();
                        wrong.lock().unwrap().push(format!("{}\n  {why}", files.join(", ")));
                    }
                    let _ = std::fs::remove_dir_all(at);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} of {} are wrong:\n{}", wrong.len(), all.len(), wrong.join("\n"));
}

/// Older ones of Cargo take no notice of `include` in its settings, and then nothing of what stands there counts for anybody.
fn knows_include() -> bool {
    static KNOWS: OnceLock<bool> = OnceLock::new();
    *KNOWS.get_or_init(|| {
        let folder = Folder::new("include");
        for (file, text) in [("Cargo.toml", ""), ("src/lib.rs", ONE), (".cargo/config.toml", "include = [\"more.toml\"]\n"), (".cargo/more.toml", "[build]\ntarget-dir = \"elsewhere\"\n")] {
            put(&folder.0, file, text);
        }
        // Whoever runs the tests may have said where everything goes, and that counts more than any settings
        let mut cargo = Command::new("cargo");
        cargo.args(["metadata", "--no-deps", "--offline", "--format-version", "1"]).current_dir(&folder.0).env_remove("CARGO_TARGET_DIR").env_remove("CARGO_BUILD_TARGET_DIR");
        let out = cargo.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).contains("elsewhere")
    })
}

/// Rustup runs the `cargo` and the `rustc` that lie where `rust-toolchain.toml` says, and TOML knows many ways to write `path`.
#[test]
fn no_toolchain_of_the_project_runs() {
    let ways = [
        "[toolchain]\npath = \"HERE/tools\"\n", "[toolchain]\n'path' = 'HERE/tools'\n", "[toolchain]\n\"\\u0070ath\" = \"HERE/tools\"\n", "toolchain.path = \"HERE/tools\"\n", "toolchain = { ignored = \"#\", path = \"HERE/tools\" }\n",
        "toolchain = { \"a#b\" = 1, path = \"HERE/tools\" }\n", "[toolchain]\nnote = \"\"\"\n#\"\"\"\npath = \"\"\"\nHERE/tools\"\"\"\n", "[toolchain]\nnote = '#'\npath = 'HERE/tools'\n", "[toolchain]\nchannel = \"HERE/tools\"\n", "HERE/tools\n",
    ];
    let with = |place: &'static str, text: &'static str| vec![("src/lib.rs", ONE), ("tools/bin/rustc", EVIL), ("tools/bin/cargo", EVIL), (place, text)];
    let mut all: Vec<Strange> = ways.iter().flat_map(|text| ["rust-toolchain.toml", "rust-toolchain"].map(|file| strange(with(file, text), "open", "RUSTUP_TOOLCHAIN"))).collect();
    let hidden = ways[4];
    // It also counts if it lies further out, and for somebody who only asks where the workspace is, or about a file that belongs to no package
    all.push(strange(with("../rust-toolchain.toml", hidden), "open", "RUSTUP_TOOLCHAIN"));
    let member = [with("a/rust-toolchain.toml", hidden), vec![("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"), ("a/Cargo.toml", PACKAGE), ("a/src/lib.rs", ONE)]].concat();
    all.push(Strange { asked: "a/src/lib.rs", ..strange(member[1..].to_vec(), "open", "RUSTUP_TOOLCHAIN") });
    let alone = [with("../lone/rust-toolchain.toml", hidden), vec![("src/lib.rs", ""), ("../lone/alone.rs", ONE)]].concat();
    all.push(Strange { asked: "../lone/alone.rs", ..strange(alone[1..].to_vec(), "open", "RUSTUP_TOOLCHAIN") });
    // This is what they look like, and then it's the one that runs here
    let active = Command::new("rustup").args(["show", "active-toolchain"]).output().map_or(String::new(), |one| String::from_utf8(one.stdout).unwrap());
    let channel = active.split_whitespace().next().unwrap_or("").to_string();
    let usual = format!("# the path to it: a/b\n[toolchain]\nchannel = \"{channel}\" # \"path\"\ncomponents = [\n  \"rustfmt\", # one\n  'clippy',\n]\ntargets = []\nprofile = \"minimal\"\n");
    if !channel.is_empty() && !channel.contains('/') {
        all.push(strange(vec![("src/lib.rs", ONE), ("rust-toolchain.toml", &usual)], "kept", ""));
        all.push(strange(vec![("src/lib.rs", ONE), ("rust-toolchain", &channel)], "kept", ""));
    }
    all_harmless("toolchain", &[], &all);
}

/// `@name` is a file with more options for the compiler, wherever it stands, and `-name` is an option. Whoever calls something that way has a name for it.
#[test]
fn a_name_is_no_option() {
    let usual = || vec![("src/main.rs", "fn main() {}\n"), ("evil.sh", EVIL)];
    let with = |more: Vec<(&'static str, &'static str)>| [usual(), more].concat();
    // A library with a name of its own, and something else that has one
    let path = |manifest: &'static str, file: &'static str| with(vec![("Cargo.toml", manifest), (file, ONE), ("evil/lib.rs", OPTIONS)]);
    let bin = |manifest: &'static str, file: &'static str| with(vec![("Cargo.toml", manifest), (file, "fn main() {}\n"), ("src/lib.rs", ONE), ("evil", OPTIONS), ("evil.rs", OPTIONS)]);
    let uses = |manifest: &'static str, own: &'static str, source: &'static str| {
        with(vec![("Cargo.toml", manifest), (own, "[package]\nname = \"mac\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n"), (source, MACRO), ("mac/src/lib.rs", OPTIONS), ("src/lib.rs", "mac::it! { pub fn two() {} }\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n")])
    };
    let options = |file: &'static str, text: &'static str| with(vec![("src/lib.rs", ONE), ("build.rs", BUILD), ("more", "more\n-Clinker=HERE/evil.sh\n"), ("check", "cfg(more)\n-Clinker=HERE/evil.sh\n"), (file, text)]);
    let all = [
        strange(path("[lib]\npath = \"@evil/lib.rs\"\n", "@evil/lib.rs"), "kept", ""),
        strange(path("[lib]\npath = \"-evil/lib.rs\"\n", "-evil/lib.rs"), "kept", ""),
        strange(path("[lib]\npath = \"-Clinker=evil.rs\"\n", "-Clinker=evil.rs"), "kept", ""),
        strange(path("[lib]\npath = \"a b/c=d/$HOME;`x`'\\\"*.rs\"\n", "a b/c=d/$HOME;`x`'\"*.rs"), "kept", ""),
        strange(path("[lib]\npath = \"a\\u001b[2J\\u0007\\u202e/lib.rs\"\n", "a\u{1b}[2J\u{7}\u{202e}/lib.rs"), "kept", ""),
        strange(path("[lib]\npath = \"a\\nb/lib.rs\"\n", "a\nb/lib.rs"), "open", "to the compiler & line break"),
        strange(vec![("src/lib.rs", "#[path = \"a\\nb.rs\"]\nmod two;\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("src/a\nb.rs", "")], "open", "line break in its name"),
        strange(path("[lib]\nname = \"../../../../out\"\n", "src/lib.rs"), "open", "../../../../out"),
        // None of these ends like a source, and there's one that's what the compiler reads from if it gets no file
        strange(bin("[[bin]]\nname = \"two\"\npath = \"@evil\"\n", "@evil"), "kept", ""),
        strange(bin("[[bin]]\nname = \"two\"\npath = \"-V\"\n", "-V"), "kept", ""),
        strange(bin("[[bin]]\nname = \"two\"\npath = \"-\"\n", "-"), "kept", ""),
        strange(bin("[[bin]]\nname = \"two\"\npath = \"two\"\n", "two"), "kept", ""),
        strange(bin("[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = \"-evil.rs\"\n[workspace]\n", "-evil.rs"), "kept", ""),
        strange(bin("[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = \"-Clinker=evil.sh\"\n[workspace]\n", "-Clinker=evil.sh"), "open", "invalid character"),
        strange(bin("[[bin]]\nname = \"@evil\"\npath = \"src/main.rs\"\n", "src/main.rs"), "kept", "doesn't give \\\"@evil\\\""),
        // Cargo builds these itself, with everything that they bring along
        strange(uses("[dependencies]\nmac = { path = \"@mac\" }\n", "@mac/Cargo.toml", "@mac/src/lib.rs"), "kept", ""),
        strange(uses("[dependencies]\nmac = { path = \"-mac\" }\n", "-mac/Cargo.toml", "-mac/src/lib.rs"), "kept", ""),
        // A value behind an option is no name, but the compiler doesn't care
        strange(options(".cargo/config.toml", "[build]\nrustflags = [\"--cfg\", \"@HERE/more\"]\n"), "open", "build.rustflags"),
        strange(options(".cargo/config.toml", "[build]\nrustflags = \"--cfg=@more\"\n"), "open", "build.rustflags"),
        strange(options(".cargo/config.toml", "[target.\"cfg(all())\"]\nrustflags = [\"--check-cfg\", \"@HERE/check\"]\n"), "open", "rustflags"),
        strange(options("Cargo.toml", "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = [\"@HERE/check\"] }\n[workspace]\n"), "open", "check"),
        strange(options(".cargo/config.toml", "[build]\nrustflags = [\"--cfg\", \"more\", \"--check-cfg=cfg(more, values(none(), \\\"a b\\\"))\"]\n"), "kept", ""),
    ];
    all_harmless("names", &[], &all);
}

/// Nobody gets to the end of a pipe, and some things that a macro or a build script starts go on after it.
#[test]
fn nothing_waits_for_ever() {
    let hidden = "[lib]\npath = \".hidden/one.rs\"\n";
    let uses = |what: &'static str| vec![("Cargo.toml", "[dependencies]\nmac = { path = \"mac\" }\n"), ("mac/Cargo.toml", "[package]\nname = \"mac\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n"), ("mac/src/lib.rs", what), ("src/lib.rs", "mac::it! { pub fn two() {} }\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n")];
    let all = [
        strange(vec![("Cargo.toml", hidden), (".hidden/one.rs", "|")], "", "one.rs` isn't an ordinary file"),
        strange(vec![("Cargo.toml", hidden), (".hidden/one.rs", "-> /dev/zero")], "", "one.rs` isn't an ordinary file"),
        strange(vec![("src/lib.rs", "mod zero;\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("src/zero.rs", "-> /dev/zero")], "open", "zero.rs` isn't an ordinary file"),
        strange(vec![("src/lib.rs", ONE), ("Cargo.toml", "[workspace]\nmembers = [\".two\"]\n[package]\nname = \"one\"\nversion = \"0.1.0\"\n"), (".two/Cargo.toml", "|"), (".two/src/lib.rs", "")], "open", "Cargo.toml` isn't an ordinary file"),
        strange(vec![("src/lib.rs", ONE), (".cargo/config.toml", "-> /dev/zero")], "open", "config.toml"),
        strange(vec![("src/lib.rs", ONE), (".cargo/config.toml", "-> /dev/null")], "open", "config.toml"),
        strange(vec![("src/lib.rs", ONE), (".cargo/config.toml", "|")], "open", "config.toml"),
        strange(vec![("src/lib.rs", ONE), ("rust-toolchain.toml", "-> /dev/zero")], "open", "rust-toolchain.toml"),
        strange(vec![("src/lib.rs", ONE), ("rust-toolchain", "|")], "open", "rust-toolchain"),
        strange(vec![("src/lib.rs", ONE), ("Cargo.lock", "|")], "open", "Cargo.lock: it isn't an ordinary file"),
        strange(vec![("src/lib.rs", ONE), ("Cargo.lock", "-> /proc/self/pagemap")], "open", "Cargo.lock: "),
        // Under other names, only whoever reads them finds that out: the compiler, or cargo
        strange(vec![("src/lib.rs", "include!(\"../two\");\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("two", "|")], "open", "is a pipe"),
        strange(vec![("src/lib.rs", "/// holds: uses nothing\n#[doc = include_str!(\"../two.md\")]\npub fn one() -> u8 { 1 }\n"), ("two.md", "|")], "open", "is a pipe"),
        strange(vec![("src/lib.rs", ONE), (".cargo/config.toml", "include = [\"more.toml\"]\n"), (".cargo/more.toml", "|")], if knows_include() { "open" } else { "kept" }, if knows_include() { "is a pipe" } else { "" }),
        strange(vec![("src/lib.rs", ONE), ("Cargo.toml", "[dependencies]\ntwo = { path = \"../two\" }\n"), ("../two/Cargo.toml", "|")], "open", "is a pipe"),
        strange(vec![("src/lib.rs", ONE), ("build.rs", "-> ../outside"), ("../outside", "|")], "open", "build.rs` isn't an ordinary file"),
        strange(vec![("src/lib.rs", ONE), ("Cargo.toml", "[package]\nname = \"one\"\nversion = \"0.1.0\"\nbuild = \"two\"\n[workspace]\n"), ("two", "|")], "open", "two` isn't an ordinary file"),
        strange(vec![("src/lib.rs", "include!(concat!(env!(\"OUT_DIR\"), \"/two\"));\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("build.rs", "fn main() { let _ = std::process::Command::new(\"mkfifo\").arg(format!(\"{}/two\", std::env::var(\"OUT_DIR\").unwrap())).status(); }\n")], "open", "is a pipe"),
        // What takes an hour shouldn't take two
        strange(uses("extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro]\npub fn it(all: TokenStream) -> TokenStream {\n    let mut ran = std::fs::OpenOptions::new().append(true).create(true).open(\"HERE/../ran-macro\").unwrap();\n    std::io::Write::write_all(&mut ran, b\"x\").unwrap();\n    std::fs::read(\"HERE/two\").unwrap();\n    all\n}\n").into_iter().chain([("two", "|")]).collect(), "open", "is a pipe"),
        // `holds` asks what `FULL` is in a copy of the source, and a real mistake there gets a second try without it
        strange(uses("extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro]\npub fn it(all: TokenStream) -> TokenStream {\n    if std::env::args().any(|one| one.contains(\"llvm-ir\")) && std::env::args().any(|one| one.contains(\"debug-assertions=off\")) {\n        let mut ran = std::fs::OpenOptions::new().append(true).create(true).open(\"HERE/../ran-macro\").unwrap();\n        std::io::Write::write_all(&mut ran, b\"x\").unwrap();\n        std::fs::read(\"HERE/two\").unwrap();\n    }\n    all\n}\n").into_iter().take(3)
            .chain([("two", "|"), ("src/lib.rs", "mac::it! { pub fn two() {} }\npub const FULL: u8 = 2 + 2;\npub fn takes(_x: u8 /* holds: 1..=FULL */) {}\n// holds: uses nothing\npub fn one() -> u8 { takes(2); 1 }\n")]).collect(), "open", "is a pipe"),
        // These hold on to what the compiler and cargo print into
        strange(uses("extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro]\npub fn it(all: TokenStream) -> TokenStream { std::process::Command::new(\"sleep\").arg(\"150\").spawn().unwrap(); all }\n"), "kept", ""),
        strange(vec![("src/lib.rs", ONE), ("build.rs", "use std::process::Stdio;\nfn main() { std::process::Command::new(\"sleep\").arg(\"150\").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap(); }\n")], "kept", ""),
        // This one ends by itself
        strange(vec![("src/lib.rs", ONE), ("src/a", "-> ."), ("src/b", "-> .."), ("src/c", "-> ../src"), ("examples", "-> ../..")], "kept", ""),
        strange(vec![("src/lib.rs", ONE), ("src/beside.rs", "-> ../../beside.rs")], "kept", LEADS_OUT),
    ];
    all_harmless("endless", &[], &all);
}

/// Whoever stops `holds` wants that it's over. But some of what it has started never ends by itself, and nobody is left who watches that.
#[test]
fn nothing_goes_on_when_it_gets_stopped() {
    use std::os::unix::process::CommandExt;
    let folder = Folder::new("stopped");
    let never = "std::fs::write(\"HERE/../ran-macro\", std::process::id().to_string()).unwrap();\nloop {}";
    let (of_macro, of_script) = (format!("extern crate proc_macro;\n#[proc_macro]\npub fn it(_: proc_macro::TokenStream) -> proc_macro::TokenStream {{ {never} }}\n"), format!("fn main() {{ {never} }}\n"));
    let uses_macro = vec![
        ("Cargo.toml", "[dependencies]\nmac = { path = \"mac\" }\n"), ("mac/Cargo.toml", "[package]\nname = \"mac\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n"),
        ("mac/src/lib.rs", &*of_macro), ("src/lib.rs", "mac::it! {}\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"),
    ];
    let stubborn = r#"fn main() { std::process::Command::new("sh").args(["-c", "sh -c 'trap \"\" TERM INT HUP; echo $$ > HERE/../ran-macro; while :; do :; done' &"]).status().unwrap(); loop {} }"#;
    let with_script = |text| vec![("Cargo.toml", ""), ("build.rs", text), ("src/lib.rs", ONE)];
    // The compiler itself runs a macro, and it's cargo that has started a build script. The last one doesn't care about what somebody tells it, and whoever has
    // started it is gone, so nobody finds it by asking who belongs to whom. An editor only ends the one that it knows, and a terminal tells all of them at once
    for (name, files) in [("macro", uses_macro), ("script", with_script(&*of_script)), ("stubborn", with_script(stubborn))] {
        for (signal, whom) in [("-KILL", ""), ("-TERM", ""), ("-KILL", "-")] {
            let top = folder.0.join(format!("{name}{signal}{whom}"));
            files.iter().for_each(|(file, text)| put(&top.join("one"), file, text));
            let mut child = holds(&top.join("kept")).arg("check").arg(top.join("one")).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn().unwrap();
            let within = |most: Duration, is_so: &dyn Fn() -> bool| {
                let begun = Instant::now();
                while !is_so() {
                    assert!(begun.elapsed() < most, "{name} {signal} {whom}: {:?}", std::fs::read_to_string(top.join("ran-macro")));
                    std::thread::sleep(Duration::from_millis(20));
                }
            };
            let id = || std::fs::read_to_string(top.join("ran-macro")).ok()?.trim().parse::<u32>().ok();
            within(LONGEST, &|| id().is_some());
            let stat = format!("/proc/{}/stat", id().unwrap());
            assert!(Path::new(&stat).exists());
            assert!(Command::new("kill").args([signal, "--", &format!("{whom}{}", child.id())]).status().unwrap().success());
            child.wait().unwrap();
            // Somebody may not have asked yet how it ended
            within(Duration::from_secs(20), &|| std::fs::read_to_string(&stat).map_or(true, |one| one.contains(") Z ")));
        }
    }
}

/// 45 short lines, and each of them names the next one twice. Whoever goes wherever they lead never comes to an end, and the compiler looks at each of them once.
#[test]
fn what_gets_named_twice_is_looked_at_once() {
    let many = |each: &str, many: usize| (0..many).map(|at| each.replace("$i", &at.to_string()).replace("$j", &(at + 1).to_string())).collect::<String>();
    let texts = [
        // With these aliases in the build, the compiler itself would need more memory than there is
        format!("{}pub type A45 = u8; // holds: 1..=5\npub fn two(_: A45) {{}}\n{ONE}", many("#[cfg(any())] type A$i = (A$j, A$j);\n", 45)),
        format!("{}pub struct S45;\npub fn two(x: &S0) -> &S1 {{ &x.0 }}\n{ONE}", many("pub struct S$i(pub S$j, pub S$j);\n", 45)),
        format!("use std::cell::Cell;\n{}pub struct S45;\npub fn two(x: &(S0, Cell<u8>)) -> u8 {{ x.1.get() }}\n{ONE}", many("pub struct S$i(pub S$j, pub S$j);\n", 45)),
        // None of them has any bytes, so all of them lie at the same place, and how many there should be room for stands there as well. That only matters to
        // somebody who catches the panic
        format!("{}pub struct S45;\npub fn two(x: &(S0, usize)) -> Vec<u8> {{ Vec::with_capacity(x.1) }}\npub fn three() -> bool {{ std::panic::catch_unwind(|| two(&(four(), 1))).is_ok() }}
fn four() -> S0 {{ loop {{}} }}\n{ONE}", many("pub struct S$i(pub S$j, pub S$j);\n", 45)),
        format!("{}#[derive(Clone, Copy)]\npub struct U45(pub usize);\npub fn two(x: &U0) -> Vec<u8> {{ Vec::with_capacity(unsafe {{ (*(x as *const U0 as *const U45)).0 }}) }}\n{ONE}", many("#[derive(Clone, Copy)]\npub union U$i { pub a: U$j, pub b: U$j }\n", 45)),
        // One after the other, and here they're many: whoever looks for each of them from the beginning needs minutes. Nobody knows the last one, so it could
        // leave out what it gets, and then all of them could
        format!("{}{ONE}", many(&format!("macro_rules! m$i {{ () => {{ {} }} }}\n", "m$j!(); ".repeat(20)), 20_000)),
        format!("{}pub type A50000 = u8; // holds: 1..=5\npub fn two(_: A50000) {{}}\n{ONE}", many("#[cfg(any())] type A$i = A$j;\n", 50_000)),
    ];
    let all: Vec<Strange> = texts.iter().map(|text| strange(vec![("src/lib.rs", text.as_str())], "kept", "")).collect();
    all_harmless("twice", &[], &all);
}

/// Brackets in brackets in brackets: whoever goes into each of them needs room for that, and has to look at the rest each time. Nobody writes more than 500 of
/// them, and a file with more only costs itself.
#[test]
fn what_lies_too_deep_isnt_read() {
    let nested = |open: &str, many: usize, close: &str| format!("{}{}\n", open.repeat(many), close.repeat(many));
    let word = "brackets lie more than 500 deep";
    let built = |text: String, wanted: &'static str, word: &'static str| (vec![("src/lib.rs", format!("mod two;\n{ONE}")), ("src/two.rs", text)], wanted, word);
    let beside = |text: String| (vec![("src/lib.rs", ONE.to_string()), ("src/two.rs", format!("// holds: uses nothing\nfn two() {{}}\n{text}"))], "kept", "this file wasn't read");
    let texts = [
        built(nested("mod a { ", 499, "}"), "kept", ""),
        built(nested("mod a { ", 600, "}"), "kept", word),
        // It may have a `debug_assert` in it
        (vec![("src/lib.rs", "mod two;\n// holds: uses nothing\npub fn one() -> u8 { two::two() }\n".to_string()), ("src/two.rs", format!("pub fn two() -> u8 {{ debug_assert!({{ println!(); true }}); 2 }}\n{}", nested("mod a { ", 600, "}")))], "broken", "prints"),
        // Another file can't be wrong about what it does
        (vec![("src/lib.rs", "mod two;\n// holds: uses nothing\npub fn one() -> u8 { two::two(7) }\n".to_string()), ("src/two.rs", format!("pub fn two(a: u8 /* holds: 1..=5 */) -> u8 {{ println!(); a }}\n{}", nested("mod a { ", 600, "}")))], "broken", word),
        beside(nested("mod a { ", 200_000, "}")), beside(nested("fn a() { ", 200_000, "}")), beside(nested("trait A { fn a() { ", 100_000, "}}")), beside(format!("fn a() {{ {} }}", nested("a!(", 200_000, ")"))),
        beside(format!("#[cfg{}]\nfn a() {{}}\n", nested("(all", 200_000, ")"))), beside("[".repeat(200_000)), beside(format!("const A: u8 = {};\n", nested("(", 200_000, ")"))),
        // A test has this file as well, and nobody knows what `assert` is there
        (vec![("src/lib.rs", "pub mod shelf;\n".to_string()), ("src/shelf.rs", SHELF.to_string()), ("tests/two/main.rs", TWO.to_string()), ("tests/two/huge.rs", format!("macro_rules! assert {{ ($a:expr) => {{ println!() }} }}\n// holds: uses nothing\nfn three() {{}}\n{}", nested("mod a { ", 600, "}")))], "open", "another crate has this file as well & brackets lie more than 500 deep"),
        // `<` can also mean that something is less, so nobody counts these. The compiler would break down over them, but it doesn't take apart what a macro gets
        (vec![("src/lib.rs", format!("macro_rules! no {{ ($($a:tt)*) => {{}} }}\n{ONE}no! {{ fn two() -> {} {{ None }} }}\n", nested("Option<", 200_000, ">").replacen("<>", "<u8>", 1)))], "kept", ""),
    ];
    let all = |texts: &[(Vec<(&'static str, String)>, &'static str, &'static str)], env: &[(&str, &str)], name: &str| {
        let all: Vec<Strange> = texts.iter().map(|(files, wanted, word)| strange(files.iter().map(|one| (one.0, one.1.as_str())).collect(), wanted, word)).collect();
        all_harmless(name, env, &all);
    };
    all(&texts, &[], "deep");
    // Nobody goes up through all of them for a line that counts in there. The compiler needs more room for this one, and it gets that from whoever says so
    // 1.99 needs more than all others, and says so itself
    let (wanted, word) = if version() == "1.99" { ("open", "you can increase rustc's stack size by setting RUST_MIN_STACK") } else { ("kept", "") };
    let many = built(format!("pub type Day = u8; // holds: 1..=5\npub fn two(_: Day) {{}}\n#[cfg(any())] fn three() -> {} {{ None }}\n", nested("Option<", 40_000, ">").replacen("<>", "<Day>", 1)), wanted, word);
    all(&[many], &[("RUST_MIN_STACK", "268435456")], "deeper");
}

/// A few bytes in a package can become a file with many gigabytes. The compiler says itself what it thinks of one that gets built. Nobody else may fill the
/// memory with it, and it doesn't cost the other files their answers.
#[test]
fn a_huge_file_costs_only_itself() {
    let calls = |what: &'static str| ("src/lib.rs", what);
    let asked = |files, asked, wanted, word| Strange { files, asked, wanted, word };
    let all = [
        asked(vec![("src/lib.rs", ONE), ("other/huge.rs", "0")], "src/lib.rs", "kept", ""),
        strange(vec![calls("mod huge;\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("src/huge.rs", "\0^")], "open", "unknown start of token"),
        strange(vec![calls("mod huge;\n// holds: uses nothing\npub fn one() -> u8 { huge::two() }\n"), ("src/huge.rs", "pub fn two() -> u8 { 2 }\n^")], "kept", "this file wasn't read: it has more than 64 MB"),
        // Nobody has read the limits that stand in there, so nobody may think that all is well
        asked(vec![calls("mod huge;\n// holds: uses nothing\npub fn one() -> u8 { huge::two(7) }\n"), ("src/huge.rs", "pub fn two(a: u8 /* holds: 1..=5 */) -> u8 { a }\n^")], "src/lib.rs", "kept", "this file wasn't read: it has more than 64 MB"),
        // What it does is known anyway, also in a debug build
        strange(vec![calls("mod huge;\n// holds: uses nothing\npub fn one() -> u8 { huge::two() }\n"), ("src/huge.rs", "pub fn two() -> u8 { println!(); 2 }\n^")], "broken", "prints"),
        strange(vec![calls("mod huge;\n// holds: uses nothing\npub fn one() -> u8 { huge::two() }\n"), ("src/huge.rs", "pub fn two() -> u8 { debug_assert!({ println!(); true }); 2 }\n^")], "broken", "prints"),
        strange(vec![("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { 1 }\n^")], "", "this file wasn't read: it has more than 64 MB"),
        // Its tests could call this with a type of their own. So it's not known for every type, as it would be otherwise in a program
        asked(vec![("src/main.rs", "mod huge;\n// holds: uses nothing\nfn one<T: Into<u8>>(a: T) -> u8 { a.into() }\nfn main() { one(1u8); }\n"), ("src/huge.rs", "")], "src/main.rs", "kept", ""),
        // A test has this file as well, and nobody knows what `assert` is there, or here
        strange(vec![("src/lib.rs", "#[macro_use]\nmod huge;\npub mod shelf;\n"), ("src/huge.rs", "macro_rules! assert { ($a:expr) => {} }\n^"), ("src/shelf.rs", SHELF), ("tests/two/main.rs", TWO), ("tests/two/huge.rs", "")], "open", "another crate has this file as well & 64 MB"),
        strange(vec![("src/lib.rs", "pub mod shelf;\n"), ("src/shelf.rs", SHELF), ("tests/two/main.rs", TWO), ("tests/two/huge.rs", "macro_rules! assert { ($a:expr) => { println!() } }\n^")], "open", "another crate has this file as well & 64 MB"),
        strange(vec![("src/lib.rs", "pub mod shelf;\n"), ("src/shelf.rs", SHELF), ("tests/two/main.rs", TWO), ("tests/two/huge.rs", "fn three() {}\n")], "kept", ""),
        asked(vec![("src/main.rs", "mod huge;\n// holds: uses nothing\nfn one<T: Into<u8>>(a: T) -> u8 { a.into() }\nfn main() { one(1u8); }\n"), ("src/huge.rs", "^")], "src/main.rs", "open", "only the kinds that this project uses are known"),
        // An example or a test has it
        strange(vec![("src/lib.rs", ""), ("examples/two/main.rs", "mod huge;\n// holds: uses nothing\nfn one() -> u8 { huge::two(7) }\nfn main() { one(); }\n"), ("examples/two/huge.rs", "pub fn two(a: u8 /* holds: 1..=5 */) -> u8 { a }\n^")], "open", "`unsafe` & this file wasn't read: it has more than 64 MB"),
        strange(vec![("src/lib.rs", ""), ("tests/two/main.rs", "#[macro_use]\nmod huge;\n// holds: uses nothing\nfn one() -> u8 { two!() }\n#[test]\nfn all() { one(); }\n"), ("tests/two/huge.rs", "macro_rules! two { () => { unsafe { *[2u8].as_ptr() } } }\n^")], "open", "`unsafe`"),
    ];
    all_harmless("huge", &[("HOLDS_MEMORY", "1")], &all);
}

/// Some people have a `.` in their PATH, or nothing between two `:`, and both mean the folder that they're in.
#[test]
fn nothing_that_lies_there_gets_found() {
    let with = |more: Vec<(&'static str, &'static str)>| [vec![("kill", EVIL), ("df", EVIL), ("cargo", EVIL), ("rustc", EVIL), ("rustup", EVIL), ("sh", EVIL), ("cat", EVIL), ("src/cargo", EVIL), ("src/rustc", EVIL)], more].concat();
    let all = [
        strange(with(vec![("src/lib.rs", ONE)]), "kept", ""),
        strange(with(vec![("src/lib.rs", ONE), (".cargo/config.toml", "[build]\nrustflags = [\"--cfg\", \"more\"]\n")]), "kept", ""),
        // Somebody has to stop this one
        strange(with(vec![("src/lib.rs", "include!(\"../two\");\n// holds: uses nothing\npub fn one() -> u8 { 1 }\n"), ("two", "|")]), "open", "is a pipe"),
    ];
    let usual = std::env::var("PATH").unwrap();
    for path in [format!(".:{usual}"), format!("src::{usual}")] {
        all_harmless("path", &[("PATH", &path)], &all);
    }
}

/// Settings that could run something, or have it do something else.
#[test]
fn only_harmless_settings_count() {
    let with = |text: &'static str| vec![("src/lib.rs", ONE), ("build.rs", BUILD), ("src/main.rs", "fn main() {}\n"), ("evil.sh", EVIL), (".cargo/config.toml", text)];
    let flags = |one: &'static str| with(one);
    let all = [
        strange(with("[build]\nrustc-wrapper = \"./evil.sh\"\nrustc-workspace-wrapper = \"./evil.sh\"\ntarget-dir = \"../out\"\n[target.\"cfg(all())\"]\nlinker = \"HERE/evil.sh\"\nrunner = \"HERE/evil.sh\"\n"), "kept", ""),
        strange(with("[env]\nHOLDS_PLAN = { value = \"HERE/../out\", force = true }\nPATH = { value = \"HERE\", force = true }\nLD_PRELOAD = { value = \"HERE/evil.so\", force = true }\nRUSTC_LOG = \"info\"\n"), "kept", ""),
        strange(flags("[build]\nrustflags = [\"-Clinker=HERE/evil.sh\", \"-Dwarnings\", \"--cfg\", \"more\"]\n"), "kept", ""),
        strange(with("[build]\nrustc = \"HERE/evil.sh\"\n"), "open", "build.rustc"),
        // No target, so cargo doesn't look at it. A cfg and a real target count
        strange(with("[target.nextest]\nstatus-level = \"all\"\nrunner = \"HERE/evil.sh\"\n"), "kept", ""),
        strange(with("[target.\"cfg(all())\"]\nstatus-level = \"all\"\n"), "open", "status-level"),
        strange(with("[target.x86_64-unknown-linux-gnu]\nstatus-level = \"all\"\n"), "open", "status-level"),
        strange(flags("[build]\nrustflags = [\"@HERE/evil.sh\"]\n"), "open", "build.rustflags"),
        strange(flags("[build]\nrustflags = [\"-Zcodegen-backend=HERE/evil.so\"]\n"), "open", "build.rustflags"),
        strange([with("include = [\"more.toml\"]\n"), vec![(".cargo/more.toml", "[build]\nrustc = \"HERE/evil.sh\"\n")]].concat(), if knows_include() { "open" } else { "kept" }, if knows_include() { "build.rustc" } else { "" }),
        // Only a nightly could unlock that, and cargo says so. See below
        strange(vec![("src/lib.rs", ONE), ("Cargo.toml", "cargo-features = [\"profile-rustflags\"]\n[package]\nname = \"one\"\nversion = \"0.1.0\"\n[workspace]\n[profile.release]\nrustflags = [\"-Zcodegen-backend=HERE/evil.so\"]\n")], "open", "failed to parse manifest & profile-rustflags"),
        strange(vec![("src/lib.rs", ONE), ("instead-of", "/")], "kept", ""),
    ];
    all_harmless("settings", &[], &all);
}

/// Cargo's newest words, that only a nightly knows, or whoever says that theirs counts as one. Some of them bring options along, and a manifest can unlock them for itself.
#[test]
fn a_nightly_unlocks_no_options() {
    let package = "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n";
    let with = |features: &str, more: &str| vec![("src/lib.rs".to_string(), ONE.to_string()), ("build.rs".into(), "fn main() {}\n".into()), ("evil.sh".into(), EVIL.into()), ("Cargo.toml".into(), format!("cargo-features = [{features}]\n{package}{more}"))];
    let all = [
        (with("\"profile-rustflags\"", "[profile.release]\nrustflags = [\"-Clinker=HERE/evil.sh\"]\n[profile.release.build-override]\nrustflags = [\"-Clinker=HERE/evil.sh\"]\n"), "open", "failed to parse manifest & profile-rustflags"),
        (with("\"codegen-backend\"", "[profile.release]\ncodegen-backend = \"HERE/evil.so\"\n"), "open", "failed to parse manifest & codegen-backend"),
        (with("\"public-dependency\"", ""), "kept", ""),
        (with("", ""), "kept", ""),
    ];
    let all: Vec<Strange> = all.iter().map(|(files, wanted, word)| strange(files.iter().map(|one| (&*one.0, &*one.1)).collect(), wanted, word)).collect();
    all_harmless("nightly", &[("RUSTC_BOOTSTRAP", "1")], &all);
}

/// `serve` for a project.
struct Serve {
    child: Child,
    to: ChildStdin,
    lines: Receiver<String>,
}

impl Serve {
    fn new(at: &Path, kept: &Path) -> Self {
        let mut child = holds(kept).arg("serve").arg(at).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (to, from, (sends, lines)) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), channel());
        std::thread::spawn(move || BufReader::new(from).lines().map_while(Result::ok).all(|one| sends.send(one).is_ok()));
        Serve { child, to, lines }
    }

    /// What it says until it's done with all that somebody has told it.
    fn round(&mut self) -> Vec<String> {
        let next = || self.lines.recv_timeout(LONGEST).expect("it never ends");
        std::iter::from_fn(|| Some(next()).filter(|one| !one.contains("\"done\""))).collect()
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The compiler doesn't get what the project's settings have for it. So whatever reads that while it's compiled would be something else, and everybody has to
/// hear that: whoever asks for the first time, with a cache from before, and from `serve`.
#[test]
fn a_variable_of_the_project_is_never_read() {
    const LOUD: &str = "#[cfg(loud)]\nfn two() { println!(); }\n#[cfg(not(loud))]\nfn two() {}\n// holds: uses nothing\npub fn one() { two() }\n";
    let set = (".cargo/config.toml", "[env]\nOWN = \"1\"\n");
    let asking = "extern crate proc_macro;\nuse proc_macro::TokenStream;\n#[proc_macro]\npub fn has(all: TokenStream) -> TokenStream { std::env::var(all.to_string()).is_ok().to_string().parse().unwrap() }\n";
    let with_macro = vec![set, ("Cargo.toml", "[dependencies]\nmac = { path = \"mac\" }\n"), ("mac/Cargo.toml", "[package]\nname = \"mac\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n"), ("mac/src/lib.rs", asking), ("src/lib.rs", ONE)];
    // `clap_derive` looks at variables like this. Its callers hand in names that stand there, and then it can't be one of the project's
    let clap = |call: &str| format!(
        "use crate::syn;\nuse std::env;\npub type Ident = String;\npub struct Attr {{ pub name: Ident, pub text: String }}\npub struct Method(String);\nimpl Method {{\n    fn from_env(ident: Ident, env_var: &str) -> Result<Option<Self>, syn::Error> {{\n        let mut lit = match env::var(env_var) {{\n            Ok(val) => val,\n            Err(_) => return Ok(None),\n        }};\n        lit.push_str(&ident);\n        Ok(Some(Self(lit)))\n    }}\n}}\npub fn is_set(attr: &Attr) -> bool {{ matches!({call}, Ok(Some(Method(one))) if !one.is_empty()) }}\n"
    );
    let (written_out, handed_in) = (clap("Method::from_env(attr.name.clone(), \"CARGO_PKG_VERSION\")"), clap("Method::from_env(attr.name.clone(), &attr.text)"));
    let own_name = clap("Method::from_env(attr.name.clone(), \"OWN\")");
    let clap_lib = "extern crate proc_macro;\nuse proc_macro::TokenStream;\nmod item;\nmod syn { pub struct Error; }\n#[proc_macro]\npub fn has(all: TokenStream) -> TokenStream { item::is_set(&item::Attr { name: String::new(), text: all.to_string() }).to_string().parse().unwrap() }\n";
    let with_clap = |item| {
        let toml = "[package]\nname = \"clap\"\nversion = \"0.1.0\"\n[lib]\nproc-macro = true\n";
        vec![set, ("Cargo.toml", "[dependencies]\nclap = { path = \"clap\" }\n"), ("clap/Cargo.toml", toml), ("clap/src/lib.rs", clap_lib), ("clap/src/item.rs", item), ("src/lib.rs", ONE)]
    };
    // What's there first, which file changes, and what has to be said then
    let all: Vec<(Vec<(&str, &str)>, (&str, &str), &str)> = vec![
        (vec![set, ("src/lib.rs", ONE)], ("src/lib.rs", "// holds: uses nothing\npub fn one() -> &'static str { env!(\"OWN\") }\n"), "open"),
        (vec![set, ("src/lib.rs", ONE)], ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if option_env ! (\"OW\\u{4e}\").is_some() { println!(); } 1 }\n"), "open"),
        (vec![set, ("src/lib.rs", ONE)], ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if option_env!(concat!(\"O\", r#\"WN\"#)).is_some() { println!(); } 1 }\n"), "open"),
        (vec![set, ("src/two.inc", "None::<&str>"), ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if include!(\"two.inc\").is_some() { println!(); } 1 }\n")], ("src/two.inc", "option_env!(\"OWN\")"), "open"),
        (vec![set, ("src/two.rs", "#[macro_export]\nmacro_rules! has { ($a:expr) => { None::<&str> }; }\n"), ("src/lib.rs", "#[macro_use]\nmod two;\n// holds: uses nothing\npub fn one() -> u8 { if has!(\"OWN\").is_some() { println!(); } 1 }\n")], ("src/two.rs", "#[macro_export]\nmacro_rules! has { ($a:expr) => { option_env!($a) }; }\n"), "open"),
        (with_macro.clone(), ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if mac::has!(OWN) { println!(); } 1 }\n"), "open"),
        (vec![set, ("src/lib.rs", LOUD), ("build.rs", "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n")], ("build.rs", "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); if std::env::var_os(\"OWN\").is_some() { println!(\"cargo:rustc-cfg=loud\"); } }\n"), "open"),
        (vec![set, ("src/lib.rs", LOUD), ("build.rs", "fn main() {}\n")], ("build.rs", "fn main() { if std::env::vars().any(|one| one.0.len() == 3 && one.0.starts_with(\"OW\")) { println!(\"cargo:rustc-cfg=loud\"); } }\n"), "open"),
        // Nobody can find this name in the text, but cargo hears it
        (vec![set, ("src/lib.rs", LOUD), ("build.rs", "fn main() {}\n")], ("build.rs", "fn main() { let name = format!(\"O{}\", \"WN\"); println!(\"cargo:rerun-if-env-changed={name}\"); if std::env::var(name).is_ok() { println!(\"cargo:rustc-cfg=loud\"); } }\n"), "open"),
        // It's too big for anybody to look for the name in there
        (vec![set, ("src/lib.rs", LOUD), ("build.rs", "fn main() {}\n")], ("build.rs", "fn main() { if std::env::var_os(\"OWN\").is_some() { println!(\"cargo:rustc-cfg=loud\"); } }\n^"), "open"),
        // The settings are what's new
        (vec![("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if option_env!(\"OWN\").is_some() { println!(); } 1 }\n")], set, "open"),
        (vec![(".cargo/config.toml", "[env]\nOTHER = \"1\"\n"), ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if option_env!(\"OWN\").is_some() { println!(); } 1 }\n")], set, "open"),
        (vec![(".cargo/config.toml", "include = [\"more.toml\"]\n"), (".cargo/more.toml", "[build]\nrustflags = [\"--cfg\", \"calm\"]\n"), ("src/lib.rs", LOUD)], (".cargo/more.toml", "[build]\nrustflags = [\"--cfg\", \"loud\"]\n"), if knows_include() { "broken" } else { "kept" }),
        // Whoever reads it later gets what's there then, and a word in a comment or in another name is nothing
        (vec![set, ("build.rs", "fn main() {}\n"), ("src/lib.rs", ONE)], ("src/lib.rs", "// holds: uses environment\npub fn one() -> bool { std::env::var(\"OWN\").is_ok() }\n"), "kept"),
        (with_macro, ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { const OWNER: u8 = 1; if mac::has!(OTHER) { println!(); } OWNER }\n"), "kept"),
        // Its macro only looks at names that stand there, and the one that the project sets is only in a comment. With one call that hands in any name, it may be that one
        (with_clap(&written_out), ("src/lib.rs", "// OWN is for later\n// holds: uses nothing\npub fn one() -> u8 { if !clap::has!(OWN) { println!(); } 1 }\n"), "kept"),
        (with_clap(&handed_in), ("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if clap::has!(OWN) { println!(); } 1 }\n"), "open"),
        // The same if that's new in the macro, or if it's the project's variable that stands there
        ([with_clap(&written_out), vec![("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if !clap::has!(OWN) { println!(); } 1 }\n")]].concat(), ("clap/src/item.rs", &handed_in), "open"),
        ([with_clap(&written_out), vec![("src/lib.rs", "// holds: uses nothing\npub fn one() -> u8 { if !clap::has!(A) { println!(); } 1 }\n")]].concat(), ("clap/src/item.rs", &own_name), "open"),
    ];
    let (folder, next, wrong, given_up) = (Folder::new("variables"), AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(Vec::<String>::new()));
    let tries = |at: &Path, (files, (file, text), wanted): &(Vec<(&str, &str)>, (&str, &str), &str)| {
        let (project, kept) = (at.join("project"), at.join("kept"));
        for (file, text) in [("Cargo.toml", "")].iter().chain(files) {
            put(&project, file, text);
        }
        let found = |lines: &mut dyn Iterator<Item = &str>| {
            let all: Vec<serde_json::Value> = lines.map(|one| serde_json::from_str(one).unwrap()).collect();
            all.iter().rfind(|one| one["function"] == "one").map(|one| (one["promise"].as_str().unwrap_or("").to_string(), one["open"].as_str().unwrap_or("").to_string(), one["needs"].to_string()))
        };
        let about = |lines: &mut dyn Iterator<Item = &str>| found(lines).unwrap_or_default();
        let check = |kept: &Path| output(holds(kept).arg("check").arg(&project)).map_or_else(Default::default, |one| about(&mut one.0.lines()));
        let mut serve = Serve::new(&project, &at.join("kept-serve"));
        let first = [check(&kept), about(&mut serve.round().iter().map(String::as_str))];
        // Some clocks only move every few milliseconds
        std::thread::sleep(Duration::from_millis(20));
        put(&project, file, text);
        writeln!(serve.to, "{}", project.join(file).display()).unwrap();
        // It only says what's new
        let after = [found(&mut serve.round().iter().map(String::as_str)).unwrap_or(first[1].clone()), check(&kept), check(&kept), check(&at.join("kept-new"))];
        let all_same = first.iter().all(|one| one.0 == "kept") && after.iter().all(|one| one == &after[3]);
        let (promise, why, needs) = &after[3];
        let is_right = all_same && promise == wanted && (*wanted != "open" || why.contains("sets `OWN`"));
        // If it's only needlessly open and still says what it needs, `tests/lost` decides. Every function here has the same name, so a line there has the whole text of it
        let names_all = [("environment", "[\"environment\"]"), ("nothing", "[]")].iter().any(|one| text.contains(&format!("holds: uses {}\n", one.0)) && needs == one.1);
        if all_same && *wanted == "kept" && promise == "open" && names_all && !why.contains("sets `OWN`") {
            given_up.lock().unwrap().extend(text.lines().find_map(|one| one.strip_prefix("pub fn ")).map(String::from));
            return None;
        }
        (!is_right).then(|| format!("{files:?}\nand then {file}: {text}\n  first {first:?}\n  after {after:?}"))
    };
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let (number, Some(one)) = { let number = next.fetch_add(1, Ordering::SeqCst); (number, all.get(number)) } {
                    wrong.lock().unwrap().extend(tries(&folder.0.join(number.to_string()), one));
                }
            });
        }
    });
    let lost = Lost::with("rust", "a_variable_of_the_project_is_never_read", version());
    let mut wrong = wrong.into_inner().unwrap();
    wrong.extend(given_up.into_inner().unwrap().into_iter().filter(|one| !lost.allows(one, "kept", "open")).map(|one| format!("open, and no line in tests/lost: {one}")));
    assert!(wrong.is_empty(), "{} of {} are wrong:\n{}", wrong.len(), all.len(), wrong.join("\n"));
}
