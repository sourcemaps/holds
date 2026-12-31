//! All units together: which function or global does a name mean, seen from one of them?

use super::form::{Function, Global, HIDDEN_CODE, Is, MORE_INPUTS, Place, SymId, Text, Unit};
use super::words::Needs;
use crate::lang::{Bodies, Look, Outside};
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
pub struct Program {
    units: Arc<Vec<Arc<Unit>>>,
    names: FxHashMap<Text, Target>,
    /// The variables of `Unit::outer` that have no body in the look, and the unit that has been made for them.
    outer: FxHashMap<Text, Target>,
    outer_unit: u32,
    pub outside: Arc<FxHashMap<Text, Outside>>,
    bodies: Option<Arc<dyn Bodies>>,
    shown: Option<fn(&str) -> String>,
    pub tables_are_open: bool,
    /// Is there a unit with `globals_stay`?
    has_staying: bool,
    crashes_plainly: Option<fn(&str) -> bool>,
    pub numbers_stay_numbers: bool,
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

/// What the names in the units mean. A machine also knows that of the units that it has fetched, and nobody else does.
pub trait Names {
    fn unit(&self, at: u32) -> Arc<Unit>;
    fn target(&self, unit: u32, symbol: SymId) -> Target;
    fn outside(&self, name: &str) -> Option<&Outside>;
    /// Does everybody see the same here? Then what comes out can be kept for the others.
    fn is_for_all(&self) -> bool;
}

impl Names for Program {
    fn unit(&self, at: u32) -> Arc<Unit> {
        self.unit(at)
    }

    fn target(&self, unit: u32, symbol: SymId) -> Target {
        self.target(unit, symbol)
    }

    fn outside(&self, name: &str) -> Option<&Outside> {
        self.outside(name)
    }

    fn is_for_all(&self) -> bool {
        true
    }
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
        Program { outer, outer_unit, units: Arc::new(units), names, outside: look.outside.clone(), bodies: look.bodies.clone(), shown: look.shown, tables_are_open: look.tables_are_open, has_staying: look.units.iter().any(|one| one.globals_stay), crashes_plainly: look.crashes_plainly, numbers_stay_numbers: look.numbers_stay_numbers, is_safe: look.is_safe, starts: FxHashSet::default(), set_up: FxHashSet::default(), done: FxHashMap::default(), named: FxHashMap::default(), instead: FxHashMap::default(), kept: FxHashMap::default(), links: FxHashMap::default() }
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
        self.target_in(&self.units[unit as usize], unit, symbol)
    }

    /// The same for a unit that may have been fetched.
    pub fn target_in(&self, here: &Unit, unit: u32, symbol: SymId) -> Target {
        let found = match here.symbols[symbol as usize].is {
            Is::Function(at) => Target::Fun(Fun(unit, at)),
            Is::Global(at) => Target::Glob(Glob(unit, at)),
            Is::Elsewhere if self.links.is_empty() => self.named(here.name(symbol)),
            Is::Elsewhere => self.links.get(&(unit, symbol)).copied().unwrap_or_else(|| self.named(here.name(symbol))),
        };
        match found {
            Target::Glob(one) if !self.instead.is_empty() => Target::Glob(self.instead.get(&one).copied().unwrap_or(one)),
            _ => found,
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
        self.links.extend(std::iter::zip(0.., links).filter_map(|(at, one)| Some(((number, at), one?))));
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

    /// Does this one belong to it, or has a machine fetched it?
    pub fn has(&self, one: Target) -> bool {
        matches!(one, Target::Fun(Fun(unit, _)) | Target::Glob(Glob(unit, _)) if (unit as usize) < self.units.len())
    }

    /// For a name without a body: maybe somebody can fetch a unit that has one.
    pub fn fetch(&self, name: &str) -> Option<Arc<Unit>> {
        self.bodies.as_ref()?.find(name)
    }

    /// As people write it.
    pub fn shown(&self, name: &str) -> String {
        self.shown.map_or(name.into(), |shown| shown(name))
    }

    /// What's known about a name of which the body doesn't count: there's none, or the language part knows better than the body.
    /// Whoever catches this crash gets nothing that has functions of its own.
    pub fn crashes_plainly(&self, name: &str) -> bool {
        self.crashes_plainly.is_some_and(|is_plain| is_plain(name))
    }

    pub fn outside(&self, name: &str) -> Option<&Outside> {
        static MORE: LazyLock<Outside> = LazyLock::new(|| Outside { calls_handed: true, ..Outside::default() });
        if name == MORE_INPUTS || name == HIDDEN_CODE { Some(&MORE) } else { self.outside.get(name) }
    }

    /// See `Outside::waits`.
    pub fn waits(&self, name: &str) -> bool {
        static ALL: LazyLock<FxHashSet<&str>> = LazyLock::new(|| WAITS.split_whitespace().collect());
        ALL.contains(name) || self.outside(name).is_none_or(|one| one.waits)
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
        _ => {}
    }
}
