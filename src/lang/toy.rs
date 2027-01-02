//! A made-up language, so that the border can be tried without a compiler. Each function is one line:
//!
//! ```text
//! fn days(month: number 1..12) -> 28..31 = if month == 2 then 28 else 31
//! fn half(n: number if (n % 2 == 0)) uses nothing = n / 2
//! fn asks(by: code) = by(3) + clock()
//! ```
//!
//! `number` is a whole number with 32 bits and no sign, and a sum that's too big crashes. A `text` has a `length`, and `name[0]` is its first letter.
//! `keep table = new(5)` runs once at the start, and any function can read `table`. `do keep table = 6 then 0` writes something else there.
//! `fn from() -> box = table` gives a box, and has to stand above whoever calls it.
//! A `box` has a number in it that everybody can change who has the box: `new(5)`, `get(b)`, `do set(b, 6) then get(b)`, `same(a, b)`.
//! It's also the example in ADAPTERS.md: `reader` below writes the inner form, and `look` hands everything over.

use super::*;
use crate::core::form::{Access, Big, Block, BlockId, Compare, End, Function, Global, Input, Jump, Kind, Math, Part, Place, Reg, Shown, Step, Thrown, Turn, Type, TypeId, Val, What, Who};

#[expect(dead_code, reason = "a language only for the tests, which hand its texts over by themselves, and the example in ADAPTERS.md")]
pub struct Toy;

impl Language for Toy {
    fn has(&self, file: &Path) -> bool {
        file.extension().is_some_and(|one| one == "toy")
    }

    fn is_in(&self, folder: &Path) -> bool {
        folder.join("main.toy").is_file()
    }

    fn project_of(&self, _: &Path) -> Option<PathBuf> {
        None // each file stands alone
    }

    fn notation(&self) -> plain::Notation {
        plain::Notation { comment: ("/*", "*/"), is_nested: false, texts: &[("\"", plain::Inside::OneLine)], has_primes: false, goes_on: false }
    }

    fn open(&self, root: &Path, _kept: &Path) -> Box<dyn Project> {
        Box::new(ToyProject(root.into()))
    }
}

#[expect(dead_code, reason = "a language only for the tests, which hand its texts over by themselves, and the example in ADAPTERS.md")]
struct ToyProject(PathBuf);

impl Project for ToyProject {
    fn look(&mut self, _named: &[PathBuf], _changed: &[PathBuf]) -> Look {
        let file = if self.0.is_dir() { self.0.join("main.toy") } else { self.0.clone() };
        look("main.toy", &std::fs::read_to_string(file).unwrap_or_default())
    }
}

/// What the language's own library does. Whatever isn't in here is open.
fn library() -> FxHashMap<Text, Outside> {
    let one = |name: &str, needs: &str, calls_handed, does| (name.into(), Outside { needs: Needs::word(needs).unwrap_or_default(), calls: if calls_handed { Calls::Now } else { Calls::Nobody }, does, ..Outside::quiet() });
    [one("clock", "clock", false, Does::Answers), one("print", "prints", false, Does::Nothing), one("crash", "", false, Does::Crashes), one("each", "", true, Does::Anything), one("tries", "", true, Does::Answers), one("shows", "", true, Does::Nothing)].into_iter().collect()
}

pub fn look(file: &str, source: &str) -> Look {
    let mut look = Look { outside: Arc::new(library()), ..Look::default() };
    let mut unit = Unit { files: vec![file.into()], ..Unit::default() };
    let mut words = vec![];
    let mut kept = vec![];
    for (line, text) in std::iter::zip(1.., source.lines()).filter(|one| !one.1.trim().is_empty()) {
        let mut reader = Reader { tokens: tokens(text), at: 0, line, unit: &mut unit, names: vec![], count: 0, blocks: vec![], now: BlockId::new(0), new: vec![], kept: &mut kept };
        match if reader.eat("keep") { reader.keep(file) } else { reader.function(file) } {
            Ok(listed) => look.functions.push(listed),
            // Nobody may think that this line is fine
            Err(what) => look.troubles.push(Trouble { file: file.into(), line, what, is_note: false }),
        }
        // not `fn` and the name behind it
        words.extend(tokens(text).into_iter().skip(2).filter(|one| one.starts_with(char::is_alphabetic)).map(|one| (one.into(), line)));
    }
    look.sources.push(Arc::new(Source { file: file.into(), words, left_out: vec![] }));
    look.units.push(Arc::new(unit));
    look
}

fn tokens(text: &str) -> Vec<&str> {
    let (mut found, mut rest) = (vec![], text.trim_start());
    while let Some(first) = rest.chars().next() {
        let is_word = |one: char| one.is_alphanumeric();
        let end = if is_word(first) { rest.find(|one| !is_word(one)).unwrap_or(rest.len()) } else if ["..", "->", "=="].iter().any(|one| rest.starts_with(one)) { 2 } else { first.len_utf8() };
        found.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    found
}

/// Reads one line and writes a function of the inner form.
struct Reader<'a> {
    tokens: Vec<&'a str>,
    at: usize,
    line: u32,
    unit: &'a mut Unit,
    /// The inputs: name, type, and the first register.
    names: Vec<(&'a str, &'a str, Reg)>,
    count: u32,
    blocks: Vec<Block>,
    now: BlockId,
    /// The boxes that this function makes.
    new: Vec<Val>,
    /// What gets written at the start, and what kind of value that is.
    kept: &'a mut Vec<(String, Kind)>,
}

const NUMBER: Kind = Kind::Num(32);

impl<'a> Reader<'a> {
    fn next(&mut self) -> &'a str {
        self.at += 1;
        self.tokens.get(self.at - 1).copied().unwrap_or("")
    }

    fn eat(&mut self, what: &str) -> bool {
        let is = self.tokens.get(self.at) == Some(&what);
        self.at += is as usize;
        is
    }

    fn need(&mut self, what: &str) -> Result<(), String> {
        if self.eat(what) { Ok(()) } else { Err(format!("there should be a `{what}` in front of `{}`", self.tokens[self.at.min(self.tokens.len())..].join(" "))) }
    }

    /// A global, and a function that fills it at the start. In the list, it's a value that gets set by code.
    fn keep(&mut self, file: &str) -> Result<Listed, String> {
        let name = self.next();
        self.need("=")?;
        let at = self.unit.symbol(name);
        let mut kind = NUMBER;
        self.body(&format!("the start of {name}"), true, 32, |one| {
            let val = one.expression()?;
            kind = one.kind_of(&val);
            one.step(What::Store { kind: kind.clone(), val, at: Val::Sym(at, 0), null_crashes: false, is_head: false });
            Ok(Val::Num(0, 32))
        })?;
        let start = self.unit.symbol(&format!("the start of {name}"));
        self.unit.begins.push(start);
        let may_get_code = kind == Kind::Address && self.new.is_empty();
        self.unit.add_global(Global { symbol: at, size: kind.size(), align: 8, parts: vec![], is_constant: false, may_get_code, place: Place { file: 0, line: self.line } });
        self.kept.push((name.into(), kind));
        Ok(Listed { file: file.into(), name: name.into(), is_value: true, first: self.line, last: self.line, bodies: vec![format!("the start of {name}").into()], ..Listed::default() })
    }

    fn kind_of(&self, val: &Val) -> Kind {
        let is_address = matches!(val, Val::Sym(..)) || self.new.contains(val) || self.names.iter().any(|one| matches!(one.1, "code" | "box") && *val == Val::Reg(one.2));
        if is_address { Kind::Address } else { NUMBER }
    }

    /// What was kept at the start.
    fn kept(&mut self, name: &str) -> Option<Val> {
        let kind = self.kept.iter().find(|one| one.0 == name)?.1.clone();
        let (to, at) = (self.register(), self.unit.symbol(name));
        self.step(What::Load { to, kind: kind.clone(), at: Val::Sym(at, 0), null_crashes: false, is_head: false });
        if kind == Kind::Address {
            self.new.push(Val::Reg(to));
        }
        Some(Val::Reg(to))
    }

    fn function(&mut self, file: &str) -> Result<Listed, String> {
        self.need("fn")?;
        let name = self.next();
        let mut listed = Listed { file: file.into(), name: name.into(), first: self.line, last: self.line, bodies: vec![name.into()], ..Listed::default() };
        self.need("(")?;
        // (what it's about, where the expression begins)
        let mut asks: Vec<(On, usize)> = vec![];
        while !self.eat(")") {
            let (input, on) = (self.next(), On::Input(self.names.len()));
            self.need(":")?;
            let kind = self.next();
            self.names.push((input, kind, Reg::after(self.count)));
            self.count += if kind == "text" { 2 } else { 1 };
            self.limit(on, &format!("{input} is"), &mut listed.limits, &mut asks)?;
            self.eat(",");
        }
        let mut bits = 32;
        if self.eat("->") {
            if self.eat("box") {
                bits = 64;
                self.kept.push((format!("{name}()"), Kind::Address));
            } else {
                self.limit(On::Answer, "gives", &mut listed.limits, &mut asks)?;
            }
        }
        if self.eat("uses") {
            let word = self.next();
            let needs = if word == "nothing" { Needs::NOTHING } else { Needs::word(word).ok_or(format!("nobody knows the word `{word}`"))? };
            listed.uses = Some((self.line, needs));
        }
        self.need("=")?;
        // Each `if` behind an input or an arrow becomes a function of its own that says yes or no
        let (count, body) = (self.count, self.at);
        for (number, (on, from)) in asks.into_iter().enumerate() {
            let helper = format!("{name}?{number}");
            (self.at, self.count) = (from, count);
            self.body(&helper, false, 1, |one| {
                if on == On::Answer {
                    // It calls the function that it's about with its own inputs, and `it` is the answer
                    let args = one.same_inputs()?;
                    let who = Who::Known(one.unit.symbol(name));
                    let Val::Reg(answer) = one.call(who, args) else { return Err("an answer has a register".into()) };
                    one.names.push(("it", "number", answer));
                }
                let fits = one.expression();
                one.names.retain(|one| one.0 != "it");
                fits
            })?;
            let what = self.tokens[from..self.at].join(" ");
            listed.limits.push(Limit { line: self.line, on, what: format!("if {what}"), fits: Fits::Asks(helper.as_str().into()) });
        }
        (self.at, self.count) = (body, count);
        self.body(name, true, bits, Self::expression)?;
        if self.at < self.tokens.len() {
            return Err(format!("nobody can read `{}`", self.tokens[self.at..].join(" ")));
        }
        Ok(listed)
    }

    /// `1..12`, or `if (..)`
    fn limit(&mut self, on: On, what: &str, limits: &mut Vec<Limit>, asks: &mut Vec<(On, usize)>) -> Result<(), String> {
        if self.eat("if") {
            asks.push((on, self.at));
            let mut depth = 0;
            loop {
                let one = self.next();
                depth += (one == "(") as i32 - (one == ")") as i32;
                if depth <= 0 {
                    return Ok(());
                }
            }
        }
        if let Some(Ok(low)) = self.tokens.get(self.at).map(|one| one.parse::<i128>()) {
            self.at += 1;
            self.need("..")?;
            let high = self.next().parse::<i128>().map_err(|_| "a range needs two numbers")?;
            limits.push(Limit { line: self.line, on, what: format!("{what} {low}..{high}"), fits: Fits::Ranges(vec![(low, high)]) });
        }
        Ok(())
    }

    // --- the inner form

    /// Writes one function with the inputs that stand in `names`. `value`: what it gives, with so many bits.
    fn body(&mut self, name: &str, is_ours: bool, bits: u8, value: impl FnOnce(&mut Self) -> Result<Val, String>) -> Result<(), String> {
        self.blocks = vec![Block { params: vec![], steps: vec![], end: End::Never }];
        self.now = BlockId::new(0);
        let (mut params, mut inputs) = (vec![], vec![]);
        for (name, kind, first) in self.names.clone() {
            let at = params.len() as u32;
            let (ty, kinds) = self.kind(kind)?;
            // Each register holds what lies so many bytes from the beginning of the value
            inputs.push(Input { name: name.into(), ty, parts: (0..kinds.len()).map(|part| Part::Loaded(at + part as u32, 8 * part as u64)).collect() });
            params.extend(std::iter::zip((first.at()..).map(Reg::new), kinds));
        }
        let given = value(self)?;
        self.end(End::Give(Some(given)));
        let answer = self.add_type(Type::Num { bits, signed: false, only: None, shown: Shown::Number });
        let symbol = self.unit.symbol(name);
        let (blocks, registers) = (std::mem::take(&mut self.blocks), self.count);
        self.unit.add_function(Function { symbol, place: Place { file: 0, line: self.line }, is_ours, params, inputs: Ok(inputs), answer: Some(answer), registers, blocks: blocks.into(), looks: vec![] });
        Ok(())
    }

    /// The same type always gets the same number. That's how the core sees that two addresses can be the same.
    fn add_type(&mut self, ty: Type) -> TypeId {
        let known = self.unit.types.iter().position(|one| *one == ty);
        known.map_or_else(|| self.unit.add_type(ty), TypeId::new)
    }

    fn kind(&mut self, name: &str) -> Result<(TypeId, Vec<Kind>), String> {
        let number = |bits| Type::Num { bits, signed: false, only: None, shown: Shown::Number };
        let (ty, kinds) = match name {
            "number" => (number(32), vec![NUMBER]),
            "text" => {
                let item = self.add_type(number(8));
                (Type::List { size: 16, address_at: 0, count_at: 8, room_at: None, item, is_text: true, access: Access::Fixed }, vec![Kind::Address, Kind::Num(64)])
            }
            "code" => (Type::Code, vec![Kind::Address]),
            "box" => (Type::Address { to: self.add_type(number(32)), may_be_null: false, access: Access::Many }, vec![Kind::Address]),
            // Whatever nobody can describe has a way to be said, and a reason
            "thing" => (Type::Unknown { size: 4, why: "is a thing, and nobody knows what that is".into(), has_code: false }, vec![NUMBER]),
            _ => return Err(format!("there's no type `{name}`")),
        };
        Ok((self.add_type(ty), kinds))
    }

    fn step(&mut self, what: What) {
        let place = Place { file: 0, line: self.line };
        self.blocks[self.now.at()].steps.push(Step { place, what });
    }

    fn end(&mut self, end: End) {
        self.blocks[self.now.at()].end = end;
    }

    fn register(&mut self) -> Reg {
        self.count += 1;
        Reg::after(self.count - 1)
    }

    fn block(&mut self, params: Vec<(Reg, Kind)>) -> BlockId {
        self.blocks.push(Block { params, steps: vec![], end: End::Never });
        BlockId::new(self.blocks.len() - 1)
    }

    fn call(&mut self, who: Who, args: Vec<(Val, Kind)>) -> Val {
        let to = self.register();
        let gives_box = matches!(&who, Who::Known(name) if self.kept.iter().any(|one| one.0 == format!("{}()", self.unit.name(*name))));
        if gives_box {
            self.new.push(Val::Reg(to));
        }
        self.step(What::Call { to: Some(to), kind: if gives_box { Kind::Address } else { NUMBER }, who, args, if_crash: None });
        Val::Reg(to)
    }

    fn same_inputs(&mut self) -> Result<Vec<(Val, Kind)>, String> {
        let mut found = vec![];
        for (_, kind, first) in self.names.clone() {
            found.extend(std::iter::zip((first.at()..).map(Reg::new).map(Val::Reg), self.kind(kind)?.1));
        }
        Ok(found)
    }

    fn expression(&mut self) -> Result<Val, String> {
        if self.eat("do") {
            if self.eat("keep") {
                let name = self.next();
                let at = Val::Sym(self.unit.symbol(name), 0);
                self.need("=")?;
                let val = self.expression()?;
                self.step(What::Store { kind: self.kind_of(&val), val, at, null_crashes: false, is_head: false });
            } else {
                self.expression()?;
            }
            self.need("then")?;
            return self.expression();
        }
        if self.eat("if") {
            let when = self.expression()?;
            self.need("then")?;
            let (yes, no, result) = (self.block(vec![]), self.block(vec![]), self.register());
            let both = self.block(vec![(result, NUMBER)]);
            self.end(End::If { when, yes: Jump { to: yes, with: vec![] }, no: Jump { to: no, with: vec![] } });
            self.now = yes;
            let value = self.expression()?;
            self.end(End::Goto(Jump { to: both, with: vec![value] }));
            self.need("else")?;
            self.now = no;
            let value = self.expression()?;
            self.end(End::Goto(Jump { to: both, with: vec![value] }));
            self.now = both;
            return Ok(Val::Reg(result));
        }
        let a = self.sum()?;
        let op = if self.eat("==") { Compare::Equal } else if self.eat("<") { Compare::LessU } else { return Ok(a) };
        let (b, to) = (self.sum()?, self.register());
        self.step(What::Compare { to, op, bits: 32, a, b });
        Ok(Val::Reg(to))
    }

    fn sum(&mut self) -> Result<Val, String> {
        let mut a = self.product()?;
        while let Some(op) = [("+", Math::Add), ("-", Math::Sub)].into_iter().find(|one| self.eat(one.0)) {
            let b = self.product()?;
            a = self.math(op.1, a, b);
        }
        Ok(a)
    }

    fn product(&mut self) -> Result<Val, String> {
        let mut a = self.atom()?;
        while let Some(op) = [("*", Math::Mul), ("/", Math::DivU), ("%", Math::RemU)].into_iter().find(|one| self.eat(one.0)) {
            let b = self.atom()?;
            a = self.math(op.1, a, b);
        }
        Ok(a)
    }

    fn math(&mut self, op: Math, a: Val, b: Val) -> Val {
        let to = self.register();
        self.step(What::Math { to, op, bits: 32, a, b, big: Big::CrashesU });
        Val::Reg(to)
    }

    fn atom(&mut self) -> Result<Val, String> {
        let word = self.next();
        if let Ok(number) = word.parse::<u32>() {
            return Ok(Val::Num(number as u128, 32));
        }
        if word == "(" {
            let inside = self.expression()?;
            self.need(")")?;
            return Ok(inside);
        }
        let known = self.names.iter().find(|one| one.0 == word).copied();
        if self.eat("[") {
            return self.letter(known.filter(|one| one.1 == "text").ok_or(format!("`{word}` is no text"))?.2);
        }
        if !self.eat("(") {
            if let Some(known) = known {
                return Ok(Val::Reg(known.2));
            }
            return Ok(self.kept(word).unwrap_or_else(|| Val::Sym(self.unit.symbol(word), 0)));
        }
        let mut args = vec![];
        while !self.eat(")") {
            let text = self.names.iter().find(|one| one.1 == "text" && self.tokens.get(self.at) == Some(&one.0)).copied();
            match text {
                Some((.., first)) => {
                    self.at += 1;
                    args.extend([(Val::Reg(first), Kind::Address), (Val::Reg(first + 1), Kind::Num(64))]);
                }
                None => {
                    let val = self.expression()?;
                    let kind = self.kind_of(&val);
                    args.push((val, kind));
                }
            }
            self.eat(",");
        }
        if word == "length" && args.len() == 2 {
            let to = self.register();
            self.step(What::Turn { to, how: Turn::Cut, from: Kind::Num(64), into: NUMBER, a: args[1].0.clone() });
            return Ok(Val::Reg(to));
        }
        match (word, &args[..]) {
            ("new", [(val, _)]) => {
                let to = self.register();
                self.step(What::Room { to, size: Val::Num(4, 64), align: 4, is_local: false, is_zero: false });
                self.step(What::Store { kind: NUMBER, val: val.clone(), at: Val::Reg(to), null_crashes: false, is_head: false });
                self.new.push(Val::Reg(to));
                return Ok(Val::Reg(to));
            }
            ("get", [(at, _)]) => {
                let to = self.register();
                self.step(What::Load { to, kind: NUMBER, at: at.clone(), null_crashes: false, is_head: false });
                return Ok(Val::Reg(to));
            }
            ("set", [(at, _), (val, _)]) => {
                self.step(What::Store { kind: NUMBER, val: val.clone(), at: at.clone(), null_crashes: false, is_head: false });
                return Ok(val.clone());
            }
            ("same", [(a, _), (b, _)]) => {
                let (bit, to) = (self.register(), self.register());
                self.step(What::Compare { to: bit, op: Compare::Equal, bits: 64, a: a.clone(), b: b.clone() });
                self.step(What::Turn { to, how: Turn::WiderU, from: Kind::Num(1), into: NUMBER, a: Val::Reg(bit) });
                return Ok(Val::Reg(to));
            }
            _ => {}
        }
        let who = match known {
            Some((.., reg)) => Who::Value(Val::Reg(reg)),
            None => self.kept(word).map_or_else(|| Who::Known(self.unit.symbol(word)), Who::Value),
        };
        Ok(self.call(who, args))
    }

    /// `name[i]`: crashes behind the end, as a careful language does. The form has nothing for that, so it's written out.
    fn letter(&mut self, first: Reg) -> Result<Val, String> {
        let index = self.sum()?;
        self.need("]")?;
        let (wide, is_in, at, byte, to) = (self.register(), self.register(), self.register(), self.register(), self.register());
        self.step(What::Turn { to: wide, how: Turn::WiderU, from: NUMBER, into: Kind::Num(64), a: index });
        self.step(What::Compare { to: is_in, op: Compare::LessU, bits: 64, a: Val::Reg(wide), b: Val::Reg(first + 1) });
        let (yes, no) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when: Val::Reg(is_in), yes: Jump { to: yes, with: vec![] }, no: Jump { to: no, with: vec![] } });
        self.now = no;
        self.end(End::Crash(Place { file: 0, line: self.line }, Thrown::Plain));
        self.now = yes;
        self.step(What::Move { to: at, from: Val::Reg(first), plus: 0, by: vec![(Val::Reg(wide), 1)], within: 0 });
        self.step(What::Load { to: byte, kind: Kind::Num(8), at: Val::Reg(at), null_crashes: false, is_head: false });
        self.step(What::Turn { to, how: Turn::WiderU, from: Kind::Num(8), into: NUMBER, a: Val::Reg(byte) });
        Ok(Val::Reg(to))
    }
}

#[cfg(test)]
mod tests {
    use super::{Big, BlockId, Calls, Compare, Does, End, Function, Global, Has, Kind, Listed, Look, Math, NUMBER, Outside, Place, Reg, Step, Thrown, Turn, Type, TypeId, Unit, Val, What, Who, Writes};
    use crate::core::answer::Answer;
    use crate::core::check::{answers, answers_with};
    use crate::core::form::{Is, SymId};
    use crate::core::saved::Saved;
    use crate::lang::Source;
    use std::sync::Arc;

    /// `name: needs / open / promise / question = verdict, ..`
    fn said(source: &str) -> Vec<String> {
        let look = super::look("main.toy", source);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        assert_eq!(crate::core::faults::faults(&look.units[0]), [""; 0]);
        let shown = |one: &crate::core::answer::Answer| {
            let types: Vec<String> = one.types.iter().map(|one| format!("{} = {:?}", one.what, one.verdict)).collect();
            let needs: Vec<&str> = one.needs.words().collect();
            format!("{}: {} / {} / {} / {}", one.function, if needs.is_empty() { "nothing".into() } else { needs.join(" ") }, one.open.as_deref().unwrap_or("-"), one.promise().unwrap_or("-"), types.join(", "))
        };
        answers(&look).iter().filter(|one| !one.is_value).map(shown).collect()
    }

    fn one(source: &str) -> String {
        said(source).pop().unwrap()
    }

    /// Which input a mistake names is up to the prover, as long as it's one.
    fn last_verdict(source: &str) -> String {
        let said = one(source);
        ["Unsure", "Mistake", "Ok"].into_iter().find(|one| said.contains(&format!("= {one}"))).unwrap().into()
    }

    /// What it says about the last function if these steps stand in front of its end. They get the first of twenty new registers. If they give something,
    /// the function gives that.
    fn with_steps(source: &str, change: impl FnOnce(&mut Unit), make: impl FnOnce(&Function, Reg) -> (Vec<What>, Option<Val>)) -> String {
        let mut look = super::look("main.toy", source);
        assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
        change(Arc::get_mut(&mut look.units[0]).unwrap());
        with_steps_in(look, make)
    }

    fn with_steps_in(mut look: Look, make: impl FnOnce(&Function, Reg) -> (Vec<What>, Option<Val>)) -> String {
        let unit = Arc::get_mut(&mut look.units[0]).unwrap();
        let function = unit.functions.last_mut().unwrap();
        let (steps, given) = make(function, Reg::after(function.registers));
        function.registers += 20;
        let place = function.place;
        let last = function.blocks.last_mut().unwrap();
        last.steps.extend(steps.into_iter().map(|what| Step { place, what }));
        if given.is_some() {
            last.end = End::Give(given);
        }
        assert_eq!(crate::core::faults::faults(unit), [""; 0]);
        format!("{:?}", answers(&look).pop().unwrap().types[0].verdict)
    }

    /// The register that gets what stands in the global.
    fn read_global(function: &Function) -> Val {
        function.blocks.iter().flat_map(|one| &one.steps).find_map(|one| if let What::Load { to, .. } = one.what { Some(Val::Reg(to)) } else { None }).unwrap()
    }

    const DAYS: &str = "fn days(month: number 1..12) -> 28..31 = if month == 2 then 28 else if month < 8 then 30 + month % 2 else 31 - month % 2\n";

    #[test]
    fn numbers_that_fit_and_that_dont() {
        assert_eq!(one(DAYS), "days: nothing / - / - / gives 28..31 = Ok");
        let next = |body: &str| one(&format!("{DAYS}fn next(month: number 1..12) = days({body})"));
        assert_eq!(next("month % 12 + 1"), "next: nothing / - / - / calls days = Ok");
        assert_eq!(next("month + 1"), "next: nothing / - / - / calls days = Mistake(\"month = 12\")");
        // 1 - 1 - 1 crashes, so nobody ever calls it with that
        assert_eq!(next("month - 1 - 1 + 1 + 1"), "next: nothing / - / - / calls days = Ok");
        assert_eq!(last_verdict("fn less(a: number) -> 0..9 = if a / 7 < 10 then a / 7 else 10"), "Mistake");
        assert_eq!(one("fn down(n: number 0..3) -> 0..0 = if n == 0 then 0 else down(n - 1)"), "down: nothing / - / - / gives 0..0 = Ok, calls down = Ok");
    }

    /// Each may lean on the lines of the others, but only if all of them turn out to be right.
    #[test]
    fn functions_that_call_each_other() {
        let source = |third: &str| format!("{DAYS}fn a(n: number) -> 1..12 = if n < 9 then 3 else b(n / 2)
fn b(n: number) -> 1..12 = if n < 7 then 4 else c(n / 2)
fn c(n: number) -> 1..12 = if n < 5 then {third} else a(n / 2)
fn d(n: number) = days(a(n)) + days(b(n)) + days(c(n))");
        let right = said(&source("5"));
        assert_eq!(right[1], "a: nothing / - / - / gives 1..12 = Ok");
        assert_eq!(right[4], "d: nothing / - / - / calls days = Ok");
        // c is only wrong with 0, and the others never call it with that
        let only_c = said(&source("n"));
        assert!(only_c[1..=2].iter().all(|one| one.ends_with("= Ok")) && only_c[3].contains("Mistake"), "{only_c:?}");
        // Now they get to where it's wrong
        let wrong = said(&source("n * 5"));
        assert!(wrong[3].contains("Mistake"), "{wrong:?}");
        assert!(wrong[1..=2].iter().all(|one| !one.contains("Ok")), "{wrong:?}");
        assert!(!wrong[4].contains("Ok"), "{wrong:?}");
    }

    /// Whoever names a function answers for what others do with it.
    #[test]
    fn a_function_that_is_handed_to_another_one() {
        let start = format!("{DAYS}fn once(by: code, x: number) = by(x)\nfn deeper(by: code, x: number) = once(by, x + 1)\nfn picks(x: number) = once(days, x)\n");
        let f = |body: &str| one(&format!("{start}fn f(a: number 1..12) = {body}")).rsplit(" / ").next().unwrap().to_string();
        assert_eq!(f("once(days, a)"), "calls days = Ok");
        assert_eq!(f("once(days, a + 1)"), "calls days = Mistake(\"a = 12\")");
        assert_eq!(f("deeper(days, a)"), "calls days = Mistake(\"a = 12\")");
        assert_eq!(f("deeper(days, a - 1) + once(days, a)"), "calls days = Ok");
        // It's `picks` that has chosen it
        assert_eq!(f("picks(a + 30)"), "");
        assert!(said(&start)[3].contains("calls days = Mistake"));
    }

    /// What gets written once at the start is known from then on, if nobody else can change it.
    #[test]
    fn what_was_kept_at_the_start() {
        let is = |source: &str, verdict: &str| assert_eq!(last_verdict(source), verdict, "{source}");
        let start = "keep many = 5 + 3\nkeep table = new(many)\nkeep other = new(1)\nkeep by = days\n";
        let is_after = |source: &str, verdict: &str| is(&format!("{DAYS}{start}{source}"), verdict);
        is_after("fn f() -> 8..8 = many", "Ok");
        is_after("fn f() -> 8..8 = get(table)", "Ok");
        is_after("fn f() -> 9..9 = get(table)", "Mistake");
        is_after("fn f() -> 0..0 = same(table, other)", "Ok");
        is_after("fn f(a: number 1..12) = by(a)", "Ok");
        is_after("fn f(a: number) = by(a)", "Mistake");
        // Only reading, also through others
        is_after("fn g(b: box) = get(b)\nfn f() -> 8..8 = g(table)", "Ok");
        // Somebody writes something else there, or into the box, or hands it to somebody that nobody can see
        for spoils in ["do keep table = new(9) then 0", "set(table, 9)", "g(table)", "each(table)", "h(table)", "set(from(), 9)", "g(further())"] {
            let others = format!("fn from() -> box = table\nfn further() -> box = from()\nfn g(b: box) = set(b, 7)\nfn i(b: box) = each(b)\nfn h(b: box) = i(b)\nfn bad() = {spoils}\n");
            is_after(&format!("{others}fn f() -> 8..8 = get(table)"), "Unsure");
            is_after(&format!("{others}fn f() -> 1..1 = get(other)"), "Ok");
        }
        is_after("fn from() -> box = table\nfn f() -> 8..8 = get(from())", "Ok");
        // Somebody gets what's in there, and nothing behind it can change
        is_after("fn bad() = each(by)\nfn f(a: number 1..12) = by(a)", "Ok");
        let changed = one(&format!("{DAYS}{start}fn bad() = do keep by = other then 0\nfn f(a: number 1..12) = by(a)"));
        assert!(!changed.contains("= Ok"), "{changed}");
        // It comes from outside, so it's another one each time
        is("keep now = clock()\nfn f() -> 0..9 = now", "Unsure");
        // What's the same on all ways of the start is constant, and nothing else is
        let ways = |other: u8| format!("keep now = clock()\nkeep table = new(if 5 < now then 5 else {other})\n");
        is(&format!("{}fn f() -> 5..5 = get(table)", ways(5)), "Ok");
        is(&format!("{}fn f() -> 5..5 = get(table)", ways(4)), "Unsure");
        is(&format!("{}fn f() -> 6..6 = get(table)", ways(5)), "Mistake");
        // The same box is in two of them, and nobody follows that
        is("keep a = new(5)\nkeep b = a\nfn g() = set(b, 6)\nfn f() -> 5..5 = get(a)", "Unsure");
        // Before the start is over, somebody reads what isn't there yet
        is("fn early() -> 5..5 = n\nkeep n = 5 + 0 * early()\nfn f() -> 5..5 = n", "Unsure");
    }

    /// With `globals_stay`, what's written into a global stays there until somebody unseen may have changed it.
    #[test]
    fn globals_that_stay() {
        let verdict = |inputs: &str, body: &str, stay: bool| with_steps(&format!("keep n = 3\nfn writes(a: number) = do keep n = a then 0\nfn f({inputs}) -> 6..6 = {body}"), |unit| unit.globals_stay = stay, |_, _| (vec![], None));
        let after = |then: &str| verdict("", &format!("do keep n = 6 then {then}"), true);
        assert!(verdict("", "do keep n = 6 then n", false).starts_with("Unsure"));
        assert_eq!(after("n"), "Ok");
        assert_eq!(after("writes(6) + n"), "Ok");
        assert!(after("writes(7) + n").starts_with("Mistake"));
        assert!(after("0 * each(6) + n").starts_with("Unsure"));
        // An address from outside can lead there, but not one that's new
        assert!(verdict("b: box", "do keep n = 6 then 0 * set(b, 7) + n", true).starts_with("Unsure"));
        assert_eq!(after("0 * set(new(1), 7) + n"), "Ok");
        // The start is over long ago
        assert!(verdict("", "n", true).starts_with("Unsure"));
    }

    /// Nobody knows what's in there, but two looks find the same if nobody can have been there in between.
    #[test]
    fn what_is_not_known_stays_the_same() {
        let verdict = |inputs: &str, body: &str, stay: bool| with_steps(&format!("keep n = 3\nfn writes() = do keep n = clock() then 0\nfn f({inputs}) -> 0..0 = {body}"), |unit| unit.globals_stay = stay, |_, _| (vec![], None));
        assert_eq!(verdict("", "if n == n then 0 else 1", true), "Ok");
        assert_eq!(verdict("", "if n < 5 then (if n < 5 then 0 else 1) else 0", true), "Ok");
        assert!(verdict("", "if n == n then 0 else 1", false).starts_with("Unsure"));
        assert!(verdict("", "if n == 0 * each(6) + n then 0 else 1", true).starts_with("Unsure"));
        assert!(verdict("b: box", "if n == 0 * set(b, 7) + n then 0 else 1", true).starts_with("Unsure"));
        // After an unknown call, too, but it's not what it was before that
        assert_eq!(verdict("b: box", "0 * each(6) + (if get(b) == get(b) then 0 else 1)", true), "Ok");
        assert!(verdict("b: box", "if get(b) == 0 * each(6) + get(b) then 0 else 1", true).starts_with("Unsure"));
    }

    /// If something undefined happens with some value, that's only a mistake if an input can bring that value along.
    #[test]
    fn undefined_with_values_that_are_no_inputs() {
        let source = "keep n = 3\nfn writes(a: number) = do keep n = a then 0\nfn f(a: number) -> 0..0 = 0 * n";
        let sum = |a: fn(&Function) -> Val| with_steps(source, |_| {}, |function, new| (vec![What::Math { to: new, op: Math::Add, bits: 32, a: a(function), b: Val::Num(5, 32), big: Big::UndefinedS }], None));
        assert_eq!(sum(|_| Val::Num(5, 32)), "Ok");
        assert!(sum(|_| Val::Num(i32::MAX as u128, 32)).starts_with("Mistake"));
        assert!(sum(|function| Val::Reg(function.params[0].0)).starts_with("Mistake"));
        assert!(sum(read_global).starts_with("Unsure"));
    }

    const NEVER_SET: &str = "Unsure(\"depends on something that was never set\")";

    /// What was never set could be anything, also something else each time. So nothing may depend on it.
    #[test]
    fn what_was_never_set() {
        let unset = || Val::Undefined(Kind::Num(32));
        let sum = |a: Val, b: Val, op: Math, big: Big| with_steps("fn f() -> 0..0 = 0", |_| {}, |_, new| (vec![What::Math { to: new, op, bits: 32, a, b, big }], None));
        let five = || Val::Num(5, 32);
        assert_eq!(sum(five(), unset(), Math::Add, Big::Wraps), "Ok");
        assert_eq!(sum(unset(), five(), Math::Add, Big::UndefinedS), NEVER_SET);
        assert_eq!(sum(five(), unset(), Math::Mul, Big::CrashesU), NEVER_SET);
        assert_eq!(sum(five(), unset(), Math::DivU, Big::Wraps), NEVER_SET);
        assert_eq!(sum(unset(), five(), Math::RemS, Big::Wraps), NEVER_SET);
        // `x ^ x` and `x < 4` with a small x: that says nothing if x isn't the same each time
        let twice = |what: fn(Val, Reg) -> What| with_steps("fn f() -> 0..1 = 0", |_| {}, |_, new| {
            let small = What::Math { to: new, op: Math::And, bits: 32, a: Val::Undefined(Kind::Num(32)), b: Val::Num(3, 32), big: Big::Wraps };
            let turn = What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(1), into: Kind::Num(32), a: Val::Reg(new + 1) };
            (vec![small, what(Val::Reg(new), new + 1), turn], Some(Val::Reg(new + 2)))
        });
        assert_eq!(twice(|x, to| What::Compare { to, op: Compare::Equal, bits: 32, a: x.clone(), b: x }), NEVER_SET);
        assert_eq!(twice(|x, to| What::Compare { to, op: Compare::LessU, bits: 32, a: x, b: Val::Num(4, 32) }), NEVER_SET);
        assert_eq!(twice(|_, to| What::Compare { to, op: Compare::LessU, bits: 32, a: Val::Num(3, 32), b: Val::Num(4, 32) }), "Ok");
        let itself = |op| with_steps("fn f() -> 0..0 = 0", |_| {}, |_, new| {
            let small = What::Math { to: new, op: Math::And, bits: 32, a: Val::Undefined(Kind::Num(32)), b: Val::Num(1, 32), big: Big::Wraps };
            (vec![small, What::Math { to: new + 1, op, bits: 32, a: Val::Reg(new), b: Val::Reg(new), big: Big::Wraps }], Some(Val::Reg(new + 1)))
        });
        assert_eq!([Math::Xor, Math::Sub].map(itself), [NEVER_SET; 2]);
        // Every place that this index can lead to has a 0 in it, but it isn't one of them
        let at = |index: Val| with_steps("fn f() -> 0..0 = 0", |_| {}, |_, new| {
            let steps = vec![
                What::Room { to: new, size: Val::Num(4, 64), align: 4, is_local: true, is_zero: true },
                What::Math { to: new + 1, op: Math::And, bits: 32, a: index, b: Val::Num(3, 32), big: Big::Wraps },
                What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(new + 1) },
                What::Move { to: new + 3, from: Val::Reg(new), plus: 0, by: vec![(Val::Reg(new + 2), 1)], within: 0 },
                What::Load { to: new + 4, kind: Kind::Num(8), at: Val::Reg(new + 3), null_crashes: false, is_head: false },
                What::Turn { to: new + 5, how: Turn::WiderU, from: Kind::Num(8), into: Kind::Num(32), a: Val::Reg(new + 4) },
            ];
            (steps, Some(Val::Reg(new + 5)))
        });
        assert_eq!(at(five()), "Ok");
        assert_eq!(at(unset()), NEVER_SET);
    }

    /// The compiler may put two constants into one place, but never one of them where somebody writes.
    #[test]
    fn constants_lie_apart_from_what_changes() {
        let same = |a: &str, b: &str, stay: bool| {
            let source = "keep n = 3\nkeep m = 4\nfn writes(a: number) = 0 * (do keep n = a then 0) + (do keep m = a then 0)\nfn f() -> 0..0 = 0";
            let mut look = super::look("main.toy", source);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.globals_stay = stay;
            for name in ["fixed", "firm"] {
                let symbol = unit.symbol(name);
                unit.add_global(Global { symbol, size: 4, align: 4, parts: vec![], is_constant: true, may_get_code: false, place: Place { file: 0, line: 1 } });
            }
            let [a, b] = [a, b].map(|one| Val::Sym(unit.symbol(one), 0));
            with_steps_in(look, |_, new| {
                let turn = What::Turn { to: new + 1, how: Turn::WiderU, from: Kind::Num(1), into: Kind::Num(32), a: Val::Reg(new) };
                (vec![What::Compare { to: new, op: Compare::Equal, bits: 64, a, b }, turn], Some(Val::Reg(new + 1)))
            })
        };
        for stay in [false, true] {
            assert_eq!(same("fixed", "n", stay), "Ok");
            assert_eq!(same("n", "firm", stay), "Ok");
            assert!(same("fixed", "firm", stay).starts_with("Unsure"));
        }
        assert_eq!(same("n", "m", true), "Ok");
        assert!(same("n", "n", true).starts_with("Mistake"));
    }

    /// `memcpy` may copy something over itself, but not over a part of itself.
    #[test]
    fn copies_that_overlap() {
        // The size, where it goes from the beginning of a room for 100 bytes
        let inside = |size: Option<u128>, at: i64, is_apart: bool| with_steps("fn f(n: number 1..20) -> 0..0 = 0", |_| {}, |function, new| {
            let turn = What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) };
            let size = size.map_or(Val::Reg(new + 2), |one| Val::Num(one, 64));
            let room = What::Room { to: new, size: Val::Num(100, 64), align: 4, is_local: true, is_zero: true };
            (vec![room, What::Move { to: new + 1, from: Val::Reg(new), plus: at, by: vec![], within: 0 }, turn, What::Copy { to: Val::Reg(new + 1), from: Val::Reg(new), size, is_apart }], None)
        });
        assert_eq!(inside(Some(8), 8, true), "Ok");
        assert!(inside(Some(9), 8, true).starts_with("Mistake"));
        assert_eq!(inside(Some(9), 8, false), "Ok");
        assert_eq!(inside(Some(9), 0, true), "Ok");
        assert_eq!(inside(None, 20, true), "Ok");
        let said = inside(None, 19, true);
        assert_eq!(said, "Mistake(\"n = 20\")");
        assert_eq!(inside(None, 19, false), "Ok");
        // Two boxes from outside can be the same one, but a new one lies nowhere else
        let between = |body: &str, is_apart: bool| with_steps(&format!("fn f(a: box, b: box) -> 0..0 = {body}"), |_| {}, |function, _| {
            let new = function.blocks.iter().flat_map(|one| &one.steps).find_map(|one| if let What::Room { to, .. } = one.what { Some(to) } else { None });
            (vec![What::Copy { to: Val::Reg(new.unwrap_or(function.params[1].0)), from: Val::Reg(function.params[0].0), size: Val::Num(4, 64), is_apart }], None)
        });
        assert_eq!(between("0", true), "Unsure(\"may copy something over a part of itself\")");
        assert_eq!(between("0", false), "Ok");
        assert_eq!(between("0 * get(new(1))", true), "Ok");
    }

    /// Something gets written, but nobody knows where, or how much. Behind that, a room is as unset as before, or has what's unset in it. Only some
    /// languages let anybody look at that.
    #[test]
    fn a_room_that_is_partly_set() {
        // The steps get the address of a room for 400 bytes, `n` with 64 bits, the address `n` numbers further on, and three new registers
        let verdict = |shows_unset: bool, is_zero: bool, at: i64, make: fn(Val, Val, Val, Reg) -> Vec<What>| {
            let mut look = super::look("main.toy", "fn f(n: number 1..90) -> 0..4294967295 = 0");
            let grows = Outside { does: Does::Resizes { at: 0, size: 1, may_fail: false }, ..Outside::quiet() };
            Arc::get_mut(&mut look.outside).unwrap().insert("grows".into(), grows);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.shows_unset = shows_unset;
            assert_eq!(unit.symbol("grows"), SymId::new(1));
            with_steps_in(look, |function, new| {
                let mut steps = vec![
                    What::Room { to: new, size: Val::Num(400, 64), align: 4, is_local: false, is_zero },
                    What::Turn { to: new + 1, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) },
                    What::Move { to: new + 2, from: Val::Reg(new), plus: 0, by: vec![(Val::Reg(new + 1), 4)], within: 0 },
                ];
                steps.extend(make(Val::Reg(new), Val::Reg(new + 1), Val::Reg(new + 2), new + 3));
                let room = if let Some(What::Call { to: Some(to), .. }) = steps.last() { *to } else { new };
                steps.push(What::Move { to: new + 6, from: Val::Reg(room), plus: at, by: vec![], within: 0 });
                steps.push(What::Load { to: new + 7, kind: Kind::Num(32), at: Val::Reg(new + 6), null_crashes: false, is_head: false });
                (steps, Some(Val::Reg(new + 7)))
            })
        };
        let all: [(bool, i64, &str, fn(Val, Val, Val, Reg) -> Vec<What>); 10] = [
            // Filled up to somewhere: the first number is surely there if it's at least four bytes
            (false, 40, NEVER_SET, |room, n, _, _| vec![What::Fill { at: room, byte: Val::Num(0, 8), size: n }]),
            (false, 0, NEVER_SET, |room, n, _, _| vec![What::Fill { at: room, byte: Val::Num(0, 8), size: n }]),
            (false, 0, "Ok", |room, n, _, new| vec![What::Math { to: new, op: Math::Add, bits: 64, a: n, b: Val::Num(3, 64), big: Big::Wraps }, What::Fill { at: room, byte: Val::Num(0, 8), size: Val::Reg(new) }]),
            (true, 40, "Ok", |room, n, _, _| vec![What::Fill { at: room, byte: Val::Num(7, 8), size: n }]),
            (true, 40, NEVER_SET, |room, n, _, _| vec![What::Fill { at: room, byte: Val::Undefined(Kind::Num(8)), size: n }]),
            // Somebody writes something somewhere
            (true, 40, "Ok", |_, _, far, _| vec![What::Store { kind: Kind::Num(32), val: Val::Num(7, 32), at: far, null_crashes: false, is_head: false }]),
            (true, 40, NEVER_SET, |_, _, far, _| vec![What::Store { kind: Kind::Num(32), val: Val::Undefined(Kind::Num(32)), at: far, null_crashes: false, is_head: false }]),
            // So much of another room that nobody has set
            (true, 40, NEVER_SET, |room, n, _, new| vec![What::Room { to: new, size: Val::Num(100, 64), align: 4, is_local: true, is_zero: false }, What::Copy { to: room, from: Val::Reg(new), size: n, is_apart: true }]),
            // It gets more room, which is unset as well
            (true, 396, "Ok", |room, _, _, new| vec![What::Call { to: Some(new), kind: Kind::Address, who: Who::Known(SymId::new(1)), args: vec![(room, Kind::Address), (Val::Num(500, 64), Kind::Num(64))], if_crash: None }]),
            (true, 400, NEVER_SET, |room, _, _, new| vec![What::Call { to: Some(new), kind: Kind::Address, who: Who::Known(SymId::new(1)), args: vec![(room, Kind::Address), (Val::Num(500, 64), Kind::Num(64))], if_crash: None }]),
        ];
        for (number, (is_zero, at, right, make)) in all.into_iter().enumerate() {
            assert_eq!(verdict(true, is_zero, at, make), right, "{number}");
            assert_eq!(verdict(false, is_zero, at, make), "Ok", "{number}");
        }
    }

    /// As in Java or C#: a global gets set by the first one who needs it, and each look at it begins with the start. If that crashes, `f` gives 100.
    fn with_starts(source: &str) -> String {
        use crate::core::form::{Block, Jump};
        let mut look = super::look("main.toy", source);
        assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
        let unit = Arc::get_mut(&mut look.units[0]).unwrap();
        unit.globals_stay = true;
        let starts = unit.begins.clone();
        let names: Vec<(SymId, SymId)> = starts.iter().map(|one| (unit.symbol(unit.name(*one).to_string().trim_start_matches("the start of ")), *one)).collect();
        let last = unit.functions.len() - 1;
        for (at, function) in unit.functions.iter_mut().enumerate().filter(|one| !starts.contains(&one.1.symbol)) {
            let to = BlockId::new(function.blocks.len());
            let if_crash = (at == last).then(|| Jump { to, with: vec![] });
            for block in &mut function.blocks {
                for step in std::mem::take(&mut block.steps) {
                    let global = match &step.what {
                        What::Load { at: Val::Sym(name, _), .. } | What::Store { at: Val::Sym(name, _), .. } => names.iter().find(|one| one.0 == *name),
                        _ => None,
                    };
                    let call = |start: &(SymId, SymId)| What::Call { to: None, kind: Kind::Nothing, who: Who::Known(start.1), args: vec![], if_crash: if_crash.clone() };
                    block.steps.extend(global.map(|one| Step { place: step.place, what: call(one) }));
                    block.steps.push(step);
                }
            }
            function.blocks.push(Block { end: End::Give(Some(Val::Num(100, 32))), params: vec![], steps: vec![] });
        }
        assert_eq!(crate::core::faults::faults(unit), [""; 0]);
        let said = answers(&look).pop().unwrap();
        let verdict = said.types.first().map(|one| format!("{:?}", one.verdict).split('(').next().unwrap().to_string());
        verdict.or(said.promise().map(String::from)).unwrap()
    }

    /// A start runs once, and nobody knows when. After that, others may have changed what it has written.
    #[test]
    fn a_start_runs_once() {
        let count = "keep count = 2\nfn more() = do keep count = count + 1 then 0\n";
        assert_eq!(with_starts("keep count = 2\nfn f() -> 2..2 = count"), "Ok");
        assert_eq!(with_starts(&format!("{count}fn f() -> 2..2 = count")), "Unsure");
        // Also if it's the first time, it isn't 2 any more
        assert_eq!(with_starts(&format!("{count}fn f() -> 2..2 = do keep count = 99 then count")), "Mistake");
        assert_eq!(with_starts(&format!("{count}fn f() -> 99..99 = do keep count = 99 then count")), "Ok");
        assert_ne!(with_starts(&format!("{count}fn f() -> 2..2 = do more() then count")), "Ok");
        assert_eq!(with_starts(&format!("{count}fn f() -> 1..1 = do keep count = 1 then count + 0 * more()")), "Ok");
        assert_eq!(with_starts(&format!("{count}fn f() -> 0..0 = count - count")), "Ok");
    }

    /// Whoever needs a start first pays for all that it does.
    #[test]
    fn what_a_start_needs() {
        for (start, of_nothing) in [("5", "kept"), ("5 + 0 * clock()", "broken"), ("5 + 0 * print(3)", "broken"), ("clock()", "broken"), ("5 + 0 * odd()", "open")] {
            let said = with_starts(&format!("keep n = {start}\nfn f() uses nothing = n"));
            assert_eq!(said, of_nothing, "{start}");
        }
        assert_eq!(with_starts("keep n = 5 + 0 * clock()\nfn f() uses clock = n"), "kept");
        assert_eq!(with_starts("keep n = 5 + 0 * clock()\nfn g() = do keep n = 6 then 0\nfn f() uses nothing = n"), "broken");
    }

    /// If a start crashes, whoever needs it first can catch that.
    #[test]
    fn a_start_that_crashes() {
        assert_eq!(with_starts("keep n = 5\nfn f() -> 5..5 = n"), "Ok");
        for start in ["if 3 < clock() then crash() else 5", "5 + 0 * clock()", "5 + 0 * g()\nfn g() = if 3 < clock() then crash() else 5"] {
            assert_eq!(with_starts(&format!("keep n = {start}\nfn f() -> 5..5 = n")), "Unsure", "{start}");
        }
    }

    /// An example that gets lost in a start tries it as if that were over. But what the start has written, nobody knows then.
    #[test]
    fn an_example_behind_a_start() {
        let after = |line: &str| with_starts(&format!("fn spins(a: number) = spins(a + 1)\nkeep n = spins(1)\n{line}"));
        assert_eq!(after("fn f(a: number) -> 0..0 = 0 * n + a"), "Mistake");
        assert_eq!(after("fn f(a: number) -> 0..0 = 0 * n"), "Unsure"); // it may crash as well
        assert_eq!(after("fn f(a: number 1..2) -> 0..0 = n + a"), "Unsure");
    }

    /// Nothing that a start changes besides its own globals gets lost.
    #[test]
    fn a_start_that_changes_something_else() {
        for more in ["do keep other = 7 then 5", "do set(box, 7) then 5", "do g(box) then 5"] {
            let said = with_starts(&format!("keep box = new(1)\nkeep other = 1\nfn g(b: box) = set(b, 8)\nfn h() = do keep other = 3 then 0\nkeep n = {more}\nfn f() -> 0..0 = other + get(box) - 0 * n - other - get(box)"));
            assert_eq!(said, "Unsure", "{more}");
        }
    }

    /// What only somebody who catches a crash gets handed isn't lost: neither a function that they call then, nor a place where they write.
    #[test]
    fn values_for_whoever_catches() {
        use crate::core::form::{Block, Jump};
        // `caught` calls `may`, and if that crashes, the block behind it gets this value and does something with it
        let said = |source: &str, value: fn(&mut Unit, &Function) -> Val, then: fn(Reg) -> What| {
            let mut look = super::look("main.toy", &format!("fn may(x: number) = if 3 < x then crash() else 0\n{source}"));
            assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let caught = unit.symbol("caught");
            let at = unit.functions.iter().position(|one| one.symbol == caught).unwrap();
            let function = unit.functions[at].clone();
            let value = value(unit, &function);
            let (function, new) = (&mut unit.functions[at], Reg::after(function.registers));
            function.registers += 2;
            let place = function.place;
            for step in &mut function.blocks[0].steps {
                if let What::Call { if_crash, .. } = &mut step.what {
                    *if_crash = Some(Jump { to: BlockId::new(1), with: vec![value.clone()] });
                }
            }
            function.blocks.insert(1, Block { params: vec![(new, Kind::Address)], steps: vec![Step { place, what: then(new) }], end: End::Give(Some(Val::Num(0, 32))) });
            assert_eq!((function.blocks.len(), crate::core::faults::faults(unit)), (2, vec![]));
            let said = answers(&look).pop().unwrap();
            said.types.first().map(|one| format!("{:?}", one.verdict)).or(said.promise().map(String::from)).unwrap()
        };
        let calls = |new: Reg| What::Call { to: Some(new + 1), kind: Kind::Num(32), who: Who::Value(Val::Reg(new)), args: vec![], if_crash: None };
        let writes = |new| What::Store { kind: Kind::Num(32), val: Val::Num(7, 32), at: Val::Reg(new), null_crashes: false, is_head: false };
        assert_eq!(said("fn caught(by: code, x: number) uses nothing = may(x)", |_, function| Val::Reg(function.params[0].0), calls), "open");
        assert_eq!(said("fn quiet() = 3\nfn caught(x: number) uses nothing = may(x)", |unit, _| Val::Sym(unit.symbol("quiet"), 0), calls), "kept");
        assert_eq!(said("fn loud() = print(3)\nfn caught(x: number) uses nothing = may(x)", |unit, _| Val::Sym(unit.symbol("loud"), 0), calls), "broken");
        let source = "keep n = 3\nfn caught(x: number) = may(x)\nfn f() -> 3..3 = n";
        assert!(said(source, |unit, _| Val::Sym(unit.symbol("n"), 0), writes).starts_with("Unsure"));
    }

    /// Many only write down what has happened, and then the crash goes on. What they do on the way counts all the same.
    #[test]
    fn whoever_cleans_up_and_crashes_on() {
        use crate::core::form::{Block, Jump};
        let said = |source: &str, does: &str, line: u32| {
            let mut look = super::look("main.toy", &format!("fn days(m: number 1..12) = m\nfn loud() = print(3)\nfn quiet() = 3\n{source}"));
            assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let (what, own) = (unit.symbol(does), unit.symbol("f"));
            // As in Rust: `drops` is made for a type, and that's a closure in `f`. So it calls that one without being handed anything
            let inner = unit.symbol("inner");
            for one in unit.functions.iter_mut().filter(|one| one.symbol == inner) {
                one.place.line = line;
                one.blocks.iter_mut().flat_map(|one| &mut one.steps).for_each(|one| one.place.line = line);
            }
            look.functions.retain(|one| one.name != "inner");
            let function = unit.functions.iter_mut().find(|one| one.symbol == own).unwrap();
            let (to, new) = (BlockId::new(function.blocks.len()), Reg::after(function.registers));
            function.registers += 1;
            let place = Place { line, ..function.place };
            for step in function.blocks.iter_mut().flat_map(|one| &mut one.steps) {
                if let What::Call { if_crash, .. } = &mut step.what {
                    *if_crash = Some(Jump { to, with: vec![] });
                }
            }
            let args = if does == "days" { vec![(Val::Num(13, 32), Kind::Num(32))] } else { vec![] };
            let call = What::Call { to: Some(new), kind: Kind::Num(32), who: Who::Known(what), args, if_crash: None };
            function.blocks.push(Block { params: vec![], steps: vec![Step { place, what: call }], end: End::Crash(place, Thrown::Caught) });
            assert_eq!(crate::core::faults::faults(unit), [""; 0]);
            let said = answers(&look).pop().unwrap();
            said.types.first().map(|one| format!("{:?}", one.verdict)).or(said.promise().map(String::from)).unwrap()
        };
        // Nobody can see whether the clock crashes, so it isn't shown either
        assert!(said("fn f(x: number) = clock() + 0 * days(3)", "days", 4).starts_with("Unsure"));
        assert_eq!(said("fn f(x: number) = clock() + 0 * days(3)", "quiet", 4), "Ok");
        assert_eq!(said("fn g() = clock()\nfn f(x: number) = g() + 0 * days(3)", "days", 5).split('(').next(), Some("Unsure"));
        assert_ne!(said("fn f(x: number) uses clock = clock()", "loud", 4), "kept");
        assert_eq!(said("fn f(x: number) uses clock = clock()", "quiet", 4), "kept");
        let hooked = |calls: u32| format!("fn inner(n: number) = days(n)\nfn drops() = inner({calls})\nfn f(x: number) = clock() + 0 * inner(3)");
        assert_eq!(said(&hooked(4), "drops", 6), "Ok");
        assert_eq!(said(&hooked(13), "drops", 6).split('(').next(), Some("Unsure"));
    }

    /// Whoever catches a crash goes on, also if it comes from further below and nobody on the way has anything to do then.
    #[test]
    fn a_crash_from_further_below() {
        use crate::core::form::{Block, End, Jump, Val, What};
        for (source, name) in [("fn f() -> 0..9 = clock() % 10", "f"), ("fn g() = clock()\nfn f() -> 0..9 = g() % 10", "f"), ("fn h() = clock()\nfn g() = h()\nfn f() -> 0..9 = g() % 10", "f")] {
            let mut look = super::look("main.toy", source);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let own = unit.symbols.iter().position(|one| one.name.ends_with(name)).map(SymId::new).unwrap();
            let function = unit.functions.iter_mut().find(|one| one.symbol == own).unwrap();
            let handler = Block { end: End::Give(Some(Val::Num(100, 32))), params: vec![], steps: vec![] };
            function.blocks.push(handler);
            let to = BlockId::new(function.blocks.len() - 1);
            let calls = function.blocks.iter_mut().flat_map(|one| &mut one.steps).filter_map(|one| if let What::Call { if_crash, .. } = &mut one.what { Some(if_crash) } else { None });
            calls.for_each(|one| *one = Some(Jump { to, with: vec![] }));
            let said = answers(&look);
            let said = format!("{:?}", said.iter().find(|one| one.function == "f").unwrap().types[0].verdict);
            assert!(!said.starts_with("Ok"), "{source}: {said}");
        }
    }

    /// A look at two builds of the same text. The names of the second one have a `'` at their end, if it calls one of them, too.
    fn two_builds(first: &str, second: &str) -> Look {
        let (mut look, mut other) = (super::look("main.toy", first), super::look("main.toy", second));
        for one in &mut Arc::get_mut(&mut other.units[0]).unwrap().symbols {
            if matches!(one.is, Is::Function(_)) {
                one.name = format!("{}'", one.name).into();
            }
        }
        look.units.append(&mut other.units);
        let of_second = |one: Listed| Listed { bodies: one.bodies.iter().map(|one| format!("{one}'").into()).collect(), build: Some("with CHECKS".into()), ..one };
        look.functions.extend(other.functions.into_iter().map(of_second));
        look
    }

    #[test]
    fn one_answer_for_two_builds() {
        let said = |look: &Look| {
            let of_one = |one: Answer| (one.function, one.types.iter().map(|one| format!("{} {}: {:?}", one.line, one.what, one.verdict)).collect::<Vec<_>>());
            answers(look).into_iter().map(of_one).collect::<Vec<_>>()
        };
        let one = |name: &str, lines: &[&str]| (name.to_string(), lines.iter().map(|one| one.to_string()).collect::<Vec<_>>());
        let plain = "fn f(n: number 0..9) -> 0..9 = n";
        assert_eq!(said(&two_builds(plain, plain)), [one("f", &["1 gives 0..9: Ok"])]);
        assert_eq!(said(&two_builds(plain, "fn f(n: number 0..9) -> 0..9 = n + 1")), [one("f", &["1 gives 0..9: Ok", "1 gives 0..9 (with CHECKS): Mistake(\"n = 9\")"])]);
        assert_eq!(said(&two_builds("fn f(n: number 0..9) -> 0..9 = n + 1", plain)), [one("f", &["1 gives 0..9: Mistake(\"n = 9\")", "1 gives 0..9 (with CHECKS): Ok"])]);
        // It's only there in the second build
        let mut look = two_builds(plain, "fn f(n: number 0..9) -> 0..9 = n\nfn g(n: number 0..9) -> 0..9 = n + 1");
        assert_eq!(said(&look), [one("f", &["1 gives 0..9: Ok"]), one("g", &["2 gives 0..9: Mistake(\"n = 9\")"])]);
        // One of two calls isn't in the compiled program, and the other one is there once for each build
        let text = "fn f(n: number 0..9) -> 0..9 = n\nfn g(n: number 0..9) -> 0..9 = f(n)";
        look = two_builds(text, text);
        assert_eq!(said(&look)[1], one("g", &["2 gives 0..9: Ok", "2 calls f: Ok"]));
        Arc::get_mut(&mut look.sources[0]).unwrap().words.push(("f".into(), 2));
        assert_eq!(said(&look)[1], one("g", &["2 gives 0..9: Ok", "2 calls f: Unsure(\"it's named here, and the compiled program doesn't show what happens with it\")"]));
    }

    /// Nobody knows whether the language allows what this does. It goes on, but nothing is proven any more. What it does wrong in any case is still wrong.
    #[test]
    fn what_may_be_undefined() {
        let verdict = |fits: &str, is_so: Val| with_steps(&format!("fn f(n: number 1..8) -> {fits} = n"), |_| {}, |_, _| (vec![What::Assume { is_so }], None));
        let unknown = || Val::Unknown(Kind::Num(1), "nobody says which one comes first".into());
        assert_eq!(verdict("1..8", Val::Num(1, 1)), "Ok");
        assert_eq!(verdict("1..8", unknown()), "Unsure(\"nobody says which one comes first\")");
        assert_eq!(verdict("1..7", unknown()), "Mistake(\"n = 8\")");
    }

    /// Only so much of a room is like the other one as was copied. The rest is as it was before.
    #[test]
    fn a_copy_that_is_shorter() {
        let verdict = |fits: &str, at: i64| with_steps(&format!("fn f(n: number 1..8) -> {fits} = 0"), |_| {}, |function, new| {
            let room = |to, is_zero| What::Room { to, size: Val::Num(8, 64), align: 4, is_local: false, is_zero };
            let steps = vec![
                room(new, false),
                What::Fill { at: Val::Reg(new), byte: Val::Num(8, 8), size: Val::Num(8, 64) },
                room(new + 1, true),
                What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) },
                What::Copy { to: Val::Reg(new + 1), from: Val::Reg(new), size: Val::Reg(new + 2), is_apart: true },
                What::Move { to: new + 3, from: Val::Reg(new + 1), plus: at, by: vec![], within: 0 },
                What::Load { to: new + 4, kind: Kind::Num(8), at: Val::Reg(new + 3), null_crashes: false, is_head: false },
                What::Turn { to: new + 5, how: Turn::WiderU, from: Kind::Num(8), into: Kind::Num(32), a: Val::Reg(new + 4) },
            ];
            (steps, Some(Val::Reg(new + 5)))
        });
        assert_eq!(verdict("8..8", 0), "Ok");
        assert!(!verdict("8..8", 7).starts_with("Ok"));
        // Into a room that nobody has written to yet, a number of eight bytes
        let verdict = |shows_unset: bool, fits: &str, least: u8, length: u128, at: i64| with_steps(&format!("fn f(n: number {least}..8) -> {fits} = 0"), |unit| unit.shows_unset = shows_unset, |function, new| {
            let room = |to, size| What::Room { to, size: Val::Num(size, 64), align: 8, is_local: false, is_zero: false };
            let steps = vec![
                room(new, 8),
                What::Store { kind: Kind::Num(64), val: Val::Num(0x0808_0808_0808_0808, 64), at: Val::Reg(new), null_crashes: false, is_head: false },
                room(new + 1, length),
                What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) },
                What::Copy { to: Val::Reg(new + 1), from: Val::Reg(new), size: Val::Reg(new + 2), is_apart: true },
                What::Move { to: new + 3, from: Val::Reg(new + 1), plus: at, by: vec![], within: 0 },
                What::Load { to: new + 4, kind: Kind::Num(8), at: Val::Reg(new + 3), null_crashes: false, is_head: false },
                What::Turn { to: new + 5, how: Turn::WiderU, from: Kind::Num(8), into: Kind::Num(32), a: Val::Reg(new + 4) },
            ];
            (steps, Some(Val::Reg(new + 5)))
        });
        for (shows_unset, length) in [(false, 8), (false, 16), (true, 8), (true, 16)] {
            assert!(verdict(shows_unset, "8..8", 1, length, 7).starts_with("Unsure"), "{shows_unset} {length}");
            assert_eq!(verdict(shows_unset, "8..8", 8, length, 7), "Ok", "{shows_unset} {length}");
        }
        assert_eq!(verdict(false, "8..8", 4, 16, 3), "Ok");
        // From a room full of zeros. Only the first bytes of the larger one are zero then
        let zeros = |fits: &str, least: u8| with_steps(&format!("fn f(n: number {least}..8) -> {fits} = 0"), |_| {}, |function, new| {
            let steps = vec![
                What::Room { to: new, size: Val::Num(8, 64), align: 8, is_local: false, is_zero: true },
                What::Room { to: new + 1, size: Val::Num(16, 64), align: 8, is_local: false, is_zero: false },
                What::Turn { to: new + 2, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) },
                What::Copy { to: Val::Reg(new + 1), from: Val::Reg(new), size: Val::Reg(new + 2), is_apart: true },
                What::Load { to: new + 3, kind: NUMBER, at: Val::Reg(new + 1), null_crashes: false, is_head: false },
            ];
            (steps, Some(Val::Reg(new + 3)))
        });
        assert!(zeros("0..0", 1).starts_with("Unsure"));
    }

    /// Some fields share a number, and nobody has set all of it at once: each one is known as soon as it's set itself.
    #[test]
    fn fields_beside_unset_bits() {
        // Each field has 3 bits: which ones get set, and which one gets read. A field gets its own number, so the third one gets 2
        let read = |set: &[u32], one: u32| with_steps("fn f() -> 2..2 = 2", |_| {}, |_, new| {
            let mut steps = vec![];
            let mut all = Val::Undefined(Kind::Num(32));
            let mut step = |op, a: Val, b: u32| {
                let to = new + steps.len() as u32;
                steps.push(What::Math { to, op, bits: 32, a, b: Val::Num(b as u128, 32), big: Big::Wraps });
                Val::Reg(to)
            };
            for at in set {
                let rest = step(Math::And, all, !(7 << (at * 3)));
                all = step(Math::Or, rest, at << (at * 3));
            }
            let far = step(Math::ShrU, all, one * 3);
            let given = step(Math::And, far, 7);
            (steps, Some(given))
        });
        assert_eq!(read(&[2], 2), "Ok");
        assert_eq!(read(&[2, 0, 1, 2, 5, 7], 2), "Ok");
        assert!(read(&[0, 1, 2, 5, 7], 7).starts_with("Mistake"));
        assert_eq!(read(&[0, 1, 3, 5, 7], 2), NEVER_SET);
    }

    /// What lies at an address that nobody knows can be anything. Where a bad one ends in a crash, that's all that has to be said about it.
    #[test]
    fn a_look_at_an_unknown_address() {
        use crate::core::form::{Kind, Step, Val, What};
        for (null_crashes, verdict) in [(true, "Ok"), (false, "Unsure")] {
            let mut look = super::look("main.toy", "fn f(a: number) -> 0..9 = a % 10");
            let function = Arc::get_mut(&mut look.units[0]).unwrap().functions.iter_mut().find(|one| one.is_ours).unwrap();
            let (first, place) = (Reg::after(function.registers), function.place);
            function.registers += 2;
            let steps = [What::Unknown { to: Some(first), kind: Kind::Address, why: "".into(), is_harmless: true }, What::Load { to: first + 1, kind: Kind::Num(32), at: Val::Reg(first), null_crashes, is_head: false }];
            function.blocks[0].steps.splice(0..0, steps.map(|what| Step { place, what }));
            let said = format!("{:?}", answers(&look)[0].types[0].verdict);
            assert!(said.starts_with(verdict), "{null_crashes}: {said}");
        }
    }

    /// Some languages have several functions with the same name, and what tells them apart isn't written where they get called.
    #[test]
    fn a_name_with_its_inputs() {
        let mut look = super::look("main.toy", &format!("{DAYS}fn f() -> 0..99 = days(13)"));
        look.functions.iter_mut().find(|one| &*one.name == "days").unwrap().name = "Shelf.days(num, a.Box)".into();
        let said = format!("{:?}", answers(&look).iter().find(|one| one.function == "f").unwrap().types);
        assert!(said.contains("calls days") && said.contains("Mistake"), "{said}");
        let names = ["Shelf::later", "later(int, a.Book)", "Shelf.later((int), a.Book)", "(|Even|Odd|)", "Shelf.(|Even|Odd|)", "Shelf.(.+)", "Shelf.(+)(int, (a.Book))", "(+)", "later)"];
        let last = names.map(|one| crate::lang::Listed { name: one.into(), ..Default::default() }.last_name().to_string());
        assert_eq!(last, ["later", "later", "later", "(|Even|Odd|)", "(|Even|Odd|)", "(.+)", "(+)", "(+)", "later)"]);
    }

    /// A global that gets set by code isn't a function, but what it calls has to fit as well.
    #[test]
    fn values_that_get_set_by_code() {
        let lines = |source: &str| answers(&super::look("main.toy", &format!("{DAYS}{source}")))[1].lines();
        let line = r#"{"file": "main.toy", "function": null, "name": "many", "line": 2, "what": "calls days", "verdict": "#;
        assert_eq!(lines("keep many = days(12)"), [format!(r#"{line}"ok"}}"#)]);
        assert_eq!(lines("keep many = days(13)"), [format!(r#"{line}"mistake", "at": "whatever it gets", "error": "many calls days with something that doesn't fit"}}"#)]);
        assert!(lines("keep many = days(clock())")[0].starts_with(&format!(r#"{line}"unsure", "why": "#)));
        assert_eq!(lines("keep many = 3"), [""; 0]);
    }

    /// Two in one line, as closures that no value names itself. The name says whose it is, and if it doesn't, nobody gets it.
    #[test]
    fn values_that_share_a_line() {
        let verdicts = |names: [&str; 2]| {
            let mut look = super::look("main.toy", &format!("{DAYS}keep good = days(3)\nkeep bad = days(13)"));
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            for (from, to) in std::iter::zip(["the start of good", "the start of bad"], names) {
                unit.symbols.iter_mut().filter(|one| &*one.name == from).for_each(|one| one.name = to.into());
            }
            unit.functions.iter_mut().skip(1).flat_map(|one| {
                one.place.line = 2;
                &mut one.blocks
            }).flat_map(|one| &mut one.steps).for_each(|one| one.place.line = 2);
            look.functions.iter_mut().skip(1).for_each(|one| (one.first, one.last, one.bodies) = (2, 2, vec![]));
            look.sources = vec![Arc::new(Source { file: "main.toy".into(), words: vec![("days".into(), 2)], left_out: vec![] })];
            answers(&look)[1..].iter().map(|one| format!("{:?}", one.types)).collect::<Vec<_>>()
        };
        let said = verdicts(["good::{closure#0}", "bad::{closure#0}"]);
        assert!(said[0].contains("Ok") && said[1].contains("Mistake"), "{said:?}");
        let said = verdicts(["{closure#0}", "{closure#1}"]);
        assert!(said.iter().all(|one| one.contains("Unsure")), "{said:?}");
    }

    /// A constant can give a closure away. Nobody knows who calls that, and with what, so it's only fine if it's right with anything.
    #[test]
    fn a_value_that_gives_a_closure_away() {
        let verdict_if = |hidden: Option<&str>, what: &str| {
            let mut look = super::look("main.toy", &format!("{DAYS}keep good = 3\nfn f(n: number) = {what}"));
            look.functions[1].hidden = hidden.map(Into::into);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let at = unit.symbols.iter().position(|one| &*one.name == "f").unwrap();
            unit.symbols[at].name = "good::{closure#0}".into();
            unit.functions.iter_mut().filter(|one| one.symbol.at() == at).for_each(|one| {
                one.place.line = 2;
                one.blocks.iter_mut().flat_map(|one| &mut one.steps).for_each(|one| one.place.line = 2);
            });
            look.functions.retain(|one| one.name != "f");
            format!("{:?}", answers(&look)[1].types)
        };
        let verdict = |what: &str| verdict_if(None, what);
        // What sets the value calls it itself, such as a constructor, and with nothing else
        let own = |last: &str| {
            let mut look = super::look("main.toy", &format!("{DAYS}fn f(n: number) = days(n)\nkeep good = f({last})"));
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.functions.iter_mut().skip(1).for_each(|one| {
                one.place.line = 3;
                one.blocks.iter_mut().flat_map(|one| &mut one.steps).for_each(|one| one.place.line = 3);
            });
            look.functions.retain(|one| one.name != "f");
            format!("{:?}", answers(&look)[1].types)
        };
        assert!(own("3").contains("Ok"), "{}", own("3"));
        assert!(own("13").contains("Mistake"), "{}", own("13"));
        assert!(verdict("days(n % 12 + 1)").contains("Ok"), "{}", verdict("days(n % 12 + 1)"));
        assert!(verdict("days(n)").contains("Unsure"), "{}", verdict("days(n)"));
        // There are others like it that nobody can see
        let others = verdict_if(Some("is generic"), "days(3)");
        assert!(others.contains("Unsure(\"is generic\")"), "{others}");
    }

    /// The library's `crash` never gives an answer, so nothing that calls it could be wrong. This one does.
    #[test]
    fn an_own_function_can_have_a_name_from_the_library() {
        assert_eq!(last_verdict("fn crash(n: number) = n\nfn f(n: number) -> 0..9 = crash(n)"), "Mistake");
        assert_eq!(last_verdict("fn f(n: number) -> 0..9 = crash(n)"), "Ok");
    }

    #[test]
    fn a_long_chain_leans_on_its_end() {
        let mut source = String::from("fn f0(n: number) -> 0..9 = n % 10\n");
        (1..60).for_each(|at| source += &format!("fn f{at}(n: number) -> 0..9 = f{}(n / 3)\n", at - 1));
        assert!(said(&source).iter().all(|one| one.ends_with("= Ok")));
    }

    #[test]
    fn a_function_can_say_what_fits() {
        assert_eq!(one("fn half(n: number if (n % 2 == 0)) -> if (it + it == n) = n / 2"), "half: nothing / - / - / if ( it + it == n ) = Ok");
        assert_eq!(one("fn half(n: number 1..2) -> if (it + it == n) = n / 2"), "half: nothing / - / - / if ( it + it == n ) = Mistake(\"n = 1\")");
        let half = "fn half(n: number if (n % 2 == 0)) = n / 2\n";
        assert_eq!(one(&format!("{half}fn f(a: number 0..9) = half(a + a)")), "f: nothing / - / - / calls half = Ok");
        assert_eq!(one(&format!("{half}fn f(a: number 7..9) = half(a * 3)")), "f: nothing / - / - / calls half = Mistake(\"a = 7\")");
    }

    /// As in C: a sum that's too big is undefined, and the line that asks stands above the ranges. Only what may come in counts for it.
    #[test]
    fn a_question_about_what_is_in_range() {
        let source = "fn f(a: number 0..100, b: number if (a + 1 < b)) -> 2..4294967295 = b - a\nfn g(a: number 0..200) = f(a, 100)\nfn h(a: number 0..98) = f(a, 100)\nfn i() = f(4294967295, 100)";
        let mut look = super::look("main.toy", source);
        look.functions[0].limits.reverse();
        for step in Arc::get_mut(&mut look.units[0]).unwrap().functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
            if let What::Math { big, .. } = &mut step.what {
                *big = Big::UndefinedU;
            }
        }
        let all: Vec<String> = answers(&look).iter().map(|one| format!("{:?}", one.types.iter().map(|one| &one.verdict).collect::<Vec<_>>())).map(|one| if one.contains("a = ") { "[Mistake]".into() } else { one }).collect();
        assert_eq!(all, ["[Ok]", "[Mistake]", "[Ok]", "[Mistake(\"whatever it gets\")]"]);
    }

    /// What's gone has left its address behind. It isn't null, but something new can lie there by now.
    #[test]
    fn the_address_of_what_is_gone() {
        let is_same = |range: &str, with_new: bool| {
            with_steps(&format!("fn f() -> {range} = 1"), |_| {}, |_, new| {
                let room = |to| What::Room { to, size: Val::Num(4, 64), align: 4, is_local: false, is_zero: true };
                let other = if with_new { Val::Reg(new + 1) } else { Val::Num(0, 64) };
                let steps = vec![
                    room(new),
                    What::Free { at: Val::Reg(new) },
                    room(new + 1),
                    What::Compare { to: new + 2, op: Compare::Equal, bits: 64, a: Val::Reg(new), b: other },
                    What::Turn { to: new + 3, how: Turn::WiderU, from: Kind::Num(1), into: Kind::Num(32), a: Val::Reg(new + 2) },
                ];
                (steps, Some(Val::Reg(new + 3)))
            })
        };
        assert_eq!([is_same("0..0", false), is_same("0..1", true)], ["Ok", "Ok"]);
        assert!(is_same("0..0", true).starts_with("Unsure"));
        assert!(is_same("1..1", false).starts_with("Mistake"));
        // It's still a multiple of the same number. C's sanitizer asks that in front of each look, and only the look is the mistake
        let lowest_bits = with_steps("fn f() -> 0..0 = 1", |_| {}, |_, new| {
            let steps = vec![
                What::Room { to: new, size: Val::Num(4, 64), align: 4, is_local: false, is_zero: true },
                What::Free { at: Val::Reg(new) },
                What::Math { to: new + 1, op: Math::And, bits: 64, a: Val::Reg(new), b: Val::Num(3, 64), big: Big::Wraps },
                What::Compare { to: new + 2, op: Compare::Differs, bits: 64, a: Val::Reg(new + 1), b: Val::Num(0, 64) },
                What::Turn { to: new + 3, how: Turn::WiderU, from: Kind::Num(1), into: Kind::Num(32), a: Val::Reg(new + 2) },
            ];
            (steps, Some(Val::Reg(new + 3)))
        });
        assert_eq!(lowest_bits, "Ok");
    }

    /// A step that has to go through all places one after the other: none of them is the one past the end, and that's the mistake.
    #[test]
    fn a_step_that_splits_forgets_no_mistake() {
        let writes = |most: u32, is_zero: bool| {
            with_steps(&format!("fn f(a: number 0..{most}) -> 1..1 = 1"), |_| {}, |function, new| {
                let steps = vec![
                    What::Room { to: new, size: Val::Num(5, 64), align: 1, is_local: false, is_zero },
                    What::Turn { to: new + 1, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: Val::Reg(function.params[0].0) },
                    What::Move { to: new + 2, from: Val::Reg(new), plus: 0, by: vec![(Val::Reg(new + 1), 1)], within: 0 },
                    What::Store { kind: Kind::Num(8), val: Val::Num(0, 8), at: Val::Reg(new + 2), null_crashes: false, is_head: false },
                ];
                (steps, None)
            })
        };
        for is_zero in [false, true] {
            assert_eq!(writes(4, is_zero), "Ok");
            assert_eq!(writes(5, is_zero), "Mistake(\"a = 5\")");
        }
    }

    /// A function that's handed over is equal to itself, and in C it may be null. Whoever calls it says that it isn't.
    #[test]
    fn a_function_that_may_be_null() {
        // Is the first input the same as (or another one than) the second, itself, or null?
        let compared = |op: Compare, other: Option<usize>, calls: bool, may_be_null: bool| {
            with_steps("fn f(a: code, b: code) -> 1..1 = 1", |unit| unit.raw_addresses = may_be_null, |function, new| {
                let param = |at: usize| Val::Reg(function.params[at].0);
                let mut steps = vec![
                    What::Compare { to: new, op, bits: 64, a: param(0), b: other.map_or(Val::Num(0, 64), param) },
                    What::Turn { to: new + 1, how: Turn::WiderU, from: Kind::Num(1), into: Kind::Num(64), a: Val::Reg(new) },
                ];
                if calls {
                    steps.insert(0, What::Call { to: None, kind: Kind::Nothing, who: Who::Value(param(0)), args: vec![], if_crash: None });
                }
                (steps, Some(Val::Reg(new + 1)))
            })
        };
        for may_be_null in [false, true] {
            assert_eq!(compared(Compare::Equal, Some(0), false, may_be_null), "Ok");
            assert!(compared(Compare::Equal, Some(1), false, may_be_null).starts_with(if may_be_null { "Mistake(\"a = null, b = a function" } else { "Unsure" }));
            assert_eq!(compared(Compare::Differs, None, true, may_be_null), "Ok");
        }
        assert_eq!(compared(Compare::Differs, None, false, false), "Ok");
        assert_eq!(compared(Compare::Differs, None, false, true), "Mistake(\"a = null, b = a function\")");
    }

    /// As in C: an address that comes in leads to such a thing, and that may be one of many. It can also be null, if somebody asks.
    #[test]
    fn an_address_that_nobody_checks() {
        // What lies there, so many bytes further on? `who` asks before whether it's null: nobody, the function itself, or another one that gets it, too
        let reads = |raw: bool, far: i64, who: &str| {
            let asks = |function: &Function, new: Reg| What::Compare { to: new, op: Compare::Equal, bits: 64, a: Val::Reg(function.params[0].0), b: Val::Num(0, 64) };
            let change = |unit: &mut Unit| {
                unit.raw_addresses = raw;
                let other = &mut unit.functions[0];
                if who == "another" {
                    let what = asks(other, Reg::after(other.registers));
                    other.registers += 1;
                    other.blocks[0].steps.insert(0, Step { place: other.place, what });
                }
            };
            with_steps("fn other(a: box) = 1\nfn f(a: box) -> 0..4294967295 = other(a)", change, |function, new| {
                let mut steps = vec![
                    What::Move { to: new + 1, from: Val::Reg(function.params[0].0), plus: far, by: vec![], within: 0 },
                    What::Load { to: new + 2, kind: Kind::Num(32), at: Val::Reg(new + 1), null_crashes: false, is_head: false },
                ];
                if who == "itself" {
                    steps.insert(0, asks(function, new));
                }
                (steps, Some(Val::Reg(new + 2)))
            })
        };
        for who in ["nobody", "another", "itself"] {
            assert_eq!(reads(false, 0, who), "Ok");
            assert_eq!(reads(false, 4, who), "Mistake(\"whatever it gets\")");
            assert_eq!(reads(true, 0, who), if who == "itself" { "Mistake(\"a = null\")" } else { "Ok" });
        }
        // What lies beside it is there, too, and can be anything
        assert_eq!([4, -4, 2].map(|far| reads(true, far, "nobody")), ["Ok"; 3]);
        let mut look = super::look("main.toy", "fn f(a: box, n: number, b: box) -> 0..0 = 0");
        assert_eq!(answers(&look)[0].points, None);
        Arc::get_mut(&mut look.units[0]).unwrap().raw_addresses = true;
        assert_eq!(answers(&look)[0].points.as_deref(), Some("a and b point to something valid wherever they're followed"));
    }

    /// What the language part takes for granted about a global goes along to everybody who has it somewhere below.
    #[test]
    fn assumptions_go_along() {
        let mut look = super::look("main.toy", "keep n = 3\nfn reads() -> 3..3 = n\nfn through() -> 4..4 = reads() + 1\nfn other() -> 3..3 = 3\nfn alone() uses nothing = n");
        let unit = Arc::get_mut(&mut look.units[0]).unwrap();
        unit.globals[0].is_constant = true;
        unit.globals[0].parts = vec![(0, Val::Num(3, 64), Kind::Num(64))];
        unit.assumed.push((unit.globals[0].symbol, "nobody changes n".into()));
        let mut saved = Saved::default();
        for _ in 0..2 {
            let all: Vec<String> = answers_with(&look, &mut saved, None).iter().flat_map(Answer::lines).collect();
            let assumes = |at: usize| all[at].contains("\"assumes\": \"nobody changes n\"");
            assert_eq!([0, 1, 2, 3].map(assumes), [true, true, false, true], "{all:#?}");
            assert!(all[1].contains("\"ok\"") && all[3].contains("\"kept\""), "{all:#?}");
        }
        drop(saved);
        // A function can take it for granted as well. If a start calls it, only the reader knows what follows from that
        for (is_start, right) in [(false, [true, true, false, false]), (true, [true, false, false, false])] {
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let reads = unit.functions[1].symbol;
            unit.assumed = vec![(reads, "nobody changes n".into())];
            unit.begins = if is_start { vec![reads] } else { vec![] };
            let all = answers(&look);
            assert_eq!([1, 2, 3, 4].map(|at: usize| !all[at].assumes.is_empty()), right);
        }
    }

    #[test]
    fn needs_and_promises() {
        assert_eq!(one("fn now() uses clock = clock()"), "now: clock / - / kept / ");
        assert_eq!(said("fn now() = clock()\nfn later() uses nothing = now() + 1")[1], "later: clock / - / broken / ");
        // Only a run that gets there breaks a promise, and only if every way has been seen, it's kept
        let f = |line: &str| said(&format!("fn now() = clock()\nfn g(by: code) = 3\nfn h(by: code) = by()\nkeep state = 5\nfn sets() = do keep state = 6 then 0\nfn f(a: number) {line}"))[4].clone();
        assert_eq!(f("uses nothing = a % 9 + g(now)"), "f: nothing / - / kept / ");
        assert_eq!(f("= a % 9 + g(now)"), "f: clock / - / - / ");
        assert_eq!(f("uses nothing = a % 9 + h(now)"), "f: clock / - / broken / ");
        assert_eq!(f("uses nothing = a % 9 + each(now)"), "f: clock / - / open / ");
        assert_eq!(f("uses nothing = if a % 1000 == 77 then now() else 1"), "f: clock / - / broken / ");
        assert_eq!(f("uses nothing = if a % 1000 == 1077 then now() else 1"), "f: nothing / - / kept / ");
        assert_eq!(f("uses prints = if a == 3 then now() else print()"), "f: clock prints / - / broken / ");
        // Nobody ever sees that it was 0 before the start, and nobody knows what's in it later on
        assert_eq!(f("uses nothing = if state == 0 then now() else 1"), "f: clock / - / open / ");
        assert_eq!(f("uses nothing = if state == 7 then now() else 1"), "f: clock / - / open / ");
        assert_eq!(one("fn asks(by: code) uses nothing = by(3)"), "asks: nothing / calls something that it's handed / open / ");
        assert_eq!(one("fn f() uses nothing = strange(3)"), "f: nothing / calls `strange`, and nobody here can see what that does / open / ");
        assert_eq!(one("fn f() uses nothing = crash()"), "f: nothing / - / kept / ");
        assert_eq!(one("fn f(by: code) = each(by)"), "f: nothing / calls something that it's handed / - / ");
    }

    /// The library of a project, with code of its own. Whoever puts 3 into something there calls it with that.
    const LIBRARY: &str = "fn plus(n: number) = n + 1\nfn asks() = clock()\nfn hidden() = strange(3)\nfn calls(by: code, n: number) = if n < 6 then n else by(n)\nfn twice(by: code) = calls(by, 7) + calls(by, 2)\nfn circle(by: code, n: number) = if n == 0 then by(n) else circle(by, n - 1)\n";

    fn with_library(source: &str, words: &[(&str, Outside)]) -> Look {
        let mut library = super::look("own.toy", LIBRARY);
        Arc::get_mut(&mut library.units[0]).unwrap().functions.iter_mut().for_each(|one| one.is_ours = false);
        let mut look = super::look("main.toy", &format!("fn now(n: number) = clock()\nfn same(n: number) = n * 2\n{source}"));
        look.troubles.iter().chain(&library.troubles).for_each(|one| panic!("{}: {}", one.line, one.what));
        look.own = Some(Arc::new(crate::lang::Own { units: library.units, outside: rustc_hash::FxHashMap::default(), told: rustc_hash::FxHashSet::default(), goes_in: rustc_hash::FxHashSet::default() }));
        Arc::make_mut(&mut look.outside).extend(words.iter().map(|one| (one.0.into(), one.1.clone())));
        look
    }

    /// The table of a language says something about a function of its library, and its code is there as well. Both are true, so only what neither of them knows is open.
    #[test]
    fn a_library_with_code_of_its_own() {
        let needs = |source: &str, words: &[(&str, Outside)]| {
            let last = answers(&with_library(source, words)).pop().unwrap();
            format!("{} / {}", last.needs.words().collect::<Vec<_>>().join(" "), last.open.as_deref().unwrap_or("-"))
        };
        assert_eq!(needs("fn f() = plus(3)", &[]), " / -");
        assert_eq!(needs("fn f() = asks()", &[]), "clock / -");
        assert_eq!(needs("fn f() = calls(same, 7)", &[]), " / -");
        assert_eq!(needs("fn f() = calls(now, 7)", &[]), "clock / -");
        assert_eq!(needs("fn f() = twice(now)", &[]), "clock / -");
        assert_eq!(needs("fn f() = circle(now, 9)", &[]), "clock / -");
        assert_eq!(needs("fn f(by: code) = calls(by, 7)", &[]), " / calls something that it's handed");
        assert!(needs("fn f() = hidden()", &[]).contains("`strange`"));
        // Nobody has looked at it yet, or it says too much: the code knows better
        let open = || Outside { open: Some("nobody has looked".into()), ..Outside::quiet() };
        assert_eq!(needs("fn f() = plus(3)", &[("plus", open())]), " / -");
        assert_eq!(needs("fn f() = calls(now, 7)", &[("calls", open())]), "clock / -");
        // And the other way round. What the table says it needs, it needs in any case
        assert_eq!(needs("fn f() = hidden()", &[("hidden", Outside::quiet())]), " / -");
        assert_eq!(needs("fn f() = plus(3)", &[("plus", Outside { needs: crate::lang::Needs::word("clock").unwrap(), ..Outside::quiet() })]), "clock / -");
    }

    /// With too many functions that are open by words, nobody looks at their code any more: that takes as much memory again, and a project that large would get no answer at all. What the words know stays.
    #[test]
    fn too_many_for_a_second_way() {
        let (most, open) = (crate::core::needs::MOST_OPEN, Outside { open: Some("nobody has looked".into()), ..Outside::quiet() });
        let known = |many: usize| {
            let source: String = (0..many).map(|at| format!("fn f{at}() = plus({at})\n")).collect();
            let all = answers(&with_library(&source, &[("plus", open.clone())]));
            (all.len(), all.iter().filter(|one| one.open.is_none()).count())
        };
        // `now` and `same` are known in any case
        assert_eq!(known(most), (most + 2, most + 2));
        assert_eq!(known(most + 1), (most + 3, 2));
    }

    /// For the search, a function of the library can go into whoever calls it. It has to stay the same program, and here the prover says whether it is.
    #[test]
    fn a_copy_inside_of_its_caller_does_the_same() {
        let many = std::cell::RefCell::new(vec![]);
        let verdicts = |source: &str, most: usize, most_in_all: usize| {
            let look = with_library(source, &[]);
            let mut all = crate::core::program::Program::new(&look).with_own().unwrap();
            let last = crate::core::program::Fun(0, look.units[0].functions.len() as u32 - 1);
            let old = all.unit(0).functions[last.1 as usize].blocks.len();
            crate::core::within::put_in(&mut all, &[last], &[most, 0], most_in_all);
            many.borrow_mut().push(all.unit(0).functions[last.1 as usize].blocks.len() - old);
            // Such a step says that it has come out of the library. Apart from that, it's like any other
            let units: Vec<Arc<Unit>> = all.units().iter().map(|one| {
                let mut one = Unit::clone(one);
                let steps = one.functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps);
                steps.filter(|one| crate::core::within::is_inside(one)).for_each(|one| one.place.file = 0);
                Arc::new(one)
            }).collect();
            units.iter().for_each(|one| assert_eq!(crate::core::faults::faults(one), [""; 0]));
            let look = Look { units, own: None, ..look };
            format!("{:?}", answers(&look).iter().rfind(|one| one.function.contains('f')).unwrap().types.iter().map(|one| &one.verdict).collect::<Vec<_>>())
        };
        for (source, want) in [
            ("fn f(n: number 0..9) -> 0..18 = calls(same, n)", "[Ok]"),
            ("fn f(n: number 0..9) -> 0..17 = calls(same, n)", "[Mistake(\"n = 9\")]"),
            ("fn f(n: number 0..9) -> 16..34 = calls(same, n) + twice(same)", "[Ok]"),
            ("fn f(n: number 0..9) -> 16..33 = calls(same, n) + twice(same)", "[Mistake(\"n = 9\")]"),
        ] {
            // As much as there's room for, and that may be only a part of it
            let found: Vec<String> = (0..80).map(|most| verdicts(source, most, usize::MAX)).collect();
            assert!(found.iter().all(|one| one == want), "{source}: {found:?}");
            let sizes = many.take();
            assert!(sizes[0] == 0 && sizes.is_sorted() && sizes.iter().collect::<std::collections::BTreeSet<_>>().len() > 1, "{source}: {sizes:?}");
            // If all of them together would be too large, nobody gets anything
            assert_eq!((verdicts(source, 6000, 3).as_str(), many.take()), (want, vec![0]), "{source}");
        }
    }

    #[test]
    fn what_nobody_knows_is_never_fine() {
        assert_eq!(one("fn f() -> 0..9 = clock()"), "f: clock / - / - / gives 0..9 = Unsure(\"it may not fit, but no input shows that\")");
        assert_eq!(last_verdict("fn f() -> 0..9 = strange()"), "Unsure");
        assert_eq!(last_verdict("fn f(a: thing) -> 0..9 = a"), "Unsure");
        // What's handed on may be called with anything
        for library in ["each", "tries", "shows"] {
            assert_eq!(last_verdict(&format!("{DAYS}fn f() = {library}(days)")), "Unsure", "{library}");
        }
        assert_eq!(last_verdict(&format!("{DAYS}fn f(by: code) = by(days)")), "Unsure");
    }

    /// Whoever may call code that nobody knows can change everything, whatever else is said about them. Only a language that says so itself knows better.
    #[test]
    fn unknown_code_can_change_everything() {
        // `n` stays as it is if nobody changes it
        let verdict = |does: Does, open: bool, calls_handed: bool, does_no_more: bool| {
            let mut look = super::look("main.toy", "keep n = 3\nfn sets() = do keep n = 4 then 0\nfn f(a: number, b: number) -> 1..1 = do keep n = 1 then do clock(a) then n");
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.globals_stay = true;
            unit.globals[0].may_get_code = false;
            let open = open.then(|| "may call what somebody has put there".into());
            *Arc::make_mut(&mut look.outside).get_mut("clock").unwrap() = Outside { does, open, calls: if calls_handed { Calls::Now } else { Calls::Nobody }, does_no_more, ..Outside::quiet() };
            answers(&look).last().unwrap().types[0].verdict == crate::core::ask::Verdict::Ok
        };
        for does in [Does::Answers, Does::Nothing, Does::Room { size: 0, is_zero: false, may_fail: true }] {
            assert!(verdict(does.clone(), false, false, false), "{does:?}");
            for (open, calls_handed) in [(true, false), (false, true), (true, true)] {
                assert!(!verdict(does.clone(), open, calls_handed, false), "{does:?} {open} {calls_handed}");
                assert!(verdict(does.clone(), open, calls_handed, true), "{does:?} {open} {calls_handed}");
            }
        }
        assert!(!verdict(Does::Anything, false, false, true));
    }

    /// A language part fills in each field of `Outside` by itself. If two of them contradict each other, the more careful one counts.
    #[test]
    fn an_outside_that_contradicts_itself() {
        use crate::core::form::{Block, Jump};
        use crate::core::words::Needs;
        // All that it says about `f`, if this is what's known about `clock`. `is_caught`: `f` catches all crashes and gives 0
        let said = |source: &str, clock: Outside, is_caught: bool, gives: Kind| {
            let mut look = super::look("main.toy", source);
            assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
            (look.numbers_stay_numbers, look.others_write_any_time) = (true, true);
            *Arc::make_mut(&mut look.outside).get_mut("clock").unwrap() = clock;
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.globals_stay = true;
            unit.globals.iter_mut().for_each(|one| one.may_get_code = false);
            let clock = unit.symbol("clock");
            for function in &mut unit.functions {
                let to = BlockId::new(function.blocks.len());
                for step in function.blocks.iter_mut().flat_map(|one| &mut one.steps) {
                    if let What::Call { who: Who::Known(name), if_crash, kind, .. } = &mut step.what && *name == clock {
                        (*if_crash, *kind) = (is_caught.then(|| Jump { to, with: vec![] }), gives.clone());
                    }
                }
                function.blocks.push(Block { params: vec![], steps: vec![], end: End::Give(Some(Val::Num(0, 32))) });
            }
            assert_eq!(crate::core::faults::faults(unit), [""; 0]);
            let said = answers(&look).pop().unwrap();
            let words: Vec<&str> = said.needs.words().collect();
            let types: Vec<String> = said.types.iter().map(|one| format!("{:?}", one.verdict).split('(').next().unwrap().to_string()).collect();
            format!("{} / {} / {}", words.join(" "), said.promise().unwrap_or("-"), types.join(" "))
        };
        let of = |does: &Does| Outside { does: does.clone(), ..Outside::quiet() };
        let calls = |does: &Does| Outside { calls: Calls::Now, ..of(does) };
        let word = |word: &str| Needs::word(word).unwrap();
        let (answers, nothing, frees, compares) = (Does::Answers, Does::Nothing, Does::Frees(1), Does::ComparesBytes);
        let room = Does::Room { size: 1, is_zero: false, may_fail: false };
        let (number, address) = (Kind::Num(32), Kind::Address);

        // Whoever may run something that nobody here knows can have changed what he's handed
        let source = "fn g(b: box) = do clock(b, 4, 4) then get(b)\nfn f() -> 1..1 = g(new(1))";
        for does in [&answers, &nothing, &room] {
            assert_eq!(said(source, of(does), false, number.clone()), " / - / Ok", "{does:?}");
            assert_eq!(said(source, calls(does), false, number.clone()), " / - / Unsure", "{does:?}");
            assert_eq!(said(source, Outside { open: Some("calls something".into()), ..of(does) }, false, number.clone()), " / - / Unsure", "{does:?}");
        }
        let source = "fn g(b: box) = do clock(b, new(4), 4) then get(b)\nfn f() -> 1..1 = g(new(1))";
        assert_eq!(said(source, calls(&compares), false, number.clone()), " / - / Unsure");
        // It may also call it, with whatever it likes, and that also counts for `does_no_more`
        for does in [&answers, &nothing, &room, &frees, &compares, &Does::Ends] {
            for does_no_more in [false, true] {
                let source = "fn days(m: number 1..12) = m\nfn f() = do clock(new(1), new(2), 4, days) then 0";
                assert_eq!(said(source, Outside { does_no_more, ..calls(does) }, false, number.clone()), " / - / Unsure", "{does:?} {does_no_more}");
            }
        }
        // While it waits, others have a turn. But nobody has given them the box
        let source = "keep n = 0\nfn f() -> 1..1 = do keep n = 1 then do clock(1, 4, 4) then n";
        let own = "fn g(b: box) = do clock(b, 4, 4) then get(b)\nfn f() -> 1..1 = g(new(1))";
        for does in [&answers, &nothing, &room] {
            assert_eq!(said(source, of(does), false, number.clone()), " / - / Ok", "{does:?}");
            assert_eq!(said(source, Outside { waits: true, ..of(does) }, false, number.clone()), " / - / Unsure", "{does:?}");
            assert_eq!(said(source, Outside { needs: word("waits"), ..of(does) }, false, number.clone()), "waits / - / Unsure", "{does:?}");
            assert_eq!(said(own, Outside { waits: true, ..of(does) }, false, number.clone()), " / - / Ok", "{does:?}");
        }
        // It puts something into its first input. Whoever says `Nothing` says that other steps do that: C's `holds.numbers`
        let source = "fn g(b: box) = do clock(b, 4, 4) then get(b)\nfn f() -> 1..1 = g(new(1))";
        for does in [&answers, &room] {
            assert_eq!(said(source, of(does), false, number.clone()), " / - / Ok", "{does:?}");
            assert_eq!(said(source, Outside { writes: Writes::Numbers, ..of(does) }, false, number.clone()), " / - / Unsure", "{does:?}");
        }
        // What a crash does on the way counts as well: somebody may catch it
        let source = "fn f() uses nothing = clock()";
        assert_eq!(said(source, of(&Does::Crashes), true, number.clone()), " / kept / ");
        assert_eq!(said(source, Outside { needs: word("prints"), ..of(&Does::Crashes) }, true, number.clone()), "prints / broken / ");
        assert_eq!(said(source, Outside { open: Some("calls something".into()), ..of(&Does::Crashes) }, true, number.clone()), " / open / ");
        assert_eq!(said("fn f(by: code) uses nothing = clock(by)", calls(&Does::Crashes), true, number.clone()), " / open / ");
        // It gives what somebody has handed it before, and that's no new room
        let source = "fn g(b: box) = do each(b) then same(b, clock(1, 4, 4))\nfn f() -> 0..0 = g(new(1))";
        assert_eq!(said(source, of(&room), false, address.clone()), " / - / Ok");
        assert_eq!(said(source, Outside { has: Has::Anything, ..of(&room) }, false, address), " / - / Unsure");
    }

    /// Nobody has said yet what a function of the library does. That's the same as if nobody had heard of it: whoever calls it is open, and nobody knows what it has changed.
    #[test]
    fn what_nobody_has_asked_about() {
        use crate::core::form::Outer;
        let with = |source: &str, one: Option<Outside>| {
            let mut look = super::look("main.toy", source);
            let table = Arc::make_mut(&mut look.outside);
            table.remove("clock");
            table.extend(one.map(|one| ("clock".into(), one)));
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            unit.globals_stay = true;
            unit.globals.iter_mut().for_each(|one| one.may_get_code = false);
            look
        };
        let quiet = || Some(Outside { does: Does::Answers, ..Outside::quiet() });
        // A call
        let calls = |one| { let said = answers(&with("fn f() uses nothing = clock()", one)).pop().unwrap(); (said.promise().unwrap_or("-").to_string(), said.open.map_or(String::new(), |one| one.to_string())) };
        assert_eq!(calls(quiet()).0, "kept");
        assert_eq!(calls(Some(Outside::unasked())), ("open".into(), format!("works with `clock`, and {}", crate::core::look::UNASKED)));
        assert_eq!(calls(None).0, "open");
        // A proof. What's in `n` may have changed
        let proves = |one| format!("{:?}", answers(&with("keep n = 3\nfn sets() = do keep n = 4 then 0\nfn f() -> 1..1 = do keep n = 1 then do clock() then n", one)).last().unwrap().types[0].verdict);
        assert_eq!(proves(quiet()), "Ok");
        assert_eq!(proves(Some(Outside::unasked())), proves(None));
        assert!(proves(None).starts_with("Unsure"), "{}", proves(None));
        // A variable that somebody else has
        let reads = |one| {
            let mut look = with("keep n = 3\nfn f() uses nothing = n", one);
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let (symbol, n) = (unit.symbol("clock"), unit.symbol("n"));
            unit.outer.push(Outer { symbol, size: 4, align: 4 });
            for step in unit.functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
                if let What::Load { at: Val::Sym(one, _), .. } = &mut step.what && *one == n {
                    *one = symbol;
                }
            }
            let said = answers(&look).pop().unwrap();
            (said.promise().unwrap_or("-").to_string(), said.open.map_or(String::new(), |one| one.to_string()))
        };
        assert_eq!(reads(quiet()).0, "kept");
        assert_eq!(reads(Some(Outside::unasked())), ("open".into(), format!("works with `clock`, and {}", crate::core::look::UNASKED)));
    }

    /// Whoever says `Answers` doesn't want anybody to look into the body, and hasn't prepared anything for that. So it stays unseen if it may do more, too.
    #[test]
    fn who_may_run_others_isnt_followed() {
        struct Library;
        impl crate::lang::Bodies for Library {
            fn find(&self, name: &str) -> Option<Arc<Unit>> {
                (name == "clock").then(|| super::look("library.toy", "fn clock() = 7").units.remove(0))
            }
        }
        let verdict = |does: Does, calls_handed: bool| {
            let mut look = super::look("main.toy", "fn f() -> 7..7 = clock()");
            *Arc::make_mut(&mut look.outside).get_mut("clock").unwrap() = Outside { does, calls: if calls_handed { Calls::Now } else { Calls::Nobody }, ..Outside::quiet() };
            look.bodies = Some(Arc::new(Library));
            format!("{:?}", answers(&look)[0].types[0].verdict)
        };
        assert_eq!([false, true].map(|one| verdict(Does::Anything, one)), ["Ok"; 2]);
        for calls_handed in [false, true] {
            assert!(verdict(Does::Answers, calls_handed).starts_with("Unsure"), "{calls_handed}");
        }
    }

    #[test]
    fn memory_and_crashes() {
        assert_eq!(one("fn first(a: text) -> 0..255 = a[0]"), "first: nothing / - / - / gives 0..255 = Ok");
        assert_eq!(last_verdict("fn digit(a: text) -> 0..9 = a[1] - 48"), "Mistake");
        assert_eq!(one("fn digit(a: text) -> 0..9 = if a[0] - 48 < 10 then a[0] - 48 else 0"), "digit: nothing / - / - / gives 0..9 = Ok");
        assert_eq!(one("fn big(a: number) -> 0..9 = 9 / (a * 0)"), "big: nothing / - / - / gives 0..9 = Ok");
    }

    #[test]
    fn a_line_that_cant_be_read_is_said() {
        for one in ["fn f(a: number 1..) = a", "fn f(a: strange) = a", "fn f(a: number) uses nothign = a", "fn f(a: number) = a a"] {
            assert_eq!(super::look("main.toy", one).troubles.len(), 1, "{one}");
        }
    }

    /// Writing into a box looks into it first, and what's in there can be one of two things. So that step happens twice, and it ended nowhere.
    #[test]
    fn a_box_with_one_of_two_things() {
        use crate::core::form::{Case, Field, Type};
        for (body, verdict) in [("do set(a, 5) then do set(b, 0) then get(a)", "Mistake"), ("do set(b, 0) then do set(a, 5) then get(a)", "Ok")] {
            let mut look = super::look("main.toy", &format!("fn f(a: box, b: box) -> 5..5 = {body}"));
            let unit = Arc::get_mut(&mut look.units[0]).unwrap();
            let at = unit.types.iter().position(|one| matches!(one, Type::Address { .. })).unwrap();
            let to = TypeId::new(unit.types.len());
            let Type::Address { to: number, .. } = std::mem::replace(&mut unit.types[at], Type::Address { to, may_be_null: false, access: crate::core::form::Access::Many }) else { unreachable!() };
            let case = |name: &str, tag| Case { name: name.into(), tag: Some(tag), fields: vec![Field { name: "0".into(), at: 0, ty: number }] };
            unit.add_type(Type::Choice { name: "Thing".into(), size: 8, tag_at: 4, tag_bits: 32, cases: vec![case("One", 0), case("Other", 1)] });
            let said = format!("{:?}", answers(&look)[0].types[0].verdict);
            assert!(said.starts_with(verdict), "{body}: {said}");
        }
    }

    /// Whoever has a box can change it, and two names can mean the same one.
    #[test]
    fn what_others_hold() {
        let is = |source: &str, verdict: &str| assert_eq!(last_verdict(source), verdict, "{source}");
        is("fn f(a: box) -> 5..5 = do set(a, 5) then get(a)", "Ok");
        is("fn f(a: box) -> 0..8 = get(a)", "Mistake");
        is("fn f(a: box) -> 0..8 = if get(a) < 9 then get(a) else 0", "Ok");
        // It may be the same box, and an example says so
        assert_eq!(one("fn f(a: box, b: box) -> 5..5 = do set(a, 5) then do set(b, 0) then get(a)"), "f: nothing / - / - / gives 5..5 = Mistake(\"b = the same one\")");
        is("fn f(a: box, b: box) -> 0..0 = same(a, b)", "Mistake");
        is("fn f(a: box, b: box) -> 1..1 = same(a, b)", "Mistake");
        is("fn f(a: box) -> 1..1 = same(a, a)", "Ok");
        is("fn f(a: box) -> 0..0 = same(a, new(5))", "Ok");
        // Also if nobody has looked into it before
        is("fn f(a: box, b: box if (get(b) < 9)) -> 0..8 = get(b)", "Ok");
        is("fn f(a: box, b: box if (get(b) < 9)) -> 0..8 = do set(a, 20) then get(b)", "Mistake");
        is("fn f(a: box, b: box) -> 0..8 = do set(a, 5) then get(b)", "Mistake");
        // Somebody else had a turn
        is("fn f(a: box) -> 5..5 = do set(a, 5) then do clock() then get(a)", "Ok");
        is("fn f(a: box) -> 5..5 = do set(a, 5) then do each(f) then get(a)", "Unsure");
        is("fn f(a: box, b: box if (get(b) < 9)) -> 0..8 = do each(f) then get(b)", "Unsure");
        // A new box belongs to whoever made it, until somebody else gets it
        let set = "fn g(a: box, b: box) = do set(a, 9) then get(b)\n";
        is(&format!("{set}fn f(a: box) -> 5..5 = g(a, new(5))"), "Ok");
        is(&format!("{set}fn f(a: box) -> 5..5 = g(new(4), new(5))"), "Ok");
        is(&format!("{set}fn f(a: box) -> 5..5 = g(new(5), a)"), "Mistake");
        is("fn g(b: box) = do each(b) then get(b)\nfn f() -> 5..5 = g(new(5))", "Unsure");
        is("fn g(b: box) = do set(b, 6) then get(b)\nfn f() -> 6..6 = g(new(5))", "Ok");
    }

    /// The compiler has left a call out, and only the text still shows it. A function with a similar name is no answer to that.
    #[test]
    fn what_the_compiler_leaves_out() {
        let mut look = super::look("main.toy", "fn days(month: number 1..12) = month\nfn daysin(x: number) = x\nfn a(x: number) = daysin(x)");
        let mut source = (*look.sources[0]).clone();
        source.words.push(("days".into(), 3));
        look.sources[0] = std::sync::Arc::new(source);
        let said = answers(&look);
        assert!(matches!(&said[2].types[..], [one] if one.what == "calls days" && matches!(one.verdict, crate::core::ask::Verdict::Unsure(_))), "{:?}", said[2].types);
    }

    /// What only another build calls has been seen by nobody.
    #[test]
    fn bodies_that_only_count_for_their_needs() {
        use super::{Look, Needs};
        use crate::core::ask::Verdict;
        let mut look = super::look("main.toy", &format!("{DAYS}fn f() = days(13 + clock())"));
        look.functions[1].only_needs = true;
        let said = answers(&look);
        assert!(said[1].needs != Needs::NOTHING);
        assert!(matches!(&said[1].types[..], [one] if one.what == "calls days" && matches!(one.verdict, Verdict::Unsure(_))), "{:?}", said[1].types);
        // The same call in the build that counts has an answer, and that's enough
        let good = super::look("main.toy", &format!("{DAYS}fn f() = days(3)"));
        let (mut both, mut other) = (good.functions.clone(), good.functions[1].clone());
        other.only_needs = true;
        both.push(other);
        let said = answers(&Look { functions: both, ..good });
        assert!(matches!(&said[1].types[..], [one] if one.verdict == Verdict::Ok), "{:?}", said[1].types);
        // A macro has written the call, and so its name doesn't stand in the text
        let mut look = two_builds(&format!("{DAYS}fn f() = 3"), &format!("{DAYS}fn f() = days(13)"));
        look.functions.iter_mut().for_each(|one| one.only_needs = one.build.take().is_some());
        Arc::get_mut(&mut look.sources[0]).unwrap().words.clear();
        let said = answers(&look);
        assert!(matches!(&said[1].types[..], [one] if matches!(one.verdict, Verdict::Unsure(_))), "{:?}", said[1].types);
        // Both call it in the same line, and one with something else
        let calls = |body: &str| {
            let mut look = two_builds(&format!("{DAYS}fn f(n: number 1..12) = days(3)"), &format!("{DAYS}fn f(n: number 1..12) = {body}"));
            look.functions.iter_mut().for_each(|one| one.only_needs = one.build.take().is_some());
            answers(&look).pop().unwrap().types.into_iter().map(|one| format!("{:?}", one.verdict)).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(calls("days(n)"), "Ok");
        assert_eq!(calls("days(n + 1)"), "Unsure(\"another build calls it here with something that may not fit\")");
        // What may come in counts there as well: only for 0, the other build prints something. And the calls in both builds are the same ones
        let text = |body: &str, last: &str| format!("fn g(n: number 1..12) uses nothing = {body}\nfn f() = g({last})\n");
        let builds = |first: &str, second: &str| {
            let mut look = two_builds(first, second);
            for one in look.functions.iter_mut().filter(|one| one.build.is_some()) {
                (one.build, one.only_needs) = (None, true);
            }
            answers(&look).into_iter().map(|one| (one.promise(), one.types.into_iter().map(|one| one.verdict).collect::<Vec<_>>())).collect::<Vec<_>>()
        };
        let prints = |when: &str| format!("if n == {when} then print() else n");
        assert_eq!(builds(&text("n", "3"), &text(&prints("0"), "3")), [(Some("kept"), vec![]), (None, vec![Verdict::Ok])]);
        assert_eq!(builds(&text("n", "3"), &text(&prints("5"), "3")), [(Some("broken"), vec![]), (None, vec![Verdict::Ok])]);
    }

    /// Behind something undefined, the path goes on as if all were well. What it doesn't come to then can still happen.
    #[test]
    fn nothing_is_fine_behind_something_undefined() {
        let said = |body: &str, uses: &str| {
            let mut look = super::look("main.toy", &format!("{DAYS}fn f(a: number){uses} = {body}"));
            let steps = Arc::get_mut(&mut look.units[0]).unwrap().functions.last_mut().unwrap().blocks.iter_mut().flat_map(|one| &mut one.steps);
            steps.for_each(|one| if let What::Math { big, .. } = &mut one.what { *big = Big::UndefinedU });
            let last = answers(&look).pop().unwrap();
            last.promise().map(String::from).unwrap_or_else(|| format!("{:?}", last.types[0].verdict).split('(').next().unwrap().into())
        };
        assert_eq!(said("if a + 1 < a then days(13) else 0", ""), "Unsure");
        assert_eq!(said("if a + 1 < a then print(3) else 0", " uses nothing"), "open");
        assert_eq!(said("a / a + days(3)", ""), "Unsure");
        // Before that, all is well
        assert_eq!(said("days(3) + a", ""), "Ok");
        assert_eq!(said("if a < 9 then days(3) else a + 7", ""), "Ok");
        assert_eq!(said("if a < 9 then a + 1 else days(3)", ""), "Ok");
    }

    /// Something undefined may happen where the machine only looks around, or in what it doesn't look into in the end. Nobody forgets it because of that.
    #[test]
    fn something_undefined_on_the_side() {
        let said = |source: &str, change: fn(&mut Look)| {
            let mut look = super::look("main.toy", &format!("{DAYS}{source}"));
            assert!(look.troubles.is_empty(), "{source}: {}", look.troubles[0].what);
            for step in Arc::get_mut(&mut look.units[0]).unwrap().functions.iter_mut().skip(1).flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
                if let What::Math { op: Math::Add | Math::DivU, big, .. } = &mut step.what {
                    *big = Big::UndefinedU;
                }
            }
            change(&mut look);
            assert_eq!(crate::core::faults::faults(&look.units[0]), [""; 0]);
            let last = answers(&look).pop().unwrap();
            let types: Vec<String> = last.types.iter().map(|one| format!("{:?}", one.verdict).split('(').next().unwrap().into()).collect();
            format!("{} {}", types.join(" "), last.promise().unwrap_or("-"))
        };
        // In the line that asks: nothing is left to come in then, or only what's fine
        assert_eq!(said("fn f(a: number if (a + 1 < a)) -> 0..0 uses nothing = days(99) * print(1)", |_| {}), "Unsure Unsure open");
        assert_eq!(said("fn f(a: number if ((if 0 < a then a + 1 else 0) < a)) -> 0..0 uses nothing = days(99) * print(1)", |_| {}), "Unsure Unsure open");
        assert_eq!(said("fn f(a: number if ((if a < 9 then a + 1 else 0) < 5)) -> 0..3 = if a < 9 then a + 0 * days(3) else 0", |_| {}), "Ok Ok -");
        assert_eq!(said("fn f(a: number if ((if a < 9 then a + 1 else 0) < 5)) -> 0..2 = if a < 9 then a + 0 * days(3) else 0", |_| {}), "Mistake Ok -");
        // In a start: only one of its ways gives an answer, but the other one can do anything
        let start = |sum: &str| format!("fn first(n: number) = if n % 2 == 1 then (if {sum} < n then 99 else 0 - 1) else 1\nkeep table = new(first(clock()))\nfn f() -> 1..1 = get(table)");
        assert_eq!(said(&start("n + 1"), |_| {}), "Unsure -");
        assert_eq!(said(&start("n"), |_| {}), "Ok -");
        // In the library, which isn't looked into when that doesn't work
        let is_library = |look: &mut Look| {
            look.functions.remove(1);
            Arc::get_mut(&mut look.units[0]).unwrap().functions[1].is_ours = false;
        };
        assert_eq!(said("fn part(n: number) = 9 / n\nfn f() = days(3) + 0 * part(3)", is_library), "Ok -");
        assert_eq!(said("fn part(n: number) = 9 / n\nfn f() = 0 * part(0) + days(3)", is_library), "Unsure -");
        assert_eq!(said("fn part(n: number) = 9 / n\nfn f(a: number) = 0 * part(a) + days(3)", is_library), "Unsure -");
        // It calls itself so often that only its line is left
        assert_eq!(said("fn part(n: number) = if n == 0 then 9 / n else part(n - 1)\nfn f(a: number) = 0 * part(a) + days(3)", |_| {}), "Unsure -");
    }

    /// Its bodies aren't all of it, such as with a generic function, so no call is fine for whoever may still come.
    #[test]
    fn calls_in_what_nobody_sees_all_of() {
        let said = |source: &str, change: fn(&mut Vec<Listed>)| {
            let mut look = super::look("main.toy", &format!("{DAYS}{source}"));
            change(&mut look.functions);
            let last = answers(&look).pop().unwrap();
            last.types.iter().map(|one| format!("{}: {:?}", one.what, one.verdict)).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(said("fn f() = days(3)", |_| {}), "calls days: Ok");
        assert_eq!(said("fn f() = days(3)", |all| all[1].hidden = Some("is generic".into())), "calls days: Unsure(\"is generic\")");
        assert!(said("fn f() = days(13)", |all| all[1].hidden = Some("is generic".into())).starts_with("calls days: Mistake"));
        // The line itself crashes, so nobody knows whether it fits
        assert_eq!(said("fn part(n: number if (12 % n < 5)) = n\nfn f() = part(6)", |_| {}), "calls part: Ok");
        assert_eq!(said("fn part(n: number if (12 % n < 5)) = n\nfn f() = part(0)", |_| {}), "calls part: Unsure(\"asks for something that crashes with this\")");
        // The compiler has only made a closure in it
        let is_closure = |all: &mut Vec<Listed>| (all[1].bodies, all[1].hidden) = (vec![], Some("has no code of its own".into()));
        assert_eq!(said("fn f() = days(200)", is_closure), "calls days: Unsure(\"has no code of its own\")");
        // `one` has nothing to say about what it gets, so nobody has to answer for a call
        let wraps = "fn one() -> 1..10 = 1\nfn wrap(a: number) = one()\nfn f() = days(1) + wrap(0)";
        let is_told = |all: &mut Vec<Listed>| all[2].hidden = Some("is generic".into());
        assert_eq!(said(wraps, is_told), "calls days: Ok");
    }

    /// A generic function and its caller in one line, and the caller has named `days`. A macro writes such lines.
    #[test]
    fn a_line_with_a_generic_function_and_its_caller() {
        let mut look = super::look("main.toy", &format!("{DAYS}fn wrap(n: number) = days(n)\nfn f() = wrap(3)"));
        for one in Arc::get_mut(&mut look.units[0]).unwrap().functions.iter_mut().skip(1) {
            one.place.line = 2;
            one.blocks.iter_mut().flat_map(|one| &mut one.steps).for_each(|one| one.place.line = 2);
        }
        look.functions.iter_mut().skip(1).for_each(|one| (one.first, one.last) = (2, 2));
        look.functions[1].hidden = Some("is generic".into());
        look.sources = vec![Arc::new(Source { file: "main.toy".into(), words: vec![("days".into(), 2)], left_out: vec![] })];
        let said: Vec<String> = answers(&look)[1..].iter().map(|one| format!("{:?}", one.types)).collect();
        assert!(said[0].contains("Unsure") && said[1].contains("Ok"), "{said:?}");
    }

    /// Whatever a language part gets wrong, nothing is fine because of that.
    #[test]
    fn faults_at_the_border_make_nothing_fine() {
        let verdict = |source: &str, change: fn(&mut Look)| {
            let mut look = super::look("main.toy", source);
            change(&mut look);
            format!("{:?}", answers(&look).pop().unwrap().types[0].verdict)
        };
        let is_missing = |look: &mut Look| look.functions.last_mut().unwrap().bodies.push("somewhere".into());
        assert_eq!(verdict("fn f() -> 1..1 = 1", is_missing), "Unsure(\"has a body that nobody can find\")");
        // The parts of a number's range stand in any order
        let is_unsorted = |look: &mut Look| {
            let types = &mut Arc::get_mut(&mut look.units[0]).unwrap().types;
            types.iter_mut().for_each(|one| if let Type::Num { only, .. } = one { *only = Some([(10, 20), (1, 5)].into()) });
        };
        assert!(verdict("fn f(a: number) -> 99..99 = a", is_unsorted).starts_with("Mistake"));
        assert_eq!(verdict("fn f(a: number) -> 1..20 = a", is_unsorted), "Ok");
        // An address is only a multiple of what it's said to be, and that may be no power of two
        for (align, is_fine) in [(4, true), (3, false), (0, false), (6, false)] {
            let mut look = super::look("main.toy", "fn f() -> 0..0 = 1");
            let function = Arc::get_mut(&mut look.units[0]).unwrap().functions.last_mut().unwrap();
            let steps = [
                What::Room { to: Reg::new(0), size: Val::Num(4, 64), align, is_local: false, is_zero: true },
                What::Math { to: Reg::new(1), op: Math::And, bits: 64, a: Val::Reg(Reg::new(0)), b: Val::Num(2, 64), big: Big::Wraps },
                What::Turn { to: Reg::new(2), how: Turn::Cut, from: Kind::Num(64), into: Kind::Num(32), a: Val::Reg(Reg::new(1)) },
            ];
            (function.registers, function.blocks[0].end) = (3, End::Give(Some(Val::Reg(Reg::new(2)))));
            function.blocks[0].steps.extend(steps.map(|what| Step { place: Place::default(), what }));
            assert_eq!(answers(&look)[0].types[0].verdict == crate::core::ask::Verdict::Ok, is_fine, "{align}");
        }
    }

    /// Some proofs fetch bodies of the library. What a function gets for an answer doesn't depend on who else is there, or comes first.
    #[test]
    fn the_others_change_nothing() {
        struct Library;
        impl crate::lang::Bodies for Library {
            fn find(&self, name: &str) -> Option<Arc<Unit>> {
                ["clock", "inner"].contains(&name).then(|| super::look("library.toy", "fn inner(n: number) = n % 5\nfn clock() = inner(3)").units.remove(0))
            }
        }
        let said = |lines: &[String]| {
            let mut look = super::look("main.toy", &lines.join("\n"));
            assert!(look.troubles.is_empty(), "{}", look.troubles[0].what);
            Arc::make_mut(&mut look.outside).get_mut("clock").unwrap().does = Does::Anything;
            look.bodies = Some(Arc::new(Library));
            let mut said: Vec<String> = answers(&look).iter().map(|one| format!("{}: {:?} {:?} {:?}", one.function, one.promise(), one.open, one.types.iter().map(|one| &one.verdict).collect::<Vec<_>>())).collect();
            said.sort();
            said
        };
        let mut lines: Vec<String> = (0..40).flat_map(|at| [format!("fn f{at}(n: number) -> 0..4 = clock() + {at} * 0"), format!("fn g{at}() uses nothing = clock()"), format!("fn h{at}() = g{at}()")]).collect();
        let together = said(&lines);
        assert_eq!(together.iter().filter(|one| one.ends_with("None None [Ok]")).count(), 40, "{together:?}");
        assert_eq!(together.iter().filter(|one| one.contains("Some(\"broken\")")).count(), 40, "{together:?}");
        let mut alone: Vec<String> = lines.chunks(3).flat_map(|one| [said(&one[..1]), said(&one[1..])].concat()).collect();
        alone.sort();
        assert_eq!(alone, together);
        lines.reverse();
        assert_eq!(said(&lines), together);
    }

    /// In a circle, each has something left for itself, whatever the others have used up.
    #[test]
    fn the_last_one_of_a_circle() {
        let sum: String = (0..8).map(|one| format!("(if n / {} % 2 == 1 then 1 else 2) + ", 1 << one)).collect();
        let source: String = (0..120).map(|at| format!("fn f{at}(n: number) -> 0..99 = if n == 999 then f{}(5) else {sum}0\n", (at + 1) % 120)).collect();
        assert_eq!(said(&source).iter().filter(|one| !one.contains("gives 0..99 = Ok")).count(), 0);
    }

    /// The example in ADAPTERS.md: `half(n)`, with a line that says `gives 0..=100`.
    #[test]
    fn the_smallest_look() {
        use super::*;
        let mut unit = Unit { files: vec!["a.x".into()], ..Unit::default() };
        let number = unit.add_type(Type::Num { bits: 32, signed: false, only: None, shown: Shown::Number });
        let symbol = unit.symbol("half");
        let place = Place { file: 0, line: 1 };
        // register 0 is n, and register 1 gets n / 2
        let step = What::Math { to: Reg::new(1), op: Math::DivU, bits: 32, a: Val::Reg(Reg::new(0)), b: Val::Num(2, 32), big: Big::Wraps };
        unit.add_function(Function {
            symbol, place, is_ours: true, looks: vec![],
            params: vec![(Reg::new(0), Kind::Num(32))],
            inputs: Ok(vec![Input { name: "n".into(), ty: number, parts: vec![Part::Loaded(0, 0)] }]),
            answer: Some(number),
            registers: 2,
            blocks: vec![Block { params: vec![], steps: vec![Step { place, what: step }], end: End::Give(Some(Val::Reg(Reg::new(1)))) }].into(),
        });
        let limit = Limit { line: 1, on: On::Answer, what: "gives 0..=100".into(), fits: Fits::Ranges(vec![(0, 100)]) };
        let half = Listed { file: "a.x".into(), name: "half".into(), first: 1, last: 1, bodies: vec!["half".into()], limits: vec![limit], ..Listed::default() };
        let look = Look { units: vec![Arc::new(unit)], functions: vec![half], ..Look::default() };
        let said = answers(&look)[0].lines().remove(0);
        assert!(said.starts_with(r#"{"file": "a.x", "function": "half", "first": 1, "last": 1, "needs": [], "open": null, "types": [{"line": 1, "what": "gives 0..=100", "verdict": "mistake", "at": "n = "#), "{said}");
    }
}
