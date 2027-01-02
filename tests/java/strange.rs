//! Projects that somebody has just cloned, with something strange in them: it may not get run, written or waited for, and it takes no answer away from the files beside it. Each case
//! has been seen to fail.

use super::{Folder, lines};
use std::collections::BTreeMap;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

const MAIN: &str = "public class Main {\n    // holds: gives 1\n    static int ok() { return 1; }\n}\n";

/// Nobody waits longer for any of them, also on a busy machine.
const MOST_TIME: Duration = Duration::from_secs(200);

struct Case {
    name: &'static str,
    files: Vec<(String, Vec<u8>)>,
    links: Vec<(&'static str, &'static str)>,
    /// What gets checked, below the folder of the case.
    what: &'static str,
    /// These keep their answer.
    fine: Vec<&'static str>,
    /// Somebody gets told about it with these words. None: nobody gets told anything.
    says: &'static [&'static str],
    /// The same for what it says about functions.
    shows: &'static [&'static str],
    /// Nobody gets to see this.
    never: &'static [&'static str],
}

fn case(name: &'static str) -> Case {
    Case { name, files: vec![], links: vec![], what: "", fine: vec![], says: &[], shows: &[], never: &[] }
}

impl Case {
    fn file(mut self, name: impl Into<String>, what: impl Into<Vec<u8>>) -> Self {
        self.files.push((name.into(), what.into()));
        self
    }

    fn link(mut self, from: &'static str, to: &'static str) -> Self {
        self.links.push((from, to));
        self
    }

    /// With an ordinary class beside it.
    fn beside_main(self) -> Self {
        self.file("src/Main.java", MAIN).keeps("Main.ok")
    }

    fn keeps(mut self, name: &'static str) -> Self {
        self.fine.push(name);
        self
    }

    fn checks(self, what: &'static str) -> Self {
        Case { what, ..self }
    }

    fn says(self, says: &'static [&'static str]) -> Self {
        Case { says, ..self }
    }

    fn shows(self, shows: &'static [&'static str]) -> Self {
        Case { shows, ..self }
    }

    fn never(self, never: &'static [&'static str]) -> Self {
        Case { never, ..self }
    }

    /// What's wrong with what it says.
    fn run(&self) -> Option<String> {
        let folder = Folder::new(&format!("strange-{}", self.name.replace(' ', "-")));
        self.files.iter().for_each(|(name, what)| _ = folder.write(name, what));
        for (from, to) in &self.links {
            std::fs::create_dir_all(folder.0.join(from).parent().unwrap()).unwrap();
            symlink(to, folder.0.join(from)).unwrap();
        }
        let mut command = folder.holds(&[Path::new("check"), &folder.0.join(self.what)], "kept");
        let home = folder.0.join("home");
        let mut child = command.env("HOLDS_MEMORY", "2").env("HOME", home).stdin(Stdio::null()).spawn().unwrap();
        let mut from = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut said = vec![];
            _ = std::io::Read::read_to_end(&mut from, &mut said);
            lines(said)
        });
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > MOST_TIME {
                _ = child.kill();
                _ = child.wait();
                return Some(format!("{}: it goes on and on", self.name));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let said = reader.join().unwrap();
        let troubles: Vec<&String> = said.iter().filter(|one| one.contains("\"error\"")).collect();
        let lost = self.fine.iter().find(|name| !said.iter().any(|one| one.contains(&format!("\"{name}\"")) && one.contains("\"verdict\": \"ok\"")));
        let untold = self.says.iter().find(|what| !troubles.iter().any(|one| one.contains(*what))).or_else(|| self.shows.iter().find(|what| !said.iter().any(|one| one.contains(*what))));
        let seen = self.never.iter().find(|what| said.iter().any(|one| one.contains(*what)));
        let is_loud = self.says.is_empty() && self.never.is_empty() && !troubles.is_empty();
        let some: Vec<String> = said.iter().take(8).map(|one| one.chars().take(300).collect()).collect();
        (lost.is_some() || untold.is_some() || seen.is_some() || is_loud).then(|| format!("{}: lost {lost:?}, untold {untold:?}, seen {seen:?}, {} troubles: {some:#?}", self.name, troubles.len()))
    }
}

/// Runs all of them, four at a time, and only then says which ones are wrong. With `ONLY=words|other words` around it: only those that have one of these in their names.
fn run(mut cases: Vec<Case>) {
    let only = std::env::var("ONLY").unwrap_or_default();
    cases.retain(|one| only.split('|').any(|only| one.name.contains(only)));
    let next = AtomicUsize::new(0);
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..4).map(|_| scope.spawn(|| std::iter::from_fn(|| cases.get(next.fetch_add(1, Ordering::SeqCst))).filter_map(Case::run).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|one| one.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

// --- class files and jars, written by hand, also some that no compiler would write

#[derive(Default)]
struct Pool(Vec<Vec<u8>>);

impl Pool {
    fn add(&mut self, tag: u8, what: &[u8]) -> [u8; 2] {
        let one = [&[tag], what].concat();
        let at = self.0.iter().position(|two| *two == one).unwrap_or_else(|| {
            self.0.push(one);
            self.0.len() - 1
        });
        (at as u16 + 1).to_be_bytes()
    }

    fn text(&mut self, text: &str) -> [u8; 2] {
        self.add(1, &[&(text.len() as u16).to_be_bytes(), text.as_bytes()].concat())
    }

    fn class(&mut self, name: &str) -> [u8; 2] {
        let name = self.text(name);
        self.add(7, &name)
    }

    fn method(&mut self, owner: &str, name: &str, desc: &str) -> [u8; 2] {
        let (owner, name, desc) = (self.class(owner), self.text(name), self.text(desc));
        let named = self.add(12, &[name, desc].concat());
        self.add(10, &[owner, named].concat())
    }
}

/// A `static` method.
fn method(pool: &mut Pool, name: &str, desc: &str, code: &[u8]) -> Vec<u8> {
    let (name, desc, attribute) = (pool.text(name), pool.text(desc), pool.text("Code"));
    let code = [&[0, 4, 0, 4][..], &(code.len() as u32).to_be_bytes(), code, &[0; 4]].concat();
    [&[0, 9][..], &name, &desc, &[0, 1], &attribute, &(code.len() as u32).to_be_bytes(), &code].concat()
}

/// A class. `inside`: its fields and its methods.
fn class(name: &str, above: &str, faces: &[&str], inside: impl FnOnce(&mut Pool) -> [Vec<Vec<u8>>; 2]) -> Vec<u8> {
    let mut pool = Pool::default();
    let (name, above, faces): (_, _, Vec<u8>) = (pool.class(name), pool.class(above), faces.iter().flat_map(|one| pool.class(one)).collect());
    let inside: Vec<u8> = inside(&mut pool).iter().flat_map(|all| [&(all.len() as u16).to_be_bytes()[..], &all.concat()].concat()).collect();
    let many = |bytes: usize| (bytes as u16).to_be_bytes();
    [&[0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 65][..], &many(pool.0.len() + 1), &pool.0.concat(), &[0, 0x21], &name, &above, &many(faces.len() / 2), &faces, &inside, &[0, 0]].concat()
}

/// Exactly these entries, whatever their names are. Nobody looks at the sum that should stand there.
fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut all, mut list) = (vec![], vec![]);
    for (name, what) in files {
        let how = if what.starts_with(&PACKED) { 8 } else { 0 };
        let about = [&[20, 0, 0, 0, how, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &(what.len() as u32).to_le_bytes(), &(what.len() as u32).to_le_bytes(), &(name.len() as u16).to_le_bytes(), &[0, 0]].concat();
        list.extend([&[0x50, 0x4B, 1, 2, 20, 0][..], &about, &[0; 10], &(all.len() as u32).to_le_bytes(), name.as_bytes()].concat());
        all.extend([&[0x50, 0x4B, 3, 4][..], &about, name.as_bytes(), what].concat());
    }
    let many = (files.len() as u16).to_le_bytes();
    let end = [&[0x50, 0x4B, 5, 6, 0, 0, 0, 0][..], &many, &many, &(list.len() as u32).to_le_bytes(), &(all.len() as u32).to_le_bytes(), &[0, 0]].concat();
    [all, list, end].concat()
}

/// Gives `MUCH` zeros, and isn't even 2 MB long itself: a zero, and then "the same 258 once more" with two bits for each.
const MUCH: usize = 2_000_000_000;
const PACKED: [u8; 14] = [237, 192, 129, 0, 0, 0, 0, 128, 160, 253, 169, 23, 169, 0];

fn packed_zeros() -> Vec<u8> {
    [&PACKED[..], &vec![0; MUCH / 258 / 4], &[6]].concat()
}

/// `static int val() { return 7; }`
fn plain(name: &str) -> Vec<u8> {
    class(name, "java/lang/Object", &[], |pool| [vec![], vec![method(pool, "val", "()I", &[0x10, 7, 0xAC])]])
}

const CALLS: &str = "public class Main {\n    // holds: gives 1\n    static int ok() { return 1; }\n    static int use() { return lib.Fine.val(); }\n}\n";

fn lines_of(many: usize, line: impl Fn(usize) -> String) -> String {
    (0..many).map(|at| line(at) + "\n").collect()
}

/// A class below this one that somebody can hand on.
fn below(at: usize, above: &str, inside: &str) -> String {
    format!("class B{at} extends {above} {{ static int get(B{at} one) {{ return one.hashCode(); }} {inside} }}")
}

// --- what gets read at all

#[test]
fn nothing_gets_read_that_isnt_the_projects() {
    let class = |name: &str| format!("public class {name} {{\n    // holds: gives 1\n    static int f() {{ return 1; }}\n}}\n");
    let pom = |path: &str| format!("<project><parent><artifactId>top</artifactId><relativePath>{path}</relativePath></parent><artifactId>child</artifactId></project>");
    let top = "<project><artifactId>top</artifactId><build><sourceDirectory>alt</sourceDirectory></build></project>";
    let secret = "package other;\npublic class Secret { public static int val() { return 42; } }\n";
    let leak = |package: &str| format!("package {package};\npublic class Evil {{\n    // holds: gives 42\n    static int leak() {{ return other.Secret.val(); }}\n    }}\n");
    run(vec![
        // `package` says where the compiler looks for more, and that only counts as far as the folders have these names, and as far as the project goes
        case("a package that climbs").file("other/Secret.java", secret).file("sub/evil/Evil.java", leak("a.b")).file("sub/evil/Next.java", "package a.b; class Next { }").checks("sub/evil").says(&["package other does not exist"]),
        case("a lone file that climbs").file("other/Secret.java", secret).file("sub/evil/Evil.java", leak("a.b")).checks("sub/evil/Evil.java").says(&["package other does not exist"]),
        case("a clone that's named like its package").file("other/Secret.java", secret).file("demo/.git/HEAD", "").file("demo/Evil.java", leak("demo")).checks("demo/Evil.java").says(&["package other does not exist"]),
        case("a package above").file("top/other/Secret.java", secret).file("top/a/b/Evil.java", leak("a.b")).checks("top/a/b/Evil.java").keeps("Evil.leak"),
        // A folder on the way is a link that leads out, and what's in there is an ordinary file
        case("a parent behind a folder").file("out/pom.xml", top).file("in/pom.xml", pom("far/pom.xml")).link("in/far", "../out").file("in/alt/Alt.java", class("Alt")).file("in/src/main/java/Usual.java", class("Usual"))
            .checks("in").keeps("Usual.f").says(&["leads out of the project"]),
        case("a parent behind a folder of its own").file("in/real/pom.xml", top).file("in/sub/pom.xml", pom("../near/pom.xml")).file("in/pom.xml", "<project><modules><module>sub</module></modules></project>").link("in/near", "real")
            .file("in/sub/alt/Alt.java", class("Alt")).checks("in").keeps("Alt.f"),
        // The module is a project of its own, and what it names lies in the one around it. A folder that no `pom.xml` names gets checked by itself, so there it's `Alt.java` and not `alt/Alt.java`
        case("a parent behind a folder next to it").file("out/pom.xml", top).file("in/sub/pom.xml", pom("../far/pom.xml")).link("in/far", "../out").file("in/sub/alt/Alt.java", class("Alt")).file("in/sub/src/main/java/Usual.java", class("Usual"))
            .checks("in").keeps("Usual.f").says(&["leads out of the project"]).never(&["\"alt/Alt.java\""]),
        case("a parent behind a folder next to it, in there").file("in/real/pom.xml", top).file("in/sub/pom.xml", pom("../near/pom.xml")).link("in/near", "real").file("in/sub/alt/Alt.java", class("Alt")).checks("in").keeps("Alt.f"),
        case("modules and folders behind a folder").file("out/m/src/main/java/Module.java", class("Module")).file("out/src/Named.java", class("Named")).link("in/far", "../out")
            .file("in/pom.xml", "<project><modules><module>far/m</module></modules><build><sourceDirectory>far/src</sourceDirectory></build></project>").file("in/src/main/java/Usual.java", class("Usual"))
            .checks("in").says(&["leads out of the project"]).never(&["Module.f", "Named.f"]),
        case("the same for Gradle").file("out/m/src/main/java/Module.java", class("Module")).file("out/src/Named.java", class("Named")).link("in/far", "../out").file("in/settings.gradle", "include 'far:m'")
            .file("in/build.gradle", "sourceSets { main { java { srcDirs = ['src/main/java', 'far/src'] } } }").file("in/src/main/java/Usual.java", class("Usual")).checks("in").keeps("Usual.f").says(&["leads out of the project"]).never(&["Module.f", "Named.f"]),
        // It's in here, but no name leads up, so nobody gets to see it twice
        case("a module that names its neighbour").file("pom.xml", "<project><modules><module>a</module></modules></project>").file("a/pom.xml", "<project><modules><module>../b</module></modules><build><sourceDirectory>../c</sourceDirectory></build></project>")
            .file("a/src/main/java/Own.java", class("Own")).keeps("Own.f").file("b/src/main/java/Beside.java", class("Beside")).keeps("Beside.f").file("c/Under.java", class("Under")).keeps("Under.f").never(&["../"]),
        // Nor does the compiler take one that it finds by itself
        case("a neighbour that's a link").file("out/Next.java", "public class Next { static int val() { return 1; } }").file("in/Lone.java", "class Lone {\n    // holds: gives 1\n    static int f() { return Next.val(); }\n}\n").link("in/Next.java", "../out/Next.java")
            .link("in/Gone.java", "nowhere").checks("in/Lone.java").says(&["cannot find symbol"]),
        case("a neighbour that leads nowhere").file("in/Lone.java", class("Lone")).file("in/Next.java", "class Next { }").link("in/Gone.java", "nowhere").checks("in/Lone.java").keeps("Lone.f"),
    ]);
}

// --- what goes round in circles, gets larger with each step, or never ends

#[test]
fn everything_in_a_strange_project_ends() {
    let circle = |all: &[(&str, &str)]| jar(&all.iter().map(|(name, above)| (format!("{name}.class"), class(name, above, &[], |_| [vec![], vec![]]))).collect::<Vec<_>>().iter().map(|one| (&*one.0, &*one.1)).collect::<Vec<_>>());
    // Code that isn't Java's may do anything to what it gets, so somebody looks where that comes from
    let hook = class("hook/Hook", "java/lang/Object", &[], |pool| {
        let (name, desc) = (pool.text("poke"), pool.text("(Ljava/lang/Object;)V"));
        [vec![], vec![[&[1, 9][..], &name, &desc, &[0, 0]].concat()]]
    });
    let project = |inside: &str| format!("<project>{inside}</project>");
    let many = |text: &str, times: usize| text.repeat(times);
    let main = "src/main/java/Main.java";
    let deep = (0..1000).fold(case("modules in modules"), |all, at| all.file(format!("{}settings.gradle", many("m/", at)), "include 'm'"));
    let wide = (0..600).fold(case("many modules"), |all, at| all.file(format!("m{at}/src/main/java/M{at}.java"), format!("class M{at} {{ }}")));
    let shared = (0..250).fold(case("many modules below a large build"), |all, at| {
        all.file(format!("m{at}/pom.xml"), project("<parent><groupId>g</groupId><artifactId>top</artifactId></parent>")).file(format!("m{at}/src/main/java/M{at}.java"), format!("class M{at} {{ }}"))
    });
    let longest = "x".repeat(1_000_000);
    let checked = |at: usize| format!("class S{at} {{\n    // holds: gives 1\n    static int f() {{ return 1; }}\n}}\n");
    let asked = (0..6_000).fold(case("many files below a large build"), |all, at| all.file(format!("src/main/java/S{at}.java"), checked(at)));
    let moved = (0..3_000).fold(case("many files that lie somewhere else"), |all, at| all.file(format!("S{at}.java"), checked(at)).file(format!("d{}/O{at}.java", at % 50), format!("package elsewhere.p{at}; class O{at} {{ }}")));
    let unused = (0..9).fold(case("many fields that do nothing"), |all, at| {
        let each = (0..8_000).map(|one| format!("    int f{one} = false ? lim({one}) : 0;\n    static int m{one}() {{ return lim(1); }}\n")).collect::<String>();
        all.file(format!("src/Dead{at}.java"), format!("class Dead{at} {{\n    // holds: x is 1..=9\n    static int lim(int x) {{ return x; }}\n    Dead{at}() {{ }}\n{each}}}\n"))
    });
    run(vec![
        case("a class below itself").beside_main().file("libs/bad.jar", circle(&[("evil/A", "evil/B"), ("evil/B", "evil/A")])).says(&["evil/A.class: it's above itself"]),
        case("a class that's its own").beside_main().file("libs/bad.jar", circle(&[("evil/A", "evil/A"), ("evil/Below", "evil/A")])).says(&["evil/A.class: it's above itself"]),
        case("a class under another name").beside_main().file("libs/bad.jar", jar(&[("evil/A.class", &class("evil/B", "java/lang/Object", &["evil/A"], |_| [vec![], vec![]])), ("evil/C.class", &class("evil/C", "evil/A", &[], |_| [vec![], vec![]]))])).says(&["evil/C.class"]),
        // Values of values
        case("values that grow").file(main, MAIN).keeps("Main.ok").file("pom.xml", project(&format!("<properties><a>{}</a><b>{}</b><c>{}</c><d>{}</d></properties><build><sourceDirectory>${{a}}</sourceDirectory></build>", many("${b}", 250), many("${c}", 250), many("${d}", 250), many("A", 250)))),
        // Nobody knows what that is, and it isn't the project's own folder
        case("a value of itself").file(main, MAIN).keeps("Main.ok").file("docs/Main.java", "class Main { }").file("pom.xml", project("<properties><a>${a}</a></properties><build><sourceDirectory>${a}</sourceDirectory></build>")),
        case("values of each other").file(main, MAIN).keeps("Main.ok").file("docs/Main.java", "class Main { }")
            .file("pom.xml", project("<properties><a>${b}</a><b>${a}</b></properties><modules><module>${a}</module></modules><build><sourceDirectory>${basedir}/${b}</sourceDirectory></build>")),
        case("a long value").file(main, MAIN).keeps("Main.ok").file("home/.m2/repository/x", "")
            .file("pom.xml", project(&format!("<properties><a>{longest}</a></properties><dependencies>{}</dependencies>", many("<dependency><groupId>${a}</groupId><artifactId>${a}</artifactId><version>${a}</version></dependency>", 20_000)))),
        case("many sources and values").file(main, MAIN).keeps("Main.ok")
            .file("pom.xml", project(&format!("<build><plugins><execution><sources>{}</sources></execution></plugins></build>{}<properties><a>x</a></properties>", many("<source>${a}</source>", 50_000), many("<properties><b>1</b></properties>", 50_000)))),
        case("many encodings").file(main, MAIN).keeps("Main.ok").file("gradle.properties", many("encoding ", 700_000) + "utf-8"),
        case("many folders").file(main, MAIN).keeps("Main.ok").file("build.gradle", many("x ", 500_000) + "{" + &many("srcDir ", 200_000)),
        deep.file(main, MAIN).keeps("Main.ok").says(&["it lies in more folders than anybody puts something into"]),
        // Who asks about all folders above it, and each of them about all above that, never comes to an end
        case("a file in very many folders").file(format!("{}Deep.java", many("m/", 1_950)), MAIN).checks(format!("{}Deep.java", many("m/", 1_950)).leak()).says(&["it lies in more folders than anybody puts something into"]),
        wide.file(main, MAIN).keeps("Main.ok").file("settings.gradle", (0..600).map(|at| format!("include 'm{at}'\n")).collect::<String>()).file("build.gradle", "allprojects { }"),
        // Depth
        case("classes in classes").beside_main().file("src/Deep.java", many("class A {\n", 30_000) + &many("}\n", 30_000)).says(&["src/Deep.java"]),
        case("classes in classes, with long names").beside_main().file("src/Deep.java", (0..300).map(|at| format!("class {}{at} {{\n", many("D", 4_000))).collect::<String>() + &many("}\n", 300)).says(&["src/Deep.java"]),
        case("brackets in brackets").beside_main().file("src/Deep.java", format!("class Deep {{ int f() {{ return {}1{}; }} }}", many("(", 1_000_000), many(")", 1_000_000))).says(&["src/Deep.java"]),
        case("switches in switches").beside_main().file("src/Deep.java", format!("class Deep {{ int f(int x) {{ return {}1{}; }} }}", many("switch (x) { default -> ", 30_000), many("; }", 30_000))).says(&["brackets inside of each other"]),
        case("arrays in an array").beside_main().file("libs/hook.jar", jar(&[("hook/Hook.class", &hook)])).file("src/Arrays.java", format!("class Arrays {{\n{}}}\n", (0..3).map(|at| format!("    static void f{at}(Object a) {{ hook.Hook.poke(new Object[][] {{ {} }}); }}\n", many("{ a }, ", 3_500))).collect::<String>())),
        // All of them in one file would take the compiler far longer
        (0..20).fold(case("classes that lead to classes").beside_main(), |all, file| all.file(format!("src/Chain{file}.java"), lines_of(1_000, |at| format!("class C{} {{ C{} next; }}", file * 1_000 + at, file * 1_000 + at + 1))))
            .file("src/Uses.java", "class C20000 { }\nclass Uses { static int use(C0 one) { return one == null ? 0 : 1; } }\n"),
        // Each of them asks for all that it leads to
        case("classes that all lead to anything").beside_main().file("src/Chain.java", (0..12_000).map(|at| format!("class C{at} {{ Object any; C{} next; static String use(C{at} one) {{ return String.valueOf(one); }} }}\n", at + 1)).collect::<String>() + "class C12000 { }\n"),
        // Each of them has all fields of those above it, and each type those of all classes below
        case("fields from far up").beside_main().file("src/Full.java", format!("class Full {{\n{}}}\n", lines_of(30_000, |at| format!("int f{at};")))).file("src/Below.java", lines_of(300, |at| below(at, "Full", ""))),
        (0..150).fold(case("fields in classes below classes").beside_main(), |all, at| all.file(format!("src/B{at}.java"), below(at, &if at == 0 { "Object".into() } else { format!("B{}", at - 1) }, &lines_of(1_000, |one| format!("int f{at}x{one};"))))),
        case("classes that all have all the others").beside_main().file("src/C.java", lines_of(150, |at| below(at, &if at == 0 { "Object".into() } else { format!("B{}", at - 1) }, &lines_of(300, |one| format!("B{} f{at}x{one};", (one * 7 + at) % 150))))),
        case("constants with very many fields").beside_main().file("src/Many.java", format!("enum Many {{ {};\n{}}}\n", lines_of(1_500, |at| format!("C{at},")), lines_of(200, |at| format!("int f{at}; static int g{at}(Many a) {{ return a.f{at}; }}")))).says(&["there are more constants with more fields in `Many` than anybody writes"]),
        case("very many classes that each change a method").beside_main().file("src/Base.java", format!("class Base {{\n{}}}\n", lines_of(1_300, |at| format!("int m{at}() {{ return {at}; }} static int c{at}(Base one) {{ return one.m{at}(); }}"))))
            .file("src/Below.java", lines_of(1_300, |at| format!("class B{at} extends Base {{ int m{at}() {{ return 1; }} }}"))),
        case("very many classes that something can be").beside_main().file("src/Base.java", "class Base { }").file("src/Below.java", lines_of(1_000, |at| below(at, "Base", "")))
            .file("src/Casts.java", format!("class Casts {{\n{}}}\n", lines_of(3_000, |at| format!("static boolean is{at}(Object one) {{ return one instanceof Base; }} static Base to{at}(Object one) {{ return (Base) one; }}")))),
        case("numbers all over the names").beside_main().file("src/Long.java", format!("package {};\n{}", [&*"a$1".repeat(80); 3].join("."), lines_of(5_000, |at| below(at, "Object", "")))),
        case("names that are far too long together").beside_main().file("src/Long.java", format!("package {};\n{}", [&*"p".repeat(240); 5].join("."), lines_of(300, |at| below(at, "Object", "")))).says(&["there are more letters in the whole name of `B"]),
        case("classes that lead to a thousand others").beside_main().file("src/Chain.java", (0..6_000).map(|at| format!("class {at:c>150} {{ {:c>150} next; static String use() {{ return String.valueOf(new {at:c>150}()); }} }}\n", at + 1)).collect::<String>() + &format!("class {:c>150} {{ }}\n", 6_000)),
        case("classes below classes").beside_main().file("src/Chain.java", (0..600).map(|at| format!("class C{at} extends C{} {{ int f() {{ return {at} + super.f(); }} }}\n", at + 1)).collect::<String>() + "class C600 { int f() { return 1; } }\n").says(&["src/Chain.java"]),
        case("interfaces above interfaces").beside_main().file("src/Faces.java", "interface I0 { }\n".to_string() + &(1..2_000).map(|at| format!("interface I{at} extends I{}, I{} {{ }}\n", at - 1, at / 2)).collect::<String>()).says(&["src/Faces.java"]),
        // Width
        case("variables times branches").beside_main().file("src/Wide.java", format!("class Wide {{ void f(boolean b) {{ {}{}}} }}", (0..4_000).map(|at| format!("int a{at} = 1; ")).collect::<String>(), many("if (b) a0++; ", 4_000))).shows(&["it has more variables in more places than anybody can follow"]),
        // All of these hand over all of the variables, and that's one single instruction
        case("many cases of a switch").beside_main().file("src/Switch.java", format!("class Switch {{\n    static int f(int x) {{ {}switch (x) {{ {}x++; }} return x + a0; }}\n}}\n", (0..5_000).map(|at| format!("int a{at} = 1; ")).collect::<String>(), (0..9_400).map(|at| format!("case {at}: ")).collect::<String>()))
            .shows(&["takes too long to go through"]),
        case("more classes than anybody writes").beside_main().file("src/Many.java", (0..70_000).map(|at| format!("class D{at} {{}}\n")).collect::<String>()).says(&["more classes, fields or methods than the compiler can take"]),
        // Each of the two is small enough
        case("more than in any build").beside_main().file("settings.gradle", many("'", 8 << 20)).file("build.gradle", many("'", 8 << 20)).says(&["there's far more in the files of this build than in any other"]),
        // Each of them reads what all of them have in common
        shared.beside_main().file("pom.xml", project(&format!("<groupId>g</groupId><artifactId>top</artifactId><modules>{}</modules><properties>{}</properties>", (0..250).map(|at| format!("<module>m{at}</module>")).collect::<String>(), (0..250_000).map(|at| format!("<p{at}>x</p{at}>")).collect::<String>()))),
        // Each question about one of them reads what's around all of them
        asked.file(main, MAIN).keeps("Main.ok").file("pom.xml", project(&format!("<properties>{}</properties>", (0..300_000).map(|at| format!("<a{at}>${{a{}}}</a{at}>", at + 1)).collect::<String>()))),
        moved.file("Main.java", MAIN).keeps("Main.ok").file("zz/Last.java", "package zz; class Last { }"),
        unused.beside_main().says(&["the compiled program doesn't show"]),
        case("fields with classes without names").beside_main().file("src/Anon.java", format!("class Anon {{\n{}    int n;\n    void all() {{\n{}    }}\n}}\n", (0..2_500).map(|at| format!("    final Runnable r{at} = new Runnable() {{ public void run() {{ n++; }} }};\n")).collect::<String>(), (0..2_500).map(|at| format!("        r{at}.run();\n")).collect::<String>())),
        case("many constructors").beside_main().file("src/Make.java", format!("class Make {{\n{}    static int g(int x) {{ return x; }}\n{}}}\n", (0..20).map(|at| format!("    int f{at} = g({at});\n")).collect::<String>(), (0..1_500).map(|at| {
            format!("    Make({}) {{ g(1); }}\n", (0..5).map(|one| format!("{} a{one}", ["int", "long", "double", "Object", "String"][at / 5usize.pow(one) % 5])).collect::<Vec<_>>().join(", "))
        }).collect::<String>())),
        case("many classes in one").beside_main().file("src/Outer.java", format!("public class Outer {{ {}}}", (0..5_000).map(|at| format!("public static class I{at} {{ public int v; }}\n")).collect::<String>())),
    ]);
}

// --- what's broken, and only that

#[test]
fn only_whats_broken_counts_as_not_read() {
    let puts = |desc: &str| jar(&[("evil/Bad.class", &class("evil/Bad", "java/lang/Object", &[], |pool| {
        let out = pool.method("java/lang/System", "setOut", desc);
        [vec![], vec![method(pool, "setOut", desc, &[0xB8, out[0], out[1], 0xB1])]]
    }))]);
    let fine = plain("lib/Fine");
    let with = |name: &str, what: &[u8]| jar(&[(name, what), ("lib/Fine.class", &fine)]);
    // The first look at the stack comes before there's anything
    let odd = class("evil/Odd", "java/lang/Object", &[], |pool| [vec![], vec![method(pool, "give", "(Ljava/lang/Object;)Ljava/lang/Object;", &[0xC6, 0, 5, 0x2A, 0xB0, 1, 0xB0])]]);
    let long = "n".repeat(60_000);
    let same = class("evil/Same", "java/lang/Object", &[], |pool| {
        let (name, desc) = (pool.text(&long), pool.text("I"));
        [vec![[&[0, 9][..], &name, &desc, &[0, 0]].concat(); 65_000], vec![]]
    });
    let arrays = class("evil/Arrays", "java/lang/Object", &[], |pool| {
        let at = pool.class(&long);
        let code = [&[4, 0xBD, at[0], at[1], 0x57].repeat(13_000)[..], &[1, 0xB0]].concat();
        [vec![], (0..20).map(|one| method(pool, &format!("g{one}"), "()Ljava/lang/Object;", &code)).collect()]
    });
    let levels = class("evil/Levels", "java/lang/Object", &[], |pool| [vec![], vec![method(pool, "f", &format!("({}I)V", "[".repeat(50_000)), &[0xB1])]]);
    let calls = |case: Case| case.file("src/Main.java", CALLS).keeps("Main.ok");
    let garbage: Vec<u8> = (0..3_000u32).map(|one| (one * 7 % 251) as u8).collect();
    let mistakes = (0..9).fold(case("many mistakes"), |all, at| all.file(format!("src/Bad{at}.java"), format!("class Bad{at} {{ {}}}", "# ".repeat(1_500))));
    let chain = (1..10).fold(case("a chain of packages"), |all, at| all.file(format!("src/p{at}/B{at}.java"), format!("package p{at}; import p{}.*; public class B{at} {{ }}", at - 1)));
    run(vec![
        // Types that end too early, have letters of two bytes, or go too deep
        case("half a type").beside_main().file("libs/bad.jar", puts("([")).says(&["evil/Bad.class: it has a type that's none"]),
        // Its own types are fine, and only what it calls has one that's none
        case("half a type in a call").beside_main().file("libs/bad.jar", jar(&[("evil/Bad.class", &class("evil/Bad", "java/lang/Object", &[], |pool| {
            let out = pool.method("java/lang/System", "setOut", "([");
            [vec![], vec![method(pool, "run", "()V", &[1, 0xB8, out[0], out[1], 0xB1])]]
        }))])).says(&["evil/Bad.class: it has a type that's none"]),
        case("a type with an é").beside_main().file("libs/bad.jar", puts("(é)V")).says(&["evil/Bad.class: it has a type that's none"]),
        calls(case("too many levels")).file("libs/bad.jar", with("evil/Levels.class", &levels)).says(&["evil/Levels.class: it has a type that's none"]),
        calls(case("an odd start")).file("libs/bad.jar", with("evil/Odd.class", &odd)).file("src/Odd.java", "class Odd { static int len(String s) { return evil.Odd.give(s).hashCode(); } }"),
        calls(case("a class that's cut off")).file("libs/bad.jar", with("lib/Cut.class", &fine[..fine.len() / 2])).says(&["libs/bad.jar", "lib/Cut.class: it ends too early"]),
        calls(case("a class in the wrong place")).file("libs/bad.jar", with("BOOT-INF/classes/lib/Fine.class", &fine)),
        calls(case("a name again and again")).file("libs/bad.jar", with("evil/Same.class", &same)).says(&["evil/Same.class: there's more in it"]),
        calls(case("arrays with a long name")).file("libs/bad.jar", with("evil/Arrays.class", &arrays)),
        calls(case("something that unpacks to very much")).file("libs/bad.jar", with("a/Zeros.class", &packed_zeros())).says(&["a/Zeros.class: there's more in it"]),
        calls(case("something huge in front")).file("libs/bad.jar", with("a/Huge.class", &vec![0; (1 << 24) + 1])).says(&["a/Huge.class: there's more in it"]),
        // A jar that the compiler can't open
        calls(case("a jar that's none")).file("libs/fine.jar", with("x", b"")).file("libs/bad.jar", garbage).file("libs/empty.jar", "").says(&["libs/bad.jar", "libs/empty.jar"]),
        calls(case("a jar that climbs")).file("libs/bad.jar", with("../x.class", &fine)),
        calls(case("a jar that leads anywhere")).file("libs/bad.jar", with("META-INF/MANIFEST.MF", b"Class-Path: . .. / gone.jar file:///dev/zero http://a/b.jar ../../out/evil.jar\n")),
        // Builds
        case("a wide blank").beside_main().file("build.gradle", "sourceSets { main { java { srcDirs =\u{a0}['src'] } } }"),
        case("another wide blank").beside_main().file("build.gradle.kts", "java.setSrcDirs(\u{a0}listOf(\"src\"))"),
        // What the compiler says about one file isn't about another one
        mistakes.beside_main().says(&["src/Bad8.java"]),
        chain.beside_main().file("src/p0/A.java", "package p0; public class A { # }").says(&["src/p0/A.java"]),
        // Too much for the compiler, or for whoever reads what we say
        case("a file that's far too long").beside_main().file("src/Long.java", format!("class Long {{ }}\n{}", " ".repeat(9 << 20))).says(&["src/Long.java"]),
        case("a name that's far too long").beside_main().file("src/Long.java", format!("class {} {{ void f() {{ }} }}", "x".repeat(1_500))).says(&["a name with more than a thousand letters"]),
        // Everybody has the word `class`, and nobody uses a class with that name
        case("a class that's called class").beside_main().file("src/Odd.java", "class class class { }").says(&["src/Odd.java"]),
        case("a name like a message").beside_main().file("src/Main.java:1: error: y.java", "class {").says(&["<identifier> expected"]),
    ]);
}

/// Somebody can clone a project that only has tests so far. It's an ordinary one, and nobody has to read that there's no Java in it.
#[test]
fn a_project_can_be_all_tests() {
    let ok = "public class T {\n    // holds: gives 1\n    static int ok() { return 1; }\n}\n";
    run(vec![
        case("only tests for Maven").file("pom.xml", "<project><artifactId>it</artifactId></project>").file("src/test/java/T.java", ok).keeps("T.ok"),
        case("only files beside the folder").file("build.gradle", "plugins { id 'java' }").file("src/main/resources/a.txt", "x").file("src/T.java", ok).keeps("T.ok"),
        // Who names a folder that isn't there gets to hear that
        case("only tests and a wrong folder").file("pom.xml", "<project><build><sourceDirectory>nowhere</sourceDirectory></build></project>").file("src/test/java/T.java", ok).file("src/main/java/Main.java", MAIN).keeps("T.ok"),
    ]);
}

// --- what gets written

/// Everything below a folder but these, with what's in there and when somebody has written it.
fn all_of(folder: &Path, but: &[&str]) -> BTreeMap<PathBuf, (Option<SystemTime>, Vec<u8>)> {
    let (mut found, mut todo) = (BTreeMap::new(), vec![folder.to_path_buf()]);
    while let Some(one) = todo.pop() {
        for one in std::fs::read_dir(&one).unwrap().map(|one| one.unwrap().path()).filter(|one| !but.iter().any(|name| one == &folder.join(name))) {
            let about = std::fs::symlink_metadata(&one).unwrap();
            if about.is_dir() {
                todo.push(one.clone());
            }
            found.insert(one.clone(), (about.modified().ok(), if about.is_file() { std::fs::read(&one).unwrap() } else { vec![] }));
        }
    }
    found
}

/// Whatever the files, the jars and what's in them are called, nothing gets written outside of the folder for what's kept and the one for what nobody keeps: neither into the project, nor
/// beside it, nor at home. Nor does anything get deleted there.
#[test]
fn nothing_gets_written_outside() {
    let folder = Folder::new("writes");
    let (fine, here) = (plain("lib/Fine"), folder.0.to_str().unwrap().to_string());
    let climbing = [("lib/Fine.class", &fine[..]), ("../../../../up.class", &fine), (&format!("{here}/absolute.class"), &fine), ("a/../../in/between.class", &fine), ("META-INF/versions/9/lib/Fine.class", &fine), ("dir/", b"")];
    folder.write("in/libs/climbs.jar", jar(&climbing));
    folder.write("in/libs/fine.jar", jar(&[("lib/Fine.class", &fine)]));
    folder.write("in/libs/none.jar", "no jar");
    folder.write("home/.m2/repository/x/y/1/y-1.jar", jar(&[("x/Y.class", &plain("x/Y"))]));
    folder.write("in/pom.xml", format!("<project><build><directory>{here}/made</directory><outputDirectory>../made</outputDirectory></build><dependencies><dependency><groupId>x</groupId><artifactId>y</artifactId><version>1</version></dependency></dependencies></project>"));
    folder.write("in/src/main/java/Main.java", CALLS);
    folder.write("in/src/main/java/p/Next.java", "package p; /** @deprecated */ public class Next { native void f(); enum E { A { }, B } Runnable r = () -> { }; class In { } }");
    folder.write("in/src/main/java/a.b/Broken.java", "class Broken {");
    folder.write("in/target/classes/Main.class", "old");
    folder.write("in/target/generated-sources/p/Made.java", "package p; class Made { }");
    symlink("../../out", folder.0.join("in/src/main/out")).unwrap();
    folder.write("out/Out.java", "class Out { }");
    std::fs::create_dir_all(folder.0.join("tmp")).unwrap();
    let before = all_of(&folder.0, &["kept", "tmp"]);
    for words in [&["check", "in"][..], &["check", "in"], &["check", "in/src/main/java/Main.java"], &["check", "out/Out.java"]] {
        let words: Vec<&Path> = words.iter().map(Path::new).collect();
        let said = lines(folder.holds(&words, folder.0.join("kept").to_str().unwrap()).env("HOME", folder.0.join("home")).env("TMPDIR", folder.0.join("tmp")).output().unwrap().stdout);
        assert!(words[1] != Path::new("in") || said.iter().any(|one| one.contains("Main.use") && one.contains("\"open\": null")), "{said:#?}");
        let after = all_of(&folder.0, &["kept", "tmp"]);
        let other = |one: &&PathBuf| before.get(*one) != after.get(*one);
        assert_eq!(before.keys().chain(after.keys()).filter(other).collect::<Vec<_>>(), [&PathBuf::new(); 0], "{words:?}");
    }
    assert!(folder.0.join("kept").is_dir());
}

// --- what stays behind

/// Somebody can stop this program while the compiler is busy, as an editor does when it closes. Then nobody waits for the compiler any more, and it ends as well.
#[cfg(target_os = "linux")]
#[test]
fn the_compiler_ends_with_whoever_asked() {
    let folder = Folder::new("left-behind");
    // For each call, the compiler looks at all methods with that name, and that takes it minutes
    let each = |at: usize, all: [&'static str; 5]| (0..6).map(|one| all[at / 5usize.pow(one) % 5]).collect::<Vec<_>>();
    let inputs = |at| std::iter::zip("abcdef".chars(), each(at, ["int", "long", "double", "Object", "String"])).map(|one| format!("{} {}", one.1, one.0)).collect::<Vec<_>>().join(", ");
    let methods = (0..5000).map(|at| format!("static void f({}) {{ }}\n", inputs(at)));
    let calls = (0..1500).map(|at| format!("static void g{at}() {{ f({}); }}\n", each(at, ["1", "1L", "1.0", "(Object) null", "(String) null"]).join(", ")));
    folder.write("in/src/Slow.java", format!("class Slow {{ {} }}", methods.chain(calls).collect::<String>()));
    let kept = folder.0.join("kept");
    let mut child = folder.holds(&[Path::new("check"), Path::new("in")], kept.to_str().unwrap()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    // It runs in a folder of its own among what's kept. And once it has used so much, it compiles
    let compiler = || {
        let all = std::fs::read_dir("/proc").unwrap().filter_map(|one| one.ok()?.file_name().into_string().ok()?.parse::<u32>().ok());
        all.filter(|one| std::fs::read_link(format!("/proc/{one}/cwd")).is_ok_and(|one| one.starts_with(kept.join("java")))).find_map(|one| {
            let about = std::fs::read_to_string(format!("/proc/{one}/stat")).ok()?;
            let after: Vec<&str> = about.rsplit(')').next()?.split_whitespace().collect();
            Some((one, after[11].parse::<u64>().ok()? + after[12].parse::<u64>().ok()?))
        })
    };
    let start = Instant::now();
    while compiler().is_none_or(|one| one.1 < 400) {
        assert!(start.elapsed() < Duration::from_secs(100) && child.try_wait().unwrap().is_none(), "it doesn't compile");
        std::thread::sleep(Duration::from_millis(50));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    let start = Instant::now();
    while let Some((left, _)) = compiler() {
        if start.elapsed() > Duration::from_secs(20) {
            _ = Command::new("kill").args(["-9", &left.to_string()]).status();
            panic!("the compiler goes on");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
