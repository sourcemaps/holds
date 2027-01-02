"""From the version in Rust. Changes projects in many ways. After every step, what `serve` knows and what `check` says with its old cache have to be the same as from a program that knows nothing yet.
usage: edits.py [STORY...]     ends with 1 if something differs"""
import json, os, re, shutil, subprocess, sys, moment
PROGRAM = os.environ.get("HOLDS") or sys.path[0] + "/../dist/holds"  # it needs the whole part for Rust
MANIFEST = '[package]\nname = "one"\nversion = "0.1.0"\nedition = "2021"\n'
LIB = "pub mod shelf;\n// holds: uses nothing\npub fn total(a: u32) -> u32 { shelf::half(a) }\n// holds: gives ..=12\npub fn month(a: u8) -> u8 { a % 12 + 1 }\npub fn now() -> bool { std::time::SystemTime::now().elapsed().is_ok() }\n"
SHELF = "pub fn half(a: u32) -> u32 { a / 2 }\n"
READS = SHELF.replace("a / 2", "std::fs::read(\"a\").map_or(a, |x| x.len() as u32)")
BASE = {"Cargo.toml": MANIFEST, "src/lib.rs": LIB, "src/shelf.rs": SHELF}
ROOT = lambda members, others, checks: f"[workspace]\nmembers = {members}\nexclude = {others}\n[profile.release]\noverflow-checks = {checks}\n"
MEMBER = lambda name, more="": f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n{more}'
TWO = {"Cargo.toml": '[workspace]\nmembers = ["a", "b"]\nresolver = "2"\n', "a/Cargo.toml": MEMBER("a"), "a/src/lib.rs": SHELF + "pub mod deep;\n", "a/src/deep.rs": "pub fn x() {}\n",
       "b/Cargo.toml": MEMBER("b", 'a = { path = "../a" }\n'), "b/src/lib.rs": "// holds: uses nothing\npub fn both(x: u32) -> u32 { a::half(x) }\n", "b/src/main.rs": "fn main() { b::both(3); println!(\"{}\", a::half(4)); }\n"}
DAYS = "pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }\n"
BYE = "extern \"C\" fn f() { println!(\"bye\"); }\n#[used]\n#[link_section = \".fini_array\"]\nstatic FINI: extern \"C\" fn() = f;\n"
LEAVES = "// holds: uses exit\npub fn leave() { std::process::exit(0) }\n"
SCRIPT = 'fn main() { println!("cargo:rerun-if-env-changed=NOBODY\\ncargo:rustc-cfg=is_{}", 12); }\n'
MONTH = "if cfg!(is_13) { 13 } else { 12 }"
LINES = {**TWO, "a/src/lib.rs": DAYS, "a/src/deep.rs": "", "b/src/lib.rs": "pub fn f() -> u8 { a::days(12) }\npub static S: u8 = 3;\n", "b/src/main.rs": "fn main() { a::days(b::f()); }\n"}
# name: (the files at the start, the file for `check`, the steps). A step is {file: its new text, None if it's gone}. `serve` hears of each file
STORIES = {
    "function": (BASE, "src/lib.rs", [{"src/shelf.rs": READS}, {"src/shelf.rs": SHELF}, {"src/lib.rs": LIB.replace("% 12", "% 13")}, {"src/lib.rs": LIB.replace("pub fn now", "\n\npub fn later")}, {"src/lib.rs": LIB}]),
    "broken": (BASE, "src/lib.rs", [{"src/shelf.rs": "pub fn half(a: u32) -> u32 { a / }\n"}, {"src/shelf.rs": READS}, {"src/lib.rs": LIB + "pub fn bad() -> u8 { \"a\" }\n"}, {"src/lib.rs": LIB + "fn a(b: &mut u8) -> &mut u8 { let c = &mut *b; let d = &mut *b; *c = 1; d }\n"}, {"src/lib.rs": LIB}, {"src/lib.rs": LIB.replace("..=12", "13..=12 if")}, {"src/lib.rs": LIB}]),
    # A file that doesn't parse, or not to its end, or not at all, and names with a space in them
    "unread": ({**BASE, "src/lib.rs": LIB + "#[path = \"more rules.rs\"]\npub mod rules;\npub mod deep;\n#[cfg(test)]\nmod tests;\n", "src/more rules.rs": "// holds: gives ..=1\npub fn new_fn() -> u8 { 1 }\n", "src/deep/mod.rs": DAYS + "pub fn f() -> u8 { days(12) }\n", "src/tests.rs": "#[test]\nfn a() {}\n"}, "src/lib.rs", [
        {"src/more rules.rs": "pub fn new_fn() -> u8 { 1 }\npub fn b() {}\n"}, {"src/more rules.rs": "pub fn b() {}\n"}, {"src/shelf.rs": SHELF + "}\n"}, {"src/lib.rs": LIB}, {"src/shelf.rs": SHELF}, {"src/shelf.rs": "pub fn half(a: u32) -> u32 { \"a / 2 }\n"},
        {"src/lib.rs": LIB + "pub mod deep;\n"}, {"src/deep/mod.rs": DAYS + "pub fn f() -> u8 { days(13 }\n"}, {"src/shelf.rs": SHELF}, {"src/lib.rs": LIB}, {"src/lib.rs": LIB + "pub mod deep;\n"}, {"src/deep/mod.rs": DAYS + "pub fn f() -> u8 { days(13) }\n"}, {"src/lib.rs": LIB + "pub fn (\n"}, {"src/lib.rs": LIB}]),
    "unread two": (LINES, "b/src/lib.rs", [{"a/src/lib.rs": DAYS + "}\n"}, {"b/src/lib.rs": LINES["b/src/lib.rs"].replace("(12)", "(13)")}, {"a/src/lib.rs": DAYS}, {"b/src/main.rs": "fn main() { a::days(b::f()) \n"}, {"b/Cargo.toml": "[package\n"}, {"b/Cargo.toml": LINES["b/Cargo.toml"]}, {"b/src/main.rs": "fn main() { }\n"}]),
    # b doesn't know anything about a, and only the linker would bring them together
    "declared": ({**TWO, "b/Cargo.toml": MEMBER("b"), "b/src/main.rs": "fn main() {}\n", "a/src/lib.rs": "#[no_mangle]\npub extern \"C\" fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }\n", "b/src/lib.rs": "pub fn none() {}\n"}, "b/src/lib.rs", [
        {"b/src/lib.rs": "extern \"C\" { fn days(month: u8) -> u8; }\npub fn f() -> u8 { unsafe { days(13) } }\n"}, {"a/src/lib.rs": "#[no_mangle]\npub extern \"C\" fn days(month: u8) -> u8 { month * 2 }\n"}, {"a/src/lib.rs": "#[no_mangle]\npub extern \"C\" fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }\n"}, {"b/src/lib.rs": "extern \"C\" { fn hours(month: u8) -> u8; }\npub fn f() -> u8 { unsafe { hours(13) } }\n"}]),
    # A line that can't be read, in a file that only tests have
    "only tests": ({**BASE, "src/lib.rs": LIB + "#[cfg(test)]\nmod tests;\n", "src/tests.rs": "#[test]\nfn a() {}\n"}, "src/lib.rs", [
        {"src/tests.rs": "// holds: gives nothign\n#[test]\nfn a() {}\n"}, {"src/tests.rs": "// holds: gives nothign\nfn a( {}\n"}, {"src/tests.rs": "#[test]\nfn a() {}\n"}]),
    # Every file has the same time and the same length as before
    "locked": ({"Cargo.toml": MANIFEST, "src/lib.rs": "#![feature(core_intrinsics)]\npub fn three() -> u8 { 3 }\n"}, "src/lib.rs", [{"src/lib.rs": "#![feature(core_intrinsics)]\npub fn four() -> u8 { 4 }\n"}, {"src/lib.rs": "pub fn four() -> u8 { 4 }\n"},
        {"src/lib.rs": "#![feature /* a */ (core_intrinsics)]\npub fn five() -> u8 { 5 }\n"}, {"src/lib.rs": "pub fn five() -> u8 { threads }\n"}, {"src/lib.rs": "pub fn six() -> u8 { 6 }\n"}]),
    "stamp": ({"Cargo.toml": MANIFEST + "[features]\ndefault = [\"a\"]\na = []\nb = []\n", "src/lib.rs": "// holds: gives ..=3\npub fn answer() -> u8 { if cfg!(feature = \"b\") { 9 } else { 2 } }\n"}, "src/lib.rs", [
        {"Cargo.toml": MANIFEST + "[features]\ndefault = [\"b\"]\na = []\nb = []\n"}, {"src/lib.rs": "// holds: gives ..=9\npub fn answer() -> u8 { if cfg!(feature = \"b\") { 9 } else { 2 } }\n"}, {"src/lib.rs": "// holds: gives ..=9\npub fn answer() -> u8 { if cfg!(feature = \"a\") { 9 } else { 2 } }\n"}]),
    "files": (BASE, "src/lib.rs", [{"src/new.rs": "pub fn fresh() -> std::process::Command { std::process::Command::new(\"a\") }\n"}, {"src/lib.rs": "pub mod new;\n" + LIB}, {"src/new.rs": None}, {"src/lib.rs": LIB}, {"src/shelf.rs": None}, {"src/shelf/mod.rs": READS}, {"src/shelf/mod.rs": None, "src/shelf.rs": SHELF}, {"src/main.rs": "fn main() { println!(\"a\"); one::total(1); }\n"}, {"src/main.rs": "fn main() {}\n"}, {"src/main.rs": None}]),
    "manifest": (BASE, "src/lib.rs", [{"src/lib.rs": LIB + "#[cfg(feature = \"extra\")]\npub fn more() { println!(); }\n"}, {"Cargo.toml": MANIFEST + "[features]\ndefault = [\"extra\"]\nextra = []\n"}, {"Cargo.toml": MANIFEST + "[features]\nextra = []\n"}, {"Cargo.toml": "[package\n"}, {"Cargo.toml": MANIFEST}, {"Cargo.toml": MANIFEST + "[lib]\npath = \"src/shelf.rs\"\n"}]),
    "included": ({**BASE, "src/lib.rs": LIB + "include!(\"more.txt\");\n// holds: gives 0..=3\npub fn size() -> usize { include_str!(\"text.txt\").len() }\n", "src/more.txt": "pub fn put() -> u8 { 4 }\n", "src/text.txt": "abc"}, "src/lib.rs", [{"src/text.txt": "abcd"}, {"src/more.txt": "pub fn put() -> u8 { println!(); 4 }\n"}, {"src/text.txt": "a"}]),
    "script": ({**BASE, "build.rs": 'fn main() { println!("cargo:rerun-if-changed=build.rs"); println!("cargo:rustc-check-cfg=cfg(fast)"); }\n', "src/lib.rs": LIB + "#[cfg(fast)]\npub fn quick() { std::fs::remove_file(\"a\").ok(); }\n"}, "src/lib.rs", [{"build.rs": 'fn main() { println!("cargo:rustc-cfg=fast"); println!("cargo:rustc-check-cfg=cfg(fast)"); }\n'}, {"src/shelf.rs": READS}, {"build.rs": None}]),
    # The script reads files in a folder that it names, and nothing that `serve` hears of is a file of Rust
    "watched": ({"Cargo.toml": MANIFEST, "build.rs": 'fn main() { println!("cargo::rerun-if-changed=data"); let text = std::fs::read_to_string("data/deep/value").unwrap(); std::fs::write(std::env::var("OUT_DIR").unwrap() + "/made.rs", format!("pub const VALUE: u8 = {};", text.trim())).unwrap(); }\n',
        "data/deep/value": "5\n", "src/lib.rs": 'include!(concat!(env!("OUT_DIR"), "/made.rs"));\n' + DAYS + "pub fn f() -> u8 { days(VALUE) }\n"}, "src/lib.rs", [{"data/deep/value": "13\n"}, {"src/lib.rs": 'include!(concat!(env!("OUT_DIR"), "/made.rs"));\n' + DAYS + "pub fn g() -> u8 { days(VALUE) }\n"}, {"data/deep/value": "7\n"}, {"data/deep/other": "7\n"}]),
    # What the project brings along itself is no function of the system, whatever it's called
    "library in C": ({"Cargo.toml": MANIFEST, "src/lib.rs": 'extern "C" { fn atoi(s: *const i8) -> i32; fn strlen(s: *const i8) -> usize; }\n// holds: uses nothing\npub fn one() -> i32 { unsafe { atoi(c"1".as_ptr()) } }\n// holds: uses nothing\npub fn two() -> usize { unsafe { strlen(c"1".as_ptr()) } }\n', "my.c": "int puts(const char *); int atoi(const char *s) { return puts(s); } unsigned long strlen(const char *s) { return puts(s); }\n"}, "src/lib.rs", [
        {"build.rs": 'fn main() { let out = std::env::var("OUT_DIR").unwrap(); let run = |name: &str, args: &[String]| assert!(std::process::Command::new(name).args(args).status().unwrap().success()); run("cc", &["-fno-builtin".into(), "-c".into(), "my.c".into(), "-o".into(), format!("{out}/my.o")]); run("ar", &["rcs".into(), format!("{out}/libmy.a"), format!("{out}/my.o")]); println!("cargo::rustc-link-search=native={out}\\ncargo::rustc-link-lib=static=my\\ncargo::rerun-if-changed=my.c"); }\n'},
        {"my.c": "int puts(const char *); int atoi(const char *s) { return puts(s); }\n"}, {"build.rs": None}]),
    "workspace": (TWO, "b/src/lib.rs", [{"a/src/lib.rs": READS}, {"a/src/lib.rs": SHELF}, {"a/Cargo.toml": MEMBER("a") + "[features]\ndefault = [\"loud\"]\nloud = []\n", "a/src/lib.rs": SHELF.replace("a / 2 ", "if cfg!(feature = \"loud\") { println!() } a / 2 ")}, {"a/Cargo.toml": MEMBER("a") + "[features]\nloud = []\n"}, {"b/src/main.rs": "fn main() { a::half(4); }\n"}, {"a/src/lib.rs": "pub fn half(a: u32) -> u32 { a / }\n"}, {"a/src/lib.rs": READS}]),
    "member": (TWO, "a/src/lib.rs", [{"a/src/lib.rs": READS}, {"b/src/lib.rs": "pub fn none() {}\n", "b/src/main.rs": None}, {"b/Cargo.toml": None, "Cargo.toml": '[workspace]\nmembers = ["a"]\n'}]),
    "outside": ({**BASE, "Cargo.toml": MEMBER("one", 'other = { path = "../other" }\n'), "../other/Cargo.toml": MEMBER("other"), "../other/src/lib.rs": SHELF, "src/lib.rs": LIB.replace("shelf::half", "other::half")}, "src/lib.rs", [{"../other/src/lib.rs": READS}, {"../other/src/lib.rs": SHELF}, {"../other/Cargo.toml": MEMBER("other") + "[lib]\npath = \"src/new.rs\"\n", "../other/src/new.rs": READS}]),
    "macro": ({**BASE, "Cargo.toml": MEMBER("one", 'made = { path = "made" }\n') + "[workspace]\n", "made/Cargo.toml": MEMBER("made") + "[lib]\nproc-macro = true\n", "made/src/lib.rs": '#[proc_macro]\npub fn body(_: proc_macro::TokenStream) -> proc_macro::TokenStream { "3".parse().unwrap() }\n', "src/lib.rs": LIB + "// holds: gives 3\npub fn made() -> u8 { made::body!() }\n"}, "src/lib.rs", [
        {"made/src/lib.rs": '#[proc_macro]\npub fn body(_: proc_macro::TokenStream) -> proc_macro::TokenStream { "{ println!(); 4 }".parse().unwrap() }\n'}, {"src/shelf.rs": READS}, {"made/src/lib.rs": '#[proc_macro]\npub fn body(_: proc_macro::TokenStream) -> proc_macro::TokenStream { "3".parse().unwrap() }\n'}]),
    # The compiler writes the same for it, wherever the macro is used
    "made": ({**BASE, "src/lib.rs": DAYS + "pub mod by;\npub mod made;\n", "src/by.rs": "#[macro_export]\nmacro_rules! by { ($name:ident) => { pub fn $name(x: u8) -> u8 { $crate::days(x) } }; }\n", "src/made.rs": "crate::by!(one);\n"}, "src/made.rs", [
        {"src/made.rs": "\n\ncrate::by!(one);\n"}, {"src/made.rs": "crate::by!(two);\ncrate::by!(one);\n"}, {"src/by.rs": "\n#[macro_export]\nmacro_rules! by { ($name:ident) => { pub fn $name(x: u8) -> u8 { $crate::days(x % 3 + 1) } }; }\n"}, {"src/made.rs": "pub mod inner { crate::by!(one); }\n"}]),
    # Which workspace a package belongs to changes, and only the root says how a release gets built
    "joins": ({"../Cargo.toml": ROOT('["b"]', '["project"]', "true"), "Cargo.toml": MEMBER("a"), "src/lib.rs": "// holds: gives 1..=255\npub fn next(a: u8 /* holds: 1..=255 */) -> u8 { a + 1 }\n", "../b/Cargo.toml": MEMBER("b"), "../b/src/lib.rs": ""}, "src/lib.rs", [
        {"../Cargo.toml": ROOT('["project", "b"]', "[]", "true")}, {"../Cargo.toml": ROOT('["project", "b"]', "[]", "false")}, {"../Cargo.toml": ROOT('["project", "b"]', "[]", "true")}, {"../Cargo.toml": ROOT('["b"]', '["project"]', "true")}, {"Cargo.toml": MEMBER("a") + "[workspace]\n"}, {"Cargo.toml": MEMBER("a"), "../Cargo.toml": ROOT('["project", "b"]', "[]", "true")}]),
    "debug two": (TWO, "b/src/lib.rs", [{"a/src/lib.rs": "pub fn half(a: u32) -> u32 { debug_assert!({ println!(); true }); a / 2 }\n"}, {"b/src/main.rs": "fn main() { b::both(3); }\n"}, {"a/src/lib.rs": SHELF}]),
    "debug": (BASE, "src/lib.rs", [{"src/shelf.rs": "pub fn half(a: u32) -> u32 { debug_assert!({ println!(); true }); a / 2 }\n"}, {"src/shelf.rs": "pub fn half(a: u32) -> u32 { if cfg!(debug_assertions) { println!(); } a / 2 }\n"}, {"src/shelf.rs": SHELF}]),
    # What only a debug build does, in a piece of a function and in what a macro is made with
    "debug pieces": ({"Cargo.toml": MEMBER("one", 'made = { path = "made" }\n') + "[workspace]\n", "src/lib.rs": 'pub fn a() -> u8 { include!("body.txt") }\npub fn b() -> u8 { made::body!() }\n', "src/body.txt": "1",
        "made/Cargo.toml": MEMBER("made", 'words = { path = "words" }\n') + "[lib]\nproc-macro = true\n", "made/src/lib.rs": "#[proc_macro]\npub fn body(_: proc_macro::TokenStream) -> proc_macro::TokenStream { words::BODY.parse().unwrap() }\n",
        "made/words/Cargo.toml": MEMBER("words"), "made/words/src/lib.rs": 'pub const BODY: &str = "2";\n'}, "src/lib.rs", [
        {"src/body.txt": "{ debug_assert!({ println!(); true }); 1 }"}, {"src/body.txt": "3"}, {"made/words/src/lib.rs": 'pub const BODY: &str = "{ debug_assert!({ println!(); true }); 2 }";\n'}, {"made/words/src/lib.rs": 'pub const BODY: &str = "4";\n'}]),
    "panic abort": ({"Cargo.toml": MANIFEST + "[profile.release]\npanic = \"abort\"\n", "src/lib.rs": "struct Guard;\nimpl Drop for Guard { fn drop(&mut self) { println!(); } }\n// holds: uses nothing\npub fn f(x: u8) -> u8 { let g = Guard; let r = 10 / x; std::mem::forget(g); r }\n"}, "src/lib.rs", [
        {"Cargo.toml": MANIFEST + "[profile.release]\npanic = \"abort\"\n[profile.dev]\npanic = \"abort\"\n"}, {"Cargo.toml": MANIFEST + "[profile.release]\npanic = \"abort\"\n"}, {"Cargo.toml": MANIFEST}]),
    # What runs at the end goes with the module that had it, and comes with a dependency or a test
    "ends": ({"Cargo.toml": MANIFEST, "src/lib.rs": "pub mod bye;\n" + LEAVES, "src/bye.rs": BYE}, "src/lib.rs", [{"src/lib.rs": LEAVES}, {"src/bye.rs": None}, {"src/lib.rs": "pub mod bye;\n" + LEAVES, "src/bye.rs": BYE.replace(".fini", "\\x2efini")},
        {"src/bye.rs": BYE.replace(".fini_array", ".my_own")}, {"src/lib.rs": LEAVES}, {"tests/it.rs": "// holds: uses exit\nfn t() { one::leave() }\n#[test]\nfn a() { t() }\n"}, {"tests/it.rs": BYE + "// holds: uses exit\nfn t() { one::leave() }\n#[test]\nfn a() { t() }\n"}, {"tests/it.rs": None}]),
    # A test has one of our files as well, and then its child means something else there
    "shares": ({"Cargo.toml": MANIFEST, "src/lib.rs": "pub mod part;\npub fn hook() {}\n", "src/part/mod.rs": "mod child;\n// holds: uses nothing\npub fn part() { child::run() }\n", "src/part/child.rs": "pub fn run() {}\n"}, "src/part/mod.rs", [
        {"tests/it.rs": "#[path =\t\"../src/part/mod.rs\"] mod part;\nfn hook() { println!(); }\n#[test]\nfn a() { part::part() }\n"}, {"src/part/child.rs": "pub fn run() { crate::hook() }\n"}, {"tests/it.rs": "#[test]\nfn a() { one::part::part() }\n"}, {"src/part/child.rs": "pub fn run() {}\n"}]),
    "included piece": ({"Cargo.toml": MANIFEST, "src/piece.txt": "days(5)\n", "src/lib.rs": DAYS + "pub fn f() -> u8 {\n    include!(\"piece.txt\")\n}\n"}, "src/lib.rs", [
        {"src/piece.txt": "days(13)\n"}, {"src/lib.rs": DAYS + "pub fn f() -> u8 {\n\n    include!(\"piece.txt\")\n}\n"}, {"src/piece.txt": "days(7)\n"}]),
    # Lines that matter to somebody else, calls that belong to no function, and files that no part has
    "lines two": (LINES, "b/src/lib.rs", [{"a/src/lib.rs": DAYS.replace("=12", "=11")}, {"a/src/lib.rs": DAYS.replace(" /* holds: 1..=12 */", "")}, {"a/src/lib.rs": DAYS}, {"b/src/lib.rs": LINES["b/src/lib.rs"].replace("(12)", "(13)")}, {"a/src/lib.rs": DAYS.replace("=12", "=13")},
        {"a/src/lib.rs": DAYS.replace("pub fn", "// holds: gives 1..=3\npub fn")}, {"a/src/lib.rs": DAYS + "pub mod more;\n", "a/src/more.rs": "pub fn wide(x: u8 /* holds: 1..=3 */) -> u8 { x }\n"}, {"b/src/main.rs": "fn main() { a::more::wide(4); }\n"}]),
    "loose": ({"Cargo.toml": MANIFEST, "src/lib.rs": DAYS + "pub static S: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| days(12));\ntype Digit = u8; // holds: ..=9\npub fn f(x: Digit) -> Digit { x }\n"}, "src/lib.rs", [
        {"src/lib.rs": DAYS + "pub static S: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| days(13));\n"}, {"src/lib.rs": DAYS + "pub static S: u8 = 3;\ntype Digit = u8; // holds: ..=9\n"}, {"src/lib.rs": DAYS + "pub fn f() -> u8 { days(12) }\n"}, {"src/lib.rs": DAYS + "#[cfg(windows)]\npub fn f() -> u8 { days(13) }\n"}, {"src/lib.rs": DAYS}]),
    "strays": ({"Cargo.toml": MANIFEST + "[features]\nextra = []\n", "src/lib.rs": DAYS + "#[cfg(feature = \"extra\")]\npub mod extra;\n", "src/extra.rs": "pub fn more() -> u8 { crate::days(13) }\n"}, "src/lib.rs", [
        {"src/extra.rs": "pub fn more() -> u8 { 3 }\n"}, {"examples/show.rs": "fn main() { one::days(13); }\n"}, {"src/lib.rs": DAYS.replace("days", "length") + "#[cfg(feature = \"extra\")]\npub mod extra;\n"}, {"src/lib.rs": DAYS + "pub mod extra;\n"}, {"examples/show.rs": None}, {"tests/all.rs": "#[test]\nfn all() { one::days(14); }\n"}]),
    # Examples and tests that say nothing themselves count if they call something with a line, and not any more if they don't
    "called": ({"Cargo.toml": MANIFEST + "[features]\nmore = []\n", "src/lib.rs": "pub fn days(m: u8) -> u8 { m }\n", "tests/all.rs": "#[test]\nfn all() { one::days(14); }\n", "examples/show.rs": "fn main() { one::days(12); }\n"}, "src/lib.rs", [
        {"src/lib.rs": DAYS}, {"tests/all.rs": "#[test]\nfn all() { one::days(5); }\n"}, {"examples/show.rs": "fn main() { one::length(13); }\n"}, {"src/lib.rs": DAYS + "pub use days as length;\n"}, {"tests/all.rs": "fn no( { one::days(13) }\n"},
        {"src/lib.rs": DAYS.replace("=12", "=13") + "pub use days as length;\n"}, {"tests/all.rs": "// holds: gives 1..=12\nfn b() -> u8 { one::days(12) }\n#[test]\nfn a() { b(); }\n"}, {"Cargo.toml": MANIFEST + "[features]\nmore = []\n[dev-dependencies]\none = { path = \".\", features = [\"more\"] }\n"},
        {"Cargo.toml": MANIFEST}, {"examples/show.rs": None}, {"src/lib.rs": "pub fn days(m: u8) -> u8 { m }\n"}]),
    # The last ones, because they take `RUSTUP_TOOLCHAIN` away. Since 1.100, cargo calls all build scripts the same, and what they say and what they're made of stands somewhere else
    "scripts": ({"Cargo.toml": MANIFEST + '[dependencies]\ntwo = { path = "two" }\n[workspace]\n', "rust-toolchain.toml": '[toolchain]\nchannel = "1.101.0"\n', "build.rs": "mod says;\n" + SCRIPT.replace("12", "says::MONTH"), "says.rs": "pub const MONTH: u8 = 12;\n",
        "src/lib.rs": f"pub fn f() -> u8 {{ two::days({MONTH}) }}\n", "two/Cargo.toml": MANIFEST.replace("one", "two"), "two/build.rs": SCRIPT, "two/src/lib.rs": DAYS + f"pub fn g() -> u8 {{ days({MONTH}) }}\n"}, "src/lib.rs", [
        {"says.rs": "pub const MONTH: u8 = 13;\n"}, {"two/build.rs": SCRIPT.replace("12", "13")}, {"says.rs": "pub const MONTH: u8 = 12;\n"}, {"two/build.rs": None}]),
    # `pipe` came with 1.87
    "toolchain": ({"Cargo.toml": MANIFEST, "rust-toolchain.toml": '[toolchain]\nchannel = "1.101.0"\n', "src/lib.rs": "// holds: gives 1\npub fn one() -> u8 { let _ = std::io::pipe; 1 }\n"}, "src/lib.rs", [
        {"rust-toolchain.toml": '[toolchain]\nchannel = "1.85.0"\n'}, {"src/lib.rs": "// holds: gives 1\npub fn one() -> u8 { 1 }\n"}, {"rust-toolchain.toml": None}, {"rust-toolchain.toml": '[toolchain]\nchannel = "1.85.0"\n'}]),
}
def answers(lines):
    found = {}
    for line in lines:
        one = json.loads(line); key = (one.get("file"), one.get("function"), one.get("line") if "error" in one else None)
        while key in found: key += ("+",)
        found[key] = one
    return found
def shown(all_): return {" ".join(map(str, key)): one for key, one in all_.items()}
class Serve:
    def __init__(self, folder, cache):
        self.p = subprocess.Popen([PROGRAM, "serve", folder], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env={**os.environ, "HOLDS_CACHE": cache}); self.known = {}; self.read()
    def read(self):
        lines = []
        for line in self.p.stdout:
            if json.loads(line).get("done"): break
            lines.append(line)
        else: sys.exit("serve ended")
        for one in map(json.loads, lines):
            if one.get("function") is None:
                gone = one.pop("gone", False); text = json.dumps(one, sort_keys=True); self.all_ = getattr(self, "all_", {})
                if gone: del self.all_[text]
                else: self.all_[text] = one
        self.loose = [one for _, one in sorted(getattr(self, "all_", {}).items())]; self.errors = [one for one in self.loose if "error" in one]
        for one in map(json.loads, lines):
            if one.get("function") is None: continue
            key = (one["file"], one["function"], one.get("project", ""))  # another project may say something else about it
            if one.get("gone"): del self.known[key]
            else: self.known[key] = one
    def tell(self, path): self.p.stdin.write(path + "\n"); self.p.stdin.flush(); self.read()
def check(cache, *files):
    ran = subprocess.run([PROGRAM, "check", *files], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}); return ran.returncode, answers(ran.stdout.splitlines())
def is_there(version): return subprocess.run(["rustc", "+" + version, "-V"], capture_output=True, env={**os.environ, "RUSTUP_AUTO_INSTALL": "0"}).returncode == 0
failed = 0
for name, (files, asked, steps) in STORIES.items():
    if sys.argv[1:] and name not in sys.argv[1:]: continue
    if "rust-toolchain.toml" in files: os.environ.pop("RUSTUP_TOOLCHAIN", None)  # that would count more than what stands in the project
    absent = [one for one in sorted(set(re.findall('channel = "(.+?)"', "".join(map(str, [files, *steps]))))) if not is_there(one)]
    if absent: print(f"{name}: SKIPPED, not installed: Rust {', '.join(absent)}"); continue
    with moment.folder("edits") as top:
        folder = top + "/project"
        def write(files):
            for path, text in files.items():
                path = f"{folder}/{path}"; os.makedirs(os.path.dirname(path), exist_ok=True)
                if text is None: os.remove(path)
                else: open(path, "w").write(text)
                if name == "stamp": os.utime(path, (10**9, 10**9))
        write(files); serve = Serve(folder, top + "/serve")
        for at, step in enumerate([{}, *steps]):
            write(step)
            for path in step: serve.tell(path)
            fresh = Serve(folder, f"{top}/fresh{at}"); fresh.p.stdin.close(); fresh.p.wait(); wrong = []
            if [one["error"] for one in serve.errors] != [one["error"] for one in fresh.errors]: wrong.append(f"serve's errors {serve.errors}, a new one's {fresh.errors}")
            if serve.loose != fresh.loose: wrong.append(f"loose in serve {serve.loose}, in a new one {fresh.loose}")
            if serve.known != fresh.known: wrong += [f"serve {serve.known.get(key)}\n      new   {fresh.known.get(key)}" for key in {**serve.known, **fresh.known} if serve.known.get(key) != fresh.known.get(key)]
            old, new = check(top + "/check", f"{folder}/{asked}"), check(f"{top}/new{at}", f"{folder}/{asked}")
            # `check` can only be about the files that it's given, and those have to be the same in `serve`
            is_lost = any(one["file"].endswith("Cargo.toml") for one in fresh.errors)  # then `check` can't know what the other packages say
            mine = lambda all_: {key[1]: {**{a: b for a, b in one.items() if a != "project"}, "file": asked, "types": None if is_lost else one.get("types")} for key, one in all_.items() if key[1] and (asked.endswith(key[0]) or key[0] == "project/" + asked)}  # `check` names it from the folder of the workspace
            is_stray = any("isn't part of this build" in (one["open"] or "") for one in mine(fresh.known).values())  # `check` tries to compile such a file by itself
            if not is_stray and mine(new[1]) != mine(fresh.known): wrong.append(f"check of {asked} {mine(new[1])}\n      and serve {mine(fresh.known)}")
            if old != new: wrong.append(f"check, exit {old[0]} and with a new cache {new[0]}\n" + "\n".join(f"      old {old[1].get(key)}\n      new {new[1].get(key)}" for key in {**old[1], **new[1]} if old[1].get(key) != new[1].get(key)))
            print(f"{name} {at}: exit {new[0]}, {len(new[1])} answers, {len(fresh.known)} in all, {len(fresh.errors)} errors" + "".join("\n   DIFFERENT " + one for one in wrong)); failed += len(wrong)
        serve.p.stdin.close(); serve.p.wait()
sys.exit(failed > 0)
