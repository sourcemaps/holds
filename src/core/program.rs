//! All units together: which function or global does a name mean, seen from one of them?

use super::needs::Hidden;
use super::form::{Function, Global, HIDDEN_CODE, Is, MORE_INPUTS, Place, SymId, Symbol, Text, Unit};
use super::view::{Body, Content};
use super::words::Needs;
use super::look::{Bodies, Calls, Does, Has, Keeps, Look, Outside, Own, Runs, Writes};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, LazyLock};

/// A function of the program: its unit, and its place there.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Fun(pub u32, pub u32);

/// A global in the same way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Glob(pub u32, pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Target {
    Fun(Fun),
    Glob(Glob),
    /// Nobody has a body for it here.
    Outside,
}

impl From<Fun> for Target {
    fn from(one: Fun) -> Target {
        Target::Fun(one)
    }
}

impl From<Glob> for Target {
    fn from(one: Glob) -> Target {
        Target::Glob(one)
    }
}

impl Fun {
    pub fn of(one: Target) -> Option<Fun> {
        if let Target::Fun(one) = one { Some(one) } else { None }
    }
}

impl Glob {
    pub fn of(one: Target) -> Option<Glob> {
        if let Target::Glob(one) = one { Some(one) } else { None }
    }
}

/// What a start does besides setting its own globals.
#[derive(Clone, Copy, Hash)]
pub struct Start {
    /// It has been seen running, so that's what it really does, and not only what its names say.
    pub is_seen: bool,
    pub needs: Needs,
    /// It may need more than that.
    pub is_open: bool,
    pub may_crash: bool,
    pub changes_others: bool,
}

/// All proofs look at the same one, so nothing in here changes while they run. What one of them fetches, only its own machine knows.
#[derive(Clone)]
pub struct Program {
    units: Arc<Vec<Arc<Unit>>>,
    names: FxHashMap<Text, Target>,
    /// The variables of `Unit::outer` that have no body in the look, and the unit that has been made for them.
    outer: FxHashMap<Text, Target>,
    outer_unit: u32,
    pub outside: Arc<FxHashMap<Text, Outside>>,
    /// Those that can do anything although the language part has said less. It never meant anybody to look into their bodies.
    unseen: FxHashSet<Text>,
    /// Those of which nobody has said yet what they do. They aren't in `outside`, so for the search and for every proof it's as if nobody had heard of them.
    unasked: FxHashSet<Text>,
    own: Option<Arc<Own>>,
    /// What the table says about functions of the library whose own code is there as well. Only after `with_own`.
    words: FxHashMap<Text, Outside>,
    told: FxHashSet<Fun>,
    /// See `Own::goes_in`.
    goes_in: FxHashSet<Fun>,
    bodies: Option<Arc<dyn Bodies>>,
    /// See `Bodies::besides`.
    besides: Option<FxHashMap<Text, u64>>,
    shown: Option<fn(&str) -> String>,
    pub tables_are_open: bool,
    /// Is there a unit with `globals_stay`?
    has_staying: bool,
    crashes_plainly: Option<fn(&str) -> bool>,
    pub numbers_stay_numbers: bool,
    pub others_write_any_time: bool,
    pub deep_calls_crash: bool,
    pub is_safe: bool,
    /// Everything that only runs once.
    pub starts: FxHashSet<Fun>,
    /// Every global that one of them may write. Nobody ever sees what these have in them before that.
    pub set_up: FxHashSet<Glob>,
    /// The starts that have run, which constants stand for the globals that they've written, and what else they do.
    done: FxHashMap<Fun, (Vec<Glob>, Start)>,
    /// What the others need, as far as their names say it.
    named: FxHashMap<Fun, (Needs, bool)>,
    instead: FxHashMap<Glob, Glob>,
    /// The units that they've left behind, and what the first constants in there stand for.
    kept: FxHashMap<u32, Vec<Glob>>,
    /// What the names in the units mean that they've left behind.
    links: FxHashMap<(u32, SymId), Target>,
    /// See `Look::listed`.
    listed: Arc<FxHashMap<Text, Needs>>,
    listed_within: FxHashMap<Fun, Needs>,
    /// What the list says of functions with a body, and the search doesn't find in there. `None`: nobody has searched yet.
    hidden: Option<Arc<Hidden>>,
}

/// What there is, and what the names in there mean. A machine also knows that of the units that it has fetched, and nobody else does (`view::Eyes`).
pub trait Names {
    fn function(&self, one: Fun) -> Body;
    fn global(&self, one: Glob) -> Content;
    fn target(&self, unit: u32, symbol: SymId) -> Target;
    fn outside(&self, name: &Text) -> Option<&Outside>;
}

impl Program {
    pub fn new(look: &Look) -> Self {
        let mut units = look.units.clone();
        let (mut names, mut outer, outer_unit) = (FxHashMap::default(), FxHashMap::default(), units.len() as u32);
        for (at, unit) in units.iter().enumerate() {
            add_names(&mut names, at as u32, unit);
        }
        // What several units say about the same one, and what's sure of that
        let mut found: BTreeMap<Text, (u64, u64)> = BTreeMap::default();
        for (unit, one) in units.iter().flat_map(|unit| unit.outer.iter().map(move |one| (unit, one))) {
            let known = found.entry(unit.name(one.symbol).clone()).or_insert((0, one.align));
            *known = (known.0.max(one.size), known.1.min(one.align));
        }
        found.retain(|name, _| !names.contains_key(name));
        if !found.is_empty() {
            let mut unit = Unit { files: vec!["".into()], globals_stay: units.iter().any(|one| one.globals_stay), ..Unit::default() };
            for (name, (size, align)) in found {
                let symbol = unit.symbol(&name);
                unit.add_global(Global { symbol, size, align, parts: vec![], is_constant: false, may_get_code: true, place: Place::default() });
            }
            add_names(&mut outer, outer_unit, &unit);
            units.push(Arc::new(unit));
        }
        let (mut outside, mut unseen, mut unasked) = (look.outside.clone(), FxHashSet::default(), FxHashSet::default());
        debug_assert!(outside.values().all(|one| !one.is_unasked() || one.does == Does::Anything), "whoever says what a function does has answered, and may not leave it unasked");
        if outside.values().any(Outside::is_unasked) {
            Arc::make_mut(&mut outside).retain(|name, one| !(one.is_unasked() && unasked.insert(name.clone())));
        }
        // What a crash needs on its way counts for nobody, and it has to stay one
        let crashes = |name: &Text| [Some(&*look.outside), look.own.as_ref().map(|one| &one.outside)].into_iter().flatten().any(|one| one.get(name).is_some_and(|one| one.does == Does::Crashes));
        let mut listed = look.listed.clone();
        if listed.keys().any(crashes) {
            Arc::make_mut(&mut listed).retain(|name, _| !crashes(name));
        }
        for (name, more) in listed.iter() {
            if outside.get(name).is_some_and(|one| one.needs.and_listed(*more) != one.needs) {
                let one = Arc::make_mut(&mut outside).get_mut(name).unwrap();
                one.needs = one.needs.and_listed(*more);
            }
        }
        if !outside.values().all(is_consistent) {
            for (name, one) in Arc::make_mut(&mut outside).iter_mut().filter(|one| !is_consistent(one.1)) {
                one.does = Does::Anything;
                unseen.insert(name.clone());
            }
        }
        Program { outer, outer_unit, units: Arc::new(units), names, outside, unseen, unasked, own: look.own.clone(), listed, listed_within: FxHashMap::default(), hidden: None, words: FxHashMap::default(), told: FxHashSet::default(), goes_in: FxHashSet::default(), bodies: look.bodies.clone(), besides: look.bodies.as_ref().and_then(|one| one.besides()).map(|one| one.into_iter().collect()), shown: look.shown, tables_are_open: look.tables_are_open, has_staying: look.units.iter().any(|one| one.globals_stay), crashes_plainly: look.crashes_plainly, numbers_stay_numbers: look.numbers_stay_numbers, others_write_any_time: look.others_write_any_time, deep_calls_crash: look.deep_calls_crash, is_safe: look.is_safe, starts: FxHashSet::default(), set_up: FxHashSet::default(), done: FxHashMap::default(), named: FxHashMap::default(), instead: FxHashMap::default(), kept: FxHashMap::default(), links: FxHashMap::default() }
    }

    /// The same with the library's own code, for the search for needs alone. Everything that was there before keeps its number. `None`: there's no such code.
    pub fn with_own(&self) -> Option<Program> {
        let own = self.own.clone()?;
        let mut all = Program { own: None, ..self.clone() };
        let (units, outside) = (Arc::make_mut(&mut all.units), Arc::make_mut(&mut all.outside));
        for (name, one) in &own.outside {
            if all.names.contains_key(name) || all.unasked.contains(name) {
                continue;
            }
            if one.is_unasked() {
                all.unasked.insert(name.clone());
            } else {
                outside.entry(name.clone()).or_insert_with(|| Outside { needs: one.needs.and_listed(self.listed.get(name).copied().unwrap_or_default()), ..one.clone() });
            }
        }
        // By their functions and not by `names`: most of them are private in their unit, and several units may have the same one
        for (unit, at) in units.iter().zip(0..).filter(|_| !own.told.is_empty()) {
            for (name, one) in unit.functions.iter().map(|one| unit.name(one.symbol)).zip(0..).filter(|one| own.told.contains(one.0)) {
                if let Some(known) = outside.remove(name) {
                    all.words.insert(name.clone(), known);
                }
                if all.words.contains_key(name) {
                    all.told.insert(Fun(at, one));
                }
            }
        }
        for unit in &own.units {
            let at = units.len() as u32;
            for symbol in unit.symbols.iter().filter(|one| !one.is_private && !all.names.contains_key(&one.name)) {
                if let Is::Function(one) = symbol.is
                    && let Some(known) = outside.remove(&symbol.name)
                {
                    all.told.insert(Fun(at, one));
                    all.words.insert(symbol.name.clone(), known);
                } else if symbol.is != Is::Elsewhere {
                    outside.remove(&symbol.name);
                }
                if symbol.is != Is::Elsewhere {
                    all.unasked.remove(&symbol.name);
                }
            }
            add_names(&mut all.names, at, unit);
            units.push(unit.clone());
        }
        for (unit, at) in units.iter().zip(0..).filter(|_| !own.goes_in.is_empty()) {
            all.goes_in.extend(unit.functions.iter().zip(0..).filter(|one| own.goes_in.contains(unit.name(one.0.symbol))).map(|one| Fun(at, one.1)));
        }
        Some(all)
    }

    /// Other bodies for some functions, which do the same, and the names that they have on top.
    pub fn put(&mut self, new: super::within::Changes) {
        let units = Arc::make_mut(&mut self.units);
        for (at, names) in new.names {
            let unit = Arc::make_mut(&mut units[at as usize]);
            for (name, target) in names {
                if target != Target::Outside {
                    self.links.insert((at, SymId::new(unit.symbols.len())), target);
                }
                unit.symbols.push(Symbol { name, is: Is::Elsewhere, is_private: true });
            }
        }
        self.listed_within = new.listed;
        for (one, body) in new.bodies {
            Arc::make_mut(&mut units[one.0 as usize]).functions[one.1 as usize] = body;
        }
    }

    /// What the table says about a function whose own code is there as well. Both are true.
    pub fn words(&self, name: &str) -> Option<&Outside> {
        self.words.get(name)
    }

    pub fn has_words(&self) -> bool {
        !self.told.is_empty()
    }

    /// What a list says about this function of the library, or about those that have been put into it (`within`): nobody sees their names any more.
    pub fn list_says(&self, one: Fun) -> Needs {
        if self.listed.is_empty() {
            return Needs::NOTHING;
        }
        self.list_names(one).map_or(Needs::NOTHING, |one| one.1) | self.listed_within.get(&one).copied().unwrap_or_default()
    }

    /// The name that a list has for this function of the library, and what it says about that one alone.
    pub fn list_names(&self, one: Fun) -> Option<(Text, Needs)> {
        let unit = &self.units[one.0 as usize];
        let function = function(unit, one);
        let (name, needs) = self.listed.get_key_value(unit.name(function.symbol)).filter(|_| !function.is_ours)?;
        Some((name.clone(), *needs))
    }

    pub fn has_list(&self) -> bool {
        !self.listed.is_empty()
    }

    /// The search is over, and this is what it hasn't found in the bodies of functions, although a list says it.
    pub fn hides(&mut self, all: Hidden) {
        self.hidden = Some(Arc::new(all));
    }

    /// What this function needs according to a list, although its body doesn't show it. So whoever gets to it needs that, whatever he sees in there. `true`: nobody knows yet whether there's any.
    pub fn hidden(&self, one: Fun) -> (Needs, bool) {
        match &self.hidden {
            Some(all) => (all.of.get(&one).copied().unwrap_or_default(), false),
            None => (Needs::NOTHING, self.list_says(one) != Needs::NOTHING),
        }
    }

    /// The same for a body that only a proof has fetched. There, all that says which function it is is its name. If nobody has searched in that one, nobody has found anything in it, and all that the list says counts.
    pub fn hidden_by(&self, name: &str) -> (Needs, bool) {
        let says = self.listed.get(name).copied().unwrap_or_default();
        match &self.hidden {
            Some(all) => (all.named.get(name).copied().unwrap_or(says), false),
            None => (Needs::NOTHING, says != Needs::NOTHING),
        }
    }

    /// Does this one go into its callers although it calls nobody?
    pub fn goes_in(&self, one: Fun) -> bool {
        self.goes_in.contains(&one)
    }

    /// Has this one such words?
    pub fn is_told(&self, one: Fun) -> bool {
        self.told.contains(&one)
    }

    pub fn unit(&self, at: u32) -> Arc<Unit> {
        self.units[at as usize].clone()
    }

    pub fn units(&self) -> Arc<Vec<Arc<Unit>>> {
        self.units.clone()
    }

    pub fn named(&self, name: &str) -> Target {
        self.names.get(name).or_else(|| self.outer.get(name)).copied().unwrap_or(Target::Outside)
    }

    /// Does somebody else have this variable?
    pub fn is_outer(&self, one: Glob) -> bool {
        one.0 == self.outer_unit && !self.outer.is_empty()
    }

    /// What this name means in this unit.
    pub fn target(&self, unit: u32, symbol: SymId) -> Target {
        let here = &self.units[unit as usize];
        let found = match here.symbols[symbol.at()].is {
            Is::Function(at) => Target::Fun(Fun(unit, at)),
            Is::Global(at) => Target::Glob(Glob(unit, at)),
            Is::Elsewhere if self.links.is_empty() => self.named(here.name(symbol)),
            Is::Elsewhere => self.links.get(&(unit, symbol)).copied().unwrap_or_else(|| self.named(here.name(symbol))),
        };
        match found {
            Target::Glob(one) if !self.instead.is_empty() => Target::Glob(self.instead.get(&one).copied().unwrap_or(one)),
            Target::Fun(_) | Target::Glob(_) | Target::Outside => found,
        }
    }

    /// This start has run, and that's what it has left behind. The first globals in this unit stand for these.
    pub fn begun(&mut self, first: Fun, unit: Unit, links: Vec<Option<Target>>, globals: &[Glob], start: Start) {
        self.done.insert(first, (globals.to_vec(), start));
        if globals.is_empty() {
            return;
        }
        let units = Arc::make_mut(&mut self.units);
        let number = units.len() as u32;
        units.push(Arc::new(unit));
        self.kept.insert(number, globals.to_vec());
        self.instead.extend(std::iter::zip(globals, 0..).map(|(one, at)| (*one, Glob(number, at))));
        self.links.extend(std::iter::zip((0..).map(SymId::new), links).filter_map(|(at, one)| Some(((number, at), one?))));
    }

    /// Which global does this constant stand for?
    pub fn before(&self, one: Glob) -> Option<Glob> {
        self.kept.get(&one.0)?.get(one.1 as usize).copied()
    }

    /// Has a start left this behind?
    pub fn is_kept(&self, one: Glob) -> bool {
        self.kept.contains_key(&one.0)
    }

    /// Has it run already, and what it has written is constant now? Then it can't run once more.
    pub fn is_done(&self, one: Fun) -> bool {
        self.done.get(&one).is_some_and(|one| !one.0.is_empty())
    }

    /// What it does besides setting its own globals.
    pub fn start(&self, one: Fun) -> Start {
        match (self.done.get(&one), self.named.get(&one)) {
            (Some(done), _) => done.1,
            (None, Some(&(needs, is_open))) => Start { is_seen: false, needs, is_open, may_crash: true, changes_others: true },
            (None, None) => Start { is_seen: false, needs: Needs::NOTHING, is_open: true, may_crash: true, changes_others: true },
        }
    }

    /// What all starts need, as soon as somebody knows it.
    pub fn starts_need(&mut self, of: impl Fn(Fun) -> Option<(Needs, bool)>) {
        self.named = self.starts.iter().filter_map(|one| Some((*one, of(*one)?))).collect();
    }

    /// The globals that this start has written. In all other functions, constants stand for them.
    pub fn written_by(&self, first: Fun) -> &[Glob] {
        self.done.get(&first).map_or(&[], |all| &all.0)
    }

    /// The globals of `Unit::globals_stay` that this function gets to, the nearest first, up to so many.
    pub fn staying(&self, from: Fun, most: usize) -> Vec<Glob> {
        if !self.has_staying {
            return vec![];
        }
        let units = self.units();
        let (mut found, mut seen, mut todo) = (vec![], FxHashSet::default(), VecDeque::from([Target::Fun(from)]));
        while let Some(one) = todo.pop_front().filter(|_| found.len() < most && seen.len() < 1000) {
            if let Target::Glob(at) = one
                && units[at.0 as usize].globals_stay
                && !global(&units[at.0 as usize], at).is_constant
            {
                found.push(at);
            }
            super::rules::mentions(self, one, &mut |_, _, below| if seen.insert(below) { todo.push_back(below) });
        }
        found
    }

    /// Every name that means something here, or that somebody knows something about.
    pub fn known_names(&self) -> impl Iterator<Item = Text> + '_ {
        self.names.keys().chain(self.outer.keys()).chain(self.outside.keys()).chain(self.besides.iter().flat_map(|one| one.keys())).cloned().chain([MORE_INPUTS.into(), HIDDEN_CODE.into()])
    }

    /// The mark of the bodies that somebody can fetch, if there are any, see `Bodies::mark`.
    pub fn library(&self) -> Option<Option<u64>> {
        self.bodies.as_ref().map(|one| one.mark())
    }

    /// What's different if somebody fetches this name, see `Bodies::besides`. 0: nothing is.
    pub fn library_of(&self, name: &str) -> Option<u64> {
        self.besides.as_ref().map(|one| one.get(name).copied().unwrap_or(0))
    }

    /// For a name without a body: maybe somebody can fetch a unit that has one.
    pub fn fetch(&self, name: &str) -> Option<Arc<Unit>> {
        self.bodies.as_ref()?.find(name)
    }

    /// As people write it.
    pub fn shown(&self, name: &str) -> String {
        self.shown.map_or(name.into(), |shown| shown(name))
    }

    /// May somebody set a function that runs at each crash, before anybody cleans up?
    pub fn has_crash_hook(&self) -> bool {
        self.crashes_plainly.is_some()
    }

    /// What's known about a name of which the body doesn't count: there's none, or the language part knows better than the body.
    /// Whoever catches this crash gets nothing that has functions of its own.
    pub fn crashes_plainly(&self, name: &str) -> bool {
        self.crashes_plainly.is_some_and(|is_plain| is_plain(name))
    }

    pub fn outside(&self, name: &str) -> Option<&Outside> {
        // Whoever gets them as `...` finds something in there that could be anything, and what he does with that stands in his body. So all that's left to say is that he has them.
        // If he has no body, what he does himself is said where he gets called
        static MORE: Outside = Outside { needs: Needs::NOTHING, open: None, calls: Calls::Nobody, runs: Runs::All, has: Has::Inputs, writes: Writes::Nothing, keeps: Keeps::Everything, is_alone: true, by_types: false, hands_on: &[], is_twice: false, does: Does::Anything, waits: false, does_no_more: false, code_is_open: false };
        // Whoever knows the type that's hidden there calls it by its name
        static HIDDEN: Outside = Outside::quiet();
        match name {
            MORE_INPUTS => Some(&MORE),
            HIDDEN_CODE => Some(&HIDDEN),
            _ => self.outside.get(name),
        }
    }

    /// The global with this name, if a unit has one that everybody can see.
    pub fn global_named(&self, name: &str) -> Option<Glob> {
        if let Some(Target::Glob(one)) = self.names.get(name) { Some(*one) } else { None }
    }

    /// Has the language part heard of it, but nobody has said yet what it does?
    pub fn is_unasked(&self, name: &str) -> bool {
        self.unasked.contains(name)
    }

    /// May a proof look for a body of this one, if there's none in the units?
    pub fn is_followed(&self, name: &str) -> bool {
        !self.unseen.contains(name)
    }
}

/// After these, a thread sees what others have written before, or a function runs that has been told to somebody before (`raise`). POSIX has the list, under
/// "Memory Synchronization". After all others, whoever looks at what another thread writes has undefined behaviour.
const WAITS: &str = "pthread_create pthread_join pthread_exit pthread_once pthread_barrier_wait pthread_spin_lock pthread_spin_trylock pthread_spin_unlock \
    pthread_mutex_lock pthread_mutex_trylock pthread_mutex_timedlock pthread_mutex_clocklock pthread_mutex_unlock pthread_cond_wait pthread_cond_timedwait \
    pthread_cond_clockwait pthread_cond_signal pthread_cond_broadcast pthread_rwlock_rdlock pthread_rwlock_tryrdlock pthread_rwlock_timedrdlock \
    pthread_rwlock_wrlock pthread_rwlock_trywrlock pthread_rwlock_timedwrlock pthread_rwlock_unlock sem_wait sem_trywait sem_timedwait sem_clockwait sem_post \
    thrd_create thrd_join thrd_exit call_once mtx_lock mtx_trylock mtx_timedlock mtx_unlock cnd_wait cnd_timedwait cnd_signal cnd_broadcast \
    fork vfork wait waitpid waitid raise kill killpg tgkill pthread_kill sigqueue sigsuspend pause sigwait sigwaitinfo sigtimedwait sigprocmask pthread_sigmask \
    sched_yield semop semtimedop futex syscall";

fn is_known_to_wait(name: &str) -> bool {
    static ALL: LazyLock<FxHashSet<&str>> = LazyLock::new(|| WAITS.split_whitespace().collect());
    ALL.contains(name)
}

/// May memory that others can reach be another one after it, whatever `does` says? That one only speaks of what it does by itself. Who waits, for a lock, some time or another
/// thread, sees what others have done until then.
pub fn lets_others_write(name: &str, one: &Outside) -> bool {
    one.may_run_others() || one.waits || one.needs.has(Needs::WAITS) || is_known_to_wait(name)
}

/// `does` is a short cut: a proof does only that, and looks no further. The other fields can say that more than that happens, since a language part fills in each
/// of them by itself. Then the short cut isn't one, and the core takes `Does::Anything` for it, which is always right. Whoever adds a field has to say here what it means for that.
fn is_consistent(one: &Outside) -> bool {
    // For `waits`, see `lets_others_write`. Whom exactly it calls, where it leaves what it gets, who gets a turn, and whether another program comes out of it are questions for the search for needs
    let Outside { needs, open, calls: _, runs: _, has, writes, keeps: _, is_alone: _, by_types: _, hands_on: _, is_twice: _, waits: _, does, does_no_more: _, code_is_open } = one;
    let brings = matches!(writes, Writes::There | Writes::Numbers);
    if *code_is_open && *does != Does::Anything {
        return false;
    }
    match does {
        Does::Anything | Does::Undefined | Does::Ends => true,
        // Somebody may catch it, and until then it has done the rest. The search for needs doesn't look at those of a crash
        Does::Crashes => *needs == Needs::NOTHING && open.is_none() && (!one.calls_handed() || one.does_no_more) && !brings,
        // It only stands there to say something to the search for needs, such as `Writes::Numbers`. Steps next to it do what it says
        Does::Nothing => !one.may_run_others(),
        // What it gives may be anything, also something that somebody has kept
        Does::Answers | Does::ComparesBytes | Does::Frees(_) => !one.may_run_others() && !brings,
        // And here it's sure that nobody else has the room
        Does::Room { .. } | Does::Resizes { .. } => !one.may_run_others() && !brings && *has != Has::Anything,
    }
}

pub fn add_names(names: &mut FxHashMap<Text, Target>, at: u32, unit: &Unit) {
    for symbol in unit.symbols.iter().filter(|one| !one.is_private) {
        let target = match symbol.is {
            Is::Function(one) => Target::Fun(Fun(at, one)),
            Is::Global(one) => Target::Glob(Glob(at, one)),
            Is::Elsewhere => continue,
        };
        names.entry(symbol.name.clone()).or_insert(target);
    }
}

pub fn function(unit: &Unit, one: Fun) -> &Function {
    &unit.functions[one.1 as usize]
}

pub fn global(unit: &Unit, one: Glob) -> &Global {
    &unit.globals[one.1 as usize]
}

/// Calls `see` for each name that a value has in it.
pub fn names_in(val: &super::form::Val, see: &mut impl FnMut(SymId)) {
    match val {
        super::form::Val::Sym(one, _) => see(*one),
        super::form::Val::Many(all) => all.iter().for_each(|one| names_in(one, see)),
        super::form::Val::Reg(_) | super::form::Val::Num(..) | super::form::Val::Float(..) | super::form::Val::Undefined(_) | super::form::Val::Unknown(..) => {}
    }
}
