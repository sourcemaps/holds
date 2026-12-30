//! The outer part of LLVM IR: names, types, values and globals. Functions are read in `function`.

use super::Dialect;
use super::debug::{Metadata, Places, Types};
use crate::core::check::in_parallel;
use crate::core::form::{Global, HIDDEN_CODE, Is, Kind, MORE_INPUTS, Outer, Place, SymId, Symbol, Text, Unit, Val, behind};
use super::function::Raw;
use rustc_hash::FxHashMap;
use std::sync::{Arc, Mutex};

/// A type as LLVM writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Void,
    Int(u32),
    Float(u32),
    Ptr,
    Array(u64, Arc<Ty>),
    Vector(u64, Arc<Ty>),
    /// (its parts, are they packed)
    Struct(Arc<[Ty]>, bool),
    /// Something that only has a name: `opaque`, `metadata`, `x86_fp80`
    Other(Text),
}

/// So many items of an array, a `Kind` can say. The compilers don't work with longer ones as one value, they only lie in memory.
const MOST_ITEMS: u64 = 4096;

impl Ty {
    pub fn align(&self) -> u64 {
        match self {
            Ty::Void => 1,
            Ty::Other(_) => self.size().max(1),
            Ty::Int(bits) => (*bits as u64).div_ceil(8).next_power_of_two().min(16),
            Ty::Float(bits) => *bits as u64 / 8,
            Ty::Ptr => 8,
            Ty::Array(_, item) => item.align(),
            Ty::Vector(..) => self.size(),
            Ty::Struct(_, true) => 1,
            Ty::Struct(all, false) => all.iter().map(Ty::align).max().unwrap_or(1),
        }
    }

    /// From the beginning of one to the beginning of the next.
    pub fn size(&self) -> u64 {
        match self {
            Ty::Void => 0,
            Ty::Other(name) => match &**name {
                "half" | "bfloat" => 2,
                "x86_fp80" | "fp128" | "ppc_fp128" => 16,
                _ => 0,
            },
            Ty::Int(bits) => (*bits as u64).div_ceil(8).next_multiple_of(self.align()),
            Ty::Float(bits) => *bits as u64 / 8,
            Ty::Ptr => 8,
            Ty::Array(many, item) => many * item.size(),
            Ty::Vector(many, item) => (many * item.size()).next_power_of_two(),
            Ty::Struct(all, _) => self.places(all).1.next_multiple_of(self.align()),
        }
    }

    /// `int all[]`: there may be more behind it.
    fn is_open_ended(&self) -> bool {
        match self {
            Ty::Array(many, item) => *many == 0 || item.is_open_ended(),
            Ty::Struct(all, _) => all.last().is_some_and(|one| one.is_open_ended()),
            _ => false,
        }
    }

    /// Where each part lies, and where the last one ends.
    fn places(&self, all: &[Ty]) -> (Vec<u64>, u64) {
        let is_packed = matches!(self, Ty::Struct(_, true));
        let (mut places, mut at) = (vec![], 0u64);
        for one in all {
            if !is_packed {
                at = at.next_multiple_of(one.align());
            }
            places.push(at);
            at += one.size();
        }
        (places, at)
    }

    /// Its `Kind` doesn't say all of it. Whoever moves such a value would lose something without a word.
    pub fn is_cut(&self) -> bool {
        match self {
            Ty::Int(bits) => *bits > 128,
            Ty::Other(_) => true,
            Ty::Array(many, item) | Ty::Vector(many, item) => *many > MOST_ITEMS || item.is_cut(),
            Ty::Struct(all, _) => all.iter().any(Ty::is_cut),
            Ty::Void | Ty::Float(_) | Ty::Ptr => false,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Ty::Void | Ty::Other(_) => Kind::Nothing,
            Ty::Int(bits) if *bits <= 128 => Kind::Num(*bits as u8),
            Ty::Int(_) => Kind::Nothing,
            Ty::Float(bits) => Kind::Float(*bits as u8),
            Ty::Ptr => Kind::Address,
            Ty::Array(many, item) | Ty::Vector(many, item) => {
                let (size, kind) = (item.size(), item.kind());
                Kind::Many((0..(*many).min(MOST_ITEMS)).map(|at| (at * size, kind.clone())).collect(), self.size())
            }
            Ty::Struct(all, _) => Kind::Many(std::iter::zip(self.places(all).0, all.iter().map(Ty::kind)).collect(), self.size()),
        }
    }

    pub fn zero(&self) -> Val {
        match self {
            Ty::Int(bits) if *bits <= 128 => Val::Num(0, *bits as u8),
            Ty::Float(bits) => Val::Float(0, *bits as u8),
            Ty::Array(many, item) | Ty::Vector(many, item) => Val::Many(vec![item.zero(); (*many).min(MOST_ITEMS) as usize].into()),
            Ty::Struct(all, _) => Val::Many(all.iter().map(Ty::zero).collect()),
            Ty::Void | Ty::Int(_) | Ty::Ptr | Ty::Other(_) => Val::Num(0, 64),
        }
    }

    /// The type and the place of a part.
    pub fn part(&self, at: u64) -> Option<(Ty, u64)> {
        match self {
            Ty::Array(_, item) | Ty::Vector(_, item) => Some((Ty::clone(item), at * item.size())),
            Ty::Struct(all, _) => Some((all.get(at as usize)?.clone(), self.places(all).0[at as usize])),
            _ => None,
        }
    }
}

/// Reads from left to right. Spaces and new lines are the same.
#[derive(Clone)]
pub struct Cursor<'a> {
    pub text: &'a [u8],
    pub at: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(text: &'a [u8], at: usize) -> Self {
        Cursor { text, at }
    }

    pub fn space(&mut self) {
        while self.text.get(self.at).is_some_and(|one| one.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    pub fn peek(&mut self) -> u8 {
        self.space();
        self.text.get(self.at).copied().unwrap_or(0)
    }

    /// Goes on if this sign or word comes next.
    pub fn eat(&mut self, what: &str) -> bool {
        self.space();
        let is = self.text[self.at..].starts_with(what.as_bytes());
        let ends = !what.ends_with(|one: char| one.is_ascii_alphanumeric()) || !self.text.get(self.at + what.len()).is_some_and(|one| is_word(*one));
        self.at += if is && ends { what.len() } else { 0 };
        is && ends
    }

    pub fn word(&mut self) -> &'a [u8] {
        self.space();
        let from = self.at;
        while self.text.get(self.at).is_some_and(|one| is_word(*one)) {
            self.at += 1;
        }
        &self.text[from..self.at]
    }

    pub fn number(&mut self) -> Option<u64> {
        std::str::from_utf8(self.word()).ok()?.parse().ok()
    }

    /// `name` or `"any name"`, behind a `@` or `%`
    pub fn name(&mut self) -> &'a [u8] {
        if self.text.get(self.at) != Some(&b'"') {
            return self.word();
        }
        let end = memchr::memchr(b'"', &self.text[self.at + 1..]).map_or(self.text.len(), |one| self.at + 1 + one);
        let name = &self.text[self.at + 1..end];
        self.at = (end + 1).min(self.text.len());
        name
    }

    pub fn line_end(&self) -> usize {
        memchr::memchr(b'\n', &self.text[self.at..]).map_or(self.text.len(), |one| self.at + one)
    }

    /// Over `( .. )` or another pair, if it comes next.
    pub fn skip_pair(&mut self) -> bool {
        let close = match self.peek() {
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            _ => return false,
        };
        let open = self.text[self.at];
        let (mut depth, mut in_text) = (0, false);
        while let Some(&one) = self.text.get(self.at) {
            self.at += 1;
            if one == b'"' {
                in_text = !in_text;
            } else if !in_text && one == open {
                depth += 1;
            } else if !in_text && one == close {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
        }
        false
    }

    /// `noundef align 8 dereferenceable(4)`, up to the value. Calls `see` for each word that has something in brackets behind it.
    pub fn attributes(&mut self, mut see: impl FnMut(&'a [u8], Cursor<'a>)) {
        loop {
            self.space();
            let before = self.at;
            if self.peek() == b'"' {
                self.name();
                if self.eat("=") {
                    self.name();
                }
                continue;
            }
            if self.peek() == b'#' {
                self.at += 1;
                self.word();
                continue;
            }
            let word = self.word();
            if word.is_empty() || !word[0].is_ascii_lowercase() || is_value(word) {
                self.at = before;
                return;
            }
            if word == b"align" || word == b"addrspace" && self.peek() != b'(' {
                self.word();
            }
            see(word, self.clone());
            if self.text.get(self.at) == Some(&b'(') {
                self.skip_pair();
            }
        }
    }
}

pub fn is_word(one: u8) -> bool {
    one.is_ascii_alphanumeric() || matches!(one, b'_' | b'.' | b'$' | b'-')
}

/// Does a value begin like this, and no attribute?
fn is_value(word: &[u8]) -> bool {
    const VALUES: [&[u8]; 26] = [
        b"true", b"false", b"null", b"none", b"undef", b"poison", b"zeroinitializer", b"getelementptr", b"ptrtoint", b"inttoptr", b"bitcast", b"trunc", b"add", b"sub", b"mul", b"xor",
        b"splat", b"blockaddress", b"asm", b"icmp", b"select", b"dso_local_equivalent", b"no_cfi", b"addrspacecast", b"ptrtoaddr", b"ptrauth",
    ];
    VALUES.contains(&word)
}

/// So many bytes are too many for one thread.
const MANY: usize = 1 << 19;

/// One file while it's being read.
pub struct Module<'a> {
    pub text: &'a [u8],
    metadata: Vec<&'a str>,
    pub named: FxHashMap<&'a [u8], Ty>,
    pub symbols: FxHashMap<&'a [u8], SymId>,
    pub unit: Unit,
    /// Where each function begins.
    functions: Vec<usize>,
    globals: Vec<usize>,
    /// Functions without a body, if the debug information says where they're declared.
    declares: Vec<usize>,
    /// What somebody mentions, and what has no line of its own here.
    missing: Mutex<Vec<&'a [u8]>>,
    /// The groups of attributes that say `noreturn`, and those with `returns_twice`.
    never_return: Vec<&'a [u8]>,
    pub returns_twice: Vec<&'a [u8]>,
    /// The tables of methods for types that have functions in them, and these types.
    tables: Vec<(usize, u32)>,
    pub is_c: bool,
    pub is_rust: bool,
}

impl<'a> Module<'a> {
    pub fn new(source: &'a str) -> Self {
        let text = source.as_bytes();
        let mut all = Module { text, metadata: vec![], named: FxHashMap::default(), symbols: FxHashMap::default(), unit: Unit::default(), functions: vec![], globals: vec![], declares: vec![], missing: Mutex::default(), never_return: vec![], returns_twice: vec![], tables: vec![], is_c: false, is_rust: false };
        let mut named = vec![];
        let mut at = 0;
        while at < text.len() {
            let end = memchr::memchr(b'\n', &text[at..]).map_or(text.len(), |one| at + one);
            match text[at] {
                b'!' if text.get(at + 1).is_some_and(u8::is_ascii_digit) => {
                    let mut cursor = Cursor::new(text, at + 1);
                    let id = cursor.number().unwrap_or(0) as usize;
                    cursor.eat("=");
                    cursor.space();
                    if all.metadata.len() <= id {
                        all.metadata.resize(id + 1, "");
                    }
                    all.metadata[id] = &source[cursor.at.min(end)..end];
                    all.is_rust |= all.metadata[id].starts_with("distinct !DICompileUnit(language: DW_LANG_Rust");
                    all.is_c |= all.metadata[id].starts_with("distinct !DICompileUnit(language: DW_LANG_C");
                }
                b'@' => {
                    all.globals.push(at);
                    all.name(at, end).into_iter().for_each(|one| all.add_symbol(one));
                }
                // Who tidies up after a crash also has such a line, and the code itself doesn't mention it
                b'd' if text[at..].starts_with(b"declare ") => {
                    all.name(at, end).filter(|one| !one.ends_with(b"_personality")).into_iter().for_each(|one| all.add_symbol(one));
                    if text[at..].starts_with(b"declare !dbg !") {
                        all.declares.push(at);
                    }
                    if text[at..end].ends_with(b", ...)") || memchr::memmem::find(&text[at..end], b", ...) ").is_some() {
                        all.add_symbol(MORE_INPUTS.as_bytes());
                    }
                }
                b'd' if text[at..].starts_with(b"define ") => {
                    if let Some(name) = all.name(at, end) {
                        all.functions.push(at);
                        all.add_symbol(name);
                    }
                    // to the bracket at the beginning of a line
                    at = memchr::memmem::find(&text[at..], b"\n}").map_or(text.len(), |one| at + one + 2);
                    continue;
                }
                b'%' => named.push(at),
                b'a' if text[at..].starts_with(b"attributes #") => {
                    let group = Cursor::new(text, at + 12).word();
                    let has = |what: &[u8]| memchr::memmem::find(&text[at..end], what).is_some();
                    if has(b" noreturn ") {
                        all.never_return.push(group);
                    }
                    if has(b" returns_twice ") {
                        all.returns_twice.push(group);
                    }
                }
                _ => {}
            }
            at = end + 1;
        }
        // Named types may mention each other in any order, so this goes on until nothing changes. No type has itself inside
        for _ in 0..=named.len() {
            let mut has_changed = false;
            for &at in &named {
                let mut cursor = Cursor::new(text, at + 1);
                let name = cursor.name();
                if cursor.eat("=") && cursor.eat("type") {
                    let ty = all.ty(&mut cursor);
                    has_changed |= all.named.insert(name, ty.clone()) != Some(ty);
                }
            }
            if !has_changed {
                break;
            }
        }
        all
    }

    /// The unit, and the functions without a body that the project declares by itself, and no header of the system.
    pub fn read(mut self, dialect: &dyn Dialect) -> (Unit, Vec<Text>) {
        self.unit.code_may_be_null = self.is_c;
        let metadata = Metadata { lines: std::mem::take(&mut self.metadata).into() };
        let mut places = Places::new(metadata.clone(), dialect);
        let mut types = Types::new(metadata, dialect);
        for at in std::mem::take(&mut self.globals) {
            self.global(at, &mut places, &mut types);
        }
        for one in self.bodies() {
            super::function::finish(one, &mut self.unit, &mut places, &mut types);
        }
        self.show_hidden(&mut types);
        let mut declared = vec![];
        for at in std::mem::take(&mut self.declares) {
            let mut cursor = Cursor::new(self.text, at + "declare !dbg !".len());
            let place = places.of(cursor.number().unwrap_or(0) as u32);
            let end = cursor.line_end();
            if let (true, Some(name)) = (places.files[place.file as usize].1, memchr::memchr(b'@', &self.text[cursor.at..end])) {
                cursor.at += name + 1;
                declared.push(String::from_utf8_lossy(cursor.name()).into());
            }
        }
        self.unit.types = types.all;
        self.unit.files = places.files.into_iter().map(|one| one.0).collect();
        (self.unit, declared)
    }

    /// Whoever has something with a closure in it as `Box<dyn Any>` may know the type and call it. Then its table names the function, behind its end.
    fn show_hidden(&mut self, types: &mut Types<'a, '_>) {
        let mut by_type: FxHashMap<u32, Vec<SymId>> = FxHashMap::default();
        for function in self.unit.functions.iter().filter(|_| !self.tables.is_empty()) {
            let Some(first) = function.inputs.as_ref().ok().and_then(|all| all.first()) else { continue };
            behind(&types.all, first.ty).into_iter().for_each(|one| by_type.entry(one).or_default().push(function.symbol));
        }
        for (at, holder) in std::mem::take(&mut self.tables) {
            let (closures, mut is_hidden) = types.hidden_in(holder);
            let mut names = vec![];
            for one in closures {
                let ty = types.of(Some(one));
                match by_type.get(&ty) {
                    Some(all) => names.extend(all),
                    None => is_hidden = true,
                }
            }
            if is_hidden {
                self.add_symbol(HIDDEN_CODE.as_bytes());
                names.push(self.symbols[HIDDEN_CODE.as_bytes()]);
            }
            let global = &mut self.unit.globals[at];
            global.parts.extend(names.into_iter().map(|one| (global.size, Val::Sym(one, 0), Kind::Nothing)));
        }
    }

    /// Do these attributes behind a call say that it never comes back?
    pub fn never_returns(&self, attributes: &[u8]) -> bool {
        attributes.starts_with(b" noreturn") || self.never_return.iter().any(|group| self.has_group(attributes, group))
    }

    pub fn has_group(&self, attributes: &[u8], group: &[u8]) -> bool {
        memchr::memchr_iter(b'#', attributes).any(|at| Cursor::new(attributes, at + 1).word() == group)
    }

    /// The name that this line is about.
    fn name(&self, from: usize, to: usize) -> Option<&'a [u8]> {
        let at = memchr::memchr(b'@', &self.text[from..to])?;
        Some(Cursor::new(self.text, from + at + 1).name())
    }

    /// Any other number if it has no place yet. Then everything gets read once more.
    pub fn symbol(&self, name: &'a [u8]) -> SymId {
        self.symbols.get(name).copied().unwrap_or_else(|| {
            self.missing.lock().unwrap().push(name);
            0
        })
    }

    fn add_symbol(&mut self, name: &'a [u8]) {
        self.symbols.entry(name).or_insert_with(|| {
            self.unit.symbols.push(Symbol { name: String::from_utf8_lossy(name).into(), is: Is::Elsewhere, is_private: false });
            self.unit.symbols.len() as SymId - 1
        });
    }

    /// Whoever has cut this out of a bigger file may have left out the lines that say what the others are. True: then it has to be read once more.
    fn add_missing(&mut self) -> bool {
        let mut missing = std::mem::take(&mut *self.missing.lock().unwrap());
        missing.sort(); // several threads have found them
        missing.iter().for_each(|one| self.add_symbol(one));
        !missing.is_empty()
    }

    /// The functions, as they stand there.
    fn bodies(&mut self) -> Vec<Raw> {
        loop {
            // A module of the source comes as one file, however big it is
            let parts: Vec<&[usize]> = self.functions.chunks(if self.text.len() > MANY { 64 } else { usize::MAX }).collect();
            let read = |part: &&[usize]| part.iter().map(|&at| super::function::read(self, at)).collect::<Vec<_>>();
            let raw = if parts.len() > 1 { in_parallel(&parts, read) } else { parts.iter().map(read).collect() };
            let raw = raw.into_iter().flatten().collect();
            if !self.add_missing() {
                return raw;
            }
        }
    }

    pub fn ty(&self, cursor: &mut Cursor<'a>) -> Ty {
        let list = |all: &Self, cursor: &mut Cursor<'a>, close: &str| {
            let mut found = vec![];
            while !cursor.eat(close) && cursor.peek() != 0 {
                found.push(all.ty(cursor));
                cursor.eat(",");
            }
            found
        };
        match cursor.peek() {
            b'{' => {
                cursor.at += 1;
                Ty::Struct(list(self, cursor, "}").into(), false)
            }
            b'<' => {
                cursor.at += 1;
                if cursor.eat("{") {
                    let all = list(self, cursor, "}");
                    cursor.eat(">");
                    return Ty::Struct(all.into(), true);
                }
                self.many(cursor, ">", Ty::Vector)
            }
            b'[' => {
                cursor.at += 1;
                self.many(cursor, "]", Ty::Array)
            }
            b'%' => {
                cursor.at += 1;
                let name = cursor.name();
                self.named.get(name).cloned().unwrap_or_else(|| Ty::Other(String::from_utf8_lossy(name).into()))
            }
            _ => match cursor.word() {
                b"ptr" => {
                    if cursor.eat("addrspace") {
                        cursor.skip_pair();
                    }
                    Ty::Ptr
                }
                b"void" => Ty::Void,
                b"float" => Ty::Float(32),
                b"double" => Ty::Float(64),
                word => match word.strip_prefix(b"i").and_then(|one| std::str::from_utf8(one).ok()?.parse().ok()) {
                    Some(bits) => Ty::Int(bits),
                    None => Ty::Other(String::from_utf8_lossy(word).into()),
                },
            },
        }
    }

    fn many(&self, cursor: &mut Cursor<'a>, close: &str, make: fn(u64, Arc<Ty>) -> Ty) -> Ty {
        let count = cursor.number().unwrap_or(0);
        cursor.eat("x");
        let item = self.ty(cursor);
        cursor.eat(close);
        make(count, item.into())
    }

    /// A sum of addresses, or a question about them, if it's always the same.
    fn folded(&self, how: &[u8], a: Val, b: Val) -> Option<Val> {
        // One that's only declared weakly may be null
        let is_there = |one: SymId| self.unit.symbols[one as usize].is != Is::Elsewhere || self.unit.outer.iter().any(|other| other.symbol == one);
        Some(match (how, a, b) {
            (b"add", Val::Sym(name, far), Val::Num(more, 64)) => Val::Sym(name, far.wrapping_add(more as i64)),
            (b"sub", Val::Sym(name, far), Val::Num(less, 64)) => Val::Sym(name, far.wrapping_sub(less as i64)),
            (b"sub", Val::Sym(name, far), Val::Sym(other, near)) if name == other => Val::Num(far.wrapping_sub(near) as u64 as u128, 64),
            (b"eq" | b"ne", Val::Sym(name, 0..0x7fff_ffff), Val::Num(0, 64)) if is_there(name) => Val::Num((how == b"ne") as u128, 1),
            (b"eq" | b"ne", Val::Sym(name, far), Val::Sym(other, near)) if name == other => Val::Num(((far == near) == (how == b"eq")) as u128, 1),
            _ => return None,
        })
    }

    /// A value of this type. `local`: gives the register for a name behind `%`.
    pub fn val(&self, cursor: &mut Cursor<'a>, ty: &Ty, local: &mut dyn FnMut(&'a [u8], &Ty) -> Val) -> Val {
        let odd = |what: &str| Val::Unknown(ty.kind(), format!("has a value that nobody here can read: {what}").into());
        match cursor.peek() {
            b'%' => {
                cursor.at += 1;
                let name = cursor.name();
                return local(name, ty);
            }
            b'@' => {
                cursor.at += 1;
                let name = cursor.name();
                return Val::Sym(self.symbol(name), 0);
            }
            b'c' if cursor.text.get(cursor.at + 1) == Some(&b'"') => {
                cursor.at += 1;
                let bytes = bytes_of(cursor.name());
                return Val::Many(bytes.iter().map(|one| Val::Num(*one as u128, 8)).collect());
            }
            sign @ (b'{' | b'[' | b'<') => {
                cursor.at += 1;
                let is_packed = sign == b'<' && cursor.eat("{");
                let close = if is_packed || sign == b'{' { "}" } else if sign == b'[' { "]" } else { ">" };
                let mut all = vec![];
                while !cursor.eat(close) && cursor.peek() != 0 {
                    let ty = self.ty(cursor);
                    all.push(self.val(cursor, &ty, local));
                    cursor.eat(",");
                }
                if is_packed {
                    cursor.eat(">");
                }
                return Val::Many(all.into());
            }
            _ => {}
        }
        let word = cursor.word();
        match word {
            b"true" => Val::Num(1, 1),
            b"false" => Val::Num(0, 1),
            b"null" | b"none" => Val::Num(0, 64),
            b"undef" | b"poison" => Val::Undefined(ty.kind()),
            b"zeroinitializer" => ty.zero(),
            b"splat" => {
                cursor.eat("(");
                let item = self.ty(cursor);
                let val = self.val(cursor, &item, local);
                cursor.eat(")");
                let Ty::Vector(many, _) = ty else { return odd("splat") };
                Val::Many((0..*many).map(|_| val.clone()).collect())
            }
            b"getelementptr" => {
                loop {
                    if cursor.eat("inrange") {
                        cursor.skip_pair(); // how far around it somebody may go
                    } else if !["inbounds", "nuw", "nusw"].iter().any(|one| cursor.eat(one)) {
                        break;
                    }
                }
                cursor.eat("(");
                let mut inner = self.ty(cursor);
                cursor.eat(",");
                self.ty(cursor);
                let base = self.val(cursor, &Ty::Ptr, local);
                // Whatever stands in there has to be read to its end, or the next one begins too early
                let (mut far, mut number_of, mut is_first) = (Some(0i64), None, true);
                while cursor.eat(",") {
                    let index = self.ty(cursor);
                    let more = match self.val(cursor, &index, local) {
                        Val::Num(number, bits) => {
                            let number = ((number << (128 - bits as u32)) as i128 >> (128 - bits as u32)) as i64;
                            if is_first {
                                Some(number * inner.size() as i64)
                            } else {
                                inner.part(number as u64).map(|(part, at)| {
                                    inner = part;
                                    at as i64
                                })
                            }
                        }
                        Val::Sym(name, at) if is_first && inner.size() == 1 => {
                            number_of = Some(name);
                            Some(at)
                        }
                        _ => None,
                    };
                    far = far.zip(more).map(|(far, more)| far + more);
                    is_first = false;
                }
                cursor.eat(")");
                match (base, number_of, far) {
                    // The address of a function as a number, and that as an address again: until 1.86, Rust writes it like that
                    (Val::Num(0, 64), Some(name), Some(far)) => Val::Sym(name, far),
                    (Val::Sym(name, at), None, Some(far)) => Val::Sym(name, at + far),
                    (Val::Num(at, 64), None, Some(far)) => Val::Num((at as u64).wrapping_add(far as u64) as u128, 64),
                    _ => odd("getelementptr"),
                }
            }
            b"inttoptr" | b"ptrtoint" | b"bitcast" | b"ptrtoaddr" => {
                cursor.eat("(");
                let from = self.ty(cursor);
                let val = self.val(cursor, &from, local);
                cursor.eat("to");
                self.ty(cursor);
                cursor.eat(")");
                match val {
                    Val::Sym(..) if word != b"inttoptr" && *ty != Ty::Ptr && *ty != Ty::Int(64) => odd("a part of an address"),
                    Val::Num(value, _) => Val::Num(value, if let Ty::Int(bits) = ty { *bits as u8 } else { 64 }),
                    val => val,
                }
            }
            // How clang makes sure that `&all[3]` isn't null, if somebody else has `all`
            b"add" | b"sub" | b"icmp" => {
                let how = if word == b"icmp" { cursor.word() } else { word };
                while cursor.eat("nuw") || cursor.eat("nsw") {}
                cursor.eat("(");
                let [a, b] = [(); 2].map(|()| {
                    let of = self.ty(cursor);
                    let one = self.val(cursor, &of, local);
                    cursor.eat(",");
                    one
                });
                cursor.eat(")");
                self.folded(how, a, b).unwrap_or_else(|| odd("a sum of addresses"))
            }
            _ => match (ty, std::str::from_utf8(word).unwrap_or("")) {
                (Ty::Int(bits), text) if *bits <= 128 && cursor.peek() != b'(' => {
                    // big numbers without a sign are written without one, so both have to fit
                    let value = text.parse::<i128>().map(|one| one as u128).or_else(|_| text.parse::<u128>());
                    let mask = if *bits == 128 { u128::MAX } else { (1 << bits) - 1 };
                    value.map_or_else(|_| odd(text), |value| Val::Num(value & mask, *bits as u8))
                }
                (Ty::Float(bits), text) => {
                    let value = match text.strip_prefix("0x").or(text.strip_prefix("f0x")) {
                        Some(hex) => u64::from_str_radix(hex, 16).ok().map(|one| if text.starts_with('f') && *bits == 32 { f32::from_bits(one as u32) as f64 } else { f64::from_bits(one) }),
                        None => {
                            // `1.5e+00`: the sign isn't part of a word
                            let end = cursor.text[cursor.at..].iter().position(|one| !(is_word(*one) || *one == b'+')).unwrap_or(0);
                            let more = std::str::from_utf8(&cursor.text[cursor.at..cursor.at + end]).unwrap_or("");
                            cursor.at += end;
                            format!("{text}{more}").parse::<f64>().ok()
                        }
                    };
                    let Some(value) = value else { return odd(text) };
                    Val::Float(if *bits == 32 { (value as f32).to_bits() as u64 } else { value.to_bits() }, *bits as u8)
                }
                (_, text) => {
                    let text = text.to_string();
                    cursor.skip_pair();
                    odd(&text)
                }
            },
        }
    }

    /// `@name = private unnamed_addr constant [2 x i8] c"ab", align 1, !dbg !5`
    fn global(&mut self, at: usize, places: &mut Places<'a, '_>, types: &mut Types<'a, '_>) {
        let mut cursor = Cursor::new(self.text, at + 1);
        let name = cursor.name();
        cursor.eat("=");
        let symbol = self.symbols[name];
        let (mut is_known, mut is_outer) = (true, false);
        let is_constant = loop {
            let word = cursor.word();
            match word {
                b"private" | b"internal" => self.unit.symbols[symbol as usize].is_private = true,
                b"external" => (is_known, is_outer) = (false, true),
                b"extern_weak" | b"available_externally" | b"alias" | b"ifunc" => is_known = false,
                b"constant" | b"global" => break word == b"constant",
                b"" => return,
                _ => {
                    cursor.skip_pair();
                }
            }
        };
        let ty = if is_known || is_outer { self.ty(&mut cursor) } else { return };
        if is_outer {
            let line = &self.text[cursor.at..cursor.line_end()];
            let align = memchr::memmem::find(line, b"align ").and_then(|at| Cursor::new(line, at + "align ".len()).number()).unwrap_or(1) as u64;
            return self.unit.outer.push(Outer { symbol, size: if ty.is_open_ended() { 0 } else { ty.size() }, align });
        }
        let begin = cursor.at;
        let mut val = self.val(&mut cursor, &ty, &mut |_, ty| Val::Undefined(ty.kind()));
        if self.add_missing() {
            cursor.at = begin;
            val = self.val(&mut cursor, &ty, &mut |_, ty| Val::Undefined(ty.kind()));
        }
        let mut parts = vec![];
        flat(&val, &ty, 0, &mut parts);
        let end = cursor.line_end();
        let rest = std::str::from_utf8(&self.text[cursor.at.min(end)..end]).unwrap_or("");
        let after = |what: &str| rest.split(what).nth(1).map(|one| one.split(|one: char| !one.is_ascii_digit()).next().unwrap_or("").parse::<u32>().unwrap_or(0));
        let (mut place, mut may_get_code) = (Place::default(), !is_constant);
        if let Some(id) = after("!dbg !") {
            let variable = types.metadata.get(id).id("var").unwrap_or(id);
            let about = types.metadata.get(variable);
            place = Place { file: places.file(about.id("file")), line: about.number("line") as u32 };
            // `<main::{closure_env#0} as core::any::Any>::{vtable}`. As a `dyn Fn`, the function stands in there anyway
            let name = about.text("name");
            if (name.contains('{') || name.contains("fn(") && !name.contains(" as core::ops::function::Fn"))
                && let Some(holder) = about.id("type").and_then(|one| types.metadata.get(one).id("vtableHolder"))
            {
                self.tables.push((self.unit.globals.len(), holder));
            }
            let ty = types.of(about.id("type"));
            may_get_code = !is_constant && types.hides_code(ty);
            if !is_constant && types.what_changes(about.id("type"), &places.files[place.file as usize].0, place.line).is_some_and(|one| !types.hides_code(one)) {
                self.unit.steady.push(symbol);
            }
        }
        let global = Global { symbol, size: ty.size(), align: after("align ").unwrap_or(1) as u64, parts, is_constant, may_get_code, place };
        self.unit.add_global(global);
    }
}

/// Cuts a value into its smallest parts. Bytes in a row are put together again, eight at a time. What isn't found here counts as zero, so nothing
/// may be left out.
fn flat(val: &Val, ty: &Ty, at: u64, found: &mut Vec<(u64, Val, Kind)>) {
    match (val, ty) {
        (Val::Num(0, _), _) => {}
        (Val::Many(all), Ty::Array(_, item) | Ty::Vector(_, item)) => {
            if **item == Ty::Int(8) && all.iter().all(|one| matches!(one, Val::Num(_, 8))) {
                for (number, chunk) in all.chunks(8).enumerate() {
                    let value = chunk.iter().rev().fold(0u128, |sum, one| sum << 8 | if let Val::Num(byte, _) = one { *byte } else { 0 });
                    if chunk.len() == 8 {
                        found.push((at + 8 * number as u64, Val::Num(value, 64), Kind::Num(64)));
                    } else {
                        (0..chunk.len()).for_each(|byte| found.push((at + 8 * number as u64 + byte as u64, Val::Num(value >> (8 * byte) & 255, 8), Kind::Num(8))));
                    }
                }
                return;
            }
            for (one, number) in std::iter::zip(all.iter(), 0..) {
                flat(one, item, at + number * item.size(), found);
            }
        }
        (Val::Many(all), Ty::Struct(types, _)) => {
            for ((one, place), ty) in all.iter().zip(ty.places(types).0).zip(types.iter()) {
                flat(one, ty, at + place, found);
            }
        }
        _ if ty.is_cut() => found.push((at, val.clone(), Kind::Many([].into(), ty.size()))),
        _ => found.push((at, val.clone(), ty.kind())),
    }
}

/// `a\00b\\` as bytes.
fn bytes_of(text: &[u8]) -> Vec<u8> {
    let (mut found, mut at) = (vec![], 0);
    while at < text.len() {
        let hex = text.get(at + 1..at + 3).filter(|_| text[at] == b'\\').and_then(|one| u8::from_str_radix(std::str::from_utf8(one).ok()?, 16).ok());
        found.push(hex.unwrap_or(text[at]));
        at += if hex.is_some() { 3 } else if text[at..].starts_with(b"\\\\") { 2 } else { 1 };
    }
    found
}
