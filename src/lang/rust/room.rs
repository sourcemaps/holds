//! Who may ask Rust's own library for room for any number of things? If that's more bytes than an `isize` can count, it panics ("capacity overflow").
//! It never is if there's a proof: the number is written down, or it's how many there are of something that really lies in memory, and each new one needs few
//! bytes. If there's no more memory, that's the end of the program and no panic. What isn't in these lists has no proof.

use super::library::{close_angle, is_number, path_of, shown, top_level};
use crate::core::form::{Function, Input, Kind, Math, Part, Reg, Step, Text, Turn, Type, TypeId, Unit, Val, What, Who};
use crate::core::packed::{Packed, Reader, Writer};
use rustc_hash::FxHashMap;

/// Any number at all.
const ANY: u128 = 1 << 64;
/// No machine has more bytes for a program, so there are never more things in memory that have at least one.
const IN_MEMORY: u128 = 1 << 47;
/// So many of those would still fit, as each new list may have twice the room it needs.
const SMALL: u128 = 1 << 15;

/// How many bytes the types have, at least and at most, by their path without what stands in angles: `Option<u8>` and `Option<String>` are the same one here.
#[derive(Default, Clone, Debug)]
pub struct Sizes(FxHashMap<Text, (u64, u64)>);

impl Packed for Sizes {
    fn put(&self, to: &mut Writer) {
        let mut all: Vec<(Text, (u64, u64))> = self.0.iter().map(|one| (one.0.clone(), *one.1)).collect();
        all.sort();
        all.put(to);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(Sizes(Vec::get(from)?.into_iter().collect()))
    }
}

impl Sizes {
    /// What a piece says about them: `!7 = !DICompositeType(tag: DW_TAG_structure_type, name: "Row<u8>", scope: !3, .., size: 64, ..)`. If there's no size, it's 0.
    pub fn new(text: &str) -> Self {
        let lines = |kind: &'static str| {
            memchr::memmem::find_iter(text.as_bytes(), kind).filter_map(|at| {
                let begin = text[..at].rfind('\n').map_or(0, |one| one + 1);
                let line = text[at + kind.len()..].lines().next()?;
                Some((text[begin..at].split(' ').next()?, line))
            })
        };
        let of = |line: &'_ str, part: &str| Some(line.split_once(part)?.1.split([',', ')']).next()?.to_string());
        let name = |line: &'_ str| Some(line.split_once("name: \"")?.1.split('"').next()?.to_string());
        let modules: FxHashMap<&str, (String, Option<String>)> = lines("!DINamespace(").filter_map(|(id, line)| Some((id, (name(line)?, of(line, "scope: "))))).collect();
        let mut all = Sizes::default();
        for (_, line) in lines("!DICompositeType(tag: DW_TAG_") {
            if !["structure_type", "enumeration_type", "union_type"].iter().any(|one| line.starts_with(one)) {
                continue;
            }
            let Some(name) = name(line).filter(|one| !one.starts_with(['&', '*', '(', '[', '<', '{'])) else { continue };
            let mut path = name.split('<').next().unwrap_or("").to_string();
            let mut scope = of(&line.replacen(&name, "", 1), " scope: ");
            // A case of an `enum` stands in the `enum`
            if scope.as_ref().is_some_and(|one| !modules.contains_key(&**one)) {
                continue;
            }
            for _ in 0..100 {
                let Some((name, above)) = scope.and_then(|one| modules.get(&*one)) else { break };
                (path, scope) = (format!("{name}::{path}"), above.clone());
            }
            let size = of(line, " size: ").and_then(|one| one.parse::<u64>().ok()).unwrap_or(0) / 8;
            all.note(&path.into(), (size, size));
        }
        all
    }

    fn note(&mut self, path: &Text, (least, most): (u64, u64)) {
        let known = self.0.entry(path.clone()).or_insert((least, most));
        *known = (known.0.min(least), known.1.max(most));
    }

    pub fn add(&mut self, others: &Sizes) {
        others.0.iter().for_each(|one| self.note(one.0, *one.1));
    }

    /// The least and the most bytes that this one may have, with what the compiler puts in between. Nothing: nobody knows.
    fn of(&self, kind: &str) -> Option<(u128, u128)> {
        let kind = kind.trim();
        if kind.starts_with(['&', '*']) {
            return Some((8, 16));
        }
        if is_function(kind) {
            return (!kind.contains("{closure")).then_some((8, 8));
        }
        if let Some(inside) = kind.strip_prefix('(').and_then(|one| one.strip_suffix(')')) {
            return split(inside).into_iter().map(|one| self.of(one)).try_fold((0, 0), |sum, one| one.map(|one| (sum.0 + one.0, sum.1 + one.1 + if one.1 > 0 { 16 } else { 0 })));
        }
        if let Some(inside) = kind.strip_prefix('[').and_then(|one| one.strip_suffix(']')) {
            let (item, many) = inside.rsplit_once("; ")?;
            let (many, item): (u128, _) = (many.trim_end_matches("usize").parse().ok()?, self.of(item)?);
            return Some((item.0.saturating_mul(many), item.1.saturating_mul(many)));
        }
        let (path, args) = path_and_args(kind);
        let inside = |at: usize| args.get(at).and_then(|one| self.of(one));
        match path {
            "u8" | "i8" | "bool" => return Some((1, 1)),
            "u16" | "i16" | "f16" => return Some((2, 2)),
            "u32" | "i32" | "f32" | "char" => return Some((4, 4)),
            "u64" | "i64" | "f64" | "usize" | "isize" => return Some((8, 8)),
            "u128" | "i128" | "f128" => return Some((16, 16)),
            // All of them have the same path in the table, and one of them may have no bytes
            "core::option::Option" => return inside(0).map(|one| (one.0, one.1 + 16)),
            "core::result::Result" => return inside(0).zip(inside(1)).map(|(a, b)| (a.0.max(b.0), a.1.max(b.1) + 16)),
            "core::mem::maybe_uninit::MaybeUninit" | "core::mem::manually_drop::ManuallyDrop" | "core::cell::Cell" | "core::cell::UnsafeCell" | "core::num::wrapping::Wrapping" | "core::cmp::Reverse" => return inside(0),
            _ => {}
        }
        self.0.get(path).map(|one| (one.0 as u128, one.1 as u128))
    }

    fn is_small(&self, kind: &str) -> bool {
        self.of(kind).is_some_and(|one| one.1 < SMALL)
    }

    /// Are there never more of these than fit into memory? `kind`: a list, or an iterator. `is_exact`: it has said so itself, as with `len`, and there an
    /// iterator of the project can say what it wants. Otherwise what it says is judged by itself, see `says_any_number`.
    fn are_few(&self, kind: &str, is_exact: bool) -> bool {
        let kind = kind.trim().trim_start_matches(['&', ' ']).trim_start_matches("mut ");
        let all = |kinds: &[&str]| kinds.iter().all(|one| self.are_few(one, is_exact));
        let is_there = |item: &str| self.is_small(item) && self.of(item).is_some_and(|one| one.0 > 0);
        if let Some(inside) = kind.strip_prefix('[').and_then(|one| one.strip_suffix(']')) {
            return is_there(inside.rsplit_once("; ").map_or(inside, |one| one.0));
        }
        if let Some(inside) = kind.strip_prefix('(').and_then(|one| one.strip_suffix(')')) {
            return all(&split(inside));
        }
        // Calling something `dyn` counts by itself. In `Map<Lines, <str>::to_lowercase>` stands a function by its own name, and those are small
        if is_function(kind) || kind.starts_with("dyn ") || kind.rsplit_once("::").is_some_and(|one| one.1.starts_with(|one: char| one.is_lowercase())) {
            return true;
        }
        let (path, args) = path_and_args(kind);
        let (last, is_in) = (path.rsplit("::").next().unwrap_or(""), |all: &[&str]| all.iter().any(|one| path.starts_with(one)));
        // `io::repeat(1).bytes()` as well
        if last.starts_with("Repeat") || last.starts_with("Cycle") {
            return false;
        }
        match () {
            _ if path.contains("::range::") => !last.starts_with("RangeFrom") && args.first().is_some_and(|one| ["u8", "i8", "u16", "i16", "u32", "i32", "char"].contains(one)),
            _ if is_in(&["core::iter::sources::"]) => ["Once", "OnceWith", "Empty", "FromFn", "Successors", "FromCoroutine"].contains(&last),
            _ if is_in(&["core::iter::"]) => all(&args),
            _ if is_in(&["alloc::boxed::", "alloc::rc::", "alloc::sync::"]) => args.first().is_some_and(|one| self.are_few(one, is_exact)),
            // One of these can't have the same thing twice, and it needs a place for each
            _ if is_in(&["alloc::collections::btree", "std::collections::", "hashbrown::"]) => args.iter().take(2).all(|one| self.is_small(one)),
            _ if is_in(&["core::slice::", "core::array::", "alloc::vec::", "alloc::collections::"]) => args.first().is_some_and(|one| is_there(one)),
            _ if is_in(&["core::", "alloc::", "std::"]) => true,
            _ if path.is_empty() => false,
            _ => !is_exact || is_number(path) || ["str", "char", "bool"].contains(&path),
        }
    }

    /// How many bytes such a list needs for each thing at most.
    fn of_each(&self, list: &str) -> u128 {
        let (path, args) = path_and_args(list);
        let of = |at: usize| args.get(at).map_or(Some((0, 0)), |one| self.of(one.strip_prefix('[').and_then(|one| one.strip_suffix(']')).unwrap_or(one))).map_or(ANY, |one| one.1);
        match path {
            "alloc::string::String" | "std::ffi::os_str::OsString" | "std::path::PathBuf" => 1,
            _ if path.starts_with("std::io::buffered::") => 1,
            "alloc::vec::Vec" | "alloc::boxed::Box" | "alloc::rc::Rc" | "alloc::sync::Arc" | "alloc::collections::vec_deque::VecDeque" | "alloc::collections::binary_heap::BinaryHeap" => of(0) * 2,
            // Every eighth place stays empty, and it's always a power of two
            _ if path.starts_with("std::collections::hash::") => (of(0) + if path.ends_with("Map") { of(1) } else { 0 } + 17) * 4,
            _ => ANY,
        }
    }

    /// Does this function, which isn't the library's, ask for room for a number that may be too big?
    pub fn asks_for_any(&self, unit: &Unit, one: &Function) -> bool {
        let asks = |step: &Step| matches!(&step.what, What::Call { who: Who::Known(who), args, .. } if self.number_of_things(unit.name(*who), args).is_some_and(|(number, size)| self.most(unit, one, number, 8).saturating_mul(size) >= 1 << 63));
        one.blocks.iter().flat_map(|one| &one.steps).any(asks)
    }

    /// The biggest that this number can be, as far as anybody can tell. `steps`: how far to go back.
    fn most(&self, unit: &Unit, of: &Function, number: &Val, steps: u8) -> u128 {
        let Some(left) = steps.checked_sub(1) else { return ANY };
        let most = |one: &Val| self.most(unit, of, one, left);
        let reg = match number {
            Val::Num(number, _) => return *number,
            Val::Reg(reg) => *reg,
            _ => return ANY,
        };
        let known = |is_so: bool| if is_so { IN_MEMORY } else { ANY };
        let inputs = of.inputs.as_deref().unwrap_or(&[]);
        if let Some(place) = of.params.iter().position(|one| one.0 == reg) {
            return known(inputs.iter().any(|one| one.parts.iter().any(|part| matches!(part, Part::Loaded(param, at) if *param as usize == place && is_count(unit, one.ty, *at)))));
        }
        // What lies behind an input: a closure gets what it has caught that way
        let behind = |at: &Val, plus: i64| {
            let Val::Reg(reg) = at else { return false };
            let place = of.params.iter().position(|one| one.0 == *reg);
            let is_there = |one: &Input| {
                one.parts.iter().any(|part| match part {
                    Part::Address(param) if Some(*param as usize) == place => is_count(unit, one.ty, plus as u64),
                    Part::Loaded(param, 0) if Some(*param as usize) == place => matches!(&unit.types[one.ty.at()], Type::Address { to, .. } if is_count(unit, *to, plus as u64)),
                    _ => false,
                })
            };
            plus >= 0 && inputs.iter().any(is_there)
        };
        let made = |reg: Reg| of.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what).find(|one| matches!(one, What::Call { to: Some(to), .. } | What::Load { to, .. } | What::Move { to, .. } | What::Turn { to, .. } | What::Math { to, .. } if *to == reg));
        let found = match made(reg) {
            Some(What::Call { who: Who::Known(who), args, .. }) => self.most_of_call(unit.name(*who), args, &most),
            Some(What::Turn { how: Turn::WiderU, from: Kind::Num(bits @ ..=32), .. }) => 1 << bits,
            Some(What::Math { op, a, b, .. }) => match op {
                Math::Add => most(a) + most(b),
                Math::Mul => most(a).saturating_mul(most(b)),
                Math::And => most(a).min(most(b)),
                Math::RemU => most(a).min(most(b)),
                Math::DivU => if let Val::Num(by @ 1.., _) = b { most(a) / by } else { most(a) },
                Math::ShrU => if let Val::Num(by @ ..64, _) = b { most(a) >> by } else { most(a) },
                _ => ANY,
            },
            Some(What::Load { at, .. }) => known(match at {
                Val::Reg(from) => behind(at, 0) || matches!(made(*from), Some(What::Move { from, plus, by, .. }) if by.is_empty() && behind(from, *plus)),
                _ => false,
            }),
            _ => ANY,
        };
        found.min(ANY)
    }

    fn most_of_call(&self, name: &str, args: &[(Val, Kind)], most: &dyn Fn(&Val) -> u128) -> u128 {
        if !["3len", "3min", "3max", "14saturating_sub", "8div_ceil"].iter().any(|one| name.contains(one)) {
            return ANY;
        }
        let whole = shown(name);
        let (of, last) = whole.rsplit_once("::").unwrap_or(("", &whole));
        let each = || args.iter().map(|one| most(&one.0));
        match last {
            _ if whole.starts_with("core::cmp::min::<usize>") => each().min().unwrap_or(ANY),
            _ if whole.starts_with("core::cmp::max::<usize>") => each().max().unwrap_or(ANY),
            "min" if of == "<usize as core::cmp::Ord>" => each().min().unwrap_or(ANY),
            "max" if of == "<usize as core::cmp::Ord>" => each().max().unwrap_or(ANY),
            "saturating_sub" | "div_ceil" if of == "<usize>" => each().next().unwrap_or(ANY),
            "len" if self.is_length(of) => IN_MEMORY,
            _ => ANY,
        }
    }

    /// `<alloc::vec::Vec<u8>>` or `<core::slice::iter::Iter<u8> as core::iter::traits::exact_size::ExactSizeIterator>`: how many there are of something in memory?
    fn is_length(&self, of: &str) -> bool {
        const LISTS: [&str; 7] = ["alloc::vec::Vec", "alloc::string::String", "alloc::collections::", "std::collections::", "core::ffi::c_str::", "alloc::ffi::c_str::", "std::ffi::os_str::"];
        let Some(inside) = of.strip_prefix('<').and_then(|one| one.strip_suffix('>')) else { return false };
        match top_level(inside, " as ") {
            Some(at) => inside[at..].starts_with(" as core::iter::traits::exact_size::ExactSizeIterator") && self.are_few(&inside[..at], true),
            None => inside == "str" || (inside.starts_with('[') || LISTS.iter().any(|one| inside.starts_with(one))) && self.are_few(inside, true),
        }
    }

    /// The number of things that such a call wants room for, and how many bytes each of them needs at most: `Vec::with_capacity(n)`, `vec![0; n]`.
    fn number_of_things<'v>(&self, name: &str, args: &'v [(Val, Kind)]) -> Option<(&'v Val, u128)> {
        if !["capacity", "reserve", "resize", "from_elem", "uninit_slice", "zeroed_slice"].iter().any(|one| name.contains(one)) {
            return None;
        }
        let whole = shown(name);
        let path = path_of(&whole);
        let mut numbers = args.iter().filter(|one| one.1 == Kind::Num(64)).map(|one| &one.0);
        let last = path.rsplit("::").next()?;
        let begins = |all: &[&str]| all.iter().any(|one| last.starts_with(one));
        // Only the beginnings, because each version may have more of them: `from_elem` is `from_elem_global` since 1.101
        match () {
            _ if !is_the_librarys(&whole) => None,
            _ if begins(&["with_capacity", "reserve", "resize", "new_uninit_slice", "new_zeroed_slice"]) => Some((numbers.next()?, self.of_each(kinds_in(&whole).first().unwrap_or(&"")))),
            // The value comes first
            _ if begins(&["from_elem"]) => Some((numbers.next_back()?, self.of(kinds_in(&whole).first().unwrap_or(&"")).map_or(ANY, |one| one.1 * 2))),
            _ => None,
        }
    }

    /// Collecting asks for room at once for as many as the iterator says. These may say any number: `0..n`, `repeat(1).take(n)`, `all.iter().cycle()`, or what
    /// goes over things that have no bytes. Up to 2^32 there's room for all of them, or there's no more memory, and that's no panic.
    pub fn may_ask_for_any(&self, name: &str) -> bool {
        if !["from_iter", "extend", "rc_slice", "arc_slice", "6cursor"].iter().any(|one| name.contains(one)) {
            return false;
        }
        let whole = shown(name);
        let path = path_of(&whole);
        let last = path.rsplit("::").next().unwrap_or("");
        let collects = last.contains("from_iter") || last.contains("extend") && last != "extend_one" || ["to_rc_slice", "to_arc_slice"].contains(&last);
        // The library's own piece for a list of bytes, as it's called in 1.86: `String::push` gets there. What's made for the project has real types in its name
        if whole.contains(" as alloc::vec::spec_extend::SpecExtend<&T,core::slice::iter::Iter<T>>>::") {
            return false;
        }
        // Writing at a place far behind the end fills up what's in between
        whole.contains("::io::cursor::") && last == "reserve_and_pad"
            || is_the_librarys(&whole) && collects && kinds_in(&whole).into_iter().any(|one| !self.are_few(one, false))
    }
}

/// `std::vec::Vec` and `["u8"]` of `std::vec::Vec<u8>`.
fn path_and_args(kind: &str) -> (&str, Vec<&str>) {
    let Some(at) = kind.find('<').filter(|at| *at > 0) else { return (kind, vec![]) };
    (kind[..at].trim_end_matches("::"), split(&kind[at + 1..at + 1 + close_angle(&kind[at + 1..]).min(kind.len() - at - 1)]))
}

/// At each comma that stands in no brackets.
fn split(text: &str) -> Vec<&str> {
    let (mut found, mut depth, mut from) = (vec![], 0, 0);
    for (at, one) in text.char_indices() {
        match one {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' if text[..at].ends_with(['-', '=']) => {}
            '>' | ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(text[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    found.push(text[from..].trim());
    found.retain(|one| !one.is_empty() && !one.starts_with('\''));
    found
}

fn is_function(kind: &str) -> bool {
    kind.starts_with("fn(") || kind.starts_with("unsafe ") || kind.starts_with("extern ") || kind.starts_with("for<") || kind.ends_with('}') && kind.rsplit("::").next().is_some_and(|one| one.starts_with("{closure"))
}

/// The types in such a name that say something about how many there are: `Vec<u8>` and `Iter<u8>` in `<Vec<u8> as Extend<&u8>>::extend::<Iter<u8>>`, but not the
/// `&u8`, which only says what each of them is.
fn kinds_in(whole: &str) -> Vec<&str> {
    let (mut found, mut behind) = (vec![], whole);
    if let Some(inside) = whole.strip_prefix('<') {
        let close = close_angle(inside);
        behind = inside.get(close + 1..).unwrap_or("");
        let head = &inside[..close];
        let at = top_level(head, " as ");
        found.push(&head[..at.unwrap_or(head.len())]);
        found.extend(at.into_iter().flat_map(|at| path_and_args(&head[at + 4..]).1.into_iter().skip(1)));
    }
    while let Some(at) = behind.find("::<") {
        let inside = &behind[at + 3..];
        let close = close_angle(inside);
        found.extend(split(&inside[..close]));
        behind = inside.get(close + 1..).unwrap_or("");
    }
    found
}

/// What a type says about the number that lies there: is it how many there are of something that needs room?
fn is_count(unit: &Unit, mut ty: TypeId, mut at: u64) -> bool {
    loop {
        match &unit.types[ty.at()] {
            Type::List { item, count_at, .. } => return at == *count_at && size_of(unit, *item) > 0,
            Type::Struct { fields, .. } => {
                // There's only one, apart from those that have no bytes: any number of these can lie at the same place, with as many in each of them again
                let Some(one) = fields.iter().find(|one| (one.at..one.at.saturating_add(size_of(unit, one.ty))).contains(&at)) else { return false };
                (ty, at) = (one.ty, at - one.at);
            }
            _ => return false,
        }
    }
}

fn size_of(unit: &Unit, ty: TypeId) -> u64 {
    match &unit.types[ty.at()] {
        Type::Num { bits, .. } | Type::Float { bits } => (*bits as u64).div_ceil(8),
        Type::Address { .. } | Type::Code => 8,
        Type::List { size, .. } | Type::Struct { size, .. } | Type::Choice { size, .. } | Type::Unknown { size, .. } => *size,
        Type::Array { item, count } => size_of(unit, *item).saturating_mul(*count),
    }
}

/// Something of Rust's own library, for one of its own types: `alloc::vec::Vec::len`, `<str>::len`, not `<str as mine::Long>::len`.
fn is_the_librarys(whole: &str) -> bool {
    let is_there = |one: &str| ["core::", "alloc::", "std::"].iter().any(|own| one.trim_start_matches(['&', '<']).starts_with(own));
    let path = path_of(whole);
    top_level(whole.strip_prefix('<').unwrap_or(""), " as ").map_or(is_there(&path) || path.starts_with("str::") || path.starts_with('['), |at| is_there(&whole[at + 5..]))
}

/// An iterator of the project may say that it has any number of things.
pub fn says_any_number(name: &str) -> bool {
    name.contains("9size_hint") && !super::units::is_default(name) && shown(name).ends_with("::size_hint") && !["core::", "alloc::", "std::"].iter().any(|one| path_of(name).starts_with(one))
}
