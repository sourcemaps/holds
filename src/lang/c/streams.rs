//! Where a `FILE *` comes from. One of `popen` waits for its program when it gets closed. And one that comes in from outside could belong to `fopencookie`,
//! which hands it functions of its own: that nobody has done this is what the answer then relies on.

use super::declared::{calls_through, letters};
use super::later::see;
use crate::core::form::{Block, Compare, End, Function, Global, Input, Is, Kind, Math, Part, Reg, Step, SymId, Symbol, Text, Unit, Val, What, Who};
use crate::core::needs::{vals_at_end, vals_of};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::BitOr;

const OPENS: &str = "fopen fopen64 fdopen freopen freopen64 tmpfile tmpfile64 fmemopen open_memstream open_wmemstream fopencookie";
/// Does this function give a stream that this file has opened itself, if it's the library's?
pub fn is_opened_by(name: &str) -> bool {
    name == "popen" || OPENS.split(' ').any(|one| one == name)
}
pub const STANDARD: [&str; 3] = ["stdin", "stdout", "stderr"];
/// How many steps back it looks for that.
const MOST: usize = 12;

/// All that a stream can be. None of them: this function has opened it, or nobody gets there.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct From {
    pub popen: bool,
    pub standard: bool,
    /// It can be 0: somebody says so, or it couldn't be opened and nobody has asked for that.
    pub null: bool,
    /// Nobody here knows who has opened it. If it has a name here, that's the one.
    pub outside: Option<Option<Text>>,
}

impl BitOr for From {
    type Output = From;
    fn bitor(self, other: From) -> From {
        From { popen: self.popen || other.popen, standard: self.standard || other.standard, null: self.null || other.null, outside: self.outside.or(other.outside) }
    }
}

pub struct Streams<'a> {
    unit: &'a Unit,
    functions: &'a [Function],
    /// Which calls get to each function of this unit that nobody else can call.
    calls: FxHashMap<SymId, Vec<(usize, &'a [(Val, Kind)])>>,
    /// All that ever gets into each variable that nobody else can write to.
    kept: FxHashMap<SymId, Vec<(usize, &'a Val)>>,
}

impl<'a> Streams<'a> {
    /// `functions`: those of this unit, which has none at the moment. `reached`: `names::reached`.
    pub fn new(unit: &'a Unit, functions: &'a [Function], reached: &FxHashSet<&str>) -> Self {
        let mut all = Streams { unit, functions, calls: FxHashMap::default(), kept: FxHashMap::default() };
        let mut open: FxHashSet<SymId> = FxHashSet::default();
        let mut see = |val: &Val| see(val, &mut open);
        for (at, function) in functions.iter().enumerate() {
            for block in &function.blocks {
                for step in &block.steps {
                    match &step.what {
                        What::Load { at: Val::Sym(_, 0), .. } => {}
                        What::Store { val, at: Val::Sym(name, 0), kind: Kind::Address, .. } => {
                            see(val);
                            all.kept.entry(*name).or_default().push((at, val));
                        }
                        What::Call { who: Who::Known(name), args, .. } => {
                            args.iter().for_each(|one| see(&one.0));
                            all.calls.entry(*name).or_default().push((at, args));
                        }
                        other => vals_of(other, &mut see),
                    }
                }
                vals_at_end(&block.end, &mut see);
            }
        }
        let begins_with_null = |one: &Global| one.parts.is_empty() && one.size == 8;
        unit.globals.iter().flat_map(|one| &one.parts).for_each(|one| see(&one.1));
        let is_own = |name: &SymId| unit.symbols[*name as usize].is_private && !open.contains(name) && !reached.contains(&*unit.symbols[*name as usize].name);
        all.calls.retain(|name, _| is_own(name) && matches!(unit.symbols[*name as usize].is, Is::Function(_)));
        all.kept.retain(|name, _| is_own(name) && matches!(unit.symbols[*name as usize].is, Is::Global(at) if begins_with_null(&unit.globals[at as usize])));
        all
    }

    /// `at`: the function that has this value.
    pub fn from(&self, at: usize, val: &Val) -> From {
        self.find(at, val, 0)
    }

    fn find(&self, at: usize, val: &Val, deep: usize) -> From {
        let outside = |name: Option<Text>| From { outside: Some(name), ..From::default() };
        // The name that it has here is the best one
        let named = |from: From, name: Option<Text>| From { outside: from.outside.map(|old| name.or(old)), ..from };
        let reg = match val {
            Val::Num(0, _) => return From { null: true, ..From::default() },
            Val::Undefined(_) => return From::default(),
            Val::Reg(reg) if deep < MOST => *reg,
            _ => return outside(None),
        };
        let function = &self.functions[at];
        if let Some(input) = function.params.iter().position(|one| one.0 == reg) {
            let name = function.inputs.as_ref().ok().and_then(|all| all.iter().find(|one| comes_from(one, input as u32))).map(|one| one.name.clone());
            let known = self.calls.get(&function.symbol).filter(|all| all.iter().all(|one| one.1.len() == function.params.len()));
            return match known {
                Some(all) => named(all.iter().map(|one| self.find(one.0, &one.1[input].0, deep + 1)).reduce(From::bitor).unwrap_or_default(), name),
                None => outside(name),
            };
        }
        // From several branches
        let comes_in = |one: &Block| one.params.iter().position(|one| one.0 == reg);
        if let Some((block, place)) = function.blocks.iter().enumerate().find_map(|(block, one)| Some((block, comes_in(one)?))) {
            let jumps = function.blocks.iter().flat_map(|one| super::order::jumps(&one.end)).filter(|one| one.to as usize == block);
            return jumps.map(|one| one.with.get(place).map_or(outside(None), |one| self.find(at, one, deep + 1))).reduce(From::bitor).unwrap_or(outside(None));
        }
        let is_made = |one: &(Place, &Step)| matches!(&one.1.what, What::Call { to: Some(to), .. } | What::Load { to, .. } | What::Choose { to, .. } if *to == reg);
        let Some((place, made)) = steps(function).find(is_made) else { return outside(None) };
        match &made.what {
            What::Call { who: Who::Known(name), .. } if self.unit.symbols[*name as usize].is == Is::Elsewhere => match super::names::shown(self.unit.name(*name)).as_str() {
                "popen" => From { popen: true, null: true, ..From::default() },
                one if OPENS.split(' ').any(|name| name == one) => From { null: true, ..From::default() },
                _ => outside(None),
            },
            What::Choose { yes, no, .. } => self.find(at, yes, deep + 1) | self.find(at, no, deep + 1),
            What::Load { at: Val::Sym(name, 0), .. } if STANDARD.contains(&&**self.unit.name(*name)) => From { standard: true, ..From::default() },
            What::Load { at: Val::Sym(name, 0), .. } => {
                let shown = Some(super::names::shown(self.unit.name(*name)).into());
                match self.kept.get(name) {
                    // It begins with 0
                    Some(all) => named(all.iter().map(|one| self.find(one.0, one.1, deep + 1)).fold(From { null: true, ..From::default() }, From::bitor), shown),
                    None => outside(shown),
                }
            }
            What::Load { at: Val::Reg(room), .. } => match variable(function, *room) {
                Some(all) if !all.is_empty() => {
                    let all: Vec<(Place, From)> = all.into_iter().map(|one| (one.0, self.find(at, one.1, deep + 1))).collect();
                    let nulls: FxHashSet<Place> = all.iter().filter(|one| one.1.null).map(|one| one.0).collect();
                    From { null: !nulls.is_empty() && may_be_null(function, *room, &nulls, place), ..all.into_iter().map(|one| one.1).reduce(From::bitor).unwrap_or_default() }
                }
                _ => outside(None),
            },
            _ => outside(None),
        }
    }
}

fn comes_from(input: &Input, at: u32) -> bool {
    input.parts.iter().any(|one| matches!(one, Part::Loaded(place, _) | Part::Address(place) if *place == at))
}

/// A block and a step in there.
type Place = (usize, usize);

fn steps(function: &Function) -> impl Iterator<Item = (Place, &Step)> {
    function.blocks.iter().enumerate().flat_map(|(block, one)| one.steps.iter().enumerate().map(move |(at, step)| ((block, at), step)))
}

/// Can there be 0 in this variable of the function, when it gets looked at there? `nulls`: the steps that may put one in. In a branch that somebody only gets to
/// if what's in there isn't 0, it's none any more, until the next of them.
fn may_be_null(function: &Function, room: Reg, nulls: &FxHashSet<Place>, place: Place) -> bool {
    let is_it = |val: &Val| matches!(val, Val::Reg(one) if *one == room);
    // None: nobody has got there yet
    let mut begins: Vec<Option<bool>> = vec![None; function.blocks.len()];
    begins[0] = Some(false);
    let (mut next, mut found) = (vec![0], false);
    while let Some(block) = next.pop() {
        let mut is_null = begins[block].unwrap_or_default();
        // Which registers have what's in there now, and which ones say whether that's something else than 0, or the other way round
        let (mut same, mut asks): (Vec<Reg>, Vec<(Reg, bool)>) = (vec![], vec![]);
        for (at, step) in function.blocks[block].steps.iter().enumerate() {
            found |= is_null && (block, at) == place;
            match &step.what {
                What::Store { val, at: to, .. } if is_it(to) => {
                    is_null = nulls.contains(&(block, at));
                    same = if let Val::Reg(one) = val { vec![*one] } else { vec![] };
                    asks.clear();
                }
                What::Load { to, at, .. } if is_it(at) => same.push(*to),
                What::Compare { to, op: op @ (Compare::Equal | Compare::Differs), bits: 64, a: Val::Reg(one), b: Val::Num(0, 64) } if same.contains(one) => asks.push((*to, *op == Compare::Differs)),
                // `!`
                What::Math { to, op: Math::Xor, bits: 1, a: Val::Reg(one), b: Val::Num(1, 1), .. } => {
                    let turned = asks.iter().find(|all| all.0 == *one).map(|all| (*to, !all.1));
                    asks.extend(turned);
                }
                _ => {}
            }
        }
        let end = &function.blocks[block].end;
        for jump in super::order::jumps(end) {
            let surely_not = match end {
                End::If { when: Val::Reg(when), yes, no } if yes.to != no.to => asks.contains(&(*when, std::ptr::eq(jump, yes))),
                _ => false,
            };
            let (old, new) = (&mut begins[jump.to as usize], is_null && !surely_not);
            if old.is_none_or(|old| new && !old) {
                *old = Some(new);
                next.push(jump.to as usize);
            }
        }
    }
    found
}

/// All that ever gets into a plain variable of this function, and where. None: somebody else gets to know where it is.
fn variable(function: &Function, room: Reg) -> Option<Vec<(Place, &Val)>> {
    let mut all = vec![];
    let is_it = |val: &Val| matches!(val, Val::Reg(one) if *one == room);
    let mut is_room = false;
    for (place, step) in steps(function) {
        match &step.what {
            What::Room { to, is_local, .. } => is_room |= *to == room && *is_local,
            What::Load { .. } => {}
            What::Store { val, at, .. } if is_it(at) && !has(val, room) => all.push((place, val)),
            // Here its life begins or ends
            What::Fill { byte: Val::Undefined(_), .. } | What::Free { .. } => {}
            other => {
                let mut is_used = false;
                vals_of(other, &mut |val| is_used |= has(val, room));
                if is_used {
                    return None;
                }
            }
        }
    }
    let goes_on = function.blocks.iter().flat_map(|one| super::order::jumps(&one.end)).flat_map(|one| &one.with).any(|one| has(one, room));
    (is_room && !goes_on).then_some(all)
}

fn has(val: &Val, reg: Reg) -> bool {
    match val {
        Val::Reg(one) => *one == reg,
        Val::Many(all) => all.iter().any(|one| has(one, reg)),
        _ => false,
    }
}

/// What a function takes for granted about a stream that somebody else can have opened.
#[derive(Clone, PartialEq, Debug)]
pub struct Trust {
    /// A place in `Unit::functions`.
    pub function: u32,
    pub what: Text,
    /// Only if the project puts another stream where a standard one was, and only if this function of the library works with one of those.
    pub exchanged: Option<Text>,
}

/// Which functions work with a stream that somebody else can have opened, and what they take for granted then. `declared`: functions that the project
/// declares by itself.
pub fn note(unit: &Unit, declared: &[Text], reached: &FxHashSet<&str>) -> Vec<Trust> {
    #[derive(Clone, Copy)]
    enum Takes {
        Nothing,
        /// None by its inputs, but it may still print.
        Standard,
        Input(usize),
        AllStreams,
    }
    // Only what calls something through an address gets to the functions of `fopencookie`
    let takes = |one: &Symbol| match letters(&one.name) {
        Some(all) if one.is == Is::Elsewhere && !declared.contains(&one.name) && calls_through(&one.name) => {
            let at = all.bytes().skip(1).position(|one| one == b'f');
            at.map_or(if *one.name == *"fcloseall" { Takes::AllStreams } else { Takes::Standard }, Takes::Input)
        }
        _ => Takes::Nothing,
    };
    let takes: Vec<Takes> = unit.symbols.iter().map(takes).collect();
    if takes.iter().all(|one| matches!(one, Takes::Nothing)) {
        return vec![];
    }
    let says = |name: &str| Text::from(format!("whoever opened {name} did it with C's own functions"));
    let streams = Streams::new(unit, &unit.functions, reached);
    const STANDARD_ONES: &str = "the standard streams";
    let mut found: Vec<Trust> = vec![];
    for (at, function) in unit.functions.iter().enumerate() {
        for step in function.blocks.iter().flat_map(|one| &one.steps) {
            let What::Call { who: Who::Known(name), args, .. } = &step.what else { continue };
            let library = &unit.symbols[*name as usize].name;
            let mut add = |what: Text, exchanged: Option<Text>| {
                let new = Trust { function: at as u32, what, exchanged };
                if !found.contains(&new) {
                    found.push(new);
                }
            };
            let stream = match takes.get(*name as usize) {
                Some(Takes::AllStreams) => None,
                Some(Takes::Input(at)) => args.get(*at).map(|one| &one.0),
                Some(Takes::Standard) => {
                    add(says(STANDARD_ONES), Some(library.clone()));
                    continue;
                }
                _ => continue,
            };
            let from = stream.map_or(From { null: true, ..From::default() }, |one| streams.from(at, one));
            // `fflush(0)` writes out all that are open. The others crash then
            if (library.starts_with("fflush") || stream.is_none()) && from.null {
                add(says("a stream"), None);
            }
            if from.standard {
                add(says(STANDARD_ONES), Some("stdout".into()));
            }
            if let Some(name) = from.outside {
                add(says(&name.map_or("the stream".into(), |one| format!("`{one}`"))), None);
            }
        }
    }
    found
}

/// Does this file put another stream where one of the standard ones was, or may somebody do that through its address?
pub fn exchanges(unit: &Unit) -> bool {
    let mut open: FxHashSet<SymId> = FxHashSet::default();
    if !unit.symbols.iter().any(|one| STANDARD.contains(&&*one.name)) {
        return false;
    }
    for block in unit.functions.iter().flat_map(|one| &one.blocks) {
        block.steps.iter().filter(|one| !matches!(one.what, What::Load { at: Val::Sym(_, 0), .. })).for_each(|one| vals_of(&one.what, &mut |val| see(val, &mut open)));
        vals_at_end(&block.end, &mut |val| see(val, &mut open));
    }
    unit.globals.iter().flat_map(|one| &one.parts).for_each(|one| see(&one.1, &mut open));
    open.into_iter().any(|one| STANDARD.contains(&&**unit.name(one)))
}
