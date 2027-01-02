//! What people have said about their functions, by the functions that the compiler has made: which numbers go in, and which come out.

use super::form::{Block, Function, Is, SymId, Text, Type, What, Who};
use super::needs::{vals_at_end, vals_of};
use super::program::{Fun, Glob, Names, Program, Target, function, names_in};
use super::view::{Body, Content};
use super::work;
use super::look::{Does, Fits, Listed, On, Outside, Source};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, Mutex};

/// How to find out whether something fits.
#[derive(Clone, Debug)]
pub enum Test {
    /// (from and to, does the number have a sign)
    Ranges(Vec<(i128, i128)>, bool),
    /// This function says it.
    Asks(Fun),
    Unknown(Text),
}

#[derive(Clone, Debug)]
pub struct Rule {
    /// Its place in `Listed::limits`.
    pub limit: usize,
    pub test: Test,
}

#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Its place in `Look::functions`.
    pub listed: usize,
    /// For each: which input it's about.
    pub inputs: Vec<(usize, Rule)>,
    pub answers: Vec<Rule>,
}

/// Which functions of the list stand around a line? For each file: first line, last line, the last line of all up to here, and which one it is.
#[derive(Default)]
pub struct Places(FxHashMap<Text, Vec<(u32, u32, u32, usize)>>);

impl Places {
    fn new(listed: &[Listed]) -> Self {
        let mut all: FxHashMap<Text, Vec<(u32, u32, u32, usize)>> = FxHashMap::default();
        listed.iter().enumerate().for_each(|(at, one)| all.entry(one.file.clone()).or_default().push((one.first, one.last, 0, at)));
        for here in all.values_mut() {
            here.sort_unstable();
            here.iter_mut().fold(0, |most, one| {
                one.2 = one.1.max(most);
                one.2
            });
        }
        Places(all)
    }

    pub fn around(&self, file: &str, line: u32) -> Vec<usize> {
        let here = self.0.get(file).map_or(&[][..], |all| all);
        let begun = &here[..here.partition_point(|one| one.0 <= line)];
        let mut found: Vec<usize> = begun.iter().rev().take_while(|one| one.2 >= line).filter(|one| one.1 >= line).map(|one| one.3).collect();
        found.sort_unstable();
        found
    }

    /// More than one can stand in the same line, such as a constant and a function.
    pub fn innermost(&self, listed: &[Listed], file: &str, line: u32) -> Vec<usize> {
        let size = |one: &usize| listed[*one].last - listed[*one].first;
        let mut around = self.around(file, line);
        let least = around.iter().map(size).min();
        around.retain(|one| Some(size(one)) == least);
        around
    }
}

#[derive(Default)]
pub struct Book {
    pub places: Places,
    pub rules: FxHashMap<Fun, Arc<Rules>>,
    /// The bodies of each function in the list, and the closures in them.
    pub bodies: Vec<Vec<Fun>>,
    pub inner: Vec<Vec<Fun>>,
    /// Closures that a constant gives away. Whoever calls them from there answers for that, but some are right whatever they get.
    pub lying: Vec<Vec<Fun>>,
    /// To which function of the list each body and each closure belongs.
    owner: FxHashMap<Fun, usize>,
    /// (a function of the list, one with limits that its text names)
    names: FxHashSet<(usize, usize)>,
    is_naming: Vec<bool>,
    /// Why the bodies aren't all that there is to a function. Then nothing about it can be fine.
    pub not_all: Vec<Option<Text>>,
    /// Those that are more than their bodies show, such as generic ones: the bodies may call what only the caller has named.
    is_hidden: Vec<bool>,
    /// For the bodies of those: the functions with limits that they only call because somebody has handed them over as a type.
    pub told: FxHashMap<Fun, Vec<usize>>,
    /// Which functions of the project somebody can get to from there, without going through another one of the project.
    reached: Mutex<FxHashMap<Target, Arc<Vec<Fun>>>>,
    behind: Mutex<FxHashMap<Target, Arc<(bool, Vec<Fun>)>>>,
}

/// A place where a function is mentioned that has something to say about its inputs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Site {
    pub line: u32,
    /// The place in `Look::functions` of the one that's mentioned.
    pub listed: usize,
    /// It's called right there, and not handed to somebody else.
    pub is_call: bool,
}

/// Names, and who answers for which function.
pub trait Owners: Names {
    fn is_owned(&self, one: Fun) -> bool;
    fn rules(&self, one: Fun) -> Option<&Arc<Rules>>;
    /// See `Book::told`.
    fn told(&self, one: Fun) -> Option<&Vec<usize>>;
    /// See the function of the same name.
    fn reached(&self, one: Target) -> Arc<Vec<Fun>>;
}

/// The program with what stands in the book about it.
struct Known<'a>(&'a Program, &'a Book);

impl Names for Known<'_> {
    fn function(&self, one: Fun) -> Body {
        self.0.function(one)
    }

    fn global(&self, one: Glob) -> Content {
        self.0.global(one)
    }

    fn target(&self, unit: u32, name: SymId) -> Target {
        self.0.target(unit, name)
    }

    fn outside(&self, name: &Text) -> Option<&Outside> {
        self.0.outside(name)
    }
}

impl Owners for Known<'_> {
    fn is_owned(&self, one: Fun) -> bool {
        self.1.is_owned(one)
    }

    fn rules(&self, one: Fun) -> Option<&Arc<Rules>> {
        self.1.rules.get(&one)
    }

    fn told(&self, one: Fun) -> Option<&Vec<usize>> {
        self.1.told.get(&one)
    }

    fn reached(&self, one: Target) -> Arc<Vec<Fun>> {
        self.1.reached(self.0, one)
    }
}

impl Book {
    pub fn new(program: &Program, listed: &[Listed], sources: &[Arc<Source>]) -> Self {
        let units = program.units();
        // Two files can have different functions with the same name, if nobody else sees them. So the file has to fit, too
        let mut by_name: FxHashMap<&Text, Vec<Fun>> = FxHashMap::default();
        for (number, unit) in units.iter().enumerate() {
            for (at, one) in unit.functions.iter().enumerate().filter(|one| one.1.is_ours) {
                by_name.entry(unit.name(one.symbol)).or_default().push(Fun(number as u32, at as u32));
            }
        }
        let place = |one: Fun| {
            let unit = &units[one.0 as usize];
            let place = function(unit, one).place;
            (unit.files[place.file as usize].clone(), place.line)
        };
        let mut book = Book { places: Places::new(listed), ..Book::default() };
        let mut has_name: FxHashSet<Fun> = FxHashSet::default();
        for one in listed {
            let mut bodies = vec![];
            book.not_all.push(one.hidden.clone());
            for name in &one.bodies {
                let all = by_name.get(name).map_or(&[][..], |all| all);
                if all.is_empty() {
                    book.not_all.last_mut().unwrap().get_or_insert_with(|| "has a body that nobody can find".into());
                }
                let here: Vec<Fun> = all.iter().copied().filter(|fun| place(*fun).0 == one.file).collect();
                bodies.extend(if here.is_empty() { all.to_vec() } else { here });
            }
            has_name.extend(&bodies);
            book.bodies.push(bodies);
        }
        // What has no name belongs to the innermost function around it
        (book.inner, book.lying) = (vec![vec![]; listed.len()], vec![vec![]; listed.len()]);
        for (number, unit) in units.iter().enumerate() {
            for at in 0..unit.functions.len() {
                let fun = Fun(number as u32, at as u32);
                if !unit.functions[at].is_ours || has_name.contains(&fun) {
                    continue;
                }
                let (file, line) = place(fun);
                book.places.innermost(listed, &file, line).into_iter().for_each(|one| book.inner[one].push(fun));
            }
        }
        for (at, one) in listed.iter().enumerate().filter(|one| !one.1.limits.is_empty()) {
            for &fun in &book.bodies[at] {
                let rules = rules(program, at, one, fun);
                book.rules.insert(fun, Arc::new(rules));
            }
        }
        for (at, all) in book.bodies.iter().enumerate().chain(book.inner.iter().enumerate()) {
            all.iter().for_each(|one| _ = book.owner.entry(*one).or_insert(at));
        }
        book.part_values(program, listed);
        listed.iter().enumerate().filter(|one| one.1.is_value).for_each(|one| book.give_value(program, listed, one.0));
        for (_, not_all) in std::iter::zip(&book.bodies, &mut book.not_all).filter(|one| one.0.is_empty()) {
            not_all.get_or_insert_with(|| "nobody can see its body".into());
        }
        book.is_hidden = listed.iter().map(|one| one.hidden.is_some()).collect();
        let mut limited: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
        listed.iter().enumerate().filter(|one| !one.1.limits.is_empty()).for_each(|(at, one)| limited.entry(one.last_name()).or_default().push(at));
        for source in sources {
            for (word, line) in &source.words {
                let Some(meant) = limited.get(&**word) else { continue };
                let around = book.places.around(&source.file, *line);
                // If somebody else stands beside a generic one in this line, it may be that one's word
                let is_inside = |a: &Listed, b: &Listed| a.first >= b.first && a.last <= b.last;
                let is_beside = |a: &Listed, b: &Listed| a.name != b.name && is_inside(a, b) == is_inside(b, a);
                let is_whose = |at: &usize| listed[*at].hidden.is_none() || !around.iter().any(|other| is_beside(&listed[*at], &listed[*other]));
                book.names.extend(around.iter().copied().filter(is_whose).flat_map(|one| meant.iter().map(move |other| (one, *other))));
            }
        }
        book.is_naming = vec![false; listed.len()];
        book.names.iter().filter(|one| one.0 != one.1).for_each(|one| book.is_naming[one.0] = true);
        book.find_told(program);
        book
    }

    /// Several constants in one line: only the name can tell whose closure it is. If it doesn't, nobody gets it, and then each of them is unsure.
    fn part_values(&mut self, program: &Program, listed: &[Listed]) {
        let mut around: FxHashMap<Fun, Vec<usize>> = FxHashMap::default();
        for (at, _) in listed.iter().enumerate().filter(|one| one.1.is_value) {
            self.inner[at].iter().for_each(|one| around.entry(*one).or_default().push(at));
        }
        for (one, values) in around.into_iter().filter(|one| one.1.len() > 1) {
            let unit = program.unit(one.0);
            let path = program.shown(unit.name(function(&unit, one).symbol));
            let named: Vec<usize> = values.iter().copied().filter(|at| path.split("::").any(|part| part == listed[*at].last_name())).collect();
            let whose = if let [at] = named[..] { Some(at) } else { None };
            values.iter().filter(|at| Some(**at) != whose).for_each(|at| self.inner[*at].retain(|other| *other != one));
            if self.owner.get(&one).is_some_and(|owner| values.contains(owner)) {
                match whose {
                    Some(at) => self.owner.insert(one, at),
                    None => self.owner.remove(&one),
                };
            }
        }
    }

    /// The code of a constant: its bodies, closures without inputs, and what these lead to. Others that stand there only lie in it, and whoever calls them answers for that.
    fn give_value(&mut self, program: &Program, listed: &[Listed], at: usize) {
        let is_others = |one: &Fun| self.owners(*one).any(|other| !listed[other].is_value && self.near(program, other).contains(one));
        let mine: Vec<Fun> = self.inner[at].iter().copied().filter(|one| !is_others(one)).collect();
        let gets_nothing = |one: &Fun| {
            let unit = program.unit(one.0);
            function(&unit, *one).inputs.as_ref().is_ok_and(|all| all.iter().all(|one| unit.is_empty(one.ty)))
        };
        let mut begin: Vec<Fun> = mine.iter().copied().filter(gets_nothing).collect();
        let all = begin.clone();
        begin.retain(|one| !all.iter().any(|other| other != one && self.led_to(program, at, vec![*other]).contains(one)));
        self.bodies[at].extend(begin);
        let inside = self.led_to(program, at, self.bodies[at].clone());
        if mine.is_empty() {
            self.inner[at].clear();
            return;
        }
        for one in mine {
            self.inner.iter_mut().for_each(|all| all.retain(|other| *other != one));
            if inside.contains(&one) {
                self.owner.insert(one, at);
            } else {
                self.owner.remove(&one);
                self.lying[at].push(one);
            }
        }
        self.inner[at] = inside.into_iter().filter(|one| !self.bodies[at].contains(one)).collect();
        self.inner[at].sort_unstable();
        self.reached.lock().unwrap().clear(); // that goes up to the next one that belongs to somebody
    }

    /// Whoever calls one that's told may only be told itself, so this goes on until nothing new comes up.
    fn find_told(&mut self, program: &Program) {
        let hidden: Vec<Fun> = self.owner.iter().filter(|one| self.is_hidden[*one.1]).map(|one| *one.0).collect();
        let mut is_new = !self.rules.is_empty();
        while std::mem::take(&mut is_new) {
            for &fun in &hidden {
                // It may give back a closure that it never mentions, because only the type shows which one that is
                let inner = &self.inner[self.owner[&fun]];
                let inner = inner.iter().filter(|one| one.0 == fun.0 && !inner.contains(&fun)).flat_map(|one| self.told.get(one)).flatten().copied();
                let mut told: Vec<usize> = self.sites(program, fun).iter().map(|one| one.listed).filter(|one| self.is_only_told(fun, *one)).chain(inner).collect();
                told.sort_unstable();
                told.dedup();
                if !told.is_empty() && self.told.get(&fun) != Some(&told) {
                    self.told.insert(fun, told);
                    is_new = true;
                }
            }
        }
    }

    /// Everything that says something about this one.
    pub fn all_of(&self, at: usize) -> impl Iterator<Item = Fun> + '_ {
        [&self.bodies[at], &self.inner[at], &self.lying[at]].into_iter().flatten().copied()
    }

    pub fn is_owned(&self, fun: Fun) -> bool {
        self.owner.contains_key(&fun)
    }

    /// Does its text name a function with limits?
    pub fn names_some(&self, at: usize) -> bool {
        self.is_naming[at]
    }

    /// Does this function call the other one only because somebody has handed it over as a type? Its text would name it otherwise.
    pub fn is_only_told(&self, caller: Fun, called: usize) -> bool {
        self.owner.get(&caller).is_some_and(|one| self.is_hidden[*one] && !self.names.contains(&(*one, called)))
    }

    /// The closures in generic functions that have only been told to call this one.
    pub fn told_closures(&self, called: usize) -> impl Iterator<Item = Fun> + '_ {
        self.told.iter().filter(move |one| one.1.contains(&called) && self.inner[self.owner[one.0]].contains(one.0)).map(|one| *one.0)
    }

    /// The functions that say whether something fits.
    pub fn helpers_of(&self, at: usize) -> impl Iterator<Item = Fun> + '_ {
        let rules = self.bodies[at].iter().filter_map(|one| self.rules.get(one));
        let tests = rules.flat_map(|one| one.inputs.iter().map(|one| &one.1.test).chain(one.answers.iter().map(|one| &one.test)));
        tests.filter_map(|one| if let Test::Asks(fun) = one { Some(*fun) } else { None })
    }

    /// See the function of the same name.
    pub fn reached(&self, program: &Program, from: Target) -> Arc<Vec<Fun>> {
        if let Some(known) = self.reached.lock().unwrap().get(&from) {
            return known.clone();
        }
        let found = Arc::new(reached(&Known(program, self), from));
        self.reached.lock().unwrap().insert(from, found.clone());
        found
    }

    /// See the function of the same name.
    pub fn behind(&self, program: &Program, from: Target) -> Arc<(bool, Vec<Fun>)> {
        if let Some(known) = self.behind.lock().unwrap().get(&from) {
            return known.clone();
        }
        let found = Arc::new(behind(&Known(program, self), from));
        self.behind.lock().unwrap().insert(from, found.clone());
        found
    }

    /// Every function of the list that this one belongs to only because of its place.
    pub fn owners(&self, inner: Fun) -> impl Iterator<Item = usize> + '_ {
        self.inner.iter().enumerate().filter(move |one| one.1.contains(&inner)).map(|one| one.0)
    }

    /// What this function of the list leads to of its own.
    pub fn near(&self, program: &Program, at: usize) -> FxHashSet<Fun> {
        self.led_to(program, at, self.bodies[at].clone())
    }

    /// The same from these functions on.
    pub fn led_to(&self, program: &Program, at: usize, mut todo: Vec<Fun>) -> FxHashSet<Fun> {
        let mut found: FxHashSet<Fun> = todo.iter().copied().collect();
        while let Some(one) = todo.pop() {
            mentions(program, Target::Fun(one), &mut |_, _, target| {
                todo.extend(self.reached(program, target).iter().filter(|one| self.inner[at].contains(one) && found.insert(**one)));
            });
        }
        found
    }

    /// Can it get back to itself, over whatever functions of the project?
    pub fn calls_itself(&self, program: &Program, fun: Fun) -> bool {
        let (mut seen, mut todo) = (FxHashSet::default(), vec![fun]);
        while let Some(one) = todo.pop().filter(|_| !seen.contains(&fun)) {
            work::spend(10);
            mentions(program, Target::Fun(one), &mut |_, _, target| {
                // Not everything that's looked at belongs to somebody
                if target == Target::Fun(fun) {
                    seen.insert(fun);
                }
                todo.extend(self.reached(program, target).iter().filter(|one| seen.insert(**one)));
            });
        }
        seen.contains(&fun)
    }

    /// Do these lead to this closure by nothing but calls, through other closures of this function and through generic
    /// functions that have got its type? Then whoever goes through all of that has seen everything that happens with it. What lies in a global can
    /// be somebody else's.
    pub fn is_handed(&self, program: &Program, at: usize, from: impl Iterator<Item = Fun>, closure: Fun) -> bool {
        let is_generic = |one: Fun| self.owner.get(&one).is_none_or(|at| self.is_hidden[*at]) || self.inner[at].contains(&one);
        let mut todo: Vec<Fun> = from.collect();
        let (mut seen, mut found) = (FxHashSet::default(), false);
        while let Some(one) = todo.pop().filter(|_| !found) {
            mentions(program, Target::Fun(one), &mut |_, _, below| {
                let Target::Fun(below) = below else { return };
                found |= below == closure;
                if is_generic(below) && seen.insert(below) {
                    todo.push(below);
                }
            });
        }
        found
    }

    /// Does anything in the whole program name this one?
    pub fn is_mentioned(&self, program: &Program, fun: Fun) -> bool {
        let mut found = false;
        program.units().iter().zip(0..).for_each(|(unit, number)| {
            let functions = (0..unit.functions.len() as u32).map(|one| Target::Fun(Fun(number, one))).filter(|one| *one != Target::Fun(fun));
            let globals = (0..unit.globals.len() as u32).map(|one| Target::Glob(Glob(number, one)));
            functions.chain(globals).for_each(|one| mentions(program, one, &mut |_, _, target| found |= target == Target::Fun(fun)));
        });
        found
    }

    /// See the function of the same name.
    pub fn sites(&self, program: &Program, fun: Fun) -> Vec<Site> {
        sites(&Known(program, self), fun)
    }
}

/// All functions of the project that this leads to: itself, or through the library and through constants.
pub fn reached(names: &dyn Owners, from: Target) -> Vec<Fun> {
    let (mut found, mut seen, mut todo) = (vec![], FxHashSet::from_iter([from]), vec![from]);
    while let Some(one) = todo.pop() {
        match one {
            Target::Fun(fun) if names.is_owned(fun) => found.push(fun),
            Target::Fun(_) | Target::Glob(_) | Target::Outside => mentions(names, one, &mut |_, _, below| if seen.insert(below) { todo.push(below) }),
        }
    }
    found.sort_unstable();
    found
}

/// What this leads to if somebody gets there after a crash. True: it calls something with limits, or something that it's handed. And the
/// functions of the list. What those call themselves is up to them, but not what they're handed, and one of them may call another one's closure.
pub fn behind(names: &dyn Owners, from: Target) -> (bool, Vec<Fun>) {
    let (mut counts, mut owned, mut seen, mut todo) = (false, vec![], FxHashSet::from_iter([(from, true)]), vec![(from, true)]);
    let mut see = |unit: u32, name: SymId, text: &Text, is_near: bool, todo: &mut Vec<(Target, bool)>| {
        let (is_called, below) = behind_name(names, unit, name, text);
        todo.extend(below.map(|one| (one, is_near)).filter(|one| seen.insert(*one)));
        is_called
    };
    while let Some((one, mut is_near)) = todo.pop().filter(|_| !counts) {
        match one {
            Target::Outside => {}
            Target::Glob(at) => {
                let global = names.global(at);
                global.parts.iter().for_each(|(_, val, _)| names_in(val, &mut |name| counts |= see(at.0, name, global.here.name(name), is_near, &mut todo)));
            }
            Target::Fun(fun) => {
                if names.is_owned(fun) {
                    counts |= is_near && names.rules(fun).is_some_and(|one| !one.inputs.is_empty());
                    owned.push(fun);
                    is_near = false;
                }
                let function = names.function(fun);
                counts |= function.blocks.iter().flat_map(|one| &one.steps).any(|one| matches!(one.what, What::Call { who: Who::Value(_), .. }));
                names_of(&function, &mut |name| counts |= see(fun.0, name, function.here.name(name), is_near, &mut todo));
            }
        }
    }
    (counts, owned)
}

/// The first step of that: may this name call something that it's handed? Or else, which body counts for it?
pub fn behind_name(names: &dyn Names, unit: u32, name: SymId, text: &Text) -> (bool, Option<Target>) {
    let target = names.target(unit, name);
    let is_ours = matches!(target, Target::Fun(fun) if names.function(fun).is_ours);
    match names.outside(text).filter(|_| !is_ours) {
        Some(known) => (known.calls_handed() && known.does != Does::Crashes, None),
        None => (target == Target::Outside, Some(target).filter(|one| *one != Target::Outside)),
    }
}

/// Every place in this function that leads to one with something to say about its inputs.
pub fn sites(names: &dyn Owners, fun: Fun) -> Vec<Site> {
    let mut found = vec![];
    mentions(names, Target::Fun(fun), &mut |line, is_call, target| {
        for one in names.reached(target).iter() {
            if let Some(rules) = names.rules(*one).filter(|one| !one.inputs.is_empty()) {
                found.push(Site { line, listed: rules.listed, is_call: is_call && target == Target::Fun(*one) });
            }
            // Here's where that one gets its types from. What it does with them, it may do anywhere
            found.extend(names.told(*one).into_iter().flatten().map(|one| Site { line, listed: *one, is_call: false }));
        }
    });
    found.sort_unstable();
    found.dedup();
    found
}

/// The line of each step. Where a step has none, it's the one before.
pub fn lines_of<'a>(function: &Function, block: &'a Block) -> impl Iterator<Item = u32> + 'a {
    block.steps.iter().scan(function.place.line, |line, step| {
        *line = if step.place.line > 0 { step.place.line } else { *line };
        Some(*line)
    })
}

/// Calls `see` for everything that this mentions: with its line, and whether it's a call.
pub fn mentions<N: Names + ?Sized>(names: &N, one: Target, see: &mut impl FnMut(u32, bool, Target)) {
    let mut name_in = |unit: u32, line: u32, is_call: bool, name| {
        let target = names.target(unit, name);
        if target != Target::Outside {
            see(line, is_call, target);
        }
    };
    match one {
        Target::Outside => {}
        Target::Glob(at) => {
            names.global(at).parts.iter().for_each(|(_, val, _)| names_in(val, &mut |name| name_in(at.0, 0, false, name)));
        }
        Target::Fun(at) => {
            let function = names.function(at);
            for block in &function.blocks {
                let mut line = function.place.line;
                for (step, at_line) in std::iter::zip(&block.steps, lines_of(&function, block)) {
                    line = at_line;
                    if let Some(name) = step.what.calls() {
                        name_in(at.0, line, true, name);
                    }
                    vals_of(&step.what, &mut |val| names_in(val, &mut |name| name_in(at.0, line, false, name)));
                }
                vals_at_end(&block.end, &mut |val| names_in(val, &mut |name| name_in(at.0, line, false, name)));
            }
        }
    }
}

/// Every name in a function, also the ones that nobody has a body for.
pub fn names_of(function: &Function, see: &mut impl FnMut(SymId)) {
    for block in &function.blocks {
        for step in &block.steps {
            if let Some(name) = step.what.calls() {
                see(name);
            }
            vals_of(&step.what, &mut |val| names_in(val, see));
        }
        vals_at_end(&block.end, &mut |val| names_in(val, see));
    }
}

fn rules(program: &Program, listed: usize, one: &Listed, fun: Fun) -> Rules {
    let unit = program.unit(fun.0);
    let function = function(&unit, fun);
    let mut found = Rules { listed, ..Rules::default() };
    // A helper stands beside the function that it's about
    let helper = |name: &Text| {
        let here = unit.symbols.iter().find(|one| one.name == *name && one.is != Is::Elsewhere);
        match here.map_or(program.named(name), |one| if let Is::Function(at) = one.is { Target::Fun(Fun(fun.0, at)) } else { Target::Outside }) {
            Target::Fun(one) => Test::Asks(one),
            // any other: ends as unknown
            _ => Test::Unknown("the function that would check it is missing".into()),
        }
    };
    for (limit, one) in one.limits.iter().enumerate() {
        let ty = match (one.on, &function.inputs) {
            (On::Answer, _) => function.answer,
            (On::Input(at), Ok(inputs)) => inputs.get(at).map(|one| one.ty),
            (On::Input(_), Err(_)) => None,
        };
        let test = match (&one.fits, ty.map(|ty| &unit.types[ty.at()])) {
            (Fits::Ranges(ranges), Some(Type::Num { signed, .. })) => Test::Ranges(ranges.clone(), *signed),
            (Fits::Ranges(_), _) => Test::Unknown("it isn't about a whole number".into()),
            (Fits::Asks(name), _) => helper(name),
            (Fits::Unknown(why), _) => Test::Unknown(why.clone()),
        };
        let rule = Rule { limit, test };
        match one.on {
            On::Input(at) => found.inputs.push((at, rule)),
            On::Answer => found.answers.push(rule),
        }
    }
    // Whoever calculates with several inputs, as in `only when a + 1 < b`, relies on what each of them can be
    found.inputs.sort_by_key(|one| matches!(one.1.test, Test::Asks(_)));
    found
}
