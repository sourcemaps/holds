//! A proof that's kept from an earlier call has to say what a new one would say, whatever has changed in between. (Only for the tests.)
//! `tests/stale.py` does the same with real projects in all languages.

use super::answer::Answer;
use super::between::Tests;
use super::check::{answers_with, in_parallel};
use super::form::{Block, End, Global, Kind, Place, Reg, Step, SymId, Text, Unit, Unread, Val, What, Who};
use super::gate::Ask;
use super::saved::Saved;
use super::words::Needs;
use super::look::{Bodies, Calls, Does, Gets, Look, Outside, Own, Passing, Runs};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Everything that's kept of a search counts as well, without any of it being searched anew, or dice could hide a fault.
fn lines(look: &Look, saved: &mut Saved) -> Vec<String> {
    saved.is_about_with(1, Tests::Never, None);
    answers_with(look, saved, None).iter().flat_map(Answer::lines).collect()
}

fn folder() -> Passing {
    Passing::new(&std::env::temp_dir().join("holds-tests"))
}

/// How many proofs lie there.
fn count(folder: &Path) -> usize {
    std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().path()).filter(|one| one.is_file()).map(|one| std::fs::read_to_string(one).unwrap().lines().filter(|one| !one.is_empty()).count()).sum()
}

/// `after` comes after `before`, or the other way round. The change has to make a difference, or this would show nothing.
fn matters(what: &str, before: &Look, after: &Look) {
    for (before, after) in [(before, after), (after, before)] {
        let folder = folder();
        let first = lines(before, &mut Saved::open(folder.0.clone()));
        let kept = lines(after, &mut Saved::open(folder.0.clone()));
        let fresh = lines(after, &mut Saved::default());
        assert_eq!(kept, fresh, "{what}");
        assert_ne!(first, fresh, "{what}: that changes nothing");
    }
}

fn look(source: &str) -> Look {
    let look = crate::lang::toy::look("main.toy", source);
    assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
    look
}

fn unit(look: &mut Look) -> &mut Unit {
    Arc::get_mut(&mut look.units[0]).unwrap()
}

/// The library's `clock` does this.
fn with_clock(source: &str, clock: Outside) -> Look {
    let mut look = look(source);
    Arc::make_mut(&mut look.outside).insert("clock".into(), clock);
    look
}

/// A language's library with two functions, `more() = 1` or another number, and `less()`, which gives the same.
struct Library {
    gives: u32,
    has_mark: bool,
}

impl Bodies for Library {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        ["more", "less"].contains(&name).then(|| {
            let mut look = crate::lang::toy::look("library.toy", &format!("fn {name}() = {}", self.gives));
            unit(&mut look).functions.iter_mut().for_each(|one| one.is_ours = false);
            look.units.remove(0)
        })
    }

    fn mark(&self) -> Option<u64> {
        self.has_mark.then_some(self.gives as u64)
    }
}

#[test]
fn what_it_calls() {
    let program = |days: &str, then: &str| look(&format!("fn {days}\nfn f(m: number 1..12) -> 1..12 = days({then})"));
    matters("the body", &program("days(month: number 1..12) = month", "m"), &program("days(month: number 1..12) = month + 1", "m"));
    matters("the limit", &program("days(month: number 1..12) = month", "m"), &program("days(month: number 1..11) = month", "m"));
    let mut hidden = program("days(month: number 1..12) = month", "m + 1");
    hidden.functions[1].hidden = Some("is generic".into());
    matters("what isn't there", &program("days(month: number 1..12) = month", "m + 1"), &hidden);
}

/// Whoever leans on a line leans on all bodies that have it, also on those that it never calls itself.
#[test]
fn another_body_of_the_same_function() {
    let program = |other: &str| {
        let mut look = look(&format!("fn g(n: number) -> 1..10 = if n == 0 then 1 else g(n - 1)\nfn h(n: number) = {other}\nfn f(n: number) -> 1..10 = g(n)"));
        look.functions[0].bodies.push("h".into());
        look
    };
    matters("another body", &program("5"), &program("99"));
}

/// The search for needs doesn't look into a body that somebody has described, but a proof may.
#[test]
fn a_body_that_is_also_described() {
    let program = |gives: u32| {
        let mut look = look(&format!("fn more() = {gives}\nfn f() -> 1..1 = more()"));
        unit(&mut look).functions[0].is_ours = false;
        look.functions.remove(0);
        Arc::make_mut(&mut look.outside).insert("more".into(), Outside { does: Does::Anything, ..Outside::quiet() });
        look
    };
    matters("a described body", &program(1), &program(2));
}

/// A proof has gone through a body and seen nothing in there. Then a list says something about it, or another thing.
#[test]
fn what_a_list_says() {
    let program = |word: &str| {
        // Nobody gets there, but only a proof sees that. And what `f` needs by its words is the same with each of the lists
        let mut look = look("fn more() = 1\nfn f(a: number) uses nothing = if a % 1000 == 1077 then print() else more()");
        unit(&mut look).functions[0].is_ours = false;
        look.functions.remove(0);
        look.listed = Arc::new([("more".into(), Needs::word(word).unwrap_or_default())].into_iter().collect());
        look
    };
    matters("a list", &program(""), &program("prints"));
}

/// If a start gets to a global, nobody knows what's in there at the beginning.
#[test]
fn what_a_start_gets_to() {
    let program = |start: &str| {
        let mut look = look(&format!("keep n = 0\nkeep y = {start}\nfn sets(a: number) = do keep n = a then 0\nfn f() uses nothing = if n == 0 then print() else 0"));
        unit(&mut look).begins.remove(0); // nobody sets `n` at the start
        look
    };
    matters("a start", &program("1"), &program("n + 1"));
}

#[test]
fn what_everybody_knows() {
    let some = |does| Outside { does, ..Outside::quiet() };
    let source = "keep n = 3\nfn sets() = do keep n = 4 then 0\nfn f(a: number) -> 1..1 = do keep n = 1 then do clock(a) then n";
    let staying = |does| {
        let mut look = with_clock(source, some(does));
        unit(&mut look).globals_stay = true;
        look
    };
    matters("the library", &staying(Does::Answers), &staying(Does::Anything));
}

/// Bodies that somebody can fetch. Without a mark, nobody can tell whether they're still the same.
#[test]
fn what_gets_fetched() {
    let program = |gives, has_mark| {
        let mut look = look("fn f() -> 1..1 = more()\nfn g() -> 1..1 = 1");
        look.bodies = Some(Arc::new(Library { gives, has_mark }));
        look
    };
    matters("a fetched body", &program(1, true), &program(2, true));
    matters("a fetched body", &program(1, false), &program(2, false));
    let folder = folder();
    for (has_mark, kept) in [(true, 2), (true, 2), (false, 2)] {
        lines(&program(1, has_mark), &mut Saved::open(folder.0.clone()));
        assert_eq!(count(&folder.0), kept, "{has_mark}");
    }
}

/// What others can fetch is nothing that this proof leans on.
#[test]
fn what_others_fetch() {
    struct ByName(u32, u64);
    impl Bodies for ByName {
        fn find(&self, name: &str) -> Option<Arc<Unit>> {
            Library { gives: self.0, has_mark: true }.find(name).filter(|_| name == "more")
        }

        fn mark(&self) -> Option<u64> {
            Some(1)
        }

        fn besides(&self) -> Option<Vec<(Text, u64)>> {
            Some(vec![("more".into(), u64::from(self.0)), ("less".into(), self.1)])
        }
    }
    let program = |gives, others| {
        let mut look = look("fn f() -> 1..1 = more()");
        look.bodies = Some(Arc::new(ByName(gives, others)));
        look
    };
    matters("a fetched body", &program(1, 1), &program(2, 1));
    let folder = folder();
    let kept = [(1, 1), (1, 2), (2, 2)].map(|one| {
        lines(&program(one.0, one.1), &mut Saved::open(folder.0.clone()));
        count(&folder.0)
    });
    assert_eq!(kept, [1, 1, 2]);
}

/// It calls itself, so a proof wants to know whether it can lean on what's said about it. Nobody can say anything about what was fetched, and that's no reason to give up.
#[test]
fn a_fetched_one_that_calls_itself() {
    struct Loop;
    impl Bodies for Loop {
        fn find(&self, name: &str) -> Option<Arc<Unit>> {
            let mut look = look("fn more(n: number) = if n == 0 then 1 else more(n - 1)");
            unit(&mut look).functions.iter_mut().for_each(|one| one.is_ours = false);
            (name == "more").then(|| look.units.remove(0))
        }
    }
    let mut look = look("fn f(n: number) -> 5..5 = if more(n) == 3 then 5 else 5");
    look.bodies = Some(Arc::new(Loop));
    let said = lines(&look, &mut Saved::default());
    assert!(said[0].contains("\"ok\""), "{said:?}");
}

/// There's nothing left of its library but `more`, and it only finds that out once somebody asks for `less`. `says_so`: the unit comes, and says that nobody could read it.
struct Broken {
    says_so: bool,
    has_failed: AtomicBool,
}

impl Bodies for Broken {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        if name == "more" {
            return Library { gives: 1, has_mark: true }.find(name);
        }
        if self.says_so {
            return (name == "less").then(|| Arc::new(Unit { unread: Some(Unread { file: "library.toy".into(), why: "it's gone".into() }), ..Unit::default() }));
        }
        self.has_failed.store(true, Ordering::Relaxed);
        None
    }

    fn mark(&self) -> Option<u64> {
        (!self.has_failed.load(Ordering::Relaxed)).then_some(1)
    }
}

/// The next time, somebody may be able to read it. What nobody could say without it mustn't stay until then.
#[test]
fn a_library_that_nobody_could_read() {
    let program = |bodies: Arc<dyn Bodies>| {
        let mut look = look("fn f() -> 1..1 = if more() == 1 then less() else 1");
        look.bodies = Some(bodies);
        look
    };
    let later = program(Arc::new(Library { gives: 1, has_mark: true }));
    for says_so in [true, false] {
        let folder = folder();
        let first = lines(&program(Arc::new(Broken { says_so, has_failed: AtomicBool::new(false) })), &mut Saved::open(folder.0.clone()));
        let fresh = lines(&later, &mut Saved::default());
        assert_ne!(first, fresh);
        assert_eq!(lines(&later, &mut Saved::open(folder.0.clone())), fresh, "{says_so}");
    }
}

/// What has nothing to do with a proof doesn't make anybody do it again.
#[test]
fn others_change() {
    let program = |other: &str| look(&format!("fn half(n: number) -> 0..5 = if n < 10 then n / 2 else 0\nfn f(n: number) -> 0..5 = half(n)\nfn other() -> 1..1 = {other}"));
    let folder = folder();
    let kept = |look: &Look| {
        lines(look, &mut Saved::open(folder.0.clone()));
        count(&folder.0)
    };
    assert_eq!([kept(&program("1")), kept(&program("1")), kept(&program("2 - 1")), kept(&program("1"))], [3, 3, 4, 4]);
    let mut settings = program("1");
    (settings.is_safe, settings.numbers_stay_numbers, settings.tables_are_open) = (true, true, true);
    Arc::make_mut(&mut settings.outside).insert("more".into(), Outside::quiet());
    // Another file that comes first gives other numbers to everybody
    let mut others = program("1");
    others.units.insert(0, crate::lang::toy::look("other.toy", "fn first(a: number) = a\nfn second(a: number) = first(a)").units.remove(0));
    assert_eq!([kept(&settings), kept(&others)], [4, 4]);
}

/// Half of a line, or another byte in it: then it counts as if it weren't there.
#[test]
fn damaged_files() {
    let program = look("fn f(n: number) -> 0..5 = if n < 10 then n / 2 else 0\nfn g(n: number) -> 0..1 = f(n)");
    let folder = folder();
    let fresh = lines(&program, &mut Saved::open(folder.0.clone()));
    let file = std::fs::read_dir(&folder.0).unwrap().map(|one| one.unwrap().path()).find(|one| one.to_string_lossy().contains("proofs-")).unwrap();
    let whole = std::fs::read(&file).unwrap();
    for at in 0..whole.len() {
        for change in [|text: &mut Vec<u8>, at: usize| text.truncate(at), |text: &mut Vec<u8>, at: usize| text[at] ^= 1, |text: &mut Vec<u8>, at: usize| text[at] = 0xff] {
            let mut text = whole.clone();
            change(&mut text, at);
            std::fs::write(&file, text).unwrap();
            assert_eq!(lines(&program, &mut Saved::open(folder.0.clone())), fresh, "{at}");
        }
    }
}

struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % below
    }

    fn is(&mut self, one_in: usize) -> bool {
        self.next(one_in) == 0
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.next(all.len())]
    }
}

/// Everything that can change on its own.
#[derive(Clone, Debug)]
struct State {
    functions: Vec<Shape>,
    keeps: [usize; 2],
    settings: [bool; 6],
    clock: Outside,
    /// What `more()` gives, and where it comes from: nowhere, a body of the library in the units, one that's described as well, or one that gets fetched.
    more: (u32, usize),
    /// It stands in front of all others, so they get other numbers.
    is_other_first: bool,
    /// Nobody sets `a` at the start.
    is_plain: bool,
}

#[derive(Clone, Debug)]
struct Shape {
    limit: usize,
    gives: usize,
    uses: usize,
    body: usize,
    /// The function that it calls, and a number that stands in there.
    calls: usize,
    number: usize,
    /// It counts as another body of the first one.
    is_body_of_first: bool,
    is_hidden: bool,
    is_named: bool,
}

const LIMITS: [&str; 3] = ["", " 1..12", " if (n < 9)"];
const GIVES: [&str; 5] = ["", " -> 0..9", " -> 1..40", " -> 3..3", " -> if (gives < 20)"];
const USES: [&str; 3] = ["", " uses nothing", " uses clock"];
const BODIES: [&str; 20] = [
    "NUM", "n", "n + NUM", "FUN(n)", "FUN(NUM)", "if n < 5 then FUN(n) else NUM", "a", "do keep a = NUM then a", "do clock() then b", "more()",
    "if a == 0 then print() else NUM", "do each(FUN) then NUM", "if n == 0 then NUM else FUN(n - 1)", "do keep b = n then do FUN(NUM) then b", "clock()",
    "do print() then FUN(n)", "if n < NUM then n else more()", "do tries(FUN) then a", "do keep a = NUM then do clock() then a", "if a == NUM then more() else 1",
];
const KEEPS: [&str; 5] = ["0", "3", "a + 1", "clock()", "more()"];

impl State {
    fn new(dice: &mut Dice) -> Self {
        let mut state = State { functions: vec![], keeps: [0, 1], settings: [false; 6], clock: Outside::quiet(), more: (1, 0), is_other_first: false, is_plain: false };
        for _ in 0..2 + dice.next(3) {
            state.functions.push(Shape { limit: 0, gives: 0, uses: 0, body: 0, calls: 0, number: 1, is_body_of_first: false, is_hidden: false, is_named: false });
        }
        // With one of everything at once, nobody would be sure of anything, and then a change makes no difference
        for _ in 0..4 + dice.next(20) {
            state.change(dice);
        }
        state
    }

    fn change(&mut self, dice: &mut Dice) {
        let count = self.functions.len();
        let one = dice.next(count);
        let one = &mut self.functions[one];
        match dice.next(23) {
            0 => one.limit = dice.next(LIMITS.len()),
            1 | 2 => one.gives = dice.next(GIVES.len()),
            3 => one.uses = dice.next(USES.len()),
            4..=8 => one.body = dice.next(BODIES.len()),
            9 | 10 => one.calls = dice.next(count),
            21 => self.is_plain ^= true,
            11 | 12 => one.number = dice.of(&[0, 1, 3, 4, 12, 13, 30]),
            13 => one.is_body_of_first ^= dice.is(2),
            14 => one.is_hidden ^= dice.is(2),
            15 => one.is_named ^= true,
            16 => self.keeps[dice.next(2)] = dice.next(KEEPS.len()),
            17 | 18 => self.settings[dice.next(6)] ^= true,
            19 => {
                let does = [Does::Anything, Does::Answers, Does::Nothing, Does::Crashes, Does::Ends, Does::Room { size: 0, is_zero: true, may_fail: false }];
                let does = does[dice.next(does.len())].clone();
                self.clock = Outside { does, needs: Needs::word(dice.of(&["clock", "waits", "nothing"])).unwrap_or_default(), calls: if dice.is(4) { Calls::Now } else { Calls::Nobody }, waits: dice.is(4), open: dice.is(5).then(|| "nobody knows".into()), does_no_more: dice.is(3), ..Outside::quiet() };
            }
            20 => self.more = (dice.of(&[1, 3, 50]), dice.next(5)),
            _ => self.is_other_first ^= true,
        }
    }

    fn look(&self) -> Look {
        let mut source = format!("keep a = 0\nkeep b = {}\n", KEEPS[self.keeps[1]]);
        if KEEPS[self.keeps[0]] == "3" {
            source = source.replace("keep a = 0", "keep a = 3");
        }
        // Whoever gives a box would have to stand above, but nobody here does
        for (at, one) in self.functions.iter().enumerate() {
            let body = BODIES[one.body].replace("NUM", &one.number.to_string()).replace("FUN", &format!("f{}", one.calls));
            source += &format!("fn f{at}(n: number{}){}{} = {body}\n", LIMITS[one.limit], GIVES[one.gives], USES[one.uses]);
        }
        let has_body = matches!(self.more.1, 1 | 2);
        if has_body {
            source += &format!("fn more() = {}\n", self.more.0);
        }
        let mut look = look(&source);
        let first = look.functions.iter().position(|one| one.name == "f0").unwrap();
        if has_body {
            look.functions.pop();
            unit(&mut look).functions.iter_mut().last().unwrap().is_ours = false;
        }
        for (at, one) in self.functions.iter().enumerate().skip(1) {
            if one.is_body_of_first {
                look.functions[first].bodies.push(format!("f{at}").into());
            }
            look.functions[first + at].hidden = one.is_hidden.then(|| "is generic".into());
        }
        // The text names somebody that the compiled function doesn't
        let mut text = (*look.sources[0]).clone();
        text.words.extend(self.functions.iter().zip(3..).filter(|one| one.0.is_named).map(|one| ("f0".into(), one.1)));
        look.sources[0] = Arc::new(text);
        let of_unit = unit(&mut look);
        if self.is_plain && KEEPS[self.keeps[0]] == "0" {
            of_unit.begins.remove(0);
        }
        [of_unit.globals_stay, of_unit.shows_unset, of_unit.raw_addresses, look.is_safe, look.numbers_stay_numbers, look.tables_are_open] = self.settings;
        let outside = Arc::make_mut(&mut look.outside);
        outside.insert("clock".into(), self.clock.clone());
        if self.more.1 >= 2 && self.more.1 != 3 {
            outside.insert("more".into(), Outside { does: Does::Anything, ..Outside::quiet() });
        }
        if self.more.1 >= 3 {
            look.bodies = Some(Arc::new(Library { gives: self.more.0, has_mark: true }));
        }
        if self.is_other_first {
            look.units.insert(0, crate::lang::toy::look("other.toy", "keep z = 1\nfn other(n: number) = n\nfn others(n: number) = other(n)").units.remove(0));
        }
        look
    }
}

/// Random programs, and one change after the other. `HOLDS_SEED=5` begins elsewhere, `HOLDS_ROUNDS=5000` does more of them.
#[test]
fn whatever_changes() {
    let number = |name: &str, usual: u64| std::env::var(name).ok().and_then(|one| one.parse().ok()).unwrap_or(usual);
    let (seed, rounds) = (number("HOLDS_SEED", 1), number("HOLDS_ROUNDS", 60));
    let all: Vec<u64> = (0..rounds).collect();
    let found = in_parallel(&all, |round| {
        let mut dice = Dice((seed * 1_000_003 + round) | 1 << 40);
        let folder = folder();
        let mut state = State::new(&mut dice);
        let (mut before, mut changed, mut kept): (Vec<String>, _, _) = (vec![], 0, 0);
        for step in 0..8 {
            let look = state.look();
            let old = if step == 0 { 0 } else { count(&folder.0) };
            let found = lines(&look, &mut Saved::open(folder.0.clone()));
            let fresh = lines(&look, &mut Saved::default());
            if found != fresh {
                let (one, other) = std::iter::zip(&found, &fresh).find(|one| one.0 != one.1).unwrap();
                return Err(format!("seed {seed}, round {round}, step {step}:\n  kept  {one}\n  fresh {other}\n  {state:?}"));
            }
            kept += (count(&folder.0) == old) as usize;
            changed += (before != fresh) as usize;
            before = fresh;
            state.change(&mut dice);
        }
        Ok((changed, kept))
    });
    let wrong: Vec<String> = found.iter().filter_map(|one| one.clone().err()).collect();
    let (changed, kept) = found.iter().flatten().fold((0, 0), |all, one| (all.0 + one.0, all.1 + one.1));
    eprintln!("{} of {rounds} are wrong. {changed} changes made a difference, and after {kept} nothing had to be proven again", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("\n"));
    assert!(changed > rounds as usize && kept > rounds as usize / 2, "that shows nothing");
}

// ---- what the search has asked (`gate.rs`) ----

/// `f` is the one that somebody asks about. All the others get their code from here, and the toy language only says which functions there are.
struct Made(Look);

fn load(to: u32, name: SymId) -> What {
    What::Load { to: reg(to), kind: Kind::Address, at: Val::Sym(name, 0), null_crashes: false, is_head: false }
}

fn reg(at: u32) -> Reg {
    Reg::after(at)
}

fn calls(to: Option<u32>, who: Who, args: Vec<Val>) -> What {
    What::Call { to: to.map(reg), kind: if to.is_some() { Kind::Address } else { Kind::Nothing }, who, args: args.into_iter().map(|one| (one, Kind::Address)).collect(), if_crash: None }
}

fn called(at: u32) -> Who {
    Who::Value(Val::Reg(reg(at)))
}

impl Made {
    fn new(source: &str) -> Made {
        Made(look(source))
    }

    fn name(&mut self, name: &str) -> SymId {
        unit(&mut self.0).symbol(name)
    }

    /// This function gets so many addresses, and does that.
    fn does(mut self, name: &str, params: u32, steps: impl FnOnce(&mut Unit) -> Vec<What>, gives: Option<Val>) -> Self {
        let unit = unit(&mut self.0);
        let steps = steps(unit).into_iter().map(|what| Step { place: Place { file: 0, line: 1 }, what }).collect();
        let symbol = unit.symbol(name);
        let one = unit.functions.iter_mut().find(|one| one.symbol == symbol).unwrap();
        (one.params, one.registers, one.inputs) = ((0..params).map(|at| (reg(at), Kind::Address)).collect(), 9, Ok(vec![]));
        one.blocks = vec![Block { params: vec![], steps, end: End::Give(Some(gives.unwrap_or(Val::Num(1, 32)))) }].into();
        self
    }

    /// Without `has`, a number lies in a constant, and nobody knows what lies in any other.
    fn global(mut self, name: &str, is_constant: bool, has: Option<&str>) -> Self {
        let has = has.map(|one| Val::Sym(self.name(one), 0)).or(is_constant.then_some(Val::Num(50_000, 64)));
        let unit = unit(&mut self.0);
        let symbol = unit.symbol(name);
        unit.add_global(Global { symbol, size: 8, align: 8, parts: has.into_iter().map(|one| (0, one, Kind::Address)).collect(), is_constant, may_get_code: true, place: Place::default() });
        self
    }

    fn is_library(mut self, name: &str) -> Self {
        let unit = unit(&mut self.0);
        let symbol = unit.symbol(name);
        unit.functions.iter_mut().filter(|one| one.symbol == symbol).for_each(|one| one.is_ours = false);
        self.0.functions.retain(|one| one.name != name);
        self
    }

    fn says(mut self, name: &str, what: Outside) -> Self {
        Arc::make_mut(&mut self.0.outside).insert(name.into(), what);
        self
    }

    fn with_own(mut self, library: Made) -> Self {
        self.0.own = Some(Arc::new(Own { units: library.0.units, ..Own::default() }));
        self
    }
}

/// Two programs that only one kind of question tells apart. What's kept has to say the same as from nothing, one way and the other. And without that kind, it has to be wrong one way at least: then the question is needed, and this test
/// would notice if nobody asked it.
fn only(ask: Ask, both: [Made; 2]) {
    let [one, other] = both;
    let mut is_noticed = false;
    for (before, after) in [(&one.0, &other.0), (&other.0, &one.0)] {
        let fresh = lines(after, &mut Saved::default());
        assert_ne!(lines(before, &mut Saved::default()), fresh, "{ask:?}: that changes nothing");
        for forgets in [None, Some(ask)] {
            let folder = folder();
            let run = |look: &Look| {
                let mut saved = Saved::open(folder.0.clone());
                saved.is_about_with(1, Tests::Never, forgets);
                let said = answers_with(look, &mut saved, None).iter().flat_map(Answer::lines).collect::<Vec<_>>();
                assert!(saved.search().unwrap().size() > 0, "{ask:?}: nothing gets kept");
                said
            };
            run(before);
            let kept = run(after);
            match forgets {
                None => assert_eq!(kept, fresh, "{ask:?}"),
                Some(_) => is_noticed |= kept != fresh,
            }
        }
    }
    assert!(is_noticed, "{ask:?}: nobody notices if that isn't asked");
}

/// `h` is harmless, and `any` is a place where anybody may put a function. Whoever calls what lies there is open.
const TWO: &str = "fn h() = 1\nfn g() = 1\nfn f() uses nothing = 1";

#[test]
fn the_code_itself() {
    let of = |from: &'static str| Made::new(TWO).global("table", true, Some("h")).global("any", false, None).does("f", 0, |unit| vec![load(0, unit.symbol(from)), calls(None, called(0), vec![])], None);
    only(Ask::Body, [of("table"), of("any")]);
}

/// A table with functions counts if it goes to another function of the project, and not if it goes to the library's. `g` hands it on to one that calls what's in there, so what `g` does is the same, whoever it belongs to.
#[test]
fn whose_function_it_is() {
    let of = |is_library: bool| {
        let mut all = Made::new("fn h() = 1\nfn last() = 1\nfn g() = 1\nfn f() uses nothing = 1").global("table", true, Some("h"));
        all = all.does("last", 1, |_| vec![What::Load { to: reg(1), kind: Kind::Address, at: Val::Reg(reg(0)), null_crashes: false, is_head: false }, calls(None, called(1), vec![])], None).is_library("last");
        all = all.does("g", 1, |unit| vec![calls(None, Who::Known(unit.symbol("last")), vec![Val::Reg(reg(0))])], None);
        all = all.does("f", 0, |unit| vec![calls(None, Who::Known(unit.symbol("g")), vec![Val::Sym(unit.symbol("table"), 0)])], None);
        all.0.tables_are_open = true;
        all.0.functions.retain(|one| one.name != "g");
        if is_library { all.is_library("g") } else { all }
    };
    only(Ask::Face, [of(true), of(false)]);
}

/// The library calls what lies there. That's fine if nobody ever exchanges it.
#[test]
fn what_kind_of_place_it_is() {
    let of = |is_steady: bool| {
        let mut all = Made::new(TWO).global("place", false, None).does("f", 0, |unit| vec![load(0, unit.symbol("place")), calls(None, Who::Known(unit.symbol("each")), vec![Val::Reg(reg(0))])], None);
        let place = all.name("place");
        unit(&mut all.0).steady.extend(is_steady.then_some(place));
        all
    };
    only(Ask::Manner, [of(true), of(false)]);
}

#[test]
fn what_lies_in_a_constant() {
    let of = |has: Option<&str>| Made::new(TWO).global("table", true, has).does("f", 0, |unit| vec![load(0, unit.symbol("table")), calls(None, called(0), vec![])], None);
    only(Ask::Parts, [of(Some("h")), of(None)]);
}

/// Nobody has said what becomes of a function that's handed to it.
#[test]
fn what_the_table_says() {
    let of = |code_is_open: bool| {
        let all = Made::new(TWO).says("takes", Outside { does: Does::Anything, code_is_open, ..Outside::quiet() });
        all.does("f", 0, |unit| vec![calls(None, Who::Known(unit.symbol("takes")), vec![Val::Sym(unit.symbol("h"), 0)])], None)
    };
    only(Ask::Outside, [of(true), of(false)]);
}

/// It calls what it's handed with a global that only the table's line names. `k` calls what lies in there. That's one without a body, as in Rust: nobody mentions it, so the search wouldn't know that it has to look at it first.
#[test]
fn a_global_that_only_the_table_names() {
    let of = |is_there: bool| {
        let all = Made::new("fn k() = 1\nfn f() uses nothing = 1").says("harmless", Outside::quiet()).says("lends", Outside { calls: Calls::Now, runs: Runs::Inputs(&[0], &[Gets::Own("own")]), does: Does::Anything, ..Outside::quiet() });
        let all = all.does("k", 1, |_| vec![What::Load { to: reg(1), kind: Kind::Address, at: Val::Reg(reg(0)), null_crashes: false, is_head: false }, calls(None, called(1), vec![])], None);
        let all = all.does("f", 0, |unit| vec![calls(None, Who::Known(unit.symbol("lends")), vec![Val::Sym(unit.symbol("k"), 0)])], None);
        if is_there { all.global("own", true, Some("harmless")) } else { all }
    };
    only(Ask::Named, [of(true), of(false)]);
}

/// It calls what `g` gives.
#[test]
fn what_came_out_for_another_one() {
    let of = |from: &'static str| {
        let all = Made::new(TWO).global("table", true, Some("h")).global("any", false, None).does("g", 0, |unit| vec![load(0, unit.symbol(from))], Some(Val::Reg(reg(0))));
        all.does("f", 0, |unit| vec![calls(Some(0), Who::Known(unit.symbol("g")), vec![]), calls(None, called(0), vec![])], None)
    };
    only(Ask::Result, [of("table"), of("any")]);
}

fn nobody_has_looked() -> Outside {
    Outside { open: Some("nobody has looked".into()), ..Outside::quiet() }
}

/// On the second way (that's why there's `plus`), the words still count for everybody whom somebody without a body calls: `k`, and so what they say about `calm`.
#[test]
fn what_came_out_by_the_tables_words() {
    let of = |is_open: bool| {
        let all = Made::new("fn k() = calm()\nfn f() uses nothing = plus(3) + each(k)").with_own(Made::new("fn plus(n: number) = n + 1\nfn calm() = 1").is_library("plus").is_library("calm"));
        all.says("plus", nobody_has_looked()).says("calm", if is_open { nobody_has_looked() } else { Outside::quiet() })
    };
    only(Ask::Words, [of(true), of(false)]);
}

/// The table says that `t` does nothing. Its code calls what it's handed with something strange, and if that's all, the code counts. But if it also calls somebody whom nobody knows, it says too little, and then the words do.
#[test]
fn whether_its_own_code_says_enough() {
    let of = |is_open: bool| {
        let library = Made::new("fn plus(n: number) = n + 1\nfn t() = 1").global("any", false, None);
        let library = library.does("t", 1, |unit| {
            let strange = is_open.then(|| calls(None, Who::Known(unit.symbol("strange")), vec![]));
            [load(1, unit.symbol("any")), calls(None, called(0), vec![Val::Reg(reg(1))])].into_iter().chain(strange).collect()
        }, None);
        // It's called out of a table, or its code would go into `f`
        let all = Made::new("fn k() = 1\nfn f() uses nothing = 1").global("table", true, Some("t")).does("k", 1, |_| vec![calls(None, called(0), vec![])], None);
        let all = all.does("f", 0, |unit| vec![load(0, unit.symbol("table")), calls(None, called(0), vec![Val::Sym(unit.symbol("k"), 0)]), calls(Some(1), Who::Known(unit.symbol("plus")), vec![Val::Num(3, 64)])], None);
        all.with_own(library.is_library("plus").is_library("t")).says("plus", nobody_has_looked()).says("t", Outside::quiet())
    };
    only(Ask::Told, [of(true), of(false)]);
}
