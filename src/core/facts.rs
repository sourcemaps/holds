//! What's true on one path through a program, and what follows from it. The cheap ways come first: how much a number can be at all,
//! then trying all values if there are few, then trying good guesses, and only then the solver.

use super::terms::{Bits, FloatOp, Node, Only, Op, Range, Term, Terms, calculate, mask, signed};
use super::work;
use super::z3::{self, Said};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Default)]
pub struct Facts {
    all: Vec<Term>,
    ranges: FxHashMap<Term, Range>,
    /// The values that small variables can still have.
    small: FxHashMap<u32, Bits>,
    /// It's just finding out what's below what, and that takes ranges again.
    is_ordering: std::cell::Cell<bool>,
    /// How many more steps finding that out may take. One question leads to others, and they'd never end.
    steps: std::cell::Cell<u32>,
}

pub enum Found {
    /// It can't be, for sure.
    No,
    /// It can, with these values.
    Yes(FxHashMap<u32, u128>),
    Unknown,
}

const EVERY: usize = 1 << 17;
const LANES: usize = 64;
const GUESSES: usize = 1500;
const DEPTH: usize = 24;
const STEPS: u32 = 500;

fn ones(bits: &Bits) -> impl Iterator<Item = usize> {
    (0..256).filter(|at| bits[at / 64] >> (at % 64) & 1 == 1)
}

impl Facts {
    pub fn count(&self) -> usize {
        self.all.len()
    }

    pub fn all(&self) -> &[Term] {
        &self.all
    }

    /// How much there is to copy.
    pub fn size(&self) -> usize {
        self.all.len() + self.ranges.len() + self.small.len()
    }

    fn small(&self, terms: &Terms, var: u32) -> Option<Bits> {
        let range = terms.var_range(var);
        if let Some(bits) = self.small.get(&var) {
            return Some(*bits);
        }
        // the range also says how wide it is: nothing above 255 means that a table can hold it
        (range.high < 256).then(|| {
            let mut bits = [0; 4];
            (range.low..=range.high).for_each(|one| bits[one as usize / 64] |= 1 << (one % 64));
            bits
        })
    }

    /// A new question, with all its steps.
    fn begin(&self, terms: &mut Terms) {
        self.steps.set(if work::is_out() { 0 } else { STEPS });
        terms.ordered.clear();
    }

    /// How much can this be, here?
    pub fn range(&self, terms: &mut Terms, one: Term) -> Range {
        self.begin(terms);
        self.range_here(terms, one)
    }

    fn range_here(&self, terms: &mut Terms, one: Term) -> Range {
        self.range_in(terms, one, &mut FxHashMap::default(), DEPTH)
    }

    fn range_in(&self, terms: &mut Terms, one: Term, known: &mut FxHashMap<Term, Range>, depth: usize) -> Range {
        let everywhere = terms.everywhere(one);
        if everywhere.low == everywhere.high || depth == 0 {
            return everywhere;
        }
        if let Some(&range) = known.get(&one) {
            return range;
        }
        work::spend(1);
        let width = terms.width(one);
        let node = *terms.node(one);
        let mut range = everywhere;
        let small = match terms.only(one) {
            Only::One(var) => self.small(terms, var),
            // any other: then there's no table of its values, and less is known
            _ => None,
        };
        if let Some(bits) = small {
            work::spend(4);
            let table = terms.table(one);
            let mut values = ones(&bits).map(|at| table[at]);
            let first = values.next().unwrap_or(0);
            let first_s = signed(first, width);
            range = Range { low: first, high: first, low_s: first_s, high_s: first_s };
            for value in values {
                range.low = range.low.min(value);
                range.high = range.high.max(value);
                range.low_s = range.low_s.min(signed(value, width));
                range.high_s = range.high_s.max(signed(value, width));
            }
        } else if node.op.count() > 0 {
            let mut args = [everywhere; 3];
            for at in 0..node.op.count() {
                args[at] = self.range_in(terms, node.args[at], known, depth - 1);
            }
            let of = |_: &Terms, arg: Term| args[node.args.iter().position(|&one| one == arg).unwrap()];
            range = range.both(terms.range_of(&node, of), width);
            // part * 100 / all is at most 100, if the part is at most all. That also holds if the product wraps: then it's only smaller
            if node.op == Op::DivU && args[1].low > 0 {
                let product = *terms.node(node.args[0]);
                let factor = match (product.op, terms.value(product.args[1])) {
                    (Op::Mul, Some(by)) => Some(by),
                    (Op::Shl, Some(by)) if by < width as u128 => Some(1 << by),
                    _ => None,
                };
                if let Some(by) = factor.filter(|&by| by < range.high)
                    && !self.is_ordering.replace(true)
                {
                    if self.is_below(terms, Op::LessU, product.args[0], node.args[1], false) {
                        range = range.both(Range::from_to(0, by, width), width);
                    }
                    self.is_ordering.set(false);
                }
            }
        }
        // Something that's taken away from more than itself
        if node.op == Op::Sub && small.is_none() {
            let (from, less) = (self.range_in(terms, node.args[0], known, depth - 1), self.range_in(terms, node.args[1], known, depth - 1));
            if from.low < less.high && range.high > from.high && !self.is_ordering.replace(true) {
                if self.is_below(terms, Op::LessU, node.args[1], node.args[0], false) {
                    range = range.both(Range::from_to(0, from.high - less.low.min(from.high), width), width);
                }
                self.is_ordering.set(false);
            }
        }
        if let Some(&narrow) = self.ranges.get(&one) {
            range = range.both(narrow, width);
        }
        known.insert(one, range);
        range
    }

    /// Is this always true here, or never? None: sometimes, or it would take a longer look.
    pub fn decide(&self, terms: &mut Terms, one: Term) -> Option<bool> {
        self.begin(terms);
        if let Some(value) = terms.value(one) {
            return Some(value == 1);
        }
        if self.all.contains(&one) {
            return Some(true);
        }
        let not = terms.not(one);
        if self.all.contains(&not) {
            return Some(false);
        }
        match self.range_here(terms, one) {
            Range { low: 1, .. } => Some(true),
            Range { high: 0, .. } => Some(false),
            _ => self.by_order(terms, one),
        }
    }

    /// a < b, because a <= c and c < b.
    fn by_order(&self, terms: &mut Terms, one: Term) -> Option<bool> {
        let mut node = *terms.node(one);
        let is_not = node.op == Op::Not;
        if is_not {
            node = *terms.node(node.args[0]);
        }
        let [a, b, _] = node.args;
        // Nothing is below 0, so whatever isn't 0 is above
        let is_above_0 = node.op == Op::LessU && terms.value(a) == Some(0);
        if node.op == Op::Eq || is_above_0 {
            return self.is_apart(terms, &[a], &[b]).then_some(is_not != is_above_0);
        }
        if !matches!(node.op, Op::LessU | Op::LessS) {
            return None;
        }
        if self.is_below(terms, node.op, a, b, true) {
            return Some(!is_not);
        }
        if self.is_below(terms, node.op, b, a, false) {
            return Some(is_not);
        }
        if node.op == Op::LessU && self.is_below_further_up(terms, a, b, true) {
            return Some(!is_not);
        }
        (node.op == Op::LessU && self.is_below_further_up(terms, b, a, false)).then_some(is_not)
    }

    /// x + n < y + n, because x < y is known, and y + n doesn't wrap: it's still at least y.
    fn is_below_further_up(&self, terms: &mut Terms, from: Term, to: Term, strictly: bool) -> bool {
        if !matches!(terms.node(from).op, Op::Add | Op::Sub) {
            return false;
        }
        work::spend(self.all.len() / 4);
        for &fact in &self.all {
            let node = *terms.node(fact);
            let inner = if node.op == Op::Not { *terms.node(node.args[0]) } else { node };
            if inner.op != Op::LessU || terms.width(inner.args[0]) != terms.width(from) {
                continue;
            }
            let (x, y, is_less) = if node.op == Op::Not { (inner.args[1], inner.args[0], false) } else { (inner.args[0], inner.args[1], true) };
            if (is_less || !strictly) && terms.difference(&[from, y], &[x, to]) == Some(0) && self.is_below(terms, Op::LessU, y, to, false) {
                return true;
            }
        }
        false
    }

    /// a isn't b, because c isn't d and it's the same difference. Without b, it isn't 0.
    fn is_apart(&self, terms: &Terms, a: &[Term], b: &[Term]) -> bool {
        let is_sum = |one: &Term| matches!(terms.node(*one).op, Op::Add | Op::Sub);
        work::spend(self.all.len() / 8);
        a.iter().chain(b).any(is_sum) && self.all.iter().any(|fact| {
            let fact = terms.node(*fact);
            let inner = terms.node(fact.args[0]);
            let [c, d, _] = inner.args;
            let is_same = |c: Term, d: Term| terms.difference(&[a, &[d]].concat(), &[b, &[c]].concat()) == Some(0);
            fact.op == Op::Not && inner.op == Op::Eq && terms.width(c) == terms.width(a[0]) && (is_same(c, d) || is_same(d, c))
        })
    }

    /// Each number below this one is either too low, or it's known that it isn't that one.
    fn is_at_least(&self, terms: &mut Terms, one: Term, least: u128) -> bool {
        let (low, width) = (self.range_here(terms, one).low, terms.width(one));
        low >= least || least - low <= 20 && (low..least).all(|other| {
            let is_it = terms.is(one, other);
            let not = terms.not(is_it);
            terms.value(not) == Some(1) || self.all.contains(&not) || {
                let other = terms.number(other, width);
                self.is_apart(terms, &[one], &[other])
            }
        })
    }

    /// Like `Terms::divided`, but also with what's known here.
    pub fn divided(&self, terms: &mut Terms, one: Term, by: u128) -> Option<Term> {
        self.begin(terms);
        self.divided_here(terms, one, by)
    }

    fn divided_here(&self, terms: &mut Terms, one: Term, by: u128) -> Option<Term> {
        if let Some(done) = terms.divided(one, by) {
            return Some(done);
        }
        let node = *terms.node(one);
        if !matches!(node.op, Op::Add | Op::Mul | Op::Shl) {
            return None;
        }
        let (first, most) = (node.args[0], mask(node.width));
        let range = self.range_here(terms, first);
        let Some(more) = terms.value(node.args[1]) else {
            let fits = node.op == Op::Add && range.high.checked_add(self.range_here(terms, node.args[1]).high)? <= most;
            let (one, other) = (fits.then(|| self.divided_here(terms, first, by))??, self.divided_here(terms, node.args[1], by)?);
            return Some(terms.plus(one, other));
        };
        if node.op != Op::Add {
            let times = terms.factor(one).1;
            let rest = terms.number(times / by, node.width);
            return (times % by == 0 && range.high.checked_mul(times)? <= most).then(|| terms.make(Op::Mul, node.width, &[first, rest]));
        }
        let less = most - more + 1;
        let is_more = more % by == 0 && range.high.checked_add(more)? <= most;
        if !is_more && (less % by != 0 || range.low < less) {
            return None;
        }
        let first = self.divided_here(terms, first, by)?;
        Some(terms.plus_number(first, if is_more { more / by } else { (less / by).wrapping_neg() }))
    }

    /// from < to, or from <= to, one step after the other.
    fn is_below(&self, terms: &mut Terms, op: Op, from: Term, to: Term, strictly: bool) -> bool {
        if self.steps.get() == 0 {
            return false;
        }
        // One question leads to the same others again and again, also to itself
        let key = (op, from, to, [strictly, self.is_ordering.get()]);
        if let Some(&known) = terms.ordered.get(&key) {
            return known;
        }
        terms.ordered.insert(key, false);
        let found = self.is_below_here(terms, op, from, to, strictly);
        terms.ordered.insert(key, found);
        found
    }

    fn is_below_here(&self, terms: &mut Terms, op: Op, from: Term, to: Term, strictly: bool) -> bool {
        work::spend(4 + self.all.len() / 8);
        self.steps.update(|one| one - 1);
        let (a, b) = (*terms.node(from), *terms.node(to));
        if op == Op::LessU && a.op == Op::WiderU && b.op == Op::WiderU && terms.width(a.args[0]) == terms.width(b.args[0]) {
            return self.is_below(terms, op, a.args[0], b.args[0], strictly);
        }
        // i * 4 <= n * 4 - 4 is i <= n - 1
        let by = terms.common_factor(from).max(terms.common_factor(to));
        if op == Op::LessU && by > 1 && let (Some(from), Some(to)) = (self.divided_here(terms, from, by), self.divided_here(terms, to, by)) {
            return self.is_below(terms, op, from, to, strictly);
        }
        if op == Op::LessU && let Some(most) = terms.value(to).and_then(|to| to.checked_sub(strictly as u128)) {
            // i * 4 <= 11 is i <= 2, and i * 4 + 2 <= 11 is i * 4 <= 9
            let by = terms.common_factor(from);
            let smaller = match terms.value(a.args[1]).filter(|_| a.op == Op::Add) {
                Some(more) if more <= most && self.range_here(terms, a.args[0]).high <= mask(a.width) - more => Some((a.args[0], most - more)),
                Some(_) => None,
                None if by > 1 => self.divided_here(terms, from, by).map(|one| (one, most / by)),
                None => None,
            };
            if let Some((from, most)) = smaller {
                let most = terms.number(most, a.width);
                if self.is_below(terms, op, from, most, false) {
                    return true;
                }
            }
        }
        // (from, to, is it really less)
        let mut known: Vec<(Term, Term, bool)> = vec![];
        let mut other: Vec<(Term, Term)> = vec![];
        for &fact in &self.all {
            let fact = terms.node(fact);
            let inner = if fact.op == Op::Not { terms.node(fact.args[0]) } else { fact };
            let (a, b, is_so) = (inner.args[0], inner.args[1], fact.op != Op::Not);
            match inner.op {
                one if one == op => known.push(if is_so { (a, b, true) } else { (b, a, false) }),
                Op::Eq if is_so => known.extend([(a, b, false), (b, a, false)]),
                Op::Eq => other.extend([(a, b), (b, a)]),
                // any other: less is known then
                _ => {}
            }
        }
        // At most, and not the same
        for one in &mut known {
            one.2 |= other.contains(&(one.0, one.1));
        }
        let strictly = strictly && !other.contains(&(from, to)) && !self.is_apart(terms, &[from], &[to]);
        // x + 1 < c means x + 2 <= c
        if !strictly && a.op == Op::Add && let Some(more @ 2..=140) = terms.value(a.args[1]) {
            let before = terms.plus_number(a.args[0], more - 1);
            if self.is_below(terms, op, before, to, true) {
                return true;
            }
        }
        let end = self.range_here(terms, to);
        let mut is_there = |terms: &mut Terms, at: Term, less: bool| {
            at == to && (less || !strictly) || op == Op::LessU && self.range_here(terms, at).high.saturating_sub(less as u128) < end.low.saturating_add(!strictly as u128)
        };
        if self.goes_up(terms, op, from, &known, &mut is_there) {
            return true;
        }
        // to = something that is reached + more, or - less
        let node = *terms.node(to);
        let (Op::LessU, Op::Add) = (op, node.op) else { return false };
        let Some(more) = terms.value(node.args[1]) else { return false };
        let (range, most, less) = (self.range_here(terms, node.args[0]), mask(node.width), more.wrapping_neg() & mask(node.width));
        if range.high.checked_add(more).is_some_and(|one| one <= most) {
            return self.is_below(terms, op, from, node.args[0], strictly && more == 0);
        }
        // If from + less doesn't wrap and is at most the other one, then that has enough to take away from
        if self.range_here(terms, from).high <= most - less {
            let from = terms.plus_number(from, less);
            return self.is_below(terms, op, from, node.args[0], strictly);
        }
        false
    }

    /// From one that's at least as high to the next, until one is found. With each of them comes whether it's higher for sure.
    fn goes_up(&self, terms: &mut Terms, op: Op, from: Term, known: &[(Term, Term, bool)], is_there: &mut dyn FnMut(&mut Terms, Term, bool) -> bool) -> bool {
        let mut seen = FxHashSet::default();
        let mut todo = vec![(from, false)];
        while let Some((at, less)) = todo.pop() {
            work::spend(1 + known.len() / 64);
            self.steps.update(|one| one.saturating_sub(1));
            if !seen.insert((at, less)) || seen.len() > 60 {
                continue;
            }
            if is_there(terms, at, less) {
                return true;
            }
            todo.extend(known.iter().filter(|fact| fact.0 == at).map(|fact| (fact.1, less || fact.2)));
            if op == Op::LessS {
                continue;
            }
            // What the operations themselves say
            let node = *terms.node(at);
            let [a, b, _] = node.args;
            let mut is_above_0 = |one: Term| self.range_here(terms, one).low > 0;
            match node.op {
                Op::RemU if is_above_0(b) => todo.extend([(b, true), (a, less)]),
                Op::DivU if is_above_0(b) => {
                    todo.push((a, less));
                    // price * percent / 100 is at most the price, also if the product wraps: then it's only smaller
                    let ([x, y, _], least) = (terms.node(a).args, self.range_here(terms, b).low);
                    if terms.node(a).op == Op::Mul {
                        todo.extend([(x, y), (y, x)].into_iter().filter(|one| self.range_here(terms, one.1).high <= least).map(|one| (one.0, less)));
                    }
                }
                Op::ShrU => {
                    let is_less = is_above_0(a) && is_above_0(b);
                    todo.push((a, less || is_less));
                }
                Op::And => todo.extend([(a, less), (b, less)]),
                Op::Add => match terms.value(b) {
                    // a < c means a + 1 <= c
                    Some(1) => todo.extend(known.iter().filter(|fact| fact.0 == a && fact.2).map(|fact| (fact.1, less))),
                    // a - 2 is below a and below a - 1, if a is at least 2
                    Some(more) if more > 0 && self.is_at_least(terms, a, more.wrapping_neg() & mask(node.width)) => {
                        todo.push((a, true));
                        let is_between = |one: Term| matches!(terms.node(one), Node { op: Op::Add, args, .. } if args[0] == a && terms.value(args[1]).is_some_and(|one| one > more));
                        todo.extend(known.iter().filter(|fact| is_between(fact.0)).map(|fact| (fact.0, true)));
                    }
                    // from + part of (to - from) is at most to, and it can also be taken away in several pieces
                    None => for (first, more) in [(a, b), (b, a)] {
                        let (mut rest, mut is_part) = (more, false);
                        while let Node { op: Op::ShrU | Op::DivU, args: [whole, by, _], .. } = *terms.node(rest) && terms.value(by).is_some_and(|by| by > 0) {
                            is_part |= self.range_here(terms, whole).low > 0 && (terms.node(rest).op == Op::ShrU || terms.value(by) != Some(1));
                            rest = whole;
                        }
                        let mut end = rest;
                        while let Node { op: Op::Sub, args: [before, ..], .. } = *terms.node(end) {
                            end = before;
                            if terms.difference(&[end], &[rest, first]) == Some(0) && self.is_below(terms, op, first, end, false) {
                                todo.push((end, less || is_part));
                            }
                        }
                    },
                    _ => {}
                },
                // Nothing wraps if less gets taken away than there is
                Op::Sub if self.is_below(terms, op, b, a, false) => todo.push((a, less)),
                // any other: less is known then
                _ => {}
            }
        }
        false
    }

    /// From now on this is true. False: then nothing is possible any more.
    pub fn add(&mut self, terms: &mut Terms, one: Term) -> bool {
        match self.decide(terms, one) {
            Some(false) => return false,
            Some(true) if self.all.contains(&one) || terms.value(one).is_some() => return true,
            _ => {}
        }
        let node = *terms.node(one);
        // Whoever asks for the whole again has to get an answer, or a path would split there forever
        if node.op == Op::And && node.width == 1 {
            self.ranges.insert(one, Range::one(1, 1));
            return self.add(terms, node.args[0]) && self.add(terms, node.args[1]);
        }
        if node.op == Op::Not {
            let inner = *terms.node(node.args[0]);
            if inner.op == Op::Or {
                self.ranges.insert(one, Range::one(1, 1));
                let [a, b] = [terms.not(inner.args[0]), terms.not(inner.args[1])];
                return self.add(terms, a) && self.add(terms, b);
            }
        }
        self.all.push(one);
        self.narrow(terms, one, Range::one(1, 1), 12)
    }

    /// Takes over that a term is in this range, and what that says about its parts.
    fn narrow(&mut self, terms: &mut Terms, one: Term, to: Range, depth: usize) -> bool {
        work::spend(2);
        let width = terms.width(one);
        let old = self.range(terms, one);
        let new = old.both(to, width);
        if new.is_empty() {
            return false;
        }
        if let Only::One(var) = terms.only(one)
            && let Some(mut bits) = self.small(terms, var)
        {
            let table = terms.table(one);
            for at in ones(&bits.clone()) {
                let (value, value_s) = (table[at], signed(table[at], width));
                if value < new.low || value > new.high || value_s < new.low_s || value_s > new.high_s {
                    bits[at / 64] &= !(1 << (at % 64));
                }
            }
            self.small.insert(var, bits);
            return bits != [0; 4];
        }
        if new == old || depth == 0 {
            return true;
        }
        self.ranges.insert(one, new);
        let node = *terms.node(one);
        let [a, b, c] = node.args;
        let mut both = |facts: &mut Self, a_to: Range, b_to: Range| facts.narrow(terms, a, a_to, depth - 1) && facts.narrow(terms, b, b_to, depth - 1);
        match node.op {
            Op::Not => {
                let range = Range { low: mask(width) - new.high, high: mask(width) - new.low, low_s: !new.high_s, high_s: !new.low_s };
                self.narrow(terms, a, range, depth - 1)
            }
            Op::Eq => {
                let (a_is, b_is) = (self.range(terms, a), self.range(terms, b));
                let from = terms.width(a);
                if new.low == 1 {
                    let same = a_is.both(b_is, from);
                    return !same.is_empty() && self.narrow(terms, a, same, depth - 1) && self.narrow(terms, b, same, depth - 1);
                }
                if b_is.low != b_is.high {
                    return true;
                }
                // Both can be known here, though it wasn't seen from further up
                if a_is.low == a_is.high {
                    return a_is.low != b_is.low;
                }
                // it isn't the number at one of its ends
                let mut rest = a_is;
                rest.low += (rest.low == b_is.low) as u128;
                rest.high = if rest.high == b_is.low { rest.high.wrapping_sub(1) } else { rest.high };
                rest.low_s = if rest.low_s == b_is.low_s { rest.low_s.wrapping_add(1) } else { rest.low_s };
                rest.high_s = if rest.high_s == b_is.low_s { rest.high_s.wrapping_sub(1) } else { rest.high_s };
                self.narrow(terms, a, rest, depth - 1)
            }
            Op::LessU => {
                let from = terms.width(a);
                let (x, y, all) = (self.range(terms, a), self.range(terms, b), Range::all(from));
                if new.low == 1 {
                    if y.high == 0 || x.low == mask(from) {
                        return false;
                    }
                    return self.narrow(terms, a, Range { high: y.high - 1, ..all }, depth - 1) && self.narrow(terms, b, Range { low: x.low + 1, ..all }, depth - 1);
                }
                self.narrow(terms, a, Range { low: y.low, ..all }, depth - 1) && self.narrow(terms, b, Range { high: x.high, ..all }, depth - 1)
            }
            Op::LessS => {
                let from = terms.width(a);
                let (x, y, all) = (self.range(terms, a), self.range(terms, b), Range::all(from));
                if new.low == 1 {
                    if y.high_s == all.low_s || x.low_s == all.high_s {
                        return false;
                    }
                    return self.narrow(terms, a, Range { high_s: y.high_s - 1, ..all }, depth - 1) && self.narrow(terms, b, Range { low_s: x.low_s + 1, ..all }, depth - 1);
                }
                self.narrow(terms, a, Range { low_s: y.low_s, ..all }, depth - 1) && self.narrow(terms, b, Range { high_s: x.high_s, ..all }, depth - 1)
            }
            Op::And if width == 1 && new.low == 1 => both(self, new, new),
            Op::Or if width == 1 && new.high == 0 => both(self, new, new),
            Op::WiderU => {
                let from = terms.width(a);
                new.low <= mask(from) && self.narrow(terms, a, Range { low: new.low, high: new.high.min(mask(from)), ..Range::all(from) }, depth - 1)
            }
            Op::WiderS => {
                let all = Range::all(terms.width(a));
                let to = Range { low_s: new.low_s.max(all.low_s), high_s: new.high_s.min(all.high_s), ..all };
                self.narrow(terms, a, to, depth - 1)
            }
            Op::Add => {
                let Some(more) = terms.value(b) else { return true };
                let (low, high) = (new.low.wrapping_sub(more) & mask(width), new.high.wrapping_sub(more) & mask(width));
                low > high || self.narrow(terms, a, Range { low, high, ..Range::all(width) }, depth - 1)
            }
            Op::Cut(0) => {
                // if nothing gets lost, it's the same number
                let from = terms.width(a);
                self.range(terms, a).high > mask(width) || self.narrow(terms, a, Range { low: new.low, high: new.high, ..Range::all(from) }, depth - 1)
            }
            Op::DivU => {
                let Some(by) = terms.value(b).filter(|&by| by != 0) else { return true };
                let high = new.high.checked_mul(by).and_then(|one| one.checked_add(by - 1)).map_or(mask(width), |one| one.min(mask(width)));
                new.low.checked_mul(by).is_some_and(|low| self.narrow(terms, a, Range { low, high, ..Range::all(width) }, depth - 1))
            }
            Op::ShrU => {
                let Some(by) = terms.value(b).filter(|&by| by < width as u128) else { return true };
                let most = mask(width) >> by;
                let high = if new.high >= most { mask(width) } else { new.high << by | mask(by as u8) };
                new.low <= most && self.narrow(terms, a, Range { low: new.low << by, high, ..Range::all(width) }, depth - 1)
            }
            Op::Shl => {
                let Some(by) = terms.value(b).filter(|&by| by < width as u128) else { return true };
                let lost = self.range(terms, a).high > mask(width) >> by;
                lost || self.narrow(terms, a, Range { low: new.low.div_ceil(1 << by), high: new.high >> by, ..Range::all(width) }, depth - 1)
            }
            Op::If => {
                let (x, y) = (self.range(terms, b), self.range(terms, c));
                if x.both(new, width).is_empty() {
                    return self.narrow(terms, a, Range::one(0, 1), depth - 1) && self.narrow(terms, c, new, depth - 1);
                }
                if y.both(new, width).is_empty() {
                    return self.narrow(terms, a, Range::one(1, 1), depth - 1) && self.narrow(terms, b, new, depth - 1);
                }
                true
            }
            // any other: nothing gets narrower, and nothing gets ruled out
            _ => true,
        }
    }

    /// Can this be true here? If it has to be quick, only the ways that can say no are tried, and not the solver.
    pub fn can_be(&self, terms: &mut Terms, one: Term, is_quick: bool) -> Found {
        work::spend(20 + self.size() / 2);
        if work::is_out() {
            return Found::Unknown;
        }
        let mut facts = self.clone();
        if !facts.add(terms, one) {
            return Found::No;
        }
        // Later facts can say more about earlier ones
        for _ in 0..2 {
            for fact in facts.all.clone() {
                if !facts.narrow(terms, fact, Range::one(1, 1), 12) {
                    return Found::No;
                }
            }
        }
        facts.example(terms, is_quick)
    }

    /// Values for all variables, so that all facts are true.
    pub fn example(&self, terms: &mut Terms, is_quick: bool) -> Found {
        let mut found = FxHashMap::default();
        let mut result = Some(());
        for (group, vars) in self.groups(terms) {
            match self.group(terms, &group, &vars, is_quick) {
                Found::No => return Found::No,
                Found::Yes(more) => found.extend(more),
                Found::Unknown => result = None,
            }
        }
        for (&var, bits) in &self.small {
            if let Some(first) = ones(bits).next() {
                found.entry(var).or_insert(first as u128);
            }
        }
        result.map_or(Found::Unknown, |_| Found::Yes(found))
    }

    /// Facts that have to do with each other, because they're about the same variables.
    fn groups(&self, terms: &Terms) -> Vec<(Vec<Term>, Vec<u32>)> {
        let mut groups: Vec<(Vec<Term>, Vec<u32>)> = vec![];
        for &fact in &self.all {
            let mut merged = (vec![fact], terms.vars_of(&[fact]));
            groups.retain_mut(|one| {
                if one.1.iter().all(|var| !merged.1.contains(var)) {
                    return true;
                }
                merged.0.append(&mut one.0);
                merged.1.append(&mut one.1);
                false
            });
            merged.1.sort();
            merged.1.dedup();
            groups.push(merged);
        }
        groups
    }

    fn group(&self, terms: &mut Terms, facts: &[Term], vars: &[u32], is_quick: bool) -> Found {
        // All values there are, if that's few enough
        let small: Vec<Option<Bits>> = vars.iter().map(|&var| self.small(terms, var)).collect();
        let count = std::iter::zip(vars, &small).fold(1usize, |all, (&var, small)| {
            let range = self.var_range(terms, var);
            all.saturating_mul(small.map_or((range.high - range.low).min(EVERY as u128) as usize + 1, |bits| ones(&bits).count()))
        });
        let example = |values: Vec<u128>| Found::Yes(std::iter::zip(vars.iter().copied(), values).collect());
        if count <= EVERY {
            let every: Vec<Vec<u128>> = std::iter::zip(vars, &small).map(|(&var, small)| match small {
                Some(bits) => ones(bits).map(|one| one as u128).collect(),
                None => (self.var_range(terms, var).low..=self.var_range(terms, var).high).collect(),
            }).collect();
            // The same facts come back in one question after the other, so what's found out about each of them stays
            let (known, others): (Vec<Term>, Vec<Term>) = facts.iter().partition(|one| Truth::is_there(terms, **one));
            let mut known: Vec<(Term, Truth)> = known.into_iter().map(|one| (one, terms.truths.remove(&one).unwrap())).collect();
            let places: Vec<Vec<(usize, u32)>> = known.iter().map(|one| one.1.vars.iter().map(|one| (vars.binary_search(&one.0).unwrap(), one.1)).collect()).collect();
            let mut program = Program::new(terms, &others);
            let mut at = vec![0; vars.len()];
            let found = (0..count).step_by(LANES).find_map(|from| {
                work::spend(2 + 2 * vars.len() + 3 * known.len());
                if work::is_out() {
                    return None;
                }
                let mut values = vec![[0; LANES]; vars.len()];
                let here = LANES.min(count - from);
                for lane in 0..here {
                    (0..vars.len()).for_each(|var| values[var][lane] = every[var][at[var]]);
                    for var in 0..vars.len() {
                        at[var] = (at[var] + 1) % every[var].len();
                        if at[var] > 0 {
                            break;
                        }
                    }
                }
                let mut fits = u64::MAX >> (LANES - here);
                for ((_, truth), places) in std::iter::zip(&mut known, &places) {
                    if fits == 0 {
                        return None;
                    }
                    fits &= truth.of(|lane| places.iter().map(|one| (values[one.0][lane] as usize) << one.1).sum());
                }
                if fits != 0 && !others.is_empty() {
                    fits &= program.is_true(vars, &values);
                }
                (fits != 0).then(|| values.iter().map(|one| one[fits.trailing_zeros() as usize]).collect())
            });
            terms.truths.extend(known);
            return found.map_or(if work::is_out() { Found::Unknown } else { Found::No }, example);
        }
        if is_quick || work::is_out() {
            return Found::Unknown;
        }
        // Good guesses
        let mut program = Program::new(terms, facts);
        let choices: Vec<Vec<u128>> = vars.iter().map(|&var| self.choices(terms, var, facts)).collect();
        let mut seed = 0x9e3779b97f4a7c15u64;
        for from in (0..GUESSES).step_by(LANES) {
            let mut values = vec![[0; LANES]; vars.len()];
            for lane in 0..LANES {
                for at in 0..vars.len() {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let pick = if vars.len() == 1 { from + lane } else { (seed >> 20) as usize };
                    values[at][lane] = choices[at][pick % choices[at].len()];
                }
            }
            let fits = program.is_true(vars, &values);
            if fits != 0 {
                return example(values.iter().map(|one| one[fits.trailing_zeros() as usize]).collect());
            }
        }
        if work::is_out() {
            return Found::Unknown;
        }
        let mut solver = std::mem::take(&mut terms.solver);
        let said = solver.can_be(terms, facts, z3::MOST);
        terms.solver = solver;
        match said {
            Said::No => Found::No,
            Said::Unknown => Found::Unknown,
            Said::Yes(found) => {
                let found: FxHashMap<u32, u128> = found.into_iter().collect();
                let values: Vec<u128> = vars.iter().map(|var| found.get(var).copied().unwrap_or(0)).collect();
                // Trusting is fine, looking is better
                let fits = |at: usize| (self.var_range(terms, vars[at]).low..=self.var_range(terms, vars[at]).high).contains(&values[at]);
                let is_true = program.is_true(vars, &values.iter().map(|one| [*one; LANES]).collect::<Vec<_>>()) != 0;
                if is_true && (0..vars.len()).all(fits) { example(values) } else { Found::Unknown }
            }
        }
    }

    fn var_range(&self, terms: &Terms, var: u32) -> Range {
        terms.var_range(var)
    }

    /// Values that are worth a try: the ends, and what the facts compare with.
    fn choices(&self, terms: &Terms, var: u32, facts: &[Term]) -> Vec<u128> {
        if let Some(bits) = self.small(terms, var) {
            return ones(&bits).map(|one| one as u128).collect();
        }
        let range = self.var_range(terms, var);
        let mut found = vec![range.low, range.high, range.low_s as u128, range.high_s as u128, 0, 1, 2, 10, 100];
        let mut seen = FxHashSet::default();
        let mut todo = facts.to_vec();
        while let Some(one) = todo.pop() {
            if !seen.insert(one) || seen.len() > 400 {
                continue;
            }
            let node: Node = *terms.node(one);
            match node.op {
                Op::Const(value) => found.extend([value, value.wrapping_add(1), value.wrapping_sub(1), value.wrapping_neg(), value.wrapping_add(1 << 8), value.wrapping_add(1 << 16)]),
                Op::Float(FloatOp::FromU | FloatOp::FromS) => {}
                // any other: these are only numbers to try
                _ => {}
            }
            todo.extend_from_slice(&node.args[..node.op.count()]);
        }
        work::spend(1 + seen.len());
        found.iter_mut().for_each(|one| *one &= mask(128 - range.high.leading_zeros() as u8));
        found.retain(|one| (range.low..=range.high).contains(one));
        let mut unique = FxHashSet::default();
        found.retain(|one| unique.insert(*one));
        found
    }
}

/// For which values of its few and small variables a fact is true. Nobody works it out before somebody asks.
pub struct Truth {
    program: Program,
    /// Each variable, and at which bit its value begins in a number for all of them together.
    vars: Vec<(u32, u32)>,
    /// 64 of these numbers each, once they're known.
    words: Vec<Option<u64>>,
}

impl Truth {
    const MOST_BITS: u32 = 16;
    const MOST: usize = 4000;

    /// Makes one if that's worth it.
    fn is_there(terms: &mut Terms, fact: Term) -> bool {
        if terms.truths.contains_key(&fact) {
            return true;
        }
        let mut bits = 0;
        let vars = terms.vars_of(&[fact]).into_iter().map(|var| {
            let from = bits;
            bits += 128 - terms.var_range(var).high.leading_zeros();
            (var, from)
        });
        let vars: Vec<(u32, u32)> = vars.collect();
        let is_small = bits <= Self::MOST_BITS && terms.truths.len() < Self::MOST;
        if is_small {
            let truth = Truth { program: Program::new(terms, &[fact]), vars, words: vec![None; 1 << bits.saturating_sub(6)] };
            terms.truths.insert(fact, truth);
        }
        is_small
    }

    /// In which lanes is it true, if these are the numbers there?
    fn of(&mut self, number: impl Fn(usize) -> usize) -> u64 {
        (0..LANES).fold(0, |all, lane| {
            let number = number(lane);
            let word = self.words[number / LANES].unwrap_or_else(|| {
                let begin = number / LANES * LANES;
                let after = self.vars.iter().skip(1).map(|one| one.1).chain([64]);
                let value = |(from, to): (u32, u32), lane| ((begin + lane) >> from) as u128 & ((1 << (to - from)) - 1);
                let values: Vec<[u128; LANES]> = std::iter::zip(&self.vars, after).map(|(one, to)| std::array::from_fn(|lane| value((one.1, to), lane))).collect();
                let vars: Vec<u32> = self.vars.iter().map(|one| one.0).collect();
                *self.words[number / LANES].insert(self.program.is_true(&vars, &values))
            });
            all | (word >> (number % LANES) & 1) << lane
        })
    }
}

/// The facts as a list of steps, to try many values quickly.
struct Program {
    steps: Vec<(Node, u8, u8, [u32; 3])>,
    facts: Vec<u32>,
    /// What each step gives, in each lane.
    room: Vec<[u128; LANES]>,
}

impl Program {
    fn new(terms: &Terms, facts: &[Term]) -> Self {
        fn add(terms: &Terms, one: Term, steps: &mut Vec<(Node, u8, u8, [u32; 3])>, known: &mut FxHashMap<Term, u32>) -> u32 {
            if let Some(&at) = known.get(&one) {
                return at;
            }
            let node = *terms.node(one);
            let mut args = [0; 3];
            for at in 0..node.op.count() {
                args[at] = add(terms, node.args[at], steps, known);
            }
            steps.push((node, terms.width(node.args[0]), terms.width(node.args[1]), args));
            known.insert(one, steps.len() as u32 - 1);
            steps.len() as u32 - 1
        }
        let (mut steps, mut known) = (vec![], FxHashMap::default());
        let facts = facts.iter().map(|&one| add(terms, one, &mut steps, &mut known)).collect();
        work::spend(1 + known.len());
        Program { steps, facts, room: vec![] }
    }

    /// For which lanes are all facts true? Each variable has a value in each lane.
    fn is_true(&mut self, vars: &[u32], values: &[[u128; LANES]]) -> u64 {
        work::spend(1 + self.steps.len());
        self.room.resize(self.steps.len(), [0; LANES]);
        for (at, &(node, from, second, args)) in self.steps.iter().enumerate() {
            let (done, rest) = self.room.split_at_mut(at);
            let [a, b, c] = args.map(|arg| done.get(arg as usize).unwrap_or(&[0; LANES]));
            // The compiler makes a loop of its own for each of these, so nobody has to look at the operation 64 times
            macro_rules! in_all_lanes { ($($op:ident)*) => { match node.op {
                Op::Var(var) => rest[0] = values[vars.binary_search(&var).unwrap()],
                $(Op::$op => (0..LANES).for_each(|lane| rest[0][lane] = calculate(Op::$op, node.width, from, second, [a[lane], b[lane], c[lane]])),)*
                op => (0..LANES).for_each(|lane| rest[0][lane] = calculate(op, node.width, from, second, [a[lane], b[lane], c[lane]])),
            } }; }
            in_all_lanes!(Not Add Sub Mul DivU RemU And Or Xor Shl ShrU Eq LessU LessS If WiderU WiderS);
        }
        let of_fact = |one: &u32| (0..LANES).fold(0, |all, lane| all | ((self.room[*one as usize][lane] == 1) as u64) << lane);
        self.facts.iter().map(of_fact).fold(u64::MAX, |all, one| all & one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::terms::tests::shown;

    /// A path splits where something isn't decided. If it still weren't after that, it would split forever.
    #[test]
    fn what_was_said_is_decided() {
        let mut terms = Terms::new();
        for seed in 0..500u32 {
            let bit = |at: u32| seed.wrapping_mul(2_654_435_761) >> (31 - at) & 1 == 1;
            let var = terms.var(32, Range::all(32));
            let by = terms.number(12, 32);
            let month = terms.make(Op::RemU, 32, &[var, by]);
            let mut whole = terms.is(month, 2);
            for at in 0..5 {
                let one = terms.is(if bit(at) { month } else { var }, at as u128 + 3);
                let one = if bit(at + 5) { terms.not(one) } else { one };
                whole = if bit(at + 10) { terms.and(whole, one) } else { terms.or(whole, one) };
                whole = if bit(at + 15) { terms.not(whole) } else { whole };
            }
            let mut facts = Facts::default();
            if facts.add(&mut terms, whole) {
                assert_eq!(facts.decide(&mut terms, whole), Some(true), "{seed}");
            }
        }
    }

    /// The middle of what's left, as a search in a sorted list goes through it. However far it gets, that's inside, and nobody has to ask the solver.
    #[test]
    fn the_middle_is_inside() {
        let mut terms = Terms::new();
        let [first, end] = [0; 2].map(|_| terms.var(64, Range::from_to(0, 1 << 40, 64)));
        let mut facts = Facts::default();
        let (all, one) = (terms.number(1449, 64), terms.number(1, 64));
        for fact in [terms.at_most(end, all, false), terms.at_most(first, end, false)] {
            assert!(facts.add(&mut terms, fact));
        }
        let (mut base, mut size) = (first, terms.make(Op::Sub, 64, &[end, first]));
        for round in 0..9 {
            let goes_on = terms.less(one, size, false);
            assert!(facts.add(&mut terms, goes_on));
            let half = terms.make(Op::ShrU, 64, &[size, one]);
            let middle = terms.plus(base, half);
            let (twelve, last) = (terms.number(12, 64), terms.number(1449 * 12 - 4, 64));
            let at = terms.make(Op::Mul, 64, &[middle, twelve]);
            for more in [0, 4] {
                let at = terms.plus_number(at, more);
                let is_inside = terms.at_most(at, last, false);
                assert_eq!(facts.decide(&mut terms, is_inside), Some(true), "{round} {more}");
            }
            (base, size) = (middle, terms.make(Op::Sub, 64, &[size, half]));
        }
    }

    /// Whatever gets decided about sums, parts and differences of two numbers with 9 bits, against trying all of them.
    #[test]
    fn what_is_decided_is_true() {
        let next = std::sync::atomic::AtomicU64::new(1);
        crate::threads::on_many(4, 1 << 22, &|| is_all_true(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) * 1234577));
    }

    fn is_all_true(mut seed: u64) {
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        let mut decided = [0; 3];
        for _ in 0..400 {
            let mut terms = Terms::new();
            let mut pool = vec![terms.var(9, Range::all(9)), terms.var(9, Range::all(9))];
            for _ in 0..5 {
                let [a, b] = [0; 2].map(|_| pool[random(pool.len())]);
                let few = terms.number([1, 1, 2, 3, 4][random(5)], 9);
                pool.push(match random(8) {
                    0..3 => terms.make(Op::Sub, 9, &[a, b]),
                    3 | 4 => terms.plus(a, b),
                    5 => terms.make([Op::ShrU, Op::DivU][random(2)], 9, &[a, few]),
                    6 => terms.make(Op::Mul, 9, &[a, few]),
                    _ => terms.plus_number(a, [1, 2, 5, 508, 510, 511][random(6)]),
                });
            }
            let mut facts = Facts::default();
            let mut told = vec![];
            let mut fact = |terms: &mut Terms| {
                let [a, b] = [0; 2].map(|_| pool[random(pool.len())]);
                let few = terms.number([0, 1, 2, 3, 100, 300, 500][random(7)], 9);
                let one = match random(6) {
                    0 => terms.equal(a, few),
                    1 => terms.less(a, few, false),
                    2 => terms.less(few, a, false),
                    3 => terms.equal(a, b),
                    _ => terms.less(a, b, false),
                };
                if random(2) == 0 { terms.not(one) } else { one }
            };
            let never = |terms: &Terms, told: &[Term]| {
                let mut program = Program::new(terms, told);
                let is_true = (0..(1usize << 18) / LANES).any(|at| {
                    let all: [u128; LANES] = std::array::from_fn(|lane| (at * LANES + lane) as u128);
                    program.is_true(&[0, 1], &[all.map(|one| one & 511), all.map(|one| one >> 9)]) != 0
                });
                assert!(!is_true, "{:?}", told.iter().map(|one| shown(terms, *one)).collect::<Vec<_>>());
            };
            for _ in 0..4 {
                let one = fact(&mut terms);
                if terms.value(one).is_some() {
                    continue;
                }
                told.push(one);
                if !facts.add(&mut terms, one) {
                    decided[2] += 1;
                    never(&terms, &told);
                    break;
                }
                for _ in 0..3 {
                    let one = fact(&mut terms);
                    if terms.value(one).is_none() && let Some(is_so) = facts.decide(&mut terms, one) {
                        decided[is_so as usize] += 1;
                        let wrong = if is_so { terms.not(one) } else { one };
                        never(&terms, &[&told[..], &[wrong]].concat());
                    }
                }
            }
        }
        assert!(decided.iter().all(|one| *one > 50), "{decided:?}");
    }

    /// Facts about two small numbers, against trying all of them.
    #[test]
    fn nothing_possible_gets_lost() {
        let next = std::sync::atomic::AtomicUsize::new(0);
        crate::threads::on_many(4, 1 << 22, &|| nothing_gets_lost([1234567, 7654321, 1357, 24680][next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)]));
    }

    /// Positions times a size, less or more, where something nearly wraps or does. Against trying the values at the edges.
    #[test]
    fn multiples_are_ordered_like_their_parts() {
        let mut seed = 97531u64;
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        let edges: Vec<u128> = (0..=4).map(|one| one * 0x4000u128).chain([0x5555, 0xaaaa, 1000]).flat_map(|one| (0..6).map(move |more| (one + more).wrapping_sub(3) & 0xffff)).collect();
        let mut decided = [0; 2];
        for _ in 0..4_000 {
            let mut terms = Terms::new();
            let (x, y) = (terms.var(16, Range::all(16)), terms.var(16, Range::all(16)));
            let mut facts = Facts::default();
            let mut told = vec![];
            let size = terms.number([2, 3, 4][random(3)], 16);
            for at in 0..5 {
                let [one, other] = [0; 2].map(|_| {
                    let less = [0, 0, 1, 2, 3, 4, 6, 8][random(8)];
                    let one = [x, y][random(2)];
                    let one = if at > 1 { terms.make(Op::Mul, 16, &[one, size]) } else { one };
                    terms.plus_number(one, if random(4) == 0 { less } else { less.wrapping_neg() })
                });
                let edge = terms.number(edges[random(edges.len())], 16);
                let fact = match at {
                    0 => terms.less([x, y][random(2)], edge, false),
                    1 if random(2) == 0 => terms.less(edge, [x, y][random(2)], false),
                    _ => terms.less(one, other, false),
                };
                let fact = if at > 0 && random(2) == 0 { terms.not(fact) } else { fact };
                let holds = |fact: Term, x: u128, y: u128| terms.evaluate(fact, &|var| [x, y][var as usize], &mut FxHashMap::default()) == 1;
                let left: Vec<(u128, u128)> = edges.iter().flat_map(|x| edges.iter().map(move |y| (*x, *y))).filter(|&(x, y)| told.iter().all(|&one| holds(one, x, y))).collect();
                let is_so: Vec<bool> = left.iter().map(|&(x, y)| holds(fact, x, y)).collect();
                if let Some(said) = facts.decide(&mut terms, fact) {
                    decided[(at > 1) as usize] += 1;
                    assert!(is_so.iter().all(|one| *one == said), "decided wrongly");
                }
                told.push(fact);
                if !facts.add(&mut terms, fact) {
                    assert!(!is_so.contains(&true), "said that it's impossible");
                    break;
                }
            }
        }
        assert!(decided[1] > 500, "{decided:?}");
    }

    fn nothing_gets_lost(mut seed: u64) {
        let mut random = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        let (mut yes, mut no, mut decided) = (0, 0, 0);
        for round in 0..400 {
            let mut terms = Terms::new();
            // one of them in 16 bits, so that no table helps
            let most = [300, 300, 90, 1][round % 4];
            let (a, b) = (terms.var(8, Range::all(8)), terms.var(16, Range::from_to(0, most, 16)));
            let mut all = vec![terms.resize(a, 16, round % 2 == 0), b];
            for _ in 0..4 {
                let (one, other) = (all[random(all.len())], all[random(all.len())]);
                let number = [1, 3, 7, 12, 100, 0xff80][random(6)];
                let number = terms.number(number, 16);
                let op = [Op::Add, Op::Sub, Op::Mul, Op::DivU, Op::RemU, Op::And, Op::ShrU, Op::DivS, Op::RemS, Op::Or][random(10)];
                all.push(terms.make(op, 16, &[one, if random(2) == 0 { number } else { other }]));
            }
            // Shapes that have rules of their own
            for _ in 0..3 {
                let [one, by, less] = [0; 3].map(|_| all[random(all.len())]);
                let number = terms.number([1, 100, 255, 300][random(4)], 16);
                let product = terms.make(Op::Mul, 16, &[one, by]);
                let share = terms.make(Op::DivU, 16, &[product, if random(4) == 0 { less } else { number }]);
                let further = terms.plus_number(less, 1 + random(3) as u128);
                all.extend([share, terms.make(Op::Sub, 16, &[one, share]), terms.make(Op::Sub, 16, &[one, less]), further, terms.make(Op::Sub, 16, &[one, further])]);
                // the last of so many elements with this size
                let size = [2, 4, 12][random(3)];
                let times = terms.number(size, 16);
                let (at, end) = (terms.make(Op::Mul, 16, &[one, times]), terms.make(Op::Mul, 16, &[less, times]));
                all.extend([at, end, terms.plus_number(end, size.wrapping_neg()), terms.make(Op::And, 16, &[at, times])]);
            }
            let mut facts = Facts::default();
            let mut told = vec![];
            for at in 0..4 {
                let one = all[random(all.len())];
                let number = terms.number([0, 1, 5, 12, 13, 200, 0xfff0][random(7)], 16);
                let other = if random(3) == 0 { all[random(all.len())] } else { number };
                let (one, other) = if random(2) == 0 { (one, other) } else { (other, one) };
                let op = [Op::LessU, Op::LessS, Op::Eq][random(3)];
                let mut fact = terms.make(op, 1, &[one, other]);
                if random(2) == 0 || op == Op::Eq && random(3) > 0 {
                    fact = terms.not(fact);
                }
                let holds = |terms: &Terms, fact: Term, a: u128, b: u128| terms.evaluate(fact, &|var| [a, b][var as usize], &mut FxHashMap::default()) == 1;
                let left: Vec<(u128, u128)> = (0..256).flat_map(|a| (0..=most).step_by(most as usize / 25 + 1).map(move |b| (a, b))).filter(|&(a, b)| told.iter().all(|&one| holds(&terms, one, a, b))).collect();
                if at == 3 {
                    for &one in &all {
                        let range = facts.range(&mut terms, one);
                        let is_inside = |value: u128| (range.low..=range.high).contains(&value) && (range.low_s..=range.high_s).contains(&signed(value, 16));
                        assert!(left.iter().step_by(23).all(|&(a, b)| is_inside(terms.evaluate(one, &|var| [a, b][var as usize], &mut FxHashMap::default()))), "too narrow");
                    }
                    match facts.decide(&mut terms, fact) {
                        Some(said) => {
                            decided += 1;
                            assert!(left.iter().all(|&(a, b)| holds(&terms, fact, a, b) == said), "decided wrongly");
                        }
                        None => match facts.can_be(&mut terms, fact, false) {
                            Found::No => {
                                no += 1;
                                assert!(!left.iter().any(|&(a, b)| holds(&terms, fact, a, b)), "it can be");
                            }
                            Found::Yes(values) => {
                                yes += 1;
                                let value = |var: u32| values.get(&var).copied().unwrap_or(0);
                                assert!(told.iter().chain([&fact]).all(|&one| holds(&terms, one, value(0), value(1))), "a wrong example");
                            }
                            Found::Unknown => {}
                        },
                    }
                    break;
                }
                told.push(fact);
                if !facts.add(&mut terms, fact) {
                    assert!(!left.iter().any(|&(a, b)| holds(&terms, fact, a, b)), "said that it's impossible");
                    break;
                }
            }
        }
        assert!(yes > 7 && no + decided > 5, "{yes} {no} {decided}");
    }
}
