//! `int abs(int) __attribute__((alias("loud")))`: another name for something in the same file. The reader sees no body there, and would take the name for
//! the library's. So whatever uses that name uses the thing itself, and other files get a function that does nothing but call it.

use crate::core::form::{Is, Outer, SymId, Text, Unit};
use rustc_hash::FxHashMap;
use std::borrow::Cow;

/// Another name that's still there, and that other files may use.
#[derive(Debug, PartialEq)]
pub struct Other {
    pub name: Text,
    /// The variable that it stands for. None: a function, or something else, and nobody has followed which.
    pub real: Option<Text>,
    /// Another file can have a better one.
    pub is_weak: bool,
}

/// The same file without other names, all of these names, which only have that in common with the library's, and those that are still there.
pub fn resolve(ir: &str) -> (Cow<'_, str>, Vec<Text>, Vec<Other>) {
    // `@toupper = dso_local alias i32 (i32), ptr @loud`
    let mut found: Vec<(&str, &str, &str)> = vec![];
    let (mut named, mut others): (Vec<Text>, Vec<Other>) = (vec![], vec![]);
    for line in ir.lines().filter(|one| one.starts_with('@')) {
        let Some((name, rest)) = line.split_once(" = ") else { continue };
        let words = rest.split('@').next().unwrap_or("");
        if !words.split(' ').any(|one| matches!(one, "alias" | "ifunc")) {
            continue;
        }
        named.push(name.trim_start_matches('@').trim_matches('"').into());
        if let Some((_, what)) = rest.split_once("alias ")
            && let Some((ty, target)) = what.rsplit_once(", ptr @")
            && target.chars().all(is_word)
            && name[1..].chars().all(is_word)
        {
            found.push((name, line, ty));
        } else {
            others.extend(named.last().map(|name| Other { name: name.clone(), real: None, is_weak: false }));
        }
    }
    if found.is_empty() {
        return (ir.into(), named, others);
    }
    let target = |line: &str| line.rsplit_once("ptr @").map(|one| one.1.to_string()).unwrap_or_default();
    let is_weak = |line: &str| line.contains(" weak ") || line.contains(" weak_odr ") || line.contains(" linkonce");
    let firm: FxHashMap<&str, String> = found.iter().filter(|one| !is_weak(one.1)).map(|one| (&one.0[1..], target(one.1))).collect();
    // One of them can be another name for the next one
    let last = |name: &str| (0..found.len()).try_fold(name.to_string(), |name, _| firm.get(&*name).cloned().ok_or(name)).unwrap_or_else(|name| name);
    let mut all = String::with_capacity(ir.len());
    for line in ir.split_inclusive('\n') {
        if found.iter().any(|one| one.1 == line.trim_end()) {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find('@') {
            let (before, name) = rest.split_at(at + 1);
            let (name, after) = name.split_at(name.find(|one| !is_word(one)).unwrap_or(name.len()));
            all += before;
            all += &last(name);
            rest = after;
        }
        all += rest;
    }
    for (name, line, ty) in found.iter().filter(|one| !one.1.contains(" = internal ") && !one.1.contains(" = private ")) {
        let to = last(&target(line));
        // How a struct gets handed over only stands at the function itself
        let head = ir.lines().find(|one| one.starts_with("define ") && one.contains(&format!("@{to}(")));
        let made = head.filter(|one| !one.contains(" byval") && !one.contains(" sret")).and_then(|_| hands_on(name, is_weak(line), ty, &to));
        if made.is_none() {
            others.push(Other { name: name[1..].into(), real: (!ty.ends_with(')')).then(|| to.into()), is_weak: is_weak(line) });
        }
        all += &made.unwrap_or_else(|| format!("{line}\n"));
    }
    (all.into(), named, others)
}

/// What the file itself calls by another name that it can't be sure of is a variable, and no function.
pub fn note(unit: &mut Unit, others: &[Other]) {
    for (other, real) in others.iter().filter_map(|one| Some((&one.name, one.real.as_ref()?))) {
        let find = |name: &Text| unit.symbols.iter().position(|one| one.name == *name);
        if let (Some(symbol), Some(real)) = (find(other), find(real))
            && let Is::Global(at) = unit.symbols[real].is
        {
            let global = &unit.globals[at as usize];
            unit.outer.push(Outer { symbol: SymId::new(symbol), size: global.size, align: global.align });
        }
    }
}

fn is_word(one: char) -> bool {
    one.is_alphanumeric() || matches!(one, '_' | '.' | '$')
}

/// `i32 (i32, ptr)`: a function with this type that calls `to` with whatever it gets. None for a variable, and for `...`.
fn hands_on(name: &str, is_weak: bool, ty: &str, to: &str) -> Option<String> {
    let (answer, inputs) = ty.strip_suffix(')')?.split_once(" (")?;
    if inputs.contains(['.', '(', '{', '[']) {
        return None;
    }
    let inputs: Vec<String> = inputs.split(", ").filter(|one| !one.is_empty()).enumerate().map(|(at, one)| format!("{one} %in{at}")).collect();
    let inputs = inputs.join(", ");
    let (keep, end) = if answer == "void" { ("", "ret void".into()) } else { ("%out = ", format!("ret {answer} %out")) };
    let how = if is_weak { "weak " } else { "" };
    Some(format!("\ndefine {how}{answer} {name}({inputs}) {{\nentry:\n  {keep}call {answer} @{to}({inputs})\n  {end}\n}}\n"))
}
