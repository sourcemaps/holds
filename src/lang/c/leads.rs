//! Where addresses lead to, as far as one function shows it. It takes everything that may get there, on any way through the function.

use super::order::jumps;
use crate::core::form::{Function, Kind, Reg, SymId, Val, What, Who};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub struct Leads {
    /// What each address can be made of, and how far it lies behind that, unless that's another one each time.
    made: FxHashMap<Reg, Vec<(From, Option<i64>)>>,
    /// The rooms that this function has made.
    rooms: FxHashSet<Reg>,
    /// What functions have given, and the function's own inputs with none.
    given: FxHashMap<Reg, Option<SymId>>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum From {
    Reg(Reg),
    Global(SymId),
    /// What's kept there, so far behind the beginning of that.
    In(Box<From>, i64),
}

/// The beginning of a room or of something else, and how far behind it.
type Spot = (From, Option<i64>);

impl Leads {
    pub fn new(function: &Function) -> Self {
        let mut all = Leads { given: function.params.iter().map(|one| (one.0, None)).collect(), ..Leads::default() };
        let steps = || function.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what);
        for step in steps() {
            match step {
                What::Move { to, from, plus, by, within: _ } => all.add(*to, from, by.is_empty().then_some(*plus)),
                What::Choose { to, kind: Kind::Address, yes, no, .. } => [yes, no].into_iter().for_each(|one| all.add(*to, one, Some(0))),
                // `strchr` gives something in what it gets
                What::Call { to: Some(to), kind: Kind::Address, args, who, .. } => {
                    if let Who::Known(name) = who {
                        all.given.insert(*to, Some(*name));
                    }
                    args.iter().filter(|one| one.1 == Kind::Address).for_each(|one| all.add(*to, &one.0, None));
                    all.add(*to, &Val::Reg(*to), Some(0));
                }
                What::Room { to, .. } => _ = all.rooms.insert(*to),
                _ => {}
            }
        }
        for jump in function.blocks.iter().flat_map(|one| jumps(&one.end)) {
            let params = &function.blocks[jump.to as usize].params;
            params.iter().zip(&jump.with).filter(|one| one.0.1 == Kind::Address).for_each(|(to, with)| all.add(to.0, with, Some(0)));
        }
        // Then what stands in variables: everything that ever got into them. The second time, it also knows what got there through an address in another one
        for _ in 0..2 {
            let mut kept: FxHashMap<From, Vec<Spot>> = FxHashMap::default();
            for step in steps() {
                if let What::Store { kind: Kind::Address, val, at, .. } = step {
                    all.spots(at).into_iter().for_each(|one| kept.entry(one.0).or_default().extend(spot(val)));
                }
            }
            for step in steps() {
                if let What::Load { to, kind: Kind::Address, at, .. } = step {
                    let from = all.spots(at);
                    let here = from.iter().filter_map(|one| Some((From::In(one.0.clone().into(), one.1?), Some(0))));
                    let made = from.iter().filter_map(|one| kept.get(&one.0)).flatten().cloned().chain(here).collect();
                    all.made.insert(*to, made);
                }
            }
        }
        all
    }

    fn add(&mut self, to: Reg, from: &Val, plus: Option<i64>) {
        let from = spot(from).map(|one| (one.0, one.1.and_then(|far| Some(far + plus?))));
        self.made.entry(to).or_default().extend(from);
    }

    fn spots(&self, val: &Val) -> Vec<Spot> {
        let (mut found, mut seen, mut todo): (Vec<Spot>, Vec<Spot>, Vec<Spot>) = (vec![], vec![], spot(val).into_iter().collect());
        while let Some((from, far)) = todo.pop() {
            // `p = p + 1` never comes to an end
            let far = far.filter(|_| seen.iter().filter(|one| one.0 == from).count() < 4);
            if seen.contains(&(from.clone(), far)) || seen.len() > 200 {
                continue;
            }
            seen.push((from.clone(), far));
            let made = if let From::Reg(reg) = from { self.made.get(&reg) } else { None };
            for (next, plus) in made.into_iter().flatten().filter(|one| one.0 != from) {
                todo.push((next.clone(), far.and_then(|far| Some(far + (*plus)?))));
            }
            if made.is_none_or(|made| made.iter().any(|one| one.0 == from)) {
                found.push((from, far));
            }
        }
        found
    }

    /// Where something begins that this leads into with an index.
    pub fn start(&self, val: &Val) -> Val {
        let mut at = val.clone();
        while let Val::Reg(reg) = at && let Some([(from, None)]) = self.made.get(&reg).map(|one| &one[..]) {
            at = match from {
                From::Reg(from) => Val::Reg(*from),
                From::Global(name) => Val::Sym(*name, 0),
                From::In(..) => break,
            };
        }
        at
    }

    /// Can everybody see that it leads into a room of this function, or into a global?
    pub fn is_own(&self, val: &Val) -> bool {
        let all = self.spots(val);
        !all.is_empty() && all.iter().all(|one| match &one.0 {
            From::Reg(reg) => self.rooms.contains(reg),
            From::Global(_) => true,
            From::In(..) => false,
        })
    }

    /// Does this file show everything that it can lead to? `is_here`: functions that this file has.
    pub fn is_shown(&self, val: &Val, is_here: &dyn Fn(SymId) -> bool) -> bool {
        let is_shown = |reg| self.rooms.contains(reg) || self.given.get(reg).is_some_and(|one| one.is_none_or(is_here));
        self.spots(val).iter().all(|one| match &one.0 {
            From::Reg(reg) => is_shown(reg),
            From::Global(_) => true,
            // What stands in a variable is among the others
            From::In(from, _) => matches!(&**from, From::Reg(reg) if self.rooms.contains(reg)),
        })
    }

    /// Can what's read at `from` lie in these bytes, or run into them?
    pub fn is_over(&self, to: &Val, size: Option<u64>, from: &Val) -> bool {
        let into = self.spots(to);
        self.spots(from).iter().any(|from| into.iter().any(|into| {
            let is_behind = matches!((into.1, from.1, size), (Some(into), Some(from), Some(size)) if from - into >= size.min(1 << 40) as i64);
            into.0 == from.0 && !is_behind
        }))
    }
}

fn spot(val: &Val) -> Option<Spot> {
    match val {
        Val::Reg(reg) => Some((From::Reg(*reg), Some(0))),
        Val::Sym(name, plus) => Some((From::Global(*name), Some(*plus))),
        _ => None,
    }
}
