//! Which parts of an expression have no order, as the text shows it: the inputs of a call, both sides of `+` or `=`, the parts of `{ .. }`. The
//! compiler says at which word each step stands, so this also finds what leaves no value behind: `f(n = 5, g())`, `f((g(), 1), h())`.

use super::source::{Is, Token, tokens};
use std::ops::Range;

/// The words and signs of a file.
pub struct Tokens<'a> {
    all: Vec<Token<'a>>,
    /// For each of them, how far from the beginning of its line it stands.
    columns: Vec<u32>,
    /// For each opening bracket: where it closes.
    shut: Vec<usize>,
    /// The bracket around each of them.
    around: Vec<Option<usize>>,
    /// Which brackets have statements in them, and not the parts of something.
    bodies: Vec<bool>,
    deepest: usize,
    /// A round or square bracket opens or closes somewhere else.
    is_torn: bool,
}

/// Has a comma an order there?
#[derive(Clone, Copy, PartialEq)]
enum Comma {
    /// `a(), b()`
    Orders,
    /// `f(a(), b())` and `{a(), b()}`
    Parts,
}

/// Something that happens at a word.
pub struct Op<T> {
    pub token: usize,
    pub is_store: bool,
    pub about: T,
}

/// clang takes no more brackets in each other than that, so nothing that's deeper ever gets compiled.
const DEEPEST: usize = 256;

/// Behind these, a bracket holds no inputs.
const NO_CALLS: [&str; 9] = ["return", "if", "while", "for", "switch", "case", "sizeof", "else", "do"];

impl<'a> Tokens<'a> {
    pub fn of(text: &'a str) -> Tokens<'a> {
        // `open`: the innermost bracket here. What's `around` it is the next one. Of a part with `#else`, each branch begins with the same open brackets
        let (mut all, mut columns, mut shut, mut around, mut deep, mut open, mut before) = (vec![], vec![], vec![], vec![], vec![], None::<usize>, vec![]);
        let (begin, mut line, mut line_at, mut deepest, mut is_torn) = (text.as_ptr() as usize, 1, 0, 0, false);
        for one in tokens(text) {
            match one.is {
                Is::Comment => continue,
                Is::Directive => {
                    match one.text[1..].trim_start() {
                        word if word.starts_with("if") => before.push(open),
                        word if word.starts_with("endif") => _ = before.pop(),
                        word if word.starts_with("el") => open = before.last().copied().flatten(),
                        _ => {}
                    }
                    continue;
                }
                _ => {}
            }
            let at = one.text.as_ptr() as usize - begin;
            if one.line != line {
                (line, line_at) = (one.line, text[..at].rfind('\n').map_or(0, |one| one + 1));
            }
            around.push(open);
            deep.push(open.map_or(1, |one| deep[one] + 1));
            match one.text {
                "(" | "[" | "{" => {
                    open = Some(all.len());
                    deepest = deepest.max(deep[all.len()]);
                }
                ")" | "]" | "}" => {
                    let opens = open.map_or("{", |one| all.get(one).map_or("", |one: &Token| one.text));
                    is_torn |= !matches!((opens, one.text), ("(", ")") | ("[", "]") | ("{", "}"));
                    if let Some(from) = open {
                        shut[from] = all.len();
                        open = around[from];
                    }
                }
                _ => {}
            }
            columns.push((at - line_at) as u32);
            shut.push(usize::MAX);
            all.push(one);
        }
        let end = all.len();
        is_torn |= shut.iter().zip(&all).any(|(shut, one)| *shut == usize::MAX && matches!(one.text, "(" | "["));
        shut.iter_mut().for_each(|one| *one = (*one).min(end));
        let mut tokens = Tokens { all, columns, shut, around, bodies: vec![false; end], deepest, is_torn };
        // The inner ones first. `later`: is there a statement from here on, up to the end of the text? That's for brackets that nobody closes
        let mut later = vec![false; end + 1];
        for at in (0..end).rev() {
            let is_one = |tokens: &Tokens, at: usize| tokens.text(at) == ";" || tokens.text(at) == "{" && tokens.bodies[at];
            let inside = at + 1..tokens.shut[at];
            tokens.bodies[at] = matches!(tokens.text(at), "(" | "[" | "{") && if inside.end == end { later[at + 1] } else { tokens.top(inside).iter().any(|&one| is_one(&tokens, one)) };
            later[at] = is_one(&tokens, at) || later[if tokens.shut[at] < end { tokens.shut[at] + 1 } else { at + 1 }];
        }
        tokens
    }

    /// The word that begins at this place. Columns begin with 1. None: this isn't the text that the compiler has seen there. `#line 5 "parser.y"` does that.
    pub fn find(&self, line: u32, column: u32) -> Option<usize> {
        let (mut low, mut high) = (0, self.all.len());
        while low < high {
            let middle = (low + high) / 2;
            if (self.all[middle].line, self.columns[middle] + 1) < (line, column) { low = middle + 1 } else { high = middle }
        }
        Some(low).filter(|&one| low < self.all.len() && (self.all[one].line, self.columns[one] + 1) == (line, column))
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    fn text(&self, at: usize) -> &'a str {
        self.all.get(at).map_or("", |one| one.text)
    }

    pub fn word(&self, at: usize) -> Option<&'a str> {
        self.all.get(at).filter(|one| one.is == Is::Word).map(|one| one.text)
    }

    /// Do these two stand right behind each other, as in `&&`?
    fn is_pair(&self, at: usize, text: &str) -> bool {
        let (one, two) = (self.text(at), self.text(at + 1));
        one.len() == 1 && two.len() == 1 && text.starts_with(one) && text.ends_with(two) && one.as_ptr() as usize + 1 == two.as_ptr() as usize
    }

    /// Where the sign begins that ends with this `=`, if that sets something: `=`, `+=`, `<<=`, and not `==` or `<=`.
    fn sets(&self, at: usize) -> Option<usize> {
        if self.text(at) != "=" || self.is_pair(at, "==") {
            return None;
        }
        let Some(before) = at.checked_sub(1).filter(|&one| self.text(one).len() == 1 && self.is_pair(one, &format!("{}=", self.text(one)))) else { return Some(at) };
        match self.text(before) {
            "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" => Some(before),
            "<" | ">" => before.checked_sub(1).filter(|&one| self.is_pair(one, "<<") || self.is_pair(one, ">>")),
            "=" | "!" => None,
            _ => Some(at),
        }
    }

    /// The words of a part that stand in no bracket of their own there, and the opening brackets.
    fn top(&self, part: Range<usize>) -> Vec<usize> {
        let (mut found, mut at) = (vec![], part.start);
        while at < part.end {
            found.push(at);
            at = if self.shut[at] < part.end { self.shut[at] + 1 } else { at + 1 };
        }
        found
    }

    /// Does something in here leave no value behind, so that only the text shows it? `(a(), 1)`, `({ a(); })`, `(n = 1)`, `{a(), b()}`
    pub fn is_quiet(&self, part: Range<usize>) -> bool {
        part.clone().any(|at| {
            let is_inside = |one: &str| part.start < at && self.text(at) == one;
            let is_group = self.text(at) == "(" && (at == part.start || !self.has_inputs(at)) && self.shut[at] < part.end;
            is_group && self.top(at + 1..self.shut[at]).iter().any(|&one| self.text(one) == ",") || is_inside("{") || self.sets(at).is_some()
        })
    }

    /// Do two parts of this macro have no order, and one of them leaves no value behind? `hides`: other macros that do.
    pub fn mixes(&self, hides: &dyn Fn(&str) -> bool) -> bool {
        if self.deepest > DEEPEST || self.is_torn {
            return true;
        }
        let ops: Vec<Op<()>> = (0..self.len()).filter(|&at| self.word(at).is_some()).map(|token| Op { token, is_store: true, about: () }).collect();
        let mut is_found = false;
        self.block(0..self.len(), &ops, &mut |a, b| {
            let is_odd = |one: &Side<()>| self.is_quiet(one.part.clone()) || one.ops.iter().any(|one| self.word(one.token).is_some_and(hides));
            is_found |= !is_found && (is_odd(a) || is_odd(b));
        });
        is_found
    }

    /// Does this function get declared here (`void exit(int);`, `int (close)(int);`, `DECLARE(exit)`)? And does that say what it gets, or is it only
    /// `char *getenv();`?
    pub fn declares(&self, name: &str) -> Option<bool> {
        let is_inside = |at: usize| self.outwards(at).skip(1).any(|one| self.text(one) == "{" && !(one > 0 && self.all[one - 1].is == Is::Value));
        let says_nothing = |at: usize| [at + 1, at + 2].iter().any(|&one| self.text(one) == "(" && self.shut[one] == one + 1);
        let all = (0..self.len()).filter(|&at| self.word(at) == Some(name) && matches!(self.text(at + 1), "(" | ")" | ",") && !is_inside(at) && !self.is_an_input(at));
        all.map(|at| !says_nothing(at)).reduce(|one, other| one | other)
    }

    /// Is this only what a function calls its own input: `int f(int exit)`, `int f(a, exit)`, `void (*f)(int exit)`? `int (exit)(int)` and `DECLARE(exit)` are none.
    fn is_an_input(&self, at: usize) -> bool {
        self.outwards(at).skip(1).filter(|&open| self.text(open) == "(" && open > 0).any(|open| {
            let is_grouped = matches!(self.text(open + 1), "*" | "(" | "^") || open + 1 == at && self.text(at + 1) == ")" && self.text(at + 2) == "(";
            // What stands in front of it has a type of its own, or is an address of a function
            let has_type = || open > 1 && (self.text(open - 2) == "*" || self.word(open - 2).is_some_and(|one| !matches!(one, "extern" | "static" | "inline" | "typedef")));
            !is_grouped && (self.text(open - 1) == ")" || self.word(open - 1).is_some() && has_type())
        })
    }

    /// `extern inline int days(int month);`
    pub fn has_extern(&self, name: &str) -> bool {
        let begin = |at: usize| (0..at).rev().find(|&one| matches!(self.text(one), ";" | "}")).map_or(0, |one| one + 1);
        (0..self.len()).any(|at| self.word(at) == Some(name) && (begin(at)..at).any(|one| self.text(one) == "extern"))
    }

    /// `extern char *optarg;`, `int optind = 1;`
    pub fn has_variable(&self, name: &str) -> bool {
        let is_named = |at: usize| at > 0 && matches!(self.text(at + 1), ";" | "," | "=" | "[") && !matches!(self.text(at - 1), "&" | "=" | "(" | "{");
        (0..self.len()).any(|at| self.word(at) == Some(name) && is_named(at) && self.outwards(at).skip(1).all(|one| self.text(one) != "{"))
    }

    /// What's behind the name of a macro, if it gets something.
    pub fn inputs(&self, name: usize) -> Range<usize> {
        if self.text(name + 1) == "(" { name + 2..self.shut[name + 1].max(name + 2) } else { name..name }
    }

    /// `f(`, `(*f)(`, `f[1](`
    fn has_inputs(&self, open: usize) -> bool {
        let Some(before) = open.checked_sub(1) else { return false };
        self.word(before).is_some_and(|one| !NO_CALLS.contains(&one)) || matches!(self.text(before), ")" | "]")
    }

    /// Finds all pairs of parts without an order. `ops`: what one function does, sorted by its places.
    pub fn sides<T>(&self, ops: &[Op<T>], found: &mut dyn FnMut(&[&Op<T>], &[&Op<T>])) {
        let (Some(first), Some(last)) = (ops.first(), ops.last()) else { return };
        if self.deepest > DEEPEST {
            return halves(&ops.iter().collect::<Vec<_>>(), found);
        }
        // The function's own brackets: the outermost ones around all of it, apart from `extern "C" {`
        let is_around = |at: &usize| self.text(*at) == "{" && self.shut[*at] > last.token && !(*at > 0 && self.all[*at - 1].is == Is::Value);
        if let Some(at) = self.outwards(first.token).skip(1).filter(is_around).last() {
            self.block(at + 1..self.shut[at], ops, &mut |a, b| found(&a.ops, &b.ops));
        }
    }

    /// The block that `(int[]){1, 2}` lives in, if this stands in one.
    pub fn block_of_literal(&self, at: usize) -> Option<Range<usize>> {
        let is_literal = |open: usize| {
            let from = (0..open).rev().take(100).find(|&one| self.shut[one] == open - 1);
            let is_type = |from: usize| from == 0 || !self.has_inputs(from) && !matches!(self.text(from - 1), "if" | "while" | "for" | "switch");
            self.text(open) == "{" && !self.is_body(open) && from.is_some_and(is_type)
        };
        let is_block = |open: usize| self.text(open) == "{" && self.is_body(open);
        // Another one can stand around it, and lives as long
        let open = if self.text(at) == "(" && is_literal(self.shut[at] + 1) { at } else { self.outwards(at).take_while(|&one| !is_block(one)).filter(|&one| is_literal(one)).last()? };
        let body = self.outwards(open).skip(1).find(|&one| is_block(one))?;
        Some(self.innermost(body + 1..self.shut[body], open))
    }

    /// This one and the brackets around it.
    fn outwards(&self, at: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(at), |one| self.around[*one])
    }

    /// C has a block around each `if` and each loop, and around what belongs to it, also without brackets.
    fn innermost(&self, part: Range<usize>, token: usize) -> Range<usize> {
        let mut at = part.start;
        while at < part.end {
            let end = self.statement(at);
            if token < end {
                let mut from = at;
                while from < end {
                    match self.text(from) {
                        "if" | "while" | "for" | "switch" if self.text(from + 1) == "(" => from = self.shut[from + 1] + 1,
                        "do" | "else" => from += 1,
                        _ if from == at => return part,
                        _ => return at..end,
                    }
                    if token < from {
                        return at..end;
                    }
                    let to = self.statement(from);
                    if token < to {
                        return self.innermost(from..to, token);
                    }
                    from = to;
                }
                return at..end;
            }
            at = end.max(at + 1);
        }
        part
    }

    /// Where the statement ends that begins here.
    fn statement(&self, at: usize) -> usize {
        let head = |at: usize| if self.text(at + 1) == "(" { self.shut[at + 1].saturating_add(1).min(self.len()) } else { at + 1 };
        match self.text(at) {
            "" => self.len(),
            "{" => (self.shut[at] + 1).min(self.len()),
            "if" => {
                let end = self.statement(head(at));
                if self.text(end) == "else" { self.statement(end + 1) } else { end }
            }
            "while" | "for" | "switch" => self.statement(head(at)),
            "do" => {
                let end = self.statement(at + 1);
                if self.text(end) == "while" { (head(end) + 1).min(self.len()) } else { end }
            }
            _ if self.word(at).is_some() && self.text(at + 1) == ":" => at + 2,
            word => {
                let mut end = at;
                while end < self.len() && self.text(end) != ";" && !(word == "case" && self.text(end) == ":") {
                    if self.text(end) == "{" && self.is_body(end) {
                        return (self.shut[end] + 1).min(self.len());
                    }
                    end = if self.shut[end] < self.len() { self.shut[end] + 1 } else { end + 1 };
                }
                (end + 1).min(self.len())
            }
        }
    }

    fn block<T>(&self, part: Range<usize>, ops: &[Op<T>], found: &mut dyn FnMut(&Side<T>, &Side<T>)) {
        if within(ops, &part).len() < 2 {
            return;
        }
        let mut at = part.start;
        while at < part.end {
            match self.text(at) {
                "{" => {
                    self.block(at + 1..self.shut[at].min(part.end), ops, found);
                    at = self.shut[at] + 1;
                }
                ";" | "else" | "do" => at += 1,
                "if" | "while" | "for" | "switch" if self.text(at + 1) == "(" => {
                    self.block(at + 2..self.shut[at + 1].min(part.end), ops, found);
                    at = self.shut[at + 1] + 1;
                }
                _ => {
                    let mut end = at;
                    while end < part.end && self.text(end) != ";" {
                        let is_body = self.text(end) == "{" && self.is_body(end);
                        end = if self.shut[end] < part.end { self.shut[end] + 1 } else { end + 1 };
                        if is_body {
                            break;
                        }
                    }
                    self.expression(at..end, Comma::Orders, ops, found);
                    at = end;
                }
            }
        }
    }

    /// Statements stand between these, and not the parts of something.
    fn is_body(&self, open: usize) -> bool {
        self.bodies.get(open).is_some_and(|one| *one)
    }

    fn expression<T>(&self, part: Range<usize>, comma: Comma, ops: &[Op<T>], found: &mut dyn FnMut(&Side<T>, &Side<T>)) {
        if within(ops, &part).len() < 2 {
            return;
        }
        let top = self.top(part.clone());
        // At these signs, it falls into parts
        let cut = |by: &dyn Fn(usize) -> Option<usize>| {
            let (mut parts, mut from) = (vec![], part.start);
            for (at, long) in top.iter().filter_map(|&at| Some((at, by(at)?))) {
                parts.push(from..at);
                from = at + long;
            }
            parts.push(from..part.end);
            parts
        };
        let commas = cut(&|at| (self.text(at) == ",").then_some(1));
        if commas.len() > 1 {
            if comma == Comma::Parts {
                apart(ops, &commas, found);
            }
            return commas.into_iter().for_each(|one| self.expression(one, Comma::Orders, ops, found));
        }
        // What binds the least counts first, from the left
        let asks = top.iter().find(|&&at| self.text(at) == "?").copied().unwrap_or(part.end);
        let labels = cut(&|at| (self.text(at) == ":" && at < asks).then_some(1));
        if labels.len() > 1 {
            return labels.into_iter().for_each(|one| self.expression(one, Comma::Orders, ops, found));
        }
        let (mut sides, mut from) = (vec![], part.start);
        for (begin, sign) in top.iter().take_while(|one| **one < asks).filter_map(|&at| Some((self.sets(at)?, at))) {
            sides.push(from..begin.max(from));
            from = sign + 1;
        }
        if !sides.is_empty() {
            sides.push(from..part.end);
            // In `int x = f();`, `x` gets its value at its name, and that's not a part of the left side
            let is_name = |one: &&Op<T>| one.is_store && self.word(one.token).is_some() && top.binary_search(&one.token).is_ok();
            let mut put = |left: &[Range<usize>], right: Range<usize>| {
                let (mut left, right) = (Side::of(ops, left), Side::of(ops, &[right]));
                left.ops.retain(|one| !is_name(one));
                if !left.ops.is_empty() && !right.ops.is_empty() {
                    found(&left, &right);
                }
            };
            halves(&sides, &mut |a, b| {
                let ([near @ .., last], [first, ..], Some(end)) = (a, b, b.last()) else { return };
                put(a, first.start..end.end);
                // In `a() = b() = c()`, what the second `=` writes has no order towards `a()`, but it comes behind `b()`
                put(near, last.end..first.start);
            });
            return sides.into_iter().for_each(|one| self.expression(one, Comma::Orders, ops, found));
        }
        for parts in [
            cut(&|at| matches!(self.text(at), "?" | ":").then_some(1)),
            cut(&|at| self.is_pair(at, "||").then_some(2)),
            cut(&|at| self.is_pair(at, "&&").then_some(2)),
        ] {
            if parts.len() > 1 {
                return parts.into_iter().for_each(|one| self.expression(one, Comma::Orders, ops, found));
            }
        }
        let is_value = |at: usize| self.all[at].is != Is::Sign && !NO_CALLS.contains(&self.text(at)) || matches!(self.text(at), ")" | "]" | "}");
        let is_sign = |at: usize| at > part.start && is_value(at - 1) && matches!(self.text(at), "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<" | ">" | "=" | "!");
        apart(ops, &cut(&|at| is_sign(at).then_some(1)), found);
        for at in top.into_iter().filter(|&at| self.shut[at] < part.end) {
            let inside = at + 1..self.shut[at];
            match self.text(at) {
                "(" if self.text(at + 1) == "{" => self.block(inside, ops, found),
                "{" if self.is_body(at) => self.block(inside, ops, found),
                "(" if !self.has_inputs(at) => self.expression(inside, Comma::Orders, ops, found),
                "[" => self.expression(inside, Comma::Orders, ops, found),
                _ => self.expression(inside, Comma::Parts, ops, found),
            }
        }
    }
}

/// Parts that stand behind each other, and what happens in them.
struct Side<'a, T> {
    part: Range<usize>,
    ops: Vec<&'a Op<T>>,
}

impl<'a, T> Side<'a, T> {
    fn of(ops: &'a [Op<T>], parts: &[Range<usize>]) -> Self {
        let part = parts.first().map_or(0, |one| one.start)..parts.last().map_or(0, |one| one.end);
        Side { part, ops: parts.iter().flat_map(|one| within(ops, one)).collect() }
    }
}

fn within<'a, T>(ops: &'a [Op<T>], part: &Range<usize>) -> &'a [Op<T>] {
    let from = ops.partition_point(|one| one.token < part.start);
    &ops[from..ops.partition_point(|one| one.token < part.end).max(from)]
}

/// None of these parts has an order towards the others.
fn apart<T>(ops: &[Op<T>], parts: &[Range<usize>], found: &mut dyn FnMut(&Side<T>, &Side<T>)) {
    let parts: Vec<Range<usize>> = parts.iter().filter(|one| !within(ops, one).is_empty()).cloned().collect();
    halves(&parts, &mut |a, b| found(&Side::of(ops, a), &Side::of(ops, b)));
}

/// Each two of them lie on different sides once. Each one against all before it would say the same, and take far too long with many.
pub fn halves<T>(all: &[T], found: &mut dyn FnMut(&[T], &[T])) {
    if all.len() > 1 {
        let (a, b) = all.split_at(all.len() / 2);
        found(a, b);
        halves(a, found);
        halves(b, found);
    }
}

#[test]
fn what_has_no_order() {
    // Each word with a capital letter does something. Which pairs are there?
    let pairs = |text: &str| {
        let tokens = Tokens::of(text);
        let ops: Vec<Op<&str>> = (0..tokens.len()).filter_map(|at| tokens.word(at).filter(|one| one.starts_with(char::is_uppercase)).map(|about| Op { token: at, is_store: false, about })).collect();
        let mut all = vec![];
        tokens.sides(&ops, &mut |a, b| all.extend(a.iter().flat_map(|a| b.iter().map(move |b| format!("{}{}", a.about, b.about)))));
        all.sort();
        all.join(" ")
    };
    let of = |text: &str| pairs(&format!("int f(int x) {{ {text} }}"));
    assert_eq!(of("f(A(), B());"), "AB");
    assert_eq!(of("f((A(), B()), C());"), "AC BC");
    assert_eq!(of("return A() + B() * C();"), "AB AC BC");
    assert_eq!(of("return A() && B() || C() ? D() : E();"), "");
    assert_eq!(of("return f(A() && B(), C());"), "AC BC");
    assert_eq!(of("A[B()] = C(); D();"), "AC BC");
    assert_eq!(of("x += A(); x <<= B(); if (A() == B()) C(); else D();"), "AB");
    assert_eq!(of("x = A() <= B(); x = A() != B();"), "AB AB");
    assert_eq!(of("int a = A(), b = B(); for (A(); B(); C()) D(); while (A()) B();"), "");
    assert_eq!(of("int a[] = {A(), B()}; struct s z = {.a = A(), .b = {B()}};"), "AB AB");
    assert_eq!(of("f(({ A(); B(); }), C());"), "AC BC");
    assert_eq!(of("each(x) { A(); B(); } C(); switch (A()) { case 1: B(); break; default: C(); }"), "");
    assert_eq!(of("x = A ? B : C; x = (int)A + -B; (A(), B()); return (A(), B());"), "AB");
    assert_eq!(of("p->n = A(); f(A())(B()); g(x, f(B(), C()));"), "BC");
    // `S` is the sign in front of it: here it does something, too
    assert_eq!(of("A() = B() = C();"), "AB AC BC");
    assert_eq!(pairs("extern \"C\" { int f(void) { return A() + B(); } }\n#if x\nint g(void) {\n#else\nint g(int y) {\n#endif\nreturn 1; }"), "AB");
    let is_quiet = |text: &str| Tokens::of(text).is_quiet(0..Tokens::of(text).len());
    let mixes = |text: &str| Tokens::of(text).mixes(&|_| false);
    assert!(!mixes("do { int old_ = (a); (a) = (b); (b) = old_; } while (0)") && mixes("(a) + (n = 1)") && mixes("(a) = (b(), 1)") && mixes("(n = 1) + a") && mixes("(a() + ({ b(); 1; }))") && mixes("({ b(); 1; }) * a()") && !mixes("f((a), (b))") && mixes("a, b)") && mixes("f(a") && !mixes("do { a = b;") && !mixes("} while (0)"));
    assert!(is_quiet("((a(), 1) + 2)") && is_quiet("({ a; })") && is_quiet("(n = 1)") && !is_quiet("((a) > (b) ? (a) : f(b, 1))"));
}

#[test]
fn who_declares_it() {
    for (text, right) in [
        ("void exit(int);", Some(true)), ("int a(void), exit(int);", Some(true)), ("void (exit)(int);", Some(true)), ("DECLARE(exit)", Some(true)), ("extern \"C\" { void exit(int); }", Some(true)),
        ("void exit(int) {}", Some(true)), ("void exit(void);", Some(true)), ("void exit();", Some(false)), ("void (exit)();", Some(false)), ("void exit(); void exit(int);", Some(true)),
        ("void f(void) { exit(1); }", None), ("void (*leave)(int) = exit;", None), ("struct s all[] = {{exit}, {exit}};", None), ("#define STOP exit(1)\n", None), ("// exit(1)\nint a;", None), ("void my_exit(int);", None),
        ("int f(int exit);", None), ("int f(int exit, int abort) { return exit + abort; }", None), ("static int f(int a, void (*exit)(int));", None), ("int f(int a, int exit(int));", None), ("int f(a, exit) int a, exit; {}", None),
        ("typedef void (*stop)(int exit);", None), ("char *f(int exit); void exit(int);", Some(true)), ("unsigned int (exit)(int);", Some(true)), ("extern DECLARE(int, exit, (int));", Some(true)), ("void (*exit(int a))(int);", Some(true)),
    ] {
        assert_eq!(Tokens::of(text).declares("exit"), right, "{text}");
    }
}

#[test]
fn only_where_a_word_begins() {
    let tokens = Tokens::of("int n;\n  n = 15; // n\n");
    let at = |line, column| tokens.find(line, column).map(|one| tokens.text(one));
    assert_eq!([at(1, 1), at(1, 5), at(2, 3), at(2, 5), at(2, 7), at(2, 9)], [Some("int"), Some("n"), Some("n"), Some("="), Some("15"), Some(";")]);
    assert_eq!([at(0, 0), at(1, 0), at(1, 2), at(1, 7), at(2, 1), at(2, 8), at(2, 14), at(3, 1), at(9, 1)], [None; 9]);
}

#[test]
fn how_long_a_literal_lives() {
    // The block of the first `(X){`
    let of = |text: &str| {
        let all = format!("int f(int x) {{ {text} }}");
        let tokens = Tokens::of(&all);
        let at = (0..tokens.len()).find(|&one| tokens.word(one) == Some("X")).unwrap_or_default();
        tokens.block_of_literal(at + 2).map(|one| one.map(|one| tokens.text(one)).collect::<Vec<_>>().join(" "))
    };
    assert_eq!(of("a; { p = &(X){1}; b; } c;").as_deref(), Some("p = & ( X ) { 1 } ; b ;"));
    assert_eq!(of("if (a) p = &(X){{1}, 2}; else b; c;").as_deref(), Some("p = & ( X ) { { 1 } , 2 } ;"));
    assert_eq!(of("if (a) b; else if (c) d; else p = (X){1}; c;").as_deref(), Some("p = ( X ) { 1 } ;"));
    assert_eq!(of("for (p = (X){1}; a; b) { c; } d;").as_deref(), Some("for ( p = ( X ) { 1 } ; a ; b ) { c ; }"));
    assert_eq!(of("a; do p = f((X){1}); while (b); c;").as_deref(), Some("p = f ( ( X ) { 1 } ) ;"));
    assert_eq!(of("q = ({ p = (X){1}; a; }); c;").as_deref(), Some("p = ( X ) { 1 } ; a ;"));
    assert_eq!(of("switch (a) { case 1: p = (X){1}; b; } c;").as_deref(), Some("case 1 : p = ( X ) { 1 } ; b ;"));
    assert_eq!(of("p = &(struct y){1, (X){2}}; b;").as_deref(), Some("p = & ( struct y ) { 1 , ( X ) { 2 } } ; b ;"));
    assert_eq!(of("if (X) { p = 1; }"), None);
}
