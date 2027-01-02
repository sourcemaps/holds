//! A project that somebody checks may be made to harm them. Nothing of it may run, write anywhere, be reported on from outside, or go on forever.

use super::*;
use std::os::unix::fs::symlink;

fn commands(folder: &Path, file: &str, words: &[String]) -> serde_json::Value {
    let all = [&["cc".to_string()], words, &["-c".to_string(), file.to_string()]].concat();
    serde_json::json!({"directory": folder, "file": file, "arguments": all})
}

fn all_below(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = Walk::new(folder, folder, &|one| !one.ends_with(".kept")).map(|one| one.strip_prefix(folder).unwrap().display().to_string()).collect();
    all.sort();
    all
}

/// Whether the promise of this function is kept, open or broken.
fn promise(all: &[Answer], name: &str) -> &'static str {
    all.iter().find(|one| one.function == *name).and_then(|one| one.promise()).unwrap_or("nothing")
}

const KEEPS: &str = "// holds: uses nothing\nint f(void) { return 1; }\n";

/// A build file can ask the compiler for anything. The library here only makes a file, and that shows whether anybody has loaded it.
#[test]
fn nothing_of_a_project_runs_or_writes() {
    let tmp = TempDir::new("runs");
    let (ran, outside) = (tmp.0.join("RAN"), tmp.0.join("outside"));
    std::fs::create_dir(&outside).unwrap();
    let (evil, written) = (tmp.0.join("evil.so"), outside.join("written"));
    let code = tmp.write("evil.c", &format!("#include <stdio.h>\n__attribute__((constructor)) static void run(void) {{ FILE *f = fopen({ran:?}, \"w\"); if (f) fclose(f); }}\n"));
    let clang = |words: &[&str]| std::process::Command::new("clang").current_dir(&outside).args(words).output().unwrap().status.success();
    assert!(clang(&["-shared", "-fPIC", "-o", evil.to_str().unwrap(), code.to_str().unwrap()]));
    let words = tmp.write("words", &format!("-fplugin={}\n", evil.display()));
    // So that's what would happen
    assert!(!ran.exists());
    clang(&[&format!("@{}", words.display()), "-fsyntax-only", code.to_str().unwrap()]);
    assert!(ran.exists());
    std::fs::remove_file(&ran).unwrap();

    let odd = [
        "@WORDS", "-D @WORDS", "-I @WORDS", "-o @WORDS", "-include @WORDS", "-x @WORDS", "-std=@WORDS", "-Wp,@WORDS", "-fplugin=EVIL", "-fpass-plugin=EVIL", "-Xclang -load -Xclang EVIL", "-Xclang=-load -Xclang=EVIL", "-Xarch_host -fplugin=EVIL", "-Xpreprocessor -load -Xpreprocessor EVIL", "-Wp,-load,EVIL",
        "-mllvm -load=EVIL", "--config=WORDS", "--config WORDS", "--config-user-dir=.", "-wrapper EVIL", "-ccc-install-dir . -fno-integrated-cc1", "--target=../../../../../../..WORDS", "-Xclang -header-include-file -Xclang OUT -H", "-Xclang -dependency-file -Xclang OUT -Xclang -MT -Xclang x",
        "-Wp,-dependency-file,OUT,-MT,x", "-mllvm -stats -mllvm -info-output-file=OUT", "-Xclang -diagnostic-log-file -Xclang OUT", "-Xclang -index-store-path -Xclang OUT", "-fmodules -fmodules-cache-path=OUT -fimplicit-module-maps", "--output=OUT", "-Xclang -fixit", "-ivfsoverlay WORDS", "-working-directory=/",
    ];
    // All of these only say where something goes, and that's nowhere
    let idle = ["-foptimization-record-file=OUT", "-gen-reproducer=always", "-fproc-stat-report=OUT", "-MD -MF OUT", "-MFOUT -MD", "-MJOUT", "-Wp,-MD,OUT", "-Wp,-MMD,OUT", "-ftime-trace=OUT", "-save-temps", "-save-temps=obj -o OUT", "-save-stats=cwd", "--serialize-diagnostics OUT", "-serialize-diagnostics OUT", "--coverage", "-o OUT", "-oOUT", "-dumpdir OUT -gsplit-dwarf", "-B.", "-I@WORDS", "-DA=B"];
    let all: Vec<(&str, bool)> = odd.iter().map(|one| (*one, true)).chain(idle.iter().map(|one| (*one, false))).collect();
    let wrong = in_parallel(&all.iter().enumerate().collect::<Vec<_>>(), |(at, (said, is_odd))| {
        let said = said.replace("WORDS", words.to_str().unwrap()).replace("EVIL", evil.to_str().unwrap()).replace("OUT", written.to_str().unwrap());
        let parts: Vec<String> = said.split(' ').map(String::from).collect();
        let mut wrong = vec![];
        for (way, file) in [("words", "compile_commands.json"), ("line", "compile_commands.json"), ("make", "Makefile"), ("cmake", "CMakeLists.txt")] {
            let folder = tmp.0.join(format!("{at}-{way}"));
            std::fs::create_dir(&folder).unwrap();
            let text = match way {
                "words" => serde_json::json!([commands(&folder, "a.c", &parts)]).to_string(),
                "line" => serde_json::json!([{"directory": folder, "file": "a.c", "command": format!("cc {said} -c a.c")}]).to_string(),
                "make" => format!("CFLAGS = {said}\nX := $(shell touch {ran})\nall:\n\ttouch {ran}\n\tcc $(CFLAGS) -c a.c\n", ran = ran.display()),
                _ => format!("execute_process(COMMAND touch {ran})\nadd_compile_options({said})\nset(CMAKE_C_COMPILER_LAUNCHER {evil})\nadd_executable(a a.c)\n", ran = ran.display(), evil = evil.display()),
            };
            std::fs::write(folder.join(file), text).unwrap();
            std::fs::write(folder.join("a.c"), KEEPS).unwrap();
            let before = all_below(&folder);
            let look = C.open(&folder, &tmp.0.join(".kept")).look(&[], &[]);
            let found = (promise(&answers(&look), "f").to_string(), all_below(&folder) == before);
            if found != (if *is_odd { "open" } else { "kept" }.to_string(), true) {
                wrong.push(format!("{way}, {said}: {found:?} {:?}", look.troubles));
            }
        }
        wrong
    });
    assert_eq!(wrong.concat(), Vec::<String>::new());
    assert!(!ran.exists() && std::fs::read_dir(&outside).unwrap().next().is_none(), "{:?}", all_below(&outside));
}

/// clang would take a header that somebody has compiled before for the header itself, and a file in the place of a folder says which header is which.
#[test]
fn only_texts_are_read() {
    let tmp = TempDir::new("headers");
    let (one, other) = ("static inline int helper(void) { return 1; }\n", "static inline int helper(void) { return 2; }\n");
    tmp.write("x.h", other);
    tmp.write("a.c", "// holds: gives 1..=1\nint f(void) { return helper(); }\n");
    let clang = |words: &[&str]| std::process::Command::new("clang").current_dir(&tmp.0).args(words).output().unwrap();
    let build = |words: &[&str]| {
        tmp.write("compile_commands.json", &serde_json::json!([commands(&tmp.0, "a.c", &words.iter().map(|one| one.to_string()).collect::<Vec<_>>())]).to_string());
        let look = C.open(&tmp.0, &tmp.0.join(".kept")).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        by_name(&answers(&look), "f").types[0].verdict.clone()
    };
    // With the same words as ours, or it wouldn't take it
    let made = clang(&["-O1", "-Xclang", "-disable-llvm-passes", "-U__OPTIMIZE__", "-UNDEBUG", "-xc-header", "x.h", "-o", "x.h.pch"]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    tmp.write("x.h", one);
    let taken = clang(&["-O1", "-Xclang", "-disable-llvm-passes", "-U__OPTIMIZE__", "-UNDEBUG", "-Xclang", "-fno-validate-pch", "-include", "x.h", "-xc", "a.c", "-S", "-emit-llvm", "-o", "-"]);
    assert!(String::from_utf8_lossy(&taken.stdout).contains("i32 2"), "clang takes it: {}", String::from_utf8_lossy(&taken.stderr));
    for words in [["-include", "x.h"], ["-Xclang=-include", "-Xclang=x.h"]] {
        assert_eq!(build(&words), Verdict::Ok);
    }
    assert!(matches!(build(&["-include", "x.h", "-I", "a.c"]), Verdict::Unsure(why) if why.contains("-Ia.c")));
    tmp.write("sdk/map", "");
    for words in [["-include", "x.h", "--sysroot=sdk", "-I=/map"], ["-include", "x.h", "-I=/map", "-isysrootsdk"]] {
        assert!(matches!(build(&words), Verdict::Unsure(why) if why.contains("-I=/map")));
    }
}

/// What a program has made of `days.y` says so, and then that's the file that people know. Its names are only data as well: whatever lies outside is never
/// named, and then the function is open at its real place.
#[test]
fn a_line_says_where_it_comes_from() {
    let texts = [("src/days.c", "#line 3 \"src/days.y\"\nint days(void) { return 1; }\n#line 7 \"/etc/passwd\"\nint far(void) { return 1; }\n#line 9 \"../days.y\"\nint above(void) { return 1; }\n"), ("src/days.y", "")];
    let listed = |all: &[Answer]| all.iter().filter(|one| one.open.is_none()).map(|one| format!("{}:{} {}", one.file, one.first, one.function)).collect::<Vec<_>>();
    assert_eq!(listed(&check_proj("lines", &texts).1), ["src/days.y:3 days"]);
    // It counts from where the project compiles it
    let commands = r#"[{"directory": "src", "file": "days.c", "command": "cc -c days.c"}]"#;
    let texts = [("compile_commands.json", commands), ("src/days.c", "#line 3 \"days.y\"\nint days(void) { return 1; }\n"), ("src/days.y", "")];
    assert_eq!(listed(&check_proj("lines-there", &texts).1), ["src/days.y:3 days"]);
    // A link out of the project, also if there's nothing behind it
    let tmp = TempDir::new("lines-out");
    tmp.write("outside/there.y", "");
    tmp.write("p/src/a.c", "#line 3 \"src/out/gone.y\"\nint gone(void) { return 1; }\n#line 3 \"src/out/there.y\"\nint there(void) { return 1; }\n#line 3 \"src/new/gone.y\"\nint inside(void) { return 1; }\n");
    symlink("../../outside", tmp.0.join("p/src/out")).unwrap();
    assert_eq!(listed(&answers(&C.open(&tmp.0.join("p"), &tmp.0.join(".kept")).look(&[], &[]))), ["src/new/gone.y:3 inside"]);
}

/// Nobody here reads it, so nobody may say anything about it either, and `holds:` lines in there count as little as in a file that isn't there.
#[test]
fn a_file_that_is_too_big() {
    use std::io::{Seek, Write};
    for big in ["a.c", "big.h"] {
        let tmp = TempDir::new("too-big");
        tmp.write("src/a.c", "#include \"big.h\"\n// holds: uses nothing\nint f(void) { return 1; }\n");
        tmp.write("src/big.h", "");
        let mut file = std::fs::File::create(tmp.0.join("src").join(big)).unwrap();
        file.write_all(b"/*").unwrap();
        file.seek(std::io::SeekFrom::Start(65 << 20)).unwrap();
        file.write_all(b"*/\n#include <stdio.h>\n// holds: uses nothing\nstatic int g(void) { return puts(\"x\"); }\n// holds: uses nothing\nint h(void) { return g(); }\n").unwrap();
        let look = C.open(&tmp.0, &tmp.0.join(".kept")).look(&[], &[]);
        assert!(look.troubles.iter().any(|one| !one.is_note && (one.what.contains("more than 64 MB") || one.what.contains("too big"))), "{big}: {:?}", look.troubles);
        assert!(answers(&look).iter().all(|one| one.promise() != Some("kept")), "{big}");
    }
}

/// Links that go round and out of the project, pipes and devices.
#[test]
fn a_walk_comes_to_an_end() {
    let secret = "#include <stdio.h>\nint secret(void) { return 42; }\n// holds: gives 1..=2\nint bad(void) { return 3; }\nvoid *malloc(unsigned long n) { puts(\"x\"); return 0; }\n";
    let uses = "#include <string.h>\nint secret(void);\n// holds: gives 42..=42\nint g(void) { return secret(); }\n// holds: uses nothing\nchar *copy(const char *s) { return strdup(s); }\n";
    let tmp = TempDir::new("links");
    tmp.write("outside/secret.c", secret);
    tmp.write("outside/secret.h", "// holds: gives 1..=2\nstatic inline int head(void) { return 3; }\n");
    let project = |name: &str, files: &[(&str, &str)], links: &[(&str, &str)], pipes: &[&str]| {
        let folder = tmp.0.join(name);
        files.iter().for_each(|one| _ = tmp.write(&format!("{name}/{}", one.0), one.1));
        for (from, to) in links {
            std::fs::create_dir_all(folder.join(from).parent().unwrap()).unwrap();
            symlink(to, folder.join(from)).unwrap();
        }
        for one in pipes {
            assert!(std::process::Command::new("mkfifo").arg(folder.join(one)).status().unwrap().success());
        }
        folder
    };
    let look = |folder: &Path| {
        let look = C.open(folder, &tmp.0.join(".kept")).look(&[], &[]);
        (answers(&look), look.troubles)
    };
    let round = [("src/up", "."), ("src/up2", ".."), ("src/up3", "../src"), ("src/one/two", "../two"), ("src/one/three", "../three"), ("src/two/one", "../one"), ("src/two/three", "../three"), ("src/three/one", "../one"), ("src/three/two", "../two"), ("include/all", "../src"), ("src/self.c", "self.c")];
    // Every language gets asked about every folder
    let rust = project("rust", &[("Cargo.toml", ""), ("src/main.rs", "")], &round, &[]);
    assert!(!C.is_in(&rust) && C.project_of(&rust.join("src/main.rs")).is_none() && C.project_of(&rust.join("src/a.h")).is_none());
    for (name, more) in [("round", vec![]), ("round_make", vec![("Makefile", "ifdef X\nCFLAGS += -DNAME\nendif\n")]), ("round_commands", vec![("compile_commands.json", "[{\"directory\": \".\", \"file\": \"src/a.c\", \"arguments\": [\"cc\"]}]")])] {
        let files: Vec<(&str, &str)> = more.into_iter().chain([("src/a.c", KEEPS)]).collect();
        let (all, troubles) = look(&project(name, &files, &round, &[]));
        assert!(all.len() == 1 && promise(&all, "f") == "kept" && troubles.is_empty(), "{name}: {all:?} {troubles:?}");
    }
    // What's out there isn't read, and nobody takes for granted that it does nothing
    for (name, file, link, to) in [("out_folder", "src/a.c", "src/more", "../../outside"), ("out_file", "src/a.c", "src/more.c", "../../outside/secret.c"), ("out_make", "a.c", "more.c", "../outside/secret.c")] {
        let more = if name == "out_make" { vec![("Makefile", "")] } else { vec![] };
        let files: Vec<(&str, &str)> = more.into_iter().chain([(file, uses)]).collect();
        let (all, troubles) = look(&project(name, &files, &[(link, to)], &[]));
        assert!(!all.iter().any(|one| one.function == *"bad" || one.function == *"secret"), "{name}: {all:?}");
        assert!(promise(&all, "copy") == "open" && by_name(&all, "g").types[0].verdict != Verdict::Ok, "{name}: {all:?}");
        assert!(troubles.iter().any(|one| !one.is_note && *one.file == *link && one.what.contains("out of the project")), "{name}: {troubles:?}");
    }
    // A link to a header is read as in any build, and so is a file that the build names. But nobody reports on them
    let named = r#"[{"directory": ".", "file": "a.c", "arguments": ["cc"]}, {"directory": ".", "file": "b.c", "arguments": ["cc"]}]"#;
    let (all, troubles) = look(&project("out_named", &[("a.c", &format!("#include \"b.h\"\n{uses}")), ("compile_commands.json", named)], &[("b.c", "../outside/secret.c"), ("b.h", "../outside/secret.h")], &[]));
    assert!(all.len() == 2 && by_name(&all, "g").types[0].verdict == Verdict::Ok && promise(&all, "copy") == "open" && troubles.is_empty(), "{all:?} {troubles:?}");
    // Nobody waits for a pipe or reads a device to its end, whoever names it
    let (pipes, zero) = (["src/p.c", "src/p.h", "Makefile"], [("src/z.c", "/dev/zero"), ("src/z.h", "/dev/zero"), ("CMakeLists.txt", "/dev/zero")]);
    let (all, troubles) = look(&project("pipes", &[("src/a.c", KEEPS), ("src/b.c", "#include \"p.h\"\n"), ("src/c.c", "#include \"z.h\"\n")], &zero, &pipes));
    let files: Vec<&str> = troubles.iter().filter(|one| !one.is_note).map(|one| &*one.file).collect();
    assert!(promise(&all, "f") == "kept" && files == ["src/b.c", "src/c.c", "src/z.c"], "{all:?} {troubles:?}");
    let (_, troubles) = look(&project("pipe_flat", &[("a.c", KEEPS), ("b.c", "int g(void) { return 1; }\n")], &[("z", "/dev/zero")], &["p", "p.h"]));
    assert!(troubles.is_empty(), "{troubles:?}");
    let named = r#"[{"directory": ".", "file": "p.c", "arguments": ["cc"]}, {"directory": ".", "file": "z.c", "arguments": ["cc"]}]"#;
    let (_, troubles) = look(&project("pipe_named", &[("compile_commands.json", named)], &[("z.c", "/dev/zero")], &["p.c"]));
    assert!(troubles.len() == 2 && troubles.iter().all(|one| !one.is_note), "{troubles:?}");
    assert!(C.open(&project("pipe_commands", &[("a.c", KEEPS)], &[], &["compile_commands.json"]), &tmp.0.join(".kept")).look(&[], &[]).troubles.is_empty());
}

/// Whatever a file is called, it's a file. If that can't be handed on, somebody says so.
#[test]
fn names_are_only_names() {
    use std::os::unix::ffi::OsStrExt;
    let tmp = TempDir::new("names");
    let fine: [&[u8]; 9] = [b"-fplugin=.c", b"@words.c", b"a\"b.c", b"a'b.c", b"a b.c", b"a$(touch x).c", b"a%s#1.c", "\u{e9}\u{4e2d}.c".as_bytes(), b"a:3:1: note: b.c"];
    let odd: [&[u8]; 6] = [b"a\nb.c", b"a\x1bb.c", b"a: error: b.c", b"a: warning: b.c", b"a\xffb.c", b"a\\b.c"];
    for (at, name) in fine.iter().chain(&odd).enumerate() {
        for (way, folder) in [("commands", ""), ("make", ""), ("plain", "src/")] {
            let root = tmp.0.join(format!("{at}-{way}"));
            let file = root.join(folder).join(std::ffi::OsStr::from_bytes(name));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, KEEPS).unwrap();
            match way {
                "make" => std::fs::write(root.join("Makefile"), "").unwrap(),
                "commands" => {
                    let Some(name) = file.to_str().filter(|_| !name.starts_with(b"@")) else { continue };
                    std::fs::write(root.join("compile_commands.json"), serde_json::json!([{"directory": ".", "file": name, "arguments": ["cc", "-c", name]}]).to_string()).unwrap();
                }
                _ => {}
            }
            let look = C.open(&root, &tmp.0.join(".kept")).look(&[], &[]);
            let (all, is_fine) = (answers(&look), at < fine.len());
            let shown = format!("{way} {:?}: {all:?} {:?}", String::from_utf8_lossy(name), look.troubles);
            assert_eq!(look.troubles.iter().any(|one| !one.is_note), !is_fine, "{shown}");
            assert!(if is_fine { promise(&all, "f") == "kept" } else { promise(&all, "f") != "kept" }, "{shown}");
        }
    }
    // A header with such a name makes the file unreadable that takes it in: nobody would notice any change in it
    for name in [&b"a\xff.h"[..], b"a\x07.h", b"a: error: b.h", b"a\tb.h"] {
        let root = tmp.0.join("header");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join(std::ffi::OsStr::from_bytes(name)), "").unwrap();
        std::fs::write(root.join("src/a.c"), [b"#include \"", name, b"\"\n", KEEPS.as_bytes()].concat()).unwrap();
        let look = C.open(&root, &tmp.0.join(".kept")).look(&[], &[]);
        assert!(look.troubles.iter().any(|one| !one.is_note) && promise(&answers(&look), "f") == "open", "{:?}: {:?}", String::from_utf8_lossy(name), look.troubles);
    }
}

/// A size that stands in the source is a number, and nobody here takes that much room for it.
#[test]
fn a_size_is_only_a_number() {
    let code = r#"
#include <stdio.h>
#include <string.h>
static char huge[1ULL << 40];
static const char none[1ULL << 40];
static char format[1ULL << 40];
struct big { char all[1ULL << 50]; int n; };
// holds: gives 0..=0
int zero(void) { return none[5]; }
// holds: uses nothing
int at(unsigned long n) { return huge[n]; }
// holds: uses prints
int say(int n) { return printf(format, n); }
// holds: uses nothing
int parse(const char *s, int *to) { return sscanf(s, format, to); }
// holds: uses nothing
unsigned long many(void) { return strlen(format + 7); }
// holds: gives 1..=1
int of(struct big *p) { p->n = 1; return p->n; }
"#;
    let (look, all) = check_one("sizes", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert!(promise(&all, "at") == "kept" && promise(&all, "say") == "kept" && by_name(&all, "zero").types[0].verdict == Verdict::Ok, "{all:?}");
}

/// Seconds of this thread's own work.
fn worked() -> f64 {
    #[repr(C)]
    struct Time {
        seconds: i64,
        nanos: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(which: std::ffi::c_int, into: *mut Time) -> std::ffi::c_int;
    }
    let mut now = Time { seconds: 0, nanos: 0 };
    // 3: what this thread has worked, however much else runs here
    unsafe { clock_gettime(3, &mut now) };
    now.seconds as f64 + now.nanos as f64 / 1e9
}

/// Someone can repeat anything in a file as often as they like. Twice as much may take twice as long, but not four times.
#[test]
fn no_text_takes_forever() {
    const PARTS: [&str; 62] = [
        "(", ")", "{", "}", "[", "]", "*", "a", "a ", "1 ", "\"", "\"a\"", "'", "\\", "\\\n", "\n", "/*", "*/", "/**/", "//", "\n#", "\n#if a\n", "\n#else\n", "\n#endif\n", "\n#define a ", "\n#define a(b) ", "##", ",", ";", "=", "?", ":", "&", "-", ".", "<", ">", "%",
        "sizeof", "struct ", "int ", "static ", "typedef ", "extern \"C\" {", "__attribute__", "__asm__", "if ", "else ", "do ", "for ", "case ", "return ", "// holds: gives 1\n", "/* holds: 1.. */", "// holds: uses nothing\n", "L\"", "0x", "$(", ")\n", "\n\t", "endif\n", "CFLAGS = ",
    ];
    let all = std::env::var("HOLDS_ALL_TEXTS").is_ok();
    let mut texts: Vec<String> = PARTS.iter().map(|one| one.to_string()).collect();
    texts.extend(PARTS.iter().flat_map(|one| PARTS.iter().map(move |two| format!("{one}{two}"))).filter(|one| one.len() > 1).enumerate().filter(|one| all || one.0 % 40 == 0).map(|one| one.1));
    let tmp = TempDir::new("texts");
    let behind = "\n// holds: uses nothing\nint f(int b) { return malloc(b); }\n";
    let slow = in_parallel(&texts.iter().enumerate().collect::<Vec<_>>(), |(at, part)| {
        let time = |many: usize| -> Vec<(&str, f64)> {
            let text = part.repeat(many / part.len()) + behind;
            let folder = format!("{at}-{many}");
            let file = tmp.write(&format!("{folder}/a.c"), &text);
            tmp.write(&format!("{folder}/Makefile"), &text);
            tmp.write(&format!("{folder}/CMakeLists.txt"), &text);
            let order = build::Order { file, folder: tmp.0.clone(), options: options::Options::default(), sometimes: vec![] };
            let macros = format!("#define A(b) {}\n{behind}", part.replace('\n', " ").repeat(many / part.len()));
            let mut all = vec![];
            let mut run = |what: &'static str, work: &dyn Fn()| {
                let begin = worked();
                work();
                all.push((what, worked() - begin));
            };
            run("source", &|| _ = source::read("a.c", &text));
            run("macro", &|| _ = source::read("a.c", &macros));
            run("unread", &|| _ = unread::read(&order).may_make("open"));
            let order = build::Order { file: tmp.write(&format!("{folder}/b.c"), &macros), ..order.clone() };
            run("unread macro", &|| _ = unread::read(&order).may_make("open"));
            run("beyond", &|| _ = unread::read_beyond(&order, "b.c".into(), &unread::Headers::default(), &mut vec![]).may_make("open"));
            run("tokens", &|| _ = Tokens::of(&text).mixes(&|_| false));
            run("make", &|| _ = make::read(&tmp.0.join(&folder), &[tmp.0.join(&folder).join("a.c")]));
            all
        };
        if all { eprintln!("{part:?}"); }
        // With much to do on this machine, one of them can be slow by chance
        let mut slow: Vec<String> = vec![];
        for _ in 0..3 {
            let Ok((few, many)) = std::panic::catch_unwind(|| (time(10_000), time(40_000))) else { return vec![format!("{part:?} breaks down")] };
            let all = few.iter().zip(&many).filter(|(few, many)| many.1 > 0.05 && many.1 > 7.0 * few.1);
            slow = all.map(|(few, many)| format!("{part:?}, {}: {:.2} and {:.2} s", few.0, few.1, many.1)).collect();
            if slow.is_empty() {
                break;
            }
        }
        slow
    });
    let slow: Vec<String> = slow.into_iter().flatten().collect();
    assert!(slow.is_empty(), "{slow:#?}");
}

/// The same inside of one function, for everything between clang and the proofs.
#[test]
fn no_function_takes_forever() {
    let all: [(&str, &str, &str, &str); 11] = [
        ("conditions", "return ", "a ? 1 : ", "0;"),
        ("conditions with calls", "return ", "g(a) && ", "b;"),
        ("sums", "return a", " + g(b)", ";"),
        ("blocks", "", "{ int x[2] = {1}; p = x; }\n", "return 0;"),
        ("blocks with calls", "", "{ int x = 1; h(&x); }\n", "return 0;"),
        ("constants", "", "{ const int x = 5; h((int *)&x); }\n", "return 0;"),
        ("literals", "", "h((int[]){1, 2});\n", "return 0;"),
        ("variable lengths", "if (b < 1) return 0;\n", "{ int x[b]; p = x; }\n", "return 0;"),
        ("loops", "", "for (int i = 0; i < b; i++) a ^= 1;\n", "return a;"),
        ("macros", "", "a += ({ int y = g(a); y; });\n", "return a;"),
        ("jumps", "l: b++;\n", "if (g(a)) goto l;\n", "return 0;"),
    ];
    let tmp = TempDir::new("functions");
    let slow = in_parallel(&all, |(what, begin, part, end)| {
        let time = |many: usize| {
            let root = tmp.0.join(format!("{what}-{many}"));
            let file = tmp.write(&format!("{what}-{many}/a.c"), &format!("int g(int);\nvoid h(int *);\nint f(int a, int b, int *p) {{\n{begin}{}{end}\n}}\n", part.repeat(many)));
            let order = build::Order { file, folder: root.clone(), options: options::Options::default(), sometimes: vec![] };
            let (project, job) = (CProject::new(&root, &tmp.0.join(".kept")), Job { id: "a.c".into(), build: 0 });
            let begin = worked();
            let built = project.compile(&job, &order);
            (worked() - begin, built.result.is_ok())
        };
        let (few, many) = (time(200), time(800));
        (!few.1 || !many.1 || many.0 > 0.5 && many.0 > 7.0 * few.0).then(|| format!("{what}: {few:?} and {many:?}"))
    });
    let slow: Vec<String> = slow.into_iter().flatten().collect();
    assert!(slow.is_empty(), "{slow:#?}");
}

/// Each variable of a function may be gone at each step of it. Nobody goes through all of that for thousands of them, and then nothing is taken for granted.
#[test]
fn a_function_can_be_too_long() {
    let code = |many: usize| format!("void h(int *);\n// holds: gives 1..=1\nint f(int *p) {{\n{}return 1;\n}}\n// holds: gives 1..=1\nint other(void) {{ return 1; }}\n", "{ int x = 1; h(&x); }\n".repeat(many));
    let (_, all) = check_one("long", &code(50));
    assert!(by_name(&all, "f").types[0].verdict == Verdict::Ok && by_name(&all, "other").types[0].verdict == Verdict::Ok, "{all:?}");
    let (_, all) = check_one("too_long", &code(500));
    assert!(matches!(&by_name(&all, "f").types[0].verdict, Verdict::Unsure(why) if why.contains("too long")) && by_name(&all, "other").types[0].verdict == Verdict::Ok, "{:?}", by_name(&all, "f"));
}
