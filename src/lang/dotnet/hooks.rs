//! What a program can put into .NET's own places, so that .NET calls it from then on, or does something else, however far away from there: another console, a
//! culture of its own, somebody who hears of each error. The project's own code counts, and all code of a package that it gets to. Of code that nobody can
//! follow, its names count (`Unknown`).

use super::code::op;
use super::here::Here;
use super::meta::{MEMBER_REF, METHOD, METHOD_SPEC, TYPE_DEF};
use super::world::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};

/// Each hook that's there. If nobody has seen the code for it, but there's code that nobody can follow and that may have it: whose that is, and why nobody can.
pub type Hooks = BTreeMap<Hook, String>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Hook {
    Prints,
    Keyboard,
    Exit,
    /// `Debug.Assert`, `Trace.Fail` and `Contract.Requires`.
    Asserts,
    /// Whatever goes wrong, also if somebody catches it.
    Errors,
    /// .NET asks for a culture wherever it writes a number, for a context wherever it waits or takes a lock that isn't free, and for a scheduler wherever a task is started or
    /// waited for. It tells a listener of much that it does, and the handler of an `AsyncLocal` runs wherever work goes on in another thread. Nobody has a list of all those
    /// places (about 400 functions take a lock of .NET's own on their way), so it counts for everything.
    Anything,
    /// Somebody has a `Finalize`, or wants to hear of tasks that have crashed unseen. Whoever asks the collector to run makes those run.
    Collects,
    /// How a date looks if nobody says it: with the time zone, for instance.
    Dates,
    Network,
    Uris,
    /// Somebody gets what's in a tuple as an object, and can do more with it than compare it or write it down.
    Items,
    /// There's a class below `Tuple`. F# can't write one, but C# can.
    Tuples,
    /// Somebody makes objects without their constructor, or writes into one by an address that says nothing about it.
    Unmade,
}

/// The class (or any, if there's no name), the method, and what it changes.
const CALLS: &[(&str, &[&str], Hook)] = &[
    ("System.Console", &["SetOut", "SetError"], Hook::Prints),
    ("System.Console", &["SetIn"], Hook::Keyboard),
    ("", &["add_ProcessExit", "add_DomainUnload", "add_Unloading"], Hook::Exit),
    ("System.Diagnostics.Trace", &["get_Listeners"], Hook::Asserts),
    ("", &["add_ContractFailed"], Hook::Asserts),
    ("", &["add_FirstChanceException"], Hook::Errors),
    ("", &["add_AssemblyLoad"], Hook::Anything),
    // The one without a handler is harmless, see `call`
    ("System.Threading.AsyncLocal`1", &[".ctor"], Hook::Anything),
    ("", &["add_UnobservedTaskException"], Hook::Collects),
    // Who listens to everybody: to activities, to counts, to whatever a library tells
    ("", &["AddActivityListener", "get_AllListeners"], Hook::Anything),
    ("System.Diagnostics.Metrics.MeterListener", &["Start"], Hook::Anything),
    // Whom .NET asks who the user is, which transaction it is, and whether there's a licence
    ("System.Security.Claims.ClaimsPrincipal", &["set_PrimaryIdentitySelector", "set_ClaimsPrincipalSelector"], Hook::Anything),
    ("System.Transactions.TransactionManager", &["set_HostCurrentCallback"], Hook::Anything),
    ("System.ComponentModel.LicenseManager", &["set_CurrentContext"], Hook::Anything),
    ("System.Globalization.DateTimeFormatInfo", DATES, Hook::Dates),
    ("", &["set_DefaultProxy", "set_DefaultWebProxy", "set_ServerCertificateValidationCallback", "RegisterPrefix"], Hook::Network),
    ("System.UriParser", &["Register"], Hook::Uris),
    ("System.Runtime.CompilerServices.ITuple", &["get_Item"], Hook::Items),
    ("", &["GetUninitializedObject", "GetSafeUninitializedObject"], Hook::Unmade),
    ("System.Runtime.Serialization.DataContractSerializer", &[".ctor"], Hook::Unmade),
    ("System.Runtime.Serialization.Json.DataContractJsonSerializer", &[".ctor"], Hook::Unmade),
    ("System.Runtime.CompilerServices.Unsafe", AROUND_TYPES, Hook::Unmade),
    ("System.Runtime.InteropServices.MemoryMarshal", &["CreateSpan"], Hook::Unmade),
    ("System.Runtime.InteropServices.Marshal", &["PtrToStructure"], Hook::Unmade),
];
/// With one of these, somebody can write into an object by another way than its type shows.
pub const AROUND_TYPES: &[&str] = &["Add", "AddByteOffset", "As", "AsRef", "BitCast", "Copy", "CopyBlock", "CopyBlockUnaligned", "InitBlock", "InitBlockUnaligned", "Subtract", "SubtractByteOffset", "Write", "WriteUnaligned"];
const DATES: &[&str] = &["set_ShortDatePattern", "set_LongDatePattern", "set_ShortTimePattern", "set_LongTimePattern", "set_FullDateTimePattern", "set_MonthDayPattern", "set_YearMonthPattern", "SetAllDateTimePatterns"];

/// These only matter together with a class of somebody's own that's one of those. No method: whoever makes such an object has said it already.
const CLASSES: &[(&[&str], &[&str], Hook)] = &[
    (
        &["set_CurrentCulture", "set_CurrentUICulture", "set_DefaultThreadCurrentCulture", "set_DefaultThreadCurrentUICulture", "SetSynchronizationContext", "set_SynchronizationContext", "RegisterProvider"],
        &["System.Globalization.CultureInfo", "System.Globalization.Calendar", "System.Threading.SynchronizationContext", "System.Text.EncodingProvider"],
        Hook::Anything,
    ),
    (&[], &["System.Diagnostics.Tracing.EventListener"], Hook::Anything),
    (&[], &["System.Threading.Tasks.TaskScheduler"], Hook::Anything),
    (&[], &["System.Collections.IEqualityComparer", "System.Collections.IComparer"], Hook::Items),
    (&[], &["System.Tuple`1", "System.Tuple`2", "System.Tuple`3", "System.Tuple`4", "System.Tuple`5", "System.Tuple`6", "System.Tuple`7", "System.Tuple`8"], Hook::Tuples),
    (&["set_OutputEncoding"], &["System.Text.Encoding", "System.Text.EncoderFallback"], Hook::Prints),
    (&["set_InputEncoding"], &["System.Text.Encoding", "System.Text.DecoderFallback"], Hook::Keyboard),
];

/// Whoever asks for all types there are can make objects of them.
const LOOKS_AROUND: [&str; 6] = ["GetTypes", "GetExportedTypes", "get_DefinedTypes", "get_ExportedTypes", "GetType", "CreateInstance"];

/// Code that nobody here can follow: it doesn't compile right now, or it can't be read.
pub struct Unknown {
    /// `B.fsproj doesn't compile right now`.
    pub whose: String,
    /// `None`: nobody knows a word of it.
    pub words: Option<Words>,
}

/// What it can't even name, it can't do. So these are all names in it, also those in comments and texts: who knows where a text ends in something that isn't
/// finished.
#[derive(Default)]
pub struct Words {
    all: FxHashSet<String>,
    /// What gets another value: `Console.OutputEncoding <- x`, or `Thread(work, CurrentCulture = x)`.
    set: FxHashSet<String>,
    /// What its own classes are made of: `inherit CultureInfo()`.
    below: FxHashSet<String>,
}

fn is_word(one: u8) -> bool {
    one.is_ascii_alphanumeric() || one == b'_' || one == b'\'' || one >= 0x80
}

/// The names in a text, and all other signs one by one, without spaces.
fn signs(text: &[u8]) -> Vec<&[u8]> {
    text.chunk_by(|one, other| is_word(*one) && is_word(*other)).filter(|one| !one[0].is_ascii_whitespace()).collect()
}

/// `System.Console` is `Console` there.
fn short(class: &str) -> &str {
    let name = class.rsplit(['.', '/']).next().unwrap_or(class);
    name.split('`').next().unwrap_or(name)
}

impl Words {
    /// `around`: the other sources. A name can stand for a class, and that may be written down somewhere else: `type Words = System.Console`.
    pub fn of_sources(texts: &[Vec<u8>], around: &[Vec<u8>]) -> Words {
        let text = |one: &[u8]| String::from_utf8_lossy(one).into_owned();
        let (mut found, mut stands_for) = (Words::default(), FxHashMap::<String, Vec<String>>::default());
        // `System.Console` ends with what counts
        let end = |all: &[&[u8]], mut at: usize| {
            while all.get(at + 1) == Some(&&b"."[..]) && at + 2 < all.len() {
                at += 2;
            }
            all.get(at).filter(|one| is_word(one[0])).map(|one| text(one))
        };
        for (is_own, one) in texts.iter().map(|one| (true, one)).chain(around.iter().map(|one| (false, one))) {
            let all = signs(one);
            for (at, one) in all.iter().enumerate() {
                let next = |more: usize| all.get(at + more).copied().unwrap_or_default();
                if matches!(*one, b"type" | b"and") {
                    // Between the name and the `=`, there's nothing but `<'a, 'b>`
                    let many = all[at + 1..].iter().skip(1).take_while(|one| matches!(one[0], b'<' | b'>' | b',' | b'\'')).count();
                    if next(many + 2) == b"=" && let Some(what) = end(&all, at + many + 3) {
                        stands_for.entry(text(next(1))).or_default().push(what);
                    }
                }
                if !is_own || !is_word(one[0]) {
                    continue;
                }
                found.all.insert(text(one));
                if next(1) == b"=" || next(1) == b"<" && next(2) == b"-" {
                    found.set.insert(text(one));
                }
                if matches!(*one, b"inherit" | b"interface") || *one == b"new" && at > 0 && all[at - 1] == b"{" {
                    found.below.extend(end(&all, at + 1));
                }
            }
        }
        for all in [&mut found.all, &mut found.below] {
            let mut todo: Vec<String> = all.iter().filter(|one| stands_for.contains_key(*one)).cloned().collect();
            while let Some(one) = todo.pop() {
                for what in stands_for.get(&one).into_iter().flatten() {
                    if all.insert(what.clone()) {
                        todo.push(what.clone());
                    }
                }
            }
        }
        found
    }

    /// Those in a library: what it calls stands in there by its name.
    pub fn of_library(bytes: &[u8]) -> Words {
        let all: FxHashSet<String> = signs(bytes).into_iter().filter(|one| is_word(one[0])).map(|one| String::from_utf8_lossy(one).into_owned()).collect();
        Words { below: all.clone(), all, ..Words::default() }
    }

    /// Can it call a method with this name? F# has other ways to say some of them: `Console.OutputEncoding <- x`.
    pub fn calls(&self, method: &str) -> bool {
        let (kind, name) = method.split_once('_').unwrap_or(("", method));
        self.all.contains(method) || matches!(kind, "get" | "add") && self.all.contains(name) || kind == "set" && self.set.contains(name)
    }

    pub fn names(&self, class: &str) -> bool {
        self.all.contains(short(class))
    }

    /// Can it have a class below this one, or one that is one of those?
    pub fn derives(&self, class: &str) -> bool {
        self.below.contains(short(class))
    }

}

struct Search<'a> {
    world: &'a mut World,
    found: BTreeSet<Hook>,
    /// Which lines of `CLASSES` have their method, and which their class.
    has_call: Vec<bool>,
    has_class: Vec<bool>,
    todo: Vec<Key>,
    seen: FxHashSet<Key>,
    made: FxHashSet<Key>,
    /// Each name in an assembly leads to the same place wherever it stands.
    tokens: FxHashSet<(u32, u32)>,
    files: FxHashSet<u32>,
}

/// `ours`: the project's own assemblies.
pub fn find(world: &mut World, ours: &[u32], unknown: &[Unknown]) -> Hooks {
    let mut search = Search {
        world,
        found: BTreeSet::new(),
        has_call: CLASSES.iter().map(|one| one.0.is_empty()).collect(),
        has_class: vec![false; CLASSES.len()],
        todo: vec![],
        seen: FxHashSet::default(),
        made: FxHashSet::default(),
        tokens: FxHashSet::default(),
        files: ours.iter().copied().collect(),
    };
    for &at in ours {
        search.all_of(at);
    }
    let mut found: Hooks = search.follow().into_iter().map(|one| (one, String::new())).collect();
    for one in unknown {
        match &one.words {
            Some(words) => search.named(words),
            // Somebody who hears of each error would take all answers of the project, and so would a write to just any address. For a file that nobody can
            // read, only its own ones get lost, and we say that we haven't read it
            None => search.found.extend(CALLS.iter().map(|one| one.2).chain(CLASSES.iter().map(|one| one.2)).filter(|one| *one != Hook::Errors)),
        }
        for hook in search.follow() {
            found.entry(hook).or_insert_with(|| one.whose.clone());
        }
    }
    found
}

impl Search<'_> {
    /// Goes on until there's nothing left to follow, and says what it has found so far.
    fn follow(&mut self) -> BTreeSet<Hook> {
        while let Some(one) = self.todo.pop() {
            self.code(one);
        }
        let both = std::iter::zip(CLASSES, std::iter::zip(&self.has_call, &self.has_class));
        self.found.iter().copied().chain(both.filter(|one| *one.1.0 && *one.1.1).map(|one| one.0.2)).collect()
    }

    /// All that code with these names in it may do, and all that it may call in a package.
    fn named(&mut self, words: &Words) {
        // Whoever changes how dates look gets there by a culture, and needn't name the class
        let names = |one: &(&str, &[&str], Hook)| one.1.iter().any(|name| *name == ".ctor" || words.calls(name)) && (one.0.is_empty() || one.2 == Hook::Dates || words.names(one.0));
        self.found.extend(CALLS.iter().filter(|one| names(one)).map(|one| one.2));
        self.found.extend(words.calls("Finalize").then_some(Hook::Collects));
        for (at, one) in CLASSES.iter().enumerate() {
            self.has_call[at] |= one.0.iter().any(|name| words.calls(name));
            self.has_class[at] |= one.1.iter().any(|class| words.derives(class));
        }
        let looks_around = LOOKS_AROUND.iter().any(|one| *one != "GetType" && words.calls(one)) || words.calls("GetType") && words.names("System.Type");
        // What stands behind `let!` or `use` has no name there
        const UNNAMED: [&str; 17] = ["Bind", "BindReturn", "Combine", "Delay", "Dispose", "For", "MergeSources", "Return", "ReturnFrom", "Run", "Source", "TryFinally", "TryWith", "Using", "While", "Yield", "Zero"];
        for at in self.world.not_from_dotnet() {
            let here = self.world.all[at as usize].clone();
            if here.whose != Whose::Other {
                continue;
            }
            if looks_around {
                self.all_of(at);
                continue;
            }
            for row in 1..=here.image.rows(TYPE_DEF) {
                let name = short(here.image.name(TYPE_DEF, row, 1));
                if words.names(name) || name.strip_suffix("Attribute").is_some_and(|one| words.names(one)) {
                    self.make((at, row));
                }
            }
            for row in 1..=here.image.rows(METHOD) {
                let name = here.image.name(METHOD, row, 3);
                let class = self.world.row((at, row)).class;
                if words.calls(name) || UNNAMED.contains(&name) || name == ".ctor" && self.made.contains(&(at, class)) {
                    self.visit((at, row));
                }
            }
        }
    }

    fn all_of(&mut self, at: u32) {
        let (methods, classes) = (self.world.all[at as usize].image.rows(METHOD), self.world.all[at as usize].image.rows(TYPE_DEF));
        self.files.insert(at);
        (1..=methods).for_each(|row| self.visit((at, row)));
        (1..=classes).for_each(|row| self.make((at, row)));
    }

    fn visit(&mut self, key: Key) {
        if self.seen.insert(key) {
            self.todo.push(key);
        }
    }

    /// Whoever uses something of an assembly for the first time makes it start, and the same goes for a class.
    fn uses(&mut self, class: Key) {
        if self.world.class(class).whose != Whose::Other {
            return;
        }
        let first = self.files.insert(class.0).then_some((class.0, 1));
        for of in first.into_iter().chain([class]) {
            if let Some(at) = self.world.named_methods(of, ".cctor").first() {
                self.visit((of.0, *at));
            }
        }
    }

    /// There may be an object of this class, and .NET or somebody else may call each of its methods that others can know.
    fn make(&mut self, class: Key) {
        if !self.made.insert(class) {
            return;
        }
        self.uses(class);
        let own = self.world.itself(class);
        let (mut above, faces) = (self.world.chain(&own), self.world.faces(&own));
        above.extend(faces);
        for (at, one) in CLASSES.iter().enumerate() {
            self.has_class[at] |= above.iter().any(|of| *of != own && self.world.is_system(of, one.1));
        }
        // That of a handle or of a `Component` calls what somebody has written in a class below it
        let keys: Vec<Key> = above.iter().filter_map(|of| self.world.key(of)).collect();
        if keys.into_iter().any(|of| &*self.world.class(of).name != "System.Object" && !self.world.named_methods(of, "Finalize").is_empty()) {
            self.found.insert(Hook::Collects);
        }
        for of in above {
            let Some(key) = self.world.key(&of).filter(|key| self.world.class(*key).whose == Whose::Other) else { continue };
            for at in self.world.class(key).methods.clone() {
                if self.world.row((key.0, at)).is(flag::VIRTUAL) {
                    self.visit((key.0, at));
                }
            }
        }
    }

    /// Somebody gets this type, and may make an object of it: `services.Add<Work>()`.
    fn hand_on(&mut self, ty: &Ty) {
        match ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => self.hand_on(one),
            Ty::Named(key, args) => {
                args.iter().for_each(|one| self.hand_on(one));
                if self.world.class(*key).whose == Whose::Other && self.made.contains(key) || self.world.class(*key).whose != Whose::Other {
                    return;
                }
                self.make(*key);
                for at in self.world.class(*key).methods.clone() {
                    if *self.world.row((key.0, at)).name == *".ctor" {
                        self.visit((key.0, at));
                    }
                }
            }
            _ => {}
        }
    }

    fn code(&mut self, key: Key) {
        let Some(code) = self.world.code(key) else { return };
        let env = Env { at: key.0, of: [].into(), args: [].into() };
        for (at, step) in code.ops.iter().enumerate() {
            let token = step.arg as u32;
            match step.code {
                op::CALL | op::CALLVIRT | op::NEWOBJ | op::LDFTN | op::LDVIRTFTN => {
                    if self.shows_no_zone(key, token, at) || !self.tokens.insert((key.0, token)) {
                        continue;
                    }
                    if let Member::Method(one) = self.world.member(&env, token) {
                        self.call(key.0, one);
                    }
                }
                op::LDSFLD | op::LDSFLDA | op::STSFLD if self.tokens.insert((key.0, token)) => {
                    if let Member::Field(of, _) = self.world.member(&env, token)
                        && let Some(of) = self.world.key(&of)
                    {
                        self.uses(of);
                    }
                }
                op::LDTOKEN if !matches!(token >> 24, METHOD | METHOD_SPEC | MEMBER_REF | super::meta::FIELD) && self.tokens.insert((key.0, token)) => {
                    let ty = self.world.ty(&env, token);
                    self.hand_on(&ty);
                }
                _ => {}
            }
        }
    }

    fn call(&mut self, from: u32, one: Method) {
        one.args.iter().chain(args_of(&one.of)).for_each(|one| self.hand_on(one));
        let Some(class) = self.world.class_of(&one.of) else { return };
        let row = self.world.row(one.key);
        if class.whose == Whose::Other {
            if let Some(key) = self.world.key(&one.of) {
                self.uses(key);
                if row.sig.has_this && !class.is(flag::INTERFACE) {
                    self.make(key);
                }
            }
            self.visit(one.key);
        }
        if class.whose != Whose::System {
            return;
        }
        let has_handler = !row.sig.takes.is_empty() || *row.name != *".ctor";
        self.found.extend(CALLS.iter().filter(|two| has_handler && (two.0.is_empty() || two.0 == &*class.name) && two.1.contains(&&*row.name)).map(|one| one.2));
        for (at, two) in CLASSES.iter().enumerate() {
            self.has_call[at] |= two.0.contains(&&*row.name);
        }
        let is_by_name = class.name.starts_with("System.Reflection.") || &*class.name == "System.Type" && !row.sig.has_this || &*class.name == "System.Activator" && row.sig.takes.first() == Some(&Ty::Plain(plain::STRING));
        if is_by_name && LOOKS_AROUND.contains(&&*row.name) {
            if self.world.all[from as usize].whose == Whose::Ours {
                let others = self.world.not_from_dotnet();
                others.into_iter().filter(|at| self.world.all[*at as usize].whose == Whose::Other).collect::<Vec<_>>().into_iter().for_each(|at| self.all_of(at));
            } else {
                self.all_of(from);
            }
        }
    }

    /// `ShortDatePattern <- "dd.MM.yyyy"` is as good as what .NET has there itself.
    fn shows_no_zone(&mut self, key: Key, token: u32, at: usize) -> bool {
        let here = self.world.all[key.0 as usize].clone();
        if token >> 24 != MEMBER_REF || !DATES.contains(&here.image.name(MEMBER_REF, token & 0xFF_FFFF, 1)) {
            return false;
        }
        let whole = self.world.whole(key);
        Here::new(self.world, &whole).and_then(|one| one.texts(self.world, at, 0)).is_some_and(|all| !all.iter().any(|one| shows_zone(one)))
    }
}

/// Is there something in this format for dates that stands for the time zone, or that depends on it? What stands in quotes, or behind a `\`, is only shown.
pub fn shows_zone(format: &str) -> bool {
    super::dates::letters(format).is_none_or(|all| all.contains(['z', 'K', 'o', 'O', 'U']))
}
