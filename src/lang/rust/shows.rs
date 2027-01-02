//! Functions of Rust's library that show values, and of which there's only the machine code: `panic!("{}", x)`, `assert_eq!`, `.expect()` and `println!` end in one of these.
//!
//! They get a list with the address of each value and the function that shows it, or a value with the table of its `Debug`. They call just those, each with its own value and with a `Formatter`, and look at nothing of it themselves.
//! Without that, all that the table could say is "calls whatever it finds, with whatever it has", and then nobody knows any more what `x` is afterwards. What the `Formatter` leads to is the library's own: the room for a text, or what
//! gets printed. `holds.library` stands for that: wherever somebody looks in there, he finds the same table, and in that the three functions of a `dyn fmt::Write`.

use super::library::{path_of, shown};
use crate::core::check::in_parallel;
use crate::core::form::{Global, Kind, Place, Text, Unit, Val, What, Who};
use crate::lang::{Calls, Each, Gets, Has, Keeps, Outside, Runs, Writes};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

const LIBRARY: &str = "holds.library";
const TABLE: &str = "holds.library_table";
const WRITES: &str = "holds.library_writes";
const WRITES_ALL: &str = "holds.library_writes_all";

const FORMATTER: Gets = Gets::Own(LIBRARY);
const ITEM: &[Gets] = &[Gets::InItem(0), FORMATTER];

/// The arguments of a `format_args!`, 16 bytes for each: the address of the value, and the function that shows it.
const fn list(at: u8, behind: Option<u16>) -> Runs {
    Runs::Each(Each { list: (at, behind), size: 16, who: 8, gets: ITEM })
}

/// The first function in the table of a `dyn Debug`, behind how to drop it, its size and its alignment.
const fn by_table(value: &'static [Gets], table: u8) -> Runs {
    Runs::Behind(table, 24, value)
}

const ONE: Runs = list(1, None);
// Until 1.92 an `Arguments` was a struct with three lists, and the second one has the values. It comes in by its address
const OLD: Runs = list(0, Some(16));

/// Whom does it call, and which inputs does it only hand on? `many`: how many inputs it gets, which tells the two layouts of `Arguments` apart. Nothing for one that looks different from both.
fn words(path: &str, many: usize) -> Option<(Runs, &'static [u8])> {
    const ERROR: &[Gets] = &[Gets::Input(2), FORMATTER];
    const LEFT: Runs = by_table(&[Gets::Input(1), FORMATTER], 2);
    const RIGHT: Runs = by_table(&[Gets::Input(3), FORMATTER], 4);
    const WITH_TEXT: &[Runs] = &[LEFT, RIGHT, list(6, None)];
    const WITH_OLD_TEXT: &[Runs] = &[LEFT, RIGHT, list(5, Some(16))];
    Some(match (path, many) {
        // The arguments, and the place in the source
        ("core::panicking::panic_fmt" | "core::panicking::const_panic_fmt", 3) | ("core::panicking::panic_nounwind_fmt", 4) | ("std::io::stdio::_print" | "std::io::stdio::_eprint", 2) => (ONE, &[1]),
        ("core::panicking::panic_fmt" | "core::panicking::const_panic_fmt", 2) | ("core::panicking::panic_nounwind_fmt", 3) | ("std::io::stdio::_print" | "std::io::stdio::_eprint", 1) => (OLD, &[0]),
        // A text with its length, the error with its table, and the place. From 1.101 on, there's one around it for each kind of error, which adds the table
        ("core::result::unwrap_failed" | "core::result::unwrap_failed::unwrap_failed_inner", 5) => (by_table(ERROR, 3), &[2, 3]),
        // Which question it was, both values with their tables, the arguments if somebody has written a text of his own, and the place
        ("core::panicking::assert_failed_inner", 8) => (Runs::Some(WITH_TEXT), &[1, 2, 3, 4, 6]),
        ("core::panicking::assert_failed_inner", 7) => (Runs::Some(WITH_OLD_TEXT), &[1, 2, 3, 4, 5]),
        _ => return None,
    })
}

/// Says it to the table, for each of them that the project calls.
pub fn add(table: &mut FxHashMap<Text, Outside>, units: &[Arc<Unit>]) {
    let all = in_parallel(units, |unit| {
        let mut found: FxHashMap<Text, (Runs, &'static [u8])> = FxHashMap::default();
        // Nearly no name is one of them, and it takes long to read one
        let is_one = |name: &str| ["panic_fmt", "panic_nounwind_fmt", "unwrap_failed", "assert_failed_inner", "_print", "_eprint"].iter().any(|one| name.contains(one));
        let named: Vec<Option<String>> = unit.symbols.iter().map(|one| is_one(&one.name).then(|| path_of(&one.name))).collect();
        for blocks in unit.functions.iter().filter(|_| named.iter().any(Option::is_some)).map(|one| one.blocks.opened()) {
            for step in blocks.iter().flat_map(|one| &one.steps) {
                if let What::Call { who: Who::Known(name), args, .. } = &step.what
                    && let Some(path) = &named[name.at()]
                    && let Some(words) = words(path, args.len())
                {
                    found.insert(unit.name(*name).clone(), words);
                }
            }
        }
        found
    });
    // In the order of the pieces, so that the last one counts as always
    let found: FxHashMap<Text, (Runs, &'static [u8])> = all.into_iter().flatten().collect();
    for (name, (runs, hands_on)) in &found {
        if let Some(one) = table.get_mut(name).filter(|one| one.open.is_none() && one.calls == Calls::Now) {
            // What it writes to is its own, and the values only get read
            *one = Outside { runs: *runs, hands_on, has: Has::Inputs, writes: Writes::Nothing, ..one.clone() };
        }
    }
    if !found.is_empty() {
        // Somebody else may read what gets written there, and do something by it
        let writes = Outside { writes: Writes::Nothing, keeps: Keeps::Bytes, is_alone: false, ..Outside::quiet() };
        let is_old = found.values().any(|one| one.0 == OLD) || found.values().any(|one| matches!(one.0, Runs::Some([.., Runs::Each(Each { list: (_, Some(_)), .. })])));
        let (runs, hands_on): (Runs, &[u8]) = if is_old { (list(1, Some(16)), &[1]) } else { (list(2, None), &[2]) };
        table.insert(WRITES_ALL.into(), Outside { calls: Calls::Now, runs, hands_on, ..writes.clone() });
        table.insert(WRITES.into(), writes);
    }
}

/// `assert_failed::<u32, u32>` is in the project's own pieces, since it's made for each pair of types. Its body says which functions show them.
pub fn with_body(units: &[Arc<Unit>]) -> FxHashSet<Text> {
    let all = units.iter().flat_map(|unit| unit.functions.iter().filter(|one| !one.is_ours).map(|one| unit.name(one.symbol)));
    all.filter(|name| adds_who_shows(name)).cloned().collect()
}

/// The functions of `fmt::Arguments` in there. By one of them, `format!("abc")` says that there are no values to show, and by another one the library asks for that. Whoever doesn't see the answer there goes on with the values of a text
/// that has none.
pub fn answering(unit: &Unit) -> Vec<Text> {
    let all = unit.functions.iter().filter(|one| !one.is_ours).map(|one| unit.name(one.symbol));
    all.filter(|name| name.contains("Arguments") && path_of(name).starts_with("core::fmt::Arguments::")).cloned().collect()
}

/// They only add the functions that show the values, and hand all of that on to one who crashes: `assert_failed::<u32, u32>`, and from 1.101 on `unwrap_failed::<u8>`.
pub fn adds_who_shows(name: &str) -> bool {
    name.contains("assert_failed") && path_of(name) == "core::panicking::assert_failed" || name.contains("unwrap_failed") && path_of(name) == "core::result::unwrap_failed" && shown(name).contains("unwrap_failed::<")
}

/// What the library has of its own, if somebody in the table needs it.
pub fn unit(table: &FxHashMap<Text, Outside>, units: &[Arc<Unit>]) -> Option<Unit> {
    let is_there = units.iter().any(|unit| unit.symbols.first().is_some_and(|one| &*one.name == LIBRARY));
    if !table.contains_key(WRITES) || is_there {
        return None;
    }
    let mut unit = Unit::default();
    unit.files.push("".into());
    let [library, named, writes, writes_all] = [LIBRARY, TABLE, WRITES, WRITES_ALL].map(|one| unit.symbol(one));
    // How to drop it, its size, its alignment, and then `write_str`, `write_char` and `write_fmt`
    let whom = [writes, writes, writes, writes, writes, writes_all];
    let parts = whom.iter().zip(0..).map(|(one, at)| if (1..3).contains(&at) { (8 * at, Val::Num(8, 64), Kind::Num(64)) } else { (8 * at, Val::Sym(*one, 0), Kind::Address) }).collect();
    unit.add_global(Global { symbol: named, size: 48, align: 8, parts, is_constant: true, may_get_code: false, place: Place::default() });
    // Nobody here knows where in a `Formatter` its room stands, so it's everywhere
    let parts = (0..32).map(|at| (8 * at, Val::Sym(named, 0), Kind::Address)).collect();
    unit.add_global(Global { symbol: library, size: 256, align: 8, parts, is_constant: true, may_get_code: false, place: Place::default() });
    Some(unit)
}
