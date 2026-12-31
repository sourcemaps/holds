//! One function of LLVM IR.

use super::debug::{Places, Types};
use super::text::{Cursor, Module, Ty};
use crate::core::form::*;
use rustc_hash::FxHashMap;

struct Reader<'m, 'a> {
    module: &'m Module<'a>,
    cursor: Cursor<'a>,
    registers: FxHashMap<&'a [u8], Reg>,
    count: u32,
    labels: FxHashMap<&'a [u8], BlockId>,
    blocks: Vec<Block>,
    /// For each block, what its registers get from each block that jumps there.
    joins: Vec<Vec<(BlockId, usize, Val)>>,
    now: BlockId,
    /// The last call never comes back.
    is_over: bool,
    place: Place,
    /// Once something is odd, nothing in this function can be trusted
    trouble: Option<Text>,
    /// How much room each variable has.
    rooms: FxHashMap<Reg, Val>,
}

/// A function whose text has been read. Its places are still the numbers behind `!dbg`, and its inputs are only what LLVM says about them.
pub struct Raw {
    symbol: SymId,
    is_private: bool,
    about: Option<u32>,
    params: Vec<Param>,
    registers: u32,
    blocks: Vec<Block>,
}

/// So that a number behind `!dbg` can be told apart from a place.
const NUMBER: u32 = u32::MAX;
const TOO_WIDE: &str = "something that's too wide to work with";
/// With `-ffast-math`, nobody can say what comes out.
const ANY_WAY: &str = "decimals that may be rounded in any way";

fn number(text: Option<&str>) -> Option<u32> {
    text?.split(|one: char| !one.is_ascii_digit()).next()?.parse().ok()
}

/// `at`: where `define` stands. Several threads do this at once, so it only looks into the module.
pub fn read(module: &Module, at: usize) -> Raw {
    // Linkage and the type of the answer come first, and the first `@` belongs to the name
    let from = memchr::memchr(b'@', &module.text[at..]).map_or(at, |one| at + one);
    let is_private = module.text[at..from].split(|one| *one == b' ').any(|one| one == b"internal" || one == b"private");
    let mut cursor = Cursor::new(module.text, from + 1);
    let symbol = module.symbols[cursor.name()];
    let mut reader = Reader {
        module, cursor, registers: FxHashMap::default(), count: 0, labels: FxHashMap::default(), blocks: vec![], joins: vec![], now: 0, is_over: false, place: Place::default(), trouble: None, rooms: FxHashMap::default(),
    };
    let params = reader.params();
    // behind the brackets: attributes, `!dbg !5`, and the bracket that opens the body
    let line = reader.cursor.line_end();
    let head = std::str::from_utf8(&reader.cursor.text[reader.cursor.at..line]).unwrap_or("");
    let about = number(head.split("!dbg !").nth(1));
    reader.cursor.at = line;
    reader.body();
    let blocks = match reader.trouble {
        // It isn't left out: it's there, and it says that nobody can read it
        Some(why) => {
            let place = about.map(|line| Place { file: NUMBER, line }).unwrap_or_default();
            vec![Block { params: vec![], steps: vec![Step { place, what: What::Unknown { to: None, kind: Kind::Nothing, why, is_harmless: false } }], end: End::Never }]
        }
        None => reader.blocks,
    };
    Raw { symbol, is_private, about, params, registers: reader.count, blocks }
}

/// Puts it into the unit, with what the debug information says.
pub fn finish<'a>(raw: Raw, unit: &mut Unit, places: &mut Places<'a, '_>, types: &mut Types<'a, '_>) {
    let Raw { symbol, is_private, about, params, registers, mut blocks } = raw;
    for block in &mut blocks {
        let crash = if let End::Crash(place) = &mut block.end { Some(place) } else { None };
        for place in block.steps.iter_mut().map(|one| &mut one.place).chain(crash).filter(|one| one.file == NUMBER) {
            *place = places.of(place.line);
        }
    }
    let place = about.map(|id| places.of(id)).unwrap_or_default();
    let (inputs, answer) = match about {
        Some(id) => inputs(id, &params, types),
        None => (Err("has no debug information".into()), None),
    };
    let is_ours = place.line > 0 && places.files[place.file as usize].1;
    unit.symbols[symbol as usize].is_private |= is_private;
    let params: Vec<(Reg, Kind)> = params.into_iter().map(|one| (one.reg, one.ty.kind())).collect();
    unit.add_function(Function { symbol, place, is_ours, params, inputs, answer, registers, blocks });
}

struct Param {
    reg: Reg,
    ty: Ty,
    /// The answer gets written there, so it's no input.
    is_answer: bool,
    is_byval: bool,
    name: String,
}

/// Which of the parameters belong to which input? The debug information has the types as people wrote them, and LLVM's types say how they were cut.
fn inputs(about: u32, params: &[Param], types: &mut Types) -> (Result<Vec<Input>, Text>, Option<TypeId>) {
    let function = types.metadata.get(about);
    let signature = types.metadata.get(function.id("type").unwrap_or(u32::MAX));
    let mut all = types.metadata.list(signature.id("types"));
    // `int sum(int count, ...)` has a last one without a type
    let gets_more = all.len() > 1 && all.last().is_some_and(|one| one.is_none());
    all.truncate(all.len() - gets_more as usize);
    let mut all = all.into_iter();
    let answer = all.next().flatten().map(|one| types.of(Some(one)));
    // Names stand in the list of variables, by their number
    let mut names: FxHashMap<u64, &str> = FxHashMap::default();
    for id in types.metadata.list(function.id("retainedNodes")).into_iter().flatten() {
        let one = types.metadata.get(id);
        if one.number("arg") > 0 {
            names.insert(one.number("arg"), one.text("name"));
        }
    }
    let odd = |what: String| (Err(what.into()), answer);
    let mut found = vec![];
    let mut at = params.iter().take_while(|one| one.is_answer).count();
    for (number, id) in all.enumerate() {
        let (mut ty, mut size) = (types.of(id), types.size(id));
        // In `int f(x) short x; { .. }`, callers hand over an `int`, and a `double` for a `float`
        if let Some(wide) = params.get(at).map(|one| one.ty.kind()).filter(|one| one.size() > size) {
            let wide = match (&types.all[ty as usize], wide) {
                (Type::Num { signed, shown, .. }, Kind::Num(bits)) => Some((Type::Num { bits, signed: *signed, only: None, shown: *shown }, bits)),
                (Type::Float { .. }, Kind::Float(bits)) => Some((Type::Float { bits }, bits)),
                _ => None,
            };
            if let Some((wide, bits)) = wide {
                (ty, size) = (types.add(wide), bits as u64 / 8);
            }
        }
        let of_llvm = params.get(at).map_or("", |one| {
            let name = one.name.as_str();
            name.strip_suffix(".0").or_else(|| name.strip_suffix(".coerce0")).or_else(|| name.strip_suffix(".coerce")).unwrap_or(name)
        });
        let of_debug = names.get(&(number as u64 + 1)).copied().unwrap_or(if of_llvm.starts_with(|one: char| one.is_ascii_digit()) { "" } else { of_llvm });
        let name: Text = if of_debug.is_empty() { format!("input {}", number + 1).into() } else { of_debug.into() };
        let mut parts = vec![];
        if size > 0 {
            let Some(first) = params.get(at) else { return odd("has inputs that the compiler passes in an odd way".into()) };
            let second_name = first.name.strip_suffix(".0").map(|base| format!("{base}.1")).or_else(|| first.name.strip_suffix(".coerce0").map(|base| format!("{base}.coerce1")));
            let is_pair = second_name.is_some_and(|next| params.get(at + 1).is_some_and(|one| one.name == next));
            if is_pair || is_split(types, id, ty, size, first, params.get(at + 1)) {
                let second = params[at + 1].ty.clone();
                parts = vec![Part::Loaded(at as u32, 0), Part::Loaded(at as u32 + 1, first.ty.size().next_multiple_of(second.align()))];
                at += 1;
            } else if first.is_byval || first.ty == Ty::Ptr && !begins_with_address(types, ty) {
                parts.push(Part::Address(at as u32));
            } else if first.ty.size() >= size || matches!(first.ty, Ty::Array(..)) {
                parts.push(Part::Loaded(at as u32, 0));
            } else {
                return odd("has inputs that the compiler passes in an odd way".into());
            }
            at += 1;
        }
        found.push(Input { name, ty, parts });
    }
    if at != params.len() {
        // a hidden one, such as the place of the caller, or a `...`
        if !params[at..].iter().all(|one| one.name.is_empty() || one.name.starts_with("caller")) {
            return odd("gets more than its text says".into());
        }
        return odd("gets something that its text doesn't show".into());
    }
    (Ok(found), answer)
}

/// Are these the two halves of one input, without names to say so? The first one alone is too small for it then.
fn is_split(types: &Types, id: Option<u32>, ty: TypeId, size: u64, first: &Param, second: Option<&Param>) -> bool {
    let is_nameless = |one: &Param| one.name.bytes().all(|one| one.is_ascii_digit());
    let Some(second) = second.filter(|one| is_nameless(first) && is_nameless(one)) else { return false };
    let fits = first.ty.size() < size && first.ty.size().next_multiple_of(second.ty.align()) + second.ty.size() <= size;
    // An address could also be the way to all of it
    fits && (first.ty != Ty::Ptr || halves(types, ty).or_else(|| members(types, id?)) == Some([0, 8]))
}

/// The same for something that the language part says nothing about. The debug information still has its parts, such as an address and a length.
fn members(types: &Types, id: u32) -> Option<[u64; 2]> {
    fn add(types: &Types, id: Option<u32>, at: u64, found: &mut Vec<u64>) -> bool {
        let one = types.metadata.get(id.unwrap_or(u32::MAX));
        match one.raw("tag") {
            Some("DW_TAG_structure_type") => types.metadata.list(one.id("elements")).into_iter().flatten().map(|one| types.metadata.get(one)).all(|one| one.raw("tag") == Some("DW_TAG_member") && add(types, one.id("baseType"), at + one.number("offset") / 8, found)),
            Some("DW_TAG_pointer_type") => { found.push(at); true }
            None if one.is("DIBasicType") => { found.push(at); true }
            _ => false,
        }
    }
    let mut found = vec![];
    add(types, Some(id), 0, &mut found).then_some(found)?.try_into().ok()
}

/// Where the two numbers or addresses lie that this consists of, if it's exactly two.
fn halves(types: &Types, ty: TypeId) -> Option<[u64; 2]> {
    fn add(types: &Types, ty: TypeId, at: u64, found: &mut Vec<u64>) -> bool {
        match &types.all[ty as usize] {
            Type::Num { .. } | Type::Float { .. } | Type::Address { .. } | Type::Code => found.push(at),
            Type::List { size: 16, address_at, count_at, .. } => found.extend([at + address_at, at + count_at]),
            Type::Struct { fields, .. } => return fields.iter().all(|one| add(types, one.ty, at + one.at, found)),
            Type::Choice { cases, .. } => return cases.iter().map(|one| &one.fields).max_by_key(|one| one.len()).is_some_and(|one| one.iter().all(|one| add(types, one.ty, at + one.at, found))),
            _ => return false,
        }
        true
    }
    let mut found = vec![];
    add(types, ty, 0, &mut found).then(|| found.sort_unstable()).and_then(|()| found.try_into().ok())
}

fn begins_with_address(types: &Types, ty: TypeId) -> bool {
    match &types.all[ty as usize] {
        Type::Address { .. } | Type::Code => true,
        Type::Unknown { size, .. } => *size == 8,
        Type::List { size, .. } => *size == 8,
        Type::Struct { size: 8, fields, .. } => fields.iter().any(|one| begins_with_address(types, one.ty)),
        Type::Choice { size: 8, cases, .. } => cases.iter().flat_map(|one| &one.fields).any(|one| begins_with_address(types, one.ty)),
        _ => false,
    }
}

impl<'a> Reader<'_, 'a> {
    fn new_register(&mut self) -> Reg {
        self.count += 1;
        self.count - 1
    }

    fn register(&mut self, name: &'a [u8]) -> Reg {
        if let Some(&known) = self.registers.get(name) {
            return known;
        }
        let new = self.new_register();
        self.registers.insert(name, new);
        new
    }

    fn label(&mut self, name: &'a [u8]) -> BlockId {
        if let Some(&known) = self.labels.get(name) {
            return known;
        }
        self.blocks.push(Block { params: vec![], steps: vec![], end: End::Never });
        self.joins.push(vec![]);
        self.labels.insert(name, self.blocks.len() as BlockId - 1);
        self.blocks.len() as BlockId - 1
    }

    fn odd(&mut self, what: impl Into<Text>) {
        self.trouble.get_or_insert(what.into());
    }

    fn params(&mut self) -> Vec<Param> {
        let mut found = vec![];
        self.cursor.eat("(");
        while !self.cursor.eat(")") && self.cursor.peek() != 0 {
            if self.cursor.eat("...") {
                continue; // see `MORE_INPUTS`
            }
            let ty = self.module.ty(&mut self.cursor);
            let mut is_answer = false;
            let mut is_byval = false;
            self.cursor.attributes(|word, _| {
                is_answer |= word == b"sret";
                is_byval |= word == b"byval";
            });
            let mut name = "".to_string();
            let reg = if self.cursor.eat("%") {
                let text = self.cursor.name();
                name = String::from_utf8_lossy(text).into();
                self.register(text)
            } else {
                self.new_register()
            };
            found.push(Param { reg, ty, is_answer, is_byval, name });
            self.cursor.eat(",");
        }
        found
    }

    fn val(&mut self, ty: &Ty) -> Val {
        let Reader { module, cursor, registers, count, .. } = self;
        let mut local = |name: &'a [u8], _: &Ty| {
            Val::Reg(*registers.entry(name).or_insert_with(|| {
                *count += 1;
                *count - 1
            }))
        };
        let val = module.val(cursor, ty, &mut local);
        if let Val::Num(0, 64) = val { ty.zero() } else { val }
    }

    fn typed(&mut self) -> (Ty, Val) {
        let ty = self.module.ty(&mut self.cursor);
        self.cursor.attributes(|_, _| {});
        let val = self.val(&ty);
        (ty, val)
    }

    fn step(&mut self, what: What) {
        let place = self.place;
        self.blocks[self.now as usize].steps.push(Step { place, what });
    }

    fn end(&mut self, end: End) {
        self.blocks[self.now as usize].end = end;
    }

    fn jump(&mut self) -> Jump {
        self.cursor.eat(",");
        self.cursor.eat("label");
        self.cursor.eat("%");
        let name = self.cursor.name();
        Jump { to: self.label(name), with: vec![] }
    }

    fn body(&mut self) {
        let text = self.cursor.text;
        let mut at = self.cursor.at + 1;
        let mut is_first = true;
        while at < text.len() && text[at] != b'}' {
            self.cursor.at = at;
            let end = self.cursor.line_end();
            let line = &text[at..end];
            if line.is_empty() || line.starts_with(b";") || line.trim_ascii_start().starts_with(b"#dbg") {
                at = end + 1;
                continue;
            }
            if line[0] != b' ' {
                let name = self.cursor.name();
                self.now = self.label(name);
                self.is_over = false;
                is_first = false;
                at = end + 1;
                continue;
            }
            if is_first {
                self.label(b"");
                is_first = false;
            }
            // `invoke` and `switch` go on in the next lines, so the number of the place is at the end of the last one
            let last = self.last_line(line, end);
            let marks = std::str::from_utf8(&text[at..last]).unwrap_or("");
            self.place = number(marks.rsplit_once(", !dbg !").map(|one| one.1)).map(|line| Place { file: NUMBER, line }).unwrap_or_default();
            self.instruction();
            at = last + 1;
        }
        self.join();
    }

    fn last_line(&self, line: &[u8], end: usize) -> usize {
        let text = self.cursor.text;
        let next = |at: usize| memchr::memchr(b'\n', &text[(at + 1).min(text.len())..]).map_or(text.len(), |one| at + 1 + one);
        let what = line.trim_ascii_start();
        if what.starts_with(b"switch ") && line.ends_with(b"[") {
            let mut at = end;
            loop {
                let to = next(at);
                if text[at + 1..to].trim_ascii_start().starts_with(b"]") || to >= text.len() {
                    return to;
                }
                at = to;
            }
        }
        let mut at = end;
        if what.starts_with(b"invoke ") || memchr::memmem::find(line, b" = invoke ").is_some() {
            return next(at);
        }
        if memchr::memmem::find(line, b" = landingpad ").is_some() {
            // `cleanup`, `catch ptr null`, `filter ..`, one in each line
            loop {
                let to = next(at);
                let more = text[at + 1..to.max(at + 1)].trim_ascii_start();
                if !(more.starts_with(b"cleanup") || more.starts_with(b"catch ") || more.starts_with(b"filter ")) {
                    return at;
                }
                at = to;
            }
        }
        end
    }

    /// Gives the jumps what the registers of their targets want.
    fn join(&mut self) {
        let joins = std::mem::take(&mut self.joins);
        let mut is_whole = true;
        let mut fill = |from: BlockId, jump: &mut Jump, blocks: &[usize]| {
            let many = blocks[jump.to as usize];
            jump.with = (0..many).filter_map(|at| joins[jump.to as usize].iter().find(|one| one.0 == from && one.1 == at).map(|one| one.2.clone())).collect();
            is_whole &= jump.with.len() == many;
        };
        let many: Vec<usize> = self.blocks.iter().map(|one| one.params.len()).collect();
        for from in 0..self.blocks.len() {
            for step in &mut self.blocks[from].steps {
                if let What::Call { if_crash: Some(jump), .. } = &mut step.what {
                    fill(from as u32, jump, &many);
                }
            }
            match &mut self.blocks[from].end {
                End::Goto(jump) => fill(from as u32, jump, &many),
                End::If { yes, no, .. } => [yes, no].into_iter().for_each(|jump| fill(from as u32, jump, &many)),
                End::Switch { cases, other, .. } => cases.iter_mut().map(|one| &mut one.1).chain([other]).for_each(|jump| fill(from as u32, jump, &many)),
                _ => {}
            }
        }
        if !is_whole {
            self.odd("has a block that nobody here can read");
        }
    }

    fn instruction(&mut self) {
        let to = if self.cursor.peek() == b'%' {
            self.cursor.at += 1;
            let name = self.cursor.name();
            self.cursor.eat("=");
            Some(self.register(name))
        } else {
            None
        };
        let word = self.cursor.word();
        let reg = to.unwrap_or(0);
        match word {
            b"call" | b"tail" | b"musttail" | b"notail" => {
                if word != b"call" {
                    self.cursor.eat("call");
                }
                self.call(to, false);
            }
            b"invoke" => self.call(to, true),
            b"alloca" => {
                self.cursor.eat("inalloca");
                let ty = self.module.ty(&mut self.cursor);
                let mut size = Val::Num(ty.size() as u128, 64);
                let mut align = ty.align();
                while self.cursor.eat(",") {
                    if self.cursor.eat("align") {
                        align = self.cursor.number().unwrap_or(1);
                    } else if self.cursor.peek() == b'i' {
                        let (many, count) = self.typed();
                        size = match (count, &many) {
                            (Val::Num(count, _), _) => Val::Num(count * ty.size() as u128, 64),
                            (count, Ty::Int(bits)) => {
                                let wide = self.widen(count, *bits as u8, 64);
                                self.math(Math::Mul, 64, wide, Val::Num(ty.size() as u128, 64))
                            }
                            _ => return self.odd("asks for an odd amount of room"),
                        };
                    } else {
                        break;
                    }
                }
                self.rooms.insert(reg, size.clone());
                self.step(What::Room { to: reg, size, align, is_local: true, is_zero: false });
            }
            b"load" => {
                self.shared();
                let ty = self.module.ty(&mut self.cursor);
                self.cursor.eat(",");
                let (_, at) = self.typed();
                if ty.is_cut() {
                    return self.unreadable(to, &ty, TOO_WIDE);
                }
                self.step(What::Load { to: reg, kind: ty.kind(), at, null_crashes: false });
            }
            b"store" => {
                self.shared();
                let (ty, val) = self.typed();
                self.cursor.eat(",");
                let (_, at) = self.typed();
                if ty.is_cut() {
                    return self.odd("stores something that's too wide to work with");
                }
                self.step(What::Store { kind: ty.kind(), val, at, null_crashes: false });
            }
            b"br" => {
                if self.cursor.peek() == b'l' {
                    let jump = self.jump();
                    return self.end(End::Goto(jump));
                }
                let (_, when) = self.typed();
                let (yes, no) = (self.jump(), self.jump());
                self.end(End::If { when, yes, no });
            }
            b"switch" => {
                let (ty, on) = self.typed();
                let other = self.jump();
                self.cursor.eat("[");
                let mut cases = vec![];
                while !self.cursor.eat("]") && self.cursor.peek() != 0 {
                    let (_, val) = self.typed();
                    let jump = self.jump();
                    let Val::Num(value, _) = val else { return self.odd("has an odd switch") };
                    cases.push((value, jump));
                }
                let Ty::Int(bits @ ..=128) = ty else { return self.odd("has an odd switch") };
                self.end(End::Switch { on, bits: bits as u8, cases, other });
            }
            b"ret" => {
                if self.cursor.eat("void") {
                    return self.end(End::Give(None));
                }
                let (_, val) = self.typed();
                self.end(End::Give(Some(val)));
            }
            b"unreachable" if self.is_over => {}
            b"unreachable" => self.end(End::Never),
            b"resume" => {
                let place = self.place;
                self.end(End::Crash(place));
            }
            b"landingpad" => {
                let ty = self.module.ty(&mut self.cursor);
                let kind = ty.kind();
                self.step(What::Unknown { to, kind, why: CAUGHT.into(), is_harmless: true });
            }
            b"getelementptr" => {
                while ["inbounds", "nuw", "nusw"].iter().any(|one| self.cursor.eat(one)) {}
                let mut inner = self.module.ty(&mut self.cursor);
                self.cursor.eat(",");
                let (_, from) = self.typed();
                let (mut plus, mut by, mut is_first) = (0i64, vec![], true);
                while self.cursor.eat(",") && self.cursor.peek() != b'!' {
                    let (index, val) = self.typed();
                    let Ty::Int(bits) = index else { return self.unreadable(to, &Ty::Ptr, "many addresses at once") };
                    let scale = if is_first {
                        inner.size() as i64
                    } else {
                        match (&inner, &val) {
                            (Ty::Struct(..), Val::Num(at, _)) => {
                                let Some((part, place)) = inner.part(*at as u64) else { return self.odd("has an odd address") };
                                plus += place as i64;
                                inner = part;
                                continue;
                            }
                            (Ty::Array(_, item) | Ty::Vector(_, item), _) => {
                                let item = Ty::clone(item);
                                let size = item.size() as i64;
                                inner = item;
                                size
                            }
                            _ => return self.odd("has an odd address"),
                        }
                    };
                    is_first = false;
                    match val {
                        Val::Num(value, _) => {
                            let shift = 128 - bits;
                            plus = plus.wrapping_add((((value << shift) as i128 >> shift) as i64).wrapping_mul(scale));
                        }
                        val => {
                            let wide = if bits < 64 { self.turned(Turn::WiderS, Kind::Num(bits as u8), Kind::Num(64), val) } else { val };
                            by.push((wide, scale));
                        }
                    }
                }
                match (&from, &by[..]) {
                    // Until 1.86, Rust made an address out of a number like that
                    (Val::Num(0, _), [(number, 1)]) if plus == 0 => {
                        let a = number.clone();
                        self.step(What::Turn { to: reg, how: Turn::Same, from: Kind::Num(64), into: Kind::Address, a });
                    }
                    _ => self.step(What::Move { to: reg, from, plus, by }),
                }
            }
            b"extractvalue" => {
                let (_, from) = self.typed();
                let at = self.indexes();
                self.step(What::Pick { to: reg, from, at });
            }
            b"insertvalue" => {
                let (_, into) = self.typed();
                self.cursor.eat(",");
                let (_, val) = self.typed();
                let at = self.indexes();
                self.step(What::Put { to: reg, into, at, val });
            }
            b"icmp" => {
                self.cursor.eat("samesign");
                let how = self.cursor.word();
                let (ty, a) = self.typed();
                self.cursor.eat(",");
                let b = self.val(&ty);
                let bits = match ty {
                    Ty::Int(bits) if bits <= 128 => bits as u8,
                    Ty::Ptr => 64,
                    _ => return self.unreadable(to, &Ty::Int(1), "a comparison of many numbers at once"),
                };
                let (op, is_turned) = match how {
                    b"eq" => (Compare::Equal, false),
                    b"ne" => (Compare::Differs, false),
                    b"ult" => (Compare::LessU, false),
                    b"ule" => (Compare::AtMostU, false),
                    b"ugt" => (Compare::LessU, true),
                    b"uge" => (Compare::AtMostU, true),
                    b"slt" => (Compare::LessS, false),
                    b"sle" => (Compare::AtMostS, false),
                    b"sgt" => (Compare::LessS, true),
                    b"sge" => (Compare::AtMostS, true),
                    _ => return self.odd("compares in an odd way"),
                };
                let (a, b) = if is_turned { (b, a) } else { (a, b) };
                self.step(What::Compare { to: reg, op, bits, a, b });
            }
            b"fcmp" => {
                let is_fast = self.fast();
                let how = self.cursor.word();
                let (ty, a) = self.typed();
                self.cursor.eat(",");
                let b = self.val(&ty);
                let (Ty::Float(bits), false) = (&ty, is_fast) else { return self.unreadable(to, &Ty::Int(1), if is_fast { ANY_WAY } else { "a comparison of many decimals at once" }) };
                self.float_compare(reg, how, *bits as u8, a, b);
            }
            b"select" => {
                let is_fast = self.fast();
                let (_, when) = self.typed();
                self.cursor.eat(",");
                let (ty, yes) = self.typed();
                self.cursor.eat(",");
                let (_, no) = self.typed();
                if is_fast {
                    return self.unreadable(to, &ty, ANY_WAY);
                }
                self.step(What::Choose { to: reg, kind: ty.kind(), when, yes, no });
            }
            b"phi" => {
                let is_fast = self.fast();
                let ty = self.module.ty(&mut self.cursor);
                let number = self.blocks[self.now as usize].params.len();
                let param = if is_fast { self.new_register() } else { reg };
                self.blocks[self.now as usize].params.push((param, ty.kind()));
                loop {
                    self.cursor.eat("[");
                    let val = self.val(&ty);
                    self.cursor.eat(",");
                    self.cursor.eat("%");
                    let name = self.cursor.name();
                    let from = self.label(name);
                    self.cursor.eat("]");
                    let now = self.now as usize;
                    self.joins[now].push((from, number, val));
                    if !self.cursor.eat(",") || self.cursor.peek() != b'[' {
                        break;
                    }
                }
                if is_fast {
                    self.unreadable(to, &ty, ANY_WAY);
                }
            }
            b"freeze" => {
                let (ty, a) = self.typed();
                self.copy(reg, ty.kind(), a);
            }
            b"fneg" => {
                let is_fast = self.fast();
                let (ty, a) = self.typed();
                let (Ty::Float(bits), false) = (&ty, is_fast) else { return self.unreadable(to, &ty, if is_fast { ANY_WAY } else { "many decimals at once" }) };
                self.step(What::FloatMath { to: reg, op: FloatMath::Negate, bits: *bits as u8, b: a.clone(), a });
            }
            b"fadd" | b"fsub" | b"fmul" | b"fdiv" | b"frem" => {
                let is_fast = self.fast();
                let (ty, a) = self.typed();
                self.cursor.eat(",");
                let b = self.val(&ty);
                let (Ty::Float(bits), false) = (&ty, is_fast) else { return self.unreadable(to, &ty, ANY_WAY) };
                let op = match word {
                    b"fadd" => FloatMath::Add,
                    b"fsub" => FloatMath::Sub,
                    b"fmul" => FloatMath::Mul,
                    b"fdiv" => FloatMath::Div,
                    _ => FloatMath::Rem,
                };
                self.step(What::FloatMath { to: reg, op, bits: *bits as u8, a, b });
            }
            b"trunc" | b"zext" | b"sext" | b"bitcast" | b"ptrtoint" | b"inttoptr" | b"fptrunc" | b"fpext" | b"uitofp" | b"sitofp" | b"ptrtoaddr" | b"addrspacecast" => {
                let (is_unsigned, is_signed) = (self.cursor.eat("nuw"), self.cursor.eat("nsw"));
                self.cursor.eat("nneg");
                let is_fast = self.fast();
                let (from, a) = self.typed();
                self.cursor.eat("to");
                let into = self.module.ty(&mut self.cursor);
                if matches!(from, Ty::Vector(..)) || matches!(into, Ty::Vector(..)) || from.is_cut() || into.is_cut() {
                    return self.unreadable(to, &into, if from.is_cut() || into.is_cut() { TOO_WIDE } else { "many numbers at once" });
                }
                if is_fast {
                    return self.unreadable(to, &into, ANY_WAY);
                }
                let how = match word {
                    b"trunc" => Turn::Cut,
                    b"zext" => Turn::WiderU,
                    b"sext" => Turn::WiderS,
                    b"fptrunc" | b"fpext" => Turn::ToFloat,
                    b"uitofp" => Turn::FromNumU,
                    b"sitofp" => Turn::FromNumS,
                    _ => Turn::Same,
                };
                let steps = &mut self.blocks[self.now as usize].steps;
                if let (Some(Step { what: What::Load { to, kind: kind @ Kind::Num(8), .. }, place }), Val::Reg(one)) = (steps.last_mut(), &a)
                    && to == one
                    && *place == self.place
                    && (how, into.kind()) == (Turn::Cut, Kind::Num(1))
                {
                    // One place in the source: something in memory that has the type `bool`. Whoever makes one out of a number does it behind the load
                    (*to, *kind) = (reg, Kind::Num(1));
                    return;
                }
                // Until 1.86, Rust doesn't say so, but it never cuts anything else down to one bit
                let is_unsigned = is_unsigned || self.module.is_rust && into.kind() == Kind::Num(1);
                self.step(What::Turn { to: reg, how, from: from.kind(), into: into.kind(), a: a.clone() });
                // The compiler promises that nothing gets lost
                if let (Kind::Num(bits), true) = (from.kind(), how == Turn::Cut && (is_unsigned || is_signed)) {
                    let (back, is_so) = (self.new_register(), self.new_register());
                    let how = if is_unsigned { Turn::WiderU } else { Turn::WiderS };
                    self.step(What::Turn { to: back, how, from: into.kind(), into: from.kind(), a: Val::Reg(reg) });
                    self.step(What::Compare { to: is_so, op: Compare::Equal, bits, a: Val::Reg(back), b: a });
                    self.step(What::Assume { is_so: Val::Reg(is_so) });
                }
            }
            b"fptoui" | b"fptosi" => {
                // what doesn't fit is undefined here, and the form's own way is one of the ways that may turn out
                let (from, a) = self.typed();
                self.cursor.eat("to");
                let into = self.module.ty(&mut self.cursor);
                let (Ty::Float(bits), Ty::Int(wide)) = (&from, &into) else { return self.unreadable(to, &into, "many numbers at once") };
                let (bits, is_signed) = (*bits as u8, word == b"fptosi");
                let half = 2f64.powi(*wide as i32 - is_signed as i32);
                let float = |value: f64| Val::Float(if bits == 32 { (value as f32).to_bits() as u64 } else { value.to_bits() }, bits);
                let whole = self.new_register();
                self.step(What::FloatMath { to: whole, op: FloatMath::Trunc, bits, a: a.clone(), b: a.clone() });
                let (low, high, both) = (self.new_register(), self.new_register(), self.new_register());
                self.step(What::FloatCompare { to: low, op: FloatCompare::AtMost, bits, a: float(if is_signed { -half } else { 0.0 }), b: Val::Reg(whole), or_nan: false });
                self.step(What::FloatCompare { to: high, op: FloatCompare::Less, bits, a: Val::Reg(whole), b: float(half), or_nan: false });
                self.step(What::Math { to: both, op: Math::And, bits: 1, a: Val::Reg(low), b: Val::Reg(high), big: Big::Wraps });
                self.step(What::Assume { is_so: Val::Reg(both) });
                self.step(What::Turn { to: reg, how: if is_signed { Turn::ToNumS } else { Turn::ToNumU }, from: from.kind(), into: into.kind(), a });
            }
            b"atomicrmw" => {
                self.others();
                self.change(reg);
            }
            b"cmpxchg" => {
                self.others();
                self.cursor.eat("weak");
                self.cursor.eat("volatile");
                let (_, at) = self.typed();
                self.cursor.eat(",");
                let (ty, should) = self.typed();
                self.cursor.eat(",");
                let (_, new) = self.typed();
                let kind = ty.kind();
                let bits = if let Ty::Int(bits) = ty { bits as u8 } else { 64 };
                let (old, is_same, put) = (self.new_register(), self.new_register(), self.new_register());
                self.step(What::Load { to: old, kind: kind.clone(), at: at.clone(), null_crashes: false });
                self.step(What::Compare { to: is_same, op: Compare::Equal, bits, a: Val::Reg(old), b: should });
                self.step(What::Choose { to: put, kind: kind.clone(), when: Val::Reg(is_same), yes: new, no: Val::Reg(old) });
                self.step(What::Store { kind, val: Val::Reg(put), at, null_crashes: false });
                self.step(What::Put { to: reg, into: Val::Many([Val::Reg(old), Val::Num(0, 1)].into()), at: vec![1], val: Val::Reg(is_same) });
            }
            b"fence" => self.others(),
            b"extractelement" | b"insertelement" | b"shufflevector" => {
                let (mut ty, _) = self.typed();
                if let (b"extractelement", Ty::Vector(_, item)) = (word, &ty) {
                    ty = Ty::clone(item);
                } else if word == b"shufflevector" {
                    // as many as the list behind it says
                    self.cursor.eat(",");
                    self.typed();
                    self.cursor.eat(",");
                    ty = match (&ty, self.module.ty(&mut self.cursor)) {
                        (Ty::Vector(_, item), Ty::Vector(many, _)) => Ty::Vector(many, item.clone()),
                        _ => Ty::Void,
                    };
                }
                self.unreadable(to, &ty, "many numbers at once");
            }
            b"va_arg" => self.unreadable(to, &Ty::Void, "a list of inputs with any length"),
            _ => self.binary(word, to),
        }
    }

    fn binary(&mut self, word: &[u8], to: Option<Reg>) {
        let reg = to.unwrap_or(0);
        let (mut nuw, mut nsw, mut exact) = (false, false, false);
        loop {
            match () {
                _ if self.cursor.eat("nuw") => nuw = true,
                _ if self.cursor.eat("nsw") => nsw = true,
                _ if self.cursor.eat("exact") || self.cursor.eat("disjoint") => exact = true,
                _ => break,
            }
        }
        let op = match word {
            b"add" => Math::Add,
            b"sub" => Math::Sub,
            b"mul" => Math::Mul,
            b"udiv" => Math::DivU,
            b"sdiv" => Math::DivS,
            b"urem" => Math::RemU,
            b"srem" => Math::RemS,
            b"and" => Math::And,
            b"or" => Math::Or,
            b"xor" => Math::Xor,
            b"shl" => Math::Shl,
            b"lshr" => Math::ShrU,
            b"ashr" => Math::ShrS,
            _ => return self.odd(format!("has an instruction that nobody here can read: {}", String::from_utf8_lossy(word))),
        };
        let (ty, a) = self.typed();
        self.cursor.eat(",");
        let b = self.val(&ty);
        let Ty::Int(bits @ ..=128) = ty else { return self.unreadable(to, &ty, "many numbers at once") };
        let bits = bits as u8;
        if exact {
            // `exact` and `disjoint` promise that nothing gets lost
            let lost = self.new_register();
            let what = match op {
                Math::Or => self.math(Math::And, bits, a.clone(), b.clone()),
                Math::ShrU | Math::ShrS => {
                    let down = self.math(Math::ShrU, bits, a.clone(), b.clone());
                    let back = self.math(Math::Shl, bits, down, b.clone());
                    self.math(Math::Xor, bits, back, a.clone())
                }
                _ => self.math(if op == Math::DivU { Math::RemU } else { Math::RemS }, bits, a.clone(), b.clone()),
            };
            self.step(What::Compare { to: lost, op: Compare::Equal, bits, a: what, b: Val::Num(0, bits) });
            self.step(What::Assume { is_so: Val::Reg(lost) });
        }
        let big = match (nsw, nuw) {
            (true, true) => Big::UndefinedBoth,
            (true, false) => Big::UndefinedS,
            (false, true) => Big::UndefinedU,
            // Dividing by 0 and shifting too far are always undefined in LLVM
            _ if matches!(op, Math::DivU | Math::DivS | Math::RemU | Math::RemS | Math::Shl | Math::ShrU | Math::ShrS) => Big::UndefinedShift,
            _ => Big::Wraps,
        };
        self.step(What::Math { to: reg, op, bits, a, b, big });
    }

    /// Something harmless with a value that nobody can say anything about.
    fn unreadable(&mut self, to: Option<Reg>, ty: &Ty, what: &str) {
        let why = format!("works with {what}").into();
        self.step(What::Unknown { to, kind: ty.kind(), why, is_harmless: true });
    }

    fn math(&mut self, op: Math, bits: u8, a: Val, b: Val) -> Val {
        let to = self.new_register();
        self.step(What::Math { to, op, bits, a, b, big: Big::Wraps });
        Val::Reg(to)
    }

    fn compared(&mut self, op: Compare, bits: u8, a: Val, b: Val) -> Val {
        let to = self.new_register();
        self.step(What::Compare { to, op, bits, a, b });
        Val::Reg(to)
    }

    fn chosen(&mut self, bits: u8, when: Val, yes: Val, no: Val) -> Val {
        let to = self.new_register();
        self.step(What::Choose { to, kind: Kind::Num(bits), when, yes, no });
        Val::Reg(to)
    }

    fn turned(&mut self, how: Turn, from: Kind, into: Kind, a: Val) -> Val {
        let to = self.new_register();
        self.step(What::Turn { to, how, from, into, a });
        Val::Reg(to)
    }

    fn widen(&mut self, a: Val, from: u8, to: u8) -> Val {
        if from == to { a } else { self.turned(if from < to { Turn::WiderU } else { Turn::Cut }, Kind::Num(from), Kind::Num(to), a) }
    }

    /// Does this stand somewhere in the rest of the line?
    fn says(&self, what: &[u8]) -> bool {
        memchr::memmem::find(&self.cursor.text[self.cursor.at..self.cursor.line_end()], what).is_some()
    }

    fn copy(&mut self, to: Reg, kind: Kind, a: Val) {
        self.step(What::Choose { to, kind, when: Val::Num(1, 1), yes: a.clone(), no: a });
    }

    fn indexes(&mut self) -> Vec<u32> {
        let mut found = vec![];
        while self.cursor.eat(",") {
            // a `!dbg` may follow
            let Some(one) = self.cursor.number() else { break };
            found.push(one as u32);
        }
        found
    }

    /// Words such as `nnan` and `contract`. True if one of them allows another result.
    fn fast(&mut self) -> bool {
        let mut is_fast = false;
        while ["nnan", "ninf", "nsz", "arcp", "contract", "afn", "reassoc", "fast"].iter().any(|one| self.cursor.eat(one)) {
            is_fast = true;
        }
        is_fast
    }

    fn float_compare(&mut self, to: Reg, how: &[u8], bits: u8, a: Val, b: Val) {
        let or_nan = how.first() == Some(&b'u');
        let (op, is_turned) = match how {
            b"oeq" | b"ueq" => (FloatCompare::Equal, false),
            b"olt" | b"ult" => (FloatCompare::Less, false),
            b"ole" | b"ule" => (FloatCompare::AtMost, false),
            b"ogt" | b"ugt" => (FloatCompare::Less, true),
            b"oge" | b"uge" => (FloatCompare::AtMost, true),
            b"ord" => (FloatCompare::Ordered, false),
            b"uno" | b"une" | b"one" => {
                // not ordered, not equal: the opposite of another one
                let op = if how == b"uno" { FloatCompare::Ordered } else { FloatCompare::Equal };
                let other = self.new_register();
                self.step(What::FloatCompare { to: other, op, bits, a, b, or_nan: how == b"one" });
                return self.step(What::Math { to, op: Math::Xor, bits: 1, a: Val::Reg(other), b: Val::Num(1, 1), big: Big::Wraps });
            }
            b"true" | b"false" => return self.copy(to, Kind::Num(1), Val::Num((how == b"true") as u128, 1)),
            _ => return self.odd("compares decimals in an odd way"),
        };
        let (a, b) = if is_turned { (b, a) } else { (a, b) };
        self.step(What::FloatCompare { to, op, bits, a, b, or_nan });
    }

    /// `load atomic volatile i8, ..`
    fn shared(&mut self) {
        if self.cursor.eat("atomic") | self.cursor.eat("volatile") {
            self.cursor.eat("volatile");
            self.others();
        }
    }

    /// Other threads may have changed something until here.
    fn others(&mut self) {
        self.step(What::Unknown { to: None, kind: Kind::Nothing, why: "waits for others".into(), is_harmless: true });
    }

    /// `atomicrmw add ptr %x, i64 1 seq_cst`: reads, calculates and writes. Nobody else comes in between.
    fn change(&mut self, to: Reg) {
        self.cursor.eat("volatile");
        let how = self.cursor.word();
        let (_, at) = self.typed();
        self.cursor.eat(",");
        let (ty, val) = self.typed();
        if ty.is_cut() {
            return self.odd("changes something that's too wide to work with");
        }
        let bits = if let Ty::Int(bits) = ty { bits as u8 } else { 64 };
        self.step(What::Load { to, kind: ty.kind(), at: at.clone(), null_crashes: false });
        let old = Val::Reg(to);
        let op = match how {
            b"xchg" => None,
            b"add" => Some(Math::Add),
            b"sub" => Some(Math::Sub),
            b"and" => Some(Math::And),
            b"or" => Some(Math::Or),
            b"xor" => Some(Math::Xor),
            b"max" | b"min" | b"umax" | b"umin" => {
                let less = self.compared(if how[0] == b'u' { Compare::LessU } else { Compare::LessS }, bits, old.clone(), val.clone());
                let is_max = how.ends_with(b"max");
                let new = if is_max { self.chosen(bits, less, val, old) } else { self.chosen(bits, less, old, val) };
                return self.step(What::Store { kind: ty.kind(), val: new, at, null_crashes: false });
            }
            _ => return self.odd("changes something in an odd way"),
        };
        let new = match op {
            Some(op) => self.math(op, bits, old, val),
            None => val,
        };
        self.step(What::Store { kind: ty.kind(), val: new, at, null_crashes: false });
    }

    /// `f(x)` in C: if nobody has ever given x a value, that's undefined. Whatever is the same as itself has one.
    fn has_to_be_set(&mut self, val: &Val, kind: Kind) {
        let (to, a, b) = (self.new_register(), val.clone(), val.clone());
        match kind {
            Kind::Num(bits) => self.step(What::Compare { to, op: Compare::Equal, bits, a, b }),
            Kind::Address => self.step(What::Compare { to, op: Compare::Equal, bits: 64, a, b }),
            Kind::Float(bits) => self.step(What::FloatCompare { to, op: FloatCompare::Equal, bits, a, b, or_nan: true }),
            _ => return,
        }
        self.step(What::Assume { is_so: Val::Reg(to) });
    }

    /// `(ptr, i32, ...)`: 2
    fn fixed_inputs(&mut self) -> Option<usize> {
        let from = self.cursor.at;
        self.cursor.skip_pair();
        let text = &self.cursor.text[from..self.cursor.at];
        let mut depth = 0;
        let mut commas = 0;
        for one in text {
            depth += matches!(one, b'(' | b'{' | b'[' | b'<') as i32 - matches!(one, b')' | b'}' | b']' | b'>') as i32;
            commas += (depth == 1 && *one == b',') as usize;
        }
        text.trim_ascii_end().ends_with(b"...)").then_some(commas)
    }

    fn call(&mut self, to: Option<Reg>, is_invoke: bool) {
        // Rust's `min` and `max` only say that nobody knows the sign of a zero
        let (is_first, is_more) = (self.cursor.eat("nsz"), self.fast());
        let only_zero = is_first && !is_more;
        let Some(answer) = to.filter(|_| is_first || is_more) else {
            self.call_as(to, is_invoke);
            return;
        };
        let inner = self.new_register();
        let ty = self.call_as(Some(inner), is_invoke);
        match ty {
            _ if self.is_over => {}
            Ty::Float(bits) if only_zero => {
                let (is_zero, minus, zero) = (self.new_register(), self.new_register(), self.new_register());
                let bits = bits as u8;
                let [plain, turned] = [0, 1 << (bits - 1)].map(|one| Val::Float(one, bits));
                self.step(What::FloatCompare { to: is_zero, op: FloatCompare::Equal, bits, a: Val::Reg(inner), b: plain.clone(), or_nan: false });
                self.unreadable(Some(minus), &Ty::Int(1), ANY_WAY);
                self.step(What::Choose { to: zero, kind: ty.kind(), when: Val::Reg(minus), yes: turned, no: plain });
                self.step(What::Choose { to: answer, kind: ty.kind(), when: Val::Reg(is_zero), yes: Val::Reg(zero), no: Val::Reg(inner) });
            }
            _ => self.unreadable(to, &ty, ANY_WAY),
        }
    }

    fn call_as(&mut self, to: Option<Reg>, is_invoke: bool) -> Ty {
        // calling convention and attributes of the answer
        loop {
            let before = self.cursor.at;
            match self.cursor.word() {
                b"cc" | b"align" => {
                    self.cursor.word();
                }
                b"range" | b"dereferenceable" | b"dereferenceable_or_null" | b"nofpclass" | b"addrspace" => {
                    self.cursor.skip_pair();
                }
                b"fastcc" | b"coldcc" | b"ccc" | b"preserve_mostcc" | b"preserve_allcc" | b"zeroext" | b"signext" | b"noundef" | b"noalias" | b"nonnull" | b"inreg" | b"tailcc" => {}
                _ => {
                    self.cursor.at = before;
                    break;
                }
            }
        }
        let ty = self.module.ty(&mut self.cursor);
        // The type of a function with `...` shows how many inputs have a name
        let fixed = if self.cursor.peek() == b'(' { self.fixed_inputs() } else { None };
        if self.cursor.eat("asm") {
            let end = self.cursor.line_end();
            let line = &self.cursor.text[self.cursor.at..end];
            // an empty one only keeps the optimizer from looking through
            let is_empty = memchr::memmem::find(line, b"\"\", ").is_some();
            let kind = ty.kind();
            if is_invoke {
                self.odd("has assembly in an odd place");
            }
            self.step(What::Unknown { to, kind, why: "has assembly in it".into(), is_harmless: is_empty && to.is_none() });
            return ty;
        }
        let is_intrinsic = self.cursor.text[self.cursor.at..].starts_with(b"@llvm.");
        let callee = self.val(&Ty::Ptr);
        let mut args: Vec<(Val, Ty)> = vec![];
        self.cursor.eat("(");
        while !self.cursor.eat(")") && self.cursor.peek() != 0 {
            if self.cursor.eat("metadata") {
                let (mut depth, text) = (0, self.cursor.text);
                while !(depth == 0 && matches!(text[self.cursor.at], b',' | b')')) {
                    depth += (text[self.cursor.at] == b'(') as i32 - (text[self.cursor.at] == b')') as i32;
                    self.cursor.at += 1;
                }
                self.cursor.eat(",");
                continue;
            }
            let (ty, val) = {
                let ty = self.module.ty(&mut self.cursor);
                let (mut copied, mut is_set) = (None, false);
                self.cursor.attributes(|word, inside| {
                    copied = if word == b"byval" { Some(inside) } else { copied.take() };
                    is_set |= word == b"noundef";
                });
                let mut val = self.val(&ty);
                if is_set && self.module.is_c && matches!(val, Val::Reg(_)) {
                    self.has_to_be_set(&val, ty.kind());
                }
                if let Some(mut inside) = copied {
                    // The other one gets a copy of its own
                    inside.eat("(");
                    let ty = self.module.ty(&mut inside);
                    let room = self.new_register();
                    let size = Val::Num(ty.size() as u128, 64);
                    self.step(What::Room { to: room, size: size.clone(), align: 16, is_local: true, is_zero: false });
                    self.step(What::Copy { to: Val::Reg(room), from: val, size, is_apart: false });
                    val = Val::Reg(room);
                }
                (ty, val)
            };
            args.push((val, ty));
            self.cursor.eat(",");
        }
        let behind = &self.cursor.text[self.cursor.at..self.cursor.line_end()];
        let never_returns = self.module.never_returns(behind);
        let mut if_crash = None;
        let mut then = None;
        if is_invoke {
            self.cursor.attributes(|_, _| {});
            if self.cursor.peek() == b'[' {
                self.cursor.skip_pair();
            }
            self.cursor.eat("to");
            then = Some(self.jump());
            self.cursor.eat("unwind");
            if_crash = Some(self.jump());
        }
        if is_intrinsic && let Val::Sym(name, _) = callee {
            let name = self.module.unit.name(name).clone();
            if self.intrinsic(&name, to, &ty, &args) {
                if let Some(then) = then.filter(|_| !self.is_over) {
                    self.end(End::Goto(then));
                }
                return ty;
            }
        }
        let who = match callee {
            Val::Sym(name, 0) => Who::Known(name),
            other => Who::Value(other),
        };
        let mut args: Vec<(Val, Kind)> = args.into_iter().map(|(val, ty)| (val, ty.kind())).collect();
        let more = args.split_off(fixed.unwrap_or(args.len()).min(args.len()));
        if !more.is_empty() {
            let who = Who::Known(self.module.symbol(MORE_INPUTS.as_bytes()));
            self.step(What::Call { to: None, kind: Kind::Nothing, who, args: more, if_crash: None });
        }
        self.step(What::Call { to, kind: ty.kind(), who, args, if_crash });
        if self.module.returns_twice.iter().any(|group| self.module.has_group(behind, group)) {
            self.step(What::Unknown { to: None, kind: Kind::Nothing, why: "calls something that can come back a second time, like `setjmp`".into(), is_harmless: false });
        }
        if never_returns {
            // Whatever stands behind it is never reached, and that's nothing undefined
            self.end(End::Crash(self.place));
            self.is_over = true;
        } else if let Some(then) = then {
            self.end(End::Goto(then));
        }
        ty
    }

    /// The functions that LLVM brings along itself. False if it's none of those that are known here.
    fn intrinsic(&mut self, name: &str, to: Option<Reg>, ty: &Ty, args: &[(Val, Ty)]) -> bool {
        let rest = name.strip_prefix("llvm.").unwrap_or_default(); // any other name if it has no place yet, see `Module::missing`
        let is = |what: &str| rest == what || rest.strip_prefix(what).is_some_and(|one| one.starts_with('.'));
        let arg = |at: usize| args.get(at).map_or(Val::Num(0, 1), |one| one.0.clone());
        let reg = to.unwrap_or(0);
        let bits = match args.first().map(|one| &one.1) {
            Some(Ty::Int(bits @ ..=128)) => *bits as u8,
            _ => 0,
        };
        let minus_one = |bits: u8| if bits == 128 { u128::MAX } else { (1 << bits) - 1 };
        const NOTHING: [&str; 11] = [
            "dbg.declare", "dbg.value", "dbg.assign", "dbg.label", "experimental.noalias.scope.decl", "prefetch", "invariant.start", "invariant.end", "donothing", "sideeffect", "va_end",
        ];
        if NOTHING.iter().any(|one| is(one)) && to.is_none() {
            return true;
        }
        if is("lifetime.start") || is("lifetime.end") {
            // Before and after its life, a variable has no value. It's always the whole one, and LLVM 22 doesn't say the size any more
            if let Some((Val::Reg(at), _)) = args.last()
                && let Some(size) = self.rooms.get(at).cloned()
            {
                self.step(What::Fill { at: Val::Reg(*at), byte: Val::Undefined(Kind::Num(8)), size });
            }
        } else if is("trap") {
            self.end(End::Crash(self.place));
            self.is_over = true;
        } else if is("ubsantrap") {
            // `-fsanitize=.. -fsanitize-trap=..`: the compiler says that what happened before is undefined
            self.end(End::Never);
            self.is_over = true;
        } else if is("assume") {
            self.step(What::Assume { is_so: arg(0) });
        } else if is("expect") || is("expect.with.probability") || is("threadlocal.address") || is("ssa.copy") || is("launder.invariant.group") || is("strip.invariant.group") {
            self.copy(reg, ty.kind(), arg(0));
        } else if is("is.constant") {
            // That's up to how much the compiler finds out. Only Rust's own library asks that there, and both answers lead to the same
            let is_so = if self.module.is_c { Val::Unknown(Kind::Num(1), "asks what the compiler knows".into()) } else { Val::Num(0, 1) };
            self.copy(reg, Kind::Num(1), is_so);
        } else if (is("memcpy") || is("memmove") || is("memset") || is("memcpy.inline") || is("memset.inline")) && args.get(3).is_some_and(|one| one.0 != Val::Num(0, 1)) {
            // `volatile`: somebody else can change it at any time
            self.others();
            return self.intrinsic(name, to, ty, &args[..3]);
        } else if is("memcpy") || is("memmove") || is("memcpy.inline") {
            // In C, the program itself has called `memcpy`, unless it's the compiler that copies a struct
            let is_apart = !is("memmove") && self.module.is_c && !self.says(b"!tbaa.struct");
            self.step(What::Copy { to: arg(0), from: arg(1), size: arg(2), is_apart });
        } else if is("memset") || is("memset.inline") {
            self.step(What::Fill { at: arg(0), byte: arg(1), size: arg(2) });
        } else if bits > 0 && matches!(*ty, Ty::Int(_) | Ty::Struct(..)) {
            return self.of_numbers(rest, reg, ty, bits, args, minus_one(bits));
        } else if let Some((Ty::Float(from), wide)) = args.first().map(|one| (&one.1, ty)) {
            let from = *from as u8;
            let one = ["floor", "ceil", "trunc", "round", "roundeven", "rint", "nearbyint", "sqrt", "fabs"].into_iter().position(|one| is(one));
            const OPS: [FloatMath; 9] = [
                FloatMath::Floor, FloatMath::Ceil, FloatMath::Trunc, FloatMath::Round, FloatMath::RoundEven, FloatMath::RoundEven, FloatMath::RoundEven, FloatMath::Sqrt, FloatMath::Absolute,
            ];
            if let Some(at) = one {
                self.step(What::FloatMath { to: reg, op: OPS[at], bits: from, a: arg(0), b: arg(0) });
            } else if let (Ty::Int(_), true) = (wide, is("fptoui.sat") || is("fptosi.sat")) {
                self.step(What::Turn { to: reg, how: if is("fptoui.sat") { Turn::ToNumU } else { Turn::ToNumS }, from: Kind::Float(from), into: ty.kind(), a: arg(0) });
            } else if ["minnum", "maxnum", "minimumnum", "maximumnum"].iter().any(|one| is(one)) {
                // the other one, if one isn't a number
                let (a, b) = if rest.starts_with("min") { (arg(0), arg(1)) } else { (arg(1), arg(0)) };
                let (less, nan) = (self.new_register(), self.new_register());
                self.step(What::FloatCompare { to: less, op: FloatCompare::Less, bits: from, a, b, or_nan: false });
                self.step(What::FloatCompare { to: nan, op: FloatCompare::Equal, bits: from, a: arg(1), b: arg(1), or_nan: false });
                let is_nan = self.math(Math::Xor, 1, Val::Reg(nan), Val::Num(1, 1));
                let mut first = self.math(Math::Or, 1, Val::Reg(less), is_nan);
                // 0.0 and -0.0 are equal. The older two may give either, and the newer ones know which is less
                let can_be_zero = |one: &Val| !matches!(one, Val::Float(bits, _) if bits << (64 - from as u32) << 1 != 0);
                if can_be_zero(&arg(0)) && can_be_zero(&arg(1)) {
                    let same = self.new_register();
                    self.step(What::FloatCompare { to: same, op: FloatCompare::Equal, bits: from, a: arg(0), b: arg(1), or_nan: false });
                    let is_first = if is("minnum") || is("maxnum") {
                        Val::Unknown(Kind::Num(1), "depends on which of 0.0 and -0.0 is less".into())
                    } else {
                        let whole = self.turned(Turn::Same, Kind::Float(from), Kind::Num(from), arg(rest.starts_with("max") as usize));
                        self.compared(Compare::LessS, from, whole, Val::Num(0, from))
                    };
                    let is_first = self.math(Math::And, 1, Val::Reg(same), is_first);
                    first = self.math(Math::Or, 1, first, is_first);
                }
                let one = self.new_register();
                self.step(What::Choose { to: one, kind: ty.kind(), when: first, yes: arg(0), no: arg(1) });
                // Out of two that are no numbers comes any that's no number, as with every sum
                self.step(What::FloatMath { to: reg, op: FloatMath::Add, bits: from, a: Val::Reg(one), b: Val::Float(1 << (from - 1), from) });
            } else if let (true, Val::Num(kinds, _)) = (is("is.fpclass"), arg(1)) {
                // With such an option, the compiler may take it for granted that there's none
                let is_left_out = |of: u128, mark: &str| kinds & of != 0 && memchr::memmem::find(self.module.text, mark.as_bytes()).is_some();
                if is_left_out(3, r#""no-nans-fp-math"="true""#) || is_left_out(1 << 2 | 1 << 9, r#""no-infs-fp-math"="true""#) {
                    self.unreadable(to, ty, ANY_WAY);
                } else if !self.is_of_kind(reg, arg(0), from, kinds as u32) {
                    self.unreadable(to, ty, "a question about the kind of a decimal");
                }
            } else if is("copysign") {
                let (whole, sign) = (Kind::Num(from), 1u128 << (from - 1));
                let a = self.turned(Turn::Same, Kind::Float(from), whole.clone(), arg(0));
                let b = self.turned(Turn::Same, Kind::Float(from), whole.clone(), arg(1));
                let a = self.math(Math::And, from, a, Val::Num(sign - 1, from));
                let b = self.math(Math::And, from, b, Val::Num(sign, from));
                let both = self.math(Math::Or, from, a, b);
                self.step(What::Turn { to: reg, how: Turn::Same, from: whole, into: ty.kind(), a: both });
            } else {
                self.unreadable(to, ty, &format!("`{}` of a decimal", rest.split('.').next().unwrap_or(rest)));
            }
        } else if name.starts_with("llvm.x86.") && !name.contains("rdtsc") && to.is_some() || is("objectsize") || is("vector.reduce") || is("ctpop") || is("usub.sat") {
            self.unreadable(to, ty, "instructions of this processor");
        } else {
            return false;
        }
        true
    }

    /// `isnan`, `isinf`, `isfinite` and so on: is this decimal one of these ten kinds? False if that's a question about its bits.
    fn is_of_kind(&mut self, to: Reg, a: Val, bits: u8, kinds: u32) -> bool {
        let is_nan = kinds & 3 != 0;
        // From the least to the greatest: infinite, normal, very small, and then up again. Each with its ends, as decimals without a sign
        let (infinite, normal, one) = if bits == 32 { (0x7f80_0000, 0x0080_0000, 1) } else { (0x7ff0_0000_0000_0000, 0x0010_0000_0000_0000, 1) };
        let above = [(one, normal - one), (normal, infinite - one), (infinite, infinite)];
        let ends: Vec<(u64, u64)> = above.iter().rev().map(|(low, high)| (high | 1 << (bits - 1), low | 1 << (bits - 1))).chain([(0, 0)]).chain(above).collect();
        // Both zeros are one place there
        let has = |at: usize| kinds >> [2, 3, 4, 5, 7, 8, 9][at] & 1 == 1;
        if kinds & 3 == 1 || kinds & 3 == 2 || kinds >> 5 & 1 != kinds >> 6 & 1 {
            return false;
        }
        let mut found = Val::Num(0, 1);
        let mut at = 0;
        while at < ends.len() {
            let many = (at..ends.len()).take_while(|one| has(*one)).count();
            if many > 0 {
                let (low, high) = (Val::Float(ends[at].0, bits), Val::Float(ends[at + many - 1].1, bits));
                let [is_above, is_below] = [(low, a.clone()), (a.clone(), high)].map(|(a, b)| {
                    let to = self.new_register();
                    self.step(What::FloatCompare { to, op: FloatCompare::AtMost, bits, a, b, or_nan: false });
                    Val::Reg(to)
                });
                let is_in = self.math(Math::And, 1, is_above, is_below);
                found = self.math(Math::Or, 1, found, is_in);
            }
            at += many + 1;
        }
        if is_nan {
            let ordered = self.new_register();
            self.step(What::FloatCompare { to: ordered, op: FloatCompare::Equal, bits, a: a.clone(), b: a, or_nan: false });
            let is_nan = self.math(Math::Xor, 1, Val::Reg(ordered), Val::Num(1, 1));
            found = self.math(Math::Or, 1, found, is_nan);
        }
        self.copy(to, Kind::Num(1), found);
        true
    }

    fn of_numbers(&mut self, rest: &str, to: Reg, ty: &Ty, bits: u8, args: &[(Val, Ty)], ones: u128) -> bool {
        let Some(name) = rest.rsplit_once('.').map(|one| one.0) else { return false };
        // this one names two types
        let name = ["ucmp", "scmp"].into_iter().find(|one| rest.starts_with(one)).unwrap_or(name);
        let kind = Kind::Num(bits);
        let (a, b) = (args[0].0.clone(), args.get(1).map_or(Val::Num(0, 1), |one| one.0.clone()));
        let number = |value: u128| Val::Num(value & ones, bits);
        let sign = number(1 << (bits - 1));
        match name {
            "umin" | "umax" | "smin" | "smax" => {
                let less = self.compared(if name.starts_with('u') { Compare::LessU } else { Compare::LessS }, bits, a.clone(), b.clone());
                let (yes, no) = if name.ends_with("min") { (a, b) } else { (b, a) };
                self.step(What::Choose { to, kind, when: less, yes, no });
            }
            // -1, 0 or 1
            "ucmp" | "scmp" => {
                let Kind::Num(wide) = ty.kind() else { return false };
                let op = if name == "ucmp" { Compare::LessU } else { Compare::LessS };
                let (less, more) = (self.compared(op, bits, a.clone(), b.clone()), self.compared(op, bits, b, a));
                let one = self.chosen(wide, more, Val::Num(1, wide), Val::Num(0, wide));
                self.step(What::Choose { to, kind: Kind::Num(wide), when: less, yes: Val::Num(u128::MAX >> (128 - wide), wide), no: one });
            }
            "abs" => {
                let below = self.compared(Compare::LessS, bits, a.clone(), number(0));
                let minus = self.math(Math::Sub, bits, number(0), a.clone());
                if b != Val::Num(0, 1) {
                    let is_fine = self.compared(Compare::Differs, bits, a.clone(), sign);
                    self.step(What::Assume { is_so: is_fine });
                }
                self.step(What::Choose { to, kind, when: below, yes: minus, no: a });
            }
            "ctpop" => self.step(What::Math { to, op: Math::Ones, bits, b: a.clone(), a, big: Big::Wraps }),
            "bitreverse" => self.step(What::Math { to, op: Math::Reversed, bits, b: a.clone(), a, big: Big::Wraps }),
            "ctlz" | "cttz" => {
                // Only whoever uses the answer does something undefined: `ffs` looks for 0 afterwards
                let is_none = (b != Val::Num(0, 1)).then(|| self.compared(Compare::Equal, bits, a.clone(), number(0)));
                let from_above = if name == "cttz" {
                    let turned = self.new_register();
                    self.step(What::Math { to: turned, op: Math::Reversed, bits, b: a.clone(), a, big: Big::Wraps });
                    Val::Reg(turned)
                } else {
                    a
                };
                let found = self.math(Math::Leading, bits, from_above.clone(), from_above);
                match is_none {
                    Some(when) => self.step(What::Choose { to, yes: Val::Undefined(kind.clone()), kind, when, no: found }),
                    None => self.copy(to, kind, found),
                }
            }
            "bswap" => {
                let mut all = number(0);
                for at in 0..bits / 8 {
                    let down = self.math(Math::ShrU, bits, a.clone(), number(at as u128 * 8));
                    let byte = self.math(Math::And, bits, down, number(255));
                    let up = self.math(Math::Shl, bits, byte, number((bits - 8 - at * 8) as u128));
                    all = self.math(Math::Or, bits, all, up);
                }
                self.copy(to, kind, all);
            }
            "fshl" | "fshr" => {
                let by = self.math(Math::RemU, bits, args[2].0.clone(), number(bits as u128));
                let rest = self.math(Math::Sub, bits, number(bits as u128), by.clone());
                let (up, down) = if name == "fshl" { (by, rest) } else { (rest, by) };
                let upper = self.math(Math::Shl, bits, a, up);
                let lower = self.math(Math::ShrU, bits, b, down);
                self.step(What::Math { to, op: Math::Or, bits, a: upper, b: lower, big: Big::Wraps });
            }
            "uadd.sat" => {
                let sum = self.math(Math::Add, bits, a.clone(), b);
                let is_big = self.compared(Compare::LessU, bits, sum.clone(), a);
                self.step(What::Choose { to, kind, when: is_big, yes: number(ones), no: sum });
            }
            "usub.sat" => {
                let less = self.compared(Compare::LessU, bits, a.clone(), b.clone());
                let far = self.math(Math::Sub, bits, a, b);
                self.step(What::Choose { to, kind, when: less, yes: number(0), no: far });
            }
            "sadd.sat" | "ssub.sat" => {
                let (sum, is_big) = self.with_sign(if name == "sadd.sat" { Math::Add } else { Math::Sub }, bits, a.clone(), b);
                let below = self.compared(Compare::LessS, bits, a, number(0));
                let edge = self.chosen(bits, below, sign, number(ones >> 1));
                self.step(What::Choose { to, kind, when: is_big, yes: edge, no: sum });
            }
            "uadd.with.overflow" | "usub.with.overflow" | "umul.with.overflow" | "sadd.with.overflow" | "ssub.with.overflow" | "smul.with.overflow" => {
                let op = match &name[1..4] {
                    "add" => Math::Add,
                    "sub" => Math::Sub,
                    _ => Math::Mul,
                };
                let (result, is_big) = if name.starts_with('s') && self.says(b"!nosanitize") {
                    // `-fsanitize=signed-integer-overflow`: that's only another way to say that it's undefined
                    let result = self.new_register();
                    self.step(What::Math { to: result, op, bits, a, b, big: Big::UndefinedS });
                    (Val::Reg(result), Val::Num(0, 1))
                } else if op == Math::Mul {
                    if bits > 64 {
                        self.unreadable(Some(to), ty, "products of very wide numbers");
                        return true;
                    }
                    let (is_signed, wide) = (name.starts_with('s'), bits * 2);
                    let how = if is_signed { Turn::WiderS } else { Turn::WiderU };
                    let (a, b) = (self.turned(how, kind.clone(), Kind::Num(wide), a), self.turned(how, kind.clone(), Kind::Num(wide), b));
                    let whole = self.math(Math::Mul, wide, a, b);
                    let cut = self.turned(Turn::Cut, Kind::Num(wide), kind.clone(), whole.clone());
                    let back = self.turned(how, kind, Kind::Num(wide), cut.clone());
                    (cut, self.compared(Compare::Differs, wide, whole, back))
                } else if name.starts_with('s') {
                    self.with_sign(op, bits, a, b)
                } else {
                    let result = self.math(op, bits, a.clone(), b.clone());
                    let is_big = if op == Math::Add { self.compared(Compare::LessU, bits, result.clone(), a) } else { self.compared(Compare::LessU, bits, a, b) };
                    (result, is_big)
                };
                self.step(What::Put { to, into: Val::Many([result, Val::Num(0, 1)].into()), at: vec![1], val: is_big });
            }
            _ => return false,
        }
        true
    }

    /// A sum or a difference, and whether it's too big with a sign: that shows in the upper bits.
    fn with_sign(&mut self, op: Math, bits: u8, a: Val, b: Val) -> (Val, Val) {
        let result = self.math(op, bits, a.clone(), b.clone());
        let zero = Val::Num(0, bits);
        let b_below = self.compared(Compare::LessS, bits, b, zero);
        // with b below zero, a sum has to get smaller, and a difference bigger. Otherwise the other way round
        let smaller = self.compared(Compare::LessS, bits, result.clone(), a.clone());
        let bigger = self.compared(Compare::LessS, bits, a, result.clone());
        let (if_below, if_not) = if op == Math::Add { (bigger, smaller) } else { (smaller, bigger) };
        // b below zero and it still went up, or b not below zero and it went down
        let is_big = self.chosen(1, b_below, if_below, if_not);
        (result, is_big)
    }
}
