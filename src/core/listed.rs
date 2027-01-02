//! What a list says about the library (`Look::listed`, and `lang/lists.rs` for what only stands in there) counts beside everything else, and nothing that somebody has seen takes it away. (Only for the tests.)

use super::answer::Answer;
use super::check::answers;
use super::form::Unit;
use super::words::Needs;
use crate::lang::lists::List;
use crate::lang::{Bodies, Does, Look, Outside, toy};
use std::sync::Arc;

/// These are the library's. `quiet` needs nothing as far as anybody can see, and `maybe` shows where it looks at the clock.
const LIBRARY: [&str; 6] = ["fn quiet(n: number) = n + 1", "fn outer(n: number) = quiet(n) * 2", "fn maybe(n: number) = if n == 0 then 1 else clock()", "fn twice(by: code) = by(1) + by(2)", "fn once(by: code) = by(1)", "fn further(by: code) = once(by)"];

fn list(text: &str) -> List {
    let count = text.lines().filter(|one| !one.starts_with(['\t', '#'])).count();
    List::read(Box::leak(format!("# holds list 1\n# runtime\tToy\town\t1\n# today\tenvironment(change)\tprocess\n{text}\n# end\t{count}\n").into_boxed_str())).unwrap()
}

fn unit(look: &mut Look) -> &mut Unit {
    Arc::get_mut(&mut look.units[0]).unwrap()
}

/// The library has code here, and this list says something about it as well.
fn look(list: &[(&str, &str)], source: &str) -> Look {
    let mut look = toy::look("main.toy", &format!("{}\n{source}", LIBRARY.join("\n")));
    look.troubles.iter().for_each(|one| panic!("{}: {}", one.line, one.what));
    unit(&mut look).functions.iter_mut().take(LIBRARY.len()).for_each(|one| one.is_ours = false);
    look.functions.drain(..LIBRARY.len());
    look.listed = Arc::new(list.iter().map(|one| (one.0.into(), Needs::word(one.1).unwrap())).collect());
    look
}

/// Nobody has any code of it: only the list knows these.
fn only_listed(text: &str, source: &str) -> Look {
    let (mut look, list) = (look(&[], source), list(text));
    Arc::make_mut(&mut look.outside).extend(list.names().map(|name| (name.into(), list.says(name, Needs::NOTHING).unwrap().outside())));
    look
}

fn shown(one: &Answer) -> String {
    format!("{} / {} / {}", one.needs.words().collect::<Vec<_>>().join(" "), one.open.as_deref().unwrap_or("-"), one.promise().unwrap_or("-"))
}

/// What it says about the last function.
fn last(look: &Look) -> String {
    shown(&answers(look).pop().unwrap())
}

/// A proof goes into the body and sees nothing of what the list says. It may only say that nobody gets there at all.
#[test]
fn a_proof_takes_nothing_from_a_list() {
    let says = |body: &str| last(&look(&[("quiet", "prints")], &format!("fn f(a: number) {body}")));
    assert_eq!(last(&look(&[], "fn f(a: number) uses nothing = quiet(3)")), " / - / kept");
    assert_eq!(says("uses nothing = quiet(3)"), "prints / - / broken");
    assert_eq!(says("uses prints = quiet(3)"), "prints / - / kept");
    assert_eq!(says("uses clock = quiet(a)"), "prints / - / broken");
    assert_eq!(says("uses nothing = if a % 1000 == 77 then quiet(a) else 1"), "prints / - / broken");
    assert_eq!(says("uses nothing = if a % 1000 == 1077 then quiet(a) else 1"), " / - / kept");
    // Somebody else of the library is in between
    assert_eq!(says("uses nothing = outer(3)"), "prints / - / broken");
    assert_eq!(says("uses nothing = twice(quiet)"), "prints / - / broken");
    assert_eq!(says("= outer(3)"), "prints / - / -");
}

/// Here the proof has seen the place itself that the need comes from, and nobody gets there.
#[test]
fn a_need_that_the_body_shows() {
    let says = |list: &[(&str, &str)], body: &str| last(&look(list, &format!("fn f(a: number) uses nothing = {body}")));
    for list in [&[][..], &[("maybe", "clock")]] {
        assert_eq!(says(list, "maybe(0)"), " / - / kept");
        assert_eq!(says(list, "maybe(a)"), "clock / - / broken");
    }
    // The clock is seen, the rest isn't
    assert_eq!(says(&[("maybe", "prints")], "maybe(0)"), "clock prints / - / broken");
    let only_clock = look(&[("maybe", "prints")], "fn f(a: number) uses clock = maybe(a)");
    assert_eq!(last(&only_clock), "clock prints / - / broken");
}

#[test]
fn a_function_of_the_project_is_still_itself() {
    let mut one = look(&[("quiet", "prints"), ("mine", "prints")], "fn mine() = 3\nfn f() uses nothing = mine()");
    assert_eq!(last(&one), " / - / kept");
    unit(&mut one).functions.iter_mut().for_each(|one| one.is_ours = true);
    assert_eq!(last(&one), " / - / kept");
}

/// The table of the language and the list both say something, and both count. What the table doesn't know doesn't get better by that.
#[test]
fn a_list_and_a_table_add_up() {
    let says = |source: &str, known: Outside| {
        let mut one = look(&[("clock", "files"), ("odd", "files")], source);
        Arc::make_mut(&mut one.outside).insert("odd".into(), known);
        last(&one)
    };
    assert_eq!(says("fn f() uses clock = clock()", Outside::quiet()), "clock files / - / broken");
    assert_eq!(says("fn f() uses nothing = odd()", Outside::quiet()), "files / - / broken");
    assert_eq!(says("fn f() uses files = odd()", Outside::quiet()), "files / - / kept");
    assert_eq!(says("fn f() uses files = odd()", Outside::open("nobody knows")), "files / nobody knows / open");
    // What a crash prints on its way isn't what the function does, whoever says it
    assert_eq!(last(&look(&[("crash", "prints")], "fn f(a: number) uses nothing = if a == 3 then crash() else 1")), " / - / kept");
}

/// A start runs before anybody has searched, so nobody knows yet whether the body shows all that the list says. What it gives is still the same.
#[test]
fn a_start_that_gets_to_it() {
    let says = |list: &[(&str, &str)], line: &str| {
        let one = answers(&look(list, &format!("keep n = quiet(3)\nfn f() {line}"))).pop().unwrap();
        format!("{} / {:?}", shown(&one), one.types.first().map(|one| &one.verdict))
    };
    for line in ["-> 4..4 = n", "-> 5..5 = n", "uses nothing = n"] {
        assert_eq!(says(&[("quiet", "prints")], line), says(&[], line), "{line}");
    }
}

/// The library's bodies, for whoever asks for one.
struct Library(Vec<Arc<Unit>>);

impl Bodies for Library {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        self.0.iter().find(|unit| unit.functions.iter().any(|one| **unit.name(one.symbol) == *name)).cloned()
    }

    fn mark(&self) -> Option<u64> {
        Some(1)
    }
}

/// As in Rust: the search has the library's code in front of it, and a proof fetches a body only when it gets there. It doesn't see there what the list says, and nobody may forget that.
#[test]
fn a_body_that_only_a_proof_fetches() {
    let shared = |table: Option<Outside>, list: &[(&str, &str)], source: &str, has_own: bool| {
        let mut library = look(&[], "fn least() = 0");
        unit(&mut library).functions.iter_mut().for_each(|one| one.is_ours = false);
        let mut one = toy::look("main.toy", source);
        one.bodies = Some(Arc::new(Library(library.units.clone())));
        one.own = has_own.then(|| Arc::new(crate::lang::Own { units: library.units, outside: Default::default(), told: Default::default(), goes_in: Default::default() }));
        one.listed = look(list, "fn least() = 0").listed;
        Arc::make_mut(&mut one.outside).extend(table.map(|one| ("quiet".into(), one)));
        last(&one)
    };
    let says = |list: &[(&str, &str)], source: &str| shared(None, list, source, true);
    assert_eq!(says(&[], "fn f() uses nothing = quiet(3)"), " / - / kept");
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses nothing = quiet(3)"), "prints / - / broken");
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses prints = quiet(3)"), "prints / - / kept");
    // Somebody else of the library calls it there, and that one is in the same unit
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses nothing = outer(3)"), "prints / - / broken");
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses nothing = twice(quiet)"), "prints / - / broken");
    // These are open by words, and the second way of the search puts the library's code into them. Each of the functions in there has a name that the list may know
    for one in ["quiet", "outer", "twice", "once", "further"] {
        for call in ["quiet(3)", "outer(3)", "twice(quiet)", "once(quiet)", "further(quiet)", "twice(outer)", "once(outer)", "further(outer)"] {
            let gets_there = match one {
                "quiet" => true,
                "once" => call.contains(one) || call.contains("further"),
                other => call.contains(other),
            };
            let right = if gets_there { "prints / - / broken" } else { " / - / kept" };
            assert_eq!(says(&[(one, "prints")], &format!("fn f() uses nothing = {call}")), right, "{one} in {call}");
            assert_eq!(says(&[(one, "prints")], &format!("fn f(a: number) uses nothing = if a % 1000 == 1077 then {call} else 1")), " / - / kept", "{one} in {call}");
        }
    }
    // Nobody gets there
    assert_eq!(says(&[("quiet", "prints")], "fn f(a: number) uses nothing = if a % 1000 == 1077 then quiet(a) else 1"), " / - / kept");
    // The body shows the clock itself, and the proof sees that nobody gets to that place
    assert_eq!(says(&[("maybe", "clock")], "fn f() uses nothing = maybe(0)"), " / - / kept");
    assert_eq!(says(&[("maybe", "clock")], "fn f(a: number) uses nothing = maybe(a)"), "clock / - / broken");
    assert_eq!(says(&[("maybe", "prints")], "fn f() uses nothing = maybe(0)"), "clock prints / - / broken");
    // Nobody has searched in this one, so all that the list says counts
    assert!(!shared(None, &[("quiet", "prints")], "fn f() uses nothing = quiet(3)", false).ends_with("kept"));
    assert!(!shared(None, &[("maybe", "clock")], "fn f() uses nothing = maybe(0)", false).ends_with("kept"));
    // The table knows it as well. If that says that it's a crash, it stays one, and what it prints on its way counts for nobody
    for (does, right) in [(Does::Anything, "prints / - / broken"), (Does::Crashes, " / - / kept")] {
        assert_eq!(shared(Some(Outside { does, ..Outside::quiet() }), &[("quiet", "prints")], "fn f() uses nothing = quiet(3)", true), right);
    }
}

/// The library's own code only gets looked at for the needs, on a second way, and there a small one goes into its caller.
#[test]
fn code_of_its_own() {
    let open = || Outside::open("nobody has looked");
    let says_with = |table: &str, list: &[(&str, &str)], source: &str| {
        let mut library = look(&[], "fn least() = 0");
        unit(&mut library).functions.iter_mut().for_each(|one| one.is_ours = false);
        let mut one = toy::look("main.toy", source);
        one.own = Some(Arc::new(crate::lang::Own { units: library.units, outside: Default::default(), told: Default::default(), goes_in: Default::default() }));
        one.listed = look(list, "fn least() = 0").listed;
        Arc::make_mut(&mut one.outside).extend(table.split(' ').filter(|one| !one.is_empty()).map(|one| (one.into(), open())));
        last(&one)
    };
    let says = |list: &[(&str, &str)], source: &str| says_with("", list, source);
    assert_eq!(says(&[], "fn f() uses nothing = quiet(3)"), " / - / kept");
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses nothing = quiet(3)"), "prints / - / open");
    assert_eq!(says(&[("quiet", "prints")], "fn f() uses nothing = outer(3)"), "prints / - / open");
    assert_eq!(says(&[("quiet", "prints")], "fn now(n: number) = clock()\nfn f() uses nothing = twice(now)"), "clock / - / open");
    assert_eq!(says(&[("quiet", "prints"), ("outer", "files"), ("twice", "waits")], "fn f() uses nothing = twice(outer)"), "files prints waits / - / open");
    // The table knows nothing about these, and their code does. On the second way it gets put into the caller, and then nobody sees the name any more that the list has
    let now = "fn now(n: number) = clock()\nfn f() = ";
    for (table, name) in [("once", "once"), ("further", "further"), ("further once", "further")] {
        assert_eq!(says_with(table, &[], &format!("{now}{name}(now)")), "clock / - / -", "{table}");
        assert_eq!(says_with(table, &[("once", "waits")], &format!("{now}{name}(now)")), "clock waits / - / -", "{table}");
    }
}

const LISTED: &str = "abs\t-\nsetenv\tenvironment(change)\nsorts\t-\t2\nodd\topen";

/// Only a list knows these. It says what they need, and the worst counts for everything else.
#[test]
fn what_only_a_list_knows() {
    let says = |source: &str| last(&only_listed(LISTED, &format!("fn now(n: number) = clock()\nfn same(n: number) = n * 2\n{source}")));
    assert_eq!(says("fn f() uses nothing = abs(3)"), " / - / kept");
    assert_eq!(says("fn f() uses nothing = setenv(3)"), "process / - / broken");
    assert_eq!(says("fn f() uses process = setenv(3)"), "process / - / kept");
    // Today's word keeps its meaning
    assert_eq!(says("fn f() uses environment = setenv(3)"), "process / - / broken");
    assert!(says("fn f() uses nothing = odd(3)").ends_with(" / open"));
    // It gives anything, and may have written into what it was handed
    let types = |source: &str| format!("{:?}", answers(&only_listed(LISTED, source)).pop().unwrap().types[0].verdict);
    assert!(types("fn f() -> 3..3 = abs(3)").starts_with("Unsure"));
    assert!(types("fn f() -> 5..5 = do abs(new(5)) then 5").starts_with("Ok"));
    assert!(types("keep b = new(5)\nfn f() -> 5..5 = do abs(b) then get(b)").starts_with("Unsure"));
}

/// The list doesn't say what it does with a function that it's handed: maybe it calls it, maybe somebody else does later on. So that's open, and not fine.
#[test]
fn a_function_for_somebody_of_whom_only_a_list_knows() {
    let says = |source: &str| last(&only_listed(LISTED, &format!("fn now(n: number) = clock()\nfn same(n: number) = n * 2\n{source}")));
    for handed in ["now", "same"] {
        let said = says(&format!("fn f() uses nothing = abs({handed})"));
        assert!(said.contains("nobody has said what becomes of it") && said.ends_with(" / open"), "{said}");
    }
    assert!(says("fn f(by: code) uses nothing = abs(by)").contains("nobody has said what becomes of it"));
    // Nobody knows what lies in there, and that may be a function. In the second one, it's `abs` itself that may have put one there, for the next time
    for source in ["fn f(b: box) uses nothing = abs(b)", "fn f() uses nothing = abs(new(5))"] {
        assert!(says(source).contains("nobody has said what becomes of it"), "{source}");
    }
    // And here the list says it, so that one's needs count. It may also call what somebody has handed it before, and that stays open
    let (now, same, by) = (says("fn f() uses nothing = sorts(3, now)"), says("fn f() uses nothing = sorts(3, same)"), says("fn f(by: code) uses nothing = sorts(3, by)"));
    assert!(now.starts_with("clock / calls a function") && now.ends_with(" / open"), "{now}");
    assert!(same.starts_with(" / calls a function") && same.ends_with(" / open"), "{same}");
    assert!(by.starts_with(" / calls ") && by.ends_with(" / open"), "{by}");
}
