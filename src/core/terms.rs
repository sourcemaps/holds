//! Numbers that aren't known yet: sums of bits, as the processor sees them. Equal terms are the same term.

use super::work;
use super::z3::Solver;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Term(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    Const(u128),
    Var(u32),
    Not,
    Add,
    Sub,
    Mul,
    DivU,
    DivS,
    RemU,
    RemS,
    And,
    Or,
    Xor,
    /// Shifts by the width or more give zero, or the sign.
    Shl,
    ShrU,
    ShrS,
    /// These give one bit.
    Eq,
    LessU,
    LessS,
    /// (one bit, then, else)
    If,
    WiderU,
    WiderS,
    /// The bits from here on, as many as the width says.
    Cut(u8),
    /// (the upper part, the lower part)
    Join,
    Ones,
    /// How many zeros stand at the upper end.
    Leading,
    /// The same bits, the other way round.
    Reversed,
    Float(FloatOp),
    /// (a decimal that got calculated, what it is if that's `NaN`). Which `NaN` comes out depends on the processor and on what the compiler has
    /// calculated itself. For decimals they're all the same.
    AnyNan,
}

/// Their inputs have the width of the first argument: 32 or 64.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FloatOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Less,
    LessOrEq,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    Round,
    RoundEven,
    FromU,
    FromS,
    ToU,
    ToS,
    ToFloat,
}

impl FloatOp {
    /// All of its inputs are decimals, and it makes no difference which `NaN` one of them is.
    fn takes_decimals(self) -> bool {
        match self {
            FloatOp::Add | FloatOp::Sub | FloatOp::Mul | FloatOp::Div | FloatOp::Rem | FloatOp::Eq | FloatOp::Less | FloatOp::LessOrEq | FloatOp::Sqrt | FloatOp::Floor | FloatOp::Ceil | FloatOp::Trunc | FloatOp::Round | FloatOp::RoundEven | FloatOp::ToU | FloatOp::ToS | FloatOp::ToFloat => true,
            FloatOp::FromU | FloatOp::FromS => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Node {
    pub op: Op,
    pub width: u8,
    pub args: [Term; 3],
}

/// What's true of a term everywhere: which numbers it can be at all, and which variables it depends on.
#[derive(Clone, Copy)]
struct About {
    range: Range,
    only: Only,
    /// Every bit of it was set once. Otherwise it can be moved around and taken apart, but nothing may depend on it.
    is_set: bool,
    /// How long it would be if somebody wrote it down.
    size: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Only {
    Nothing,
    One(u32),
    Many,
}

/// From and to, both with and without a sign.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range {
    pub low: u128,
    pub high: u128,
    pub low_s: i128,
    pub high_s: i128,
}

/// Which of the 256 values of a small variable are meant.
pub type Bits = [u64; 4];

pub struct Terms {
    nodes: Vec<Node>,
    about: Vec<About>,
    known: FxHashMap<Node, Term>,
    vars: Vec<Range>,
    tables: FxHashMap<Term, Box<[u128; 256]>>,
    /// For `Facts`: what it has found out about each of them.
    pub truths: FxHashMap<Term, super::facts::Truth>,
    /// The same, about what's below what, as long as it works on one question.
    pub ordered: FxHashMap<(Op, Term, Term, [bool; 2]), bool>,
    /// What it was asked about them, and it's only begun if that happens.
    pub solver: Solver,
    /// Numbers that something depended on.
    compared: Vec<u128>,
    /// Which `NaN` each calculated decimal is, if it's one.
    nans: FxHashMap<Term, Term>,
}

const NONE: Term = Term(0);

pub fn mask(width: u8) -> u128 {
    if width >= 128 { u128::MAX } else { (1 << width) - 1 }
}

/// Every decimal with all of these bits is `NaN`.
fn nan(width: u8) -> u128 {
    if width == 32 { f32::NAN.to_bits() as u128 } else { f64::NAN.to_bits() as u128 }
}

/// With this on its right side, nothing changes. Not every operation has such a number.
fn same_with(op: FloatOp, width: u8) -> Option<u128> {
    let one = match op {
        FloatOp::Add => -0.0,
        FloatOp::Sub => 0.0,
        FloatOp::Mul | FloatOp::Div => 1.0f64,
        // any other: it has none, as far as anybody here knows
        _ => return None,
    };
    Some(if width == 32 { (one as f32).to_bits() as u128 } else { one.to_bits() as u128 })
}

fn is_nan(value: u128, width: u8) -> bool {
    if width == 32 { f32::from_bits(value as u32).is_nan() } else { f64::from_bits(value as u64).is_nan() }
}

pub fn signed(value: u128, width: u8) -> i128 {
    let shift = 128 - width as u32;
    ((value << shift) as i128) >> shift
}

impl Range {
    pub fn all(width: u8) -> Self {
        let half = 128 - width as u32;
        Range { low: 0, high: mask(width), low_s: i128::MIN >> half, high_s: i128::MAX >> half }
    }

    pub fn one(value: u128, width: u8) -> Self {
        let value_s = signed(value, width);
        Range { low: value, high: value, low_s: value_s, high_s: value_s }
    }

    pub fn from_to(low: u128, high: u128, width: u8) -> Self {
        Range { low, high, ..Self::all(width) }.tight(width)
    }

    pub fn from_to_s(low_s: i128, high_s: i128, width: u8) -> Self {
        Range { low_s, high_s, ..Self::all(width) }.tight(width)
    }

    pub fn is_empty(&self) -> bool {
        self.low > self.high || self.low_s > self.high_s
    }

    pub fn both(self, other: Self, width: u8) -> Self {
        Range {
            low: self.low.max(other.low),
            high: self.high.min(other.high),
            low_s: self.low_s.max(other.low_s),
            high_s: self.high_s.min(other.high_s),
        }
        .tight(width)
    }

    fn either(self, other: Self) -> Self {
        Range {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
            low_s: self.low_s.min(other.low_s),
            high_s: self.high_s.max(other.high_s),
        }
    }

    /// What the one side says about the other.
    fn tight(mut self, width: u8) -> Self {
        for _ in 0..2 {
            if self.is_empty() {
                return self;
            }
            let half = 1u128 << (width - 1);
            if self.high < half || self.low >= half {
                self.low_s = self.low_s.max(signed(self.low, width));
                self.high_s = self.high_s.min(signed(self.high, width));
            }
            if self.low_s >= 0 || self.high_s < 0 {
                self.low = self.low.max(self.low_s as u128 & mask(width));
                self.high = self.high.min(self.high_s as u128 & mask(width));
            }
        }
        self
    }
}

/// What a number is for, if somebody has to guess one.
#[derive(Clone, Copy)]
pub enum Likely {
    Number,
    Decimal,
    Letter,
    Count,
}

impl Terms {
    pub fn new() -> Self {
        let mut all = Terms { nodes: vec![], about: vec![], known: FxHashMap::default(), vars: vec![], tables: FxHashMap::default(), truths: FxHashMap::default(), ordered: FxHashMap::default(), solver: Solver::default(), compared: vec![], nans: FxHashMap::default() };
        all.number(0, 1);
        all.number(1, 1);
        all
    }

    pub fn node(&self, one: Term) -> &Node {
        &self.nodes[one.0 as usize]
    }

    pub fn width(&self, one: Term) -> u8 {
        self.node(one).width
    }

    pub fn only(&self, one: Term) -> Only {
        self.about[one.0 as usize].only
    }

    /// What it can be, whatever the path.
    pub fn everywhere(&self, one: Term) -> Range {
        self.about[one.0 as usize].range
    }

    pub fn var_range(&self, var: u32) -> Range {
        self.vars[var as usize]
    }

    pub fn value(&self, one: Term) -> Option<u128> {
        match self.node(one).op {
            Op::Const(value) => Some(value),
            // any other: no plain number, so less is known
            _ => None,
        }
    }

    /// All plain numbers so far, with their widths. Only the first ones, if there are very many.
    pub fn numbers(&self) -> Vec<(u8, u128)> {
        let number = |node: &Node| if let Op::Const(value) = node.op { Some((node.width, value)) } else { None };
        self.nodes.iter().filter_map(number).filter(|one| one.0 > 1).take(60).collect()
    }

    pub fn yes(&self) -> Term {
        Term(1)
    }

    pub fn no(&self) -> Term {
        Term(0)
    }

    pub fn number(&mut self, value: u128, width: u8) -> Term {
        self.add(Op::Const(value & mask(width)), width, [NONE; 3])
    }

    pub fn boolean(&mut self, value: bool) -> Term {
        Term(value as u32)
    }

    /// Calculates with decimals.
    pub fn float(&mut self, op: FloatOp, width: u8, args: &[Term]) -> Term {
        let one = self.make(Op::Float(op), width, args);
        if self.value(one).is_some_and(|value| !is_nan(value, width)) {
            return one;
        }
        let any = match self.nans.get(&one) {
            Some(&any) => any,
            None => {
                let (any, nan) = (self.var(width, Range::all(width)), self.number(nan(width), width));
                let any = self.make(Op::Or, width, &[any, nan]);
                self.nans.insert(one, any);
                any
            }
        };
        self.make(Op::AnyNan, width, &[one, any])
    }

    pub fn var(&mut self, width: u8, range: Range) -> Term {
        self.vars.push(range.both(Range::all(width), width));
        self.add(Op::Var(self.vars.len() as u32 - 1), width, [NONE; 3])
    }

    /// How many numbers have got a name so far that nobody knows.
    pub fn count_vars(&self) -> u32 {
        self.vars.len() as u32
    }

    /// Without what's added to it, and as wide as it was at first.
    fn bare(&self, mut one: Term) -> Term {
        loop {
            let node = self.node(one);
            match node.op {
                Op::WiderU | Op::WiderS => one = node.args[0],
                Op::Add if self.value(node.args[1]).is_some() => one = node.args[0],
                // any other: stays as it is
                _ => return one,
            }
        }
    }

    /// If this is so many times the other one, and maybe more on top of that: how many times?
    pub fn times_in(&self, one: Term, other: Term) -> Option<u128> {
        let node = self.node(one);
        let is_it = |one: Term| self.bare(one) == self.bare(other);
        match (node.op, self.value(node.args[1])) {
            (Op::Mul, Some(times)) if is_it(node.args[0]) => Some(times),
            (Op::Shl, Some(by @ 0..32)) if is_it(node.args[0]) => Some(1 << by),
            (Op::Add, _) if !is_it(one) => self.times_in(node.args[0], other).or_else(|| self.times_in(node.args[1], other)),
            _ => is_it(one).then_some(1),
        }
    }

    /// Every such number that anybody has asked for.
    pub fn times_of(&self, other: Term) -> Vec<u128> {
        let mut found: Vec<u128> = (0..self.nodes.len() as u32).filter(|&at| matches!(self.nodes[at as usize].op, Op::Mul | Op::Shl)).filter_map(|at| self.times_in(Term(at), other)).collect();
        found.sort_unstable_by(|a, b| b.cmp(a));
        found.dedup();
        found
    }

    /// Bits that were never set, as a part of something that was.
    pub fn never_set(&mut self, width: u8) -> Term {
        let one = self.var(width, Range::all(width));
        self.about[one.0 as usize].is_set = false;
        one
    }

    pub fn is_set(&self, one: Term) -> bool {
        self.about[one.0 as usize].is_set
    }

    pub fn size(&self, one: Term) -> u32 {
        self.about[one.0 as usize].size
    }

    fn add(&mut self, op: Op, width: u8, args: [Term; 3]) -> Term {
        let node = Node { op, width, args };
        if let Some(&one) = self.known.get(&node) {
            return one;
        }
        let range = self.range_of(&node, |all, one| all.everywhere(one));
        let only = match op {
            Op::Const(_) => Only::Nothing,
            Op::Var(var) => Only::One(var),
            // any other: `count` has every kind by name
            _ => args[..op.count()].iter().fold(Only::Nothing, |all, one| match (all, self.only(*one)) {
                (Only::Nothing, one) | (one, Only::Nothing) => one,
                (one, other) if one == other => one,
                _ => Only::Many,
            }),
        };
        if matches!(op, Op::Eq | Op::LessU | Op::LessS | Op::RemU | Op::RemS | Op::DivU) {
            for value in [args[0], args[1]].map(|one| self.value(one)).into_iter().flatten() {
                if self.compared.len() < 64 && !self.compared.contains(&value) {
                    self.compared.push(value);
                }
            }
        }
        let one = Term(self.nodes.len() as u32);
        self.nodes.push(node);
        let is_set = args[..op.count()].iter().all(|one| self.is_set(*one));
        let size = args[..op.count()].iter().fold(1u32, |all, one| all.saturating_add(self.size(*one)));
        self.about.push(About { range, only, is_set, size });
        self.known.insert(node, one);
        one
    }

    /// What an operation can give, if its inputs can only be so much.
    pub fn range_of(&self, node: &Node, mut of: impl FnMut(&Self, Term) -> Range) -> Range {
        let width = node.width;
        let all = Range::all(width);
        let [a, b, c] = node.args;
        match node.op {
            Op::Const(value) => Range::one(value, width),
            Op::Var(var) => self.vars[var as usize],
            Op::Not => {
                let a = of(self, a);
                Range { low: mask(width) - a.high, high: mask(width) - a.low, low_s: !a.high_s, high_s: !a.low_s }.tight(width)
            }
            Op::Add | Op::Sub | Op::Mul => {
                let (a, b) = (of(self, a), of(self, b));
                let (unsigned, with_sign) = match node.op {
                    Op::Add => ((a.low.checked_add(b.low), a.high.checked_add(b.high)), (a.low_s.checked_add(b.low_s), a.high_s.checked_add(b.high_s))),
                    Op::Sub => ((a.low.checked_sub(b.high), a.high.checked_sub(b.low)), (a.low_s.checked_sub(b.high_s), a.high_s.checked_sub(b.low_s))),
                    Op::Mul => {
                        let corners = [a.low_s.checked_mul(b.low_s), a.low_s.checked_mul(b.high_s), a.high_s.checked_mul(b.low_s), a.high_s.checked_mul(b.high_s)];
                        let corners: Option<Vec<i128>> = corners.into_iter().collect();
                        let ends = corners.map(|all| (*all.iter().min().unwrap(), *all.iter().max().unwrap()));
                        ((a.low.checked_mul(b.low), a.high.checked_mul(b.high)), (ends.map(|one| one.0), ends.map(|one| one.1)))
                    }
                    // any other: it can give anything
                    _ => ((None, None), (None, None)),
                };
                let mut range = all;
                match unsigned {
                    (Some(low), Some(high)) if high <= mask(width) => (range.low, range.high) = (low, high),
                    // Both ends go around once, so everything between does
                    (Some(low), Some(high)) if node.op == Op::Add && width < 128 && low > mask(width) => {
                        (range.low, range.high) = (low & mask(width), high & mask(width));
                    }
                    (None, None) if node.op == Op::Sub => {
                        (range.low, range.high) = (a.low.wrapping_sub(b.high) & mask(width), a.high.wrapping_sub(b.low) & mask(width));
                    }
                    _ => {}
                }
                if let (Some(low), Some(high)) = with_sign
                    && low >= all.low_s
                    && high <= all.high_s
                {
                    (range.low_s, range.high_s) = (low, high);
                }
                range.tight(width)
            }
            Op::DivU => {
                let (a, b) = (of(self, a), of(self, b));
                if b.low == 0 || b.high == 0 { all } else { Range::from_to(a.low / b.high, a.high / b.low, width) }
            }
            Op::RemU => {
                let (a, b) = (of(self, a), of(self, b));
                match b.high {
                    0 => Range::from_to(0, a.high, width),
                    _ if a.high < b.low => a,
                    most => Range::from_to(0, if b.low == 0 { a.high } else { a.high.min(most - 1) }, width),
                }
            }
            Op::DivS => {
                let (a, b) = (of(self, a), of(self, b));
                if b.low_s <= 0 && b.high_s >= 0 || b.low_s > b.high_s || a.low_s == all.low_s && b.low_s <= -1 {
                    return all;
                }
                let corners = [a.low_s / b.low_s, a.low_s / b.high_s, a.high_s / b.low_s, a.high_s / b.high_s];
                Range::from_to_s(*corners.iter().min().unwrap(), *corners.iter().max().unwrap(), width)
            }
            Op::RemS => {
                let (a, b) = (of(self, a), of(self, b));
                let most = b.low_s.unsigned_abs().max(b.high_s.unsigned_abs());
                if b.low_s <= 0 && b.high_s >= 0 || most > i128::MAX as u128 {
                    return all;
                }
                let most = most as i128 - 1;
                Range::from_to_s(if a.low_s < 0 { (-most).max(a.low_s) } else { 0 }, if a.high_s > 0 { most.min(a.high_s) } else { 0 }, width)
            }
            Op::And => {
                let (a, b) = (of(self, a), of(self, b));
                if width == 1 || a.low == a.high && b.low == b.high {
                    return Range::from_to(a.low & b.low, a.high & b.high, width);
                }
                Range::from_to(0, a.high.min(b.high), width)
            }
            Op::Or | Op::Xor => {
                let (a, b) = (of(self, a), of(self, b));
                if a.low == a.high && b.low == b.high {
                    return Range::one(if node.op == Op::Or { a.low | b.low } else { a.low ^ b.low }, width);
                }
                let most = mask(128 - (a.high | b.high).leading_zeros() as u8);
                Range::from_to(if node.op == Op::Or { a.low.max(b.low) } else { 0 }, most, width)
            }
            Op::Shl => {
                let (a, b) = (of(self, a), of(self, b));
                if b.high >= width as u128 || a.high.leading_zeros() < b.high as u32 || a.high << b.high > mask(width) {
                    return all;
                }
                Range::from_to(a.low << b.low, a.high << b.high, width)
            }
            Op::ShrU => {
                let (a, b) = (of(self, a), of(self, b));
                let by = |value: u128, shift: u128| if shift >= width as u128 { 0 } else { value >> shift };
                Range::from_to(by(a.low, b.high), by(a.high, b.low), width)
            }
            Op::ShrS => {
                let (a, b) = (of(self, a), of(self, b));
                let by = |value: i128, shift: u128| value >> shift.min(127);
                let corners = [by(a.low_s, b.low), by(a.low_s, b.high), by(a.high_s, b.low), by(a.high_s, b.high)];
                Range::from_to_s(*corners.iter().min().unwrap(), *corners.iter().max().unwrap(), width)
            }
            Op::Eq => {
                let (x, y) = (of(self, a), of(self, b));
                let never = x.high < y.low || y.high < x.low || x.high_s < y.low_s || y.high_s < x.low_s;
                let always = x.low == x.high && x == y;
                Range::from_to(always as u128, !never as u128, 1)
            }
            Op::LessU => {
                let (x, y) = (of(self, a), of(self, b));
                Range::from_to((x.high < y.low) as u128, (x.low < y.high) as u128, 1)
            }
            Op::LessS => {
                let (x, y) = (of(self, a), of(self, b));
                Range::from_to((x.high_s < y.low_s) as u128, (x.low_s < y.high_s) as u128, 1)
            }
            Op::If => match of(self, a) {
                Range { low: 1, .. } => of(self, b),
                Range { high: 0, .. } => of(self, c),
                _ => of(self, b).either(of(self, c)),
            },
            Op::WiderU => {
                let a = of(self, a);
                Range::from_to(a.low, a.high, width)
            }
            Op::WiderS => {
                let a = of(self, a);
                Range::from_to_s(a.low_s, a.high_s, width)
            }
            Op::Cut(from) => {
                let from_width = self.width(a);
                let a = of(self, a);
                let (low, high) = (a.low >> from, a.high >> from);
                if low >> width == high >> width || width >= 128 {
                    return Range::from_to(low & mask(width), high & mask(width), width);
                }
                if from == 0 && a.low_s >= all.low_s && a.high_s <= all.high_s && from_width > width {
                    return Range::from_to_s(a.low_s, a.high_s, width);
                }
                all
            }
            Op::Join => {
                let lower = self.width(b);
                let (a, b) = (of(self, a), of(self, b));
                Range::from_to(a.low << lower | b.low, a.high << lower | b.high, width)
            }
            Op::Ones => Range::from_to(0, self.width(a) as u128, width),
            Op::Leading => {
                let spare = 128 - self.width(a) as u32;
                let a = of(self, a);
                Range::from_to((a.high.leading_zeros() - spare) as u128, (a.low.leading_zeros() - spare) as u128, width)
            }
            Op::Reversed | Op::Float(_) | Op::AnyNan => all,
        }
    }

    /// A number that's worth a try: one that something was compared with or one beside it, an end of the range, or just any.
    pub fn likely(&self, seed: u64, kind: Likely, width: u8, range: Range) -> u128 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let any = |all: &[u128], at: u64| all[at as usize % all.len()];
        let value = match kind {
            Likely::Count => any(&[0, 1, 2, 3, 4, 7, 17], next()),
            Likely::Letter if !next().is_multiple_of(4) => any(b"a0 ,-Z9.:/\n=".map(u128::from).as_slice(), next()),
            Likely::Decimal if !next().is_multiple_of(4) => {
                let plain = [0.0, -0.0, 1.0, -1.0, 0.5, 2.5, 100.0, 1e9, -1e9, 1e300, f64::NAN, f64::INFINITY, f64::NEG_INFINITY][next() as usize % 13];
                if width == 32 { (plain as f32).to_bits() as u128 } else { plain.to_bits() as u128 }
            }
            // any other: these are only numbers to try
            _ => match next() % 5 {
                0 | 1 if !self.compared.is_empty() => {
                    let one = any(&self.compared, next());
                    [one, one.wrapping_add(1), one.wrapping_sub(1)][next() as usize % 3] & mask(width)
                }
                2 => any(&[range.low, range.high, 0, 1, mask(width - 1), mask(width - 1) + 1, mask(width)], next()),
                // As often a small one as a big one
                _ => (next() as u128 | (next() as u128) << 64) & mask((next() % width as u64) as u8 + 1),
            },
        };
        if (range.low..=range.high).contains(&value) { value } else { range.low + value % (range.high - range.low).saturating_add(1).max(1) }
    }

    /// The same number, as far as only these bits count. So a field gets rid of the bits beside it that were never set. It looks at up to `left` terms.
    fn needed(&mut self, one: Term, bits: u128, left: &mut u32) -> Term {
        let (width, node) = (self.width(one), *self.node(one));
        let bits = bits & mask(width);
        if self.is_set(one) || *left == 0 {
            return one;
        }
        if bits == 0 {
            return self.number(0, width);
        }
        work::spend(1);
        *left -= 1;
        let mut args = node.args;
        let by = if node.op.count() == 2 { self.value(args[1]) } else { None };
        match (node.op, by) {
            (Op::And, Some(most)) => args[0] = self.needed(args[0], bits & most, left),
            (Op::Or | Op::Xor, _) => (args[0], args[1]) = (self.needed(args[0], bits, left), self.needed(args[1], bits, left)),
            (Op::If, _) => (args[1], args[2]) = (self.needed(args[1], bits, left), self.needed(args[2], bits, left)),
            (Op::ShrU, Some(by)) if by < width as u128 => args[0] = self.needed(args[0], bits << by, left),
            (Op::Shl, Some(by)) if by < width as u128 => args[0] = self.needed(args[0], bits >> by, left),
            (Op::WiderU, _) => args[0] = self.needed(args[0], bits, left),
            (Op::Cut(at), _) => args[0] = self.needed(args[0], bits << at, left),
            (Op::Join, _) => (args[0], args[1]) = (self.needed(args[0], bits >> self.width(args[1]), left), self.needed(args[1], bits, left)),
            _ => return one,
        }
        if args == node.args { one } else { self.make(node.op, width, &args[..node.op.count()]) }
    }

    /// `op` on terms of the same width, or whatever it takes.
    pub fn make(&mut self, op: Op, width: u8, args: &[Term]) -> Term {
        work::spend(1);
        if args.iter().all(|one| self.is_set(*one)) {
            return self.made(op, width, args);
        }
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        if op == Op::And && self.value(all[0]).is_some() {
            all.swap(0, 1); // a number stands on the right
        }
        let [first, second, _] = all;
        // Which bits of the first one count? If it's all of them, nothing can fall away that hasn't already
        let whole = mask(self.width(first));
        let by = if args.len() == 2 { self.value(second) } else { None };
        let bits = match (op, by) {
            (Op::And, Some(most)) => most,
            (Op::Shl, Some(by)) if by < width as u128 => whole >> by,
            (Op::ShrU | Op::ShrS, Some(by)) if by < width as u128 => whole << by & whole,
            (Op::Cut(at), _) => mask(width) << at,
            _ => whole,
        };
        if bits != whole {
            all[0] = self.needed(first, bits, &mut 200);
        }
        let result = self.made(op, width, &all[..args.len()]);
        // A part that's set can come out of one that isn't as a whole. But `x ^ x` is only 0 if both are the same, and nobody knows that then
        let is_part = match op {
            Op::And | Op::Or | Op::Shl | Op::ShrU | Op::ShrS => by.is_some(),
            Op::Cut(_) | Op::Join | Op::WiderU | Op::WiderS => true,
            Op::If => self.is_set(first),
            // any other: then it's only set if all of it is
            _ => false,
        };
        if is_part || !self.is_set(result) { result } else { self.add(op, width, all) }
    }

    fn made(&mut self, op: Op, width: u8, args: &[Term]) -> Term {
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        if matches!(op, Op::Float(one) if one.takes_decimals()) {
            all = all.map(|one| if self.node(one).op == Op::AnyNan { self.node(one).args[0] } else { one });
        }
        let ([mut a, mut b, c], args) = (all, &all[..args.len()]);
        if args.iter().all(|&one| self.value(one).is_some()) {
            let values = [0, 1, 2].map(|at| args.get(at).map_or(0, |&one| self.value(one).unwrap()));
            let from = self.width(a);
            return self.number(calculate(op, width, from, self.width(b), values), width);
        }
        if matches!(op, Op::Add | Op::Mul | Op::And | Op::Or | Op::Xor | Op::Eq) && (self.value(a).is_some(), a) > (self.value(b).is_some(), b) {
            (a, b) = (b, a); // a number stands on the right
        }
        let (left, right) = (*self.node(a), self.value(b));
        let zero = |all: &mut Self| all.number(0, width);
        match (op, left.op, right) {
            (Op::Not, Op::Not, _) => return left.args[0],
            (Op::Add | Op::Sub | Op::Or | Op::Xor | Op::Shl | Op::ShrU | Op::ShrS, _, Some(0)) => return a,
            (Op::Mul | Op::And, _, Some(0)) => return b,
            (Op::Mul | Op::DivU | Op::DivS, _, Some(1)) if width > 1 => return a,
            (Op::And, _, Some(most)) if most == mask(width) => return a,
            (Op::And, _, Some(low)) if low < 1 << self.zeros(a, 8).min(127) => return zero(self),
            (Op::Or, _, Some(most)) if most == mask(width) => return b,
            (Op::Xor, _, Some(most)) if most == mask(width) => return self.make(Op::Not, width, &[a]),
            (Op::Sub, _, Some(less)) => {
                let more = self.number(less.wrapping_neg(), width);
                return self.make(Op::Add, width, &[a, more]);
            }
            (Op::Add, Op::Add, Some(more)) => {
                if let Some(first) = self.value(left.args[1]) {
                    let sum = self.number(first.wrapping_add(more), width);
                    return self.make(Op::Add, width, &[left.args[0], sum]);
                }
            }
            // x + a == b is x == b - a, because sums wrap
            (Op::Eq, Op::Add, Some(sum)) => {
                if let Some(first) = self.value(left.args[1]) {
                    let rest = self.number(sum.wrapping_sub(first), left.width);
                    return self.make(Op::Eq, 1, &[left.args[0], rest]);
                }
            }
            (Op::Eq, Op::WiderU, Some(value)) => {
                let from = self.width(left.args[0]);
                if value > mask(from) {
                    return self.no();
                }
                let less = self.number(value, from);
                return self.make(Op::Eq, 1, &[left.args[0], less]);
            }
            // x + 5 is only below x if it wraps
            (Op::LessU, Op::Add, _) if left.args[0] == b && let Some(more) = self.value(left.args[1]).filter(|more| *more <= mask(left.width) / 2) => {
                let most = self.number(mask(left.width) - more, left.width);
                return self.make(Op::LessU, 1, &[most, b]);
            }
            (Op::Eq, _, Some(value)) if left.width == 1 => return if value == 1 { a } else { self.make(Op::Not, 1, &[a]) },
            (Op::Eq, Op::If, Some(value)) => {
                if let (Some(yes), Some(no)) = (self.value(left.args[1]), self.value(left.args[2])) {
                    return match (yes == value, no == value) {
                        (true, true) => self.yes(),
                        (false, false) => self.no(),
                        (true, false) => left.args[0],
                        (false, true) => self.make(Op::Not, 1, &[left.args[0]]),
                    };
                }
            }
            (Op::Mul, _, Some(value)) if value.is_power_of_two() => {
                let by = self.number(value.trailing_zeros() as u128, width);
                return self.make(Op::Shl, width, &[a, by]);
            }
            (Op::DivU, _, Some(value)) if value.is_power_of_two() => {
                let by = self.number(value.trailing_zeros() as u128, width);
                return self.make(Op::ShrU, width, &[a, by]);
            }
            (Op::RemU, _, Some(value)) if value.is_power_of_two() => {
                let low = self.number(value - 1, width);
                return self.make(Op::And, width, &[a, low]);
            }
            (Op::AnyNan, Op::Const(value), _) if !is_nan(value, width) => return a,
            // Nothing more, or once: only a `NaN` could come out as another one, and `float` knows that
            (Op::Float(one), _, Some(value)) if same_with(one, width) == Some(value) => return a,
            // The other sign, or none
            (Op::Xor | Op::And, Op::AnyNan, Some(sign)) if sign == if op == Op::Xor { mask(width - 1) + 1 } else { mask(width - 1) } => {
                let [one, any] = [0, 1].map(|at| self.make(op, width, &[left.args[at], b]));
                return self.make(Op::AnyNan, width, &[one, any]);
            }
            (Op::DivU, Op::Shl, _) | (Op::ShrU, Op::Shl, _) if left.args[1] == b && op == Op::ShrU => {
                // up and down again: nothing is lost if it was small enough
                let by = right.unwrap_or(width as u128);
                if by < width as u128 && self.everywhere(left.args[0]).high <= mask(width) >> by {
                    return left.args[0];
                }
            }
            _ => {}
        }
        if matches!(op, Op::Eq | Op::LessU | Op::LessS)
            && let Some((a, b, op)) = self.compared(op, a, b)
        {
            return self.make(op, 1, &[a, b]);
        }
        match op {
            Op::Sub | Op::Xor if a == b => return zero(self),
            Op::And | Op::Or if a == b => return a,
            Op::Eq if a == b => return self.yes(),
            Op::LessU | Op::LessS if a == b => return self.no(),
            Op::Sub if left.op == Op::Add && left.args[0] == b => return left.args[1],
            Op::Sub if left.op == Op::Add && left.args[1] == b => return left.args[0],
            // a number goes to the end
            Op::Sub if left.op == Op::Add && self.value(left.args[1]).is_some() => {
                let first = self.make(Op::Sub, width, &[left.args[0], b]);
                return self.make(Op::Add, width, &[first, left.args[1]]);
            }
            Op::Sub if self.node(b).op == Op::Sub && self.node(b).args[0] == a => return self.node(b).args[1],
            Op::Sub => {
                // (x + a) - (y + b) with the same x
                let other = *self.node(b);
                if other.op == Op::Add && self.value(other.args[1]).is_some() {
                    let first = self.make(Op::Sub, width, &[a, other.args[0]]);
                    return self.make(Op::Sub, width, &[first, other.args[1]]);
                }
            }
            Op::Add if self.node(a).op == Op::Sub && self.node(a).args[1] == b => return self.node(a).args[0],
            Op::Add if self.node(b).op == Op::Sub && self.node(b).args[1] == a => return self.node(b).args[0],
            Op::And | Op::Or if width == 1 => {
                if self.make(Op::Not, 1, &[a]) == b {
                    return self.boolean(op == Op::Or);
                }
            }
            Op::If => {
                let (yes, no) = (self.value(b), self.value(c));
                match (self.value(a), yes, no) {
                    (Some(1), ..) => return b,
                    (Some(_), ..) => return c,
                    _ if b == c => return b,
                    (_, Some(1), Some(0)) if width == 1 => return a,
                    (_, Some(0), Some(1)) if width == 1 => return self.make(Op::Not, 1, &[a]),
                    _ => {}
                }
                if left.op == Op::Not {
                    return self.make(Op::If, width, &[left.args[0], c, b]);
                }
                let of = |one: Term| Some(*self.node(one)).filter(|one| one.op == Op::AnyNan).map(|one| (one.args[0], one.args[1]));
                if let (yes, no) = (of(b), of(c)) && (yes.is_some() || no.is_some()) {
                    let ((yes, any_yes), (no, any_no)) = (yes.unwrap_or((b, b)), no.unwrap_or((c, c)));
                    let (one, any) = (self.make(Op::If, width, &[a, yes, no]), self.make(Op::If, width, &[a, any_yes, any_no]));
                    return self.make(Op::AnyNan, width, &[one, any]);
                }
            }
            Op::WiderU | Op::WiderS if left.width == width => return a,
            Op::WiderU | Op::WiderS if left.op == Op::WiderU => return self.make(Op::WiderU, width, &[left.args[0]]),
            Op::WiderS if left.op == Op::WiderS => return self.make(Op::WiderS, width, &[left.args[0]]),
            Op::WiderS if self.everywhere(a).low_s >= 0 => return self.make(Op::WiderU, width, &[a]),
            Op::Cut(0) if left.width == width => return a,
            Op::Cut(from) => match left.op {
                Op::Cut(first) => return self.make(Op::Cut(from + first), width, &[left.args[0]]),
                Op::WiderU | Op::WiderS => {
                    let inner = left.args[0];
                    let inner_width = self.width(inner);
                    if from + width <= inner_width {
                        return self.make(Op::Cut(from), width, &[inner]);
                    }
                    if from == 0 {
                        return self.make(left.op, width, &[inner]);
                    }
                    if left.op == Op::WiderU && from >= inner_width {
                        return zero(self);
                    }
                }
                Op::Join => {
                    let lower = self.width(left.args[1]);
                    if from + width <= lower {
                        return self.make(Op::Cut(from), width, &[left.args[1]]);
                    }
                    if from >= lower {
                        return self.make(Op::Cut(from - lower), width, &[left.args[0]]);
                    }
                }
                Op::If if self.value(left.args[1]).is_some() && self.value(left.args[2]).is_some() => {
                    let (yes, no) = (self.make(op, width, &[left.args[1]]), self.make(op, width, &[left.args[2]]));
                    return self.make(Op::If, width, &[left.args[0], yes, no]);
                }
                // The lower end of a sum only comes from the lower ends
                Op::Add | Op::Sub | Op::Mul | Op::And | Op::Or | Op::Xor if from == 0 && self.is_wider(left.args[0], width) && self.is_wider(left.args[1], width) => {
                    let (a, b) = (self.make(op, width, &[left.args[0]]), self.make(op, width, &[left.args[1]]));
                    return self.make(left.op, width, &[a, b]);
                }
                // any other: stays as it is
                _ => {}
            },
            Op::Join if self.value(a) == Some(0) => return self.make(Op::WiderU, width, &[b]),
            Op::Join => {
                // two neighbours that were cut from the same number
                let right = *self.node(b);
                if let (Op::Cut(upper), Op::Cut(lower)) = (left.op, right.op)
                    && left.args[0] == right.args[0]
                    && lower + right.width == upper
                {
                    return self.make(Op::Cut(lower), width, &[left.args[0]]);
                }
            }
            // any other: stays as it is
            _ => {}
        }
        let mut args = all;
        (args[0], args[1]) = (a, b);
        let one = self.add(op, width, args);
        let range = self.everywhere(one);
        if range.low == range.high && !matches!(op, Op::Var(_)) && self.is_set(one) {
            return self.number(range.low, width);
        }
        one
    }

    /// A simpler way to compare the same two: without what both are multiplied with, and as they were before they got wider.
    fn compared(&mut self, op: Op, a: Term, b: Term) -> Option<(Term, Term, Op)> {
        let (left, right) = (*self.node(a), *self.node(b));
        let by = self.scale(a).max(self.scale(b));
        if by > 1
            && op != Op::LessS
            && let (Some(a), Some(b)) = (self.divided(a, by), self.divided(b, by))
        {
            return Some((a, b, op));
        }
        let inner = |one: &Node| if matches!(one.op, Op::WiderU | Op::WiderS) { Some((one.op, self.width(one.args[0]))) } else { None };
        let (kind, width) = inner(&left).or(inner(&right))?;
        let back = |all: &mut Self, one: Node| match one.op {
            Op::Const(value) => {
                let less = value & mask(width);
                let same = if kind == Op::WiderU { less } else { signed(less, width) as u128 & mask(one.width) };
                (same == value).then(|| all.number(less, width))
            }
            op if op == kind && all.width(one.args[0]) == width => Some(one.args[0]),
            // any other: stays as it is
            _ => None,
        };
        let (a, b) = (back(self, left)?, back(self, right)?);
        // What got wider without its sign is never below zero. What got wider with it keeps its order, if both signs count or neither
        Some((a, b, if op == Op::LessS && kind == Op::WiderU { Op::LessU } else { op }))
    }

    /// How many zeros it ends in at least, in bits. That stays true if something wraps.
    fn zeros(&self, one: Term, depth: u32) -> u32 {
        let node = self.node(one);
        let of = |at: usize| if depth == 0 { 0 } else { self.zeros(node.args[at], depth - 1) };
        match node.op {
            Op::Const(value) => value.trailing_zeros().min(node.width as u32),
            Op::Shl => self.value(node.args[1]).map_or(0, |by| of(0) + by.min(node.width as u128) as u32),
            Op::Mul => of(0) + of(1),
            Op::Add | Op::Sub | Op::Or | Op::Xor => of(0).min(of(1)),
            Op::And => of(0).max(of(1)),
            Op::If => of(1).min(of(2)),
            // any other: nothing is known about its zeros
            _ => 0,
        }
    }

    /// What it's multiplied with, before a number gets added.
    pub fn factor(&self, one: Term) -> (Term, u128) {
        let node = self.node(one);
        match node.op {
            Op::Mul | Op::Shl | Op::Add => match (node.op, self.value(node.args[1])) {
                (Op::Mul, Some(by)) => (node.args[0], by),
                (Op::Shl, Some(by)) if by < node.width as u128 => (node.args[0], 1 << by),
                (Op::Add, Some(_)) => self.factor(node.args[0]),
                _ => (one, 1),
            },
            // any other: times one is always right
            _ => (one, 1),
        }
    }

    /// The number that all of its parts are multiplied with.
    pub fn common_factor(&self, one: Term) -> u128 {
        let node = self.node(one);
        match node.op {
            Op::Add if self.value(node.args[1]).is_none() => {
                let (mut a, mut b) = (self.common_factor(node.args[0]), self.common_factor(node.args[1]));
                while b > 0 {
                    (a, b) = (b, a % b);
                }
                a
            }
            // any other: `factor` is right for each kind
            _ => self.factor(one).1,
        }
    }

    /// The same, but only if nothing of it can get lost.
    pub fn scale(&self, one: Term) -> u128 {
        let (inner, by) = self.factor(one);
        if self.everywhere(inner).high.checked_mul(by).is_some_and(|most| most <= mask(self.width(one))) { by } else { 1 }
    }

    /// How much bigger the sum of these is than the sum of the others, if that's always the same number.
    pub fn difference(&self, some: &[Term], others: &[Term]) -> Option<u128> {
        let width = self.width(some[0]);
        let mut parts: Vec<(Term, u128)> = vec![];
        let mut sum = 0u128;
        let mut todo: Vec<(Term, u128)> = some.iter().map(|one| (*one, 1)).chain(others.iter().map(|one| (*one, u128::MAX))).collect();
        for _ in 0..60 {
            let Some((term, times)) = todo.pop() else {
                return parts.iter().all(|one| one.1 & mask(width) == 0).then_some(sum & mask(width));
            };
            let node = *self.node(term);
            match node.op {
                Op::Const(value) => sum = sum.wrapping_add(value.wrapping_mul(times)),
                Op::Add => todo.extend([(node.args[0], times), (node.args[1], times)]),
                Op::Sub => todo.extend([(node.args[0], times), (node.args[1], times.wrapping_neg())]),
                Op::Mul if let Some(by) = self.value(node.args[1]) => todo.push((node.args[0], times.wrapping_mul(by))),
                // any other: a part of its own, whatever it is
                _ => match parts.iter_mut().find(|one| one.0 == term) {
                    Some(part) => part.1 = part.1.wrapping_add(times),
                    None => parts.push((term, times)),
                },
            }
        }
        None
    }

    /// The same, `by` times smaller. None if that isn't a whole number for sure, or if something has wrapped.
    pub fn divided(&mut self, one: Term, by: u128) -> Option<Term> {
        let node = *self.node(one);
        match node.op {
            _ if by == 1 => Some(one),
            Op::Const(value) => (value % by == 0).then(|| self.number(value / by, node.width)),
            Op::Mul | Op::Shl => {
                let scale = self.scale(one);
                if scale == 1 || scale % by != 0 {
                    return None;
                }
                let rest = self.number(scale / by, node.width);
                Some(self.make(Op::Mul, node.width, &[node.args[0], rest]))
            }
            Op::Add => {
                let more = self.value(node.args[1])?;
                let fits = self.everywhere(node.args[0]).high.checked_add(more).is_some_and(|most| most <= mask(node.width));
                if !fits || more % by != 0 {
                    return None;
                }
                let first = self.divided(node.args[0], by)?;
                Some(self.plus_number(first, more / by))
            }
            // any other: then it isn't divided
            _ => None,
        }
    }

    fn is_wider(&self, one: Term, than: u8) -> bool {
        match self.node(one).op {
            Op::Const(_) => true,
            Op::WiderU | Op::WiderS => self.width(self.node(one).args[0]) <= than,
            // any other: less is known then
            _ => false,
        }
    }

    pub fn not(&mut self, one: Term) -> Term {
        self.make(Op::Not, 1, &[one])
    }

    pub fn and(&mut self, one: Term, other: Term) -> Term {
        self.make(Op::And, 1, &[one, other])
    }

    pub fn or(&mut self, one: Term, other: Term) -> Term {
        self.make(Op::Or, 1, &[one, other])
    }

    pub fn equal(&mut self, one: Term, other: Term) -> Term {
        self.make(Op::Eq, 1, &[one, other])
    }

    pub fn is(&mut self, one: Term, value: u128) -> Term {
        let value = self.number(value, self.width(one));
        self.equal(one, value)
    }

    pub fn less(&mut self, one: Term, other: Term, with_sign: bool) -> Term {
        self.make(if with_sign { Op::LessS } else { Op::LessU }, 1, &[one, other])
    }

    pub fn at_most(&mut self, one: Term, other: Term, with_sign: bool) -> Term {
        let more = self.less(other, one, with_sign);
        self.not(more)
    }

    pub fn plus(&mut self, one: Term, more: Term) -> Term {
        self.make(Op::Add, self.width(one), &[one, more])
    }

    pub fn plus_number(&mut self, one: Term, more: u128) -> Term {
        let more = self.number(more, self.width(one));
        self.plus(one, more)
    }

    /// To another width: cut off, or filled up.
    pub fn resize(&mut self, one: Term, width: u8, with_sign: bool) -> Term {
        match self.width(one) {
            from if from == width => one,
            from if from > width => self.make(Op::Cut(0), width, &[one]),
            _ => self.make(if with_sign { Op::WiderS } else { Op::WiderU }, width, &[one]),
        }
    }

    /// What it is for each value of its only variable, which has at most 8 bits.
    pub fn table(&mut self, one: Term) -> &[u128; 256] {
        if !self.tables.contains_key(&one) {
            work::spend(12);
            let node = *self.node(one);
            let mut table = Box::new([0; 256]);
            match node.op {
                Op::Const(value) => table.fill(value),
                Op::Var(_) => (0..256).for_each(|at| table[at] = at as u128 & mask(node.width)),
                // any other: `calculate` has every kind by name
                _ => {
                    let args = &node.args[..node.op.count()];
                    args.iter().for_each(|&arg| _ = self.table(arg));
                    let of: Vec<&[u128; 256]> = args.iter().map(|arg| &*self.tables[arg]).collect();
                    let (from, second) = (self.width(node.args[0]), self.width(node.args[1]));
                    for (at, value) in table.iter_mut().enumerate() {
                        *value = calculate(node.op, node.width, from, second, [0, 1, 2].map(|arg| of.get(arg).map_or(0, |one| one[at])));
                    }
                }
            }
            self.tables.insert(one, table);
        }
        &self.tables[&one]
    }

    /// The value of a term if the variables have these values.
    pub fn evaluate(&self, one: Term, vars: &impl Fn(u32) -> u128, known: &mut FxHashMap<Term, u128>) -> u128 {
        if let Some(&value) = known.get(&one) {
            return value;
        }
        work::spend(1);
        let node = *self.node(one);
        let value = match node.op {
            Op::Const(value) => return value,
            Op::Var(var) => vars(var) & mask(node.width),
            // any other: `calculate` has every kind by name
            _ => {
                let mut values = [0; 3];
                for at in 0..node.op.count() {
                    values[at] = self.evaluate(node.args[at], vars, known);
                }
                calculate(node.op, node.width, self.width(node.args[0]), self.width(node.args[1]), values)
            }
        };
        known.insert(one, value);
        value
    }

    /// All variables below these terms.
    pub fn vars_of(&self, all: &[Term]) -> Vec<u32> {
        let mut seen = rustc_hash::FxHashSet::default();
        let mut todo = all.to_vec();
        let mut found = vec![];
        while let Some(one) = todo.pop() {
            if self.only(one) == Only::Nothing || !seen.insert(one) {
                continue;
            }
            let node = self.node(one);
            if let Op::Var(var) = node.op {
                found.push(var);
            }
            todo.extend_from_slice(&node.args[..node.op.count()]);
        }
        work::spend(1 + 4 * seen.len());
        found.sort();
        found
    }
}

impl Op {
    pub fn count(self) -> usize {
        match self {
            Op::Const(_) | Op::Var(_) => 0,
            Op::Not | Op::WiderU | Op::WiderS | Op::Cut(_) | Op::Ones | Op::Leading | Op::Reversed => 1,
            Op::If => 3,
            Op::Float(one) => match one {
                FloatOp::Add | FloatOp::Sub | FloatOp::Mul | FloatOp::Div | FloatOp::Rem | FloatOp::Eq | FloatOp::Less | FloatOp::LessOrEq => 2,
                FloatOp::Sqrt | FloatOp::Floor | FloatOp::Ceil | FloatOp::Trunc | FloatOp::Round | FloatOp::RoundEven | FloatOp::FromU | FloatOp::FromS | FloatOp::ToU | FloatOp::ToS | FloatOp::ToFloat => 1,
            },
            Op::Add | Op::Sub | Op::Mul | Op::DivU | Op::DivS | Op::RemU | Op::RemS | Op::And | Op::Or | Op::Xor | Op::Shl | Op::ShrU | Op::ShrS | Op::Eq | Op::LessU | Op::LessS | Op::Join | Op::AnyNan => 2,
        }
    }
}

/// What the processor would give. `from` and `second` are the widths of the inputs.
#[inline(always)]
pub fn calculate(op: Op, width: u8, from: u8, second: u8, [a, b, c]: [u128; 3]) -> u128 {
    let (a_s, b_s) = (signed(a, from), signed(b, second.max(1)));
    let value = match op {
        Op::Const(value) => value,
        Op::Var(_) => unreachable!(),
        Op::Not => !a,
        Op::Add => a.wrapping_add(b),
        Op::Sub => a.wrapping_sub(b),
        Op::Mul => a.wrapping_mul(b),
        // Dividing by zero crashes before it gets here. The solver says the same as this
        Op::DivU => a.checked_div(b).unwrap_or(u128::MAX),
        Op::RemU => a.checked_rem(b).unwrap_or(a),
        Op::DivS if b == 0 => if a_s < 0 { 1 } else { u128::MAX },
        Op::DivS => a_s.wrapping_div(b_s) as u128,
        Op::RemS if b == 0 => a,
        Op::RemS => a_s.wrapping_rem(b_s) as u128,
        Op::And => a & b,
        Op::Or => a | b,
        Op::Xor => a ^ b,
        Op::Shl => if b >= width as u128 { 0 } else { a << b },
        Op::ShrU => if b >= width as u128 { 0 } else { a >> b },
        Op::ShrS => (a_s >> b.min(127)) as u128,
        Op::Eq => (a == b) as u128,
        Op::LessU => (a < b) as u128,
        Op::LessS => (a_s < b_s) as u128,
        Op::If => if a & 1 == 1 { b } else { c },
        Op::WiderU => a,
        Op::WiderS => a_s as u128,
        Op::Cut(at) => a >> at,
        Op::Join => a << second | b,
        Op::Ones => a.count_ones() as u128,
        Op::Leading => (a.leading_zeros() - (128 - from as u32)) as u128,
        Op::Reversed => a.reverse_bits() >> (128 - from as u32),
        Op::Float(one) => in_floats(one, width, from, a, b),
        Op::AnyNan => if is_nan(a, from) { b } else { a },
    };
    value & mask(width)
}

fn in_floats(op: FloatOp, width: u8, from: u8, a: u128, b: u128) -> u128 {
    macro_rules! with { ($float:ty, $bits:ty) => {{
        let (x, y) = (<$float>::from_bits(a as $bits), <$float>::from_bits(b as $bits));
        let whole = match op {
            FloatOp::Add => x + y,
            FloatOp::Sub => x - y,
            FloatOp::Mul => x * y,
            FloatOp::Div => x / y,
            FloatOp::Rem => x % y,
            FloatOp::Eq => return (x == y) as u128,
            FloatOp::Less => return (x < y) as u128,
            FloatOp::LessOrEq => return (x <= y) as u128,
            FloatOp::Sqrt => x.sqrt(),
            FloatOp::Floor => x.floor(),
            FloatOp::Ceil => x.ceil(),
            FloatOp::Trunc => x.trunc(),
            FloatOp::Round => x.round(),
            FloatOp::RoundEven => x.round_ties_even(),
            FloatOp::ToU => return if x.is_nan() || x <= 0.0 { 0 } else { (x as u128).min(mask(width)) },
            FloatOp::ToS => {
                let all = Range::all(width);
                return (x as i128).clamp(all.low_s, all.high_s) as u128;
            }
            FloatOp::ToFloat if width == 32 => return (x as f32).to_bits() as u128,
            FloatOp::ToFloat => return (x as f64).to_bits() as u128,
            FloatOp::FromU | FloatOp::FromS => unreachable!(),
        };
        whole.to_bits() as u128
    }}; }
    match op {
        FloatOp::FromU if width == 32 => (a as f32).to_bits() as u128,
        FloatOp::FromU => (a as f64).to_bits() as u128,
        FloatOp::FromS if width == 32 => (signed(a, from) as f32).to_bits() as u128,
        FloatOp::FromS => (signed(a, from) as f64).to_bits() as u128,
        _ if from == 32 => with!(f32, u32),
        _ if from != 64 => unreachable!("a decimal with {from} bits"),
        FloatOp::Add | FloatOp::Sub | FloatOp::Mul | FloatOp::Div | FloatOp::Rem | FloatOp::Eq | FloatOp::Less | FloatOp::LessOrEq | FloatOp::Sqrt | FloatOp::Floor | FloatOp::Ceil | FloatOp::Trunc | FloatOp::Round | FloatOp::RoundEven | FloatOp::ToU | FloatOp::ToS | FloatOp::ToFloat => with!(f64, u64),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn shown(terms: &Terms, one: Term) -> String {
        inside(terms, one, 6)
    }

    /// The same part can be in there a million times, so it isn't shown to the end.
    fn inside(terms: &Terms, one: Term, depth: usize) -> String {
        let node = terms.node(one);
        match node.op {
            Op::Const(value) => value.to_string(),
            _ if depth == 0 => "..".into(),
            // any other: only for whoever reads it
            op => format!("({op:?}{})", (0..op.count()).map(|at| format!(" {}", inside(terms, node.args[at], depth - 1))).collect::<String>()),
        }
    }

    /// Whatever gets made simpler or narrowed down has to be right for all inputs: random terms, against plain calculating.
    #[test]
    fn a_range_has_room_for_every_width() {
        for width in 1..=128 {
            let all = Range::all(width);
            assert_eq!((all.high, all.low_s, all.high_s), (mask(width), signed(1 << (width - 1), width), (mask(width) >> 1) as i128));
        }
    }

    #[test]
    fn simpler_terms_mean_the_same() {
        let mut seed = 88172645463325252u64;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        let two = [Op::Add, Op::Sub, Op::Mul, Op::DivU, Op::DivS, Op::RemU, Op::RemS, Op::And, Op::Or, Op::Xor, Op::Shl, Op::ShrU, Op::ShrS];
        for _ in 0..3000 {
            let mut terms = Terms::new();
            // each with what it should be, calculated without the terms
            let mut all: Vec<(Term, [u128; 2])> = vec![];
            let inputs = [random(256) as u128, random(256) as u128];
            for one in inputs {
                let var = terms.var(8, Range::all(8));
                all.push((var, [one, 0]));
            }
            for _ in 0..12 {
                let one = all[random(all.len())];
                let width = terms.width(one.0);
                let other = all.iter().copied().filter(|other| terms.width(other.0) == width).nth(random(3)).unwrap_or(one);
                let number = [0, 1, 2, 7, 8, 12, 255, 128, 31][random(9)] & mask(width);
                let other = if random(2) == 0 { (terms.number(number, width), [number, 0]) } else { other };
                let (op, out, args) = match random(9) {
                    0 => (Op::Eq, 1, vec![one, other]),
                    1 => (Op::LessU, 1, vec![one, other]),
                    2 => (Op::LessS, 1, vec![one, other]),
                    3 if width < 64 => ([Op::WiderU, Op::WiderS][random(2)], width * 2, vec![one]),
                    4 if width > 1 => {
                        let from = random(width as usize / 2 + 1) as u8;
                        (Op::Cut(from), width / 2, vec![one])
                    }
                    5 if width < 64 => (Op::Join, width * 2, vec![one, other]),
                    6 => (Op::Not, width, vec![one]),
                    7 => {
                        let bit = all.iter().copied().find(|bit| terms.width(bit.0) == 1).unwrap_or((Term(1), [1, 0]));
                        (Op::If, width, vec![bit, one, other])
                    }
                    _ => (two[random(two.len())], width, vec![one, other]),
                };
                let values = [0, 1, 2].map(|at| args.get(at).map_or(0, |one| one.1[0]));
                let should = calculate(op, out, terms.width(args[0].0), args.get(1).map_or(1, |one| terms.width(one.0)), values);
                let args: Vec<Term> = args.iter().map(|one| one.0).collect();
                let made = terms.make(op, out, &args);
                let is = terms.evaluate(made, &|var| inputs[var as usize], &mut FxHashMap::default());
                assert_eq!(is, should, "{op:?} on {values:?} with {out} bits");
                let range = terms.everywhere(made);
                assert!(range.low <= is && is <= range.high && range.low_s <= signed(is, out) && signed(is, out) <= range.high_s, "{op:?} {range:?} {is}");
                if terms.only(made) == Only::One(0) {
                    assert_eq!(terms.table(made)[inputs[0] as usize], is);
                }
                all.push((made, [is, 0]));
            }
        }
    }

    /// Somebody knows the values of all variables and only tells what's true for them. So whatever gets told, nobody may say that it can't be, or decide
    /// the opposite of what's true. That works for every width and every operation, with no need to try all values.
    #[test]
    fn whoever_knows_the_values_is_never_contradicted() {
        let times: usize = std::env::var("HOLDS_TIMES_MORE").ok().and_then(|one| one.parse().ok()).unwrap_or(1);
        let counts: Vec<[usize; 4]> = std::thread::scope(|scope| {
            let all: Vec<_> = (0..4).map(|seed| scope.spawn(move || (0..60 * times).fold([0; 4], |all, round| {
                let more = is_never_contradicted((round * 4 + seed) as u64);
                std::array::from_fn(|at| all[at] + more[at])
            }))).collect();
            all.into_iter().map(|one| one.join().unwrap()).collect()
        });
        let all: [usize; 4] = std::array::from_fn(|at| counts.iter().map(|one| one[at]).sum());
        assert!(all.iter().all(|one| *one > 100), "{all:?}");
    }

    /// How often `Facts` has decided something, and how often the solver has said yes, no, and nothing.
    fn is_never_contradicted(round: u64) -> [usize; 4] {
        use super::super::facts::Facts;
        use super::super::z3::{Said, Solver};
        use FloatOp::*;
        let mut seed = (round + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed >> 11
        };
        let mut below = move |most: usize| next() as usize % most;
        let mut terms = Terms::new();
        let with_floats = below(3) == 0;
        let number = |below: &mut dyn FnMut(usize) -> usize, width: u8| -> u128 {
            let edge = [0, 1, 2, 3, 7, 10, 60, 100, 255, mask(width), mask(width) - 1, mask(width) >> 1, (mask(width) >> 1) + 1][below(13)];
            let floats: [f64; 12] = [0.0, -0.0, 1.0, -1.5, 0.1, 3e9, 1e300, -1e-310, f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
            let any = (below(1 << 40) as u128) << 80 | (below(1 << 40) as u128) << 40 | below(1 << 40) as u128;
            match below(4) {
                0 if with_floats && width == 64 => floats[below(12)].to_bits() as u128,
                0 if with_floats && width == 32 => (floats[below(12)] as f32).to_bits() as u128,
                0 | 1 => edge & mask(width),
                2 => any & mask(width),
                _ => any & mask(below(width as usize) as u8 + 1),
            }
        };
        let widths: &[u8] = if with_floats { &[32, 64] } else { [&[8u8, 16][..], &[32, 64], &[64, 128], &[1, 8, 24, 32]][below(4)] };
        let mut values: Vec<u128> = vec![];
        let mut pool: Vec<(Term, u128)> = vec![];
        for _ in 0..3 {
            let width = widths[below(widths.len())];
            let value = number(&mut below, width);
            let range = match below(4) {
                0 => {
                    let other = number(&mut below, width);
                    Range::from_to(value.min(other), value.max(other), width)
                }
                1 => {
                    let (value, other) = (signed(value, width), signed(number(&mut below, width), width));
                    Range::from_to_s(value.min(other), value.max(other), width)
                }
                _ => Range::all(width),
            };
            pool.push((terms.var(width, range), value));
            values.push(value);
        }
        let whole = [Op::Add, Op::Sub, Op::Mul, Op::DivU, Op::DivS, Op::RemU, Op::RemS, Op::And, Op::Or, Op::Xor, Op::Shl, Op::ShrU, Op::ShrS, Op::Add, Op::Sub];
        let step = |terms: &mut Terms, values: &mut Vec<u128>, pool: &mut Vec<(Term, u128)>, below: &mut dyn FnMut(usize) -> usize, is_question: bool| -> (Term, u128) {
            let one = pool[below(pool.len())];
            let width = terms.width(one.0);
            let same: Vec<(Term, u128)> = pool.iter().copied().filter(|one| terms.width(one.0) == width).collect();
            let mut other = same[below(same.len())];
            if below(3) == 0 {
                // Something near to it makes the best questions
                let value = if below(3) == 0 { number(below, width) } else { (one.1.wrapping_add(below(3) as u128)).wrapping_sub(1) & mask(width) };
                other = (terms.number(value, width), value);
            }
            let bit = pool.iter().copied().rfind(|one| terms.width(one.0) == 1).unwrap_or((Term(1), 1));
            let is_float = with_floats && matches!(width, 32 | 64);
            let asks = [(Op::Eq, 1), (Op::LessU, 1), (Op::LessS, 1)];
            let (op, out) = if is_question {
                if is_float && below(2) == 0 { [(Op::Float(Eq), 1), (Op::Float(Less), 1), (Op::Float(LessOrEq), 1)][below(3)] } else { asks[below(3)] }
            } else if is_float && below(2) == 0 {
                match below(6) {
                    0 | 1 => (Op::Float([Add, Sub, Mul, Div][below(4)]), width),
                    2 => (Op::Float([Sqrt, Floor, Ceil, Trunc, Round, RoundEven][below(6)]), width),
                    3 => (Op::Float([FromU, FromS][below(2)]), [32, 64][below(2)]),
                    4 => (Op::Float([ToU, ToS][below(2)]), [32, 64][below(2)]),
                    _ => (Op::Float(ToFloat), 96 - width),
                }
            } else {
                match below(12) {
                    0 => asks[below(3)],
                    1 if width <= 64 => ([Op::WiderU, Op::WiderS][below(2)], width * 2),
                    2 if width > 1 => (Op::Cut(below(width as usize / 2 + 1) as u8), width / 2),
                    3 if width <= 64 => (Op::Join, width * 2),
                    4 => (Op::Not, width),
                    5 => (Op::If, width),
                    6 => ([Op::Ones, Op::Leading, Op::Reversed][below(3)], width),
                    _ => (whole[below(whole.len())], width),
                }
            };
            let args = if op == Op::If { vec![bit, one, other] } else { vec![one, other] };
            let args = &args[..op.count()];
            let inputs = [0, 1, 2].map(|at| args.get(at).map_or(0, |one| one.1));
            let second = args.get(1).map_or(1, |one| terms.width(one.0));
            let value = calculate(op, out, terms.width(args[0].0), second, inputs);
            let args: Vec<Term> = args.iter().map(|one| one.0).collect();
            let made = match op {
                Op::Float(one @ (Add | Sub | Mul | Div | Sqrt | Floor | Ceil | Trunc | Round | RoundEven | ToFloat)) => terms.float(one, out, &args),
                // any other: `make` takes every kind
                _ => terms.make(op, out, &args),
            };
            // If that's `NaN`, it's this one
            values.resize(terms.vars.len(), value);
            (made, value)
        };
        let (mut facts, mut told, mut counts) = (Facts::default(), vec![], [0; 4]);
        for _ in 0..3 + below(6) {
            let new = step(&mut terms, &mut values, &mut pool, &mut below, false);
            pool.push(new);
        }
        // Whoever goes down into a deep term has to stop somewhere, and doesn't always stop at the same place
        if below(3) == 0 {
            for (one, value) in pool[..3].to_vec() {
                let value = terms.number(value, terms.width(one));
                let is_it = terms.make(Op::Eq, 1, &[one, value]);
                if terms.value(is_it).is_none() && below(8) > 0 {
                    told.push(is_it);
                    assert!(facts.add(&mut terms, is_it));
                }
            }
            let mut last = pool[below(3)];
            // Most operations soon give the same for everything
            let ops = [&whole[..], &[Op::Add, Op::Sub, Op::Xor]][below(2)];
            let others: Vec<_> = pool.iter().copied().filter(|one| terms.width(one.0) == terms.width(last.0)).collect();
            for _ in 0..15 + below(20) {
                let (op, width, other) = (ops[below(ops.len())], terms.width(last.0), others[below(others.len())]);
                last = (terms.make(op, width, &[last.0, other.0]), calculate(op, width, width, width, [last.1, other.1, 0]));
                pool.push(last);
                // What's true for it can always be added
                let number = last.1.wrapping_add(below(4) as u128).wrapping_sub(1) & mask(width);
                let (ask, number_term) = ([Op::Eq, Op::LessU, Op::LessS][below(3)], terms.number(number, width));
                let (inputs, args) = if below(2) == 0 { ([last.1, number, 0], [last.0, number_term]) } else { ([number, last.1, 0], [number_term, last.0]) };
                let asked = terms.make(ask, 1, &args);
                let truth = if calculate(ask, 1, width, width, inputs) == 1 { asked } else { terms.not(asked) };
                told.push(truth);
                assert!(facts.clone().add(&mut terms, truth), "round {round}: impossible, {values:x?}, {:?}", told.iter().map(|one| shown(&terms, *one)).collect::<Vec<_>>());
                told.pop();
            }
        }
        let said = |terms: &Terms, values: &[u128], told: &[Term]| format!("round {round}: {:?} for {values:x?}", told.iter().map(|one| shown(terms, *one)).collect::<Vec<_>>());
        for at in 0..6 {
            let (one, value) = step(&mut terms, &mut values, &mut pool, &mut below, true);
            let is_so = |terms: &mut Terms, one: Term, value: u128| if value == 1 { one } else { terms.not(one) };
            if let Some(decided) = facts.decide(&mut terms, one) {
                counts[0] += 1;
                told.push(one);
                assert_eq!(decided, value == 1, "decided, {}", said(&terms, &values, &told));
                told.pop();
            }
            if at % 2 == 1 {
                // Is it for sure? There's at least this one way
                let truth = is_so(&mut terms, one, value);
                told.push(truth);
                let mut solver = Solver::default();
                match work::apart(50_000_000, || solver.can_be(&terms, &told, 200_000)).0 {
                    Said::No => panic!("can't be, {}", said(&terms, &values, &told)),
                    Said::Unknown => counts[3] += 1,
                    Said::Yes(found) => {
                        counts[1] += 1;
                        let of = |var: u32| found.iter().find(|one| one.0 == var).map_or(0, |one| one.1);
                        for (var, value) in &found {
                            let range = terms.var_range(*var);
                            assert!((range.low..=range.high).contains(value), "outside, {}", said(&terms, &values, &told));
                        }
                        for one in &told {
                            assert_eq!(terms.evaluate(*one, &of, &mut FxHashMap::default()), 1, "with {found:x?}, {}", said(&terms, &values, &told));
                        }
                    }
                }
                told.pop();
                let opposite = terms.not(truth);
                told.push(opposite);
                counts[2] += matches!(work::apart(50_000_000, || solver.can_be(&terms, &told, 200_000)).0, Said::No) as usize;
                told.pop();
            } else {
                let truth = is_so(&mut terms, one, value);
                told.push(truth);
                assert!(facts.add(&mut terms, truth), "impossible, {}", said(&terms, &values, &told));
            }
        }
        counts
    }
}
