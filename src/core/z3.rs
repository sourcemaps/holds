//! The solver Z3, for whatever can't be decided by counting. It's only loaded when it's needed. What's here says what a question means. Only `door.rs` calls Z3 itself.

// An error of the solver that nobody looks at has led to wrong proofs before. `door.rs` is made so that nobody can go on after one, and whoever only leaves it there gets told
#![deny(unused_must_use, clippy::let_underscore_must_use, clippy::unused_result_ok)]

mod door;

use super::terms::{FloatOp, Node, Op, Term, Terms, mask};
use super::work;
use door::{Answer, Bits, Done, Door, Failed, Question, Truth};
pub use door::{is_missing, places};
use rustc_hash::FxHashMap;
use std::ffi::{CStr, c_uint};

/// How much of its own work the solver gets for one question. It counts that itself, and always in the same way.
pub const MOST: c_uint = 700_000;
/// What it does with a question, one after the other. Z3 has ways of its own for each kind of question, but the one for whole numbers looks at how much memory
/// this process has and goes on differently above 300 MB. Then the same question would have another answer whenever others are at work, too.
const STEPS: [&CStr; 11] =
    [c"simplify", c"propagate-values", c"solve-eqs", c"elim-uncnstr", c"fpa2bv", c"simplify", c"propagate-values", c"solve-eqs", c"elim-uncnstr", c"bit-blast", c"sat"];
/// What each question costs in `core::work` before the solver begins, and what each term in it costs. The solver doesn't count that.
const QUESTION: usize = 6000;
const TERM: usize = 70;

#[derive(Clone)]
pub enum Said {
    No,
    Yes(Vec<(u32, u128)>),
    Unknown,
}

/// The solver, for the questions of one proof. To begin with it takes longer than most questions do.
#[derive(Default)]
pub struct Solver {
    door: Option<Door>,
    /// What it was asked before, how much it could do then, and what it has said. Going through a function in another way brings many of them back.
    asked: FxHashMap<Vec<Term>, (c_uint, Said)>,
    /// Has the last question come as far as the solver itself?
    has_come: bool,
}

impl Solver {
    /// Can all of these be true at once, for variables in their ranges? It's always asked with the same `terms`.
    pub fn can_be(&mut self, terms: &Terms, all: &[Term], most: c_uint) -> Said {
        let mut key = all.to_vec();
        key.sort_unstable();
        // For the solver, a term that stands there twice is two terms
        let size = all.iter().fold(0u32, |all, one| all.saturating_add(terms.size(*one)));
        let before = QUESTION + TERM * size as usize;
        let most = c_uint::try_from(work::left().saturating_sub(before as u64) / 2).unwrap_or(most).min(most);
        match self.asked.get(&key) {
            Some((before, said)) if *before >= most || !matches!(said, Said::Unknown) => return said.clone(),
            _ if most == 0 => return Said::Unknown, // for the solver, 0 would be no limit at all
            _ => {}
        }
        let said = self.ask(terms, all, most);
        // If the work ran out before it came to the question, nobody has asked it
        if self.has_come || !matches!(said, Said::Unknown) {
            self.asked.insert(key, (most, said.clone()));
        }
        said
    }

    fn ask(&mut self, terms: &Terms, all: &[Term], most: c_uint) -> Said {
        self.has_come = false;
        if self.door.is_none() {
            self.door = Door::open(&STEPS);
        }
        let Some(door) = &self.door else { return Said::Unknown };
        // First with any number at all in place of what's hard to calculate. If it can't be even then, it can't be
        let (mut said, is_exact) = self::ask(door, terms, all, most, true, &mut self.has_come);
        if !is_exact && !matches!(said, Said::No) {
            self.has_come = false;
            (said, _) = self::ask(door, terms, all, most, false, &mut self.has_come);
        }
        said
    }
}

/// Asks once, and says whether that was the question itself or a rough one.
fn ask(door: &Door, terms: &Terms, all: &[Term], most: c_uint, is_rough: bool, has_come: &mut bool) -> (Said, bool) {
    let mut is_exact = true;
    let said = door.question(|z3| {
        let mut asker = Asker { z3, terms, made: FxHashMap::default(), is_rough, is_exact: true };
        let said = asker.ask(all, most, has_come);
        is_exact = asker.is_exact;
        said
    });
    // Whatever has gone wrong on the way there, nobody knows the answer then
    (said.unwrap_or(Said::Unknown), is_exact)
}

struct Asker<'a> {
    z3: Question<'a>,
    terms: &'a Terms,
    made: FxHashMap<Term, Bits>,
    /// What's hard to calculate can be any number.
    is_rough: bool,
    is_exact: bool,
}

/// Solvers go through all bits of these.
fn is_hard(terms: &Terms, node: &Node) -> bool {
    match node.op {
        Op::Mul | Op::DivU | Op::DivS | Op::RemU | Op::RemS => terms.value(node.args[1]).is_none(),
        // That's how hashes get mixed, and what comes out hardly ever matters
        Op::Xor if node.width > 8 => terms.value(node.args[1]).is_none(),
        Op::Float(op) => matches!(op, FloatOp::Mul | FloatOp::Div | FloatOp::Sqrt | FloatOp::Rem),
        // any other: then it's asked as it is
        _ => false,
    }
}

impl Asker<'_> {
    fn ask(&mut self, all: &[Term], most: c_uint, has_come: &mut bool) -> Done<Said> {
        let one = self.z3.number(1, 1)?;
        let facts: Vec<Truth> = all.iter().map(|&fact| self.make(fact).and_then(|fact| self.z3.is(fact, one))).collect::<Done<_>>()?;
        if work::is_out() {
            return Ok(Said::Unknown);
        }
        // Only a part of it, if that isn't the whole question
        let most = if self.is_rough && !self.is_exact { most.div_ceil(8) } else { most };
        let mut solver = self.z3.solver(most)?;
        solver = facts.iter().try_fold(solver, |solver, &fact| solver.holds(fact))?;
        // The terms take the range of a variable for granted, so the solver has to know it
        let vars: Vec<(Bits, u32, u8)> = self.made.iter().filter_map(|(&one, &made)| match self.terms.node(one).op {
            Op::Var(var) => Some((made, var, self.terms.width(one))),
            // any other: only variables have a range
            _ => None,
        }).collect();
        for &(made, var, width) in &vars {
            let range = self.terms.var_range(var);
            let less = [self.z3.less_u(made, self.z3.number(range.low, width)?)?, self.z3.less_u(self.z3.number(range.high, width)?, made)?];
            solver = less.iter().try_fold(solver, |solver, &one| solver.holds(self.z3.isnt(one)?))?;
        }
        let size = all.iter().map(|one| self.terms.size(*one) as usize).sum::<usize>();
        work::spend(QUESTION + TERM * size);
        let (worked, answer) = solver.can_be()?;
        *has_come = true;
        work::spend(worked as usize * 2);
        match answer? {
            Answer::No => Ok(Said::No),
            Answer::Yes(example) => Ok(Said::Yes(vars.iter().map(|&(made, var, _)| Ok((var, example.value(made)?))).collect::<Done<_>>()?)),
            Answer::Unknown => Ok(Said::Unknown),
        }
    }

    fn make(&mut self, one: Term) -> Done<Bits> {
        if let Some(&made) = self.made.get(&one) {
            return Ok(made);
        }
        let node = *self.terms.node(one);
        // It doesn't count how long it takes to take them apart into bits
        let price = match node.op {
            _ if is_hard(self.terms, &node) => if self.is_rough { 0 } else { 100 },
            Op::Mul | Op::DivU | Op::DivS | Op::RemU | Op::RemS | Op::Float(_) => 9,
            // any other: only costs more time, and never an answer
            _ => 0,
        };
        work::spend(node.width as usize * node.width as usize * price);
        if matches!(node.op, Op::Shl | Op::ShrU | Op::ShrS) {
            // Each bit gets chosen once for each bit of how far it goes. That's also where the most memory went
            let far = self.terms.everywhere(node.args[1]);
            let stages = if far.low == far.high { 0 } else { (128 - far.high.min(node.width as u128).leading_zeros()) as usize };
            work::spend(node.width as usize * stages * 50);
        }
        if self.is_rough && is_hard(self.terms, &node) {
            self.is_exact = false;
            let made = self.z3.anything(self.made.len(), node.width)?;
            return Ok(self.keep(one, made));
        }
        let mut args = [None; 3];
        for at in 0..node.op.count() {
            args[at] = Some(self.make(node.args[at])?);
        }
        let made = self.what_it_is(&node, args)?;
        Ok(self.keep(one, made))
    }

    /// `args`: as many as `node.op.count()`. Whoever wants one more than that has made a mistake here.
    fn what_it_is(&self, node: &Node, args: [Option<Bits>; 3]) -> Done<Bits> {
        let (z3, width, from) = (&self.z3, node.width, self.terms.width(node.args[0]));
        let [a, b, c] = args.map(|one| move || one.ok_or(Failed));
        let bit = |one: Truth| z3.choose(one, z3.number(1, 1)?, z3.number(0, 1)?);
        match node.op {
            Op::Const(value) => z3.number(value, width),
            Op::Var(var) => z3.variable(var, width),
            Op::Not => z3.not(a()?),
            Op::Add => z3.add(a()?, b()?),
            Op::Sub => z3.sub(a()?, b()?),
            Op::Mul => z3.mul(a()?, b()?),
            Op::DivU => z3.div_u(a()?, b()?),
            Op::DivS => z3.div_s(a()?, b()?),
            Op::RemU => z3.rem_u(a()?, b()?),
            Op::RemS => z3.rem_s(a()?, b()?),
            Op::And => z3.and(a()?, b()?),
            Op::Or => z3.or(a()?, b()?),
            Op::Xor => z3.xor(a()?, b()?),
            Op::Shl => z3.shl(a()?, b()?),
            Op::ShrU => z3.shr_u(a()?, b()?),
            Op::ShrS => z3.shr_s(a()?, b()?),
            Op::Eq => bit(z3.is(a()?, b()?)?),
            Op::LessU => bit(z3.less_u(a()?, b()?)?),
            Op::LessS => bit(z3.less_s(a()?, b()?)?),
            Op::If => z3.choose(z3.is(a()?, z3.number(1, 1)?)?, b()?, c()?),
            Op::WiderU => z3.wider_u((width - from) as c_uint, a()?),
            Op::WiderS => z3.wider_s((width - from) as c_uint, a()?),
            Op::Cut(at) => z3.cut((at + width - 1) as c_uint, at as c_uint, a()?),
            Op::Join => z3.join(a()?, b()?),
            Op::Ones => {
                let a = a()?;
                let bits = (0..from as c_uint).map(|at| {
                    let bit = z3.cut(at, at, a)?;
                    if width == 1 { Ok(bit) } else { z3.wider_u(width as c_uint - 1, bit) }
                });
                bits.reduce(|all, one| z3.add(all?, one?)).ok_or(Failed)?
            }
            // The lowest bit is asked first, so the highest one that's set has the last word
            Op::Leading => (0..from).try_fold(z3.number(from as u128, width)?, |all, at| {
                let bit = z3.cut(at as c_uint, at as c_uint, a()?)?;
                let is_set = z3.is(bit, z3.number(1, 1)?)?;
                z3.choose(is_set, z3.number((from - 1 - at) as u128, width)?, all)
            }),
            Op::Reversed => {
                let a = a()?;
                (0..from as c_uint).map(|at| z3.cut(at, at, a)).reduce(|all, one| z3.join(all?, one?)).ok_or(Failed)?
            }
            Op::AnyNan => {
                let a_float = z3.float(a()?, if width == 32 { z3.size(8, 24)? } else { z3.size(11, 53)? })?;
                z3.choose(z3.float_is(a_float, a_float)?, a()?, b()?)
            }
            Op::Float(op) => {
                let size = |width: u8| if width == 32 { z3.size(8, 24) } else { z3.size(11, 53) };
                let float = |bits: Bits| z3.float(bits, size(from)?);
                let nearest = z3.to_even()?;
                let round = |how: Done<door::Rounding>| z3.float_whole(how?, float(a()?)?);
                z3.bits(match op {
                    FloatOp::Eq => return bit(z3.float_is(float(a()?)?, float(b()?)?)?),
                    FloatOp::Less => return bit(z3.float_less(float(a()?)?, float(b()?)?)?),
                    FloatOp::LessOrEq => return bit(z3.float_less_or_is(float(a()?)?, float(b()?)?)?),
                    // What doesn't fit ends at the nearest number that does, and what's no number is 0
                    FloatOp::ToU | FloatOp::ToS => {
                        let (a, is_signed) = (a()?, op == FloatOp::ToS);
                        let bits = width - is_signed as u8;
                        let (most, least) = (mask(bits), if is_signed { mask(bits) + 1 } else { 0 });
                        // 2 to the power of `bits` is always one of these decimals, or more than all of them
                        let end = 2f64.powi(bits as i32);
                        let limit = |end: f64| float(z3.number(if from == 32 { (end as f32).to_bits() as u128 } else { end.to_bits() as u128 }, from)?);
                        let (high, low) = (limit(end)?, limit(if is_signed { -end } else { 0.0 })?);
                        let cut = z3.to_zero()?;
                        let whole = if is_signed { z3.float_to_s(cut, float(a)?, width as c_uint) } else { z3.float_to_u(cut, float(a)?, width as c_uint) }?;
                        let (is_low, is_below) = (z3.float_less_or_is(float(a)?, low)?, z3.float_less(float(a)?, high)?);
                        let below = z3.choose(is_low, z3.number(least, width)?, whole)?;
                        let is_nan = z3.isnt(z3.float_is(float(a)?, float(a)?)?)?;
                        let above = z3.choose(is_nan, z3.number(0, width)?, z3.number(most, width)?)?;
                        return z3.choose(is_below, below, above);
                    }
                    // Z3 means another remainder
                    FloatOp::Rem => return Err(Failed),
                    FloatOp::Add => z3.float_add(nearest, float(a()?)?, float(b()?)?),
                    FloatOp::Sub => z3.float_sub(nearest, float(a()?)?, float(b()?)?),
                    FloatOp::Mul => z3.float_mul(nearest, float(a()?)?, float(b()?)?),
                    FloatOp::Div => z3.float_div(nearest, float(a()?)?, float(b()?)?),
                    FloatOp::Sqrt => z3.float_sqrt(nearest, float(a()?)?),
                    FloatOp::Floor => round(z3.to_below()),
                    FloatOp::Ceil => round(z3.to_above()),
                    FloatOp::Trunc => round(z3.to_zero()),
                    FloatOp::Round => round(z3.to_away()),
                    FloatOp::RoundEven => round(Ok(nearest)),
                    FloatOp::FromU => z3.float_from_u(nearest, a()?, size(width)?),
                    FloatOp::FromS => z3.float_from_s(nearest, a()?, size(width)?),
                    FloatOp::ToFloat => z3.float_from_float(nearest, float(a()?)?, size(width)?),
                }?)
            }
        }
    }

    fn keep(&mut self, one: Term, made: Bits) -> Bits {
        self.made.insert(one, made);
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::terms::Range;

    /// Asked roughly, two things that are hard to calculate are two numbers, and not the same one.
    #[test]
    fn hard_ones_are_told_apart() {
        let mut terms = Terms::new();
        let (a, b) = (terms.var(32, Range::all(32)), terms.var(32, Range::all(32)));
        let (product, rest) = (terms.make(Op::Mul, 32, &[a, b]), terms.make(Op::DivS, 32, &[a, b]));
        let is_less = terms.make(Op::LessS, 1, &[rest, product]);
        let facts = [terms.is(a, 9), terms.is(b, 9), is_less];
        assert!(matches!(Solver::default().can_be(&terms, &facts, 4_000_000), Said::Yes(_)));
    }

    /// The rough question itself has to come through. If Z3 doesn't take a part of it, the exact one answers, and nobody would notice that all the rough ones are for nothing.
    #[test]
    fn hard_ones_have_names_that_z3_takes() {
        let mut terms = Terms::new();
        let (a, b, door) = (terms.var(32, Range::all(32)), terms.var(32, Range::all(32)), Door::open(&STEPS).unwrap());
        let product = terms.make(Op::Mul, 32, &[a, b]);
        let facts = [terms.is(product, 9)];
        let (said, is_exact) = self::ask(&door, &terms, &facts, 4_000_000, true, &mut false);
        assert!(matches!(said, Said::Yes(_)) && !is_exact);
    }

    /// A question that nobody has come to is still open.
    #[test]
    fn what_was_never_asked_is_not_known() {
        let mut terms = Terms::new();
        let (a, b, mut solver) = (terms.var(64, Range::all(64)), terms.var(64, Range::all(64)), Solver::default());
        let product = terms.make(Op::Mul, 64, &[a, b]);
        let facts = [terms.is(product, 15), terms.is(a, 3)];
        assert!(matches!(work::apart(100_000, || solver.can_be(&terms, &facts, 4_000)).0, Said::Unknown));
        assert!(matches!(work::apart(50_000_000, || solver.can_be(&terms, &facts, 4_000_000)).0, Said::Yes(_)));
    }

    /// The solver has to mean the same as `calculate` with every operation, or a proof would be about something else.
    #[test]
    fn means_the_same_1() {
        means_the_same(0);
    }

    #[test]
    fn means_the_same_2() {
        means_the_same(1);
    }

    #[test]
    fn means_the_same_3() {
        means_the_same(2);
    }

    #[test]
    fn means_the_same_4() {
        means_the_same(3);
    }

    /// Every fourth operation, from this one on.
    fn means_the_same(from_here: usize) {
        let floats = [1.5f32, -0.0, 0.0, 3.0e9, -2.5, f32::INFINITY, 1e-40, 16777217.0].map(|one| one.to_bits() as u128);
        let numbers = [0u128, 1, 7, 0x80000000, 0xffffffff, 12345, 0x7fffffff, 40];
        use FloatOp::*;
        let two = [Op::Add, Op::Sub, Op::Mul, Op::DivU, Op::DivS, Op::RemU, Op::RemS, Op::And, Op::Or, Op::Xor, Op::Shl, Op::ShrU, Op::ShrS, Op::Eq, Op::LessU, Op::LessS, Op::Join];
        let one = [Op::Not, Op::WiderU, Op::WiderS, Op::Cut(5), Op::Ones, Op::Leading, Op::Reversed];
        let two_f = [Add, Sub, Mul, Div, Eq, Less, LessOrEq].map(Op::Float);
        let one_f = [Sqrt, Floor, Ceil, Trunc, Round, RoundEven, ToFloat, ToU, ToS].map(Op::Float);
        let from = [FromU, FromS].map(Op::Float);
        let ops = two.iter().chain(&one).chain(&two_f).chain(&one_f).chain(&from);
        for &op in ops.skip(from_here).step_by(4) {
            let inputs = if matches!(op, Op::Float(_)) && !from.contains(&op) { floats } else { numbers };
            let mut terms = Terms::new();
            let (a, b) = (terms.var(32, Range::all(32)), terms.var(32, Range::all(32)));
            let width = match op {
                Op::Eq | Op::LessU | Op::LessS | Op::Float(Eq | Less | LessOrEq) => 1,
                Op::WiderU | Op::WiderS | Op::Join | Op::Float(ToFloat) => 64,
                Op::Cut(_) => 20,
                // any other: only the numbers that this test takes
                _ => 32,
            };
            let made = terms.make(op, width, &[a, b][..op.count()]);
            let mut is_wrong = terms.no();
            for (x, y) in inputs.into_iter().flat_map(|x| inputs.into_iter().map(move |y| (x, y))) {
                let value = super::super::terms::calculate(op, width, 32, 32, [x, y, 0]);
                if width == 32 && matches!(op, Op::Float(_)) && f32::from_bits(value as u32).is_nan() {
                    continue; // whichever NaN it is
                }
                let (is_x, is_y, same) = (terms.is(a, x), terms.is(b, y), terms.is(made, value));
                let (here, other) = (terms.and(is_x, is_y), terms.not(same));
                let wrong = terms.and(here, other);
                is_wrong = terms.or(is_wrong, wrong);
            }
            let mut solver = Solver::default();
            assert!(matches!(solver.can_be(&terms, &[is_wrong], 4_000_000), Said::No), "{op:?}");
            let seven = terms.is(a, 7);
            assert!(matches!(solver.can_be(&terms, &[seven], 4_000_000), Said::Yes(values) if values == [(0, 7)]));
        }
    }
}
