//! Whom a function calls without saying so: `index` in `self[0]`, `from` through `into()`, and whatever a generic one does with its types. In compiled code
//! they show. But a generic function is only compiled for some types, and what it does with each of them stands in what the compiler makes before that
//! (MIR). That also names everything that's mentioned somewhere, and for a function of somebody else's trait, nothing else does.

use super::super::On;
use super::build::{Made, made_text};
use super::library::{close_angle, path_of, top_level};
use super::origin::Defined;
use super::read::{Function, Read, bare};
use super::rounds::Crate;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::PathBuf;
use std::sync::Arc;

/// The library doesn't do this with what it gets.
const OPERATORS: [&str; 23] = [
    "Add", "AddAssign", "BitAnd", "BitAndAssign", "BitOr", "BitOrAssign", "BitXor", "BitXorAssign", "Div", "DivAssign", "Index", "IndexMut", "Mul", "MulAssign", "Neg", "Not", "Rem",
    "RemAssign", "Shl", "ShlAssign", "Shr", "ShrAssign", "Sub",
];

/// A function of a trait that has a line about its inputs, and the last words of the type and the trait.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Limited {
    name: String,
    ty: String,
    of: String,
}

/// What the compiler has to be asked for with MIR.
#[derive(Default)]
pub struct Hidden {
    limited: Vec<Limited>,
    /// Those that have one of our own traits: `Shape::area`. The compiler says who names these (`copy.rs`).
    pub in_traits: FxHashSet<String>,
    /// Generic ones, and those of a trait. If one of these calls itself, it says nothing.
    again: FxHashSet<String>,
    /// All functions of the project, and all kinds that a macro of it writes.
    own: FxHashSet<String>,
    in_macros: FxHashSet<String>,
    /// The files that have macros.
    macros: Vec<(PathBuf, Arc<Read>)>,
    /// Macros that use another one, and the name of that one.
    around: FxHashSet<(String, String)>,
    /// What a generic function leaves to whoever chooses its types: its name, what it calls then, and for which type. Nothing there: maybe for any
    left: FxHashSet<(String, String, String)>,
}

pub fn hidden(all: &[Crate<'_>]) -> Hidden {
    let mut found = Hidden::default();
    for (one, asked) in all.iter().flat_map(|one| one.asked.iter().map(move |asked| (one, asked))).filter(|one| matches!(one.1.line.on, On::Input(_))) {
        let read = &one.reads[asked.file];
        let of = &read.functions[asked.function];
        let (name, last) = (bare(&of.short).to_string(), |part| read.code().last_name(part).unwrap_or_default());
        if of.in_trait {
            found.limited.push(Limited { name, ty: String::new(), of: of.name.split("::").next().unwrap_or("").into() });
        } else if let Some((ty, of)) = of.own.and_then(|one| Some((one.ty, one.of?))) {
            found.limited.push(Limited { name, ty: last(ty), of: last(of) });
        } else if of.is_generic {
            found.again.insert(of.name.clone());
        }
    }
    // Several crates can have the same file
    found.limited.sort();
    found.limited.dedup();
    if !found.limited.is_empty() || !found.again.is_empty() {
        let functions = || all.iter().flat_map(|one| &one.reads).flat_map(|one| &one.functions);
        found.own = functions().map(|one| one.name.clone()).collect();
        found.in_macros = all.iter().flat_map(|one| &one.reads).flat_map(|one| one.kinds_in_macros()).map(String::from).collect();
        for (file, read) in all.iter().flat_map(|one| std::iter::zip(&one.files, &one.reads)) {
            found.macros.extend((!read.macros.is_empty()).then(|| (file.clone(), read.clone())));
            found.around.extend(read.uses_outside().filter_map(|one| Some((one.1?.into(), one.0.into()))));
        }
        found.in_traits = functions().filter(|one| one.in_trait && found.limited.iter().any(|limited| one.name == limited.in_trait())).map(|one| one.name.clone()).collect();
        found.again.extend(found.in_traits.iter().cloned());
    }
    found
}

impl Limited {
    fn in_trait(&self) -> String {
        format!("{}::{}", self.of, self.name)
    }
}

impl Hidden {
    fn is_of_others(&self, one: &Limited) -> bool {
        !self.in_traits.contains(&one.in_trait())
    }

    /// Does it need MIR?
    pub fn is_in(&self, one: &Crate<'_>) -> bool {
        let is_generic = |one: &Function| one.has_body && (one.is_generic || one.in_trait);
        self.limited.iter().any(|one| self.is_of_others(one)) || !self.own.is_empty() && one.reads.iter().flat_map(|one| &one.functions).any(is_generic)
    }
}

/// A function that MIR names, such as `<Month as From<u8>>::from`, or `drop` at the end of a block.
struct Named<'a> {
    path: &'a str,
    /// Of what ends there with `drop`, if that's clear.
    ty: Option<&'a str>,
    place: &'a str,
    /// A place in the function where that is.
    around: &'a str,
    /// The path of that function. Nothing if it's none.
    whole: &'a str,
}

impl<'a> Named<'a> {
    /// What it's called, without what's around it.
    fn of(&self) -> &'a str {
        self.whole.rsplit("::").next().unwrap_or("")
    }
}

/// Without what tells an `impl` from the others in the same place: `shelf::{impl}::get` for `shelf::<impl at src/lib.rs:3:1: 3:10>::get` and `shelf::{impl#1}::get`.
fn plain(path: &str) -> String {
    let is_impl = |one: &str| one.starts_with("<impl at ") || one.starts_with("{impl#");
    path.split("::").map(|one| if is_impl(one) { "{impl}" } else { one.split('#').next().unwrap_or(one) }).collect::<Vec<_>>().join("::")
}

fn named(mir: &str) -> Vec<Named<'_>> {
    let (mut found, mut around, mut place, mut whole) = (vec![], None, "", "");
    // `_1` and its type
    let mut types: FxHashMap<&str, &str> = FxHashMap::default();
    for line in mir.lines() {
        if line.ends_with('{') && !line.starts_with(' ') {
            around = None;
            types.clear();
            // `fn day::<impl at src/lib.rs:3:1: 3:10>::shown::{closure#0}(`. A constant or a `static` has no `fn` in front
            whole = line.strip_prefix("fn ").and_then(|one| one.split('(').next()?.split("::{closure").next()).unwrap_or("");
            // `fn shown(_1: &T, _2: u8) -> u8 {`
            let mut rest = line;
            while let Some(at) = rest.find("_").filter(|_| rest.contains(": ")) {
                rest = &rest[at..];
                let Some((name, behind)) = rest.split_once(": ").filter(|one| one.0[1..].bytes().all(|one| one.is_ascii_digit())) else {
                    rest = &rest[1..];
                    continue;
                };
                types.insert(name, &behind[..behind.find(", _").or(behind.rfind(") -> ")).unwrap_or(behind.len())]);
                rest = behind;
            }
        } else if let Some((_, at)) = line.split_once("// return place in scope 0 at ") {
            around = around.or(Some(at));
        }
        let (line, around) = (line.trim_start(), around.unwrap_or(""));
        if let Some(at) = line.strip_prefix("// + span: ") {
            place = at;
        } else if let Some((name, ty)) = line.strip_prefix("let ").and_then(|one| one.trim_start_matches("mut ").split_once(": ")) {
            types.insert(name, ty.split(';').next().unwrap_or(ty));
        } else if let Some(path) = line.strip_prefix("// + const_: ").and_then(|one| one.split_once("val: Value(")?.1.strip_suffix(") }")) {
            found.push(Named { path, ty: None, place, around, whole });
        } else if line.starts_with("drop(") && let Some((_, place)) = line.split_once(" at ") {
            // `drop(_3)`, `drop(((_1 as Some).0: T))`
            let what = line["drop(".len()..].split(") -> ").next().unwrap_or("");
            let ty = what.rsplit_once(": ").map_or_else(|| types.get(what).copied(), |one| Some(one.1.trim_end_matches(')')));
            found.push(Named { path: "drop", ty, place, around, whole });
        }
    }
    found
}

/// Who is it? For `<Ring<T> as Index<usize>>::index`, that's `Ring`, `Index`, and what it may be called in the project: `Ring::index` or `Index::index`.
fn who(path: &str) -> (String, String, Vec<String>) {
    let last = |text: &str| path_of(text).rsplit("::").next().unwrap_or("").to_string();
    let whole = path_of(path);
    let (before, name) = whole.rsplit_once("::").unwrap_or(("", &whole));
    let own = own_of(path);
    if let Some(at) = top_level(own, " as ") {
        let (ty, of) = (last(&own[..at]), last(&own[at + 4..]));
        let names = [&ty, &of].map(|one| format!("{one}::{name}")).to_vec();
        return (ty, of, names);
    }
    // `shelf::later` may be `later`, but `Vec::<u8>::new` isn't `new`
    let is_alone = path.split("::<").next().is_some_and(|one| one.ends_with(name));
    (last(before), String::new(), [format!("{}::{name}", last(before))].into_iter().chain(is_alone.then(|| name.into())).collect())
}

/// `Ring<T> as Index<usize>` of `<Ring<T> as Index<usize>>::index`
fn own_of(path: &str) -> &str {
    path.strip_prefix('<').map_or("", |one| &one[..close_angle(one)])
}

/// The text without what stands in the angles behind this name.
fn without(text: &str, ty: &str) -> String {
    let Some((before, behind)) = text.split_once(&format!("{ty}<")).filter(|_| !ty.is_empty()) else { return text.into() };
    format!("{before}{ty}{}", without(behind.get(close_angle(behind) + 1..).unwrap_or(""), ty))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !one.is_alphanumeric() && one != '_')
}

/// Where this macro writes something outside of functions, also by way of others.
fn uses_of(one: &Crate<'_>, around: &FxHashSet<(String, String)>, name: &str) -> Vec<(PathBuf, u32)> {
    let mut names = FxHashSet::from_iter([name]);
    while let Some(more) = around.iter().find(|one| names.contains(&*one.1) && !names.contains(&*one.0)) {
        names.insert(&more.0);
    }
    let uses = std::iter::zip(&one.files, &one.reads).flat_map(|(file, read)| read.uses_outside().map(move |one| (file, one)));
    uses.filter(|(_, one)| one.1.is_none() && names.contains(one.0)).map(|(file, one)| (file.clone(), one.2)).collect()
}

fn generic<'l>(around: &Option<(usize, &'l Function)>) -> Option<(usize, &'l Function)> {
    around.filter(|one| one.1.is_generic || one.1.in_trait)
}

/// The file, the name of the function, and the line.
type Place = (PathBuf, String, u32);

/// Where somebody names or may call one of these, and nothing else that the compiler says shows it. Then the same for the generic functions that a macro
/// has written: they are on no list, and what else is in that line can't answer for them. The crates that this one uses come before it.
pub fn calls(one: &Crate<'_>, all: &mut Hidden, made: &Made) -> (Vec<Place>, FxHashSet<Place>) {
    let text = if all.is_in(one) { made_text(&made.mir) } else { String::new() };
    let mut known: FxHashMap<&str, Option<(usize, &Function)>> = FxHashMap::default();
    let mut function = |place| *known.entry(place).or_insert_with(|| one.token_at(place).and_then(|(file, at)| Some((file, one.reads[file].around(at)?))));
    let each: Vec<_> = named(&text).into_iter().map(|one| (function(one.around), who(one.path), one)).collect();
    // Is this function, which a macro has written, generic, or a trait's own? Then nobody has seen what it does for all of its types. The text of the macro may
    // say so. And if fewer of them are compiled than there are with this path, some of them must be
    let has_unknown = each.iter().any(|one| one.0.is_none() && !one.2.whole.is_empty());
    let (mut written, mut compiled): (FxHashMap<String, usize>, FxHashMap<String, FxHashSet<String>>) = Default::default();
    if has_unknown {
        text.lines().filter_map(|line| line.strip_prefix("fn ")?.split('(').next()).filter(|one| !one.contains("::{closure")).for_each(|one| *written.entry(plain(one)).or_default() += 1);
        for symbol in one.units.iter().flat_map(|unit| unit.functions.iter().filter(|one| one.is_ours).map(|one| unit.name(one.symbol))) {
            let Some(path) = Defined::new(symbol).filter(|path| path.name == one.call.name && !symbol.starts_with("_RI")).map(|one| one.path) else { continue };
            compiled.entry(plain(&path)).or_default().insert(path);
        }
    }
    let is_generic_there = |named: &Named<'_>| {
        let place = || Some((one.real(named.around.split(':').next()?), named.around.split(':').nth(1)?.parse::<u32>().ok()?));
        let is_in = |(file, line): (PathBuf, u32)| all.macros.iter().any(|one| one.0 == file && one.1.is_generic_in_macro(line));
        let path = plain(named.whole);
        place().is_none_or(is_in) || written.get(&path) > compiled.get(&path).map(FxHashSet::len).as_ref()
    };
    let mut generic_there: FxHashMap<(&str, &str), bool> = FxHashMap::default();
    let is_there: Vec<bool> = each.iter().map(|(around, _, named)| around.is_none() && !named.whole.is_empty() && *generic_there.entry((named.around, named.whole)).or_insert_with(|| is_generic_there(named))).collect();
    let is_kind = |(file, of): (usize, &Function), text: &str| words(text).any(|word| ["Self", "impl"].contains(&word) || one.reads[file].is_kind(of, word));
    // A macro has written the whole function, and what its kinds are called only shows in the names
    let is_kind_there = |text: &str| words(text).any(|one| ["Self", "impl"].contains(&one) || all.in_macros.contains(one) || all.in_macros.contains("$") && one.starts_with(char::is_uppercase));
    let mut found: Vec<(usize, &str)> = vec![];
    let old = std::mem::take(&mut all.left);
    let mut left: FxHashSet<(&str, &str, &str)> = old.iter().map(|one| (&*one.0, &*one.1, &*one.2)).collect();
    for (at, (around, (ty, of, names), named)) in each.iter().enumerate() {
        for limited in &all.limited {
            let is_it = *of == limited.of && names[0].ends_with(&format!("::{}", limited.name));
            // Somebody else's function may do what it likes with the types that it gets
            let may_call = || all.is_of_others(limited) && !OPERATORS.contains(&&*limited.of) && !names.iter().any(|one| all.own.contains(one)) && words(named.path).any(|one| one == limited.ty);
            // What its own kinds are called isn't known there. So whatever it may call counts, as in any other generic one
            let is_there = is_there[at];
            let is_left = match generic(around) {
                _ if is_it && *ty == limited.ty => all.is_of_others(limited).then_some(false),
                None if around.is_none() && named.path == "drop" => (limited.of == "Drop" && named.ty.is_none_or(|ty| is_kind_there(ty) || is_there && (ty.contains(['{', '(']) || words(ty).any(|one| one == limited.ty)))).then_some(false),
                None if is_there && may_call() => Some(false),
                None if around.is_none() && is_it => is_kind_there(own_of(named.path)).then_some(false),
                None if around.is_none() => (may_call() || limited.of == "Drop" && !names.iter().any(|one| all.own.contains(one))).then(|| is_kind_there(&without(named.path, &limited.ty))).filter(|one| *one).map(|_| false),
                None => None,
                // If it's no kind, the compiled program shows what happens
                Some(one) if named.path == "drop" => (limited.of == "Drop" && named.ty.is_none_or(|ty| is_kind(one, ty) || ty.contains(['{', '(']) || words(ty).any(|one| one == limited.ty))).then_some(false),
                Some(one) if is_it => is_kind(one, own_of(named.path)).then_some(true),
                // `drop(x)`, `list.clear()`, and most others can end one of the values that they get
                Some(one) if limited.of == "Drop" => (!names.iter().any(|one| all.own.contains(one)) && is_kind(one, named.path)).then_some(false),
                Some(one) => may_call().then(|| is_kind(one, &without(named.path, &limited.ty))),
            };
            match (is_left, around) {
                (Some(true), Some((_, of))) => _ = left.insert((&of.name, &limited.name, if is_it { &limited.ty } else { "" })),
                (Some(_), _) => found.push((at, &limited.name)),
                (None, _) => {}
            }
        }
        found.extend(generic(around).filter(|one| all.again.contains(&one.1.name) && names.contains(&one.1.name)).map(|one| (at, bare(&one.1.short))));
    }
    // Whoever calls such a one chooses them, or leaves that to others, too
    loop {
        let calls = each.iter().enumerate().filter(|one| is_there[one.0] || generic(&one.1.0).is_some());
        let calls = calls.flat_map(|(at, (around, who, named))| left.iter().filter(|one| who.2.iter().any(|name| name == one.0)).map(move |one| (at, *around, named, one)));
        let (more, here): (Vec<_>, Vec<_>) = calls.partition(|one| one.1.map_or_else(|| is_kind_there(one.2.path), |of| is_kind(of, one.2.path)));
        let more: Vec<_> = more.into_iter().map(|one| (one.1.map_or(one.2.of(), |of| &*of.1.name), one.3.1, one.3.2)).filter(|one| !left.contains(one)).collect();
        if more.is_empty() {
            found.extend(here.into_iter().filter(|one| one.3.2.is_empty() || words(one.2.path).any(|word| word == one.3.2)).map(|one| (one.0, one.3.1)));
            break;
        }
        left.extend(more);
    }
    // What a macro has written stands where the macro is used
    let (mut lines, mut in_macros, mut of_generic) = (vec![], FxHashSet::default(), FxHashSet::default());
    for (at, name) in found {
        let (around, _, named) = &each[at];
        let place = one.token_at(named.place).map(|(file, at)| (file, at, one.reads[file].macro_at(at)));
        // Another crate of ours may have the macro
        let theirs = || {
            let (file, line) = (one.real(named.place.split(':').next()?), named.place.split(':').nth(1)?.parse().ok()?);
            all.macros.iter().filter(|one| one.0 == file).find_map(|one| one.1.macros.iter().find(|one| (one.first..=one.last).contains(&line))).map(|one| &*one.name)
        };
        match (place, around) {
            (Some((file, at, None)), _) => lines.push((one.files[file].clone(), name.to_string(), one.reads[file].code().token(at).line)),
            (_, Some((file, of))) => in_macros.extend(one.reads[*file].uses_in(of, place.and_then(|one| one.2)).into_iter().map(|line| (one.files[*file].clone(), name.to_string(), line))),
            (_, None) => {
                let of = place.and_then(|one| one.2).or_else(theirs);
                let uses = of.into_iter().flat_map(|of| uses_of(one, &all.around, of)).map(|(file, line)| (file, name.to_string(), line));
                if is_there[at] { of_generic.extend(uses) } else { in_macros.extend(uses) }
            }
        }
    }
    lines.extend(in_macros);
    let left = left.into_iter().map(|one| (one.0.into(), one.1.into(), one.2.into())).collect();
    all.left = left;
    (lines, of_generic)
}
