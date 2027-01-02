//! Writes functions that say whether an input or an answer fits a pattern such as `None | Some(1..=12)`, with nothing but the types that the core
//! knows of it. They're no F#, so they also work for what's private, and nothing has to be compiled again.

use super::*;
use crate::core::form::*;
use crate::core::lines::{Bound, Pattern};

/// `value`: `shelf.items.len()`, with the name of the input in front, or nothing for the answer.
pub fn fits(unit: &mut Unit, of: usize, gives: &Kind, on: On, value: &str, pattern: &Pattern) -> Result<Fits, Text> {
    let function = unit.functions[of].clone();
    let name = format!("does it fit {}, {value}", unit.symbols.len());
    let symbol = unit.symbol(&name);
    let mut ask = Ask { unit, registers: function.params.iter().map(|one| one.0 + 1).max().unwrap_or(0), blocks: vec![vec![]], ends: vec![End::Never], at: 0 };
    let inputs = function.inputs.clone()?;
    let (ty, at) = match on {
        On::Answer => {
            let ty = function.answer.ok_or("nobody knows what it gives")?;
            let to = ask.register();
            let args = function.params.iter().map(|one| (Val::Reg(one.0), one.1.clone())).collect();
            ask.step(What::Call { to: Some(to), kind: gives.clone(), who: Who::Known(function.symbol), args, if_crash: None });
            (ty, ask.room(ty, &[(Val::Reg(to), gives.clone(), 0)]))
        }
        On::Input(at) => {
            let input = &inputs[at];
            let param = |at: u32| (Val::Reg(function.params[at as usize].0), function.params[at as usize].1.clone());
            match input.parts[..] {
                [Part::Address(at)] => (input.ty, param(at).0),
                ref parts => {
                    let parts: Vec<_> = parts.iter().filter_map(|one| if let Part::Loaded(at, by) = *one { Some((param(at).0, param(at).1, by)) } else { None }).collect();
                    (input.ty, ask.room(input.ty, &parts))
                }
            }
        }
    };
    let no = ask.block();
    ask.ends[no as usize] = End::Give(Some(Val::Num(0, 1)));
    let (ty, at) = ask.inside(ty, at, value.split_once('.').map_or("", |one| one.1), no)?;
    ask.test(ty, at, pattern, no)?;
    ask.end(End::Give(Some(Val::Num(1, 1))));
    let Ask { unit, registers, blocks, ends, .. } = ask;
    let blocks = blocks.into_iter().zip(ends).map(|(steps, end)| Block { params: vec![], steps, end }).collect();
    let answer = Some(unit.add_type(Type::Num { bits: 1, signed: false, only: None, shown: Shown::Bool }));
    unit.add_function(Function { symbol, place: Place::default(), is_ours: false, params: function.params, inputs: Ok(inputs), answer, registers, blocks, looks: vec![] });
    Ok(Fits::Asks(name.into()))
}

struct Ask<'a> {
    unit: &'a mut Unit,
    registers: u32,
    blocks: Vec<Vec<Step>>,
    ends: Vec<End>,
    at: usize,
}

impl Ask<'_> {
    fn register(&mut self) -> Reg {
        self.registers += 1;
        self.registers - 1
    }

    fn block(&mut self) -> BlockId {
        self.blocks.push(vec![]);
        self.ends.push(End::Never);
        self.blocks.len() as BlockId - 1
    }

    fn step(&mut self, what: What) {
        self.blocks[self.at].push(Step { place: Place::default(), what });
    }

    fn end(&mut self, end: End) {
        self.ends[self.at] = end;
    }

    /// Goes on in a new block if it's so.
    fn only_if(&mut self, when: Val, no: BlockId) {
        let next = self.block();
        self.end(End::If { when, yes: Jump { to: next, with: vec![] }, no: Jump { to: no, with: vec![] } });
        self.at = next as usize;
    }

    fn room(&mut self, ty: TypeId, parts: &[(Val, Kind, u64)]) -> Val {
        let to = self.register();
        let size = self.unit.size_of(ty).max(8);
        self.step(What::Room { to, size: Val::Num(size as u128, 64), align: 8, is_local: true, is_zero: true });
        for (val, kind, by) in parts {
            let at = self.further(&Val::Reg(to), *by);
            self.step(What::Store { kind: kind.clone(), val: val.clone(), at, null_crashes: false, is_head: false });
        }
        Val::Reg(to)
    }

    fn further(&mut self, from: &Val, plus: u64) -> Val {
        if plus == 0 {
            return from.clone();
        }
        let to = self.register();
        self.step(What::Move { to, from: from.clone(), plus: plus as i64, by: vec![], within: 0 });
        Val::Reg(to)
    }

    fn load(&mut self, kind: Kind, at: &Val, plus: u64) -> Val {
        let at = self.further(at, plus);
        let to = self.register();
        self.step(What::Load { to, kind, at, null_crashes: true, is_head: false });
        Val::Reg(to)
    }

    fn compare(&mut self, op: Compare, bits: u8, a: Val, b: Val) -> Val {
        let to = self.register();
        self.step(What::Compare { to, op, bits, a, b });
        Val::Reg(to)
    }

    /// What's behind an address, if there's one.
    fn behind(&mut self, ty: TypeId, at: &Val, no: BlockId) -> (TypeId, Val) {
        let Type::Address { to, may_be_null, .. } = self.unit.types[ty as usize] else { return (ty, at.clone()) };
        let to_it = self.load(Kind::Address, at, 0);
        if may_be_null {
            let is_there = self.compare(Compare::Differs, 64, to_it.clone(), Val::Num(0, 64));
            self.only_if(is_there, no);
        }
        (to, to_it)
    }

    /// Follows `.items.len()`.
    fn inside(&mut self, mut ty: TypeId, mut at: Val, path: &str, no: BlockId) -> Result<(TypeId, Val), Text> {
        for name in path.split('.').filter(|one| !one.is_empty()) {
            (ty, at) = self.behind(ty, &at, no);
            let (field, by) = match &self.unit.types[ty as usize] {
                Type::List { count_at, .. } if name == "len()" => (self.unit.types.len() as TypeId, *count_at),
                Type::Struct { fields, .. } => fields.iter().find(|one| &*one.name == name).map(|one| (one.ty, one.at)).ok_or_else(|| format!("it has no `{name}` that can be read here"))?,
                _ => return Err(format!("it has no `{name}` that can be read here").into()),
            };
            if field == self.unit.types.len() as TypeId {
                self.unit.add_type(Type::Num { bits: 64, signed: false, only: None, shown: Shown::Number });
            }
            (ty, at) = (field, self.further(&at, by));
        }
        Ok((ty, at))
    }

    /// Goes on if the value that lies there fits, and to `no` otherwise.
    fn test(&mut self, ty: TypeId, at: Val, pattern: &Pattern, no: BlockId) -> Result<(), Text> {
        let ends = |low: &Option<Bound>, high: &Option<Bound>, whole| (low.clone(), high.clone(), whole);
        let (low, high, whole) = match pattern {
            Pattern::Any => return Ok(()),
            Pattern::Or(all) => {
                let done = self.block();
                for (which, one) in all.iter().enumerate() {
                    let other = if which + 1 == all.len() { no } else { self.block() };
                    self.test(ty, at.clone(), one, other)?;
                    self.end(End::Goto(Jump { to: done, with: vec![] }));
                    self.at = other as usize;
                }
                self.at = done as usize;
                return Ok(());
            }
            Pattern::Named(path, inside) => return self.test_case(ty, at, path, inside.as_deref(), no),
            Pattern::One(Bound::Name(path)) => return self.test_case(ty, at, path, None, no),
            Pattern::Tuple(all) => {
                let (ty, at) = self.behind(ty, &at, no);
                let Type::Struct { fields, .. } = self.unit.types[ty as usize].clone() else { return Err("it's no tuple".into()) };
                return self.test_fields(&fields, &at, all, no);
            }
            Pattern::One(one) => ends(&Some(one.clone()), &Some(one.clone()), true),
            Pattern::Range(low, high, whole) => ends(low, high, *whole),
        };
        match self.unit.types[ty as usize].clone() {
            Type::Num { bits, signed, shown, .. } => {
                let number = |one: &Bound| match (one, shown) {
                    (Bound::Whole(minus, much, kind), Shown::Number) if kind.is_empty() => i128::try_from(*much).ok().map(|one| if *minus { -one } else { one }),
                    (Bound::Letter(one), Shown::Letter) => Some(*one as i128),
                    (Bound::Bool(one), Shown::Bool) => Some(*one as i128),
                    _ => None,
                };
                let (least, most) = if signed { (-1i128 << (bits - 1), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
                let end = |one: &Option<Bound>, other| one.as_ref().map_or(Some(other), number).ok_or_else(|| Text::from(format!("`{pattern}` isn't made of values that it can have")));
                let (low, high) = (end(&low, least)?.max(least), (end(&high, most)? - (!whole && high.is_some()) as i128).min(most));
                if low > high {
                    self.end(End::Goto(Jump { to: no, with: vec![] }));
                    self.at = self.block() as usize;
                    return Ok(());
                }
                let value = self.load(Kind::Num(bits), &at, 0);
                let op = if signed { Compare::AtMostS } else { Compare::AtMostU };
                let as_bits = |one: i128| Val::Num(one as u128 & (u128::MAX >> (128 - bits)), bits);
                let above = self.compare(op, bits, as_bits(low), value.clone());
                self.only_if(above, no);
                let below = self.compare(op, bits, value, as_bits(high));
                self.only_if(below, no);
            }
            Type::Float { bits } => {
                let number = |one: &Bound| match one {
                    Bound::Float(text, _) if bits == 32 => text.replace('_', "").parse().ok().map(|one: f32| one.to_bits() as u64),
                    Bound::Float(text, _) => text.replace('_', "").parse().ok().map(f64::to_bits),
                    _ => None,
                };
                let value = self.load(Kind::Float(bits), &at, 0);
                for (one, is_low) in [(low, true), (high, false)] {
                    let Some(one) = one else { continue };
                    let one = Val::Float(number(&one).ok_or_else(|| Text::from(format!("`{one}` is no decimal number")))?, bits);
                    let (a, b) = if is_low { (one, value.clone()) } else { (value.clone(), one) };
                    let to = self.register();
                    self.step(What::FloatCompare { to, op: if is_low || whole { FloatCompare::AtMost } else { FloatCompare::Less }, bits, a, b, or_nan: false });
                    self.only_if(Val::Reg(to), no);
                }
            }
            _ => return Err(format!("`{pattern}` can't be compared with it").into()),
        }
        Ok(())
    }

    fn test_fields(&mut self, fields: &[Field], at: &Val, all: &[Pattern], no: BlockId) -> Result<(), Text> {
        let fields: Vec<&Field> = fields.iter().filter(|one| !one.name.is_empty()).collect();
        if fields.len() != all.len() {
            return Err(format!("it has {} values in it, and the pattern has {}", fields.len(), all.len()).into());
        }
        for (field, one) in fields.into_iter().zip(all) {
            let at = self.further(at, field.at);
            self.test(field.ty, at, one, no)?;
        }
        Ok(())
    }

    /// `None`, `Shape.Circle(1..=9)`
    fn test_case(&mut self, ty: TypeId, at: Val, path: &[String], inside: Option<&[Pattern]>, no: BlockId) -> Result<(), Text> {
        let (name, of) = path.split_last().ok_or("it has no name")?;
        let missing = || Text::from(format!("it has no `{}`", path.join(".")));
        if let ("None", Type::Address { to, may_be_null: true, .. }) = (name.as_str(), &self.unit.types[ty as usize])
            && matches!(&self.unit.types[*to as usize], Type::Struct { name, .. } if &**name == "Some")
        {
            let to_it = self.load(Kind::Address, &at, 0);
            let is_none = self.compare(Compare::Equal, 64, to_it, Val::Num(0, 64));
            self.only_if(is_none, no);
            return if inside.is_none() { Ok(()) } else { Err(missing()) };
        }
        let (ty, at) = self.behind(ty, &at, no);
        match self.unit.types[ty as usize].clone() {
            Type::Struct { name: its, fields, .. } if *its == **name && of.is_empty() => inside.map_or(Ok(()), |all| self.test_fields(&fields, &at, all, no)),
            Type::Choice { name: its, tag_at, tag_bits, cases, .. } if of.last().is_none_or(|one| **one == *its) => {
                let case = cases.iter().find(|one| *one.name == **name).ok_or_else(missing)?;
                let tag = self.load(Kind::Num(tag_bits), &at, tag_at);
                for one in cases.iter().filter(|one| if case.tag.is_some() { one.tag == case.tag } else { one.tag.is_some() }) {
                    let is_it = self.compare(if case.tag.is_some() { Compare::Equal } else { Compare::Differs }, tag_bits, tag.clone(), Val::Num(one.tag.unwrap_or(0), tag_bits));
                    self.only_if(is_it, no);
                }
                inside.map_or(Ok(()), |all| self.test_fields(&case.fields, &at, all, no))
            }
            _ => Err(missing()),
        }
    }
}
