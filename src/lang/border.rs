//! What the core can find out by itself if a language part has forgotten something: a `holds:` line that nobody has read, an entry that stands alone, a unit that isn't as the form wants it.
//! Only for tests and the kit (`tests/sdk/README.md`), where each find counts as a fault. In everybody's run it would cost time, and a note beside a wrong `kept` helps nobody.

use super::*;
use rustc_hash::FxHashSet;
use crate::core::{faults, lines};

/// Java reads `\u002f` as `/` before anything else, so there can be a comment where nobody sees one, and none where somebody does.
fn reads_escapes_first(language: &dyn Language) -> bool {
    language.has(Path::new("A.java"))
}

/// Everything that's wrong with this look. `is_note`: not wrong by itself, but somebody may want to know. `text_of`: what stands in a file of the look right now.
/// `with_library`: also the units of the language's own library, which are many in Rust.
pub fn check(look: &Look, language: &dyn Language, text_of: &dyn Fn(&str) -> Option<String>, with_library: bool) -> Vec<Trouble> {
    let mut found = unanswered(look, language, text_of);
    found.extend(lone(look));
    for unit in look.units.iter().chain(look.own.iter().filter(|_| with_library).flat_map(|one| &one.units)) {
        found.extend(faults::faults(unit).into_iter().take(3).map(|what| Trouble { file: unit.files.first().cloned().unwrap_or_default(), line: 0, what: format!("the unit has a fault: {what}"), is_note: false }));
    }
    found.extend(of_nobody(look));
    found
}

/// Every `holds:` line in a comment has to have come back in some way: as the line of a function, as one that belongs to nothing, or as an error. If there are several in one line, then each of them.
fn unanswered(look: &Look, language: &dyn Language, text_of: &dyn Fn(&str) -> Option<String>) -> Vec<Trouble> {
    let mut answered: FxHashMap<(&str, u32), FxHashSet<(&str, &str)>> = FxHashMap::default();
    for one in &look.functions {
        let said = one.uses.iter().map(|one| (one.0, "uses")).chain(one.limits.iter().map(|one| (one.line, &*one.what)));
        said.for_each(|(line, what)| _ = answered.entry((&*one.file, line)).or_default().insert((&*one.name, what)));
    }
    let named: FxHashSet<(&str, u32)> = look.loose.iter().map(|one| (&*one.file, one.line)).chain(look.troubles.iter().filter(|one| one.line > 0).map(|one| (&*one.file, one.line))).collect();
    // If nothing of a file could be read, that one error is the answer to all of its lines. A note isn't
    let hopeless: FxHashSet<&str> = look.troubles.iter().filter(|one| one.line == 0 && !one.is_note).map(|one| &*one.file).collect();
    let mut found = vec![];
    let files: std::collections::BTreeSet<&Text> = look.sources.iter().map(|one| &one.file).collect();
    for file in files.into_iter().filter(|one| !hopeless.contains(&***one)) {
        let Some(raw) = text_of(file) else { continue };
        let (text, line_of) = if reads_escapes_first(language) { plain::without_escapes(&raw) } else { (raw, None) };
        if !lines::may_be_in(&text) {
            continue;
        }
        let (mut line, mut until) = (1, 0);
        let mut wanted: std::collections::BTreeMap<u32, Vec<&str>> = std::collections::BTreeMap::new();
        for (from, to) in plain::comments_of(&text, &language.notation()) {
            line += text[until..from].matches('\n').count() as u32;
            until = from;
            let first = line_of.as_ref().map_or(line, |all| all[from]);
            let is_behind = stands_behind(&text[..from], &text[from..to]);
            for one in lines::in_comment(&text[from..to]).into_iter().filter(|one| lines::is_meant(one.said, None, is_behind)) {
                wanted.entry(first + one.down as u32).or_default().push(one.said);
            }
        }
        for (line, said) in wanted {
            let many = answered.get(&(&**file, line)).map_or(0, |one| one.len());
            if many < said.len() && !named.contains(&(&**file, line)) {
                let what = if many == 0 { format!("nobody has read this line: `{}`", said.join("`, `")) } else { format!("only {many} of these {} came back: `{}`", said.len(), said.join("`, `")) };
                found.push(Trouble { file: file.clone(), line, what, is_note: false });
            }
        }
    }
    found
}

/// `Mode mode /* holds: A */`: right behind a name or a type, there can only be a limit, so a mere name is one as well.
fn stands_behind(before: &str, comment: &str) -> bool {
    let line = before[before.rfind('\n').map_or(0, |one| one + 1)..].trim_end();
    !comment.starts_with("//") && !comment.contains('\n') && line.contains(['(', ',', ':']) && line.ends_with(|one: char| one.is_alphanumeric() || matches!(one, '_' | '>' | ']'))
}

/// Code of the project that stands in nothing that's on the list: nobody hears what it does, so the list may have forgotten a function. Or the compiler has made it, such as a constructor that nobody wrote.
fn of_nobody(look: &Look) -> Vec<Trouble> {
    let named: FxHashSet<&Text> = look.functions.iter().flat_map(|one| &one.bodies).collect();
    let mut found = vec![];
    for unit in &look.units {
        for one in unit.functions.iter().filter(|one| one.is_ours && one.place.line > 0 && !named.contains(unit.name(one.symbol))) {
            let Some(file) = unit.files.get(one.place.file as usize) else { continue };
            if !look.functions.iter().any(|other| other.file == *file && (other.first..=other.last).contains(&one.place.line)) {
                found.push(Trouble { file: file.clone(), line: one.place.line, what: format!("`{}` is code of the project, and nothing on the list has it", unit.name(one.symbol)), is_note: true });
            }
        }
    }
    found
}

/// One that's only on the list for what it needs as well stands beside another one that says the rest. Alone, it would answer for the whole function. Rust lists a function that way that only a debug build has: then its text is
/// among what the usual build leaves out, and the core says that nobody knows its values.
fn lone(look: &Look) -> Vec<Trouble> {
    let whole: FxHashSet<(&Text, &str, u32)> = look.functions.iter().filter(|one| !one.only_needs).map(|one| (&one.file, &*one.name, one.first)).collect();
    let is_left_out = |one: &Listed| look.sources.iter().filter(|source| source.file == one.file).flat_map(|source| &source.left_out).any(|part| (part.0..=part.1).contains(&one.last));
    let alone = look.functions.iter().filter(|one| one.only_needs && !whole.contains(&(&one.file, &*one.name, one.first)) && !is_left_out(one));
    alone.map(|one| Trouble { file: one.file.clone(), line: one.first, what: format!("`{}` is only on the list for its needs, and the function itself isn't there", one.name), is_note: false }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST: usize = 0;
    const C: usize = 1;
    const JAVA: usize = 2;
    const DOTNET: usize = 3;

    /// A look at one file, where these lines came back: (line, function, what it says).
    fn look(answered: &[(u32, &str, &str)]) -> Look {
        let listed = |(line, name, what): &(u32, &str, &str)| {
            let limit = |what: &&str| Limit { line: *line, on: On::Answer, what: what.to_string(), fits: Fits::Ranges(vec![]) };
            Listed { file: "a".into(), name: name.to_string(), first: line + 1, last: line + 1, uses: (*what == "uses").then_some((*line, Needs::NOTHING)), limits: Some(what).filter(|one| **one != "uses").map(limit).into_iter().collect(), ..Listed::default() }
        };
        Look { functions: answered.iter().map(listed).collect(), sources: vec![Arc::new(Source { file: "a".into(), ..Source::default() })], ..Look::default() }
    }

    fn found(language: usize, look: &Look, text: &str) -> Vec<(u32, String)> {
        check(look, &*crate::lang::all()[language], &|_| Some(text.into()), true).into_iter().filter(|one| !one.is_note).map(|one| (one.line, one.what)).collect()
    }

    fn lines(language: usize, answered: &[(u32, &str, &str)], text: &str) -> Vec<u32> {
        found(language, &look(answered), text).into_iter().map(|one| one.0).collect()
    }

    /// Each of these was a false alarm in one of the two reviews of 2 January 2027, and its neighbour is a line that somebody really has forgotten.
    #[test]
    fn what_stands_in_a_text_is_no_line() {
        assert_eq!(lines(DOTNET, &[], "let a = @\"b \"\"\\\" + \" // holds: uses clock\"\n"), [0; 0]);
        assert_eq!(lines(DOTNET, &[], "let a = @\"b \"\"\\\" // holds: uses clock\n"), [1]);
        assert_eq!(lines(RUST, &[], "fn f(s: &str) -> usize { match s { x@\"a\\\"\" => x.len(), _ => \" // holds: uses clock\".len() } }\n"), [0; 0]);
        assert_eq!(lines(RUST, &[], "fn f(s: &str) -> usize { match s { x@\"a\\\"\" => x.len(), _ => 0 } } // holds: uses clock\n"), [1]);
    }

    #[test]
    fn a_line_that_nobody_has_read_is_found() {
        let text = "// holds: uses nothing\n// holds: gives 1\nint f(void) { return 1; }\n";
        assert_eq!(lines(C, &[(1, "f", "uses"), (2, "f", "gives 1")], text), [0; 0]);
        assert_eq!(lines(C, &[(2, "f", "gives 1")], text), [1]);
        // A note about the file answers none of its lines, and an error about it answers them all
        let mut one = look(&[]);
        one.troubles = vec![Trouble { file: "a".into(), line: 0, what: "without NDEBUG".into(), is_note: true }];
        assert_eq!(found(C, &one, text).len(), 2);
        one.troubles[0].is_note = false;
        assert_eq!(found(C, &one, text).len(), 0);
        // What people only tell each other
        assert_eq!(lines(C, &[], "int f(void); // holds: the lock\n"), [0; 0]);
    }

    #[test]
    fn each_limit_in_a_line_counts() {
        let text = "int add(int a /* holds: 0..=9 */, int b /* holds: 0..=9 */) { return a + b; }\n";
        assert_eq!(lines(C, &[(1, "add", "a is 0..=9"), (1, "add", "b is 0..=9")], text), [0; 0]);
        assert_eq!(found(C, &look(&[(1, "add", "a is 0..=9")]), text), [(1, "only 1 of these 2 came back: `0..=9`, `0..=9`".to_string())]);
        // Only a name, but where a limit stands
        assert_eq!(lines(C, &[], "int f(enum mode m /* holds: A */) { return m; }\n"), [1]);
        assert_eq!(lines(C, &[(1, "f", "m is A")], "int f(enum mode m /* holds: A */) { return m; }\n"), [0; 0]);
    }

    /// Rust lists a function that only a debug build has for its needs alone. That's no fault, and the entry of Java's first use without the function is one.
    #[test]
    fn one_that_stands_alone_is_found() {
        let text = "#[cfg(debug_assertions)]\nfn f() {}\n";
        let mut one = look(&[(1, "f", "uses")]);
        one.functions[0].only_needs = true;
        assert_eq!(found(RUST, &one, text), [(2, "`f` is only on the list for its needs, and the function itself isn't there".to_string())]);
        Arc::make_mut(&mut one.sources[0]).left_out.push((1, 2, "without `debug_assertions`".into()));
        assert_eq!(found(RUST, &one, text), []);
        let whole = Listed { only_needs: false, ..one.functions[0].clone() };
        one.sources.clear();
        one.functions.push(whole);
        assert_eq!(found(RUST, &one, text), []);
    }
}
