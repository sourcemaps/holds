//! Is a unit as the form wants it? For the tests of readers: whatever is wrong here makes the core give up or break down later, far from its cause.

use super::form::*;
use super::needs::{vals_at_end, vals_of};
use super::program::names_in;
use rustc_hash::FxHashMap;

/// What's wrong, with the function where it is.
pub fn faults(unit: &Unit) -> Vec<String> {
    let mut found = vec![];
    for (at, one) in unit.functions.iter().enumerate() {
        let name = unit.symbols.get(one.symbol.at()).map_or("?".into(), |one| one.name.to_string());
        let mut say = |what: String| found.push(format!("{name}: {what}"));
        if unit.symbols.get(one.symbol.at()).map(|one| one.is) != Some(Is::Function(at as u32)) {
            say("its symbol doesn't lead to it".into());
        }
        of_function(unit, one, &mut say);
    }
    for (at, one) in unit.globals.iter().enumerate() {
        if unit.symbols.get(one.symbol.at()).map(|one| one.is) != Some(Is::Global(at as u32)) {
            found.push(format!("global {at}: its symbol doesn't lead to it"));
        }
        if let Some(part) = one.parts.iter().find(|part| part.0 + part.2.size() > one.size) {
            found.push(format!("global {at}, `{}` with {} bytes: the part at {} lies behind its end", unit.name(one.symbol), one.size, part.0));
        }
    }
    let many = unit.types.len();
    for (at, one) in unit.types.iter().enumerate() {
        let below: Vec<TypeId> = match one {
            Type::Address { to: item, .. } | Type::List { item, .. } | Type::Array { item, .. } => vec![*item],
            Type::Struct { fields, .. } => fields.iter().map(|one| one.ty).collect(),
            Type::Choice { cases, .. } => cases.iter().flat_map(|one| &one.fields).map(|one| one.ty).collect(),
            Type::Num { .. } | Type::Float { .. } | Type::Code | Type::Unknown { .. } => vec![],
        };
        if below.iter().any(|one| one.at() >= many) {
            found.push(format!("type {at}: has a type inside that doesn't exist"));
        } else if let Type::Struct { size, fields, name } = one
            && let Some(field) = fields.iter().find(|one| one.at + unit.size_of(one.ty) > *size)
        {
            found.push(format!("type {at}, `{name}` with {size} bytes: `{}` at {} lies behind its end, as {:?}", field.name, field.at, unit.types[field.ty.at()]));
        }
    }
    found
}

fn of_function(unit: &Unit, one: &Function, say: &mut impl FnMut(String)) {
    let mut kinds: FxHashMap<Reg, Kind> = FxHashMap::default();
    let mut writes = |reg: Reg, kind: Kind, say: &mut dyn FnMut(String)| {
        if reg >= Reg::after(one.registers) {
            say(format!("register {reg:?} is higher than `registers` says"));
        }
        if kinds.insert(reg, kind).is_some() {
            say(format!("register {reg:?} gets written in two places"));
        }
    };
    one.params.iter().chain(one.blocks.iter().flat_map(|one| &one.params)).for_each(|(reg, kind)| writes(*reg, kind.clone(), say));
    for step in one.blocks.iter().flat_map(|one| &one.steps) {
        if step.place.file as usize >= unit.files.len() {
            say("a step stands in a file that doesn't exist".into());
        }
        if let Some((reg, kind)) = step.what.written() {
            writes(reg, kind, say);
        }
    }
    let kind_of = |val: &Val| val.kind(|one| kinds.get(&one).cloned());
    let is = |val: &Val, want: &Kind| matches!(val, Val::Many(_)) || kind_of(val).is_some_and(|kind| kind.is_like(want));
    if one.blocks.is_empty() {
        say("has no blocks".into());
    }
    for (number, block) in one.blocks.iter().enumerate() {
        let mut see = |val: &Val| {
            names_in(val, &mut |name| if name.at() >= unit.symbols.len() { say(format!("block {number}: a name that doesn't exist")) });
            if let Val::Reg(reg) = val && !kinds.contains_key(reg) {
                say(format!("block {number}: register {reg:?} never gets a value"));
            }
        };
        block.steps.iter().for_each(|step| vals_of(&step.what, &mut see));
        vals_at_end(&block.end, &mut see);
        for step in &block.steps {
            let wrong = match &step.what {
                What::Math { bits, a, b, op, .. } => !is(a, &Kind::Num(*bits)) || !is(b, &Kind::Num(*bits)) && !matches!(op, Math::Ones | Math::Leading | Math::Reversed),
                What::Compare { bits, a, b, .. } => !is(a, &Kind::Num(*bits)) || !is(b, &Kind::Num(*bits)),
                What::FloatMath { bits, a, .. } | What::FloatCompare { bits, a, .. } => !is(a, &Kind::Float(*bits)),
                What::Turn { from, a, .. } => !is(a, from),
                What::Choose { when, kind, yes, no, .. } => !is(when, &Kind::Num(1)) || !is(yes, kind) || !is(no, kind),
                What::Load { at, .. } | What::Free { at } | What::Move { from: at, .. } => !is(at, &Kind::Address),
                What::Store { at, kind, val, .. } => !is(at, &Kind::Address) || !is(val, kind),
                What::Room { size, .. } => !is(size, &Kind::Num(64)),
                What::Copy { to, from, size, .. } => !is(to, &Kind::Address) || !is(from, &Kind::Address) || !is(size, &Kind::Num(64)),
                What::Fill { at, byte, size } => !is(at, &Kind::Address) || !is(byte, &Kind::Num(8)) || !is(size, &Kind::Num(64)),
                What::Call { args, .. } => args.iter().any(|(val, kind)| !is(val, kind)),
                What::Assume { is_so } => !is(is_so, &Kind::Num(1)),
                What::Pick { .. } | What::Put { .. } | What::Unknown { .. } => false,
            };
            if wrong {
                say(format!("line {}: a value of another kind than the step says: {:?}", step.place.line, step.what));
            }
        }
        let crashes = block.steps.iter().filter_map(|one| one.what.if_crash());
        let jumps: Vec<&Jump> = match &block.end {
            End::Goto(jump) => vec![jump],
            End::If { yes, no, .. } => vec![yes, no],
            End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).collect(),
            End::Give(_) | End::Crash(..) | End::Never => vec![],
        };
        for jump in jumps.into_iter().chain(crashes) {
            match one.blocks.get(jump.to.at()) {
                None => say(format!("block {number}: jumps to a block that doesn't exist")),
                Some(to) if to.params.len() != jump.with.len() || std::iter::zip(&to.params, &jump.with).any(|(param, val)| !is(val, &param.1)) => {
                    say(format!("block {number}: brings other values to block {} than that one wants", jump.to.at()));
                }
                Some(_) => {}
            }
        }
    }
    for input in one.inputs.iter().flatten() {
        let size = unit.size_of(input.ty);
        for part in &input.parts {
            let (Part::Loaded(at, _) | Part::Address(at)) = part;
            let Some((_, kind)) = one.params.get(*at as usize) else {
                say(format!("input {}: comes in through a parameter that doesn't exist", input.name));
                continue;
            };
            if let Part::Loaded(_, from) = part && from + kind.size() > size.next_power_of_two().max(8 * size.div_ceil(8)) {
                say(format!("input {}: a parameter gets more than there is", input.name));
            }
        }
    }
}
