//! The border between the core and the languages. A language part looks at a project and hands over a `Look`: plain data, and nothing that the
//! core would have to ask back about. ADAPTERS.md explains it with an example.

pub mod c;
pub mod dotnet;
pub mod java;
pub mod rust;
#[cfg(test)]
pub mod toy;

use crate::core::form::{Text, Unit};
use crate::core::words::Needs;
use rustc_hash::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// All languages that `holds` knows. A new one is one more line.
pub fn all() -> Vec<Box<dyn Language>> {
    vec![Box::new(rust::Rust), Box::new(c::C), Box::new(java::Java), Box::new(dotnet::Dotnet)]
}

pub trait Language: Sync + Send {
    /// Is this one of its source files? Usually the ending says so.
    fn has(&self, file: &Path) -> bool;

    /// Is this a folder with a project of this language?
    fn is_in(&self, folder: &Path) -> bool;

    /// The folder of the project that this file belongs to. None: the file stands alone.
    fn project_of(&self, file: &Path) -> Option<PathBuf>;

    /// `root`: the folder of a project, or a lone file. `kept`: a folder of its own for what it wants to save. Nothing else gets written to. What's only needed for
    /// a moment goes into a `Passing` in there.
    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project>;
}

pub trait Project: Send {
    /// Builds what has to be built, and says what's there now. `named`: the files that somebody asked about. Empty means the whole project.
    /// `changed`: these files aren't the same as at the last look, whatever their times say.
    /// It may be called again and again, and it has to end up with the same `Look` as if it had just been opened.
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look;
}

/// Everything about a project at this moment.
#[derive(Default)]
pub struct Look {
    pub units: Vec<Arc<Unit>>,
    /// Names without a body in the units. A name that isn't in here either is open: nobody knows what it does.
    pub outside: Arc<FxHashMap<Text, Outside>>,
    /// Bodies that are only fetched if a proof needs them, for instance from the language's own library.
    pub bodies: Option<Arc<dyn Bodies>>,
    pub functions: Vec<Listed>,
    /// Lines about values that belong to no function, such as one that nobody uses. They always need a reason.
    pub loose: Vec<Loose>,
    pub sources: Vec<Arc<Source>>,
    pub troubles: Vec<Trouble>,
    /// How people write a name, if the names in the units are made for a linker. Only for the reasons in the answers.
    pub shown: Option<fn(&str) -> String>,
    /// If a function of the project hands another one a constant table with functions in it, such as those of a `dyn` in Rust: is it as open as
    /// that one? `false`: it isn't, because it's known which functions these are.
    pub tables_are_open: bool,
    /// Does this function, which is known to crash, bring nothing along that has functions of its own? Whoever catches a crash may call those, or
    /// drop what has them. `None`: nobody can say that of any of them.
    pub crashes_plainly: Option<fn(&str) -> bool>,
    /// Nobody can make an address out of a number. So an input that has no function in it by its type never leads to one.
    pub numbers_stay_numbers: bool,
    /// Nothing that the project says can make anything undefined, in its own functions or in others': it's Java, or Rust without a single `unsafe`. Then
    /// what looks undefined in there only looks so, because not everything is known. In doubt: `false`.
    pub is_safe: bool,
}

pub trait Bodies: Send + Sync {
    /// A unit that defines this name.
    fn find(&self, name: &str) -> Option<Arc<Unit>>;

    /// A number that's another one whenever any of these units could be another one. Proofs are kept under it for the next call.
    /// `None`: nobody can say that, so nothing is kept that leans on them.
    fn mark(&self) -> Option<u64> {
        None
    }
}

/// A function that has no body here.
#[derive(Clone, Hash, Debug, Default)]
pub struct Outside {
    pub needs: Needs,
    /// It may need more than that, and this is why.
    pub open: Option<Text>,
    /// It may call functions that it's handed, or that lie in what it's handed.
    pub calls_handed: bool,
    /// It puts numbers from outside at the address in its first input, as many bytes as the second one says.
    pub brings_numbers: bool,
    /// The address that it gives may be one that somebody has handed over before: `strtok(0, ":")`.
    pub gives_kept: bool,
    /// What others have done until then can be seen after it: it takes a lock, for instance, or waits for another thread, or lets a function of the project
    /// run that was given to somebody before. The core knows that of those in the library of C. Whatever else says `What::Unknown` with `to: None` and
    /// `is_harmless` in front of the call does the same.
    pub waits: bool,
    pub does: Does,
}

/// What it does with values and memory, for proofs.
#[derive(Clone, Hash, Debug, Default, PartialEq)]
pub enum Does {
    /// It may change all memory that it can reach, and its answer can be anything.
    #[default]
    Anything,
    /// It crashes, always.
    Crashes,
    /// It ends the program or never comes back.
    Ends,
    /// It changes nothing, and its answer can be anything, another one each time. It may crash.
    Answers,
    /// Gives room for as many bytes as the input at this place says. `may_fail`: or the address 0, if there's no more room.
    Room { size: usize, is_zero: bool, may_fail: bool },
    /// Gives the room at the first place back.
    Frees(usize),
    /// Another room for what's at the first place, with the size at the second place, and with the same content as far as there's room.
    Resizes { at: usize, size: usize, may_fail: bool },
    /// Compares two pieces of memory: 0 if they're equal, and otherwise less or more than 0. Inputs: two addresses and how many bytes.
    ComparesBytes,
    /// Does nothing at all. In the search for needs, what its other inputs lead to may lie behind the first one then.
    Nothing,
    /// Nobody may ever call it: the language doesn't say what happens then. So whoever does breaks every line that people rely on.
    Undefined,
}

/// A function as people see it in the source.
#[derive(Clone, Debug, Default)]
pub struct Listed {
    pub file: Text,
    pub name: String,
    pub first: u32,
    pub last: u32,
    /// The names of its bodies in the units. Closures inside of it aren't named here: the core finds them by their places.
    /// More than one if the compiler has made several from the same text.
    pub bodies: Vec<Text>,
    /// There may be more of this function than the bodies show, and this is why: nothing about it can be complete then.
    /// It has to say something if there's no body.
    pub hidden: Option<Text>,
    /// These bodies come from another build of the same code, which does some things differently: `with NDEBUG`. List the function once for each build,
    /// with the same file, name and lines, and with `None` for the usual one. There's one answer, and where it's only so in this build, it says that.
    pub build: Option<Text>,
    /// Its text says that it gives nothing. In the units, that can look the same as giving a closure that has caught nothing. In doubt: `false`.
    pub gives_nothing: bool,
    /// These bodies only count for what they need, such as those of a build that nobody hands out. Their calls get no answer about values. If no other body
    /// of this function makes such a call, the core says that nobody knows. Keep the limits on their inputs: what only happens for an
    /// input that isn't allowed breaks no promise.
    pub only_needs: bool,
    /// It's no function, but a constant or a field that gets set by code: `static MONTHS: LazyLock<..> = LazyLock::new(|| ..)`. `first` and `last` are its
    /// lines. If that code has a name in the units, it's its body; closures without inputs are found by their places. The answers are only about values.
    pub is_value: bool,
    /// What stands behind `uses`, and in which line.
    pub uses: Option<(u32, Needs)>,
    pub limits: Vec<Limit>,
}

impl Listed {
    /// `later` for `Shelf::later`, and also for `Shelf.later(int, a.Book)`: what stands where it's called. F# has names that are brackets
    /// themselves, `(|Even|Odd|)` and `Shelf.(+)`.
    pub fn last_name(&self) -> &str {
        let mut name = &*self.name;
        while name.ends_with(')') {
            let mut depth = 0;
            let is_open = |one: char| {
                depth += i32::from(one == ')') - i32::from(one == '(');
                depth == 0
            };
            let Some(open) = name.rfind(is_open) else { return name };
            if open == 0 || name[..open].ends_with([':', '.']) {
                return &name[open..];
            }
            name = &name[..open];
        }
        name.rsplit([':', '.']).next().unwrap_or(name)
    }
}

/// A line about values.
#[derive(Clone, Hash, Debug)]
pub struct Limit {
    pub line: u32,
    pub on: On,
    /// As the answer shows it: `gives 28..=31`, `month is 1..=12`.
    pub what: String,
    pub fits: Fits,
}

#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum On {
    /// The place in `Function::inputs`.
    Input(usize),
    Answer,
}

#[derive(Clone, Hash, Debug)]
pub enum Fits {
    /// The value is one whole number, and it has to be in one of these ranges. Both ends belong to them.
    Ranges(Vec<(i128, i128)>),
    /// A function in the units says whether it fits, with one bit. It gets the same inputs as the function that this is about.
    /// For an answer, it calls that function itself.
    Asks(Text),
    /// Nobody can tell, and this is why. The line gets an `unsure`.
    Unknown(Text),
}

#[derive(Clone, Debug)]
pub struct Loose {
    pub file: Text,
    pub line: u32,
    pub name: Option<String>,
    pub what: String,
    pub why: Text,
}

/// The text of a source file, for finding places that nobody has answered.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub file: Text,
    /// Every name in the text, with its line. Not what stands in comments and texts, and not the place where a function gets its name.
    pub words: Vec<(Text, u32)>,
    /// Parts of the text that the build leaves out, from line to line, and why.
    pub left_out: Vec<(u32, u32, Text)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub file: Text,
    /// 0 if no line is to blame.
    pub line: u32,
    pub what: String,
    /// Nothing is wrong, but somebody may want to know.
    pub is_note: bool,
}

/// A folder for a moment. It goes at the end, also after a panic. If the process gets killed before that, the next one that makes such a folder there removes it.
pub struct Passing(pub PathBuf);

impl Passing {
    pub fn new(kept: &Path) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let all = kept.join("passing");
        for old in std::fs::read_dir(&all).into_iter().flatten().flatten() {
            let is_old = old.metadata().and_then(|one| one.modified()).is_ok_and(|one| one.elapsed().is_ok_and(|one| one.as_secs() > 600));
            let name = old.file_name();
            let whose = name.to_str().and_then(|one| one.split('-').next()).filter(|one| one.parse::<u32>().is_ok());
            // Nobody can look into another container, so what's new stays in any case
            if is_old && whose.is_some_and(|one| !Path::new("/proc").join(one).exists()) {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let folder = all.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::create_dir_all(&folder);
        Passing(folder)
    }
}

impl Drop for Passing {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn nothing_stays_that_was_for_a_moment() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let made = Passing::new(&top.0);
    let all = made.0.parent().unwrap().to_path_buf();
    // No process ever has this number. One that's gone since long, one that's gone since a moment, and something of somebody else
    let names = ["4999999-0", "4999999-1", "notes-7"];
    names.iter().for_each(|one| std::fs::create_dir(all.join(one)).unwrap());
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(1000);
    [names[0], names[2]].iter().for_each(|one| std::fs::File::open(all.join(one)).unwrap().set_modified(long_ago).unwrap());
    let other = Passing::new(&top.0);
    assert_eq!(names.map(|one| all.join(one).exists()), [false, true, true]);
    assert!(made.0.is_dir() && other.0.is_dir() && made.0 != other.0);
    let (one, two) = (made.0.clone(), other.0.clone());
    drop(made);
    assert!(std::panic::catch_unwind(move || { let _other = other; panic!("on purpose") }).is_err());
    assert!(!one.exists() && !two.exists());
}
