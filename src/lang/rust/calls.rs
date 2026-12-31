//! Whom a function calls without saying so: `index` in `self[0]`, `from` through `into()`, and whatever a generic one does with its types. In compiled code
//! they show. But a generic function is only compiled for some types, and what it does with each of them stands in what the compiler makes before that
//! (MIR). That also names everything that's mentioned somewhere, and for a function of somebody else's trait, nothing else does.

use super::super::On;
use super::build::Made;
use super::library::{close_angle, path_of, top_level};
use super::read::{Function, bare};
use super::rounds::Crate;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::PathBuf;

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
    /// All functions of the project.
    own: FxHashSet<String>,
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
    place: &'a str,
    /// A place in the function where that is.
    around: &'a str,
}

fn named(mir: &str) -> Vec<Named<'_>> {
    let (mut found, mut around, mut place) = (vec![], None, "");
    for line in mir.lines() {
        if line.ends_with('{') && !line.starts_with(' ') {
            around = None;
        } else if let Some((_, at)) = line.split_once("// return place in scope 0 at ") {
            around = around.or(Some(at));
        }
        let (line, around) = (line.trim_start(), around.unwrap_or(""));
        if let Some(at) = line.strip_prefix("// + span: ") {
            place = at;
        } else if let Some(path) = line.strip_prefix("// + const_: ").and_then(|one| one.split_once("val: Value(")?.1.strip_suffix(") }")) {
            found.push(Named { path, place, around });
        } else if line.starts_with("drop(") && let Some((_, place)) = line.split_once(" at ") {
            found.push(Named { path: "drop", place, around });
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

fn generic<'l>(around: &Option<(usize, &'l Function)>) -> Option<(usize, &'l Function)> {
    around.filter(|one| one.1.is_generic || one.1.in_trait)
}

/// Where somebody names or may call one of these, and nothing else that the compiler says shows it: the file, the name of the function, and the line.
/// The crates that this one uses come before it.
pub fn calls(one: &Crate<'_>, all: &mut Hidden, made: &Made) -> Vec<(PathBuf, String, u32)> {
    let text = if all.is_in(one) { std::fs::read_to_string(&made.mir).unwrap_or_default() } else { String::new() };
    let mut known: FxHashMap<&str, Option<(usize, &Function)>> = FxHashMap::default();
    let mut function = |place| *known.entry(place).or_insert_with(|| one.token_at(place).and_then(|(file, at)| Some((file, one.reads[file].around(at)?))));
    let each: Vec<_> = named(&text).into_iter().map(|one| (function(one.around), who(one.path), one)).collect();
    let is_kind = |(file, of): (usize, &Function), text: &str| words(text).any(|word| ["Self", "impl"].contains(&word) || one.reads[file].is_kind(of, word));
    let mut found: Vec<(usize, &str)> = vec![];
    let old = std::mem::take(&mut all.left);
    let mut left: FxHashSet<(&str, &str, &str)> = old.iter().map(|one| (&*one.0, &*one.1, &*one.2)).collect();
    for (at, (around, (ty, of, names), named)) in each.iter().enumerate() {
        for limited in &all.limited {
            let is_it = *of == limited.of && names[0].ends_with(&format!("::{}", limited.name));
            // Somebody else's function may do what it likes with the types that it gets
            let may_call = || all.is_of_others(limited) && !OPERATORS.contains(&&*limited.of) && !names.iter().any(|one| all.own.contains(one)) && words(named.path).any(|one| one == limited.ty);
            let is_left = match generic(around) {
                _ if is_it && *ty == limited.ty => all.is_of_others(limited).then_some(false),
                None => None,
                Some(_) if named.path == "drop" => (limited.of == "Drop").then_some(false),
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
        let calls = each.iter().enumerate().filter_map(|one| Some((one.0, generic(&one.1.0)?, one.1)));
        let calls = calls.flat_map(|(at, of, (_, who, named))| left.iter().filter(|one| who.2.iter().any(|name| name == one.0)).map(move |one| (at, of, named.path, one)));
        let (more, here): (Vec<_>, Vec<_>) = calls.partition(|one| is_kind(one.1, one.2));
        let more: Vec<_> = more.into_iter().map(|one| (&*one.1.1.name, one.3.1, one.3.2)).filter(|one| !left.contains(one)).collect();
        if more.is_empty() {
            found.extend(here.into_iter().filter(|one| one.3.2.is_empty() || words(one.2).any(|word| word == one.3.2)).map(|one| (one.0, one.3.1)));
            break;
        }
        left.extend(more);
    }
    // What a macro has written stands where the macro is used
    let (mut lines, mut in_macros) = (vec![], FxHashSet::default());
    for (at, name) in found {
        let (around, _, named) = &each[at];
        let place = one.token_at(named.place).map(|(file, at)| (file, at, one.reads[file].macro_at(at)));
        match (place, around) {
            (Some((file, at, None)), _) => lines.push((one.files[file].clone(), name.to_string(), one.reads[file].code().token(at).line)),
            (_, Some((file, of))) => in_macros.extend(one.reads[*file].uses_in(of, place.and_then(|one| one.2)).into_iter().map(|line| (one.files[*file].clone(), name.to_string(), line))),
            _ => {}
        }
    }
    lines.extend(in_macros);
    let left = left.into_iter().map(|one| (one.0.into(), one.1.into(), one.2.into())).collect();
    all.left = left;
    lines
}
