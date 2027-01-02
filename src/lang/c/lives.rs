//! Two things that clang keeps to itself: what `(int[]){1, 2}` makes is gone behind its block, and `const int c = 0;` stays 0 wherever the text says `c`,
//! also if somebody has changed it. Other compilers put something else into the first one's place, and look at the second one.

use super::order::{Texts, column_of, find, in_order, jumps};
use super::calls::only_looks;
use super::sequence::Tokens;
use crate::core::form::{Compare, FloatCompare, Function, Is, Kind, MORE_INPUTS, Place, Reg, Step, Text, Unit, Val, What, Who};
use crate::core::needs::{vals_at_end, vals_of};
use rustc_hash::{FxHashMap, FxHashSet};

/// What a room at the beginning of a function is there for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum For {
    /// It only holds something for one expression.
    Expression,
    /// `(int[]){1, 2}`
    Literal,
    Variable,
    Const,
}

/// What clang calls the rooms that it makes by itself. Any other one is a variable, also if the compiler says nothing about it.
const NAMELESS: [&str; 13] =
    ["%retval", "%cleanup.dest.slot", "%saved_stack", "%tmp", "%agg.tmp", "%ref.tmp", "%coerce", "%byval-temp", "%indirect-arg-temp", "%atomic-temp", "%.atomictmp", "%atomic-load", "%cmpxchg.bool"];

/// One of them.
pub struct Room {
    pub is: For,
    /// If the compiler doesn't say when it begins and ends: the block that it belongs to. That's so if `goto` can get past its beginning.
    scope: Option<Scope>,
}

type Scope = u32;

/// Which blocks each place of a function belongs to. In a macro, there can be several.
#[derive(Default)]
pub struct Scopes {
    around: FxHashMap<Scope, Scope>,
    at: FxHashMap<(u32, u32), Vec<Scope>>,
}

impl Scopes {
    /// `!7 = !DILocation(line: 3, column: 5, scope: !6)`, `!6 = distinct !DILexicalBlock(scope: !5, ..`
    fn of(ir: &str) -> Scopes {
        let mut found = Scopes::default();
        for (name, what) in ir.lines().filter_map(|one| one.strip_prefix('!')?.split_once(" = ")) {
            let number = |word: &str| what.split_once(word)?.1.split(|one: char| !one.is_ascii_digit()).next()?.parse::<u32>().ok();
            let Some(scope) = number("scope: !") else { continue };
            if what.starts_with("!DILocation(") {
                found.at.entry((number("line: ").unwrap_or(0), number("column: ").unwrap_or(0))).or_default().push(scope);
            } else if what.contains("!DILexicalBlock") && let Ok(name) = name.parse() {
                found.around.insert(name, scope);
            }
        }
        found
    }

    fn is_in(&self, one: Scope, scope: Scope) -> bool {
        std::iter::successors(Some(one), |one| self.around.get(one).copied()).any(|one| one == scope)
    }

    fn of_step(&self, step: &Step) -> &[Scope] {
        self.at.get(&column_of(step.place)).map_or(&[], |one| one)
    }
}

/// The rooms at the beginning of each function, and the number of its own block.
pub fn rooms(ir: &str) -> (Vec<(Scope, Vec<Room>)>, Scopes) {
    let scopes = Scopes::of(ir);
    fn number(text: &str) -> &str {
        text.split([',', ')', ' ']).next().unwrap_or("")
    }
    let behind = |text: &'_ str, word: &str| text.split_once(word).map(|one| number(one.1).to_string());
    // `!7 = !DIDerivedType(tag: DW_TAG_const_type, baseType: !8)`
    let (mut types, mut variables) = (FxHashMap::default(), FxHashMap::default());
    for (name, what) in ir.lines().filter(|one| one.starts_with('!')).filter_map(|one| one.split_once(" = ")) {
        if what.contains("tag: DW_TAG_const_type") || what.contains("tag: DW_TAG_typedef") {
            types.insert(name.to_string(), (what.contains("tag: DW_TAG_const_type"), behind(what, "baseType: ")));
        } else if what.contains("!DILocalVariable(") && !what.contains(" arg: ") {
            variables.insert(name, (behind(what, " type: "), behind(what, "scope: !").and_then(|one| one.parse().ok())));
        }
    }
    let is_const = |name: &str| {
        let mut at = variables.get(name).and_then(|one| one.0.clone());
        while let Some((is_const, next)) = at.as_ref().and_then(|one| types.get(one)) {
            if *is_const {
                return true;
            }
            at.clone_from(next);
        }
        false
    };
    let all = ir.split("\ndefine ").skip(1).map(|text| {
        let text = text.split("\n}").next().unwrap_or(text);
        let own = text.lines().next().and_then(|one| behind(one, "!dbg !")?.split(' ').next()?.parse().ok()).unwrap_or(0);
        let known: FxHashMap<&str, (bool, Option<Scope>)> = ["dbg.declare(metadata ptr ", "#dbg_declare(ptr "].iter().flat_map(|one| text.split(one).skip(1)).filter_map(|one| {
            let (room, rest) = one.split_once(", ")?;
            let name = number(rest.trim_start_matches("metadata "));
            let scope = variables.get(name).and_then(|one| one.1).filter(|one| *one != own);
            Some((room, (is_const(name), scope)))
        }).collect();
        let begins: FxHashSet<&str> = text.split("@llvm.lifetime.start.p0(").skip(1).filter_map(|one| number(one.split_once("ptr ")?.1).into()).collect();
        let rooms = text.lines().map(|one| one.trim_start().split_once(" = alloca ")).skip_while(|one| one.is_none()).map_while(|one| one);
        let rooms = rooms.map(|one| match known.get(one.0) {
            Some((is_const, scope)) => Room { is: if *is_const { For::Const } else { For::Variable }, scope: scope.filter(|_| !begins.contains(one.0)) },
            None => {
                let name = one.0.trim_end_matches(|one: char| one.is_ascii_digit());
                Room { is: if name == "%.compoundliteral" { For::Literal } else if NAMELESS.contains(&name) { For::Expression } else { For::Variable }, scope: None }
            }
        });
        (own, rooms.collect())
    });
    (all.collect(), scopes)
}

/// `declared`: functions that the project declares by itself.
pub fn end(unit: &mut Unit, (rooms, scopes): &(Vec<(Scope, Vec<Room>)>, Scopes), texts: &Texts, declared: &[Text]) {
    // What stands behind `...` isn't handed over yet, and belongs to the call right behind it
    let more = unit.symbols.iter().position(|one| *one.name == *MORE_INPUTS);
    let is_call = |step: &Step| match &step.what {
        What::Call { who: Who::Known(name), .. } => Some(name.at()) != more,
        other => matches!(other, What::Call { .. } | What::Unknown { is_harmless: false, .. }),
    };
    let looks: Vec<bool> = unit.symbols.iter().map(|one| one.is == Is::Elsewhere && only_looks(&one.name) && !declared.contains(&one.name)).collect();
    let only_looks = |step: &Step| matches!(step.what, What::Call { who: Who::Known(name), .. } if looks[name.at()]);
    for (function, (own, rooms)) in std::iter::zip(&mut unit.functions, rooms).filter(|one| one.0.is_ours) {
        let owns = function.blocks[0].steps.iter().filter_map(|one| if let What::Room { to, size, .. } = &one.what { Some((*to, size.clone())) } else { None });
        let rooms: Vec<_> = std::iter::zip(owns, rooms).map(|((to, size), is)| (to, size, is)).collect();
        let behind = addresses(function);
        let (uses, none, mut steps) = (Use::of(function, &behind), Use::default(), 0);
        for (room, size, is) in &rooms {
            let of_room = uses.get(room).unwrap_or(&none);
            if let Some(is_inside) = block_of(function, is, *room, of_room, &behind, texts, scopes, *own) {
                steps += count(function);
                only_inside(function, *room, size, &is_call, &*is_inside);
            } else if of_room.turns > 1 && of_room.is_given {
                steps += count(function);
                stays_gone(function, *room, size, &behind, &is_call);
            }
            if let (For::Const, Some(first), true) = (is.is, &of_room.first, of_room.sets > 1 || of_room.is_given) {
                steps += count(function);
                unchanged(function, *room, first, &behind, &is_call, &only_looks);
            }
            // Each of these goes through the whole function, and may leave something behind at every step
            if steps > MOST_STEPS {
                super::unknown_inside(function, "is too long for a look at when each of its variables is gone");
                break;
            }
        }
    }
}

/// So many steps are fine to go through for the variables of one function. With a thousand variables, that's one of 50,000 steps.
const MOST_STEPS: usize = if cfg!(test) { 500_000 } else { 50_000_000 };

fn count(function: &Function) -> usize {
    function.blocks.iter().map(|one| one.steps.len()).sum()
}

/// What the function does with the address of a room.
#[derive(Default)]
struct Use {
    /// Does somebody get it?
    is_given: bool,
    /// How often it begins or ends.
    turns: usize,
    /// How often something gets put there, and what the first time.
    sets: usize,
    first: Option<(Kind, Val)>,
}

impl Use {
    fn of(function: &Function, behind: &FxHashMap<Reg, Reg>) -> FxHashMap<Reg, Use> {
        let mut found: FxHashMap<Reg, Use> = FxHashMap::default();
        let room = |val: &Val| if let Val::Reg(one) = val { behind.get(one).copied() } else { None };
        for block in &function.blocks {
            for one in &block.steps {
                let mut gives = |val: &Val| _ = room(val).map(|one| found.entry(one).or_default().is_given = true);
                match &one.what {
                    What::Load { .. } | What::Move { .. } | What::Fill { .. } | What::Copy { .. } => {}
                    What::Store { val, .. } => gives(val),
                    other => vals_of(other, &mut gives),
                }
                let Some(room) = writes_to(one).and_then(room) else { continue };
                let room = found.entry(room).or_default();
                if is_undefined(one) {
                    room.turns += 1;
                    continue;
                }
                room.sets += 1;
                if let (1, What::Store { kind, val, .. }) = (room.sets, &one.what) {
                    room.first = Some((kind.clone(), val.clone()));
                }
            }
            vals_at_end(&block.end, &mut |val| _ = room(val).map(|one| found.entry(one).or_default().is_given = true));
        }
        found
    }
}

/// The room that each address was made from.
fn addresses(function: &Function) -> FxHashMap<Reg, Reg> {
    let mut found = FxHashMap::default();
    for step in function.blocks.iter().flat_map(|one| &one.steps) {
        match &step.what {
            What::Room { to, .. } => _ = found.insert(*to, *to),
            What::Move { to, from: Val::Reg(from), .. } => _ = found.get(from).copied().map(|one| found.insert(*to, one)),
            _ => {}
        }
    }
    found
}

fn writes_to(step: &Step) -> Option<&Val> {
    match &step.what {
        What::Store { at, .. } | What::Fill { at, .. } | What::Copy { to: at, .. } => Some(at),
        _ => None,
    }
}

/// What's so in front of each block, as bits that may be there on some way to it. `next`: what a step makes of them.
fn before_each(function: &Function, begin: u8, next: impl Fn(&Step, u8) -> u8) -> Vec<u8> {
    let (mut found, mut todo) = (vec![0; function.blocks.len()], vec![0]);
    found[0] = begin;
    while let Some(block) = todo.pop() {
        let now = function.blocks[block].steps.iter().fold(found[block], |now, one| next(one, now));
        for to in jumps(&function.blocks[block].end).iter().map(|one| one.to.at()) {
            if found[to] | now != found[to] {
                found[to] |= now;
                todo.push(to);
            }
        }
    }
    found
}

fn is_undefined(step: &Step) -> bool {
    matches!(step.what, What::Fill { byte: Val::Undefined(_), .. })
}

fn undefine(place: Place, room: Reg, size: &Val) -> Step {
    Step { place, what: What::Fill { at: Val::Reg(room), byte: Val::Undefined(Kind::Num(8)), size: size.clone() } }
}

type IsInside<'a> = Box<dyn Fn(&Step) -> Option<bool> + 'a>;

/// If only the text or the compiler's notes say where a room begins and ends: does a step stand between that? None if the step has no place.
#[allow(clippy::too_many_arguments)]
fn block_of<'a>(function: &Function, room: &Room, reg: Reg, of_room: &Use, behind: &FxHashMap<Reg, Reg>, texts: &'a Texts, scopes: &'a Scopes, own: Scope) -> Option<IsInside<'a>> {
    let file = function.place.file;
    let is_it = |val: &Val| matches!(val, Val::Reg(one) if behind.get(one) == Some(&reg));
    let has_place = move |one: &Step| one.place.file == file && column_of(one.place).1 > 0;
    let in_scope = move |scope: Scope| -> IsInside<'a> { Box::new(move |one| has_place(one).then(|| scopes.of_step(one).iter().any(|one| scopes.is_in(*one, scope)))) };
    if let Some(scope) = room.scope {
        return of_room.is_given.then(|| in_scope(scope));
    }
    if room.is != For::Literal {
        return None;
    }
    let tokens: &Tokens = texts.of(file);
    let first = || function.blocks.iter().flat_map(|one| &one.steps).filter(|one| has_place(one) && writes_to(one).is_some_and(is_it));
    if let Some(block) = first().find_map(|one| tokens.block_of_literal(find(tokens, one.place)?)) {
        return Some(Box::new(move |one| has_place(one).then(|| find(tokens, one.place)).flatten().map(|one| block.contains(&one))));
    }
    // A macro has made it. If there are blocks in that macro, nobody can say which of them it is
    let place = first().next()?.place;
    let here: Vec<Scope> = scopes.at.get(&column_of(place))?.iter().copied().filter(|one| scopes.is_in(*one, own)).collect();
    match here[..] {
        [scope] => Some(in_scope(scope)),
        _ => Some(Box::new(move |one| has_place(one).then(|| column_of(one.place) == column_of(place)))),
    }
}

/// Nobody knows what lies in it whenever something happens outside of its block, and when the block begins.
fn only_inside(function: &mut Function, room: Reg, size: &Val, is_call: &dyn Fn(&Step) -> bool, is_inside: &dyn Fn(&Step) -> Option<bool>) {
    let mut has_begun = false;
    for one in in_order(function) {
        let (steps, mut at, mut is_lost) = (&mut function.blocks[one].steps, 0, false);
        while at < steps.len() {
            if let Some(is_inside) = is_inside(&steps[at]) {
                if is_inside && !has_begun || !is_inside && !is_lost {
                    steps.insert(at, undefine(steps[at].place, room, size));
                    at += 1;
                }
                has_begun |= is_inside;
                is_lost = !is_inside;
            }
            // Behind its block, whatever somebody still puts there is lost
            is_lost &= !is_call(&steps[at]) && writes_to(&steps[at]).is_none();
            at += 1;
        }
    }
}

/// Behind its block, whatever somebody who got its address still puts into a variable is lost.
fn stays_gone(function: &mut Function, room: Reg, size: &Val, behind: &FxHashMap<Reg, Reg>, is_call: &dyn Fn(&Step) -> bool) {
    const HERE: u8 = 1;
    const GONE: u8 = 2;
    let is_it = |val: &Val| matches!(val, Val::Reg(one) if behind.get(one) == Some(&room));
    // Its beginning and its end look the same, and come in turn
    let is_turn = |one: &Step| is_undefined(one) && writes_to(one).is_some_and(is_it);
    let next = |one: &Step, now: u8| if is_turn(one) { (now & HERE) << 1 | (now & GONE) >> 1 } else { now };
    let before = before_each(function, GONE, next);
    for (one, mut now) in std::iter::zip(&mut function.blocks, before) {
        let mut at = 0;
        while at < one.steps.len() {
            let step = &one.steps[at];
            let (place, writes) = (step.place, is_call(step) || !is_undefined(step) && writes_to(step).is_some_and(|val| !matches!(val, Val::Reg(one) if behind.contains_key(one))));
            now = next(step, now);
            at += 1;
            if now & GONE != 0 && writes {
                one.steps.insert(at, undefine(place, room, size));
                at += 1;
            }
        }
    }
}

/// Wherever somebody may have changed it, it has to be the same as at the beginning.
fn unchanged(function: &mut Function, room: Reg, (kind, first): &(Kind, Val), behind: &FxHashMap<Reg, Reg>, is_call: &dyn Fn(&Step) -> bool, only_looks: &dyn Fn(&Step) -> bool) {
    let is_it = |val: &Val| matches!(val, Val::Reg(one) if behind.get(one) == Some(&room));
    let is_set = |one: &Step| writes_to(one).is_some_and(is_it) && !is_undefined(one);
    let (Kind::Num(_) | Kind::Float(_) | Kind::Address, Val::Num(..) | Val::Float(..) | Val::Sym(..)) = (kind, first) else { return };
    let is_nan = matches!(*first, Val::Float(one, bits) if if bits == 32 { f32::from_bits(one as u32).is_nan() } else { f64::from_bits(one).is_nan() });
    // Behind its block, there's nothing left to look at
    let next = |one: &Step, now: u8| if writes_to(one).is_some_and(is_it) { !is_undefined(one) as u8 } else { now };
    let before = before_each(function, 0, next);
    for (one, mut now) in std::iter::zip(&mut function.blocks, before) {
        let mut at = 0;
        while at < one.steps.len() {
            let step = &one.steps[at];
            let may_change = is_call(step) || is_set(step) || writes_to(step).is_some_and(|val| !matches!(val, Val::Reg(one) if behind.contains_key(one)));
            let (was_there, only_looks) = (now == 1, only_looks(step));
            now = next(step, now);
            at += 1;
            if was_there && only_looks {
                // That's what `const` is there for. The core only knows that it gets the address
                let what = What::Store { at: Val::Reg(room), kind: kind.clone(), val: first.clone(), null_crashes: true, is_head: false };
                one.steps.insert(at, Step { place: one.steps[at - 1].place, what });
                at += 1;
            } else if was_there && now == 1 && may_change {
                let (place, value, is_so) = (step.place, Reg::after(function.registers), Reg::after(function.registers + 1));
                function.registers += 2;
                let new = [
                    What::Load { to: value, kind: kind.clone(), at: Val::Reg(room), null_crashes: true, is_head: false },
                    match kind {
                        // Only what isn't a number isn't the same as itself
                        Kind::Float(bits) if is_nan => What::FloatCompare { to: is_so, op: FloatCompare::Less, bits: *bits, a: Val::Reg(value), b: Val::Reg(value), or_nan: true },
                        Kind::Float(bits) => What::FloatCompare { to: is_so, op: FloatCompare::Equal, bits: *bits, a: Val::Reg(value), b: first.clone(), or_nan: false },
                        Kind::Num(bits) => What::Compare { to: is_so, op: Compare::Equal, bits: *bits, a: Val::Reg(value), b: first.clone() },
                        _ => What::Compare { to: is_so, op: Compare::Equal, bits: 64, a: Val::Reg(value), b: first.clone() },
                    },
                    What::Assume { is_so: Val::Reg(is_so) },
                ];
                one.steps.splice(at..at, new.map(|what| Step { place, what }));
                at += 3;
            }
        }
    }
}
