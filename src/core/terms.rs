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
}

const NONE: Term = Term(0);

pub fn mask(width: u8) -> u128 {
    if width >= 128 { u128::MAX } else { (1 << width) - 1 }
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
        let mut all = Terms { nodes: vec![], about: vec![], known: FxHashMap::default(), vars: vec![], tables: FxHashMap::default(), truths: FxHashMap::default(), ordered: FxHashMap::default(), solver: Solver::default(), compared: vec![] };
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

    pub fn count(&self) -> usize {
        self.nodes.len()
    }

    pub fn value(&self, one: Term) -> Option<u128> {
        match self.node(one).op {
            Op::Const(value) => Some(value),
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

    pub fn var(&mut self, width: u8, range: Range) -> Term {
        self.vars.push(range.both(Range::all(width), width));
        self.add(Op::Var(self.vars.len() as u32 - 1), width, [NONE; 3])
    }

    /// Without what's added to it, and as wide as it was at first.
    fn bare(&self, mut one: Term) -> Term {
        loop {
            let node = self.node(one);
            match node.op {
                Op::WiderU | Op::WiderS => one = node.args[0],
                Op::Add if self.value(node.args[1]).is_some() => one = node.args[0],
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
                    _ => {
                        let corners = [a.low_s.checked_mul(b.low_s), a.low_s.checked_mul(b.high_s), a.high_s.checked_mul(b.low_s), a.high_s.checked_mul(b.high_s)];
                        let corners: Option<Vec<i128>> = corners.into_iter().collect();
                        let ends = corners.map(|all| (*all.iter().min().unwrap(), *all.iter().max().unwrap()));
                        ((a.low.checked_mul(b.low), a.high.checked_mul(b.high)), (ends.map(|one| one.0), ends.map(|one| one.1)))
                    }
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
                let most = (a.high | b.high).checked_add(1).map_or(u128::MAX, |one| one.next_power_of_two().wrapping_sub(1));
                Range::from_to(if node.op == Op::Or { a.low.max(b.low) } else { 0 }, most.min(mask(width)), width)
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
            Op::Reversed | Op::Float(_) => all,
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
            _ => false,
        };
        if is_part || !self.is_set(result) { result } else { self.add(op, width, all) }
    }

    fn made(&mut self, op: Op, width: u8, args: &[Term]) -> Term {
        let mut all = [NONE; 3];
        all[..args.len()].copy_from_slice(args);
        let [mut a, mut b, c] = all;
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
            _ => None,
        }
    }

    fn is_wider(&self, one: Term, than: u8) -> bool {
        match self.node(one).op {
            Op::Const(_) => true,
            Op::WiderU | Op::WiderS => self.width(self.node(one).args[0]) <= than,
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
                _ => 1,
            },
            _ => 2,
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
        _ => with!(f64, u64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
