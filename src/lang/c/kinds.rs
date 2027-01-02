//! `*(int *)&f` where `f` is a `float`: a compiler counts on nobody looking at a thing as another kind than it is, and leaves out or moves what doesn't
//! go with that. With `-fno-strict-aliasing`, and for `char` and unions, clang doesn't write down the kind, so there's nothing to ask.

use super::order::nobody_knows;
use crate::core::form::{Unit, What, Who};
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::cell::RefCell;

const ODD: &str = "__holds_odd_kind";
/// The type of what begins in the middle of a number or an address.
const MIDDLE: &str = "a part";
/// Structs in structs: deeper than that, nobody here looks.
const DEEPEST: usize = 100;

/// Where an address leads.
#[derive(Clone, PartialEq, Debug)]
enum Place<'a> {
    /// So many bytes behind the beginning of something with this type. `is_many`: others of the same type lie around it.
    Is { ty: &'a str, far: i64, is_many: bool, is_counted: bool },
    /// What the input with this number leads to.
    Input(usize),
}

impl<'a> Place<'a> {
    fn new(ty: &'a str, is_many: bool) -> Self {
        Place::Is { ty, far: 0, is_many, is_counted: false }
    }
}

#[derive(Default)]
struct Walk<'a> {
    types: FxHashMap<&'a str, &'a str>,
    kinds: FxHashMap<&'a str, &'a str>,
    globals: FxHashMap<&'a str, &'a str>,
    /// As what a function looks at what its inputs lead to.
    looks: FxHashMap<&'a str, FxHashSet<(usize, &'a str)>>,
    /// Lines that hand on something: to whom, as which input, and what it is.
    hands: Vec<(usize, &'a str, usize, &'a str)>,
    odd: FxHashSet<usize>,
    /// How many bytes each type takes, and which number has to divide the place where it begins.
    rooms: RefCell<FxHashMap<&'a str, Option<(i64, i64)>>>,
}

/// The same text, with a call in front of each line that looks at something as another kind.
pub fn ask(ir: &str) -> Cow<'_, str> {
    let mut walk = Walk::default();
    let lines: Vec<&str> = ir.lines().collect();
    for line in lines.iter().filter(|one| one.starts_with(['!', '%', '@'])) {
        walk.head(line);
    }
    walk.kinds = kinds(&walk.kinds);
    if walk.kinds.is_empty() {
        return ir.into();
    }
    let mut from = 0;
    while let Some(begin) = lines[from..].iter().position(|one| one.starts_with("define ")).map(|one| one + from) {
        let end = lines[begin..].iter().position(|one| *one == "}").map_or(lines.len(), |one| one + begin);
        walk.function(&lines, begin, end);
        from = end;
    }
    let Walk { looks, hands, mut odd, .. } = walk;
    odd.extend(hands.iter().filter(|one| looks.get(one.1).is_some_and(|all| all.iter().any(|(at, kind)| *at == one.2 && !fits(one.3, kind)))).map(|one| one.0));
    if odd.is_empty() {
        return ir.into();
    }
    let mut all = String::with_capacity(ir.len() + 1000);
    for (at, line) in lines.iter().enumerate() {
        if odd.contains(&at) {
            let place = line.split_once(", !dbg ").map_or(String::new(), |one| format!(", !dbg {}", one.1.split(',').next().unwrap_or("")));
            all += &format!("  call void @{ODD}(){place}\n");
        }
        all += line;
        all.push('\n');
    }
    (all + &format!("declare void @{ODD}()\n")).into()
}

/// Which inputs are `restrict`, for each function that has some.
pub fn apart(ir: &str) -> FxHashMap<&str, Vec<usize>> {
    let of = |line| {
        let (name, inputs) = Some(line).filter(|one: &&str| one.starts_with("de") && one.contains(" noalias "))?.split_once('@')?.1.split_once('(')?;
        let all: Vec<usize> = parts(inputs).iter().enumerate().filter(|one| one.1.contains(" noalias ")).map(|one| one.0).collect();
        (!all.is_empty()).then_some((name.trim_matches('"'), all))
    };
    ir.lines().filter_map(of).collect()
}

pub fn doubt(unit: &mut Unit) {
    let Some(name) = unit.symbols.iter().position(|one| *one.name == *ODD) else { return };
    for step in unit.functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
        if matches!(&step.what, What::Call { who: Who::Known(one), .. } if *one as usize == name) {
            *step = nobody_knows(step.place, "looks at something as another kind than it is, and compilers count on nobody doing that");
        }
    }
}

/// `!5 = !{!6, !6, i64 0}` and `!6 = !{!"float", !7, i64 0}`: 5 is a look at a `float`.
fn kinds<'a>(all: &FxHashMap<&'a str, &'a str>) -> FxHashMap<&'a str, &'a str> {
    let name = |one: &str| all.get(one)?.strip_prefix("!\"")?.split_once("\", !").map(|one| one.0);
    let kind = |what: &'a str| what.split(", ").nth(1).filter(|_| what.starts_with('!') && !what.starts_with("!\"")).and_then(name);
    let known = |one: &str| matches!(one, "float" | "double" | "short" | "int" | "long" | "long long" | "any pointer");
    all.iter().filter_map(|(at, what)| Some((*at, kind(what).filter(|one| known(one))?))).collect()
}

/// Can something of this type in the compiler's text be looked at as this?
fn fits(ty: &str, kind: &str) -> bool {
    match ty {
        "float" | "double" => ty == kind,
        "ptr" => kind == "any pointer",
        "i16" => kind == "short",
        "i32" => kind == "int",
        "i64" => kind.starts_with("long"),
        MIDDLE => false,
        _ => true,
    }
}

/// `ptr noundef %a, i32 3)`: the parts, up to the bracket that closes it.
pub fn parts(text: &str) -> Vec<&str> {
    let (mut found, mut from, mut depth) = (vec![], 0, 0);
    for (at, one) in text.bytes().enumerate() {
        match one {
            b'(' | b'[' | b'{' | b'<' => depth += 1,
            b')' | b']' | b'}' | b'>' if depth == 0 => {
                found.push(text[from..at].trim());
                return found;
            }
            b')' | b']' | b'}' | b'>' => depth -= 1,
            b',' if depth == 0 => {
                found.push(text[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    found.push(text[from..].trim());
    found
}

impl<'a> Walk<'a> {
    fn head(&mut self, line: &'a str) {
        let Some((name, what)) = line.split_once(" = ") else { return };
        if let Some(what) = what.strip_prefix("!{") {
            self.kinds.insert(name, what);
        } else if let Some(what) = what.strip_prefix("type ") {
            self.types.insert(name, what);
        } else if let Some((_, what)) = what.split_once("global ") {
            self.globals.insert(name, parts(what)[0].split(" zeroinitializer").next().and_then(ty_of).unwrap_or(""));
        }
    }

    fn function(&mut self, lines: &[&'a str], begin: usize, end: usize) {
        let Some((name, inputs)) = lines[begin].split_once(" @").and_then(|one| one.1.split_once('(')) else { return };
        let mut places: FxHashMap<&str, Vec<Place>> = FxHashMap::default();
        // What was put into a variable that keeps an address
        let mut kept: FxHashMap<&str, Vec<Place>> = FxHashMap::default();
        for (at, input) in parts(inputs).into_iter().enumerate().filter(|one| one.1.starts_with("ptr ") && !one.1.contains("byval(")) {
            places.insert(input.rsplit(' ').next().unwrap_or(""), vec![Place::Input(at)]);
        }
        let slot = |address: &'a str| address.find("getelementptr ").map_or_else(|| address.rsplit(' ').next().unwrap_or(""), |at| &address[at..]);
        let mut puts: FxHashMap<&str, usize> = FxHashMap::default();
        for line in lines[begin..end].iter().filter_map(|one| one.trim_start().strip_prefix("store ptr ")) {
            *puts.entry(slot(parts(line).get(1).copied().unwrap_or(""))).or_default() += 1;
        }
        // Twice, because a loop comes back with what it has put there
        for _ in 0..2 {
            for (at, line) in lines.iter().enumerate().take(end).skip(begin + 1) {
                let line = line.trim_start();
                let (to, what) = line.split_once(" = ").filter(|one| one.0.starts_with('%')).unwrap_or(("", line));
                let word = what.split(' ').next().unwrap_or("");
                match word {
                    "alloca" => {
                        let all = parts(&what[7..]);
                        // `int all[n]`: `alloca i32, i64 %0, align 16`
                        places.insert(to, vec![Place::new(all[0], all.get(1).is_some_and(|one| one.starts_with('i')))]);
                    }
                    "getelementptr" => _ = places.insert(to, self.moved(what[word.len()..].trim_start(), &places)),
                    // `phi ptr [ %a, %cond.true ], [ @b, %cond.false ]`
                    "phi" if what.starts_with("phi ptr ") => {
                        let all = parts(&what[word.len()..]).into_iter().filter_map(|one| parts(one.split_once("[ ")?.1).first().copied());
                        places.insert(to, all.flat_map(|one| self.leads(one, &places)).collect());
                    }
                    "select" => {
                        let all = parts(&what[word.len()..]).into_iter().filter(|one| one.starts_with("ptr "));
                        places.insert(to, all.flat_map(|one| self.leads(one, &places)).collect());
                    }
                    "load" | "store" => {
                        let all = parts(what[word.len()..].trim_start().trim_start_matches("volatile "));
                        let [first, address, ..] = all[..] else { continue };
                        let slot = slot(address);
                        if first == "ptr" && word == "load" {
                            let new = kept.get(slot).cloned().unwrap_or_default();
                            places.insert(to, new);
                        } else if first.starts_with("ptr ") && word == "store" {
                            let new = self.leads(first, &places).into_iter().filter_map(|one| self.later(one, puts.get(slot) == Some(&1)));
                            let old = kept.entry(slot).or_default();
                            new.for_each(|one| if !old.contains(&one) { old.push(one) });
                        }
                        let kind = all.iter().find_map(|one| one.strip_prefix("!tbaa ")).and_then(|one| self.kinds.get(one)).copied();
                        // A part of a bit field is another type than its kind
                        let Some(kind) = kind.filter(|one| fits(first.split(' ').next().unwrap_or(""), one)) else { continue };
                        for place in self.leads(address, &places) {
                            if let Place::Input(input) = place {
                                self.looks.entry(name).or_default().insert((input, kind));
                            } else if self.at(&place).is_some_and(|one| !fits(self.first(one.0), kind)) {
                                self.odd.insert(at);
                            }
                        }
                    }
                    "call" | "tail" => {
                        let Some((called, args)) = what.split_once(" @").and_then(|one| one.1.split_once('(')) else { continue };
                        if called.starts_with("llvm.") {
                            continue;
                        }
                        for (input, arg) in parts(args).into_iter().enumerate().filter(|one| one.1.starts_with("ptr ")) {
                            for place in self.leads(arg, &places) {
                                if let Some((ty, _)) = self.at(&place) {
                                    self.hands.push((at, called, input, self.first(ty)));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// `ptr noundef %a`, `ptr getelementptr inbounds (%struct.date, ptr @d, i32 0, i32 1)`
    fn leads(&self, address: &'a str, places: &FxHashMap<&str, Vec<Place<'a>>>) -> Vec<Place<'a>> {
        if let Some((_, fixed)) = address.split_once("getelementptr ") {
            return self.moved(fixed, places);
        }
        let name = address.rsplit(' ').next().unwrap_or("");
        let global = || self.globals.get(name).map(|one| vec![Place::new(one, false)]);
        places.get(name).cloned().or_else(global).unwrap_or_default()
    }

    /// `inbounds %struct.date, ptr %d, i32 0, i32 1`, also in brackets.
    fn moved(&self, text: &'a str, places: &FxHashMap<&str, Vec<Place<'a>>>) -> Vec<Place<'a>> {
        let text = text.trim_start_matches("inbounds ");
        let mut all = parts(text.strip_prefix('(').unwrap_or(text));
        all.retain(|one| !one.starts_with('!'));
        let from = all.get(1).map_or(vec![], |one| self.leads(one, places));
        from.into_iter().filter_map(|one| self.inside(one, &all)).collect()
    }

    fn inside(&self, place: Place<'a>, all: &[&'a str]) -> Option<Place<'a>> {
        let (mut ty, first) = (all[0], all.get(2)?);
        let is_out = number(first) != Some(0) && self.any(&place, ty).is_none();
        let mut place = self.step(place, ty, first)?;
        if let Place::Is { is_counted, .. } = &mut place {
            *is_counted |= is_out;
        }
        for one in &all[3..] {
            (place, ty) = if let Some((_, each)) = self.array(ty) {
                (self.step(place, each, one)?, each)
            } else {
                let (begin, part) = *self.begins(ty, 0)?.get(number(one)? as usize)?;
                (further(place, begin)?, part)
            };
        }
        Some(place)
    }

    /// So many things of this type further on.
    fn step(&self, place: Place<'a>, ty: &'a str, many: &str) -> Option<Place<'a>> {
        match number(many) {
            Some(0) => further(place, 0),
            Some(many) => further(place, many.checked_mul(self.room(ty, 0)?.0)?),
            None => self.any(&place, ty),
        }
    }

    /// Any of the things of this type in an array that begins there, or that this place belongs to.
    fn any(&self, place: &Place<'a>, ty: &'a str) -> Option<Place<'a>> {
        let (mut found, mut is_many) = self.at(place)?;
        while !is_many || self.first(found) != self.first(ty) {
            (found, is_many) = (self.array(found)?.1, true);
        }
        Some(Place::new(found, true))
    }

    /// Where a variable leads that somebody has put this into. `is_only`: nothing else gets put in there. Otherwise nobody here follows how it moves on.
    fn later(&self, place: Place<'a>, is_only: bool) -> Option<Place<'a>> {
        if is_only {
            return Some(place);
        }
        match self.at(&place) {
            Some((ty, true)) => Some(Place::new(ty, true)),
            _ => Some(place).filter(|one| !matches!(one, Place::Is { is_counted: true, .. })),
        }
    }

    /// The type of what begins there, and whether it's one of many.
    fn at(&self, place: &Place<'a>) -> Option<(&'a str, bool)> {
        let Place::Is { mut ty, mut far, mut is_many, .. } = *place else { return None };
        if is_many && far != 0 {
            far = far.checked_rem_euclid(self.room(ty, 0)?.0)?;
        }
        while far != 0 {
            if ty.starts_with("%union") || !(0..self.room(ty, 0)?.0).contains(&far) {
                return None;
            }
            if let Some((_, one)) = self.array(ty) {
                (ty, far, is_many) = (one, far.checked_rem(self.room(one, 0)?.0)?, true);
            } else if let Some(all) = self.begins(ty, 0) {
                let (begin, one) = *all.iter().rfind(|one| one.0 <= far)?;
                (ty, far, is_many) = (one, far - begin, false);
            } else {
                return matches!(ty, "i16" | "i32" | "i64" | "float" | "double" | "ptr").then_some((MIDDLE, false));
            }
        }
        Some((ty, is_many))
    }

    /// `[3 x i32]`: how many, and of what.
    fn array(&self, ty: &'a str) -> Option<(i64, &'a str)> {
        let (many, one) = self.types.get(ty).copied().unwrap_or(ty).strip_prefix('[')?.strip_suffix(']')?.split_once(" x ")?;
        Some((many.parse().ok()?, one))
    }

    /// `{ i32, ptr }`, `<{ i8, i32 }>`, `%struct.date`: what it's made of, and the byte where each part begins.
    fn begins(&self, ty: &'a str, deep: usize) -> Option<Vec<(i64, &'a str)>> {
        let what = self.types.get(ty).copied().unwrap_or(ty);
        let (is_packed, what) = (what.starts_with('<'), what.strip_prefix('<').unwrap_or(what).strip_prefix('{')?);
        let mut end = 0i64;
        let one = |one: &'a str| {
            let (size, align) = self.room(one, deep + 1)?;
            let begin = if is_packed { end } else { up_to(end, align)? };
            end = begin.checked_add(size)?;
            Some((begin, one))
        };
        parts(what).into_iter().filter(|one| !one.is_empty()).map(one).collect()
    }

    /// How many bytes it takes, and which number has to divide the place where it begins.
    fn room(&self, ty: &'a str, deep: usize) -> Option<(i64, i64)> {
        if let Some(known) = self.rooms.borrow().get(ty) {
            return *known;
        }
        let found = if deep > DEEPEST { None } else { self.new_room(ty, deep) };
        self.rooms.borrow_mut().insert(ty, found);
        found
    }

    fn new_room(&self, ty: &'a str, deep: usize) -> Option<(i64, i64)> {
        if let Some((many, one)) = self.array(ty) {
            let (size, align) = self.room(one, deep + 1)?;
            return Some((size.checked_mul(many)?, align));
        }
        if let Some(all) = self.begins(ty, deep) {
            let is_packed = self.types.get(ty).copied().unwrap_or(ty).starts_with('<');
            let align = all.iter().filter_map(|one| self.room(one.1, deep + 1)).map(|one| one.1).max().filter(|_| !is_packed).unwrap_or(1);
            let end = all.last().map_or(Some(0), |one| self.room(one.1, deep + 1)?.0.checked_add(one.0))?;
            return Some((up_to(end, align)?, align));
        }
        // `<4 x float>`
        if let Some((many, one)) = ty.strip_prefix('<').and_then(|one| one.strip_suffix('>')?.split_once(" x ")) {
            let size = power(self.room(one, deep + 1)?.0.checked_mul(many.parse().ok()?)?)?;
            return Some((size, size));
        }
        let size = match ty {
            "half" | "bfloat" => 2,
            "float" => 4,
            "double" | "ptr" => 8,
            "x86_fp80" | "fp128" => 16,
            _ => power((ty.strip_prefix('i')?.parse::<i64>().ok().filter(|one| *one <= 128)? + 7) / 8)?,
        };
        Some((size, size))
    }

    /// The type of what lies at the very beginning.
    fn first(&self, mut ty: &'a str) -> &'a str {
        loop {
            let what = self.types.get(ty).copied().unwrap_or(ty);
            ty = match what.strip_prefix('[') {
                _ if ty.starts_with("%union") => return "",
                Some(what) => what.split_once(" x ").and_then(|one| one.1.strip_suffix(']')).unwrap_or(""),
                None if what.starts_with(['{', '<']) => parts(what.trim_start_matches('<').trim_start_matches('{')).first().copied().unwrap_or(""),
                None => return what,
            };
        }
    }
}

/// `i64 2`
fn number(one: &str) -> Option<i64> {
    one.rsplit(' ').next()?.parse().ok()
}

fn further(place: Place, by: i64) -> Option<Place> {
    let Place::Is { ty, far, is_many, is_counted } = place else { return None };
    Some(Place::Is { ty, far: far.checked_add(by)?, is_many, is_counted })
}

fn power(size: i64) -> Option<i64> {
    u64::try_from(size).ok()?.checked_next_power_of_two()?.try_into().ok()
}

fn up_to(end: i64, align: i64) -> Option<i64> {
    Some(end.checked_add(align - 1)? / align * align)
}

/// `[3 x i32] [i32 1, ..]` begins with its type.
fn ty_of(text: &str) -> Option<&str> {
    let close = match text.as_bytes().first()? {
        b'[' => ']',
        b'{' | b'<' => return None,
        _ => return text.split(' ').next(),
    };
    let (mut depth, mut end) = (0, None);
    for (at, one) in text.char_indices() {
        depth += (one == '[') as i32 - (one == close) as i32;
        if depth == 0 {
            end = Some(at + 1);
            break;
        }
    }
    text.get(..end?)
}

#[test]
fn no_type_takes_forever() {
    // 2^200 parts, and one that lies 100,000 deep
    let twice: String = (1..200).map(|at| format!("%t{at} = type {{ %t{}, %t{} }}\n", at - 1, at - 1)).collect();
    let deep: String = (1..100_000).map(|at| format!("%t{at} = type {{ %t{} }}\n", at - 1)).collect();
    for (types, last, far, is_odd) in [(twice, 199, 4, false), (deep.clone(), 99_999, 4, false), (deep, 90, 2, true)] {
        let ir = format!("%t0 = type {{ i32, i32 }}\n{types}@g = global %t{last} zeroinitializer\ndefine i32 @f() {{\n  %0 = load i16, ptr getelementptr inbounds (i8, ptr @g, i64 {far}), align 1, !tbaa !5\n}}\n!5 = !{{!6, !6, i64 0}}\n!6 = !{{!\"short\", !7, i64 0}}\n");
        assert_eq!(ask(&ir).contains(ODD), is_odd, "{last}");
    }
}
