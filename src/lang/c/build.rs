//! Finds out what gets compiled and with which words, and lets `clang` do it.

use super::clang;
use super::options::{self, Options, Word, behind_compiler};
use super::source::{HELPERS, Read, helper_name};
use super::types::Files;
use super::wording::{Cast, Casts};
use super::{unused, wording};
use crate::core::form::Text;
use crate::core::saved::{keep_text, kept_text};
use crate::lang::walk::{self, Walk};
use crate::lang::{Passing, Trouble};
use crate::llvm::{Dialect, by_itself};
use serde_json::json;
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// How the project compiles one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub file: PathBuf,
    /// Where the project would compile it. `#line 12 "days.y"` counts from there, and nothing else does: clang itself runs in a folder of ours.
    pub folder: PathBuf,
    pub options: Options,
    /// Words that only count sometimes. Each of these goes into a build of its own, behind the first one.
    pub sometimes: Vec<Options>,
}

impl Order {
    /// What clang gets in this build: 0 is the usual one.
    fn also(&self, number: usize) -> Option<&Options> {
        number.checked_sub(1).and_then(|one| self.sometimes.get(one))
    }

    pub fn watched(&self, number: usize) -> bool {
        self.options.watched() || self.also(number).is_some_and(|one| one.watched())
    }

    /// All that clang gets to hear of the project in this build.
    pub fn words(&self, number: usize) -> Vec<String> {
        std::iter::once(&self.options).chain(self.also(number)).flat_map(|one| one.for_clang()).map(String::from).collect()
    }

    /// Nobody here knows what these words of the project do to the code in this build.
    pub fn left(&self, number: usize) -> Vec<&str> {
        self.options.left().iter().chain(self.also(number).into_iter().flat_map(|one| one.left())).map(|one| &**one).collect()
    }
}

/// Everything that a project compiles.
#[derive(Default)]
pub struct Plan {
    pub orders: Vec<Order>,
    /// Links that lead out of the project, where sources are looked for. Nobody follows them, and they may have any function of the program in them.
    pub closed: Vec<PathBuf>,
    pub troubles: Vec<Trouble>,
}

pub struct Made {
    pub ir: String,
    /// The helpers that don't compile, and why.
    pub refused: Vec<(Text, String)>,
    /// Places where the compiler sees something undefined that isn't in the IR any more.
    pub undefined: Vec<(PathBuf, u32, &'static str)>,
    /// Lines with `source::KEPT`.
    pub kept: Vec<(PathBuf, u32)>,
    /// Some words had to be left out, and why.
    pub without: Option<String>,
    /// Nobody can be sure that the project gets the same program as the one here, and this is why.
    pub strange: Option<String>,
}

/// The files that went in, as far as they're known, and what came out.
pub type Outcome = (Vec<PathBuf>, Result<Made, Vec<Trouble>>);

/// `-O1` without any passes: the same code as with `-O0`, and it also says where a function without a body is declared, when a variable's life
/// ends, and what's in `inline` functions. The sanitizers write down what's undefined and can't be seen in the IR otherwise.
const WORDS: [&str; 34] = [
    "-O1", "-Xclang", "-disable-llvm-passes", "-U__OPTIMIZE__", "-fstrict-aliasing", "-g", "-fno-discard-value-names", "-Xclang", "-femit-all-decls", "-S", "-emit-llvm",
    "-fsanitize=signed-integer-overflow,integer-divide-by-zero,shift,array-bounds,vla-bound,float-cast-overflow,alignment,nonnull-attribute", "-fsanitize-trap=all", "-fno-caret-diagnostics", "-fno-color-diagnostics", "-ferror-limit=0", "-Qunused-arguments", "-fno-crash-diagnostics",
    // clang would work out `strcmp("a", "c")` by itself, and only the side of 0 is sure
    "-fno-builtin-strcmp", "-fno-builtin-strncmp", "-fno-builtin-memcmp", "-fno-builtin-bcmp", "-fno-builtin-wcscmp", "-fno-builtin-wcsncmp", "-fno-builtin-wmemcmp",
    "-Wunsequenced", "-Wformat", "-Winteger-overflow", "-Wshift-negative-value", "-Wshift-sign-overflow", "-Wnonnull", "-Wcast-align", "-Wunknown-pragmas", "-MD",
];
/// Up to version 19, a function of `<immintrin.h>` calls one that needs more of the processor than it says itself. Only who uses it gets to know that, but here,
/// clang has to write down all of them. So it may have that as well, as long as the project doesn't see it, and doesn't ask for it itself.
const TILES: [&str; 3] = ["-mamx-int8", "-U__AMX_INT8__", "-U__AMX_TILE__"];
/// `isdigit` and its like are functions then, and no tables that nobody can see into.
const NO_TABLES: &str = "-D__NO_CTYPE";

/// For the helpers: numbers are compared as they are, whatever C would turn them into.
const COMPARES: [&str; 4] = [
    "-D__HOLDS_REAL(a)=(__builtin_classify_type(a) == 8)",
    "-D__HOLDS_SAME(a, b)=_Static_assert(__HOLDS_REAL(a) || !__HOLDS_REAL(b), \"it's a whole number, and the line has one that isn't\"); \
        _Static_assert(sizeof(a) <= 8 && sizeof(b) <= 8, \"it has more than 64 bits\"); \
        _Static_assert(!__HOLDS_REAL(a) || __HOLDS_REAL(b) || (__builtin_constant_p(b) ? (b) <= (1ll << 53) && ((b) >= 0 || (b) >= -(1ll << 53)) : sizeof(b) < 8), \
            \"a decimal can't be told apart from its neighbours there\")",
    "-D__HOLDS_LE(a, b)=__builtin_choose_expr(__HOLDS_REAL(a) || __HOLDS_REAL(b), (double)(a) <= (double)(b), \
        ((a) < 0 ? (b) >= 0 || (long long)(a) <= (long long)(b) : (b) >= 0 && (unsigned long long)(a) <= (unsigned long long)(b)))",
    "-D__HOLDS_LT(a, b)=__builtin_choose_expr(__HOLDS_REAL(a) || __HOLDS_REAL(b), (double)(a) < (double)(b), !__HOLDS_LE(b, a))",
];

pub const TOO_FAR: &str = "shifts by more bits than there are";
/// Only since version 22.
const ODD_PLACE: &str = "may read or write something at a place where it can't lie, and this version of clang doesn't say whether it may there";
const UNDEFINED: [(&str, &str); 13] = [
    ("[-Winteger-overflow]", "gets a number that's too big"),
    ("[-Wdivision-by-zero]", "divides by zero"),
    ("[-Wshift-negative-value]", "shifts a number below zero"),
    ("[-Wshift-overflow]", "shifts a number until it's too big"),
    ("[-Wshift-sign-overflow]", "shifts a number into its sign"),
    ("[-Wshift-count-overflow]", TOO_FAR),
    ("[-Wshift-count-negative]", "shifts by less than nothing"),
    ("[-Wunsequenced]", "changes something and uses it at once, and nobody knows what comes first"),
    ("[-Wformat]", "prints or reads something as another kind than it is"),
    ("[-Wformat-insufficient-args]", "prints or reads more than it gets"),
    ("[-Wformat-invalid-specifier]", "prints or reads something in a way that doesn't exist"),
    ("[-Wnan-infinity-disabled]", "asks for decimals that this compiler doesn't expect at all"),
    ("[-Wnonnull]", "gives null where it isn't allowed"),
];

fn trouble(file: String, line: u32, what: String) -> Trouble {
    Trouble { file: file.into(), line, what, is_note: false }
}

/// Where `compile_commands.json` lies: beside the sources, or where CMake and Meson leave it.
pub fn commands(root: &Path) -> Option<PathBuf> {
    ["", "build", "builddir", "_build", "out"].iter().map(|one| root.join(one).join("compile_commands.json")).find(|one| one.is_file())
}

/// What the linker does isn't in any answer.
fn swapped(root: &Path, file: &Path) -> Option<Trouble> {
    let text = walk::read(&root.join(file)).ok()?;
    let word = options::swaps(&String::from_utf8_lossy(&text))?;
    let what = format!("with `{word}`, the linker puts other functions in the place of some. The answers here are about the sources as they stand there");
    Some(Trouble { is_note: true, ..trouble(file.display().to_string(), 0, what) })
}

/// What lies somewhere else, and this build file names it: `cc main.c ../shared/a.c`, also with a `*` in the last part. Behind a variable that's only known when it runs, nobody finds it.
fn named_beside(root: &Path, file: &Path) -> Vec<PathBuf> {
    let (file, root) = (root.join(file), clean(root));
    let (Ok(text), Some(folder)) = (walk::read(&file), file.parent()) else { return vec![] };
    let mut found = vec![];
    for line in String::from_utf8_lossy(&text).lines() {
        let line = line.split('#').next().unwrap_or("");
        for word in line.split(|one: char| one.is_whitespace() || "\"'(),;=[]".contains(one)).filter(|one| one.ends_with(".c")) {
            // `${CMAKE_CURRENT_SOURCE_DIR}/../shared/a.c`
            let Some(at) = word.find("../").filter(|at| *at == 0 || word[..*at].ends_with("}/") || word[..*at].ends_with(")/")) else { continue };
            let path = clean(&folder.join(&word[at..]));
            let (Some(above), Some(name)) = (path.parent(), path.file_name().and_then(|one| one.to_str())) else { continue };
            if name.contains('*') {
                let all = std::fs::read_dir(above).into_iter().flatten().flatten().filter(|one| one.file_name().to_str().is_some_and(|one| super::make::fits(name, one)));
                found.extend(all.map(|one| above.join(one.file_name())));
            } else {
                found.push(path);
            }
        }
    }
    found.retain(|one| !one.starts_with(&root) && one.is_file());
    found
}

/// What `compile_commands.json` says, or else each `.c` in `src`, and beside a `Makefile`. Or it's a lone file.
pub fn plan(root: &Path) -> Result<Plan, Vec<Trouble>> {
    let folder = if root.is_dir() { root } else { root.parent().unwrap_or(root) };
    let of = |file: &Path, options: Options, sometimes: Vec<Options>| Order { file: clean(file), folder: folder.into(), options, sometimes };
    let from = |words: &[&str]| Options::of(&words.iter().map(|one| one.to_string()).collect::<Vec<_>>(), folder);
    if !root.is_dir() {
        return Ok(Plan { orders: vec![of(root, if is_header(root) { Options::default() } else { from(&["-I."]) }, vec![])], ..Plan::default() });
    }
    if let Some(commands) = commands(root) {
        let read = walk::read(&commands).map_err(|why| why.to_string()).and_then(|text| from_commands(&String::from_utf8_lossy(&text), commands.parent().unwrap_or(root)));
        let orders = read.map_err(|why| vec![trouble(relative(&commands, root), 0, format!("can't be read: {why}"))])?;
        return Ok(Plan { orders, troubles: swapped(root, Path::new(&relative(&commands, root))).into_iter().collect(), ..Plan::default() });
    }
    let (mut plan, mut is_foreign) = (Plan::default(), false);
    let folders: Vec<String> = ["include", "src", "."].iter().filter(|one| root.join(one).is_dir()).map(|one| format!("-I{one}")).collect();
    let mut words = options::read(&folders, root);
    let mut files = all_of(Walk::new(root, &root.join("src"), &|_| true), &mut plan.closed);
    let (mut sometimes, mut own) = (vec![], rustc_hash::FxHashMap::default());
    let (mut closed, mut all) = (vec![], files.clone());
    all.extend(all_of(Walk::new(root, root, &|_| false), &mut closed));
    if let Some(found) = super::make::read(root, &all) {
        files = all;
        files.extend(named_beside(root, &found.file));
        plan.closed.append(&mut closed);
        is_foreign = found.is_foreign;
        own = found.own.into_iter().collect::<rustc_hash::FxHashMap<PathBuf, Vec<Word>>>();
        // Whoever says nothing about it gets no optimization
        words.extend(options::read(&["-O0".to_string()], root));
        words.extend(found.always);
        plan.troubles.extend(swapped(root, &found.file));
        // Most of them make no difference for most files
        let texts: Vec<Vec<u8>> = if found.sometimes.is_empty() { vec![] } else { all_texts(root) };
        let is_used = |word: &Word| {
            let is_there = |name: &str| texts.iter().any(|one| memchr::memmem::find(one, name.as_bytes()).is_some());
            if let Some(mut names) = word.only_says() {
                return names.any(is_there);
            }
            let name = word.said.strip_prefix("-D").or(word.said.strip_prefix("-U")).map(|one| one.split('=').next().unwrap_or(""));
            name.is_none_or(is_there)
        };
        let (ways, left) = super::make::ways(found.sometimes.into_iter().filter(is_used).collect());
        sometimes = ways.into_iter().map(|one| one.into_iter().collect()).collect();
        let unclear: Vec<String> = found.unclear.into_iter().chain(left.into_iter().map(|one| one.said)).collect();
        if !unclear.is_empty() {
            let what = format!("nobody runs this here, and it says something that only shows then: `{}`. With a `compile_commands.json`, everything gets compiled as it should be", unclear.join(" "));
            plan.troubles.push(Trouble { is_note: true, ..trouble(found.file.display().to_string(), 0, what) });
        }
    }
    let mut headers = vec![];
    // Also while somebody changes something, and two of them have the same function for a moment
    if files.is_empty() && !super::make::has_one(root) && (beside(root).len() > 1 || super::flat::is_one(root)) {
        files.extend(all_of(Walk::new(root, root, &|_| false), &mut plan.closed));
        headers = super::flat::unused_headers(root).iter().map(|one| of(one, Options::default(), vec![])).collect();
    }
    files.sort();
    files.dedup();
    plan.closed.sort();
    plan.closed.dedup();
    let options = |file: &PathBuf| words.iter().chain(own.get(file).into_iter().flatten()).cloned().collect::<Options>().foreign(is_foreign);
    plan.orders = files.iter().map(|one| of(one, options(one), sometimes.clone())).chain(headers).collect();
    Ok(plan)
}

fn is_source(file: &Path) -> bool {
    file.extension().is_some_and(|one| one == "c")
}

fn is_header(file: &Path) -> bool {
    file.extension().is_some_and(|one| one == "h")
}

/// The `.c` files of this walk. `closed`: and where it couldn't look for more of them.
fn all_of(mut walk: Walk, closed: &mut Vec<PathBuf>) -> Vec<PathBuf> {
    let found = walk.by_ref().filter(|one| is_source(one)).collect();
    closed.extend(walk.closed.into_iter().filter(|one| is_source(one) || one.is_dir()));
    found
}

/// The `.c` files that lie in this folder itself.
pub fn beside(root: &Path) -> Vec<PathBuf> {
    all_of(Walk::new(root, root, &|_| false), &mut vec![])
}

fn all_texts(root: &Path) -> Vec<Vec<u8>> {
    let below = ["src", "include"].into_iter().flat_map(|one| Walk::new(root, &root.join(one), &|_| true));
    Walk::new(root, root, &|_| false).chain(below).filter(|one| is_source(one) || is_header(one)).filter_map(|one| walk::read(&one).ok()).collect()
}

/// Is there a `.c` file below its `src`?
pub fn has_sources(root: &Path) -> bool {
    Walk::new(root, &root.join("src"), &|_| true).any(|one| is_source(&one))
}

fn from_commands(text: &str, root: &Path) -> Result<Vec<Order>, String> {
    let all: Vec<serde_json::Value> = serde_json::from_str(text).map_err(|why| why.to_string())?;
    let mut orders: Vec<Order> = vec![];
    for one in &all {
        let folder = root.join(one["directory"].as_str().unwrap_or(""));
        let file = clean(&folder.join(one["file"].as_str().ok_or("an entry has no `file`")?));
        if !is_source(&file) {
            continue;
        }
        let words = match (one["arguments"].as_array(), one["command"].as_str()) {
            (Some(all), _) => all.iter().filter_map(|one| one.as_str().map(String::from)).collect(),
            (_, Some(command)) => split(command),
            _ => return Err(format!("the entry for {} has no `arguments` and no `command`", file.display())),
        };
        // Whoever says nothing about it gets no optimization
        let (is_foreign, words): (bool, Vec<String>) = (options::is_foreign(&words), ["-O0".to_string()].into_iter().chain(behind_compiler(&words).iter().cloned()).collect());
        let order = Order { options: Options::of(&words, &folder).foreign(is_foreign), file, folder: clean(&folder), sometimes: vec![] };
        if !orders.contains(&order) {
            orders.push(order);
        }
    }
    Ok(orders)
}

/// As a shell would do it. What stands in backticks stays one word with them: nobody runs that here.
pub fn split(command: &str) -> Vec<String> {
    let (mut found, mut word, mut quote, mut signs) = (vec![], None::<String>, None, command.chars().peekable());
    while let Some(one) = signs.next() {
        let is_escape = one == '\\' && (quote.is_none() || quote == Some('"') && matches!(signs.peek(), Some('"' | '\\' | '$' | '`')));
        match (quote, one) {
            _ if is_escape => word.get_or_insert_default().extend(signs.next()),
            (None, '\'' | '"') => (quote, _) = (Some(one), word.get_or_insert_default()),
            (Some(open), _) if open == one => quote = None,
            (None, '`') => {
                let word = word.get_or_insert_default();
                word.push(one);
                word.extend(signs.by_ref().take_while(|one| *one != '`'));
                word.push(one);
            }
            (None, _) if one.is_whitespace() => found.extend(word.take()),
            _ => word.get_or_insert_default().push(one),
        }
    }
    found.extend(word);
    found
}

/// Why nobody can work with this file. Its name goes through what the compiler writes: the list of the files that went in, and what it has to say. If it can't be
/// told apart from the rest there, this would be about something else.
fn refused(file: &Path) -> Option<String> {
    if file.to_str().is_none_or(|one| one.chars().any(char::is_control) || SIGNS.iter().any(|sign| one.contains(sign.0))) {
        return Some("this file isn't read, because there are signs in its name that nobody can tell apart from what the compiler writes".into());
    }
    match std::fs::metadata(file) {
        Ok(about) if about.is_file() && about.len() > walk::MOST => Some(format!("this file has more than {} MB, and nobody reads that much here", walk::MOST >> 20)),
        Ok(about) if about.is_file() => None,
        Ok(_) => Some("this isn't an ordinary file, and nothing else gets read".into()),
        Err(why) => Some(format!("this file can't be read: {why}")),
    }
}

/// Compiles a file to LLVM IR. `out`: what comes out gets called like this. `helped`: files that get helpers.
/// `number`: which build it is. From the second one on, there are no assertions.
pub fn compile(order: &Order, number: usize, files: &Files, out: &Path, helped: &[(PathBuf, Arc<Read>)]) -> Outcome {
    let also = order.also(number).filter(|one| !one.words().is_empty());
    let result = compile_with(order, also, number > 0, files, out, helped);
    match (&result.1, also) {
        (Err(troubles), Some(also)) => {
            let (taken, made) = compile_with(order, None, true, files, out, helped);
            let why = troubles.first().map_or("", |one| &one.what);
            let without = Some(format!("with `{}`, which may count as well, this doesn't compile: {why}", also.words().join(" ")));
            (taken, made.map(|made| Made { without, ..made }))
        }
        _ => result,
    }
}

fn compile_with(order: &Order, also: Option<&Options>, is_second: bool, files: &Files, out: &Path, helped: &[(PathBuf, Arc<Read>)]) -> Outcome {
    let base = &*files.base;
    let all = || std::iter::once(&order.options).chain(also);
    // A number that gets too big begins again from below
    let wraps = Options::last(all(), "-fwrapv", "-fno-wrapv").or(Options::last(all(), "-fno-strict-overflow", "-fstrict-overflow"));
    let has_any_kind = Options::last(all(), "-fno-strict-aliasing", "-fstrict-aliasing");
    let fail = |deps, line, what| (deps, Err(vec![trouble(files.shown(&order.file), line, what)]));
    if let Some(why) = refused(&order.file) {
        return fail(vec![], 0, why);
    }
    let mut refused_helpers: Vec<(Text, String)> = vec![];
    let mut told: Option<Told> = None;
    loop {
        let overlay = if helped.is_empty() { None } else {
            let names: Vec<Text> = refused_helpers.iter().map(|one| one.0.clone()).collect();
            match overlay(helped, &names, out) {
                Ok(file) => Some(file),
                Err(why) => return fail(vec![], 0, format!("can't write into {}: {why}", out.display())),
            }
        };
        let (ir, deps) = (out.with_extension("ll"), out.with_extension("d"));
        let ran = clang::run(out.parent().unwrap_or(out), |command| {
            // Another processor doesn't know that word, and then nothing would compile
            let is_other = |one: &str| one.strip_prefix("--target=").is_some_and(|one| !one.starts_with("x86_64"));
            let has_tiles = |one: &String| one.starts_with("-mamx") || one.starts_with("-march=") && (one.contains("rapids") || one.ends_with("=native")) || is_other(one);
            command.args(TILES.iter().filter(|_| cfg!(target_arch = "x86_64") && !all().flat_map(|one| one.words()).any(has_tiles)));
            command.args(all().flat_map(|one| one.for_clang())).args(WORDS).arg(NO_TABLES).arg(if is_second { "-DNDEBUG" } else { "-UNDEBUG" });
            command.args(told.iter().flat_map(|one| &one.words));
            // Since version 19, clang asks there as well
            command.args((wraps == Some(true)).then_some("-fno-sanitize=signed-integer-overflow"));
            if let Some(file) = overlay {
                command.args(COMPARES).arg("-ivfsoverlay").arg(file);
            }
            let mut named = std::ffi::OsString::from("-fdebug-compilation-dir=");
            named.push(&order.folder);
            command.arg(named).arg("-MF").arg(&deps).arg("-o").arg(&ir).arg("-xc").arg(&order.file);
        });
        let (is_fine, text) = match ran {
            Ok(ran) => ran,
            Err(why) => return fail(vec![], 0, why),
        };
        let said: Vec<Said> = text.lines().filter_map(Said::read).collect();
        if told.is_none() {
            // If it failed, nobody has written down yet what it has read
            let read = if is_fine { std::fs::read_to_string(&deps).map(|one| depends(&one)).unwrap_or_default() } else { vec![] };
            let asks: std::collections::BTreeSet<&Path> = [&*order.file].into_iter().chain(read.iter().map(|one| &**one)).chain(said.iter().filter(|one| one.is_error).map(|one| &*one.file)).filter(|one| files.name(one).is_some()).collect();
            if !told.insert(Told::of(all(), &asks)).words.is_empty() {
                continue;
            }
        }
        if !is_fine {
            // Without the helpers that don't compile, it may work
            let odd = said.iter().filter(|one| one.is_error).filter_map(|one| Some((helper_name(one.file.to_str()?.split_once(HELPERS)?.1, one.line as usize), one.what.clone())));
            let new: Vec<_> = odd.filter(|one| !refused_helpers.iter().any(|old| old.0 == one.0)).collect();
            if !new.is_empty() {
                refused_helpers.extend(new);
                continue;
            }
            let shown = |one: &Said| match one.file.is_absolute() && !one.file.starts_with(base) && files.name(&one.file).is_none() {
                // Nobody would see what's wrong in a file from elsewhere
                true => trouble(files.shown(&order.file), 0, format!("{}:{}: {}", one.file.display(), one.line, one.what)),
                false => trouble(files.shown(&one.file), one.line, one.what.clone()),
            };
            let mut errors: Vec<Trouble> = said.iter().filter(|one| one.is_error).map(shown).collect();
            if errors.len() > MANY_ERRORS {
                let last = format!("{}, and there are {} more after this one", errors[MANY_ERRORS - 1].what, errors.len() - MANY_ERRORS);
                errors.truncate(MANY_ERRORS);
                errors[MANY_ERRORS - 1].what = last;
            }
            // It broke down, or doesn't like its words. Then it may write pages about itself
            let about = text.lines().find_map(|one| ["clang: error: ", "error: ", "fatal error: ", "LLVM ERROR: "].iter().find_map(|begin| one.strip_prefix(begin))).unwrap_or("it breaks down");
            return if errors.is_empty() { fail(vec![], 0, format!("clang can't compile it: {about}")) } else { (vec![], Err(errors)) };
        }
        // A change in any of them makes another program of it
        let Some(deps) = std::fs::read(&deps).ok().and_then(|one| String::from_utf8(one).ok()).map(|one| depends(&one)) else {
            // For an `#embed` that isn't there, clang 23 says nothing about it
            return fail(vec![], 0, "one of the files that it takes in isn't there, or has signs in its name that nobody here can read".into());
        };
        if let Some(strange) = deps.iter().find(|one| refused(one).is_some() && !is_empty_device(one)) {
            return fail(vec![], 0, format!("one of the files that it takes in can't be told apart from others by its name, isn't an ordinary one, or is too big: {}", strange.display().to_string().escape_debug()));
        }
        let mut undefined: Vec<_> = said.iter().filter_map(|one| Some((one.file.clone(), one.line, UNDEFINED.iter().find(|kind| one.what.ends_with(kind.0))?.1))).collect();
        let kept = said.iter().filter(|one| one.what.starts_with("unknown pragma ignored")).map(|one| (one.file.clone(), one.line)).collect();
        let says_nodebug = || deps.iter().filter(|one| files.name(one).is_some()).any(|one| walk::read(one).is_ok_and(|one| memchr::memmem::find(&one, b"nodebug").is_some()));
        let is_ours = |file: Option<&str>| file.map_or_else(says_nodebug, |one| one.contains(HELPERS) || files.ours(one).is_some());
        let casts = said.iter().filter(|one| one.what.ends_with("[-Wcast-align]")).map(|one| Cast { file: one.file.clone(), line: one.line, column: one.column }).collect();
        let text_of = |path: &Path| walk::read(path).ok().map(|one| String::from_utf8_lossy(&one).into_owned());
        let mut doubts = vec![];
        let ir = read(&ir, &is_ours, has_any_kind == Some(true), &Casts { all: casts, text: &text_of }, &mut doubts);
        undefined.extend(doubts.into_iter().map(|(file, line)| (file, line, ODD_PLACE)));
        let mut ir = match ir {
            Err(why) => return fail(deps, 0, why),
            // The core counts on addresses with 64 bits
            Ok(ir) if ir.lines().take(5).any(|one| one.starts_with("target datalayout") && one.contains("-p:32:32")) => return fail(deps, 0, "it's compiled for 32 bits, and only 64 can be checked so far".into()),
            Ok(ir) => ir,
        };
        let strange = match passed_over(&text) {
            None if let Some(strange) = told.as_mut().and_then(|one| one.strange.take()) => Some(strange),
            Some(what) => Some(format!("isn't compiled here as the project says, because {what}")),
            None if ir.contains("\"no-nans-fp-math\"=\"true\"") && clang::find().is_ok_and(|one| one.version < clang::SAYS_NAN) => {
                Some(format!("is compiled without NaN and infinity, and before version {}, clang doesn't say who asks for them anyway", clang::SAYS_NAN))
            }
            None => None,
        };
        if all().any(|one| one.has("-ftrapv")) {
            // Sums, products and differences that are too big crash then, and aren't undefined
            ir = ["0", "12", "13", "21"].iter().fold(ir.replace("!nosanitize", "!trapv"), |ir, kind| ir.replace(&format!("@llvm.ubsantrap(i8 {kind})"), "@llvm.trap()"));
        }
        return (deps, Ok(Made { ir, refused: refused_helpers, undefined, kept, without: None, strange }));
    }
}

/// What the compiler says about the library that a file with these words gets, whatever it takes of it: all macros behind `<features.h>`. `folder`: one of ours.
pub fn macros_of_library(order: &Order, number: usize, folder: &Path) -> Option<String> {
    let (from, to) = (folder.join("library.c"), folder.join("library.h"));
    std::fs::write(&from, "#include <features.h>\n").ok()?;
    let (is_fine, _) = clang::run(folder, |command| _ = command.args(order.words(number)).args(["-w", "-E", "-dM", "-o"]).arg(&to).arg("-xc").arg(&from)).ok()?;
    std::fs::read_to_string(&to).ok().filter(|_| is_fine)
}

/// What the files of a project get to hear in macros about how they're compiled, because one of them has such a name in it. The library's own headers ask for `__OPTIMIZE__` as well, and have other functions then,
/// but what those do is the same: so they stay as they are.
#[derive(Default)]
struct Told {
    words: Vec<&'static str>,
    /// It asks for something that gcc and clang don't say in the same way.
    strange: Option<String>,
}

impl Told {
    fn of<'a>(all: impl Iterator<Item = &'a Options>, files: &std::collections::BTreeSet<&Path>) -> Told {
        let mut all = all.flat_map(|one| one.says()).peekable();
        if all.peek().is_none() {
            return Told::default();
        }
        let texts: Vec<Vec<u8>> = files.iter().filter_map(|one| walk::read(one).ok()).collect();
        let asks = |name: &str| texts.iter().any(|one| memchr::memmem::find(one, name.as_bytes()).is_some());
        let (mut words, mut strange): (Vec<&str>, Vec<(&str, &str)>) = (vec![], vec![]);
        for (word, said) in all.filter(|one| !by_itself::watches(one.0) && asks(options::macro_of(one.0))) {
            // The last one counts
            strange.retain(|one| !options::macro_of(word).starts_with(one.0));
            if word.starts_with('-') { words.push(word) } else { strange.push((word, said)) }
        }
        if words.iter().rfind(|one| options::macro_of(one) == "__OPTIMIZE__").is_some_and(|one| one.starts_with("-D")) {
            words.extend((!asks("__NO_INLINE__")).then_some("-D__NO_INLINE__=1"));
            words.extend((!asks("_FORTIFY_SOURCE")).then_some("-U_FORTIFY_SOURCE"));
        }
        let strange = strange.first().map(|(name, said)| format!("asks for `{name}..`, and with `{said}`, not every compiler says the same there"));
        Told { words, strange }
    }
}

/// What the compiler has written, in the words that everybody here knows. `has_any_kind`: in this project, an `int` may also be read as a `float`. clang always
/// says which one it is, as `wording` needs that, but then nobody else may ask for it.
fn read(ir: &Path, is_ours: &dyn Fn(Option<&str>) -> bool, has_any_kind: bool, casts: &Casts, doubts: &mut Vec<(PathBuf, u32)>) -> Result<String, String> {
    let (version, mut ir) = (clang::find()?.version, std::fs::read_to_string(ir).map_err(|why| why.to_string())?);
    if let Cow::Owned(new) = unused::without(&ir, is_ours) {
        ir = new;
    }
    match wording::plain(&ir, version, casts) {
        Ok((new, odd)) => {
            *doubts = odd;
            if let Cow::Owned(new) = new {
                ir = new;
            }
        }
        Err(what) => return Err(format!("clang says something about this file that nobody here knows, so none of it counts: {what}")),
    }
    Ok(if has_any_kind { ir.replace(", !tbaa !", ", !anykind !") } else { ir })
}

/// Compiles a text that belongs to no project. What came out is kept, once for all projects.
pub fn plain(text: &str, kept: &Path) -> Option<String> {
    let name = format!("c-library-{:016x}.ll", hash_bytes(format!("{}{WORDS:?}{text}", clang::find().ok()?.name).as_bytes()));
    let ir = kept.join(&name);
    if let Some(ir) = kept_text(&ir) {
        return Some(ir);
    }
    let folder = Passing::new(kept);
    let (source, new) = (folder.0.join("a.c"), folder.0.join("a.ll"));
    std::fs::write(&source, text).ok()?;
    let ran = clang::run(&folder.0, |command| _ = command.args(&WORDS[..WORDS.len() - 1]).arg("-o").arg(&new).arg(&source)).ok()?;
    let made = read(&new, &|_| true, false, &Casts::NONE, &mut vec![]).ok().filter(|_| ran.0)?;
    let _ = keep_text(kept, &ir, &made);
    for one in std::fs::read_dir(kept).into_iter().flatten().flatten() {
        if one.file_name().to_str().is_some_and(|other| other.starts_with("c-library-") && other.ends_with(".ll") && other != name) {
            let _ = std::fs::remove_file(one.path());
        }
    }
    Some(made)
}

/// Makes the compiler see other texts in these files.
fn overlay(helped: &[(PathBuf, Arc<Read>)], refused: &[Text], out: &Path) -> std::io::Result<PathBuf> {
    let mut roots = vec![];
    for (at, (path, read)) in helped.iter().enumerate() {
        let (path, text) = (path.display().to_string(), out.with_extension(format!("{at}.txt")));
        std::fs::write(&text, read.helped(&path, refused))?;
        roots.push(json!({"type": "file", "name": path, "external-contents": text}));
    }
    let file = out.with_extension("yaml");
    std::fs::write(&file, json!({"version": 0, "case-sensitive": true, "use-external-names": false, "roots": roots}).to_string())?;
    Ok(file)
}

/// What the compiler writes behind a place, and whether it's an error.
const SIGNS: [(&str, bool); 3] = [(": error: ", true), (": fatal error: ", true), (": warning: ", false)];
/// Nobody reads a thousand of them.
const MANY_ERRORS: usize = 50;

/// `/p/src/a.c:3:12: error: ..`: all paths are whole, because clang only gets such ones.
struct Said {
    file: PathBuf,
    line: u32,
    column: u32,
    is_error: bool,
    what: String,
}

impl Said {
    fn read(text: &str) -> Option<Said> {
        let (place, what, is_error) = SIGNS.iter().find_map(|one| text.split_once(one.0).map(|all| (all.0, all.1, one.1)))?;
        let mut parts = place.rsplitn(3, ':');
        let (column, line, file) = (parts.next()?.parse().unwrap_or(0), parts.next()?.parse().ok()?, parts.next()?);
        Some(Said { file: clean(Path::new(file)), line, column, is_error, what: what.into() })
    }
}

/// clang knows some words that it doesn't follow, and which ones those are isn't the same in each version. It only warns about them, and what it writes isn't
/// what the project asks for then.
pub fn passed_over(said: &str) -> Option<&str> {
    said.lines().filter_map(|one| one.strip_prefix("clang: warning: ")).find(|one| !one.starts_with("overriding ") && !one.contains(" is deprecated"))
}

/// `#include "/dev/null"` is a way to take in nothing.
fn is_empty_device(path: &Path) -> bool {
    path == Path::new("/dev/null")
}

/// `a.o: /p/src/a.c /p/inc/my\ file.h \`, and then the next line. clang writes each other sign as it is, also a tab or a line break, so only what it puts between two names ends one.
fn depends(text: &str) -> Vec<PathBuf> {
    let text = text.strip_suffix('\n').unwrap_or(text).replace(" \\\n  ", " ");
    let (mut found, mut word, mut signs) = (vec![], String::new(), text.split_once(": ").map_or("", |one| one.1).chars().peekable());
    while let Some(one) = signs.next() {
        match one {
            '\\' if matches!(signs.peek(), Some(' ' | '#')) => word.extend(signs.next()),
            '$' if signs.peek() == Some(&'$') => word.extend(signs.next()),
            ' ' => found.push(std::mem::take(&mut word)),
            _ => word.push(one),
        }
    }
    found.push(word);
    found.iter().filter(|one| !one.is_empty()).map(|one| clean(Path::new(one))).collect()
}

/// Without `.` and `..`, as far as the text says it.
pub fn clean(path: &Path) -> PathBuf {
    let mut all = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if all.pop() => {}
            _ => all.push(part),
        }
    }
    all
}

pub fn relative(path: &Path, base: &Path) -> String {
    path.strip_prefix(base).unwrap_or(path).display().to_string()
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |all, one| (all ^ *one as u64).wrapping_mul(0x100000001b3))
}

#[test]
fn a_name_is_one_name() {
    let of = |text: &str| depends(text).iter().map(|one| one.display().to_string()).collect::<Vec<_>>();
    assert_eq!(of("a.o: /p/a.c \\\n  /p/my\\ file.h /p/b\\#1.h \\\n  /p/$$x.h\n"), ["/p/a.c", "/p/my file.h", "/p/b#1.h", "/p/$x.h"]);
    assert_eq!(of("a.o: /p/a.c /p/x\n/etc/hosts \\\n  /p/x\t/etc/hosts\n"), ["/p/a.c", "/p/x\n/etc/hosts", "/p/x\t/etc/hosts"]);
}
