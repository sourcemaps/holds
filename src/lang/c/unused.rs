//! What clang writes down for headers from outside of the project although nobody uses it. It's asked for all `inline` functions, because one of the project's
//! lines can stand at one that nobody calls. But `<immintrin.h>` alone has five thousand of them, and thirty files that include it took 3 GB.

use memchr::{memchr_iter, memmem};
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use std::ops::Range;

/// The same text without the `static` functions of files that aren't `ours`, if nothing that stays has their name in it. Nobody else could call those.
/// `is_ours` gets no name if clang doesn't say where one stands. All functions in its own headers are `nodebug`, and begin with `_`.
pub fn without<'a>(ir: &'a str, is_ours: &dyn Fn(Option<&str>) -> bool) -> Cow<'a, str> {
    const BEGIN: &str = "\ndefine internal ";
    let line_at = |at: usize| ir[at..].lines().next().unwrap_or_default();
    // `!7 = !DIFile(filename: "a.h", ..)`, by its number
    let entries = |what: &str| -> FxHashMap<&str, &str> {
        let entry = |at: usize| Some((ir[ir[..at].rfind('\n')? + 1..at].split_once(" = ")?.0, line_at(at)));
        memmem::find_iter(ir.as_bytes(), what).filter_map(entry).collect()
    };
    let (functions, files) = (entries("!DISubprogram("), entries("!DIFile("));
    let is_from_elsewhere = |about: &str| {
        let file = files.get(field(functions.get(about)?, "file: ", [',', ')'])?)?;
        let (name, folder) = (field(file, "filename: \"", ['"', '"'])?, field(file, "directory: \"", ['"', '"']).unwrap_or_default());
        Some(!is_ours(Some(&if name.starts_with('/') || folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") })))
    };
    let mut known: FxHashMap<Option<&str>, bool> = FxHashMap::default();
    let mut left: FxHashMap<&str, Range<usize>> = FxHashMap::default();
    for begin in memmem::find_iter(ir.as_bytes(), BEGIN).map(|one| one + 1) {
        let (head, end) = (line_at(begin), ir[begin..].find("\n}\n").map_or(ir.len(), |one| begin + one + 3));
        let about = head.rsplit_once(" !dbg ").map(|one| one.1.trim_end_matches(" {"));
        let Some(name) = names(head).next().filter(|one| about.is_some() || one.starts_with('_')) else { continue };
        if *known.entry(about).or_insert_with(|| about.map_or_else(|| !is_ours(None), |one| is_from_elsewhere(one) == Some(true))) {
            left.insert(name, begin..end);
        }
    }
    if left.is_empty() {
        return ir.into();
    }
    let mut todo = between(ir, &left);
    while let Some(text) = todo.pop() {
        // The assembler knows them without the `@`
        let for_assembler = memmem::find_iter(text.as_bytes(), "asm ").flat_map(|at| text[at..].lines().next().unwrap_or_default().split(|one: char| !is_letter(one)));
        todo.extend(names(text).chain(for_assembler).filter_map(|one| left.remove(one)).map(|one| &ir[one]).collect::<Vec<_>>());
    }
    if left.is_empty() { ir.into() } else { between(ir, &left).concat().into() }
}

/// What's left of a text without these parts of it.
fn between<'a>(text: &'a str, parts: &FxHashMap<&str, Range<usize>>) -> Vec<&'a str> {
    let mut parts: Vec<&Range<usize>> = parts.values().collect();
    parts.sort_unstable_by_key(|one| one.start);
    let begins = std::iter::once(0).chain(parts.iter().map(|one| one.end));
    begins.zip(parts.iter().map(|one| one.start).chain([text.len()])).map(|(from, to)| &text[from..to]).collect()
}

fn field<'a>(entry: &'a str, name: &str, ends: [char; 2]) -> Option<&'a str> {
    entry.split_once(name)?.1.split(ends).next()
}

fn is_letter(one: char) -> bool {
    one.is_ascii_alphanumeric() || "-$._".contains(one)
}

/// Each `@name` in there, as it's written: `"größe"` keeps its quotes.
fn names(text: &str) -> impl Iterator<Item = &str> {
    memchr_iter(b'@', text.as_bytes()).filter_map(|at| {
        let rest = &text[at + 1..];
        let end = if let Some(quoted) = rest.strip_prefix('"') { quoted.find('"')? + 2 } else { rest.find(|one| !is_letter(one)).unwrap_or(rest.len()) };
        Some(&rest[..end])
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_somebody_uses_stays() {
        let function = |name: &str, body: &str, about: usize| {
            let about = if about == 0 { String::new() } else { format!(" !dbg !{about}") };
            format!("define internal i32 @{name}(i32 %a) #0{about} {{\nentry:\n{body}  ret i32 %a\n}}\n\n")
        };
        let call = |name: &str| format!("  %b = call i32 @{name}(i32 1), !dbg !20\n");
        let ir = ["@kept = global ptr @by_global, align 8\nmodule asm \"call by_text\"\n\n", &function("ours", &call("one"), 10), &function("one", &call("\"zw\\C3\\B6lf\""), 11), &function("\"zw\\C3\\B6lf\"", "", 11), &function("nobody", &call("only_by_nobody"), 11),
            &function("only_by_nobody", "", 11), &function("by_global", "", 11), &function("by_text", "", 11), &function("by_asm", "", 11), &function("nowhere", "", 12), &function("_hidden", "", 0), &function("hidden", "", 0), "define i32 @public(i32 %a) !dbg !11 {\n  call void asm sideeffect \"call ${1:c} by_asm\", \"\"()\n  ret i32 1\n}\n\n",
            "!10 = distinct !DISubprogram(name: \"ours\", scope: !13, file: !13, line: 1)\n!11 = distinct !DISubprogram(name: \"one\", scope: !14, file: !14, line: 1)\n!13 = !DIFile(filename: \"src/a.c\", directory: \"/p\")\n!14 = !DIFile(filename: \"/usr/include/a.h\", directory: \"\")\n"].concat();
        let made = super::without(&ir, &|one| one == Some("/p/src/a.c"));
        let found: Vec<&str> = made.lines().filter_map(|one| one.strip_prefix("define ")?.split_once('@')?.1.split_once('(')).map(|one| one.0).collect();
        assert_eq!(found, ["ours", "one", "\"zw\\C3\\B6lf\"", "by_global", "by_text", "by_asm", "nowhere", "hidden", "public"]);
        // Nothing else has changed
        let gone = [function("nobody", &call("only_by_nobody"), 11) + &function("only_by_nobody", "", 11), function("_hidden", "", 0)];
        let lines = |text: &str| text.lines().filter(|one| !one.is_empty()).map(String::from).collect::<Vec<_>>();
        assert_eq!(lines(&made), lines(&ir.replace(&gone[0], "").replace(&gone[1], "")));
        assert!(matches!(super::without(&made, &|_| true), std::borrow::Cow::Borrowed(_)));
    }
}
