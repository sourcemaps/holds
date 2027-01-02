//! The questions about values: does a function only give what fits, and does it ever call another one with something that doesn't?
//! It's only `ok` if every way through the function was seen to its end. It's only a mistake if the function has really run into it with an input.

use super::check::{BROKE_DOWN, Clock};
use super::circles::Circles;
use super::facts::Found;
use super::form::{BlockId, Field, HIDDEN_CODE, Kind, Part, Reg, SymId, Text, Type, TypeId, behind, parts_of};
use super::loops;
use super::memory::{Atom, Memory, NEVER_SET, Source, Value, Way, shown};
use super::program::{Fun, Target};
use super::rules::{Rule, Rules, Site, Test, lines_of};
use super::run::{Again, Example, Frame, MOST_STEPS, Machine, Outcome, Path, Res, Stop, give_up, pieces_of};
use super::saved::Saved;
use super::terms::{Term, signed};
use super::view::{Here, Proofs, Right, Still, View, World};
use super::words::Needs;
use super::work::{self, TOO_LONG};
use crate::alone;
use super::look::Listed;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const MOST_TRIES: usize = 14;
/// How often a circle begins again because somebody in it wasn't right. After that, nobody in it leans on another.
const MOST_ROUNDS: usize = 4;
/// All functions of a circle together may take as long as so many alone, and `work::QUICK` more for each, that nobody else can use up.
const MOST_SHARES: usize = 4;
/// How many examples get tried for one question.
const MOST_EXAMPLES: usize = 6;
/// How often it just tries something where it can't say more, and how many steps that may take.
const MOST_GUESSES: u64 = 60;
const STEPS_TO_GUESS: usize = 40_000;
/// The same for a run from the beginning, and how many globals it can have.
const MOST_FIRST_GUESSES: u64 = 12;
const MOST_FIRSTS: usize = 40;
/// How many globals a path knows, see `Unit::globals_stay`. More only take time.
const MOST_STAYING: usize = 64;

#[derive(Clone, PartialEq, Debug)]
pub enum Verdict {
    Ok,
    Unsure(Text),
    /// With an input that shows it.
    Mistake(String),
}

impl Verdict {
    fn rank(&self) -> u8 {
        match self {
            Verdict::Ok => 0,
            Verdict::Unsure(_) => 1,
            Verdict::Mistake(_) => 2,
        }
    }

    /// Whatever is worse counts.
    pub fn and(&mut self, other: Verdict) {
        if other.rank() > self.rank() {
            *self = other;
        }
    }
}

/// What came out for one function of the list.
#[derive(Clone, Default, Debug)]
pub struct Proof {
    /// For each limit on its answer: the place in `Listed::limits`.
    pub answers: Vec<(usize, Verdict)>,
    /// For each line that leads to another function with limits.
    pub calls: Vec<(u32, usize, Verdict)>,
    /// Does it get to something that its line `uses ..` doesn't allow? `Mistake`: this input gets there.
    pub breaks: Option<Verdict>,
    /// The time was over, or something broke down. Another time it may be different, so nobody keeps this.
    pub is_partial: bool,
    /// The functions of its own circle whose lines it has taken for right.
    leaned: FxHashSet<usize>,
}

impl Proof {
    pub fn new(answers: Vec<(usize, Verdict)>, calls: Vec<(u32, usize, Verdict)>, breaks: Option<Verdict>, is_partial: bool) -> Self {
        Proof { answers, calls, breaks, is_partial, leaned: FxHashSet::default() }
    }

    fn is_right(&self) -> bool {
        self.answers.iter().all(|one| one.1 == Verdict::Ok)
    }

    /// What was shown with real numbers stays a mistake, whatever else the function leans on.
    fn keep_mistakes(&mut self, old: Proof) {
        let is_mistake = |one: &Verdict| matches!(one, Verdict::Mistake(_));
        for (limit, verdict) in old.answers.into_iter().filter(|one| is_mistake(&one.1)) {
            self.answers.iter_mut().filter(|one| one.0 == limit).for_each(|one| one.1.and(verdict.clone()));
        }
        for (line, called, verdict) in old.calls.into_iter().filter(|one| is_mistake(&one.2)) {
            self.calls.iter_mut().filter(|one| (one.0, one.1) == (line, called)).for_each(|one| one.2.and(verdict.clone()));
        }
        if let Some(breaks) = &mut self.breaks {
            old.breaks.filter(is_mistake).into_iter().for_each(|one| breaks.and(one));
        }
    }
}

/// A question, as long as one root runs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    Answer(usize),
    /// (the line, the place in the list of the one that gets called)
    Call(u32, usize),
    /// Getting to something that the line `uses ..` doesn't allow.
    Breaks,
}

/// What has to answer for something that may be wrong.
struct Blame {
    keys: Vec<Key>,
    /// Why nobody can say which of them it is, or whether it's one of them at all.
    why: Option<&'static str>,
}

impl Blame {
    fn sure(key: Key) -> Self {
        Blame { keys: vec![key], why: None }
    }
}

/// What has happened while the machine only looked around, see `Machine::quietly`.
#[derive(Default)]
pub struct Seen {
    /// Why not every way was seen to its end.
    pub lost: Option<Text>,
    /// Why nothing is sure any more on one of them, see `nothing_is_sure`.
    pub doubt: Option<Text>,
    /// One of them has ended in a crash.
    pub has_crashed: bool,
}

/// What the machine tells while it runs.
pub struct Checks {
    /// The functions whose calls count here: the one that somebody asks about, and its closures.
    own: FxHashSet<Fun>,
    answers: Vec<Rule>,
    /// It only looks around, and nothing that happens counts. It gets written down here instead.
    pub quiet: Option<Seen>,
    pub is_done: bool,
    /// Every place in `own` that leads to a function with limits, once somebody has asked. And whether the function that all of this begins with can call itself.
    sites: Option<(Vec<(Fun, Site)>, bool)>,
    /// Which calls can still come behind this block.
    to_come: FxHashMap<BlockId, FxHashSet<(u32, Fun)>>,
    /// Functions that went where nobody follows them.
    pub gone: Vec<u32>,
    pub away: Vec<Target>,
    /// Why not every way was seen to its end.
    incomplete: Option<Text>,
    unsure: FxHashMap<Key, Text>,
    examples: Vec<(Key, FxHashMap<u32, u128>, FxHashMap<Source, u32>)>,
    /// What an example has really run into.
    shown: FxHashSet<Key>,
    /// Functions that get replaced by their lines, and whether these are known to be right.
    trusted: FxHashMap<Fun, bool>,
    /// Calls that others have made with a function that was only handed over as a type. No mention shows those.
    told: FxHashSet<Key>,
    /// What the function mustn't use, and whether that's all that somebody asks here.
    forbidden: Needs,
    is_only_reaching: bool,
    /// It has called something that nobody can look into. So nobody knows what else gets used.
    pub has_unseen: bool,
    /// What it has used, whether it may end in a crash, and whether it may have changed something that it hasn't made itself.
    pub used: Needs,
    pub crashes: bool,
    pub touches: bool,
}

pub struct Prover<'a> {
    /// No proof gets this into its hands, only a view of it.
    world: World<'a>,
    listed: &'a [Listed],
    circles: &'a Circles,
    saved: &'a Saved,
    done: Mutex<FxHashMap<usize, Arc<Proof>>>,
    /// Only what doesn't take long. The others get their turn later.
    pub is_quick: AtomicBool,
}

impl Checks {
    pub fn new(own: FxHashSet<Fun>, answers: Vec<Rule>) -> Self {
        Checks {
            own, answers, quiet: None, is_done: false, sites: None, to_come: FxHashMap::default(), gone: vec![], away: vec![], incomplete: None, unsure: FxHashMap::default(), examples: vec![], shown: FxHashSet::default(),
            trusted: FxHashMap::default(), told: FxHashSet::default(), forbidden: Needs::NOTHING, is_only_reaching: false, has_unseen: false, used: Needs::NOTHING, crashes: false, touches: false,
        }
    }

    pub fn forbids(&self, needs: Needs) -> bool {
        needs.meets(self.forbidden)
    }

    pub fn forbids_something(&self) -> bool {
        self.forbidden != Needs::NOTHING
    }

    fn doubt(&mut self, blame: &Blame, why: &Text) {
        blame.keys.iter().for_each(|one| _ = self.unsure.entry(*one).or_insert_with(|| why.clone()));
    }
}

impl<'a> Prover<'a> {
    pub fn new(world: World<'a>, listed: &'a [Listed], circles: &'a Circles, saved: &'a Saved) -> Self {
        Prover { world, listed, circles, saved, done: Mutex::default(), is_quick: AtomicBool::new(false) }
    }

    /// What there is to see for the functions that get proven together with this one.
    fn view(&self, at: usize) -> View<'_> {
        View::new(&self.world, self, self.circles.around(at))
    }

    /// Who is it, for a process that comes after this one? If it has changed since, it's another one.
    pub fn mark(&self, at: usize) -> u64 {
        self.view(at).mark(at)
    }

    /// None if it would take too long for now.
    pub fn proof(&self, at: usize) -> Option<Arc<Proof>> {
        if let Some(known) = self.done.lock().unwrap().get(&at) {
            return Some(known.clone());
        }
        let circle = self.circles.around(at);
        let proofs = match self.known(at)? {
            Some(known) => known,
            None => {
                let view = self.view(at);
                // Most often that's one function alone. In a big circle, each may still have something left to do, but not in every round
                let most = work::MOST * circle.len().min(MOST_SHARES) as u64 + work::QUICK * circle.len() as u64;
                let prove = || work::apart(most, || prove_all(&view, circle, self.listed)).0;
                let new = if self.is_quick.load(Ordering::Relaxed) { work::quickly(work::QUICK, prove)? } else { prove() };
                self.saved.keep(&view, &new);
                new
            }
        };
        let mut done = self.done.lock().unwrap();
        // If another thread was faster, it has found the same
        std::iter::zip(circle, proofs).for_each(|(one, proof)| _ = done.entry(*one).or_insert_with(|| Arc::new(proof)));
        Some(done[&at].clone())
    }

    /// The proofs from an earlier call, if whatever they have looked at is still the same. The outer `None`: it would take too long for now to find that out.
    fn known(&self, at: usize) -> Option<Option<Vec<Proof>>> {
        let view = self.view(at);
        let Some(kept) = self.saved.proofs(view.key()) else { return Some(None) };
        // How long this takes must not make a difference for whoever asks, or it would find out something else than without what's kept
        match work::uncounted(|| view.is_still(&kept.questions, kept.answers)) {
            Still::Same => Some(kept.proofs(&view).filter(|all| all.len() == self.circles.around(at).len())),
            Still::Differs => Some(None),
            Still::Later => None,
        }
    }
}

impl Proofs for Prover<'_> {
    fn is_right(&self, one: usize, by: usize) -> Right {
        if !self.circles.is_below(one, by) {
            return Right::Is(false);
        }
        match self.proof(one) {
            Some(proof) if proof.is_partial => Right::ThisTime(proof.is_right()),
            Some(proof) => Right::Is(proof.is_right()),
            None => Right::Later,
        }
    }
}

/// At first, all of them are taken for right. Whoever turns out not to be falls, and whatever has leaned on that one gets proven again.
/// In the end, each leans only on those that are right as well.
fn prove_all(view: &View, circle: &[usize], listed: &[Listed]) -> Vec<Proof> {
    let mut right: FxHashSet<usize> = circle.iter().copied().collect();
    // What's kept for the others, or nothing would be left for the last ones
    let share = |others: usize| work::left().saturating_sub(work::QUICK * others as u64);
    let one_of = |at: usize, right: &FxHashSet<usize>, others: usize| About { view, at, right }.guarded(&listed[at].name, share(others));
    let mut proofs: Vec<Proof> = circle.iter().zip((0..circle.len()).rev()).map(|(one, others)| one_of(*one, &right, others)).collect();
    for round in 1.. {
        std::iter::zip(circle, &proofs).filter(|one| !one.1.is_right()).for_each(|one| _ = right.remove(one.0));
        if round == MOST_ROUNDS {
            right.clear();
        }
        let again: Vec<usize> = (0..circle.len()).filter(|at| !proofs[*at].leaned.is_subset(&right)).collect();
        if again.is_empty() {
            break;
        }
        for (&at, others) in std::iter::zip(&again, (0..again.len()).rev()) {
            let old = std::mem::replace(&mut proofs[at], one_of(circle[at], &right, others));
            proofs[at].keep_mistakes(old);
        }
    }
    proofs
}

/// One function of the list, and those of its circle that are taken for right.
#[derive(Clone, Copy)]
struct About<'p> {
    view: &'p View<'p>,
    at: usize,
    right: &'p FxHashSet<usize>,
}

impl<'p> About<'p> {
    /// If the program breaks down here, that only costs this one proof.
    fn guarded(self, name: &str, most: u64) -> Proof {
        let mark = self.view.mark(self.at);
        if alone::before().greedy.contains(&mark) {
            return self.gave_none(work::TOO_MUCH);
        }
        if alone::before().guilty.contains(&mark) || alone::before().is_late {
            return self.gave_none(BROKE_DOWN);
        }
        let prove = || {
            #[cfg(debug_assertions)]
            alone::break_down(name);
            self.prove()
        };
        let (mut clock, before) = (Clock::new(), work::left());
        let proof = alone::busy(mark, || work::caught(|| work::within(most.min(work::MOST), prove).0)).unwrap_or_else(|| self.gave_none(BROKE_DOWN));
        clock.say_from(20, &format!("  {name} ({} thousand)", (before - work::left()) / 1000));
        if std::env::var_os("HOLDS_WORK").is_some() {
            eprintln!("work {} {name}", before - work::left());
        }
        proof
    }

    /// Nothing here has an answer, and that's why.
    fn gave_none(self, why: &str) -> Proof {
        let About { view, at, .. } = self;
        let why = || Verdict::Unsure(why.into());
        let sites = view.all_of(at).flat_map(|one| view.sites(one));
        let limits = &view.listed(at).limits;
        let answers = (0..limits.len()).filter(|one| limits[*one].on == super::look::On::Answer);
        Proof::new(answers.map(|one| (one, why())).collect(), sites.map(|one| (one.line, one.listed, why())).collect(), (view.forbidden(at) != Needs::NOTHING).then(why), true)
    }

    fn prove(self) -> Proof {
        let About { view, at, .. } = self;
        let listed = view.listed(at);
        let mut answers: Vec<(usize, Verdict)> = vec![];
        let mut calls: FxHashMap<(u32, usize), Verdict> = FxHashMap::default();
        let is_answer = |one: &usize| listed.limits[*one].on == super::look::On::Answer;
        // What holds for the bodies that are known may not hold for others
        let at_best = || view.not_all(at).clone().map_or(Verdict::Ok, Verdict::Unsure);
        answers.extend((0..listed.limits.len()).filter(is_answer).map(|limit| (limit, at_best())));
        if view.bodies(at).is_empty() {
            let sites = view.inner(at).iter().flat_map(|one| view.sites(*one));
            calls.extend(sites.map(|one| ((one.line, one.listed), at_best())));
        }
        let (mut is_partial, mut leaned) = (false, FxHashSet::default());
        let mut breaks = (view.forbidden(at) != Needs::NOTHING).then_some(Verdict::Ok);
        let mut done = |run: &mut Run| {
            is_partial |= run.is_partial;
            leaned.extend(run.leaned.drain());
        };
        for &body in view.bodies(at) {
            let own: FxHashSet<Fun> = view.inner(at).iter().copied().chain([body]).collect();
            let mut sites: Vec<Site> = own.iter().flat_map(|one| view.sites(*one)).collect();
            sites.sort_unstable();
            sites.dedup();
            let rules = view.rules(body).cloned().unwrap_or_default();
            let (by_number, by_asking): (Vec<Rule>, Vec<Rule>) = rules.answers.iter().cloned().partition(|one| matches!(one.test, Test::Ranges(..)));
            let is_only_reaching = by_number.is_empty() && sites.is_empty() && !view.names_some(at);
            if !is_only_reaching || breaks.is_some() {
                let mut run = Run::new(self, own.clone(), by_number, &rules);
                (run.machine.checks.forbidden, run.machine.checks.is_only_reaching) = (view.forbidden(at), is_only_reaching);
                run.root(body);
                done(&mut run);
                if let Some(breaks) = &mut breaks {
                    breaks.and(run.found.remove(&Key::Breaks).unwrap_or(Verdict::Ok));
                }
                for (limit, verdict) in &mut answers {
                    if let Some(new) = run.found.get(&Key::Answer(*limit)) {
                        verdict.and(new.clone());
                    }
                }
                for (key, verdict) in self.at_sites(run, body, &sites, &own, &mut done) {
                    calls.entry(key).or_insert_with(at_best).and(verdict);
                }
            }
            for rule in by_asking {
                let limit = rule.limit;
                let verdict = match rule.test {
                    Test::Asks(helper) => {
                        let yes = Rule { limit, test: Test::Ranges(vec![(1, 1)], false) };
                        let mut run = Run::new(self, FxHashSet::default(), vec![yes], &rules);
                        run.root(helper);
                        done(&mut run);
                        run.found.remove(&Key::Answer(limit)).unwrap_or(Verdict::Ok)
                    }
                    Test::Unknown(why) => Verdict::Unsure(why),
                    Test::Ranges(..) => continue,
                };
                answers.iter_mut().filter(|one| one.0 == limit).for_each(|one| one.1.and(verdict.clone()));
            }
        }
        for &closure in view.lying(at) {
            for (key, verdict) in self.with_anything(closure, &FxHashSet::from_iter([closure]), &mut done).0 {
                calls.entry(key).or_insert_with(|| listed.hidden.clone().map_or(Verdict::Ok, Verdict::Unsure)).and(verdict);
            }
        }
        let mut calls: Vec<(u32, usize, Verdict)> = calls.into_iter().map(|one| (one.0.0, one.0.1, one.1)).collect();
        calls.sort_by_key(|one| (one.0, one.1));
        Proof { answers, calls, breaks, is_partial, leaned }
    }

    /// Can whoever gets this function's answer call the closure? Then what it has caught is a part of the answer, and that's its first input.
    /// Where a closure is a type of its own, no value shows that.
    fn gives_back(self, body: Fun, closure: Fun) -> bool {
        let (body, closure) = (self.view.function(body), self.view.function(closure));
        let (types, others) = (body.here.types(), closure.here.types());
        let Ok([caught, ..]) = closure.inputs.as_deref() else { return true };
        // It may only get the address, also in a wrapper around that. But what it has caught may be a single address, too
        let has_no_name = |name: &str| name.starts_with('{');
        let behind = behind(others, caught.ty);
        let mut name = None;
        for (step, one) in behind.iter().enumerate() {
            match &others[one.at()] {
                Type::Struct { size: 0, .. } if body.answer.is_none() => return !self.view.listed(self.at).gives_nothing,
                Type::Struct { name: one, .. } if has_no_name(one) => name = Some(one),
                _ if step + 1 < behind.len() => continue,
                Type::Struct { name: one, .. } | Type::Choice { name: one, .. } => name = Some(one),
                Type::Address { .. } => return true, // it leads back to itself
                Type::Num { .. } | Type::Float { .. } | Type::List { .. } | Type::Array { .. } | Type::Code | Type::Unknown { .. } => return false,
            }
            break;
        }
        let Some(caught) = name else { return true };
        let Some(answer) = body.answer else { return false };
        let (mut seen, mut todo) = (FxHashSet::from_iter([answer]), vec![answer]);
        while let Some(one) = todo.pop() {
            let ty = &types[one.at()];
            // `Key<main::{closure_env#0}>` can say which one it is without having it
            if matches!(ty, Type::Struct { name, .. } | Type::Choice { name, .. } if name == caught || has_no_name(caught) && name.contains(&**caught)) {
                return true;
            }
            parts_of(ty, &mut |one| if seen.insert(one) { todo.push(one) });
        }
        false
    }

    /// What the run says about every place that leads to a function with limits, also about those that it hasn't seen.
    fn at_sites(self, run: Run, body: Fun, sites: &[Site], own: &FxHashSet<Fun>, done: &mut impl FnMut(&mut Run)) -> Vec<((u32, usize), Verdict)> {
        let About { view, at, .. } = self;
        let Run { machine, found, incomplete, .. } = run;
        let checks = &machine.checks;
        // What nobody follows any more, and in which line that was named, if anybody knows
        let mut lost: FxHashMap<Fun, Vec<Option<u32>>> = FxHashMap::default();
        let mut lose = |target: Target, line: Option<u32>| machine.eyes.reached(target).iter().for_each(|one| lost.entry(*one).or_default().push(line));
        checks.away.iter().for_each(|one| lose(*one, None));
        // Gone too, but it's another function that knows about it. A closure may be in there that this one has handed over
        let mut below: Vec<Fun> = vec![];
        // Nobody knows which one that was
        let is_any_lost = checks.gone.iter().any(|one| *machine.codes[*one as usize].name == *HIDDEN_CODE);
        for code in checks.gone.iter().map(|one| &machine.codes[*one as usize]) {
            match code.named {
                Some((fun, line)) if own.contains(&fun) => lose(code.target, Some(line).filter(|one| sites.iter().any(|site| site.line == *one))),
                // Whoever has named it knows that it's gone. But if that one was only told, it's a matter of those who have told it, too
                Some((fun, _)) if view.told(fun).is_some() => lose(code.target, None),
                Some(_) => below.extend(machine.eyes.reached(code.target).iter()),
                None => lose(code.target, None),
            }
        }
        let mut result = vec![];
        let is_known = |line: u32, listed: usize| sites.iter().any(|one| (one.line, one.listed) == (line, listed));
        // A call that shows up elsewhere than where the function is mentioned
        let mut elsewhere: FxHashMap<usize, Text> = FxHashMap::default();
        for (key, verdict) in &found {
            let Key::Call(line, listed) = *key else { continue };
            if *verdict != Verdict::Ok && !is_known(line, listed) {
                elsewhere.insert(listed, "it's called elsewhere, and that may be wrong".into());
                result.push(((line, listed), verdict.clone()));
            }
        }
        for key in &checks.told {
            let Key::Call(line, listed) = *key else { continue };
            let mut verdict = found.get(key).cloned().unwrap_or(Verdict::Ok);
            verdict.and(incomplete.clone().map_or(Verdict::Ok, Verdict::Unsure));
            result.push(((line, listed), verdict));
        }
        for site in sites {
            let mut verdict = found.get(&Key::Call(site.line, site.listed)).cloned().unwrap_or(Verdict::Ok);
            if let Some(why) = &incomplete {
                verdict.and(Verdict::Unsure(why.clone()));
            }
            if !site.is_call {
                if let Some(why) = elsewhere.get(&site.listed) {
                    verdict.and(Verdict::Unsure(why.clone()));
                }
                let is_lost = |lines: &Vec<Option<u32>>| lines.iter().any(|one| one.is_none_or(|one| one == site.line));
                // It's gone too if something is gone that has been told to call it
                let is_told = |one: &Fun| view.told(*one).is_some_and(|all| all.contains(&site.listed));
                let is_given = || view.told_closures(site.listed).into_iter().any(|one| !own.contains(&one) && self.gives_back(body, one));
                if is_any_lost || view.bodies(site.listed).iter().any(|one| lost.get(one).is_some_and(is_lost)) || lost.iter().any(|one| is_told(one.0) && is_lost(one.1)) || is_given() {
                    verdict.and(Verdict::Unsure("it's handed on, and nobody follows where it goes".into()));
                }
            }
            result.push(((site.line, site.listed), verdict));
        }
        // Closures that somebody else calls, with who knows what: it's fine if they're right with anything. What such a one hands on in turn is gone too,
        // and only its own run shows that
        let near = view.near(at);
        let has_sites = |one: &Fun| !view.sites(*one).is_empty();
        let mut waiting: Vec<Fun> = own.iter().filter(|one| **one != body && !view.is_body(**one)).copied().collect();
        waiting.retain(|one| has_sites(one) || view.led_to(at, vec![*one]).iter().any(has_sites));
        waiting.sort_unstable();
        while let Some(next) = waiting.iter().position(|one| {
            // A generic function that got it can be gone, too
            is_any_lost || lost.contains_key(one) || below.contains(one) || self.gives_back(body, *one) || view.is_handed(at, lost.keys().chain(&below).copied(), *one)
        }) {
            let closure = waiting.remove(next);
            let (verdicts, gone) = self.with_anything(closure, own, done);
            result.extend(verdicts);
            gone.into_iter().chain([closure]).for_each(|one| lost.entry(one).or_default().push(None));
        }
        for closure in waiting.into_iter().filter(has_sites) {
            // The same text can be built twice, and then the closure may be the other one's
            if near.contains(&closure) || view.is_handed(at, near.iter().copied(), closure) || view.is_near_somebody(closure) {
                continue;
            }
            // It only stands beside this function, such as one for a global in the same line
            if view.is_mentioned(closure) {
                result.extend(self.with_anything(closure, own, done).0);
            }
        }
        result
    }

    /// A closure that somebody else calls, with who knows what. And whatever nobody can follow any more because of that.
    fn with_anything(self, closure: Fun, own: &FxHashSet<Fun>, done: &mut impl FnMut(&mut Run)) -> (Vec<((u32, usize), Verdict)>, Vec<Fun>) {
        let mut result = vec![];
        let mut run = Run::new(self, own.clone(), vec![], &Rules::default());
        run.root(closure);
        done(&mut run);
        let checks = &run.machine.checks;
        let away = checks.gone.iter().map(|one| run.machine.codes[*one as usize].target).chain(checks.away.iter().copied());
        let mut away: Vec<Fun> = away.flat_map(|one| run.machine.eyes.reached(one).to_vec()).collect();
        if run.incomplete.is_some() {
            // Whatever it would have done further on, nobody has seen that
            away.extend(self.view.led_to(self.at, vec![closure]));
        }
        let vague = || Verdict::Unsure("it's in a closure that somebody else calls, and nobody knows with what".into());
        let sites = self.view.sites(closure);
        for site in &sites {
            let verdict = match run.found.get(&Key::Call(site.line, site.listed)) {
                Some(Verdict::Mistake(_)) => vague(),
                Some(other) => other.clone(),
                None => run.incomplete.clone().map_or(Verdict::Ok, Verdict::Unsure),
            };
            result.push(((site.line, site.listed), verdict));
            if !site.is_call || !checks.gone.is_empty() || !checks.away.is_empty() {
                result.push(((site.line, site.listed), Verdict::Unsure("it's handed on, and nobody follows where it goes".into())));
            }
        }
        // What goes wrong in another closure that this one calls
        for (key, verdict) in run.found.iter().filter(|one| *one.1 != Verdict::Ok) {
            if let Key::Call(line, listed) = *key && !sites.iter().any(|one| (one.line, one.listed) == (line, listed)) {
                result.push(((line, listed), if let Verdict::Mistake(_) = verdict { vague() } else { verdict.clone() }));
            }
        }
        (result, away)
    }
}

/// Which functions can this one still call by their names from here on, and in which lines?
fn to_come(view: &View, frame: &Frame, known: &mut FxHashMap<BlockId, FxHashSet<(u32, Fun)>>) -> FxHashSet<(u32, Fun)> {
    let function = &frame.body;
    let calls = |block: BlockId, from: usize| {
        let block = &function.blocks[block.at()];
        work::spend(1 + block.steps.len());
        let called = |name| Fun::of(view.target(frame.fun.0, name));
        let steps = std::iter::zip(&block.steps, lines_of(function, block)).skip(from);
        steps.filter_map(move |(step, line)| Some((line, called(step.what.calls()?)?)))
    };
    let behind = known.entry(frame.block).or_insert_with(|| {
        let next = |block: BlockId| loops::behind(&function.blocks[block.at()]);
        let mut todo = next(frame.block);
        let (mut seen, mut found): (FxHashSet<BlockId>, _) = (todo.iter().copied().collect(), FxHashSet::default());
        while let Some(block) = todo.pop() {
            found.extend(calls(block, 0));
            todo.extend(next(block).into_iter().filter(|one| seen.insert(*one)));
        }
        found
    });
    behind.iter().copied().chain(calls(frame.block, frame.step)).collect()
}

/// One root, with everything that's asked about it.
struct Run<'p> {
    about: About<'p>,
    machine: Machine<'p>,
    rules: Arc<Rules>,
    leaned: FxHashSet<usize>,
    found: FxHashMap<Key, Verdict>,
    incomplete: Option<Text>,
    /// It has leaned on a proof that's only partial, or wanted to.
    is_partial: bool,
}

impl<'p> Run<'p> {
    fn new(about: About<'p>, own: FxHashSet<Fun>, answers: Vec<Rule>, rules: &Rules) -> Self {
        let machine = Machine::new(about.view, Checks::new(own, answers));
        Run { about, machine, rules: Arc::new(rules.clone()), leaned: FxHashSet::default(), found: FxHashMap::default(), incomplete: None, is_partial: false }
    }

    fn root(&mut self, fun: Fun) {
        self.machine.eyes.unwritten = self.about.view.written_by(fun).to_vec();
        self.machine.staying = self.about.view.staying(fun, MOST_STAYING as u32);
        let checks = &self.machine.checks;
        let breaks = (checks.forbidden != Needs::NOTHING).then_some(Key::Breaks);
        let answers: Vec<Key> = checks.answers.iter().map(|one| Key::Answer(one.limit)).chain(breaks).collect();
        // Without knowing what may go in, a mistake shows nothing
        let vague = self.rules.inputs.iter().find_map(|one| if let Test::Unknown(why) = &one.1.test { Some(why.clone()) } else { None });
        if breaks.is_some() && vague.is_none() {
            // Most often it's plain to see
            self.run_first(fun, Example::default());
            if self.machine.checks.is_only_reaching && self.does_break() {
                return;
            }
        }
        let for_guesses = work::left() / 5;
        let (mut skipped_last, mut missing) = (None, None);
        for number in 0..MOST_TRIES {
            self.machine.begin_again();
            let checks = &mut self.machine.checks;
            (checks.incomplete, checks.unsure, checks.examples) = (None, FxHashMap::default(), vec![]);
            (checks.gone, checks.has_unseen) = (vec![], false);
            // A global only gets in there once, when it's first seen, and it's still known the next time
            checks.away.retain(|one| matches!(one, Target::Glob(_)));
            // The first tries leave something for the others, and all of them for guesses
            let left = work::left().saturating_sub(for_guesses);
            let ((), is_too_long) = work::within((left / 3).max(work::MOST / 16).min(left), || self.once(fun));
            if is_too_long {
                _ = self.machine.checks.incomplete.get_or_insert(TOO_LONG.into());
            }
            if vague.is_none() {
                work::within(work::left() / 4, || self.show(fun));
            }
            let is_shown = !answers.is_empty() && (self.machine.checks.own.is_empty() || self.machine.checks.is_only_reaching) && answers.iter().all(|one| matches!(self.found.get(one), Some(Verdict::Mistake(_))));
            if is_shown || number + 1 == MOST_TRIES {
                break;
            }
            // Maybe skipping that one was no good
            if let Some(fun) = skipped_last.take_if(|_| self.machine.has_lost_call) {
                _ = missing.get_or_insert_with(|| (self.machine.plan.clone(), fun));
            }
            let again = self.machine.again.take();
            let plan = &mut self.machine.plan;
            let is_new = match again {
                None => false,
                Some(Again::Loop(fun, block)) => plan.loops.insert((fun, block)),
                Some(Again::Skip(fun)) => {
                    skipped_last = Some(fun);
                    plan.skipped.insert(fun)
                }
                Some(Again::ByLines(one)) => {
                    let is_new = plan.by_lines.insert(one);
                    let trusted = self.is_trusted(one);
                    self.machine.checks.trusted.insert(one, trusted);
                    is_new
                }
            };
            if !is_new {
                // Only now, since most often it works out without it
                let Some((plan, fun)) = missing.take().filter(|_| self.machine.checks.incomplete.is_some()) else { break };
                self.machine.plan = plan;
                self.machine.plan.skipped.remove(&fun);
                self.machine.plan.needed.insert(fun);
            }
        }
        let checks = &mut self.machine.checks;
        self.incomplete = checks.incomplete.take();
        if checks.has_unseen || !checks.gone.is_empty() || !checks.away.is_empty() {
            checks.doubt(&Blame::sure(Key::Breaks), &"it hands something on, and nobody follows where it goes".into());
        }
        for key in answers {
            let why = checks.unsure.remove(&key).or(self.incomplete.clone());
            self.found.entry(key).or_insert(Verdict::Ok).and(why.map_or(Verdict::Ok, Verdict::Unsure));
        }
        for (key, why) in checks.unsure.drain().filter(|one| one.0 != Key::Breaks || breaks.is_some()) {
            self.found.entry(key).or_insert(Verdict::Ok).and(Verdict::Unsure(why));
        }
        if vague.is_none() && (self.incomplete.is_some() || self.found.values().any(|one| matches!(one, Verdict::Unsure(_)))) {
            self.guess(fun);
            for guess in (0..MOST_FIRST_GUESSES).take_while(|_| breaks.is_some()) {
                if self.does_break() {
                    break;
                }
                self.run_first(fun, Example { guess: Some(guess), ..Example::default() });
            }
        }
    }

    /// Runs the function as if the program had only just begun. For values, that would be no example: whoever calls it may have set something up
    /// before. But whoever says that a function uses nothing doesn't mean that it only does so later on.
    fn run_first(&mut self, fun: Fun, example: Example) {
        let mut example = Some(Example { is_first: true, ..example });
        // Constants with addresses in them lead to other places here
        let known = std::mem::take(&mut self.machine.by_global);
        while let Some(now) = example.take() {
            let next = Example { values: now.values.clone(), picked: now.picked.clone(), guess: now.guess, is_first: true, ..Example::default() };
            self.run_example(fun, now, Some(Key::Breaks));
            self.machine.by_global.clear();
            if let Some(one) = self.machine.missing.take().filter(|one| self.machine.firsts.len() < MOST_FIRSTS && !self.machine.firsts.contains(one)) {
                self.machine.firsts.push(one);
                example = Some(next);
            }
        }
        self.machine.by_global = known;
    }

    fn does_break(&self) -> bool {
        matches!(self.found.get(&Key::Breaks), Some(Verdict::Mistake(_)))
    }

    /// Something isn't decided, so it tries a few inputs. What goes wrong with one of them is a mistake.
    fn guess(&mut self, fun: Fun) {
        let mut left = STEPS_TO_GUESS;
        for guess in 0..MOST_GUESSES {
            self.machine.most_steps = left.min(STEPS_TO_GUESS / 10);
            let steps = self.run_example(fun, Example { guess: Some(guess), is_same: guess % 4 == 3, ..Example::default() }, None);
            left = left.saturating_sub(steps.max(20));
            if left == 0 || self.found.values().all(|one| !matches!(one, Verdict::Unsure(_))) && self.incomplete.is_none() {
                break;
            }
        }
        self.machine.most_steps = MOST_STEPS;
    }

    /// Runs the function with real numbers and writes down what goes wrong, or only this one thing. How many steps that took?
    fn run_example(&mut self, fun: Fun, example: Example, only: Option<Key>) -> usize {
        let machine = &mut self.machine;
        let before = (machine.steps, machine.steps_for_guesses, machine.again.take(), std::mem::take(&mut machine.plan));
        let incomplete = machine.checks.incomplete.take();
        (machine.steps, machine.steps_for_guesses, machine.example) = (0, 0, Some(example));
        machine.checks.shown.clear();
        machine.lost_in_start = false;
        self.once(fun);
        self.machine.checks.is_done = false;
        let mut steps = self.machine.steps;
        let machine = &mut self.machine;
        if let Some(one) = machine.example.take_if(|one| machine.lost_in_start && machine.checks.shown.is_empty() && !one.is_first) {
            let again = Example { starts_are_over: true, values: one.values, picked: one.picked, guess: one.guess, is_same: one.is_same, ..Example::default() };
            (machine.steps, machine.again, machine.example) = (0, None, Some(again));
            self.once(fun);
            self.machine.checks.is_done = false;
            steps += self.machine.steps;
        }
        for key in std::mem::take(&mut self.machine.checks.shown) {
            if only.is_none_or(|one| one == key) && !matches!(self.found.get(&key), Some(Verdict::Mistake(_))) {
                let at = self.machine.describe(fun);
                self.found.insert(key, Verdict::Mistake(at));
            }
        }
        let machine = &mut self.machine;
        (machine.steps, machine.steps_for_guesses, machine.again, machine.plan) = before;
        (machine.checks.incomplete, machine.example) = (incomplete, None);
        steps
    }

    /// Does this function keep to its own lines? In the same circle, that's what is just being proven,
    /// and a call further down may lean on it, because it came to its answer before.
    fn is_trusted(&mut self, fun: Fun) -> bool {
        let About { view, at, right } = self.about;
        // It may have been fetched, and then nobody has said anything about it
        let Some(rules) = self.machine.eyes.rules(fun).filter(|one| !one.answers.is_empty()) else { return false };
        if right.contains(&rules.listed) {
            self.leaned.insert(rules.listed);
            return true;
        }
        match view.is_right(rules.listed, at) {
            Right::Is(is_right) => is_right,
            Right::ThisTime(is_right) => {
                self.is_partial = true;
                is_right
            }
            Right::Later => {
                work::is_not_quick();
                false
            }
        }
    }

    /// Goes all ways once.
    fn once(&mut self, fun: Fun) {
        match self.machine.starts(fun, &self.rules) {
            Ok(starts) => {
                for start in starts {
                    self.machine.explore(start);
                    if self.machine.again.is_some() || self.machine.checks.is_done {
                        return;
                    }
                }
            }
            Err(why) => _ = self.machine.checks.incomplete.get_or_insert(why),
        }
    }

    /// Runs what looked like a mistake with real numbers.
    fn show(&mut self, fun: Fun) {
        let examples = std::mem::take(&mut self.machine.checks.examples);
        let mut tried: FxHashMap<Key, usize> = FxHashMap::default();
        for (key, values, picked) in examples {
            let count = tried.entry(key).or_insert(0);
            *count += 1;
            if *count > MOST_EXAMPLES || matches!(self.found.get(&key), Some(Verdict::Mistake(_))) {
                continue;
            }
            let example = Example { values, picked, ..Example::default() };
            if key == Key::Breaks { self.run_first(fun, example) } else { _ = self.run_example(fun, example, Some(key)) }
        }
    }
}

impl Machine<'_> {
    /// All ways that a function can begin, with inputs that keep to its lines.
    fn starts(&mut self, fun: Fun, rules: &Rules) -> Result<Vec<Path>, Text> {
        let mut found = vec![];
        let memory = self.new_memory();
        for (memory, args) in self.begin_all(fun, memory)? {
            let mut path = Path::new(memory);
            self.enter(&mut path, fun, args, None, None).map_err(|_| "can't be begun")?;
            found.push(path);
        }
        for (on, rule) in &rules.inputs {
            let mut kept = vec![];
            for mut path in found {
                match &rule.test {
                    Test::Unknown(_) => kept.push(path),
                    Test::Ranges(ranges, signed) => {
                        let source = self.known_sources.get(&(None, Way::Input(*on as u32))).copied().ok_or("has an input that nobody can find")?;
                        let Ok(pieces) = self.open(&mut path.memory, source) else { continue };
                        let [one] = &pieces[..] else { return Err("has a limit on something odd".into()) };
                        let Atom::Num(number) = one.val else { return Err("has a limit on something odd".into()) };
                        let fits = self.fits(number, ranges, *signed);
                        if self.know(&mut path.memory, fits).is_ok() {
                            kept.push(path);
                        }
                    }
                    Test::Asks(helper) => {
                        for (memory, args) in self.begin_all(*helper, path.memory.clone())? {
                            let ends = match self.aside(&path.with(memory), *helper, args) {
                                Ok(ends) => ends,
                                Err(Stop::GiveUp(why)) => return Err(why),
                                Err(_) => return Err("has a limit that nobody can work out".into()),
                            };
                            for end in ends {
                                let mut end = match end {
                                    Outcome::Gives(end) => end,
                                    Outcome::Crashes => continue, // so it isn't true
                                    Outcome::Anything(why) => {
                                        self.nothing_is_sure(&path, &why);
                                        continue;
                                    }
                                };
                                let Some(Value::One(Atom::Num(bit))) = end.given.take() else { return Err("has a limit that nobody can work out".into()) };
                                let fits = self.terms.is(bit, 1);
                                if self.know(&mut end.memory, fits).is_ok() {
                                    kept.push(end);
                                }
                            }
                        }
                    }
                }
            }
            found = kept;
        }
        Ok(found)
    }

    /// A function with limits on its inputs gets called.
    pub fn called(&mut self, path: &mut Path, fun: Fun, code: Option<u32>, args: &[Value]) -> Res<()> {
        let Some(rules) = self.eyes.rules(fun).filter(|one| self.checks.quiet.is_none() && !one.inputs.is_empty()).cloned() else { return Ok(()) };
        let Some(blame) = self.blame(path, rules.listed, code) else { return Ok(()) };
        // A helper only has to work for what the ranges leave, so these come first
        let mut left = vec![];
        for (on, rule) in &rules.inputs {
            match &rule.test {
                Test::Unknown(why) => self.checks.doubt(&blame, why),
                Test::Ranges(ranges, signed) => {
                    let number = self.input_number(&mut path.memory, fun, *on, args)?;
                    let fits = self.fits(number, ranges, *signed);
                    self.judge(&path.memory, &blame, fits);
                    left.push(fits);
                }
                Test::Asks(_) => {}
            }
        }
        let mut asked = path.clone();
        for fits in left {
            if self.know(&mut asked.memory, fits).is_err() {
                return Ok(());
            }
        }
        for (_, rule) in &rules.inputs {
            match &rule.test {
                Test::Unknown(_) | Test::Ranges(..) => {}
                Test::Asks(helper) => {
                    let args = self.same_args(fun, *helper, args)?;
                    let ends = match self.aside(&asked, *helper, args) {
                        Err(Stop::GiveUp(why)) if self.again.is_none() => {
                            self.checks.doubt(&blame, &why);
                            continue;
                        }
                        other => other?,
                    };
                    for end in ends {
                        let why = match end {
                            Outcome::Gives(end) => {
                                let Some(Value::One(Atom::Num(bit))) = end.given else { return give_up("calls something with a limit that nobody can work out") };
                                let fits = self.terms.is(bit, 1);
                                self.judge(&end.memory, &blame, fits);
                                continue;
                            }
                            Outcome::Crashes => "asks for something that crashes with this".into(),
                            Outcome::Anything(why) => why,
                        };
                        if self.example.is_none() {
                            self.checks.doubt(&blame, &why);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// It gets to something of the library that has these needs. True: there's nothing more to find out on this path.
    pub fn uses(&mut self, path: &Path, needs: Needs) -> bool {
        self.checks.used |= needs;
        if self.checks.quiet.is_some() || !needs.meets(self.checks.forbidden) {
            return false;
        }
        if self.example.is_some() {
            self.checks.shown.insert(Key::Breaks);
            self.checks.is_done = self.checks.is_only_reaching;
        } else if self.checks.examples.iter().filter(|one| one.0 == Key::Breaks).count() < MOST_EXAMPLES {
            let yes = self.terms.yes();
            self.may_be(&path.memory, Key::Breaks, yes, "it looks as if it does");
        }
        self.checks.is_only_reaching
    }

    /// Whose question is this call? None: it isn't about the function that's asked about here.
    /// Whoever names a function answers for what others do with it. `code` is the value that has led to it.
    fn blame(&mut self, path: &Path, listed: usize, code: Option<u32>) -> Option<Blame> {
        let view = self.eyes.view;
        // The library's functions in between don't count. But if one of them was called through a value, that has led to it
        let between = path.frames.iter().rev().take_while(|one| !self.answers_for(one.fun));
        let code = code.or_else(|| between.filter_map(|one| one.through).next());
        let named = match code {
            Some(code) => self.codes[code as usize].named,
            // Whose text has the name in it?
            None => Some(self.owned(path).map(|one| (one.fun, one.place.line))?),
        };
        let is_mine = |fun: Fun| self.checks.own.contains(&fun);
        let told = |line| Blame { keys: vec![Key::Call(line, listed)], why: Some("whoever calls this one hands that function over, and they get asked about it") };
        match named {
            // Where that one is asked about, it either sees this call too, or it has lost sight of the function
            Some((fun, line)) if !view.is_only_told(fun, listed) => is_mine(fun).then(|| Blame::sure(Key::Call(line, listed))),
            Some((fun, line)) if is_mine(fun) => Some(told(line)),
            Some((fun, _)) => {
                // The one that has told it stands below it. If it's over already, whoever has got the value from it goes on with that
                let below = path.frames.iter().rposition(|one| one.fun == fun).unwrap_or(path.frames.len());
                let who = path.frames[..below].iter().rev().find(|one| is_mine(one.fun) || self.eyes.is_owned(one.fun) && !view.is_only_told(one.fun, listed));
                if let Some(who) = who.filter(|one| is_mine(one.fun)) {
                    let key = Key::Call(who.place.line, listed);
                    let blame = if view.is_only_told(who.fun, listed) { told(who.place.line) } else { Blame::sure(key.clone()) };
                    self.checks.told.insert(key);
                    return Some(blame);
                }
                // On its way the value may have gone from here to there
                let mine = path.frames.iter().rev().find(|one| below == path.frames.len() && is_mine(one.fun))?;
                Some(Blame { keys: vec![Key::Call(mine.place.line, listed)], why: Some("it's handed over as a type, and nobody can tell who has done that") })
            }
            None => {
                // It comes out of a global. Which line has named that?
                let sites = |fun: Fun| self.eyes.sites(fun).into_iter().filter(|one| !one.is_call && one.listed == listed);
                let mut lines: Vec<u32> = self.checks.own.iter().flat_map(|one| sites(*one)).map(|one| one.line).collect();
                lines.sort_unstable();
                lines.dedup();
                let is_mine = !path.frames.iter().any(|one| !self.checks.own.contains(&one.fun) && sites(one.fun).next().is_some());
                let why = (lines.len() > 1 || !is_mine).then_some("it's called out of a table, and nobody can tell which line has named that");
                (!lines.is_empty()).then(|| Blame { keys: lines.into_iter().map(|one| Key::Call(one, listed)).collect(), why })
            }
        }
    }

    /// Can anything behind this name be about the function that somebody asks about? What's undefined is about everybody.
    pub fn counts(&self, unit: u32, name: SymId) -> bool {
        let behind = self.eyes.behind(unit, name);
        behind.0 || behind.1.iter().any(|one| self.checks.own.contains(one)) || !behind.1.is_empty() && !self.eyes.view.is_safe()
    }

    /// It has a place in the list. Or it's asked about right now, and that can also be a closure that only lies in a constant.
    fn answers_for(&self, fun: Fun) -> bool {
        self.checks.own.contains(&fun) || self.eyes.is_owned(fun)
    }

    /// The innermost function that somebody answers for. What the others do on their way is its doing.
    pub fn owned<'p>(&self, path: &'p Path) -> Option<&'p Frame> {
        path.frames.iter().rev().find(|one| self.answers_for(one.fun))
    }

    /// The whole number that a function gets as this input.
    fn input_number(&mut self, memory: &mut Memory, fun: Fun, on: usize, args: &[Value]) -> Res<Term> {
        let function = self.eyes.function(fun);
        let Ok(inputs) = &function.inputs else { return give_up("calls something in an odd way") };
        let bits = function.here.size_of(inputs[on].ty) as u8 * 8;
        let kind = Kind::Num(bits);
        let value = match inputs[on].parts[..] {
            [Part::Loaded(at, 0)] => args.get(at as usize).cloned(),
            [Part::Address(at)] => match args.get(at as usize) {
                Some(Value::One(from)) => Some(self.load(memory, *from, &kind, false)?),
                _ => None,
            },
            _ => None,
        };
        let Some(Value::One(Atom::Num(number))) = value else { return give_up("calls something with a number that isn't known") };
        if !self.terms.is_set(number) {
            return give_up(NEVER_SET);
        }
        Ok(self.terms.resize(number, bits, false))
    }

    /// The same inputs for the function that checks them. They may have other places there.
    fn same_args(&mut self, fun: Fun, helper: Fun, args: &[Value]) -> Res<Vec<Value>> {
        let (from, to) = (self.eyes.function(fun), self.eyes.function(helper));
        let odd = || give_up("calls something with a limit that nobody can work out");
        let (Ok(inputs), Ok(same)) = (&from.inputs, &to.inputs) else { return odd() };
        let mut found = vec![None; to.params.len()];
        for (one, other) in std::iter::zip(inputs, same) {
            if one.parts.len() != other.parts.len() {
                return odd();
            }
            for (one, other) in std::iter::zip(&one.parts, &other.parts) {
                match (*one, *other) {
                    (Part::Loaded(from, at), Part::Loaded(to, other_at)) if at == other_at => found[to as usize] = args.get(from as usize).cloned(),
                    (Part::Address(from), Part::Address(to)) => found[to as usize] = args.get(from as usize).cloned(),
                    _ => return odd(),
                }
            }
        }
        found.into_iter().collect::<Option<Vec<_>>>().map_or_else(odd, Ok)
    }

    /// Does it always fit here?
    fn judge(&mut self, memory: &Memory, blame: &Blame, fits: Term) {
        if self.example.is_some() {
            if self.terms.value(fits) == Some(0) && blame.why.is_none() {
                self.checks.shown.extend(&blame.keys);
                self.checks.is_done = self.checks.forbidden == Needs::NOTHING; // it may still get to that
            }
            return;
        }
        if let Some(why) = &memory.doubt {
            self.checks.doubt(blame, why);
        }
        if memory.facts.decide(&mut self.terms, fits) == Some(true) {
            return;
        }
        if let Some(why) = blame.why {
            return self.checks.doubt(blame, &why.into());
        }
        let not = self.terms.not(fits);
        self.may_be(memory, blame.keys[0], not, "it may not fit, but no input shows that");
    }

    /// If this can be true, an example has to show it.
    fn may_be(&mut self, memory: &Memory, key: Key, what: Term, why: &str) {
        match self.good_example(memory, what).0 {
            Found::No => {}
            Found::Unknown => self.checks.doubt(&Blame::sure(key), &"nobody can work out whether it fits".into()),
            Found::Yes(values) => {
                self.checks.doubt(&Blame::sure(key), &why.into());
                let picked = self.good_picks(memory, &values);
                self.checks.examples.push((key, values, picked));
            }
        }
    }

    /// The function in question gives its answer.
    pub fn gave(&mut self, path: &mut Path, value: &Value) -> Res<()> {
        if self.checks.quiet.is_some() {
            return Ok(());
        }
        self.lose(&path.memory, &pieces_of(std::slice::from_ref(value)));
        self.lose_inputs(path);
        for rule in self.checks.answers.clone() {
            let blame = Blame::sure(Key::Answer(rule.limit));
            let Test::Ranges(ranges, signed) = &rule.test else { continue };
            match value {
                Value::One(Atom::Num(number)) if self.terms.is_set(*number) => {
                    let fits = self.fits(*number, ranges, *signed);
                    self.judge(&path.memory, &blame, fits);
                }
                Value::One(Atom::Num(_) | Atom::Junk) => self.checks.doubt(&blame, &NEVER_SET.into()),
                // any other: ends as unsure
                _ => self.checks.doubt(&blame, &"gives something that nobody can work out".into()),
            }
        }
        Ok(())
    }

    /// What lies behind the inputs belongs to whoever has called it.
    fn lose_inputs(&mut self, path: &Path) {
        let first = &path.frames[0];
        let inputs: Vec<Value> = first.body.params.iter().map(|one| first.registers[one.0.at()].clone()).collect();
        self.lose(&path.memory, &pieces_of(&inputs));
    }

    /// A path has come to its end without an answer. Without a reason, it crashed or ended the program, and that's no answer.
    pub fn ended(&mut self, path: &Path, why: Option<Text>) {
        self.lose_inputs(path); // whoever catches the crash has what lies behind them
        self.lost_in_start |= self.example.is_some() && why.is_some() && path.frames.iter().skip(1).any(|one| self.eyes.is_start(one.fun));
        let to = match &mut self.checks.quiet {
            Some(seen) => {
                seen.has_crashed |= why.is_none();
                &mut seen.lost
            }
            None => &mut self.checks.incomplete,
        };
        if let Some(why) = why.filter(|_| self.example.is_none()) {
            to.get_or_insert(why);
        }
    }

    /// The language doesn't say what happens here. So whatever it gives, it isn't what anybody has promised.
    pub fn is_undefined(&mut self, path: &Path, why: &str) {
        let yes = self.terms.yes();
        self.undefined.push((path.memory.clone(), yes, why.into()));
        self.may_be_undefined();
    }

    pub fn may_be_undefined(&mut self) {
        let all = std::mem::take(&mut self.undefined);
        for (memory, what, why) in if self.checks.quiet.is_none() { all } else { vec![] } {
            let keys: Vec<Key> = self.checks.answers.iter().map(|one| Key::Answer(one.limit)).collect();
            if self.example.is_some() {
                self.checks.shown.extend(keys);
                self.checks.is_done = true;
            } else {
                keys.into_iter().for_each(|key| self.may_be(&memory, key, what, &why));
            }
        }
    }

    /// From here on, nobody knows what the program does: maybe something that its language doesn't define. The path only goes on as if all were well, and
    /// so it says nothing about what it comes to, and nothing about what it doesn't come to either.
    pub fn nothing_is_sure(&mut self, path: &Path, why: &Text) {
        if let Some(seen) = &mut self.checks.quiet {
            seen.doubt.get_or_insert_with(|| why.clone());
            return;
        }
        if self.example.is_some() {
            return;
        }
        let mut keys: Vec<Key> = self.checks.answers.iter().map(|one| Key::Answer(one.limit)).collect();
        keys.extend(self.checks.forbids_something().then_some(Key::Breaks));
        let first = &path.frames[0];
        let view = self.eyes.view;
        let (sites, is_again) = self.checks.sites.get_or_insert_with(|| {
            let sites = self.checks.own.iter().flat_map(|one| view.sites(*one).into_iter().map(|site| (*one, site)));
            (sites.collect(), view.calls_itself(first.fun))
        });
        if !sites.is_empty() {
            let to_come: FxHashSet<(u32, usize)> = to_come(view, first, &mut self.checks.to_come).into_iter().filter_map(|one| Some((one.0, view.rules(one.1)?.listed))).collect();
            // What was only handed on can be called at any time
            let can_come = |one: &&(Fun, Site)| *is_again || one.0 != first.fun || !one.1.is_call || to_come.contains(&(one.1.line, one.1.listed));
            keys.extend(sites.iter().filter(can_come).map(|one| Key::Call(one.1.line, one.1.listed)));
        }
        self.checks.doubt(&Blame { keys, why: None }, why);
    }

    /// Something that nobody looks into gets these values, and can call what's in them.
    pub fn handed_away(&mut self, path: &Path, fun: Option<Fun>, args: &[Value]) {
        if self.example.is_none() {
            self.checks.away.extend(fun.map(Target::Fun));
            self.lose(&path.memory, &pieces_of(args));
        }
    }

    /// What this function gives according to its own lines, for which it isn't looked into. None: they aren't known to be right.
    pub fn lines_say(&mut self, path: &mut Path, fun: Fun, args: &[Value]) -> Res<Option<Vec<Rule>>> {
        if self.checks.trusted.get(&fun) != Some(&true) {
            return Ok(None);
        }
        // The proof of its lines took for granted that addresses are good wherever it follows them. Whoever hands on what it got itself relies on that, too
        let function = self.eyes.function(fun);
        let is_good = |(arg, (_, kind)): (&Value, &(Reg, Kind))| pieces_of(std::slice::from_ref(arg)).iter().all(|one| self.is_as_handed(&path.memory, one.val, *kind == Kind::Address));
        if function.here.raw_addresses() && !std::iter::zip(args, &function.params).all(is_good) {
            return Ok(None);
        }
        // .. and for granted that everything was set
        let parts = function.inputs.iter().flatten().flat_map(|input| input.parts.iter().map(move |part| (input.ty, part)));
        if parts.filter_map(|(ty, part)| Some((ty, part, args.get(match *part { Part::Loaded(at, _) | Part::Address(at) => at as usize })?))).any(|(ty, part, arg)| self.has_unset(&path.memory, &function.here, ty, part, arg)) {
            return Ok(None);
        }
        let Some(rules) = self.eyes.rules(fun).cloned() else { return Ok(None) };
        for (on, rule) in &rules.inputs {
            let Test::Ranges(ranges, signed) = &rule.test else { return Ok(None) };
            let number = self.input_number(&mut path.memory, fun, *on, args)?;
            let fits = self.fits(number, ranges, *signed);
            if path.memory.facts.decide(&mut self.terms, fits) != Some(true) {
                return Ok(None);
            }
        }
        Ok(Some(rules.answers.iter().filter(|one| matches!(one.test, Test::Ranges(..))).cloned().collect()))
    }

    // --- how an example is written

    /// `month = 12, year = 1900`: what the function has looked at.
    fn describe(&mut self, fun: Fun) -> String {
        let function = self.eyes.function(fun);
        let (here, Ok(inputs)) = (&function.here, &function.inputs) else { return String::new() };
        let mut found = vec![];
        for (at, input) in inputs.iter().enumerate().filter(|one| !here.is_empty(one.1.ty)) {
            let Some(&source) = self.known_sources.get(&(None, Way::Input(at as u32))) else { continue };
            if let Some(text) = self.shown(source, here, input.ty, 0) {
                found.push(format!("{} = {text}", input.name));
            }
        }
        if found.is_empty() { "whatever it gets".into() } else { found.join(", ") }
    }

    fn used(&self, source: Source, part: u32) -> Option<u128> {
        self.example.as_ref()?.used.get(&(source, part)).copied()
    }

    /// None: nobody has looked at it.
    fn shown(&mut self, source: Source, here: &Here, ty: TypeId, depth: usize) -> Option<String> {
        if depth > 8 {
            return Some("..".into());
        }
        let below = |machine: &Self, way: Way| machine.known_sources.get(&(Some(source), way)).copied();
        match &here.types()[ty.at()] {
            Type::Num { bits, signed, shown: how, .. } => Some(shown(self.used(source, 0)?, *bits, *signed, *how)),
            Type::Float { bits } => {
                let value = self.used(source, 0)?;
                Some(if *bits == 32 { format!("{:?}", f32::from_bits(value as u32)) } else { format!("{:?}", f64::from_bits(value as u64)) })
            }
            Type::Address { to, .. } => {
                if self.example.as_ref()?.used_picks.get(&source) == Some(&0) {
                    return Some("null".into());
                }
                if let Some(&first) = self.example.as_ref()?.same.get(&source) {
                    let same = self.shown(first, here, ty, depth + 1);
                    return Some(same.map_or("the same one".into(), |one| format!("{one} (the same one)")));
                }
                let inner = below(self, Way::Behind)?;
                self.shown(inner, here, *to, depth + 1)
            }
            Type::List { item, is_text, .. } => {
                let count = self.used(source, 1)?;
                let each = self.elements(below(self, Way::Behind), here, *item, count, depth);
                if !is_text {
                    return Some(each.map_or(format!("a list with {count} elements"), |all| format!("[{}]", all.join(", "))));
                }
                // Some languages have bytes in a text, others have letters
                let letter = |one: &String| if one == "_" { Some("a".to_string()) } else { Some(one.strip_prefix('\'')?.strip_suffix('\'')?.replace('"', "\\\"")) };
                if let Some(text) = each.as_ref().and_then(|all| all.iter().map(letter).collect::<Option<String>>()) {
                    return Some(format!("\"{text}\""));
                }
                let bytes: Option<Vec<u8>> = each.and_then(|all| all.iter().map(|one| if one == "_" { Some(b'a') } else { one.parse().ok() }).collect());
                Some(bytes.map_or(format!("a text with {count} bytes"), |all| format!("{:?}", String::from_utf8_lossy(&all))))
            }
            Type::Array { item, count } => {
                let all = self.elements(Some(source), here, *item, *count as u128, depth)?;
                all.iter().any(|one| one != "_").then(|| format!("[{}]", all.join(", ")))
            }
            Type::Struct { name, fields, .. } => self.fields(source, here, name, fields, 0, depth),
            Type::Choice { cases, tag_bits, .. } => {
                if let Some(tag) = self.used(source, 0) {
                    let bits = *tag_bits;
                    return Some(cases.iter().find(|one| one.tag == Some(tag)).map_or(signed(tag, bits).to_string(), |one| one.name.to_string()));
                }
                let case = *self.example.as_ref()?.used_picks.get(&source)?;
                let one = &cases[case as usize];
                self.fields(source, here, &one.name, &one.fields, case, depth).or(Some(one.name.to_string()))
            }
            Type::Code => Some(if self.example.as_ref()?.used_picks.get(&source) == Some(&0) { "null" } else { "a function" }.into()),
            Type::Unknown { .. } => None,
        }
    }

    fn elements(&mut self, source: Option<Source>, here: &Here, item: TypeId, count: u128, depth: usize) -> Option<Vec<String>> {
        if count > 40 {
            return None;
        }
        let stride = here.size_of(item) as u128;
        let mut found = vec![];
        for at in 0..count {
            let place = self.terms.number(at * stride, 64);
            let one = self.known_sources.get(&(source, Way::At(place))).copied().filter(|_| source.is_some());
            found.push(one.and_then(|one| self.shown(one, here, item, depth + 1)).unwrap_or("_".into()));
        }
        Some(found)
    }

    /// `Shelf { sold: 3 }`, or `Some(3)` if the fields only have numbers. Fields without a name are nothing that people have written.
    fn fields(&mut self, source: Source, here: &Here, name: &str, fields: &[Field], case: u32, depth: usize) -> Option<String> {
        if fields.is_empty() {
            return (!name.is_empty()).then(|| name.to_string());
        }
        let mut found = vec![];
        let mut is_known = false;
        let is_numbered = fields.iter().all(|one| one.name.is_empty() || one.name.parse::<u32>().is_ok());
        for (at, field) in fields.iter().enumerate() {
            let inner = self.known_sources.get(&(Some(source), Way::Field(case, at as u32))).copied();
            let text = inner.and_then(|one| self.shown(one, here, field.ty, depth + 1));
            is_known |= text.is_some();
            if field.name.is_empty() {
                continue; // it's there for the language and not for people
            }
            let text = text.unwrap_or("_".into());
            found.push(if is_numbered { text } else { format!("{}: {text}", field.name) });
        }
        if found.is_empty() {
            return (is_known && !name.is_empty()).then(|| name.to_string());
        }
        if name.is_empty() && is_numbered && found.len() == 1 {
            return found.pop().filter(|_| is_known);
        }
        let name = if name.starts_with('(') { "" } else { name };
        is_known.then(|| if is_numbered { format!("{name}({})", found.join(", ")) } else { format!("{name} {{ {} }}", found.join(", ")) })
    }
}
