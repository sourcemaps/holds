//! The code of a method, step by step (ECMA-335, part III), and which line each step comes from.

use rustc_hash::{FxHashMap, FxHashSet};
use super::meta::*;
use std::ops::Range;

/// Those that more than one place here knows. Short forms are read as the long ones.
pub mod op {
    pub const LDARG: u16 = 0xFE09;
    pub const LDARGA: u16 = 0xFE0A;
    pub const STARG: u16 = 0xFE0B;
    pub const LDLOC: u16 = 0xFE0C;
    pub const LDLOCA: u16 = 0xFE0D;
    pub const STLOC: u16 = 0xFE0E;
    pub const LDC_I4: u16 = 0x20;
    pub const DUP: u16 = 0x25;
    pub const CALL: u16 = 0x28;
    pub const NOP: u16 = 0x00;
    pub const RET: u16 = 0x2A;
    pub const BR: u16 = 0x38;
    pub const SWITCH: u16 = 0x45;
    pub const CALLVIRT: u16 = 0x6F;
    pub const NEWOBJ: u16 = 0x73;
    pub const CASTCLASS: u16 = 0x74;
    pub const ISINST: u16 = 0x75;
    pub const UNBOX: u16 = 0x79;
    pub const LDFLD: u16 = 0x7B;
    pub const LDFLDA: u16 = 0x7C;
    pub const STFLD: u16 = 0x7D;
    pub const LDSFLD: u16 = 0x7E;
    pub const LDSFLDA: u16 = 0x7F;
    pub const STSFLD: u16 = 0x80;
    pub const BOX: u16 = 0x8C;
    pub const NEWARR: u16 = 0x8D;
    pub const UNBOX_ANY: u16 = 0xA5;
    pub const LDTOKEN: u16 = 0xD0;
    pub const LEAVE: u16 = 0xDD;
    pub const LDFTN: u16 = 0xFE06;
    pub const LDVIRTFTN: u16 = 0xFE07;
    pub const CONSTRAINED: u16 = 0xFE16;
}

#[derive(Clone, Debug, Default)]
pub struct Op {
    pub at: u32,
    pub next: u32,
    pub code: u16,
    /// A number, a token, or where it jumps to.
    pub arg: i64,
    pub ways: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does {
    Catches(u32),
    /// The code there decides whether it catches.
    Asks(u32),
    /// Goes on after a jump out as well as after an error, or only after an error.
    Finally,
    Fault,
}

#[derive(Clone, Debug)]
pub struct Clause {
    pub does: Does,
    pub tried: Range<u32>,
    pub handler: Range<u32>,
}

#[derive(Default, Debug)]
pub struct Body {
    /// The signature of its locals.
    pub locals: u32,
    pub ops: Vec<Op>,
    pub clauses: Vec<Clause>,
}

impl Body {
    /// Where something jumps to.
    pub fn leaders(&self) -> FxHashSet<u32> {
        let mut all = FxHashSet::default();
        for one in &self.ops {
            match one.code {
                op::BR..=0x44 | op::LEAVE => _ = all.insert(one.arg as u32),
                op::SWITCH => all.extend(&one.ways),
                _ => {}
            }
        }
        all.extend(self.clauses.iter().flat_map(|one| [one.tried.start, one.handler.start]));
        all
    }

    /// From which steps can somebody still come back to the caller? All others only lead to an error.
    pub fn comes_back(&self) -> Vec<bool> {
        const THROW: u16 = 0x7A;
        // Somebody who catches the error may well look at it
        let mut does = vec![!self.clauses.is_empty(); self.ops.len()];
        let mut jumps: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
        for (at, one) in self.ops.iter().enumerate() {
            let to = if matches!(one.code, op::BR..=0x44 | op::LEAVE) { std::slice::from_ref(&one.arg).iter().map(|one| *one as u32).collect() } else { one.ways.clone() };
            to.into_iter().for_each(|to| jumps.entry(self.index(to)).or_default().push(at));
        }
        // `if 0 then ..`: F# puts that in front of each error of its own
        let is_dead = |at: usize| {
            let before = at.checked_sub(1).map(|one| &self.ops[one]).filter(|one| one.code == op::LDC_I4 && !jumps.contains_key(&at));
            before.is_some_and(|before| self.ops[at].code == if before.arg == 0 { 0x39 } else { 0x3A })
        };
        let goes_on = |at: usize| !matches!(self.ops[at].code, op::BR | op::LEAVE | op::RET | THROW | 0x27) && !is_dead(at);
        let mut todo: Vec<usize> = (0..self.ops.len()).filter(|at| matches!(self.ops[*at].code, op::RET | 0x27)).collect();
        while let Some(at) = todo.pop() {
            if std::mem::replace(&mut does[at], true) {
                continue;
            }
            todo.extend(jumps.get(&at).into_iter().flatten());
            todo.extend(at.checked_sub(1).filter(|before| goes_on(*before)));
        }
        does
    }

    pub fn index(&self, at: u32) -> usize {
        self.ops.partition_point(|one| one.at < at)
    }

    /// Does everything in it lead somewhere? These can be any bytes, and whoever goes through a body later counts on it: each jump leads to a step, the last
    /// step goes nowhere further, and whatever a step names is there and of the right kind.
    pub fn fits(&self, image: &Image, inputs: usize, locals: usize) -> bool {
        let is_step = |at: u32| self.ops.get(self.index(at)).is_some_and(|one| one.at == at);
        let end = self.ops.last().map_or(0, |one| one.next);
        let is_part = |one: &Range<u32>| one.start < one.end && is_step(one.start) && (one.end == end || is_step(one.end));
        let is_one_of = |token: i64, tables: &[u32]| tables.contains(&(token as u32 >> 24)) && image.has(token as u32);
        let fits = |one: &Op| match one.code {
            op::BR..=0x44 | op::LEAVE => is_step(one.arg as u32) && (0..=u32::MAX as i64).contains(&one.arg),
            op::SWITCH => one.ways.iter().all(|way| is_step(*way)),
            op::LDARG | op::LDARGA | op::STARG => (one.arg as usize) < inputs,
            op::LDLOC | op::LDLOCA | op::STLOC => (one.arg as usize) < locals,
            0x27 | op::CALL | op::CALLVIRT | op::NEWOBJ | op::LDFTN | op::LDVIRTFTN => is_one_of(one.arg, &[METHOD, MEMBER_REF, METHOD_SPEC]),
            0x29 => is_one_of(one.arg, &[LOCALS]),
            op::LDFLD..=op::STSFLD => is_one_of(one.arg, &[FIELD, MEMBER_REF]),
            0x70 | 0x71 | op::CASTCLASS | op::ISINST | op::UNBOX | 0x81 | op::BOX | op::NEWARR | 0x8F | 0xA3 | 0xA4 | op::UNBOX_ANY | 0xC2 | 0xC6 | 0xFE15 | op::CONSTRAINED | 0xFE1C => is_one_of(one.arg, &TYPES),
            op::LDTOKEN => is_one_of(one.arg, &[TYPE_DEF, TYPE_REF, TYPE_SPEC, METHOD, FIELD, MEMBER_REF, METHOD_SPEC]),
            _ => true,
        };
        let is_clause = |one: &Clause| is_part(&one.tried) && is_part(&one.handler) && match one.does { Does::Catches(what) => is_one_of(what as i64, &TYPES), Does::Asks(from) => is_step(from), _ => true };
        // `ret`, `br`, `throw`, `rethrow`, `leave`, and the ends of a `finally` and of what asks
        let is_last = self.ops.last().is_some_and(|one| matches!(one.code, 0x27 | op::RET | op::BR | 0x7A | 0xFE1A | op::LEAVE | 0xDC | 0xFE11));
        is_last && self.ops.iter().all(fits) && self.clauses.iter().all(is_clause)
    }
}

const TYPES: [u32; 3] = [TYPE_DEF, TYPE_REF, TYPE_SPEC];

fn number(data: &[u8], at: usize, bytes: usize) -> Option<u64> {
    Some(data.get(at..at + bytes)?.iter().rev().fold(0, |sum, one| sum << 8 | *one as u64))
}

pub fn read(data: &[u8]) -> Option<Body> {
    let first = *data.first()?;
    let (head, size, locals) = if first & 3 == 2 { (1, first as usize >> 2, 0) } else { ((data.get(1)? >> 4) as usize * 4, number(data, 4, 4)? as usize, number(data, 8, 4)? as u32) };
    let mut body = Body { locals, ops: steps(data.get(head..head + size)?)?, clauses: vec![] };
    let (mut at, mut has_more) = (head + size + 3 & !3, first & 3 == 3 && first & 8 != 0);
    while has_more {
        let kind = *data.get(at)?;
        let is_wide = kind & 0x40 != 0;
        let size = number(data, at + 1, if is_wide { 3 } else { 1 })? as usize;
        let (each, sizes) = if is_wide { (24, [4, 4, 4, 4, 4]) } else { (12, [2, 2, 1, 2, 1]) };
        for one in 0..size.saturating_sub(4) / each {
            let mut from = at + 4 + one * each;
            let mut next = |bytes: usize| {
                from += bytes;
                number(data, from - bytes, bytes).map(|one| one as u32)
            };
            let (kind, tried, tried_size, handler, handler_size, what) = (next(sizes[0])?, next(sizes[1])?, next(sizes[2])?, next(sizes[3])?, next(sizes[4])?, next(4)?);
            let does = [Does::Catches(what), Does::Asks(what), Does::Finally][(kind as usize).min(2)];
            let does = if kind == 4 { Does::Fault } else { does };
            body.clauses.push(Clause { does, tried: tried..tried.checked_add(tried_size)?, handler: handler..handler.checked_add(handler_size)? });
        }
        has_more = kind & 0x80 != 0 && size > 0;
        at = at + size + 3 & !3;
    }
    Some(body)
}

fn steps(code: &[u8]) -> Option<Vec<Op>> {
    let (mut all, mut at) = (vec![], 0);
    while at < code.len() {
        let mut one = Op { at: at as u32, code: code[at] as u16, ..Op::default() };
        at += 1;
        if one.code == 0xFE {
            one.code = 0xFE00 | *code.get(at)? as u16;
            at += 1;
        }
        let bytes = match one.code {
            0x0E..=0x13 | 0x1F | 0x2B..=0x37 | 0xDE | 0xFE12 | 0xFE19 => 1,
            0xFE09..=0xFE0E => 2,
            0x21 | 0x23 => 8,
            0x20 | 0x22 | 0x27..=0x29 | 0x38..=0x45 | 0x6F..=0x75 | 0x79 | 0x7B..=0x81 | 0x8C | 0x8D | 0x8F | 0xA3..=0xA5 | 0xC2 | 0xC6 | 0xD0 | 0xDD => 4,
            0xFE06 | 0xFE07 | 0xFE15 | 0xFE16 | 0xFE1C => 4,
            _ => 0,
        };
        let unsigned = number(code, at, bytes)? as i64;
        at += bytes;
        let signed = if bytes == 0 { 0 } else { unsigned << (64 - bytes * 8) >> (64 - bytes * 8) };
        let (long, arg) = match one.code {
            small @ 0x02..=0x05 => (op::LDARG, small as i64 - 0x02),
            small @ 0x06..=0x09 => (op::LDLOC, small as i64 - 0x06),
            small @ 0x0A..=0x0D => (op::STLOC, small as i64 - 0x0A),
            small @ 0x0E..=0x13 => ([op::LDARG, op::LDARGA, op::STARG, op::LDLOC, op::LDLOCA, op::STLOC][small as usize - 0x0E], unsigned),
            small @ 0x15..=0x1E => (op::LDC_I4, small as i64 - 0x16),
            0x1F | 0x20 => (op::LDC_I4, signed),
            jump @ 0x2B..=0x37 => (jump + 0x0D, at as i64 + signed),
            jump @ (0x38..=0x44 | op::LEAVE) => (jump, at as i64 + signed),
            0xDE => (op::LEAVE, at as i64 + signed),
            other => (other, unsigned),
        };
        (one.code, one.arg) = (long, arg);
        if one.code == op::SWITCH {
            let end = at + unsigned as usize * 4;
            for way in 0..unsigned as usize {
                one.ways.push((end as i64 + number(code, at + way * 4, 4)? as i32 as i64) as u32);
            }
            at = end;
        }
        one.next = at as u32;
        all.push(one);
    }
    Some(all)
}

/// Which line each step of a method comes from, and in which file: from which place in the code on. Line 0: the compiler has made it up.
#[derive(Default, Clone, Debug)]
pub struct Lines(pub Vec<(u32, u32, u32)>);

impl Lines {
    pub fn read(pdb: &Image, method: u32) -> Lines {
        let mut rest = Bytes(pdb.blob(METHOD_LINES, method, 1));
        let mut document = pdb.cell(METHOD_LINES, method, 0);
        rest.number(); // its locals
        if document == 0 {
            document = rest.number();
        }
        let (mut all, mut at, mut line) = (vec![], 0, 0);
        let mut is_first = true;
        while !rest.0.is_empty() {
            let further = rest.number();
            if further == 0 && !all.is_empty() {
                document = rest.number();
                continue;
            }
            at += further;
            let lines = rest.number();
            let columns = if lines == 0 { rest.number() as i32 } else { rest.signed() };
            if (lines, columns) == (0, 0) {
                all.push((at, document, 0));
                continue;
            }
            // the line where it begins, and then the column
            line = if is_first { rest.number() as i32 } else { line + rest.signed() };
            if is_first { _ = rest.number() } else { _ = rest.signed() }
            is_first = false;
            all.push((at, document, line as u32));
        }
        Lines(all)
    }

    /// The last line that began before, or 0.
    pub fn at(&self, at: u32) -> (u32, u32) {
        self.0[..self.0.partition_point(|one| one.0 <= at)].iter().rev().find(|one| one.2 > 0).map_or((0, 0), |one| (one.1, one.2))
    }

    pub fn first(&self) -> Option<(u32, u32)> {
        self.0.iter().find(|one| one.2 > 0).map(|one| (one.1, one.2))
    }
}

/// The files that a `.pdb` speaks of. The first one is number 1.
pub fn documents(pdb: &Image) -> Vec<String> {
    (1..=pdb.rows(DOCUMENT)).map(|row| {
        let mut rest = Bytes(pdb.blob(DOCUMENT, row, 0));
        let between = rest.byte();
        let mut parts = vec![];
        while !rest.0.is_empty() {
            parts.push(String::from_utf8_lossy(pdb.blob_at(rest.number())).into_owned());
        }
        parts.join(if between == 0 { "".into() } else { (between as char).to_string() }.as_str())
    }).collect()
}
