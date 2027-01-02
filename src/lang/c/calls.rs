//! What a call does that its name in `system.rs` can't say. It's a pass over each file, right behind the reader:
//! - Something that comes from elsewhere can be any function, so whoever calls it is open. That's whatever the library may write to: `declared.rs`, and as far as
//!   it writes: `far.rs`. Behind `...`, it's all that leads somewhere, unless a constant text says that it only gets looked at, or how many bytes get there.
//! - `scanf` writes into the places behind its text, as much as the text says, and only as far as it got.
//! - Whoever gets a room and its size may fill all of it, or look at all of it.
//! - What a stream or a signal does with what it was handed before stands in `later.rs`.
//! - What stands behind `...` goes to `holds.more_inputs`. Here that gets the name of the function that it's for (`settle` says what it does).
//! - `snprintf(s, 6, "%sb", s)` writes over what it still has to read.
//! - Arrays with a variable length are gone at the end of their block.

use super::declared::{GIVES, brought, copies, has_more, letters};
use super::far::{Many, Many::*, Sums};
use super::leads::Leads;
use super::order::nobody_knows;
use super::system::{NOT_NULL, PRINTS, SAYS, SHOWN};
use crate::core::form::{Big, Block, End, Function, Global, Is, Kind, MORE_INPUTS, Math, Place, Reg, Step, SymId, Symbol, Text, Turn, Unit, Val, What, Who};
use crate::core::words::Needs;
use crate::lang::{Does, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::sync::OnceLock;

/// For a proof: they fill the input with this number, or look at it: so many things of this size. What does more than that stands in `library.c`.
const ROOMS: [(&str, usize, [Many; 2], &str); 27] = [
    (FILLS, 0, [Input(1), Is(1)], "arc4random_buf getdomainname getlogin_r"),
    (FILLS, 0, [Input(1), Input(2)], "qsort qsort_r fread_unlocked"),
    (FILLS, 0, [Input(1), Is(8)], "getloadavg poll ppoll"),
    (FILLS, 0, [Input(2), Is(1)], "strxfrm"),
    (FILLS, 0, [Is(2), Is(4)], "pipe pipe2"),
    (MAY_FILL, 0, [Is(9), Is(1)], "ctermid"),
    (MAY_FILL, 0, [Is(20), Is(1)], "tmpnam"),
    (FILLS, 0, [Is(4096), Is(1)], "getwd"),
    (MAY_FILL, 1, [Is(4096), Is(1)], "realpath"),
    (FILLS, 1, [Is(26), Is(1)], "asctime_r ctime_r"),
    (FILLS, 1, [Is(16), Is(1)], "if_indextoname"),
    (FILLS, 1, [Input(0), Is(4)], "getgroups"),
    (FILLS, 1, [Input(2), Is(1)], "pread64 confstr listxattr llistxattr flistxattr strerror_r __xpg_strerror_r ttyname_r ptsname_r initstate"),
    (FILLS, 1, [Input(2), Is(12)], "epoll_wait epoll_pwait epoll_pwait2"),
    (FILLS, 2, [Input(1), Is(1)], "sched_getaffinity"),
    (FILLS, 2, [Input(3), Is(1)], "readlinkat inet_ntop getxattr lgetxattr fgetxattr getpwnam_r getpwuid_r getgrnam_r getgrgid_r getnameinfo"),
    (FILLS, 3, [Is(2), Is(4)], "socketpair"),
    (FILLS, 4, [Input(5), Is(1)], "getnameinfo"),
    (LOOKS, 0, [Input(1), Input(2)], "fwrite fwrite_unlocked"),
    (LOOKS, 1, [Input(2), Input(3)], "bsearch"),
    (LOOKS, 1, [Input(2), Is(1)], "write pwrite pwrite64 send sendto bind connect"),
    (LOOKS, 2, [Input(3), Is(1)], "setxattr lsetxattr fsetxattr"),
    (LOOKS, 3, [Input(4), Is(1)], "setsockopt"),
    (LOOKS, 4, [Input(5), Is(1)], "sendto"),
    (LOOKS, 0, [Input(2), Is(1)], "memrchr"),
    (LOOKS, 0, [Input(1), Is(1)], "memmem"),
    (LOOKS, 2, [Input(3), Is(1)], "memmem"),
];
const FILLS: &str = "__holds_fills";
/// They make a room of their own if they get null.
const MAY_FILL: &str = "__holds_may_fill";
const LOOKS: &str = "__holds_looks";
const LOOKS_THERE: &str = "__holds_looks_there";
pub const THERE: &str = "__holds_there";
/// Another thread goes on until something comes.
pub const OTHERS: &str = "__holds_others";
/// They give a place in their first text. Who only gets that text would never be sure where it ends.
pub const IN_TEXTS: &str = "strcspn strspn strpbrk strstr strcasestr strchrnul memmem memrchr";
/// What they give then. Behind it stands who that was.
pub const WITHIN: &str = "__holds_within:";
/// In front of the name of such a function, where somebody takes its address. Nobody follows what comes out of that then.
pub const THROUGH: &str = "holds.through:";
pub const SCANS: &str = "scanf fscanf sscanf __isoc99_scanf __isoc99_fscanf __isoc99_sscanf __isoc23_scanf __isoc23_fscanf __isoc23_sscanf";
pub const SCANS_A_LIST: &str = "vscanf vfscanf vsscanf __isoc99_vscanf __isoc99_vfscanf __isoc99_vsscanf __isoc23_vscanf __isoc23_vfscanf __isoc23_vsscanf";
pub const TOO_LONG: &str = "writes into memory, and nobody can say how much";
pub const ODD: &str = "calls a function of the library in a way that nobody can follow";

/// Who fills what, for a test in `far.rs`.
#[cfg(test)]
pub fn filled() -> impl Iterator<Item = (usize, [Many; 2], &'static str)> {
    ROOMS.iter().filter(|one| one.0 != LOOKS).map(|one| (one.1, one.2, one.3))
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    None,
    Scans,
    ScansAList,
    Prints,
    /// It prints as well, but nobody here follows what.
    Says,
    HasMore,
    Restores,
    InText,
    Puts,
}

struct Walk<'a> {
    unit: &'a mut Unit,
    texts: FxHashMap<Got, u64>,
    /// The function that this is about.
    at: usize,
    roles: Vec<Role>,
    /// Which inputs of each symbol get something from elsewhere: `declared.rs`.
    brought: Vec<&'static [(usize, Option<u64>)]>,
    /// Is it one of the library's, as far as this file can say?
    is_theirs: Vec<bool>,
    /// Which of the symbols stand in `ROOMS`.
    has_rooms: Vec<bool>,
    leads: Leads,
    sums: Sums,
    /// The block and the step that this is about, as they were at first.
    step: (usize, usize),
    /// The inputs of each symbol that may never be null.
    not_null: Vec<&'static [usize]>,
    /// Registers that `there` has asked about already, and the standard streams, which are always there.
    asked: FxHashSet<Reg>,
    /// Stands for everything that comes from elsewhere. It's made as soon as somebody needs it.
    elsewhere: Option<SymId>,
    registers: u32,
}

fn is_in(names: &str, name: &str) -> bool {
    names.split_whitespace().any(|one| one == name)
}

/// It gets the address of something constant, and calls nobody.
pub fn only_looks(name: &str) -> bool {
    name != "bsearch" && ROOMS.iter().any(|one| one.0 == LOOKS && is_in(one.3, name))
}

/// `declared`: functions that the project declares by itself. They only have the name in common with the library's.
pub fn complete(unit: &mut Unit, ir: &str, declared: &[Text]) {
    let role = |name: &str| match name {
        MORE_INPUTS => Role::HasMore,
        "llvm.stackrestore" | "llvm.stackrestore.p0" => Role::Restores,
        _ if is_in(SCANS, name) => Role::Scans,
        _ if is_in(SCANS_A_LIST, name) => Role::ScansAList,
        _ if is_in(PRINTS, name) => Role::Prints,
        "puts" => Role::Puts,
        _ if is_in(SAYS, name) => Role::Says,
        _ if is_in(IN_TEXTS, name) => Role::InText,
        _ => Role::None,
    };
    let is_theirs = |one: &Symbol| one.is == Is::Elsewhere && !declared.contains(&one.name);
    let roles: Vec<Role> = unit.symbols.iter().map(|one| if is_theirs(one) { role(&one.name) } else { Role::None }).collect();
    let has_rooms: Vec<bool> = unit.symbols.iter().map(|one| is_theirs(one) && ROOMS.iter().any(|all| is_in(all.3, &one.name))).collect();
    let wants: FxHashMap<&str, &'static [usize]> = NOT_NULL.iter().flat_map(|one| one.1.split_whitespace().map(|name| (name, one.0))).collect();
    let not_null: Vec<&[usize]> = unit.symbols.iter().map(|one| if is_theirs(one) { wants.get(&*one.name).copied().unwrap_or(&[]) } else { &[] }).collect();
    let brought: Vec<&[_]> = unit.symbols.iter().map(|one| if is_theirs(one) { brought(&one.name) } else { &[] }).collect();
    let is_theirs: Vec<bool> = unit.symbols.iter().map(is_theirs).collect();
    if roles.iter().all(|one| *one == Role::None) && brought.iter().all(|one| one.is_empty()) && not_null.iter().all(|one| one.is_empty()) && !has_rooms.contains(&true) {
        return;
    }
    let mut functions = std::mem::take(&mut unit.functions);
    let mut walk = Walk { unit, texts: texts(ir), at: 0, roles, brought, is_theirs, has_rooms, leads: Leads::default(), sums: Sums::default(), step: (0, 0), not_null, asked: FxHashSet::default(), elsewhere: None, registers: 0 };
    for (at, function) in functions.iter_mut().enumerate() {
        (walk.at, walk.registers) = (at, function.registers);
        let called = function.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Call { who: Who::Known(name), .. } = one.what { Some(name) } else { None });
        let is_needed = called.map(|one| one as usize).any(|one| walk.has_rooms.get(one) == Some(&true) || walk.brought.get(one).is_some_and(|one| !one.is_empty()) || walk.roles.get(one).is_some_and(|one| *one != Role::None));
        walk.leads = if is_needed { Leads::new(function) } else { Leads::default() };
        let is_quiet = |one: SymId| matches!(&**walk.unit.name(one), THERE | MORE_INPUTS);
        walk.sums = if is_needed { Sums::new(function, &is_quiet) } else { Sums::default() };
        walk.asked = walk.asked(function);
        let (gone, over) = (walk.gone(function), walk.over(function));
        for (block, one) in function.blocks.iter_mut().enumerate() {
            let steps = std::mem::take(&mut one.steps);
            one.steps.reserve(steps.len());
            for (at, mut step) in steps.into_iter().enumerate() {
                for room in gone.get(&(block, at)).into_iter().flatten() {
                    one.steps.push(Step { place: step.place, what: What::Free { at: Val::Reg(*room) } });
                }
                if let What::Room { to, is_local, .. } = &mut step.what {
                    // Only what doesn't end with the function can be given back
                    *is_local &= !gone.values().flatten().any(|one| one == to);
                }
                let place = step.place;
                walk.step = (block, at);
                walk.step(step, &mut one.steps);
                if over.contains(&(block, at)) {
                    one.steps.push(nobody_knows(place, "writes over the text that it still reads"));
                }
            }
        }
        function.registers = walk.registers;
    }
    unit.functions = functions;
    through(unit, declared);
}

/// A text that never changes, up to its end.
pub fn text(unit: &Unit, val: &Val) -> Option<Vec<u8>> {
    first_text(unit, val).filter(|one| one.1).map(|one| one.0)
}

/// What stands there at the beginning, up to its end, and whether that never changes.
pub fn first_text(unit: &Unit, val: &Val) -> Option<(Vec<u8>, bool)> {
    let Val::Sym(name, from @ 0..) = val else { return None };
    let Is::Global(at) = unit.symbols[*name as usize].is else { return None };
    let global = &unit.globals[at as usize];
    // `char all[1L << 40] = "x"` has only one sign. Whatever size somebody writes there, only what's said takes room
    let mut said: FxHashMap<u64, u8> = FxHashMap::default();
    for (at, val, kind) in &global.parts {
        let (Val::Num(value, _), Kind::Num(bits @ 0..=128)) = (val, kind) else { return None };
        said.extend((0..*bits as u64 / 8).map(|byte| (at + byte, (value >> (8 * byte)) as u8)));
    }
    let mut text = vec![];
    for at in *from as u64..global.size {
        match said.get(&at) {
            None | Some(0) => return Some((text, global.is_constant)),
            Some(one) => text.push(*one),
        }
    }
    None
}

/// `ssize_t (*get)(int, void *, size_t) = read;`: where it's called by its name, everything above counts. Where somebody calls that address, nothing would.
fn through(unit: &mut Unit, declared: &[Text]) {
    // Those that print say at the call what they do
    let brings = |one: &Text| !brought(one).is_empty() || has_more(one) && !is_in(PRINTS, one) && !is_in(SAYS, one) || is_in(SCANS_A_LIST, one);
    let mut handled: Vec<SymId> = super::later::handled(unit).into_iter().collect();
    handled.sort_unstable();
    for old in handled {
        let one = unit.symbols[old as usize].clone();
        let is_variable = unit.outer.iter().any(|one| one.symbol == old);
        if one.is != Is::Elsewhere || is_variable || declared.contains(&one.name) || !brings(&one.name) {
            continue;
        }
        let new = unit.symbols.len() as SymId;
        unit.symbols[old as usize].name = format!("{THROUGH}{}", one.name).into();
        unit.symbols.push(one);
        for step in unit.functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
            if let What::Call { who: Who::Known(name), .. } = &mut step.what
                && *name == old
            {
                *name = new;
            }
        }
    }
}

/// An input of a call: the number of the function around it, its place, who gets called, and the number of the input. Two calls of a macro have the same place.
type Got = (usize, u32, Text, usize);

/// Which inputs lead to a room that can't have a function in it: `char text[80]`, `int n`, or a struct of numbers. The IR still says so.
/// And how many bytes that room has at most. How much somebody writes there is another question: `far.rs`.
fn texts(ir: &str) -> FxHashMap<Got, u64> {
    // `%struct.pair = type { i32, [4 x i8] }`, and `%struct.pair = type <{ ..` if it's packed
    let types: FxHashMap<&str, &str> = ir.lines().filter(|one| one.starts_with('%')).filter_map(|one| one.split_once(" = type ")).collect();
    let places: FxHashMap<&str, u32> = ir.lines().filter_map(|one| one.split_once(" = !DILocation(line: ")).filter_map(|one| Some((one.0, one.1.split(',').next()?.parse().ok()?))).collect();
    let mut found: FxHashMap<Got, Option<u64>> = FxHashMap::default();
    for (at, text) in ir.split("\ndefine ").skip(1).enumerate() {
        let made: FxHashMap<&str, &str> = text.lines().take_while(|one| *one != "}").filter_map(|one| one.trim_start().split_once(" = ")).filter(|one| one.1.starts_with("getelementptr ") || one.1.starts_with("alloca ")).collect();
        let given = handed(text, &made);
        for call in text.lines().take_while(|one| *one != "}").filter(|one| one.contains("call ")) {
            // `call i64 @read(i32 noundef %0, ptr noundef %text, i64 noundef 80) #5, !dbg !7`
            let Some((call, place)) = call.split_once(", !dbg ").and_then(|one| Some((one.0, places.get(one.1.split(',').next()?)?))) else { continue };
            // Behind `@read` or `%5`, and not the ones of a type: `call i32 (ptr, ...) @printf(`
            let is_open = |at: &usize| call[..*at].rsplit(' ').next().is_some_and(|one| one.starts_with(['@', '%']));
            let Some(open) = call.match_indices('(').map(|one| one.0).find(is_open) else { continue };
            let name = call[..open].rsplit(' ').next().unwrap_or("").trim_start_matches('@');
            let inputs: Vec<(bool, &str)> = super::kinds::parts(&call[open + 1..]).into_iter().map(|one| (one.starts_with("ptr "), one.rsplit(' ').next().unwrap_or(""))).collect();
            let many = |at: usize| inputs.get(at + 1).and_then(|one| one.1.parse().ok()).unwrap_or(0);
            for one in (0..inputs.len()).filter(|one| inputs[*one].0) {
                let size = for_texts(given.get(inputs[one].1).unwrap_or(&inputs[one].1), many(one), &made, &types);
                // It has to be so for each of them
                found.entry((at, *place, name.into(), one)).and_modify(|all| *all = all.zip(size).map(|one| one.0.max(one.1))).or_insert(size);
            }
        }
    }
    found.into_iter().filter_map(|one| Some((one.0, one.1?))).collect()
}

/// `accept(fd, (struct sockaddr *)&from, &size)`: with `_GNU_SOURCE`, this input is a union with an address for each kind of `sockaddr`. So clang puts the address into one (`%agg.tmp`) that's only
/// there for the call, and takes it out again. Here stands what it takes out, and what it has put in.
fn handed<'a>(text: &'a str, made: &FxHashMap<&'a str, &'a str>) -> FxHashMap<&'a str, &'a str> {
    let lines = || text.lines().take_while(|one| *one != "}").map(str::trim_start);
    let mut put: FxHashMap<&str, Option<&str>> = FxHashMap::default();
    for (val, into) in lines().filter_map(|one| one.strip_prefix("store ptr ")?.split(", align ").next()?.split_once(", ptr ")).filter(|one| one.1.starts_with("%agg.tmp")) {
        put.entry(into).and_modify(|one| *one = None).or_insert(Some(val));
    }
    let taken = |line: &'a str| {
        let (to, from) = line.split_once(" = load ptr, ptr ")?;
        let (ty, room) = made.get(from.split(',').next()?)?.strip_prefix("getelementptr inbounds ")?.split_once(", ptr ")?;
        let val = (*put.get(room.split(',').next()?)?)?;
        ty.starts_with("%union.").then_some((to, val))
    };
    lines().filter_map(taken).collect()
}

/// `many`: how many bytes surely get there, if the call says it.
fn for_texts(reg: &str, many: u64, made: &FxHashMap<&str, &str>, types: &FxHashMap<&str, &str>) -> Option<u64> {
    let size = |ty: &str| has_no_address(ty, types).then(|| size_of(ty, types));
    let what = made.get(reg)?;
    let Some(what) = what.strip_prefix("getelementptr ") else { return size(&what["alloca ".len()..]) };
    let all = super::kinds::parts(what.trim_start_matches("inbounds "));
    let (ty, from) = (*all.first()?, all.get(1)?.strip_prefix("ptr ")?);
    let by: Vec<&str> = all[2..].iter().take_while(|one| one.starts_with('i')).filter_map(|one| one.split(' ').nth(1)).collect();
    match (types.get(ty), &by[..]) {
        // `p + 4`
        (_, [_]) => for_texts(from, many, made, types),
        // `p->text`
        (Some(inside), [_, field]) if !ty.starts_with("%union") => parts(inside).nth(field.parse().ok()?).and_then(size),
        _ => size(ty).filter(|one| many <= *one),
    }
}

/// `{ i32, [2 x { i8, ptr }] }`
fn parts(ty: &str) -> impl Iterator<Item = &str> {
    let mut deep = 0;
    ty.split(move |one: char| {
        deep += "{[<".contains(one) as i32 - "}]>".contains(one) as i32;
        one == ',' && deep < if ty.starts_with('<') { 3 } else { 2 }
    }).map(str::trim)
}

/// At least so many bytes, with room between the parts of a struct.
fn size_of(ty: &str, types: &FxHashMap<&str, &str>) -> u64 {
    if let Some((many, one)) = ty.strip_prefix('[').and_then(|one| one[..one.rfind(']')?].split_once(" x ")) {
        return many.parse().unwrap_or(u64::MAX).saturating_mul(size_of(one, types));
    }
    // Behind the type of an `alloca` comes its place
    let name = ty.split(',').next().unwrap_or(ty);
    match name.strip_prefix('i').and_then(|one| one.parse::<u64>().ok()) {
        Some(bits) => bits.div_ceil(8),
        None if types.contains_key(name) => size_of(types[name], types),
        None if ty.starts_with(['{', '<']) => parts(ty).map(|one| size_of(one.trim_matches(['{', '}', '<', '>', ' ']), types)).fold(0, |all, one| all.saturating_add(one.next_multiple_of(8))),
        None => if name == "float" { 4 } else if name == "double" { 8 } else { 16 },
    }
}

/// Of a union, the IR only shows one part.
fn has_no_address(ty: &str, types: &FxHashMap<&str, &str>) -> bool {
    let is_word = |one: char| one.is_alphanumeric() || matches!(one, '%' | '.' | '_' | '"');
    // Behind the type of an `alloca` comes its size
    let ty = if ty.starts_with(['[', '{', '<']) { ty } else { ty.split(',').next().unwrap_or(ty) };
    ty.split(|one| !is_word(one)).all(|one| !one.starts_with("%union") && one != "ptr" && (!one.starts_with('%') || types.get(one).is_some_and(|one| has_no_address(one, types))))
}

/// `-fsanitize=nonnull-attribute` asks in front of each call whether an input is null that may never be. Whoever is handed something counts on it being
/// right, and that question can't be asked with an `if`: so it becomes a call that follows the address if it's null.
pub fn there(ir: &str) -> Cow<'_, str> {
    const STOPS: &str = "@llvm.ubsantrap(i8 16)";
    if !ir.contains(STOPS) {
        return ir.into();
    }
    let (mut all, mut stop) = (String::with_capacity(ir.len()), String::new());
    for text in ir.split_inclusive("\n}\n") {
        if let Some((before, _)) = text.split_once(STOPS) {
            // All of them in one function go to the same place
            stop = before.lines().rev().find_map(|one| Some(format!(", label %{}, !dbg", one.split_once(':').filter(|one| !one.0.starts_with(' '))?.0))).unwrap_or_default();
        }
        for line in text.split_inclusive('\n') {
            match line.split_once(&stop) {
                Some((begin, rest)) if !stop.is_empty() && line.starts_with("  br i1 ") => {
                    // The question goes, or it would count as one that the function asks by itself. `br i1 true`: there was none
                    let question = all.trim_end().rfind('\n').map_or(0, |one| one + 1);
                    if let Some((_, asked)) = all[question..].split_once(" = icmp ne ptr ").filter(|_| begin.starts_with("  br i1 %")) {
                        let asked = super::kinds::parts(asked)[0].to_string();
                        all.truncate(question);
                        // The standard says that these three are there
                        let from = all.lines().rev().take(50).find_map(|one| one.trim_start().strip_prefix(&asked)?.strip_prefix(" = load ptr, ptr @"));
                        if !from.is_some_and(|one| is_in("stdin stdout stderr", one.split(',').next().unwrap_or(""))) {
                            all += &format!("  call void @{THERE}(ptr {asked}), !dbg{}\n", rest.split(',').next().unwrap_or(""));
                        }
                    } else if begin.starts_with("  br i1 false") {
                        all += &format!("  call void @{THERE}(ptr null), !dbg{}\n", rest.split(',').next().unwrap_or(""));
                    }
                    all += &format!("  br label {}, !dbg{rest}", begin.rsplit(' ').next().unwrap_or(""));
                }
                _ => all += line,
            }
        }
        stop.clear();
    }
    (all + &format!("declare void @{THERE}(ptr)\n")).into()
}

/// `__attribute__((nonnull))`: the compiler also counts on it in the function itself.
pub fn nonnull(unit: &mut Unit, ir: &str) {
    // `define internal { i64, i64 } @pair(ptr noundef nonnull %p, i32 noundef %n) #0`
    let there = |line: &str| -> Vec<usize> {
        let inputs = line.split_once('@').and_then(|one| one.1.split_once('(')).map_or("", |one| one.1);
        inputs.split(", ").enumerate().filter(|one| one.1.contains(" nonnull ")).map(|one| one.0).collect()
    };
    let heads = ir.split("\ndefine ").skip(1).map(|one| there(one.lines().next().unwrap_or("")));
    let found: Vec<(usize, Vec<usize>)> = heads.enumerate().filter(|one| !one.1.is_empty()).collect();
    for (function, inputs) in found {
        let name = unit.symbol(THERE);
        let Some(function) = unit.functions.get_mut(function) else { return };
        let params: Vec<_> = inputs.iter().filter_map(|one| function.params.get(*one)).filter(|one| one.1 == Kind::Address).cloned().collect();
        for (reg, kind) in params {
            let what = What::Call { to: None, kind: Kind::Nothing, who: Who::Known(name), args: vec![(Val::Reg(reg), kind)], if_crash: None };
            let begin = function.blocks[0].steps.iter().take_while(|one| matches!(one.what, What::Room { .. })).count();
            function.blocks[0].steps.insert(begin, Step { place: function.place, what });
        }
    }
}

/// Constructors run in front of everything else, so nobody sees a global as it was before. But others can call them once more, and gcc and clang don't
/// say which file's come first. So the start is a function of its own that calls them, and nobody counts on what it leaves behind.
pub fn begin(unit: &mut Unit, ir: &str, id: &str) {
    let first = calls_all(unit, ir, ["global_ctors", "init_array", "preinit_array", "ctors"], &format!("{AROUND}begin:{id}"));
    unit.begins.extend(first);
    calls_all(unit, ir, ["global_dtors", "fini_array", "dtors", "dtors"], &format!("{AROUND}end:{id}"));
}

/// What runs in front of `main` and behind it, and `names::around` makes it part of that.
pub const AROUND: &str = "holds.around:";

/// A new function that calls all of those in these lists, if there are any. What `__attribute__((constructor))` does can also be done by hand:
/// `static void (*const first)(void) __attribute__((section(".init_array"), used)) = begin;`
fn calls_all(unit: &mut Unit, ir: &str, [list, sections @ ..]: [&str; 4], name: &str) -> Option<SymId> {
    let is_in = |line: &str| {
        let section = line.split_once(", section \".").map_or("", |one| one.1).split(['"', '.']).next().unwrap_or("");
        line.strip_prefix("@llvm.").and_then(|one| one.strip_prefix(list)).is_some_and(|one| one.starts_with(' ')) || sections.contains(&section)
    };
    let lines = ir.lines().filter(|one| one.starts_with('@') && is_in(one));
    let names: Vec<&str> = lines.flat_map(|one| one.split("ptr @").skip(1)).filter_map(|one| one.split([',', ' ', '}', ']']).next()).collect();
    if names.is_empty() {
        return None;
    }
    let steps = names.into_iter().map(|name| call(unit.symbol(name), None)).collect();
    let symbol = unit.symbol(name);
    let blocks = vec![Block { params: vec![], steps, end: End::Give(None) }];
    unit.add_function(Function { symbol, place: Place::default(), is_ours: false, params: vec![], inputs: Ok(vec![]), answer: None, registers: 0, blocks, looks: vec![] });
    Some(symbol)
}

pub fn call(name: SymId, to: Option<(Reg, Kind)>) -> Step {
    let (to, kind) = to.map_or((None, Kind::Nothing), |one| (Some(one.0), one.1));
    Step { place: Place::default(), what: What::Call { to, kind, who: Who::Known(name), args: vec![], if_crash: None } }
}

/// What `holds.more_inputs:printf` does, once it's clear whether `printf` is really the one of the library: with what stands behind `...`, it does the same as with its other inputs.
/// And what a function does whose address somebody takes.
pub fn settle(units: &[std::sync::Arc<Unit>], outside: &mut FxHashMap<Text, Outside>) {
    static WHOLE: OnceLock<FxHashMap<Text, Outside>> = OnceLock::new();
    for one in units.iter().flat_map(|one| &one.symbols) {
        if let Some(name) = one.name.strip_prefix(MORE_INPUTS).and_then(|one| one.strip_prefix(':')) {
            let new = match outside.get(name) {
                Some(known) if !known.is_unasked() => Outside { needs: Needs::NOTHING, open: None, does: if is_in(PRINTS, name) { Does::Nothing } else { Does::Anything }, ..known.clone() },
                _ => Outside::unasked(),
            };
            outside.insert(one.name.clone(), new);
        } else if let Some(name) = one.name.strip_prefix(THROUGH) {
            // Nobody says next to such a call what it writes, so all of it has to stand here. If it only copies what it gets, that's enough
            let known = outside.get(name).cloned().unwrap_or_else(Outside::unasked);
            let whole = WHOLE.get_or_init(super::system::library).get(name).filter(|_| known.open.is_none() && copies(name).is_some());
            let why = format!("calls `{name}` through an address, and nobody follows what that brings");
            outside.insert(one.name.clone(), whole.cloned().unwrap_or_else(|| Outside { needs: known.needs, ..Outside::open(why) }));
        }
    }
}

impl Walk<'_> {
    fn register(&mut self) -> Reg {
        self.registers += 1;
        self.registers - 1
    }

    fn call(&mut self, place: Place, name: &str, to: Option<Reg>, args: Vec<(Val, Kind)>) -> Step {
        let who = Who::Known(self.unit.symbol(name));
        Step { place, what: What::Call { to, kind: if to.is_some() { Kind::Num(32) } else { Kind::Nothing }, who, args, if_crash: None } }
    }

    fn elsewhere(&mut self) -> Val {
        let known = self.elsewhere.unwrap_or_else(|| {
            let symbol = self.unit.symbol("holds.elsewhere");
            self.unit.symbols[symbol as usize].is_private = true;
            self.unit.add_global(Global { symbol, size: 8, align: 8, parts: vec![], is_constant: false, may_get_code: true, place: Place::default() });
            symbol
        });
        self.elsewhere = Some(known);
        Val::Sym(known, 0)
    }

    /// What's in there now comes from elsewhere. It's no news for a proof, which knows nothing about it anyway.
    fn brings(&mut self, place: Place, into: Val) -> Step {
        let args = vec![(into, Kind::Address), (self.elsewhere(), Kind::Address)];
        self.call(place, "holds.brings", None, args)
    }

    /// The same, but only numbers if it's known that none of it is a function (`is_numbers`), or if that room can't have one by its type. One of those could still be taken for the address of a function.
    /// `far`: how far that goes, as the call says it. **A type never says that:** whoever writes more than what somebody has there writes over what lies behind it.
    fn may_bring(&mut self, place: Place, (name, at): (Text, usize), into: &(Val, Kind), (is_numbers, far): (bool, Option<[Many; 2]>), args: &[(Val, Kind)], steps: &mut Vec<Step>) {
        match (&into.0, &into.1) {
            (Val::Num(..), _) => {}
            (_, Kind::Address) => {
                let size = self.texts.get(&(self.at, place.line, name, at)).copied();
                let start = if size.is_some() { self.leads.start(&into.0) } else { into.0.clone() };
                let many = if start == into.0 { self.bytes(place, far, args, steps) } else { self.up_to_its_end(&start, &into.0, far, args, size) };
                // Without a second input, nobody knows how far it goes
                let step = match size {
                    None if !is_numbers => self.brings(place, start),
                    _ => self.call(place, "holds.numbers", None, std::iter::once((start, Kind::Address)).chain(many.map(|one| (one, Kind::Num(64)))).collect()),
                };
                steps.push(step);
            }
            // `syscall(SYS_read, fd, (long)&all, ..)`
            (_, Kind::Num(64)) => {
                let to = self.register();
                steps.push(Step { place, what: What::Turn { to, how: Turn::Same, from: Kind::Num(64), into: Kind::Address, a: into.0.clone() } });
                steps.push(self.brings(place, Val::Reg(to)));
            }
            _ => {}
        }
    }

    /// So many things of this size, in bytes.
    fn bytes(&mut self, place: Place, far: Option<[Many; 2]>, args: &[(Val, Kind)], steps: &mut Vec<Step>) -> Option<Val> {
        let [a, b] = far?.map(|one| match one {
            Is(one) => Some((Val::Num(one, 64), Kind::Num(64))),
            Input(at) => args.get(at).cloned(),
            Behind(at) => self.sums.behind(self.step, at),
        });
        let mut whole = |(val, kind): (Val, Kind)| match (val, kind) {
            (Val::Num(one, _), _) => Some(Val::Num(one, 64)),
            (val, Kind::Num(64)) => Some(val),
            (a, from @ Kind::Num(32)) => {
                let to = self.register();
                steps.push(Step { place, what: What::Turn { to, how: Turn::WiderU, from, into: Kind::Num(64), a } });
                Some(Val::Reg(to))
            }
            _ => None,
        };
        match (whole(a?)?, whole(b?)?) {
            (Val::Num(a, _), Val::Num(b, _)) => Some(Val::Num(a.checked_mul(b).filter(|one| *one <= u64::MAX as u128)?, 64)),
            (one, Val::Num(1, _)) | (Val::Num(1, _), one) => Some(one),
            (a, b) => {
                let to = self.register();
                steps.push(Step { place, what: What::Math { to, op: Math::Mul, bits: 64, a, b, big: Big::Wraps } });
                Some(Val::Reg(to))
            }
        }
    }

    /// `text + used`: it begins somewhere in there, so it counts from the beginning on. How far it goes is only known if the call takes as much less as it begins later.
    fn up_to_its_end(&self, start: &Val, into: &Val, far: Option<[Many; 2]>, args: &[(Val, Kind)], size: Option<u64>) -> Option<Val> {
        let [Input(at), Is(1)] = far? else { return None };
        Some(Val::Num(self.sums.end(start, into, args.get(at)?, size?)? as u128, 64))
    }

    fn step(&mut self, mut step: Step, steps: &mut Vec<Step>) {
        let place = step.place;
        let more = steps.last().and_then(|one| self.more(&one.what));
        let first = if let What::Call { args, .. } = &step.what { args.len() } else { 0 };
        let What::Call { to, kind, who: Who::Known(name), args, .. } = &mut step.what else {
            // `int (*say)(const char *, ..) = printf`
            let brought = match &step.what {
                What::Call { args, .. } if !args.last().is_some_and(|one| self.only_looks(&one.0)) => more.unwrap_or_default().to_vec(),
                _ => vec![],
            };
            steps.push(step);
            return brought.iter().enumerate().for_each(|one| self.may_bring(place, (Text::default(), first + one.0), one.1, (false, None), &[], steps));
        };
        let (role, who) = (self.roles.get(*name as usize).copied().unwrap_or(Role::None), self.unit.name(*name).clone());
        let (mut missing, mut printed_as_address): (Vec<(Val, Kind)>, Vec<(Val, Kind)>) = (vec![], vec![]);
        let mut shown = if role == Role::Puts { args.clone() } else { vec![] };
        let mut brought_more = vec![];
        let mut brought = self.brought.get(*name as usize).copied().unwrap_or(&[]);
        if !brought.is_empty() && self.copies_constants(*name, args, more.unwrap_or_default()) {
            brought = &[];
        }
        // `vsnprintf(.., how, list)`: whoever has made this list may have put addresses in there, and nobody sees here where they lead
        let is_list = more.is_none() && self.is_theirs.get(*name as usize) == Some(&true) && letters(&who).is_some_and(|one| one.ends_with('.') && one.len() == args.len() + 1);
        if let Some(more) = more {
            let how = args.last().and_then(|one| self.text(&one.0));
            if role == Role::Scans && let Some(how) = how.as_ref().and_then(|one| scanned(one)).filter(|one| one.len() == more.len()) {
                let (all, to, first) = (more.to_vec(), to.take(), (who, args.len()));
                // `sscanf(text, ..)`
                let is_text = self.unit.name(*name).contains("sscanf");
                let from = args.first().filter(|one| args.len() == 2 && is_text && !matches!(one.0, Val::Sym(..))).cloned();
                steps.pop();
                steps.push(step);
                steps.extend(from.map(|one| self.call(place, THERE, None, vec![one])));
                return self.scan(place, to, how, all, first, steps);
            }
            let how = how.as_ref().and_then(|one| printed(one)).filter(|one| one.len() == more.len());
            if role == Role::Prints && let Some(how) = &how {
                shown = more.iter().zip(how).filter(|one| *one.1 == b's').map(|one| one.0.clone()).collect();
            }
            // `%p` prints the address itself. If nobody knows how it gets printed, each of them may be one
            if matches!(role, Role::Prints | Role::Says) {
                let is_shown = |at: usize| how.as_ref().is_none_or(|how| how[at] == b'p');
                printed_as_address = more.iter().enumerate().filter(|one| is_shown(one.0) && one.1.1 == Kind::Address).map(|one| one.1.clone()).collect();
            }
            // Whoever prints only looks at it, as long as there's no `%n`
            let only_looks = matches!(role, Role::Prints | Role::Says) && args.last().is_some_and(|one| self.only_looks(&one.0));
            if self.is_theirs.get(*name as usize) == Some(&true) && !only_looks {
                brought_more = more.to_vec();
            }
            let is_known = role != Role::Scans && (only_looks || !matches!(role, Role::Prints | Role::Says));
            let more: Vec<_> = more.iter().filter(|one| one.1 == Kind::Address).cloned().collect();
            if is_known && !more.is_empty() && self.unit.symbols[*name as usize].is == Is::Elsewhere {
                let new = format!("{MORE_INPUTS}:{}", self.unit.name(*name));
                let new = self.unit.symbol(&new);
                if let Some(Step { what: What::Call { who, .. }, .. }) = steps.last_mut() {
                    *who = Who::Known(new);
                }
            }
        }
        let writes_there = is_list && !(matches!(role, Role::Prints | Role::Says) && args.iter().nth_back(1).is_some_and(|one| self.only_looks(&one.0)));
        let fills = args.clone();
        for one in self.not_null.get(*name as usize).into_iter().flat_map(|all| all.iter()).filter_map(|at| args.get(*at)) {
            let is_asked = matches!(&one.0, Val::Reg(reg) if self.asked.contains(reg)) || matches!(one.0, Val::Sym(..));
            if one.1 == Kind::Address && !is_asked && !missing.contains(one) {
                missing.push(one.clone());
            }
        }
        let rooms = if self.has_rooms.get(*name as usize) == Some(&true) { self.rooms(*name, args) } else { vec![] };
        // What it gives comes from elsewhere, and its answer goes on under another name
        let given = to.filter(|_| brought.iter().any(|one| one.0 == GIVES) && *kind == Kind::Address).map(|old| (old, self.register()));
        *to = given.map(|one| one.1).or(*to);
        match role {
            Role::InText if args.first().is_some_and(|one| self.leads.is_own(&one.0)) => {
                let new = format!("__holds_{}", self.unit.name(*name));
                *name = self.unit.symbol(&new);
                steps.push(step);
            }
            Role::InText if *kind == Kind::Address && to.is_some() && !args.is_empty() => {
                let (old, found) = (*to, self.register());
                *to = Some(found);
                let (text, found) = (args[0].clone(), (Val::Reg(found), Kind::Address));
                steps.push(step);
                let who = Who::Known(self.unit.symbol(&format!("{WITHIN}{who}")));
                steps.push(Step { place, what: What::Call { to: old, kind: Kind::Address, who, args: vec![text, found], if_crash: None } });
            }
            Role::Scans | Role::ScansAList => {
                steps.push(step);
                steps.push(nobody_knows(place, TOO_LONG));
            }
            _ => steps.push(step),
        }
        if let Some((old, new)) = given {
            let what = What::Choose { to: old, kind: Kind::Address, when: Val::Num(1, 1), yes: Val::Reg(new), no: self.elsewhere() };
            steps.push(Step { place, what });
        }
        for (at, many) in brought.iter().filter(|one| one.0 != GIVES) {
            let far = super::far::of(&who, *at, &fills);
            fills.get(*at).into_iter().for_each(|one| self.may_bring(place, (who.clone(), *at), one, (many.is_some(), far), &fills, steps));
        }
        brought_more.iter().enumerate().for_each(|one| self.may_bring(place, (who.clone(), first + one.0), one.1, (false, None), &[], steps));
        steps.extend(printed_as_address.into_iter().map(|one| self.call(place, SHOWN, None, vec![one])).collect::<Vec<_>>());
        if writes_there {
            let to = self.register();
            steps.push(Step { place, what: What::Load { to, kind: Kind::Address, at: self.elsewhere(), null_crashes: false, is_head: false } });
            steps.push(self.brings(place, Val::Reg(to)));
        }
        steps.extend(missing.into_iter().map(|one| self.call(place, THERE, None, vec![one])).collect::<Vec<_>>());
        // Null crashes there. Where nobody can see what it is, asking for that would only make everything unsure
        let is_here = |one: SymId| self.unit.symbols[one as usize].is != Is::Elsewhere;
        let shown: Vec<_> = shown.into_iter().filter(|one| one.1 == Kind::Address && self.leads.is_shown(&one.0, &is_here)).collect();
        steps.extend(shown.into_iter().map(|one| self.call(place, THERE, None, vec![one])).collect::<Vec<_>>());
        for (name, mut args) in rooms {
            for one in args.iter_mut().filter(|one| one.1 == Kind::Num(32)) {
                let to = self.register();
                steps.push(Step { place, what: What::Turn { to, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a: one.0.clone() } });
                *one = (Val::Reg(to), Kind::Num(64));
            }
            steps.push(self.call(place, name, None, args));
        }
    }

    /// Is this a constant text, and nothing gets written back where it stands behind `...`? `%n` does that.
    fn only_looks(&self, how: &Val) -> bool {
        self.text(how).is_some_and(|one| !writes_back(&one))
    }

    /// `strcpy(to, "abc")`, `sprintf(to, "%s", "abc")`, `memset(to, 0, size)`: nobody has put anything in there that the program doesn't have itself.
    /// `%d` and `%u` only write digits, and a whole address made of those isn't one of a function in an ordinary program: three of them end below 0x400000,
    /// where programs begin. One digit copied over a part of an address isn't seen (`HANDOVER.md`, Known gaps). `%x` has letters, `%c` can be any byte.
    fn copies_constants(&self, name: SymId, args: &[(Val, Kind)], more: &[(Val, Kind)]) -> bool {
        let Some(copied) = copies(self.unit.name(name)) else { return false };
        let is_constant = |one: &(Val, Kind)| matches!(one.0, Val::Num(..)) || self.text(&one.0).is_some();
        let how = args.last().and_then(|one| self.text(&one.0)).and_then(|one| printed(&one)).filter(|one| one.len() == more.len()).unwrap_or_default();
        let is_digits = |at: usize, one: &(Val, Kind)| matches!(one.1, Kind::Num(_)) && how.get(at).is_some_and(|one| b"diu".contains(one));
        let are_constant = copied.iter().all(|at| args.get(*at).is_some_and(is_constant)) && more.iter().enumerate().all(|(at, one)| is_constant(one) || is_digits(at, one));
        are_constant && (!has_more(self.unit.name(name)) || args.last().and_then(|one| self.text(&one.0)).is_some_and(|one| says_all(&one)))
    }

    /// Which rooms this fills, and which it looks at. Whether all that's there may be looked at only counts if everybody can see where it is: whoever
    /// gets an address from somebody else would never be sure otherwise.
    fn rooms(&self, name: SymId, args: &[(Val, Kind)]) -> Vec<(&'static str, Vec<(Val, Kind)>)> {
        let all = ROOMS.iter().filter(|one| is_in(one.3, self.unit.name(name)));
        let all = all.filter_map(|&(what, ref at, ref many, _)| {
            let room = args.get(*at).filter(|one| one.1 == Kind::Address)?;
            // The kernel only says that it can't look there
            let what = if what != LOOKS || self.leads.is_own(&room.0) { what } else if *at == 0 { LOOKS_THERE } else { return None };
            let many = many.iter().map(|one| match one {
                Is(many) => Some((Val::Num(*many, 64), Kind::Num(64))),
                Input(at) => args.get(*at).filter(|one| matches!(one.1, Kind::Num(32 | 64))).cloned(),
                Behind(_) => None,
            });
            Some((what, std::iter::once(Some(room.clone())).chain(many).collect::<Option<_>>()?))
        });
        all.collect()
    }

    fn asked(&self, function: &Function) -> FxHashSet<Reg> {
        let name = |one: SymId| &**self.unit.name(one);
        let is_asked = |step: &Step| match &step.what {
            What::Call { who: Who::Known(one), args, .. } if name(*one) == THERE => if let Some((Val::Reg(reg), _)) = args.first() { Some(*reg) } else { None },
            What::Load { to, at: Val::Sym(one, 0), .. } if matches!(name(*one), "stdin" | "stdout" | "stderr") => Some(*to),
            _ => None,
        };
        function.blocks.iter().flat_map(|one| &one.steps).filter_map(is_asked).collect()
    }

    /// What this hands over behind `...`.
    fn more<'a>(&self, what: &'a What) -> Option<&'a [(Val, Kind)]> {
        match what {
            What::Call { who: Who::Known(name), args, .. } if self.roles.get(*name as usize) == Some(&Role::HasMore) => Some(args),
            _ => None,
        }
    }

    fn text(&self, val: &Val) -> Option<Vec<u8>> {
        text(self.unit, val)
    }

    /// How many it has read, and then each place that got something.
    fn scan(&mut self, place: Place, to: Option<Reg>, how: Vec<Scanned>, all: Vec<(Val, Kind)>, (who, first): (Text, usize), steps: &mut Vec<Step>) {
        let number = |one: u64, bits: u8| (Val::Num(one as u128, bits), Kind::Num(bits));
        let got = to.unwrap_or_else(|| self.register());
        let count = how.iter().filter(|one| **one != Scanned::Place).count();
        // If it turns out to be somebody else's, they stand for nothing: `names::stands_for`
        let (scanned, read) = (format!("__holds_scanned:{who}"), format!("__holds_read:{who}"));
        steps.push(self.call(place, &scanned, Some(got), vec![number(count as u64, 32)]));
        let mut at = 0;
        for (number_of, (one, into)) in std::iter::zip(how, all).enumerate() {
            let (size, is_text) = match one {
                Scanned::Text(size) => (size, true),
                Scanned::Bytes(size) => (size, false),
                Scanned::Address => (8, false),
                Scanned::Place => (4, false),
            };
            let mut far = got;
            if one == Scanned::Place {
                // It isn't counted, so nobody knows whether it got that far
                far = self.register();
                steps.push(self.call(place, &scanned, Some(far), vec![number(at + 1, 32)]));
            }
            steps.push(self.call(place, &read, None, vec![into.clone(), number(size, 64), number(is_text as u64, 32), number(at, 32), (Val::Reg(far), Kind::Num(32))]));
            self.may_bring(place, (who.clone(), first + number_of), &into, (true, Some([Is(size as u128), Is(1)])), &[], steps);
            at += (one != Scanned::Place) as u64;
        }
    }

    /// Which calls write a text over what they still read.
    fn over(&self, function: &Function) -> FxHashSet<(usize, usize)> {
        let mut found = FxHashSet::default();
        for (block, one) in function.blocks.iter().enumerate() {
            for (at, step) in one.steps.iter().enumerate() {
                let What::Call { who: Who::Known(name), args, .. } = &step.what else { continue };
                let is_prints = self.roles.get(*name as usize) == Some(&Role::Prints);
                let (Some(to), true) = (args.first(), is_prints && matches!(&**self.unit.name(*name), "sprintf" | "snprintf")) else { continue };
                let size = args.get(1).and_then(|one| if let Val::Num(size, _) = one.0 { Some(size as u64) } else { None });
                let more = at.checked_sub(1).and_then(|at| self.more(&one.steps[at].what)).unwrap_or_default();
                if more.iter().chain(args.last()).any(|one| one.1 == Kind::Address && self.leads.is_over(&to.0, size, &one.0)) {
                    found.insert((block, at));
                }
            }
        }
        found
    }

    /// Which arrays with a variable length are gone in front of which steps. clang keeps the end of the stack before the first one of a block, and goes
    /// back to it at the end of the block.
    fn gone(&self, function: &Function) -> FxHashMap<(usize, usize), Vec<Reg>> {
        let mut found: FxHashMap<(usize, usize), Vec<Reg>> = FxHashMap::default();
        let steps = || function.blocks.iter().enumerate().flat_map(|(block, one)| one.steps.iter().enumerate().map(move |(at, one)| ((block, at), &one.what)));
        let is_role = |who: &Who, role| matches!(who, Who::Known(name) if self.roles[*name as usize] == role);
        let ends: Vec<_> = steps().filter_map(|(at, one)| match one {
            What::Call { who, args, .. } if is_role(who, Role::Restores) => Some((at, args.first()?.0.clone())),
            _ => None,
        }).collect();
        if ends.is_empty() {
            return found;
        }
        // Where each of these places got kept
        let (mut from, mut kept) = (FxHashMap::default(), FxHashMap::default());
        for (place, one) in steps() {
            match one {
                What::Load { to, at: Val::Reg(at), .. } => _ = from.entry(*to).or_insert(*at),
                What::Store { kind: Kind::Address, at: Val::Reg(at), .. } => _ = kept.entry(*at).or_insert(place),
                _ => {}
            }
        }
        let slots: Vec<_> = ends.iter().filter_map(|(end, val)| if let Val::Reg(val) = val { Some((*end, *kept.get(from.get(val)?)?)) } else { None }).collect();
        let ways = super::order::Ways::of(function);
        for (at, one) in steps() {
            if let What::Room { to, size, .. } = one && !matches!(size, Val::Num(..)) {
                // The last one that's kept before it is the one of its own block
                let before = slots.iter().filter(|one| ways.comes_first(one.1, at));
                let Some(own) = before.map(|one| one.1).reduce(|a, b| if ways.comes_first(a, b) { b } else { a }) else { continue };
                for (end, _) in slots.iter().filter(|one| one.1 == own && ways.comes_first(at, one.0)) {
                    found.entry(*end).or_default().push(*to);
                }
            }
        }
        found
    }
}

/// `%n`: how much has been printed gets written.
fn writes_back(how: &[u8]) -> bool {
    how.split(|one| *one == b'%').skip(1).any(|one| one.iter().find(|one| one.is_ascii_alphabetic() && !b"hlLqjzt".contains(one)) == Some(&b'n'))
}

/// Does it only print what it's handed, and in the same way everywhere? `%m` is what went wrong the last time, and `%lc` what the language makes of it.
fn says_all(how: &[u8]) -> bool {
    let mut parts = how.split(|one| *one == b'%').skip(1);
    // Two of them, `%%`, leave nothing in between
    while let Some(one) = parts.next() {
        let is_fine = match one.iter().position(|one| !b"0123456789.-+ #*hljzt".contains(one)) {
            Some(at) => b"diouxXp".contains(&one[at]) || b"cs".contains(&one[at]) && !one[..at].contains(&b'l'),
            None if one.is_empty() => parts.next().is_some(),
            None => false,
        };
        if !is_fine {
            return false;
        }
    }
    true
}

/// `%s: %*d`: what each input gets printed as, `s**d` with the width as an input of its own.
fn printed(how: &[u8]) -> Option<Vec<u8>> {
    let (mut found, mut rest) = (vec![], how.iter());
    while rest.any(|one| *one == b'%') {
        loop {
            match *rest.next()? {
                b'*' => found.push(b'*'),
                b'%' => break,
                b'$' => return None,
                one if one.is_ascii_alphabetic() && !b"hlLqjzt".contains(&one) => {
                    if one != b'm' {
                        found.push(one);
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    Some(found)
}

/// What `scanf` puts into one of its places, and how many bytes that needs.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scanned {
    Bytes(u64),
    Text(u64),
    Address,
    /// `%n`: how far it has got.
    Place,
}

/// `%d %9s`: a number with 4 bytes, and a text with up to 10. None if there's one without an end, or one that isn't known here.
fn scanned(how: &[u8]) -> Option<Vec<Scanned>> {
    let (mut found, mut rest) = (vec![], how);
    while let Some(at) = rest.iter().position(|one| *one == b'%') {
        rest = &rest[at + 1..];
        let mut take = |is_one: &dyn Fn(&u8) -> bool| {
            let (one, more) = rest.split_at(rest.iter().take_while(|one| is_one(one)).count());
            rest = more;
            one
        };
        let is_skipped = !take(&|one| *one == b'*').is_empty();
        let width: Option<u64> = std::str::from_utf8(take(&u8::is_ascii_digit)).ok()?.parse().ok();
        let (long, bytes) = match take(&|one| b"hlLqjzt".contains(one)) {
            b"" => (false, 4),
            b"hh" => (true, 1),
            b"h" => (true, 2),
            b"L" => (true, 16),
            b"l" | b"ll" | b"q" | b"j" | b"z" | b"t" => (true, 8),
            _ => return None,
        };
        let (kind, behind) = rest.split_first()?;
        rest = behind;
        let new = match kind {
            b'%' => continue,
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' => Scanned::Bytes(bytes.min(8)),
            b'a' | b'e' | b'f' | b'g' | b'A' | b'E' | b'F' | b'G' if bytes >= 4 => Scanned::Bytes(bytes),
            b'p' if !long => Scanned::Address,
            b'n' if !long => Scanned::Place,
            b'c' if !long => Scanned::Bytes(width.unwrap_or(1)),
            b's' | b'[' if !long => {
                if *kind == b'[' {
                    // `]` belongs to the list if it stands right at its beginning
                    let begin = rest.starts_with(b"^") as usize + 1;
                    rest = rest.get(begin + rest.get(begin..)?.iter().position(|one| *one == b']')? + 1..)?;
                }
                if is_skipped { continue } else { Scanned::Text(width?.checked_add(1)?) }
            }
            _ => return None,
        };
        found.extend(Some(new).filter(|_| !is_skipped));
    }
    Some(found)
}

/// A fixed address has commas of its own.
#[test]
fn which_input_is_a_text() {
    let of = |from: &str| {
        let ir = format!("\ndefine void @f() {{\n  %text = alloca [80 x i8], align 16\n  %call = call i64 @readlink(ptr noundef {from}, ptr noundef %text, i64 noundef 80), !dbg !5\n}}\n!5 = !DILocation(line: 3, column: 1, scope: !4)\n");
        texts(&ir)
    };
    for from in ["%x", "@name", "getelementptr inbounds ([4 x [80 x i8]], ptr @names, i64 0, i64 1)", "getelementptr inbounds (%struct.a, ptr getelementptr inbounds ([4 x %struct.a], ptr @all, i64 0, i64 1), i32 0, i32 1)"] {
        assert_eq!(of(from), [((0, 3, "readlink".into(), 1), 80)].into_iter().collect(), "{from}");
    }
}

/// Since 19, clang asks whether a fixed address is null, and one can stand in another.
#[test]
fn a_question_about_a_fixed_address() {
    let at = "getelementptr inbounds (%struct.a, ptr getelementptr inbounds ([4 x %struct.a], ptr @all, i64 0, i64 1), i32 0, i32 1)";
    let ir = format!("define void @f() {{\nentry:\n  %0 = icmp ne ptr {at}, null, !dbg !7, !nosanitize !9\n  br i1 %0, label %cont, label %trap, !dbg !7, !nosanitize !9\n\n\
        trap:\n  call void @llvm.ubsantrap(i8 16), !dbg !7, !nosanitize !9\n  unreachable, !dbg !7, !nosanitize !9\n\ncont:\n  ret void, !dbg !8\n}}\n");
    assert!(there(&ir).contains(&format!("  call void @{THERE}(ptr {at}), !dbg !7\n  br label %cont, !dbg !7")), "{}", there(&ir));
}

#[test]
fn what_scanf_reads() {
    use Scanned::*;
    let all = |how: &str| scanned(how.as_bytes());
    assert_eq!(all("%d%% %hhu,%ld %Lf %lf%n"), Some(vec![Bytes(4), Bytes(1), Bytes(8), Bytes(16), Bytes(8), Place]));
    assert_eq!(all("%*s %9s%c%4c %3[]a] %2[^]b]x%*[^\n]%p"), Some(vec![Text(10), Bytes(1), Bytes(4), Text(4), Text(3), Address]));
    for odd in ["%s", "%[a]", "%ls", "%1$d", "%y", "%", "%5[ab", "%ms", "%hn"] {
        assert_eq!(all(odd), None, "{odd}");
    }
}

#[test]
fn whether_a_text_writes() {
    assert!(says_all(b"%d%% of %-5.*s%lu%c") && ["%m", "%d%", "%lc", "%C", "%S", "%'d", "%f", "%1$d", "%n", "%y"].iter().all(|one| !says_all(one.as_bytes())));
    assert!(writes_back(b"%d %n") && writes_back(b"%5hhn") && !writes_back(b"%d now %s\n") && !writes_back(b"n"));
}
