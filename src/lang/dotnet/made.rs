//! What's in the fields of an object once it's made, and which of them somebody can see before they have their value.

use super::code::{Body, Does, op};
use super::hooks::Hook;
use super::shape::Shapes;
use super::world::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Fields by their place in the class.
#[derive(Default, Debug)]
pub struct Made {
    /// All that a constructor ever writes there, if these are only known numbers.
    pub numbers: FxHashMap<usize, BTreeSet<i128>>,
    /// These can still have a zero or null when somebody sees the object.
    pub late: FxHashSet<usize>,
    /// The same, but F# asks in each member of this class whether the object is finished. Only who reads the field from elsewhere can see that.
    pub asked: FxHashSet<usize>,
}

/// What a function does with the object that it's called on.
#[derive(Clone, Default)]
pub struct Inside {
    /// Somebody else may get it.
    lets_out: bool,
    reads: FxHashSet<(Key, usize)>,
    /// Of a constructor: what it writes into its own fields (`None`: anything), those that others may see too early, and those that never get anything.
    writes: FxHashMap<usize, Option<BTreeSet<i128>>>,
    late: FxHashSet<usize>,
    unset: FxHashSet<usize>,
}

/// What lies on the stack or in a local.
#[derive(Clone, PartialEq)]
enum On {
    This,
    MaybeThis,
    Numbers(BTreeSet<i128>),
    Other,
}

const MOST_NUMBERS: usize = 16;

impl On {
    fn or(&self, other: &On) -> On {
        match (self, other) {
            (one, two) if one == two => one.clone(),
            (On::This | On::MaybeThis, _) | (_, On::This | On::MaybeThis) => On::MaybeThis,
            (On::Numbers(one), On::Numbers(two)) if one.len() + two.len() <= MOST_NUMBERS => On::Numbers(one | two),
            _ => On::Other,
        }
    }

    fn is_this(&self) -> bool {
        matches!(self, On::This | On::MaybeThis)
    }
}

#[derive(Clone, PartialEq)]
struct State {
    stack: Vec<On>,
    /// Locals by their number, and inputs as -1, -2 and so on.
    places: FxHashMap<i64, On>,
    done: FxHashSet<usize>,
}

impl State {
    fn or(&self, other: &State) -> Option<State> {
        if self.stack.len() != other.stack.len() {
            return None;
        }
        let places = self.places.iter().filter_map(|(at, one)| Some((*at, one.or(other.places.get(at)?)))).collect::<FxHashMap<_, _>>();
        // Somebody writes it on one of the ways only
        let more = self.places.iter().chain(&other.places).filter(|one| !places.contains_key(one.0)).map(|one| (*one.0, one.1.or(&On::Other))).collect::<Vec<_>>();
        Some(State {
            stack: std::iter::zip(&self.stack, &other.stack).map(|(one, two)| one.or(two)).collect(),
            places: places.into_iter().chain(more).collect(),
            done: self.done.intersection(&other.done).copied().collect(),
        })
    }
}

/// How many a step takes from the stack, and how many it puts there. None: it isn't one that only does that.
pub(super) fn effect(code: u16) -> Option<(usize, usize)> {
    Some(match code {
        0x00 | 0x01 | op::BR | op::CONSTRAINED | 0xFE12..=0xFE14 | 0xFE19 | 0xFE1E => (0, 0),
        op::LDARG | op::LDARGA | op::LDLOC | op::LDLOCA | 0x14 | 0x20..=0x23 | 0x72 | op::LDSFLD | op::LDSFLDA | op::LDTOKEN | 0xFE00 | op::LDFTN | 0xFE1C => (0, 1),
        op::STARG | op::STLOC | 0x26 | 0x39 | 0x3A | op::SWITCH | op::STSFLD | 0xFE15 => (1, 0),
        0x3B..=0x44 | 0x51..=0x57 | 0xDF | 0x70 | op::STFLD | 0x81 => (2, 0),
        0x46..=0x50 | 0x65..=0x6E | 0x71 | op::CASTCLASS..=0x76 | op::UNBOX | op::LDFLD | op::LDFLDA | 0x82..=0x8E | op::UNBOX_ANY | 0xB3..=0xBA | 0xC2 | 0xC3 | 0xC6 | 0xD1..=0xD5 | 0xE0 | op::LDVIRTFTN | 0xFE0F | 0xFE1D => (1, 1),
        0x58..=0x64 | 0x8F..=0x9A | 0xA3 | 0xD6..=0xDB | 0xFE01..=0xFE05 => (2, 1),
        0x9B..=0xA2 | 0xA4 | 0xFE17 | 0xFE18 => (3, 0),
        _ => return None,
    })
}

impl Shapes {
    /// Of a class of the project.
    pub fn made(&mut self, key: Key) -> Arc<Made> {
        if let Some(known) = self.made.get(&key) {
            return known.clone();
        }
        let class = self.world.class(key);
        let own: Vec<usize> = (0..class.fields.len()).filter(|at| !class.fields[*at].is_static()).collect();
        let mut made = Made::default();
        let mut anything = FxHashSet::default();
        let (mut early, mut has_any) = (FxHashSet::default(), false);
        for at in class.methods.clone().filter(|at| !class.is_struct && *at > 0) {
            if *self.world.row((key.0, at)).name != *".ctor" {
                continue;
            }
            has_any = true;
            let one = self.inside((key.0, at));
            for (field, writes) in one.writes {
                match writes {
                    Some(numbers) => made.numbers.entry(field).or_default().extend(numbers),
                    None => _ = anything.insert(field),
                }
            }
            early.extend(one.late);
            made.late.extend(one.unset);
        }
        // `GetUninitializedObject` gives one in which nobody has put anything
        let is_unmade = self.world.hooks.contains_key(&Hook::Unmade);
        made.numbers.retain(|field, _| has_any && !is_unmade && !anything.contains(field));
        if is_unmade || self.is_finalized(key) {
            early.extend(&own);
        }
        // Nobody else gets to what stands behind a `let`. A `val` has a property that doesn't ask
        if class.fields.iter().any(|one| one.name.starts_with("init@")) {
            made.asked.extend(early.into_iter().filter(|at| class.fields[*at].name.ends_with('@')));
        } else {
            made.late.extend(early);
        }
        let made = Arc::new(made);
        self.made.insert(key, made.clone());
        made
    }

    /// Can .NET run a `Finalize` for one of these? It also does that if the constructor has crashed.
    fn is_finalized(&mut self, key: Key) -> bool {
        if self.finalized.is_none() {
            let mut all = FxHashSet::default();
            for one in self.own.clone() {
                let own = self.world.itself(one);
                let above: Vec<Key> = self.world.chain(&own).iter().filter_map(|one| self.world.key(one)).collect();
                let has_one = above.iter().any(|one| {
                    let class = self.world.class(*one);
                    *class.name != *"System.Object" && class.methods.clone().any(|at| *self.world.row((one.0, at)).name == *"Finalize")
                });
                all.extend(above.into_iter().filter(|_| has_one));
            }
            self.finalized = Some(all);
        }
        self.finalized.as_ref().is_some_and(|all| all.contains(&key))
    }

    /// Follows the code of a function step by step, and whatever it calls on the same object.
    fn inside(&mut self, key: Key) -> Inside {
        if let Some(known) = self.insides.get(&key) {
            return known.clone();
        }
        let class = self.world.row(key).class;
        let own: FxHashSet<usize> = self.world.class((key.0, class)).fields.iter().enumerate().filter(|one| !one.1.is_static()).map(|one| one.0).collect();
        let nobody_knows = || Inside { lets_out: true, writes: own.iter().map(|one| (*one, None)).collect(), late: own.clone(), ..Inside::default() };
        self.insides.insert(key, nobody_knows()); // if it leads to itself
        let found = self.follow_this(key, &own).unwrap_or_else(nobody_knows);
        self.insides.insert(key, found.clone());
        found
    }

    fn follow_this(&mut self, key: Key, own: &FxHashSet<usize>) -> Option<Inside> {
        let whole = self.world.whole(key);
        let (code, env, row) = (self.world.code(key)?, self.world.env(&whole), self.world.row(key));
        let class = (key.0, row.class);
        let is_constructor = *row.name == *".ctor";
        let mut found = Inside::default();
        let mut states: FxHashMap<usize, State> = FxHashMap::default();
        let begin = State { stack: vec![], places: row.sig.has_this.then_some((-1, On::This)).into_iter().collect(), done: FxHashSet::default() };
        let mut todo = vec![(0, begin)];
        let mut left = 50 * code.ops.len() + 100;
        while let Some((at, new)) = todo.pop() {
            left = left.checked_sub(1)?;
            let new = match states.get(&at) {
                Some(old) => {
                    let both = old.or(&new)?;
                    if both == *old {
                        continue;
                    }
                    both
                }
                None => new,
            };
            states.insert(at, new.clone());
            let handled = |state: &State, todo: &mut Vec<(usize, State)>, code: &Body, from: u32| {
                for one in code.clauses.iter().filter(|one| one.tried.contains(&from)) {
                    let with = |stack: Vec<On>| State { stack, ..state.clone() };
                    let caught = vec![On::Other];
                    match one.does {
                        Does::Catches(_) => todo.push((code.index(one.handler.start), with(caught))),
                        Does::Asks(begins) => todo.extend([(code.index(begins), with(caught.clone())), (code.index(one.handler.start), with(caught))]),
                        Does::Finally | Does::Fault => todo.push((code.index(one.handler.start), with(vec![]))),
                    }
                }
            };
            let step = code.ops.get(at)?;
            handled(&new, &mut todo, &code, step.at);
            let mut state = new;
            // Somebody may see the object as it is now
            let see = |state: &State, found: &mut Inside| {
                found.lets_out = true;
                found.late.extend(own.difference(&state.done));
            };
            let place = |arg: i64| if matches!(step.code, op::LDARG | op::LDARGA | op::STARG) { -1 - arg } else { arg };
            match step.code {
                op::RET => {
                    if state.stack.iter().any(On::is_this) {
                        see(&state, &mut found);
                    }
                    found.unset.extend(own.difference(&state.done));
                    continue;
                }
                0x7A | 0xFE1A | 0xDC | 0xFE11 => {
                    if step.code == 0x7A && state.stack.last()?.is_this() {
                        see(&state, &mut found);
                    }
                    continue;
                }
                op::LEAVE => {
                    state.stack.clear();
                    // A `finally` on the way out can have written something else there
                    state.places.values_mut().filter(|one| matches!(one, On::Numbers(_))).for_each(|one| *one = On::Other);
                    todo.push((code.index(step.arg as u32), state));
                    continue;
                }
                op::CALL | op::CALLVIRT | op::NEWOBJ => {
                    let Member::Method(called) = self.world.member(&env, step.arg as u32) else { return None };
                    let (sig, row) = (self.world.signature(&called), self.world.row(called.key));
                    let from = state.stack.len().checked_sub(sig.takes.len())?;
                    let mut goes_on = state.stack.split_off(from).iter().any(On::is_this);
                    let mut calls_own = false;
                    if step.code != op::NEWOBJ && sig.has_this {
                        match state.stack.pop()? {
                            On::This if self.world.is_system(&called.of, &["System.Object"]) && *row.name == *".ctor" => {}
                            // Another constructor of the same class. That one has everything done, and gets looked at by itself
                            On::This if is_constructor && *row.name == *".ctor" && self.world.key(&called.of) == Some(class) => calls_own = true,
                            On::This if step.code == op::CALL || !row.is(flag::VIRTUAL) => {
                                let below = self.inside(called.key);
                                goes_on |= below.lets_out;
                                found.late.extend(below.reads.iter().filter(|one| one.0 == class && !state.done.contains(&one.1)).map(|one| one.1));
                                found.reads.extend(below.reads);
                            }
                            one => goes_on |= one.is_this(),
                        }
                    }
                    if goes_on {
                        see(&state, &mut found);
                    }
                    if calls_own {
                        state.done.extend(own);
                    }
                    if step.code == op::NEWOBJ || sig.gives != Ty::Plain(plain::VOID) {
                        state.stack.push(On::Other);
                    }
                }
                op::LDARG | op::LDLOC => {
                    let one = state.places.get(&place(step.arg)).cloned().unwrap_or(On::Other);
                    state.stack.push(one);
                }
                op::LDARGA | op::LDLOCA => {
                    // Whoever has the address can write there
                    if state.places.insert(place(step.arg), On::Other).is_some_and(|one| one.is_this()) {
                        see(&state, &mut found);
                    }
                    state.stack.push(On::Other);
                }
                op::STARG | op::STLOC => {
                    let one = state.stack.pop()?;
                    state.places.insert(place(step.arg), one);
                }
                op::LDC_I4 | 0x21 => state.stack.push(On::Numbers([step.arg as i128].into())),
                op::DUP => {
                    let one = state.stack.last()?.clone();
                    state.stack.push(one);
                }
                0x26 | 0x39 | 0x3A | op::SWITCH => _ = state.stack.pop()?,
                op::CASTCLASS | op::ISINST | 0x6A => {} // the same object, or the same number with more room
                op::LDFLD | op::LDFLDA | op::STFLD => {
                    let Member::Field(of, index) = self.world.member(&env, step.arg as u32) else { return None };
                    let of = self.world.key(&of)?;
                    let val = if step.code == op::STFLD { Some(state.stack.pop()?) } else { None };
                    let object = state.stack.pop()?;
                    let is_own = is_constructor && of == class;
                    match val {
                        Some(val) => {
                            if val.is_this() {
                                see(&state, &mut found);
                            }
                            if is_own {
                                let written = found.writes.entry(index).or_insert_with(|| Some(BTreeSet::new()));
                                match (written.as_mut(), val) {
                                    (Some(all), On::Numbers(more)) if object == On::This && all.len() + more.len() <= MOST_NUMBERS => all.extend(more),
                                    _ => *written = None,
                                }
                                if object == On::This {
                                    state.done.insert(index);
                                }
                            }
                        }
                        None => {
                            if object.is_this() {
                                found.reads.insert((of, index));
                                if is_own && !state.done.contains(&index) {
                                    found.late.insert(index);
                                }
                            }
                            if step.code == op::LDFLDA {
                                if is_own {
                                    found.writes.insert(index, None);
                                }
                                if object.is_this() {
                                    see(&state, &mut found);
                                }
                            }
                            state.stack.push(On::Other);
                        }
                    }
                }
                other => {
                    let (takes, gives) = effect(other)?;
                    let from = state.stack.len().checked_sub(takes)?;
                    let taken = state.stack.split_off(from);
                    // Whoever only compares it doesn't keep it
                    let is_compared = matches!(other, 0x3B..=0x44 | 0xFE01..=0xFE05);
                    if !is_compared && taken.iter().any(On::is_this) {
                        see(&state, &mut found);
                    }
                    state.stack.extend(std::iter::repeat_n(On::Other, gives));
                }
            }
            handled(&state, &mut todo, &code, step.at);
            match step.code {
                op::BR => todo.push((code.index(step.arg as u32), state)),
                0x39..=0x44 => todo.extend([(code.index(step.arg as u32), state.clone()), (at + 1, state)]),
                op::SWITCH => todo.extend(step.ways.iter().map(|way| (code.index(*way), state.clone())).chain([(at + 1, state.clone())]).collect::<Vec<_>>()),
                _ => todo.push((at + 1, state)),
            }
        }
        Some(found)
    }
}
