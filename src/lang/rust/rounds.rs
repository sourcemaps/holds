//! Compiles the crates of the project. What a line means can depend on what the compiler says, and that changes what it gets asked. So it goes round until
//! nothing changes any more. Most projects need one round.

use super::calls::{self, Hidden};
use super::super::{Loose, On, Trouble};
use super::build::{self, Copy, How, Made, Said};
use super::copy::{self, Texts, What};
use super::plan::{Call, Kept, Plan};
use super::read::{self, Function, IsSet, Line, Part, Read, bare};
use super::units::{self, About, Head, Heads, Known, Named, Places};
use crate::core::check::{Clock, on_all_threads};
use crate::core::form::{self, Shown, Text, Type, Unit};
use crate::core::lines::{Pattern, ranges};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};

/// What a line is checked with.
#[derive(Clone, PartialEq, Debug)]
pub enum By {
    /// It has only whole numbers, and the type is one, too.
    Ranges(Vec<(i128, i128)>),
    /// A function in the copy, with this number.
    Check(usize),
    Nothing(Text),
    /// Somebody has been told already that it's wrong.
    Refused,
}

/// A line of a function, from its text or from a type.
#[derive(Clone, PartialEq, Debug)]
pub struct Asked {
    pub file: usize,
    pub function: usize,
    pub line: Line,
    pub by: By,
}

/// Where the compiler has put what a line is about.
pub enum Where {
    Here(usize),
    /// The build leaves it out.
    Gone,
    Unsure,
}

impl Asked {
    fn key(&self) -> (usize, usize, u32, String) {
        (self.file, self.function, self.line.line, self.line.what.clone())
    }
}

/// One place where a type alias is used: the file, the token, and which alias it is.
type Use = (Text, usize, (Text, usize));

pub struct Crate<'a> {
    pub call: &'a Call,
    pub files: Vec<PathBuf>,
    pub reads: Vec<Arc<Read>>,
    /// What's set for `cfg(..)` in here.
    pub is_set: Box<dyn Fn(&str) -> bool + Send + Sync + 'a>,
    /// The names of functions with lines that the compiler has found: the file, the name, and the line.
    pub words: Vec<(PathBuf, String, u32)>,
    /// What a generic function that a macro has written may call.
    pub of_generic: FxHashSet<(PathBuf, String, u32)>,
    /// Where the compiler has seen one of them, whatever has written the call: the file, and the byte in its copy.
    heard: Vec<(PathBuf, usize)>,
    /// Macros that nobody uses, or parts of them: the file, and the tokens.
    pub unused: Vec<(PathBuf, Part)>,
    /// Nothing until the compiler has said it. The text says the same nearly always.
    uses: Option<Vec<Use>>,
    pub asked: Vec<Asked>,
    /// What the compiler says about these lines. Nothing: somebody has been told.
    refused: FxHashMap<(usize, usize, u32, String), Option<Text>>,
    /// These need a function, because their type is no plain number.
    forced: FxHashSet<(usize, usize, u32, String)>,
    /// Constants for which a function of their own doesn't compile: the file, and the place in there.
    no_values: FxHashSet<(usize, usize)>,
    /// What can't have a mark of ours in front: the file, and the byte in there. A macro may take nothing but what it knows.
    no_marks: FxHashSet<(usize, usize)>,
    /// Nothing can be put into these, because something names their whole path.
    fixed: FxHashSet<PathBuf>,
    /// Our texts don't compile, and nobody knows why.
    is_plain: bool,
    texts: Texts,
    /// Where they are, if the compiler has seen them.
    copy: Option<Copy>,
    pub made: Result<Made, Vec<Said>>,
    pub units: Vec<Arc<Unit>>,
    /// One for each of `units`.
    pub heads: Vec<Arc<Heads>>,
    pub places: Places,
    /// Somebody had to ask the compiler which uses of macros have written its functions.
    has_asked: bool,
    pub troubles: Vec<Trouble>,
}

pub struct Rounds<'a> {
    pub plan: &'a Plan,
    pub kept: &'a Kept<'a>,
    pub changed: &'a [PathBuf],
    pub known: &'a Known,
    /// The files of this look, and those of the last one that nobody has asked for yet. What's left of these at the end is gone.
    reads: &'a mut FxHashMap<PathBuf, Arc<Read>>,
    before: FxHashMap<PathBuf, Arc<Read>>,
    /// The functions with lines about their inputs.
    pub limited: FxHashSet<String>,
    /// `use shelf::days as other;`: what else they are called, and all that are called so.
    pub renamed: FxHashMap<String, Vec<String>>,
    /// Those of them that may be called without their name.
    hidden: Hidden,
    /// Every file of the project, and what it's called, also where it's a copy.
    names: FxHashMap<PathBuf, Text>,
    /// Those that can't get a mark. The compiler says nothing about them.
    pub unmarked: FxHashSet<String>,
    /// What our functions begin with.
    pub letters: String,
    /// The lines on types that are about some function: the file, and the line.
    pub on_functions: FxHashSet<(Text, u32)>,
    /// Where else somebody uses such a type.
    pub elsewhere: Vec<Loose>,
}

/// The pieces of a debug build, the heads of their functions, and whether somebody else has this piece already.
pub type Debug = (Vec<Arc<Unit>>, Vec<Arc<Heads>>, Vec<bool>);

/// All crates of the project, the pieces of all others, and those of a debug build.
pub struct Compiled<'a> {
    pub crates: Vec<Crate<'a>>,
    pub others: Vec<Arc<Unit>>,
    pub debug: Debug,
    /// Files that belong to one of the crates and aren't built, and why.
    pub left_out: Vec<(Arc<Read>, Text)>,
}

struct Built {
    made: Result<Made, Vec<Said>>,
    /// Without our texts, because those were wrong in a way that nobody understands.
    is_plain: bool,
}

pub const NO_KIND: &str = "is generic, and only the kinds that this project uses are known";
pub const OF_TRAIT: &str = "belongs to a trait, and every type can have its own";

/// The error says that the pattern is wrong. Otherwise, it may be about how we ask.
const ABOUT_PATTERNS: [&str; 14] = ["E0023", "E0026", "E0027", "E0029", "E0030", "E0164", "E0308", "E0425", "E0433", "E0531", "E0532", "E0533", "E0599", "E0609"];

impl<'a> Crate<'a> {
    fn function(&self, asked: &Asked) -> &Function {
        &self.reads[asked.file].functions[asked.function]
    }

    /// Which input of the compiled ones is it about? `bodies`: all that the compiler has made from this function.
    pub fn input_of(&self, asked: &Asked, bodies: &[(&form::Function, Option<&Head>)]) -> Where {
        let (read, of) = (&self.reads[asked.file], self.function(asked));
        let On::Input(mut at) = asked.line.on else { return Where::Unsure };
        if read.has_all_inputs(of) || of.inputs.len() <= at {
            return Where::Here(at);
        }
        let is_kept: Vec<Option<bool>> = of.inputs.iter().map(|one| read.is_kept(one, &*self.is_set)).collect();
        if asked.line.line < read.line_of(&of.inputs[0]) && is_kept[at] == Some(false) {
            // Above the function, it's about the one with that name that's there
            at = (0..is_kept.len()).find(|other| is_kept[*other] != Some(false) && of.inputs[*other].name == of.inputs[at].name).unwrap_or(at);
        }
        let counts = |bodies: usize| is_kept.iter().filter(|one| **one == Some(true)).count() == bodies && !is_kept.contains(&None);
        let rank = is_kept[..at].iter().filter(|one| **one == Some(true)).count();
        let all_fit = bodies.iter().all(|one| one.0.inputs.as_ref().is_ok_and(|all| counts(all.len())));
        if !of.is_input && !is_kept.contains(&None) {
            let fits = |all: &[form::Input]| of.inputs[at].name.is_empty() || all.get(rank).is_some_and(|one| bare(&one.name) == of.inputs[at].name);
            return match is_kept[at] {
                Some(false) if all_fit => Where::Gone,
                Some(true) if all_fit && bodies.iter().all(|one| one.0.inputs.as_ref().is_ok_and(|all| fits(all))) => Where::Here(rank),
                _ => Where::Unsure,
            };
        }
        // If all of them have the same names in the same places, it's still the same head
        let is_same = |one: &(&form::Function, Option<&Head>)| {
            let name = |at: usize| one.1?.inputs.iter().find(|one| one.at == at).map(|one| &*one.name);
            one.0.inputs.as_ref().is_ok_and(|all| all.len() == of.inputs.len()) && of.inputs.iter().enumerate().all(|(at, input)| name(at).unwrap_or("") == input.name)
        };
        if !bodies.is_empty() && !of.inputs[at].name.is_empty() && bodies.iter().all(is_same) {
            return Where::Here(at);
        }
        // A macro can write them in any order, and others between them, and some may be gone. But the name stays the same
        let (name, line) = (&of.inputs[at].name, read.line_of(&of.inputs[at]));
        let macros: FxHashSet<&str> = self.reads.iter().flat_map(|one| &one.macros).map(|one| &*one.name).collect();
        let is_plain = read.is_plain_line(of, line, &macros);
        let is_from_here = |one: &Named| {
            let in_macro = || self.reads.iter().any(|read| one.file.as_ref() == Some(&read.file) && read.macros.iter().any(|item| (item.first..=item.last).contains(&one.line)));
            if one.file.as_ref() == Some(&read.file) && one.line == line { is_plain } else { in_macro() && !read::may_write(name, read, of, &self.reads) }
        };
        let spots: FxHashSet<Option<usize>> = bodies.iter().map(|one| {
            let all: Vec<_> = one.1?.inputs.iter().filter(|one| *one.name == **name).collect();
            if let [one] = all[..] && is_from_here(one) { Some(one.at) } else { None }
        }).collect();
        let is_alone = of.inputs.iter().filter(|one| one.name == *name).count() == 1;
        match spots.into_iter().collect::<Vec<_>>()[..] {
            _ if name.is_empty() || !is_alone => Where::Unsure,
            [] => Where::Here(at),
            [Some(found)] if !matches!(asked.by, By::Check(_)) || found == rank && all_fit => Where::Here(found),
            [None] if is_kept[at] == Some(false) => Where::Gone,
            _ => Where::Unsure,
        }
    }

    pub fn is_built(&self) -> bool {
        self.made.is_ok()
    }

    /// A debug build may do something else than a release.
    fn has_debug(&self) -> bool {
        // `include!` takes any file, also one with only a piece of a function
        let has_pieces = || self.reads.iter().any(|one| one.text.contains("include!"));
        let mut pieces = self.made.iter().flat_map(|one| &one.sources).filter(|one| !self.files.contains(one));
        self.reads.iter().any(|one| one.has_debug(&|what| what == "debug_assertions" || (self.is_set)(what))) || has_pieces() && pieces.any(|one| build::says_debug(one))
    }

    /// What of ours the compiler talks about.
    fn spot(&self, said: &Said) -> Option<(usize, &What)> {
        let file = self.files.iter().position(|one| *one == said.file && self.copy.is_some())?;
        Some((file, self.texts.at(file, said.from).err()?))
    }

    /// What of ours is to blame for an error: the text that it stands in, or the constant whose value now stands in a function of ours, where the kinds around it
    /// have no meaning.
    fn blamed(&self, said: &Said) -> Option<(usize, &What)> {
        self.spot(said).or_else(|| {
            let file = self.files.iter().position(|one| *one == said.file && self.copy.is_some())?;
            Some((file, self.texts.value_around(file, self.texts.at(file, said.from).ok()?)?))
        })
    }

    /// Which file does the compiler mean by this name?
    pub fn file_of(&self, name: &str) -> Option<usize> {
        let path = self.real(name);
        self.files.iter().position(|one| *one == path)
    }

    /// The file on the disk that has this name for the compiler.
    pub fn real(&self, name: &str) -> PathBuf {
        let path = build::direct(&self.copy.as_ref().map_or(self.call.folder.clone(), |one| one.inside(&self.call.folder)).join(name));
        self.copy.as_ref().map_or(path.clone(), |one| one.real(&path))
    }

    /// The place in the real file that the compiler talks about: the file and the token.
    fn token(&self, said: &Said) -> Option<(usize, usize)> {
        let file = self.files.iter().position(|one| *one == said.file)?;
        let byte = if self.copy.is_some() { self.texts.at(file, said.from).ok()? } else { said.from };
        Some((file, self.reads[file].at_byte(byte)))
    }

    /// Where the compiler has seen calls of functions with limits: the files, and the tokens where their paths begin. What a macro of another crate has
    /// written stands in the copy of that one.
    pub fn heard<'c>(&'c self, all: &'c [Crate<'_>]) -> impl Iterator<Item = (&'c PathBuf, usize)> {
        self.heard.iter().flat_map(move |(file, from)| {
            let said = Said { file: file.clone(), from: *from, ..Said::default() };
            let is_whose = move |one: &&Crate<'_>| if self.files.contains(file) { std::ptr::eq(*one, self) } else { self.call.uses.contains(&one.call.stem) };
            all.iter().filter(is_whose).filter_map(move |one| Some((file, one.token(&said)?.1)))
        })
    }

    /// The same for a place such as `src/lib.rs:4:17: 4:22`.
    pub fn token_at(&self, place: &str) -> Option<(usize, usize)> {
        let mut parts = place.split(':');
        let file = self.file_of(parts.next()?)?;
        let (line, column): (usize, usize) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let text = self.texts.text(&self.files[file]).filter(|_| self.copy.is_some()).unwrap_or(&self.reads[file].text);
        let begin = if line > 1 { text.match_indices('\n').nth(line - 2)?.0 + 1 } else { 0 };
        let from = begin + text[begin..].chars().take(column - 1).map(char::len_utf8).sum::<usize>();
        self.token(&Said { file: self.files[file].clone(), from, ..Said::default() })
    }

    fn uses(&self) -> Vec<Use> {
        self.uses.clone().unwrap_or_else(|| self.uses_by_name(|_| true))
    }

    /// Every use of an alias in the same file, for the aliases of these files.
    fn uses_by_name(&self, counts: impl Fn(&PathBuf) -> bool) -> Vec<Use> {
        let reads = std::iter::zip(&self.files, &self.reads).filter(|one| counts(one.0)).map(|one| one.1);
        reads.flat_map(|read| read.uses_of_aliases().into_iter().map(|(place, number)| (read.file.clone(), place, (read.file.clone(), number)))).collect()
    }

    /// What can check this line?
    fn by(&self, asked: &Asked, number: usize) -> By {
        let (one, line, key) = (self.function(asked), &asked.line, asked.key());
        if let Some(why) = self.refused.get(&key) {
            return why.clone().map_or(By::Refused, By::Nothing);
        }
        let pattern = match &line.pattern {
            Ok(pattern) => pattern,
            Err(why) => return By::Nothing(why.clone()),
        };
        let is_plain = line.on == On::Answer || line.value.chars().all(|one| one.is_alphanumeric() || one == '_');
        // Nobody knows what an `async` function gives before somebody has waited for it
        let is_later = line.on == On::Answer && one.is_async;
        if !self.forced.contains(&key) && is_plain && !is_later && let Some(all) = ranges(pattern) {
            return By::Ranges(all);
        }
        let no = |why: &str| By::Nothing(why.into());
        match line.on {
            _ if one.is_generic => no(NO_KIND),
            _ if one.in_trait => no(OF_TRAIT),
            _ if one.is_nested && copy::has_lone_name(pattern) => no("has a name in it, and inside of another function that could be a new variable"),
            _ if self.is_plain || self.fixed.contains(&self.files[asked.file]) => no("can't be asked, because this file can't be compiled with something else in it"),
            _ => By::Check(number),
        }
    }
}

impl<'a> Rounds<'a> {
    pub fn new(plan: &'a Plan, kept: &'a Kept<'a>, changed: &'a [PathBuf], known: &'a Known, reads: &'a mut FxHashMap<PathBuf, Arc<Read>>) -> Self {
        Rounds { plan, kept, changed, known, before: std::mem::take(reads), reads, limited: FxHashSet::default(), renamed: FxHashMap::default(), hidden: Hidden::default(), names: FxHashMap::default(), unmarked: FxHashSet::default(), letters: String::new(), on_functions: FxHashSet::default(), elsewhere: vec![] }
    }

    /// The names of all functions with lines, and of whatever names one of these.
    pub fn names_with_lines(&self, crates: &[Crate<'_>]) -> FxHashSet<String> {
        let mut found: FxHashSet<String> = self.limited.iter().chain(self.renamed.keys()).cloned().collect();
        let reads = || crates.iter().flat_map(|one| &one.reads);
        found.extend(reads().flat_map(|one| &one.aliases).filter(|one| one.pattern.is_some()).map(|one| one.name.clone()));
        loop {
            let of = |read: &'_ Arc<Read>| read.macros.iter().chain(&read.values).filter(|one| !found.contains(&one.name) && read.has_one_of(one.part, &found)).map(|one| one.name.clone()).collect::<Vec<_>>();
            let new: Vec<String> = reads().flat_map(of).collect();
            if new.is_empty() {
                return found;
            }
            found.extend(new);
        }
    }

    pub fn name(&self, path: &Path) -> Text {
        path.strip_prefix(&self.plan.base).unwrap_or(path).display().to_string().into()
    }

    pub fn read(&mut self, path: &Path) -> Arc<Read> {
        let (text, why) = build::text_or_why(path);
        let old = self.reads.get(path).cloned().or_else(|| self.before.remove(path)).filter(|one| one.text == text && one.unread == why);
        let new = old.unwrap_or_else(|| {
            let mut new = read::read(&self.name(path), &text);
            new.unread = why.or(new.unread);
            Arc::new(new)
        });
        self.reads.insert(path.into(), new.clone());
        new
    }

    pub fn run(&mut self) -> Compiled<'a> {
        let (plan, kept, changed) = (self.plan, self.kept, self.changed);
        let mut all: Vec<Crate<'a>> = vec![];
        for call in plan.calls.iter().filter(|one| one.is_ours) {
            // Asking the compiler takes some milliseconds, and nearly nobody asks for more than this one
            let (is_test, all_set) = (call.args.iter().any(|one| one == "--test"), OnceLock::new());
            let is_set = move |what: &str| if what == "test" { is_test } else { all_set.get_or_init(|| How { plan, call, kept, is_debug: false, copy: None, with_mir: false, changed }.set()).contains(what) };
            let mut one = Crate {
                call, is_set: Box::new(is_set), files: vec![], reads: vec![], words: vec![], heard: vec![], of_generic: FxHashSet::default(), unused: vec![], uses: None, asked: vec![], refused: FxHashMap::default(), forced: FxHashSet::default(),
                no_values: FxHashSet::default(), no_marks: FxHashSet::default(), fixed: FxHashSet::default(), is_plain: false, texts: Texts::default(), copy: None, made: Err(vec![]), units: vec![], heads: vec![], places: Places::default(), has_asked: false, troubles: vec![],
            };
            let known = build::files_of(self.kept, call);
            let files = if known.is_empty() { self.modules(&call.source, &*one.is_set) } else { known };
            self.set_files(&mut one, files);
            all.push(one);
        }
        // Nearly always, these are the right ones. Then nobody has to wait for them
        let early = self.in_debug(&all);
        let is_ready = |one: &Call| !one.is_ours && build::same_in_debug(kept, one).is_some();
        let is_early = plan.calls.iter().filter(|one| is_same_in_debug(one, &early)).all(is_ready);
        let mut others = vec![];
        let made = std::thread::scope(|scope| {
            let debug = is_early.then(|| scope.spawn(|| compile_debug(plan, kept, changed, &early)));
            let mut clock = Clock::new();
            for _ in 0..12 {
                if !self.what_to_ask(&mut all) {
                    break;
                }
                others = self.compile(&mut all);
                clock.say("    a round: compiled, and the pieces of others read");
                for one in &mut all {
                    self.learn(one);
                }
                clock.say("    a round: our own pieces read");
            }
            let made = debug.and_then(|one| one.join().ok());
            clock.say("    waited for the debug build");
            made
        });
        let counts = self.in_debug(&all);
        let made = made.filter(|all| counts == early && !all.values().any(|one| one.made.is_err())).unwrap_or_else(|| compile_debug(plan, kept, changed, &counts));
        for one in all.iter_mut().filter(|one| one.is_built()) {
            // The same mistakes twice help nobody
            for said in made.get(&*one.call.stem).and_then(|one| one.made.as_ref().err()).into_iter().flatten() {
                let what = if said.code == build::NOT_ITS_OWN { "nobody can say what a debug build does" } else { "a debug build doesn't compile" };
                one.troubles.push(Trouble { file: self.name(&said.file), line: said.line, what: format!("{what}: {}", said.what), is_note: false });
            }
        }
        let twice = units::called_twice(all.iter().map(|one| &one.units[..]).chain([&others[..]]));
        let mut clock = Clock::new();
        let debug = self.debug_units(&all, &made, &twice);
        clock.say("    the pieces of the debug build read");
        all.iter_mut().for_each(|one| units::call_apart(&mut one.units, &twice, one.call));
        let left_out = self.left_out(&all);
        Compiled { crates: all, others, debug, left_out }
    }

    /// The files of a crate that nobody has compiled yet. Afterwards, the compiler says which ones there are. It's faster if this was right.
    fn modules(&mut self, source: &Path, is_set: IsSet<'_>) -> Vec<PathBuf> {
        let mut all = vec![source.to_path_buf()];
        let mut at = 0;
        while let Some(file) = all.get(at).cloned() {
            at += 1;
            let below = self.below(&file, at == 1, is_set).into_iter().filter(|one| one.1.is_none()).map(|one| one.0);
            all.extend(below.filter(|one| !all.contains(one)).collect::<Vec<_>>());
        }
        all
    }

    /// How many modules each file is.
    fn times(&mut self, source: &Path, is_set: IsSet<'_>) -> FxHashMap<PathBuf, usize> {
        let (mut all, mut todo): (FxHashMap<PathBuf, usize>, _) = (FxHashMap::default(), vec![source.to_path_buf()]);
        for _ in 0..100_000 {
            let Some(file) = todo.pop() else { break };
            todo.extend(self.below(&file, file == source, is_set).into_iter().filter(|one| one.1.is_none()).map(|one| one.0));
            *all.entry(file).or_default() += 1;
        }
        all
    }

    /// The files of all `mod shelf;` in this one, and why the build leaves them out.
    fn below(&mut self, file: &Path, is_first: bool, is_set: IsSet<'_>) -> Vec<(PathBuf, Option<Text>)> {
        let folder = if is_first || file.file_name().is_some_and(|one| one == "mod.rs") { file.with_file_name("") } else { file.with_extension("") };
        let read = self.read(file);
        let place = |(name, path, at): &(String, Option<String>, usize)| {
            let usual = [folder.join(format!("{name}.rs")), folder.join(name).join("mod.rs")];
            let named = path.iter().map(|one| build::direct(&file.with_file_name(one)));
            Some((named.chain(usual).find(|one| one.is_file())?, read.why_left_out(*at, is_set)))
        };
        read.modules.iter().filter_map(place).collect()
    }

    /// Files that no crate has in it, and why: `#[cfg(test)] mod tests;`
    fn left_out(&mut self, crates: &[Crate<'a>]) -> Vec<(Arc<Read>, Text)> {
        let mut seen: FxHashSet<PathBuf> = crates.iter().flat_map(|one| one.files.iter().cloned()).collect();
        let mut todo: Vec<(&Crate<'a>, PathBuf, Option<Text>)> = crates.iter().flat_map(|one| one.files.iter().map(move |file| (one, file.clone(), None))).collect();
        let mut found = vec![];
        while let Some((one, file, why)) = todo.pop() {
            for (below, own) in self.below(&file, file == one.call.source, &*one.is_set) {
                if let Some(why) = why.clone().or(own).filter(|_| seen.insert(below.clone())) {
                    found.push((self.read(&below), why.clone()));
                    todo.push((one, below, Some(why)));
                }
            }
        }
        found.sort_by(|a, b| a.0.file.cmp(&b.0.file));
        found
    }

    fn set_files(&mut self, one: &mut Crate<'a>, mut files: Vec<PathBuf>) -> bool {
        files.retain(|one| one.is_file());
        files.sort();
        files.dedup();
        let is_new = files != one.files;
        one.reads = files.iter().map(|one| self.read(one)).collect();
        one.files = files;
        is_new
    }

    /// Finds out which lines there are, and which names have to be asked about. `false`: all of that has been asked already.
    fn what_to_ask(&mut self, all: &mut [Crate<'a>]) -> bool {
        let reads: Vec<Arc<Read>> = all.iter().flat_map(|one| one.reads.iter().cloned()).collect();
        let aliases = Aliases::new(&reads, all.iter().flat_map(|one| one.uses()).collect());
        self.letters = copy::first_letters(&reads.iter().map(|one| &**one).collect::<Vec<_>>());
        self.limited.clear();
        self.on_functions.clear();
        self.elsewhere = aliases.elsewhere();
        let (mut number, mut is_new) = (0, all.iter().any(|one| one.made.as_ref().is_err_and(|one| one.is_empty())));
        for one in all.iter_mut() {
            let mut asked: Vec<Asked> = vec![];
            for (file, read) in one.reads.iter().enumerate() {
                for (function, of) in read.functions.iter().enumerate().filter(|one| one.1.has_body) {
                    let of_types = aliases.lines(read, of);
                    self.on_functions.extend(of_types.iter().map(|one| one.0.clone()));
                    let lines = of.lines.iter().cloned().chain(of_types.into_iter().map(|one| one.1));
                    asked.extend(lines.map(|line| Asked { file, function, line, by: By::Refused }));
                }
            }
            for asked in &mut asked {
                number += 1;
                asked.by = one.by(asked, number);
                if matches!(asked.line.on, On::Input(_)) {
                    self.limited.insert(bare(&one.function(asked).short).into());
                }
            }
            is_new |= asked != one.asked;
            one.asked = asked;
        }
        self.renamed = read::other_names(&reads, &self.limited);
        self.hidden = calls::hidden(all);
        self.unmarked.clear();
        let has_alias_lines = reads.iter().flat_map(|one| &one.aliases).any(|one| one.pattern.is_some());
        for one in all.iter_mut() {
            let texts = if one.is_plain { Texts::default() } else { self.texts(one, has_alias_lines) };
            is_new |= texts != one.texts;
            one.texts = texts;
            let unmarked = one.asked.iter().filter(|asked| one.is_plain || one.fixed.contains(&one.files[asked.file]) || one.no_marks.contains(&(asked.file, one.function(asked).begin)));
            self.unmarked.extend(unmarked.map(|asked| bare(&one.function(asked).short).to_string()));
        }
        is_new
    }

    /// What goes into the copy.
    fn texts(&self, one: &Crate<'a>, has_alias_lines: bool) -> Texts {
        let mut more = vec![];
        for (at, asked) in one.asked.iter().enumerate() {
            if let (By::Check(number), Ok(pattern)) = (&asked.by, &asked.line.pattern) {
                let (read, of) = (&one.reads[asked.file], one.function(asked));
                more.push((asked.file, of.behind, What::Line(at), copy::check(read, of, &*one.is_set, &asked.line, pattern, &format!("{}{number}", self.letters))));
            }
        }
        let has_lines = |file: usize, function: usize| one.asked.iter().any(|one| (one.file, one.function) == (file, function) && matches!(one.line.on, On::Input(_)));
        for (file, read) in one.reads.iter().enumerate().filter(|each| !one.fixed.contains(&one.files[each.0])) {
            let is_named = |(at, of): &(usize, &Function)| self.hidden.in_traits.contains(&of.name) || of.own.is_none_or(|one| one.of.is_none()) && has_lines(file, *at);
            let marked = read.functions.iter().enumerate().filter(|each| !read.is_so(each.1.is_marked, &*one.is_set)).filter(|each| !one.no_marks.contains(&(file, each.1.begin))).filter(is_named);
            more.extend(marked.map(|(_, of)| (file, of.begin, What::Mark(of.begin), copy::mark("holds"))));
            let aliases = read.aliases.iter().enumerate().filter(|each| has_alias_lines && !read.is_so(each.1.is_marked, &*one.is_set) && !one.no_marks.contains(&(file, each.1.begin)));
            more.extend(aliases.map(|(at, alias)| (file, alias.begin, What::Mark(alias.begin), copy::mark(&format!("holds {at} {}", read.file)))));
            for (at, value) in read.values.iter().enumerate().filter(|each| !one.no_values.contains(&(file, each.0)) && (read.has_one_of(each.1.value, &self.limited) || read.names_in(each.1.value).any(|one| self.renamed.contains_key(one)))) {
                let [begin, end] = copy::function_of(read, value, &format!("{}v{file}_{at}", self.letters));
                more.extend([begin, end].map(|(byte, text)| (file, byte, What::Value(at), text)));
            }
        }
        copy::texts(&one.files, &one.reads, more)
    }

    /// Compiles everything, and gives back the pieces of all crates that aren't the project's own.
    fn compile(&mut self, all: &mut [Crate<'a>]) -> Vec<Arc<Unit>> {
        for one in all.iter_mut() {
            one.copy = if one.texts.is_empty() { None } else { one.texts.write(&self.kept.join("copy").join(&one.call.stem), &one.call.folder, &one.files).ok() };
        }
        self.names.clear();
        for (one, file) in all.iter().filter(|_| all.len() > 1).flat_map(|one| one.files.iter().map(move |file| (one, file))) {
            let name = self.name(file);
            self.names.extend(one.copy.as_ref().map(|copy| (copy.inside(file), name.clone())));
            self.names.insert(file.clone(), name);
        }
        let own: &[Crate<'a>] = all;
        let mut made = in_order(self.plan, |one| one.is_ours || !one.is_linked, &FxHashMap::default(), |call, used| {
            let one = own.iter().find(|one| std::ptr::eq(one.call, call));
            let (copy, with_mir) = (one.and_then(|one| one.copy.clone()), one.is_some_and(|one| self.hidden.is_in(one)));
            let mut how = How { plan: self.plan, call, kept: self.kept, is_debug: false, copy, with_mir, changed: self.changed };
            let made = how.run(used);
            if how.copy.is_some() && made.as_ref().is_err_and(|said| !said.iter().any(|said| said.code == build::NOT_ITS_OWN || one.is_some_and(|one| one.blamed(said).is_some()))) {
                // Is it because of what we've put in? If not, that's how the project is
                how.copy = None;
                return Built { made: how.run(used), is_plain: true };
            }
            Built { made, is_plain: false }
        });
        for one in all.iter_mut() {
            if let Some(built) = made.remove(&*one.call.stem) {
                one.is_plain |= built.is_plain && built.made.is_ok();
                one.copy = one.copy.take().filter(|_| !built.is_plain);
                one.made = built.made;
            }
        }
        let others: Vec<Made> = self.plan.calls.iter().filter(|one| !self.plan.known.contains(&one.stem)).filter_map(|one| made.remove(&*one.stem)).filter_map(|one| one.made.ok()).collect();
        self.known.of_others(&others.iter().collect::<Vec<_>>()).concat()
    }

    /// The crates that a debug build may make something else of: those that say so, and those that use them.
    fn in_debug(&self, all: &[Crate<'a>]) -> FxHashSet<&'a str> {
        let plan = self.plan;
        let mut counts: FxHashSet<&str> = plan.debug_macros.iter().map(String::as_str).collect();
        for call in &plan.calls {
            let has_debug = match all.iter().find(|one| std::ptr::eq(one.call, call)) {
                Some(own) => own.has_debug(),
                None => build::has_debug(self.kept, call),
            };
            if has_debug || plan.only_debug_unwinds || call.uses.iter().any(|one| counts.contains(&**one)) {
                counts.insert(&call.stem);
            }
        }
        counts.retain(|stem| plan.calls.iter().any(|one| one.stem == *stem && !one.is_linked));
        counts
    }

    /// The pieces of a debug build, only for what functions need. `twice`: see `units::call_apart`.
    fn debug_units(&self, all: &[Crate<'a>], made: &FxHashMap<&str, Built>, twice: &FxHashSet<Text>) -> Debug {
        let is_own = |call: &Call| all.iter().any(|one| std::ptr::eq(one.call, call));
        let others: Vec<(&str, &Made)> = self.plan.calls.iter().filter(|one| !is_own(one)).filter_map(|one| Some((&*one.stem, made.get(&*one.stem)?.made.as_ref().ok()?))).collect();
        let mut clock = Clock::new();
        let read = self.known.of_others(&others.iter().map(|one| one.1).collect::<Vec<_>>());
        clock.say_from(200, "      those of others");
        let mut others: FxHashMap<&str, Vec<Arc<Unit>>> = std::iter::zip(others.into_iter().map(|one| one.0), read).collect();
        let mut is_known = vec![];
        let mut units = |call: &Call| {
            let made = made.get(&*call.stem)?.made.as_ref().ok()?;
            let own = all.iter().find(|one| std::ptr::eq(one.call, call));
            // Whoever only sees these would think that nobody has to ask about any value
            if own.is_some_and(|one| !one.is_built()) {
                return None;
            }
            let found = match own {
                Some(one) => self.known.units(made, &self.about(one, made, true)),
                None => others.remove(&*call.stem)?.into_iter().map(|one| (one, Arc::default())).collect(),
            };
            is_known.resize(is_known.len() + found.len(), self.plan.known.contains(&call.stem));
            let (mut units, heads): (Vec<_>, Vec<_>) = found.into_iter().unzip();
            if own.is_some() {
                units::call_apart(&mut units, twice, call);
            }
            Some(std::iter::zip(units, heads))
        };
        let (units, heads) = self.plan.calls.iter().filter_map(&mut units).flatten().unzip();
        clock.say_from(200, "      our own ones");
        let units = units::renamed(units);
        clock.say_from(200, "      their new names");
        (units, heads, is_known)
    }

    fn about<'l>(&'l self, one: &'l Crate<'a>, made: &Made, is_debug: bool) -> About<'l> {
        let near = self.plan.calls.iter().filter(|one| one.is_ours).map(|one| &*one.package).collect();
        let how = How { plan: self.plan, call: one.call, kept: self.kept, is_debug, copy: one.copy.clone().filter(|_| !is_debug), with_mir: false, changed: self.changed };
        let names = made.sources.iter().map(|one| (one.clone(), self.name(one))).collect();
        let has_to_ask = if is_debug { one.has_asked.into() } else { OnceLock::new() };
        About { name: &one.call.name, base: &self.plan.base, near, how, names, others: &self.names, reads: &one.reads, letters: &self.letters, limited: &self.limited, origins: OnceLock::new(), has_to_ask }
    }

    /// What the compiler has said about this crate, and what's in its pieces.
    fn learn(&mut self, one: &mut Crate<'a>) {
        one.words.clear();
        one.heard.clear();
        one.of_generic.clear();
        one.unused.clear();
        (one.units, one.heads, one.places) = (vec![], vec![], Places::default());
        let made = match one.made.clone() {
            Ok(made) => made,
            Err(all) => return self.errors(one, &all),
        };
        let fixed: Vec<PathBuf> = made.not_copied.iter().filter(|file| one.texts.has(file)).cloned().collect();
        if !fixed.is_empty() {
            one.fixed.extend(fixed);
            one.made = Err(vec![]);
            return;
        }
        let about = self.about(one, &made, false);
        let mut clock = Clock::new();
        let (mut units, heads): (Vec<_>, Vec<_>) = self.known.units(&made, &about).into_iter().unzip();
        clock.say_from(200, "      its pieces");
        one.has_asked = about.has_to_ask.get() == Some(&true);
        // `include!` takes files with any name
        let has_code: FxHashSet<&Text> = units.iter().flat_map(|unit| unit.functions.iter().filter(|one| one.is_ours).map(|one| &unit.files[one.place.file as usize])).collect();
        let is_code = |path: &&PathBuf| path.extension().is_some_and(|one| one == "rs") || has_code.contains(&self.name(path));
        let files = made.sources.iter().filter(is_code).cloned().collect();
        if self.set_files(one, files) {
            return self.starts_again(one);
        }
        units::right_lines(&mut units, &self.letters);
        units::link_async_closures(&mut units);
        (one.places, one.units, one.heads) = (Places::new(&units), units, heads);
        clock.say_from(200, "      where its functions stand");
        // The compiler says each word as often as it's there: twice for `twice!(days(3))`, and once more for each module that the file is
        let times = self.times(&one.call.source, &*one.is_set);
        let times = |file: &PathBuf| times.get(file).map_or(1, |one| (*one).max(1));
        let (mut uses, mut lines, mut included) = (vec![], None, FxHashMap::<_, (Vec<(PathBuf, u32)>, usize)>::default());
        let mut words: FxHashMap<(PathBuf, String, u32, usize), usize> = FxHashMap::default();
        for said in &made.said {
            if said.code == "overflowing_literals" {
                self.refuse(one, said);
            } else if said.code != "deprecated" {
                one.unused.extend(one.token(said).map(|(file, at)| (one.files[file].clone(), one.reads[file].rest_of_macro(at))));
            } else if one.spot(said).is_none() {
                // Somebody may have marked it themselves
                let (head, note) = said.what.rsplit_once(": holds").unwrap_or((&said.what, ""));
                let place = one.token(said);
                if let Some((number, file)) = note.trim().split_once(' ') {
                    uses.extend(place.zip(number.parse().ok()).map(|((at, token), number)| (one.reads[at].file.clone(), token, (Text::from(file), number))));
                    continue;
                }
                // A type alias that already had `#[deprecated]` wasn't marked by us, so match the compiler's own deprecation warning.
                if head.contains("deprecated type alias")
                    && let Some(alias_name) = head.split('`').nth(1).and_then(|s| s.rsplit("::").next()).map(bare)
                {
                    for read in &one.reads {
                        for (number, _) in read.aliases.iter().enumerate().filter(|(_, a)| read.is_so(a.is_marked, &*one.is_set) && a.name == alias_name) {
                            uses.extend(place.map(|(at, token)| (one.reads[at].file.clone(), token, (read.file.clone(), number))));
                        }
                    }
                    continue;
                }
                let name = head.split('`').nth(1).and_then(|one| one.rsplit("::").next()).map_or(String::new(), |one| bare(one).to_string());
                if !self.limited.contains(&name) {
                    continue;
                }
                one.heard.push((said.file.clone(), said.from));
                if let Some((file, line)) = &said.used {
                    // If nobody knows which use of the macro has written a function, it still stands in the text of the macro
                    let is_in_made = place.is_some_and(|(at, _)| lines.get_or_insert_with(|| one.places.lines(&one.units)).contains(&(one.reads[at].file.clone(), said.line)));
                    let (file, line) = if is_in_made { (&said.file, &said.line) } else { (file, line) };
                    *words.entry((file.clone(), name, *line, said.from)).or_default() += 1;
                } else {
                    let at: Vec<_> = place.is_none_or(|(at, token)| one.reads[at].is_fragment(token)).then(|| {
                        let included = self.name(&said.file);
                        std::iter::zip(&one.files, &one.reads).flat_map(|(file, read)| read.included_at(&included).into_iter().map(move |line| (file.clone(), line))).collect()
                    }).unwrap_or_default();
                    if !at.is_empty() {
                        included.entry((said.file.clone(), said.from, name)).or_insert((at, 0)).1 += 1;
                    } else if place.is_some_and(|(at, token)| !one.reads[at].is_import(token)) {
                        *words.entry((said.file.clone(), name, said.line, said.from)).or_default() += 1;
                    }
                }
            }
        }
        for ((file, name, line, _), count) in words {
            one.words.extend(std::iter::repeat_n((file.clone(), name, line), count.div_ceil(times(&file))));
        }
        for ((_, _, name), (at, count)) in included {
            let count = count.div_ceil(at.iter().map(|one| times(&one.0)).sum());
            one.words.extend(at.into_iter().flat_map(|(file, line)| std::iter::repeat_n((file, name.clone(), line), count)));
        }
        // Without marks it can't say who uses a type
        uses.extend(one.uses_by_name(|file| one.copy.is_none() || !one.no_marks.is_empty() || one.fixed.contains(file)));
        uses.sort();
        uses.dedup();
        one.uses = Some(uses);
        for asked in one.asked.iter().filter(|one| matches!(one.by, By::Ranges(_))) {
            let bodies = one.places.of(&one.units, &one.reads[asked.file].file, one.function(asked));
            let mut bodies = bodies.iter().map(|at| (&one.units[at.0], &one.units[at.0].functions[at.1], one.heads[at.0].get(&at.1)));
            let Some((unit, body, head)) = bodies.find(|one| !units::is_later(one.0.name(one.1.symbol))) else { continue };
            let ty = match asked.line.on {
                On::Answer => body.answer,
                On::Input(_) => match one.input_of(asked, &[(body, head)]) {
                    Where::Here(at) => body.inputs.as_ref().ok().and_then(|all| all.get(at)).map(|one| one.ty),
                    _ => None,
                },
            };
            if ty.is_some_and(|ty| !is_number_for(&unit.types[ty.at()], &asked.line)) {
                one.forced.insert(asked.key());
            }
        }
        clock.say_from(200, "      what the compiler has said about it");
        let (calls, of_generic) = calls::calls(one, &mut self.hidden, &made);
        clock.say_from(200, "      calls that nobody sees in the text");
        one.words.extend(calls);
        one.of_generic = of_generic;
    }

    /// What we know is about places in other files.
    fn starts_again(&self, one: &mut Crate<'a>) {
        (one.asked, one.uses, one.made) = (vec![], None, Err(vec![]));
        (one.refused, one.forced, one.no_values, one.no_marks) = Default::default();
    }

    fn errors(&mut self, one: &mut Crate<'a>, all: &[Said]) {
        if one.copy.is_none() {
            // Which files it had when it was compiled the last time is old news
            let files = self.modules(&one.call.source, &*one.is_set);
            if self.set_files(one, files) {
                self.starts_again(one);
            }
        }
        for said in all {
            match one.blamed(said) {
                Some((file, What::Value(at))) => drop(one.no_values.insert((file, *at))),
                Some((file, What::Mark(at))) => drop(one.no_marks.insert((file, *at))),
                Some((_, What::Line(_))) => self.refuse(one, said),
                None => {}
            }
        }
    }

    fn refuse(&self, one: &mut Crate<'a>, said: &Said) {
        let Some((_, What::Line(at))) = one.spot(said) else { return };
        let asked = &one.asked[*at];
        let (key, file) = (asked.key(), one.reads[asked.file].file.clone());
        let is_own = one.function(asked).lines.contains(&asked.line);
        if one.refused.contains_key(&key) {
            return;
        }
        // Our own call of the function doesn't fit if a macro has changed the order of its inputs. That's no fault of the line
        let is_ours = said.what.contains("arguments to this function are incorrect");
        let is_wrong = is_own && !is_ours && (said.code == "overflowing_literals" || ABOUT_PATTERNS.contains(&&*said.code));
        if is_wrong {
            one.troubles.push(Trouble { file, line: asked.line.line, what: format!("the line with `holds:` doesn't fit the code: {}", said.what), is_note: false });
        }
        one.refused.insert(key, (!is_wrong).then(|| format!("can't be asked here: {}", said.what).into()));
    }
}

/// A debug build uses it as it is, because nothing in it can be different.
fn is_same_in_debug(one: &Call, counts: &FxHashSet<&str>) -> bool {
    one.is_used && !one.is_linked && !counts.contains(&*one.stem)
}

/// Compiles these crates once more, as a debug build.
fn compile_debug<'p>(plan: &'p Plan, kept: &Kept, changed: &[PathBuf], counts: &FxHashSet<&str>) -> FxHashMap<&'p str, Built> {
    if counts.is_empty() {
        return FxHashMap::default();
    }
    let others = plan.calls.iter().filter(|one| is_same_in_debug(one, counts)).filter_map(|one| build::same_in_debug(kept, one).map(|file| (one.stem.clone(), file))).collect();
    in_order(plan, |one| counts.contains(&*one.stem), &others, |call, used| {
        Built { made: How { plan, call, kept, is_debug: true, copy: None, with_mir: false, changed }.run(used), is_plain: true }
    })
}

/// Does everything in the order in which it's needed, as many at once as there are processors. Each one begins as soon as those are there that it uses, and the one with the longest way above it goes first.
fn in_order<'p>(plan: &'p Plan, counts: impl Fn(&Call) -> bool, known: &FxHashMap<String, PathBuf>, run: impl Fn(&Call, &FxHashMap<String, PathBuf>) -> Built + Sync) -> FxHashMap<&'p str, Built> {
    let all: Vec<&Call> = plan.calls.iter().filter(|one| counts(one)).collect();
    // Only what stands in front of it: the plan has them in the right order, and two that use each other don't wait for ever
    let places: FxHashMap<&str, usize> = all.iter().enumerate().map(|(at, one)| (&*one.stem, at)).collect();
    let (mut above, mut waits): (Vec<Vec<usize>>, Vec<usize>) = (vec![vec![]; all.len()], vec![0; all.len()]);
    for (at, one) in all.iter().enumerate() {
        let below: FxHashSet<usize> = one.uses.iter().filter_map(|one| places.get(&**one).copied()).filter(|one| *one < at).collect();
        waits[at] = below.len();
        below.into_iter().for_each(|one| above[one].push(at));
    }
    let mut far = vec![0; all.len()];
    for at in (0..all.len()).rev() {
        far[at] = above[at].iter().map(|one| far[*one] + 1).max().unwrap_or(0);
    }
    struct Work<'p> {
        /// How many of those that it uses aren't there yet.
        waits: Vec<usize>,
        /// With the length of the way above. Among the same, the first one in the plan comes first.
        ready: BTreeSet<(Reverse<usize>, usize)>,
        left: usize,
        used: FxHashMap<String, PathBuf>,
        done: FxHashMap<&'p str, Built>,
    }
    let ready = (0..all.len()).filter(|at| waits[*at] == 0).map(|at| (Reverse(far[at]), at)).collect();
    let (work, more) = (Mutex::new(Work { waits, ready, left: all.len(), used: known.clone(), done: FxHashMap::default() }), Condvar::new());
    let works = || {
        let mut now = work.lock().unwrap();
        while now.left > 0 {
            let Some((_, at)) = now.ready.pop_first() else {
                now = more.wait(now).unwrap();
                continue;
            };
            let call = all[at];
            let used = call.uses.iter().filter_map(|one| Some((one.clone(), now.used.get(one)?.clone()))).collect();
            // Whoever needs a crate that doesn't compile doesn't compile either
            let broken = plan.calls.iter().filter(|one| call.uses.contains(&one.stem)).find_map(|one| Some((&one.name, now.done.get(&*one.stem)?.made.as_ref().err()?)));
            let said = broken.map(|(name, why)| match why.first().filter(|one| one.code == build::NOT_ITS_OWN) {
                Some(why) => Said { what: format!("it needs `{name}`. {}", why.what), ..why.clone() },
                None => Said { what: format!("it needs `{name}`, and that doesn't compile"), file: call.source.clone(), ..Said::default() },
            });
            drop(now);
            // If this thread breaks down, nobody may wait for what it would have done
            let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| said.map_or_else(|| run(call, &used), |said| Built { made: Err(vec![said]), is_plain: true })));
            now = work.lock().unwrap();
            let built = built.unwrap_or_else(|why| {
                now.left = 0;
                more.notify_all();
                resume_unwind(why)
            });
            if let Some(file) = built.made.as_ref().ok().filter(|_| call.is_used && !call.is_linked).map(|one| one.for_others.clone()) {
                now.used.insert(call.stem.clone(), file);
            }
            now.done.insert(&call.stem, built);
            now.left -= 1;
            for one in &above[at] {
                now.waits[*one] -= 1;
                if now.waits[*one] == 0 {
                    now.ready.insert((Reverse(far[*one]), *one));
                }
            }
            more.notify_all();
        }
    };
    if !all.is_empty() {
        on_all_threads(&works);
    }
    work.into_inner().unwrap_or_else(PoisonError::into_inner).done
}

/// Only then its lines mean the same as numbers. Otherwise, the compiler has to say what they mean.
fn is_number_for(ty: &Type, line: &Line) -> bool {
    let Type::Num { bits, signed, shown: Shown::Number, .. } = ty else { return false };
    let highest = i128::MAX >> (127 + *signed as u32).saturating_sub(*bits as u32);
    let lowest = if *signed { -highest - 1 } else { 0 };
    let all = line.pattern.as_ref().ok().and_then(ranges).unwrap_or_default();
    // An end that isn't there
    let fits = |one: i128| [i128::MIN, i128::MAX, i128::MAX - 1].contains(&one) || (lowest..=highest).contains(&one);
    all.iter().all(|one| fits(one.0) && fits(one.1))
}

/// An alias: the file, and where it stands in the list there.
type Name = (Text, usize);

/// What the lines on types mean for functions.
struct Aliases {
    reads: FxHashMap<Text, Arc<Read>>,
    /// Where they're used in each file, one after the other.
    uses: FxHashMap<Text, Vec<(usize, Name)>>,
    /// The lines that come along with one of them: its own, and those of whatever is in there. Most have none.
    lines_of: FxHashMap<Name, Vec<Found>>,
}

#[derive(Clone)]
struct Found {
    file: Text,
    line: u32,
    name: String,
    /// Through how many others it came.
    deep: usize,
    /// Nothing if it stands somewhere inside that nobody takes apart.
    pattern: Option<Pattern>,
}

/// How many lines can come along with one type, and from how deep inside. With more of them, nobody says any longer where they stand in there.
const MOST_LINES: usize = 100;

impl Aliases {
    fn new(reads: &[Arc<Read>], uses: Vec<Use>) -> Self {
        let mut all = Aliases { reads: reads.iter().map(|one| (one.file.clone(), one.clone())).collect(), uses: FxHashMap::default(), lines_of: FxHashMap::default() };
        uses.into_iter().for_each(|(file, at, one)| all.uses.entry(file).or_default().push((at, one)));
        // A file can belong to two crates
        all.uses.values_mut().for_each(|one| (one.sort(), one.dedup()).1);
        let mut todo: Vec<(Name, bool)> = reads.iter().flat_map(|read| (0..read.aliases.len()).map(|at| ((read.file.clone(), at), false))).collect();
        if !reads.iter().flat_map(|one| &one.aliases).any(|one| one.pattern.is_some()) {
            return all;
        }
        // Each comes after all that are in it, and only once: one can have the next one in it twice, and with 40 of them nobody would ever come to an end.
        // If a bracket is missing, the rest of the file belongs to an alias, and then it has itself in it. That says nothing new
        let mut seen = FxHashSet::default();
        while let Some((one, has_all)) = todo.pop() {
            let Some(alias) = all.reads.get(&one.0).and_then(|read| read.aliases.get(one.1)) else { continue };
            if has_all {
                let own = alias.pattern.iter().map(|(line, pattern)| Found { file: one.0.clone(), line: *line, name: alias.name.clone(), deep: 0, pattern: Some(pattern.clone()) });
                let lines: Vec<Found> = own.chain(all.in_type(&one.0, alias.ty)).collect();
                if !lines.is_empty() {
                    all.lines_of.insert(one, lines);
                }
            } else if seen.insert(one.clone()) {
                todo.push((one.clone(), true));
                todo.extend(all.named(&one.0, alias.ty).map(|inside| (inside.1.clone(), false)));
            }
        }
        all
    }

    fn named(&self, file: &Text, part: Part) -> impl Iterator<Item = &(usize, Name)> + Clone {
        let all = self.uses.get(file).map_or(&[][..], |one| one);
        all[all.partition_point(|one| one.0 < part.0)..].iter().take_while(move |one| one.0 < part.1)
    }

    fn in_type(&self, file: &Text, part: Part) -> Vec<Found> {
        let Some(read) = self.reads.get(file).filter(|_| !self.lines_of.is_empty()) else { return vec![] };
        let all = self.named(file, part).flat_map(|(at, one)| self.lines_of.get(one).into_iter().flatten().map(move |line| (*at, line)));
        let is_few = all.clone().nth(MOST_LINES).is_none();
        let around = |at: usize, line: &Found| line.pattern.clone().filter(|_| is_few && line.deep < MOST_LINES).and_then(|pattern| read.code().around(part, at, pattern, MOST_LINES));
        let mut seen = FxHashSet::default();
        let all = all.filter(|one| is_few || seen.insert((&one.1.file, one.1.line, &one.1.name))).take(MOST_LINES);
        all.map(|(at, line)| Found { pattern: around(at, line), deep: line.deep + 1, ..line.clone() }).collect()
    }

    fn elsewhere(&self) -> Vec<Loose> {
        let mut all: Vec<(Text, u32, String, &str)> = vec![];
        for (file, at, one) in self.uses.iter().flat_map(|(file, all)| all.iter().map(move |one| (file, one.0, &one.1))) {
            let (of, number) = one;
            let (Some(read), Some(alias)) = (self.reads.get(file), self.reads.get(of).and_then(|one| one.aliases.get(*number))) else { continue };
            if self.lines_of.contains_key(one) && let Some(why) = read.why_not_here(at) {
                all.push((file.clone(), read.code().token(at).line, format!("has `{}`", alias.name), why));
            }
        }
        all.sort();
        all.dedup();
        all.into_iter().map(|(file, line, what, why)| Loose { file, line, name: None, what, why: why.into() }).collect()
    }

    /// Each with the file and the line where it stands.
    fn lines(&self, read: &Read, one: &Function) -> Vec<((Text, u32), Line)> {
        let inputs = one.inputs.iter().enumerate().map(|(at, input)| (On::Input(at), input.ty, input.name.clone(), read.code().token(input.from).line));
        let all = inputs.chain([(On::Answer, one.answer, String::new(), one.first)]);
        all.flat_map(|(on, ty, value, here)| {
            let who = if let On::Input(at) = on { if value.is_empty() { format!("input {}", at + 1) } else { value.clone() } } else { "gives".into() };
            self.in_type(&read.file, ty).into_iter().map(move |found| {
                let place = (found.file.clone(), found.line);
                let (is, has) = if on == On::Answer { ("", "") } else { ("is ", "has ") };
                let (line, what, pattern) = if found.file != read.file {
                    (here, format!("{who} {has}`{}`", found.name), Err(format!("`{}` has a line for `holds:` in another file, and a line on a type only counts in its own file", found.name).into()))
                } else if let Some(pattern) = found.pattern {
                    (found.line, format!("{who} {is}{pattern}"), Ok(pattern))
                } else {
                    (here, format!("{who} {has}`{}`", found.name), Err(format!("the line on `{}` isn't checked inside of such a type", found.name).into()))
                };
                (place, Line { line, on, what, value: value.clone(), pattern })
            }).collect::<Vec<_>>()
        }).collect()
    }
}
