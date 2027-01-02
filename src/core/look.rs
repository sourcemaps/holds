//! The border between the core and the languages, as plain data: what a language part hands over about a project (`Look`), and nothing that the core would have to ask back about.
//! It stands in here and not in `crate::lang`, since the core doesn't know who fills it in.

use super::form::{Text, Unit};
use super::words::Needs;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static ASKS_ONCE: AtomicBool = AtomicBool::new(false);

/// This process gives its answers once and ends: `holds check`. Otherwise somebody may ask again after a change, as with `serve`, and whatever it keeps in memory saves time then.
pub fn asks_once() -> bool {
    ASKS_ONCE.load(Ordering::Relaxed)
}

pub fn ask_once() {
    ASKS_ONCE.store(true, Ordering::Relaxed);
}

/// Everything about a project at this moment.
#[derive(Default)]
pub struct Look {
    pub units: Vec<Arc<Unit>>,
    /// Names without a body in the units. A name that isn't in here either is open: nobody knows what it does.
    pub outside: Arc<FxHashMap<Text, Outside>>,
    /// What a list (`lists.rs`) says that functions of the library need, by their names in the units. **It counts beside all that's known otherwise, and never in its place:** if `outside` says something about one of
    /// them as well, or if it has a body here, both count. So nobody looks any less for that. A function that only the list knows needs its own entry in `outside`, and `Line::outside` makes it. A function of the
    /// project with such a name is still itself.
    pub listed: Arc<FxHashMap<Text, Needs>>,
    /// The library's own code, for the search for needs.
    pub own: Option<Arc<Own>>,
    /// Bodies that are only fetched if a proof needs them, for instance from the language's own library.
    pub bodies: Option<Arc<dyn Bodies>>,
    pub functions: Vec<Listed>,
    /// Lines about values that belong to no function, such as one that nobody uses. They always need a reason.
    pub loose: Vec<Loose>,
    pub sources: Vec<Arc<Source>>,
    pub troubles: Vec<Trouble>,
    /// The `troubles` aren't about this project: nothing of its language works here, because the compiler is missing, for instance. If somebody asks about several
    /// projects at once, this gets said once, for the first one of them.
    pub is_helpless: bool,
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
    /// Another thread may write something at any time, and the language says what may be seen of that (Java and .NET, also in a project that makes addresses out of numbers somewhere). `false`: only when others get a turn, because
    /// it's undefined otherwise (C and Rust).
    pub others_write_any_time: bool,
    /// Too many calls in each other end in an error that somebody may catch, as in Java. So whoever calls himself, maybe through others, may always crash there, whether that has an end or not. `false`: the program is
    /// over then. That any other call may find no room either, because whoever has called it has used it up, is a limit with a name (`WORDS.md`).
    pub deep_calls_crash: bool,
    /// Nothing that the project says can make anything undefined, in its own functions or in others': it's Java, or Rust without a single `unsafe`. Then
    /// what looks undefined in there only looks so, because not everything is known. In doubt: `false`.
    pub is_safe: bool,
}

/// Code of the language's own library for functions that have no body in a project. What `Look::outside` says about one of them is just as true, so the search for needs goes by whichever of the two says
/// more: see `needs.rs`. Proofs see nothing of this, they fetch what they need themselves.
#[derive(Default)]
pub struct Own {
    pub units: Vec<Arc<Unit>>,
    /// What's known about the names that only these mention.
    pub outside: FxHashMap<Text, Outside>,
    /// Functions with a body in the project's own pieces, of which the table says something as well (`assert_failed::<u32, u32>`). For the search for needs, the body counts next to that, as with those in `units`.
    pub told: FxHashSet<Text>,
    /// Small functions of the library that call nobody, and by whose answer their caller goes one way or another. For the search for needs, they go into their callers like those that do call somebody (`within.rs`), so that it's clear
    /// there which way that is (`sure.rs`).
    pub goes_in: FxHashSet<Text>,
}

pub trait Bodies: Send + Sync {
    /// A unit that defines this name.
    fn find(&self, name: &str) -> Option<Arc<Unit>>;

    /// A number that's another one whenever any of these units could be another one. Proofs are kept under it for the next call.
    /// `None`: nobody can say that, so nothing is kept that leans on them. That's also so once `find` couldn't read something that should be there: the next time, it may work.
    fn mark(&self) -> Option<u64> {
        None
    }

    /// The names for which `find` gives something else than for anybody else with this mark, such as those of functions that the project has itself, each with a number that says what. A proof only leans on those that it asks for.
    /// `None`: there's never anything like that in this language.
    fn besides(&self) -> Option<Vec<(Text, u64)>> {
        None
    }
}

/// A function that has no body here. **What nobody has said about it counts as the worst**, and it's open: `Outside::unasked()` calls all that it finds in what it's handed, now or
/// later, leaves it where others find it, writes anything over it, and lets others run. `Outside::quiet()` does none of that, and each language part only says it of functions of
/// which it's known. There's no `Default` on purpose: whoever writes one of these has to say which of the two he means.
#[derive(Clone, Hash, Debug)]
pub struct Outside {
    pub needs: Needs,
    /// It may need more than that, and this is why.
    pub open: Option<Text>,
    /// When does it call something?
    pub calls: Calls,
    /// Which functions does it call then, and what do they get?
    pub runs: Runs,
    /// What can it give, write into what it's handed, or hand to whomever it calls?
    pub has: Has,
    pub writes: Writes,
    pub keeps: Keeps,
    /// Nobody else gets to do anything that could be seen after it: it takes no lock, waits for nobody, asks nobody whether something has happened, and doesn't let a function of
    /// the project run that was given to somebody before. `What::Unknown` with `to: None` and `is_harmless` in front of a call says as well that others run.
    pub is_alone: bool,
    /// It goes by types, as all of Rust's own library does: whatever lies somewhere as a number is no address for it. So it doesn't look for anything behind such a number, and never calls one. `false`: nobody says
    /// so, as in C, where `uint64_t addr` in some struct may be one. (In Java and .NET, a number is never an address anyway.)
    pub by_types: bool,
    /// These inputs it only hands on to those whom it calls, as `runs` says, and it never looks at the bytes that they lead to, or keeps them: `unwrap_failed` prints its text, but the error only goes to the function that shows it.
    /// Without this word, an address that lies there counts as read, and then everybody has it. In doubt, an input isn't in here.
    pub hands_on: &'static [u8],
    /// It comes back twice, and the second time it's in another program that has all that this one had, at the same addresses: `fork`. What one of the two gives away, the other one may get to hear.
    pub is_twice: bool,
    pub does: Does,
    /// Only for proofs: what others have done until then can be seen after it, in this project. The search for needs goes by `is_alone`, which also counts a turn that no proof has to fear, such as
    /// that of another program.
    pub waits: bool,
    /// `does` is right even though `open` or `calls` says that code may run which nobody here knows: that code runs later, or it's only not clear
    /// what this one needs. Without this word, the core takes it for one that can change everything. Only proofs ask for it. In doubt: `false`.
    pub does_no_more: bool,
    /// Nobody has said what becomes of a function that it's handed: only a list knows it, and that one says nothing about it. So whoever hands it one is open, or something that has one by its type.
    pub code_is_open: bool,
}

/// Why a function is open of which nobody has said yet what it does.
pub const UNASKED: &str = "nobody has said yet what this does";

/// The worse one comes first.
#[derive(Clone, Copy, Hash, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Calls {
    /// Before it comes back, or at any time after that: `atexit`, or a new thread.
    #[default]
    Always,
    /// Only until it comes back: `qsort`.
    Now,
    Nobody,
}

#[derive(Clone, Copy, Hash, Debug, Default, PartialEq, Eq)]
pub enum Runs {
    /// Whatever it finds in what it's handed, with everything that it has.
    #[default]
    All,
    /// Only these inputs themselves, and nothing that lies in what the others lead to. Whoever gets called gets these, and nobody knows what's in the rest of his inputs.
    Inputs(&'static [u8], &'static [Gets]),
    /// The same for the function whose address lies behind this input, so many bytes further.
    Behind(u8, u16, &'static [Gets]),
    /// Each item of a list runs the function that stands in it, with what stands beside that: the arguments of `panic!("{} {}", a, b)`, each with the function that shows it.
    Each(Each),
    /// All of these.
    Some(&'static [Runs]),
}

impl Runs {
    /// Does it say of each input what those get that are called?
    pub fn says_all(&self) -> bool {
        let is_known = |gets: &[Gets]| !gets.is_empty() && !gets.contains(&Gets::Anything);
        match self {
            Runs::All => false,
            Runs::Inputs(_, gets) | Runs::Behind(_, _, gets) => is_known(gets),
            Runs::Each(one) => is_known(one.gets),
            Runs::Some(all) => all.iter().all(Runs::says_all),
        }
    }
}

#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub struct Each {
    /// This input has the address of the first item. With a number: that address lies behind the input, so many bytes further.
    pub list: (u8, Option<u16>),
    /// So large is each item, and there in it stands the address of the function.
    pub size: u16,
    pub who: u16,
    pub gets: &'static [Gets],
}

#[derive(Clone, Copy, Hash, Debug, PartialEq, Eq)]
pub enum Gets {
    /// What stands in this input.
    Input(u8),
    /// The address of something in the list at the first one. The second one says how big each of them is.
    Item(u8, u8),
    /// All that somebody finds who has this input.
    Behind(u8),
    /// What lies behind this input, so many bytes further.
    At(u8, u16),
    /// What stands in the same item, so many bytes behind its beginning. Only with `Runs::Each`.
    InItem(u16),
    /// The address of this global, which the part for the language has added to say what the library has of its own: the room for a text, with the functions that write into it.
    Own(&'static str),
    /// A number that he has chosen himself.
    Number,
    /// Anything that he can get at, or something of his own that nobody here knows. So it is with all inputs that aren't in the list.
    #[allow(dead_code)]
    Anything,
}

#[derive(Clone, Copy, Hash, Debug, Default, PartialEq, Eq)]
pub enum Has {
    /// Whatever somebody has handed it before, or put where it looks: `strtok(0, ":")`.
    #[default]
    Anything,
    /// What its inputs lead to, and things of its own, which nobody outside of it can have changed. Among them are functions of its own, and those do what it does itself.
    Functions,
    /// The same without the functions: if anybody calls something that comes from there, nobody knows what that is.
    Inputs,
    /// It only gives something new, with a copy of what its inputs lead to: `strdup`.
    New,
    /// It only gives something new with nothing in it: `calloc`.
    Empty,
}

/// Where does it leave what it's handed? The worst one comes first.
#[derive(Clone, Copy, Hash, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Keeps {
    /// Where others find it: `putenv`.
    #[default]
    Everything,
    /// The bytes that its inputs lead to go out, and the numbers among its inputs: `write`, `printf`. If there's an address in there, others have it from then on.
    Bytes,
    /// The same one step further: `writev` gets a list of addresses, and what those lead to goes out, but not the list itself.
    BytesBehind,
    /// Nowhere but in what its inputs lead to, and in what it gives.
    Nothing,
}

/// What does it leave behind in what its inputs lead to? The worst one comes first.
#[derive(Clone, Copy, Hash, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Writes {
    /// Whatever it has, or any bytes from outside, wherever it gets to. It may also take a number for an address.
    #[default]
    Anything,
    /// Whatever it has, wherever it gets to. But it never puts plain numbers where an address belongs, as `strcpy` can, and takes no number for an address.
    Typed,
    /// Anything at all from outside, but only at the address in its first input and behind that. Or numbers from outside there, as many bytes as the second input says.
    There,
    Numbers,
    /// New room for a list that begins behind its first input, and nothing else: where the list says where its items are, it puts the address of that, and plain numbers next to it.
    List(List),
    /// Nothing that matters: only the inside of something that nobody else looks into, such as a lock. Or other calls next to it say what it writes.
    Nothing,
}

impl Writes {
    /// The same for whoever calls somebody who does that. Where that one's first input leads to, nobody knows then.
    pub fn of_another(self) -> Writes {
        match self {
            Writes::There | Writes::Numbers => Writes::Anything,
            Writes::List(_) => Writes::Typed,
            Writes::Anything | Writes::Typed | Writes::Nothing => self,
        }
    }
}

/// So many bytes from its beginning on, a list has the address of its items, and there it has how many there are, and for how many there's room.
#[derive(Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct List {
    pub address_at: u8,
    pub numbers_at: &'static [u8],
    pub items: Items,
}

/// What lies in the new room at first.
#[derive(Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Items {
    /// A copy of what this list had before.
    Same,
    /// A copy of those in the list that this input leads to.
    Of(u8),
    /// A copy of what this input leads to.
    Behind(u8),
    /// Nothing, or only numbers.
    Nothing,
}

impl Outside {
    /// It calls nobody, only works with what it's handed, forgets it again, and nobody else runs meanwhile.
    pub const fn quiet() -> Outside {
        Outside::with(Has::Inputs)
    }

    /// The same for a library in which things have functions of their own, such as an object in Java, or a `dyn` in Rust.
    pub const fn quiet_with_functions() -> Outside {
        Outside::with(Has::Functions)
    }

    const fn with(has: Has) -> Outside {
        Outside { needs: Needs::NOTHING, open: None, calls: Calls::Nobody, runs: Runs::All, has, writes: Writes::Typed, keeps: Keeps::Nothing, is_alone: true, by_types: false, hands_on: &[], is_twice: false, does: Does::Anything, waits: false, does_no_more: false, code_is_open: false }
    }

    /// It's known that nobody can say what it needs, and this is why. So it's the worst in everything else, too. (Proofs don't have to hear about `waits`: whoever is open lets others
    /// run anyway, unless somebody says next to it that it does no more than what stands there.)
    pub fn open(why: impl Into<Text>) -> Outside {
        Outside { open: Some(why.into()), calls: Calls::Always, has: Has::Anything, writes: Writes::Anything, keeps: Keeps::Everything, is_alone: false, ..Outside::quiet() }
    }

    /// Nobody has looked at it yet. For the core, that's the same as if it had no entry at all (`Program::new`). So nobody may say next to it what it `does`: whoever knows that has answered.
    pub fn unasked() -> Outside {
        Outside::open(UNASKED)
    }

    pub fn is_unasked(&self) -> bool {
        self.open.as_deref() == Some(UNASKED)
    }

    /// Does nobody else get a turn in there? Whoever waits lets others run, whatever else is said about him.
    pub fn runs_alone(&self) -> bool {
        self.is_alone && !self.needs.has(Needs::WAITS)
    }

    /// May code run in there that nobody here knows? Then nobody knows what's changed afterwards either.
    pub fn may_run_others(&self) -> bool {
        !self.does_no_more && (self.open.is_some() || self.calls_handed())
    }

    pub fn calls_handed(&self) -> bool {
        self.calls != Calls::Nobody
    }

    /// It also does all that this one does. What it gives stays as it is, unless the other one has something that somebody else has put there: then this one has it as well. And what it
    /// does with values stays.
    pub fn adds(&mut self, other: &Outside) {
        self.needs |= other.needs;
        if self.open.is_none() {
            self.open = other.open.clone();
        }
        self.calls = self.calls.min(other.calls);
        if self.runs != other.runs && other.calls_handed() {
            self.runs = Runs::All;
        }
        self.writes = self.writes.min(other.writes.of_another());
        self.keeps = self.keeps.min(other.keeps);
        self.is_alone &= other.runs_alone();
        self.by_types &= other.by_types;
        self.code_is_open |= other.code_is_open;
        if self.hands_on != other.hands_on {
            self.hands_on = &[];
        }
        if other.has == Has::Anything {
            self.has = Has::Anything;
        }
    }

    /// For the libraries of Java and .NET. Whoever changes something of the whole program keeps what it's handed for that, and whoever works with threads or the program may call it at
    /// any time, whether anybody has said that it calls something or not. All others only call it as long as somebody hands them what it lies in.
    pub fn for_the_program(self) -> Outside {
        let is_later = self.needs.has(Needs::PROCESS) || self.needs.has(Needs::THREADS);
        Outside { keeps: if self.needs.has(Needs::PROCESS) { Keeps::Everything } else { self.keeps }, calls: if is_later { Calls::Always } else { self.calls }, ..self }
    }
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
    /// Does nothing at all, as far as a proof is concerned.
    Nothing,
    /// Nobody may ever call it: the language doesn't say what happens then. So whoever does breaks every line that people rely on.
    Undefined,
}

/// A function as people see it in the source.
#[derive(Clone, Hash, Debug, Default)]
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

/// The core knows no language: nothing in here may ask `crate::lang` or `crate::llvm` for anything. Only tests may, so files that only tests compile don't count,
/// and neither does the toy language, which isn't there without them.
#[test]
fn the_core_knows_no_language() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core");
    let all = std::fs::read_to_string(top.join("mod.rs")).unwrap();
    let only_tests: Vec<&str> = all.split("#[cfg(test)]\n").skip(1).filter_map(|one| one.lines().next()?.trim_start_matches("pub ").strip_prefix("mod ")?.strip_suffix(';')).collect();
    let (mut todo, mut wrong, mut seen) = (vec![top.clone()], vec![], 0);
    while let Some(folder) = todo.pop() {
        for one in std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().path()) {
            if one.is_dir() {
                todo.push(one);
            } else if one.extension().is_some_and(|one| one == "rs") && !only_tests.iter().any(|name| one == top.join(format!("{name}.rs"))) {
                seen += 1;
                let text = std::fs::read_to_string(&one).unwrap();
                let asks = |line: &&str| {
                    let code = line.split("//").next().unwrap().replace(concat!("crate::", "lang::toy::"), "");
                    [concat!("crate::", "lang"), concat!("crate::", "llvm"), concat!("crate::", "{"), concat!("super::", "super::", "lang"), concat!("super::", "super::", "llvm")].iter().any(|one| code.contains(one))
                };
                wrong.extend(text.lines().filter(asks).map(|line| format!("{}: {line}", one.display())));
            }
        }
    }
    assert!(only_tests.contains(&"changes") && seen > only_tests.len() && wrong.is_empty(), "only for tests: {only_tests:?}. Wrong: {}", wrong.join("\n"));
}
