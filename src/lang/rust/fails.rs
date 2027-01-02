//! Can a `fmt` of the project say that something is wrong, when nobody has told it so? Then `println!`, `format!` and `to_string` panic.
//!
//! There are many ways to an `Err(fmt::Error)`, so what counts is where a `fmt::Result` comes from: every `fmt`, and everything that it gets to, may only hand
//! on what somebody else has told it, or say `Ok(())`. Whatever else gives back or hands on one has made it itself: a constant, something that was stored
//! somewhere, or an error of another kind. The library's own functions only hand on.

use super::library;
use super::list::Index;
use crate::core::form::{Block, End, Function, Input, Kind, Part, Reg, Text, Type, TypeId, Unit, Val, What, Who, parts_of};
use crate::core::needs::{vals_at_end, vals_of};
use rustc_hash::{FxHashMap, FxHashSet};

/// As the compiler writes the type, and how it stands in a symbol.
const RESULT: &str = "Result<(), core::fmt::Error>";
const NAME: &str = "core::fmt::Error";
const ERROR: &str = "3fmt5Error";

/// What the library does with a `fmt::Result` that it gets. The first ones give it back, and of the others only what somebody begins with is one.
const HAND_ON: [&str; 5] = ["branch", "from_residual", "and", "and_then", "map"];
const BEGIN_WITH: [&str; 3] = ["fold", "try_fold", "try_for_each"];
const ASK: [&str; 4] = ["from_output", "is_ok", "is_err", "fmt"];

/// How an error looks in a value: so many bits, and this number in them. No number: each can be one, and 0 bits: wherever it stands.
type Sign = (u8, Option<u128>);
/// In a `fmt::Result`. Others have a 2, as in `Result<bool, fmt::Error>`, or no address, as in `Result<&str, fmt::Error>`, and only their type says so.
const USUAL: [Sign; 1] = [(8, Some(1))];

/// Whoever calls something out of a table or a register may panic anyway (`add_caught`), so nobody has to look for it here.
pub fn may_fail(index: &Index) -> bool {
    let mut todo: Vec<Text> = index.functions().filter(|one| one.contains("3fmt") && library::path_of(one).ends_with("::fmt")).cloned().collect();
    let mut seen: FxHashSet<Text> = todo.iter().cloned().collect();
    while let Some(one) = todo.pop() {
        if !index.is_std(&one) && index.body(&one).is_some_and(|(unit, body)| Flow::new(unit, &body).makes_one(index, &one)) {
            return true;
        }
        todo.extend(index.names_in(&one).into_iter().filter(|one| seen.insert(one.clone())));
    }
    false
}

/// Where the values of a function come from.
struct Flow<'a> {
    unit: &'a Unit,
    body: &'a Function,
    made: FxHashMap<Reg, &'a What>,
    /// What gets handed to the registers of a block.
    handed: FxHashMap<Reg, Vec<&'a Val>>,
    /// What gets stored in a room of this function. None: something that lies elsewhere.
    stored: FxHashMap<Reg, Vec<Option<&'a Val>>>,
}

impl<'a> Flow<'a> {
    fn new(unit: &'a Unit, body: &'a Function) -> Self {
        let mut flow = Flow { unit, body, made: FxHashMap::default(), handed: FxHashMap::default(), stored: FxHashMap::default() };
        let steps = || body.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what);
        for what in steps() {
            if let What::Math { to, .. } | What::Compare { to, .. } | What::Turn { to, .. } | What::Choose { to, .. } | What::Pick { to, .. } | What::Put { to, .. } | What::Room { to, .. } | What::Move { to, .. } | What::Load { to, .. }
                | What::Call { to: Some(to), .. } | What::Unknown { to: Some(to), .. } = what
            {
                flow.made.insert(*to, what);
            }
        }
        for what in steps() {
            let (at, val) = match what {
                What::Store { at, val, .. } => (at, Some(val)),
                What::Copy { to, from, .. } => (to, flow.room(from).is_some().then_some(from)),
                _ => continue,
            };
            if let Some(room) = flow.room(at) {
                flow.stored.entry(room).or_default().push(val);
            }
        }
        for jump in body.blocks.iter().flat_map(jumps_of) {
            for (to, val) in std::iter::zip(&body.blocks[jump.to.at()].params, &jump.with) {
                flow.handed.entry(to.0).or_default().push(val);
            }
        }
        flow
    }

    /// The room of this function that an address leads into.
    fn room(&self, at: &Val) -> Option<Reg> {
        let mut at = at;
        loop {
            let Val::Reg(reg) = at else { return None };
            match self.made.get(reg)? {
                What::Room { is_local: true, .. } => return Some(*reg),
                What::Move { from, .. } => at = from,
                _ => return None,
            }
        }
    }

    fn makes_one(&self, index: &Index, name: &Text) -> bool {
        let steps = || self.body.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what);
        for what in steps() {
            let What::Call { who: Who::Known(called), args, .. } = what else { continue };
            let called = self.unit.name(*called);
            let hands_own = |signs: &dyn Fn(usize, &Kind) -> Vec<Sign>| args.iter().enumerate().any(|(at, (val, kind))| self.is_own(val, &signs(at, kind), &mut FxHashSet::default()));
            let usual = |kind: &Kind| if *kind == Kind::Num(1) { USUAL.to_vec() } else { vec![] };
            if !called.contains(ERROR) {
                // One of the project's own may just give it back, so whoever calls that one has to answer for it
                let Some((unit, body)) = index.body(called).filter(|_| !index.is_std(called)) else { continue };
                let of_input = |at: usize, all: &[Input]| all.iter().filter(|one| one.parts.iter().any(|one| place_of(one) == at)).flat_map(|one| signs_in(unit, one.ty).0).collect();
                if hands_own(&|at, kind| body.inputs.as_ref().map_or_else(|_| usual(kind), |all| of_input(at, all))) {
                    return true;
                }
                continue;
            }
            let path = library::path_of(called);
            let last = path.rsplit("::").next().unwrap_or("");
            let is_other = last == "from_residual" && !gets_one(&library::shown(called));
            if is_other || !HAND_ON.contains(&last) && !BEGIN_WITH.contains(&last) && !ASK.contains(&last) {
                return true;
            }
            let signs = if HAND_ON.contains(&last) { self.signs_for(called) } else { vec![] };
            if hands_own(&|_, kind| if BEGIN_WITH.contains(&last) { usual(kind) } else { signs.clone() }) {
                return true;
            }
        }
        let is_usual = |one: TypeId| matches!(&self.unit.types[one.at()], Type::Choice { name, .. } if **name == *RESULT);
        let given = || self.body.blocks.iter().filter_map(|one| if let End::Give(val) = &one.end { val.as_ref() } else { None });
        if library::path_of(name).ends_with("::fmt") || self.body.answer.map_or_else(|| given().next().is_some(), is_usual) {
            return given().any(|one| self.is_own(one, &USUAL, &mut FxHashSet::default()));
        }
        // It can also put one where somebody has told it to
        let of = |one: TypeId| signs_in(self.unit, one).0;
        let signs = match (self.body.answer.map(of).filter(|all| !all.is_empty()), &self.body.inputs) {
            (Some(all), _) => all,
            (None, Ok(all)) => all.iter().flat_map(|one| of(one.ty)).collect(),
            (None, Err(_)) => vec![(0, Some(1))],
        };
        let ends = |block: &Block| {
            let mut is_so = false;
            vals_at_end(&block.end, &mut |one| is_so |= says_so(one, &signs));
            is_so
        };
        self.body.blocks.iter().any(ends) || steps().any(|what| matches!(what, What::Store { val, .. } if says_so(val, &signs)))
    }

    /// What an error looks like in something that a function of the library gets. Its symbol says which types it's about.
    fn signs_for(&self, called: &str) -> Vec<Sign> {
        let (mut rest, mut found) = (library::shown(called), vec![]);
        for (number, ty) in (0..).map(TypeId::new).zip(&self.unit.types) {
            if let Type::Choice { name, .. } = ty && name.contains(NAME) && rest.contains(&**name) {
                rest = rest.replace(&**name, "");
                found.extend(signs_in(self.unit, number).0);
            }
        }
        let has_usual = rest.contains(RESULT);
        found.extend(USUAL.iter().filter(|_| has_usual));
        found.extend(rest.replace(RESULT, "").contains(NAME).then_some((0, None)));
        found
    }

    /// Can this be an `Err` that no call has given back?
    fn is_own(&self, val: &Val, signs: &[Sign], seen: &mut FxHashSet<Reg>) -> bool {
        if signs.is_empty() {
            return false;
        }
        let reg = match val {
            Val::Num(..) => return says_so(val, signs),
            Val::Many(all) => return all.iter().any(|one| self.is_own(one, signs, seen)),
            Val::Unknown(..) => return true,
            Val::Reg(reg) => *reg,
            _ => return false,
        };
        if !seen.insert(reg) {
            return false;
        }
        // Without either, somebody hands it to this function, and has to answer for it
        let Some(what) = self.made.get(&reg) else { return self.handed.get(&reg).into_iter().flatten().any(|one| self.is_own(one, signs, seen)) };
        match what {
            What::Load { at, .. } => match self.room(at) {
                Some(room) => self.holds_own(room, signs, seen),
                None => true,
            },
            What::Room { .. } => self.holds_own(reg, signs, seen),
            What::Unknown { .. } => true,
            What::Call { .. } => false,
            _ => {
                let mut is_so = false;
                vals_of(what, &mut |one| is_so |= self.is_own(one, signs, seen));
                is_so
            }
        }
    }

    fn holds_own(&self, room: Reg, signs: &[Sign], seen: &mut FxHashSet<Reg>) -> bool {
        self.stored.get(&room).into_iter().flatten().any(|one| one.is_none_or(|one| self.is_own(one, signs, seen)))
    }
}

/// `?` turns an error of another kind into one of these. What it gets stands last in its name, and what stands before that has changed already: the place
/// of a value that there never is was `Infallible`, and is `!` since 1.100.
fn gets_one(question_mark: &str) -> bool {
    question_mark.strip_suffix(">>>::from_residual").and_then(|one| one.strip_suffix(NAME)?.strip_suffix(", ")).is_some()
}

fn says_so(val: &Val, signs: &[Sign]) -> bool {
    match val {
        Val::Num(number, bits) => signs.iter().any(|one| (one.0 == 0 || one.0.max(8) == (*bits).max(8)) && one.1.is_none_or(|one| one == *number)),
        Val::Many(all) => all.iter().any(|one| says_so(one, signs)),
        _ => false,
    }
}

/// Every way in which a value of this type, or what it leads to, can be an error. And is there one that no number says anything about? `Some(Err(..))` is one
/// because of what's in there, and not because it's a `Some`.
fn signs_in(unit: &Unit, one: TypeId) -> (Vec<Sign>, bool) {
    fn look(unit: &Unit, one: TypeId, known: &mut FxHashMap<TypeId, (Vec<Sign>, bool)>) -> (Vec<Sign>, bool) {
        if let Some(found) = known.get(&one) {
            return found.clone();
        }
        known.insert(one, (vec![], false));
        let mut in_all = |all: &[TypeId]| all.iter().fold((vec![], false), |(mut signs, is_bare), one| {
            let found = look(unit, *one, known);
            signs.extend(found.0);
            (signs, is_bare || found.1)
        });
        let found = match &unit.types[one.at()] {
            Type::Struct { name, fields, .. } if &**name == "Error" && fields.is_empty() => (vec![], true),
            // `Result<u8, shop::Error>` has one of the project's own
            Type::Choice { name, tag_bits, cases, .. } => {
                let (mut signs, is_its) = (vec![], !name.contains('<') || name.contains(NAME));
                for case in cases {
                    let (more, is_bare) = in_all(&case.fields.iter().map(|one| one.ty).collect::<Vec<_>>());
                    signs.extend(more);
                    signs.extend((is_bare && is_its).then_some((*tag_bits, case.tag)));
                }
                (signs, false)
            }
            ty => {
                let mut all = vec![];
                parts_of(ty, &mut |one| all.push(one));
                in_all(&all)
            }
        };
        known.insert(one, found.clone());
        found
    }
    look(unit, one, &mut FxHashMap::default())
}

/// The parameter that a part of an input comes in by.
fn place_of(part: &Part) -> usize {
    match part {
        Part::Loaded(at, _) | Part::Address(at) => *at as usize,
    }
}

fn jumps_of(block: &Block) -> Vec<&crate::core::form::Jump> {
    let mut all: Vec<_> = match &block.end {
        End::Goto(to) => vec![to],
        End::If { yes, no, .. } => vec![yes, no],
        End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).collect(),
        End::Give(_) | End::Crash(..) | End::Never => vec![],
    };
    all.extend(block.steps.iter().filter_map(|one| match &one.what {
        What::Call { if_crash, .. } => if_crash.as_ref(),
        _ => None,
    }));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_mark_gets_the_error_that_stands_last() {
        let from = |to: &str, residual: &str| gets_one(&format!("<core::result::Result<{to}> as core::ops::try_trait::FromResidual<{residual}>>::from_residual"));
        // The same with 1.97 and with 1.101, and what comes out doesn't matter
        for to in ["(), core::fmt::Error", "(), one::Mine"] {
            assert!(from(to, "core::result::Result<core::convert::Infallible, core::fmt::Error>"), "{to}");
            assert!(from(to, "core::result::Result<!, core::fmt::Error>"), "{to}");
        }
        // Somebody's own, also with one of those in it
        for other in ["core::result::Result<!, one::Mine>", "core::result::Result<!, one::Mine<u8, core::fmt::Error>>", "core::result::Result<!, one::core::fmt::Error>", "core::option::Option<!>", "core::ops::try_trait::Yeet<core::fmt::Error>"] {
            assert!(!from("(), core::fmt::Error", other), "{other}");
        }
    }
}
