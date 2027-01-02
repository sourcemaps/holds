//! `static int most = 9`, and nobody writes to it: then it's always 9. LLVM itself counts on that (`globalopt`), and this is the narrowest form of it. The
//! variable is `static`, has one plain value, and all that this file ever does with its name, anywhere in what the compiler makes of it, is to load the
//! whole of it. One other kind of use is enough, and nobody knows its value: a store, its address in a call, a comparison, a table, another name, a section
//! of its own (the linker says where that begins), or `used`. The same if a text for the assembler could name it.
//!
//! It counts for one file in one build: with `NDEBUG`, an `assert(most = 3)` is gone. It's asked of the text, before anything is changed or left out there.

use rustc_hash::FxHashMap;

/// The names of these variables, and there are no more than those that surely are some.
pub fn all(ir: &str) -> Vec<&str> {
    let mut found: FxHashMap<&str, &str> = ir.lines().filter_map(plain).collect();
    if found.is_empty() || ir.lines().any(|one| one.starts_with("module asm ")) {
        return vec![];
    }
    for line in ir.lines() {
        // `call void asm sideeffect "movl $$42, most(%rip)", ..`
        for text in line.split(" asm ").skip(1) {
            let text = text.split('"').nth(1).unwrap_or("").replace("\\0A", "\n").replace("\\09", "\t");
            if text.contains(['\\', '@']) || [".macro", ".irp", ".include", ".altmacro"].iter().any(|one| text.contains(one)) {
                return vec![];
            }
            found.retain(|one, _| !text.contains(one.trim_matches('"')));
        }
        for (at, _) in line.match_indices('@') {
            let name = name_of(&line[at + 1..]);
            let Some(ty) = found.get(name) else { continue };
            // `  %0 = load i32, ptr @most, align 4`
            let is_load = || line[..at].split_once(" = load ").is_some_and(|one| one.0.starts_with("  %") && one.1.strip_prefix(ty) == Some(", ptr ")) && line[at..].starts_with(&format!("@{name}, align "));
            if !(at == 0 && plain(line).is_some()) && !is_load() {
                found.remove(name);
            }
        }
    }
    let mut found: Vec<&str> = found.into_keys().map(|one| one.trim_matches('"')).collect();
    found.sort_unstable();
    found
}

/// The name that a text begins with. One with other letters than those of ASCII stands in quotes, and those belong to it here.
fn name_of(text: &str) -> &str {
    let is_word = |one: char| one.is_ascii_alphanumeric() || matches!(one, '_' | '.' | '$' | '-');
    let end = text.strip_prefix('"').map_or_else(|| text.find(|one| !is_word(one)), |more| more.find('"').map(|at| at + 2));
    &text[..end.unwrap_or(text.len())]
}

/// `@most = internal global i32 9, align 4, !dbg !0`: its name and its type. Whatever else stands there means something.
fn plain(line: &str) -> Option<(&str, &str)> {
    let (name, rest) = line.strip_prefix('@')?.split_once(" = internal global ")?;
    let (value, align) = rest.split(", !dbg !").next()?.split_once(", align ")?;
    let (ty, value) = value.split_once(' ')?;
    let is_one = ty.strip_prefix('i').is_some_and(|one| one.parse::<u8>().is_ok()) || matches!(ty, "ptr" | "float" | "double");
    (is_one && align.parse::<u32>().is_ok() && name_of(name) == name && !value.contains([' ', '(', '"'])).then_some((name, ty))
}

#[test]
fn one_other_use_is_enough() {
    let has = |more: &str| all(&format!("@most = internal global i32 9, align 4, !dbg !0\n@other = global i32 0, align 4\n  %0 = load i32, ptr @most, align 4, !dbg !5\n{more}\n")) == ["most"];
    assert!(has("") && has("  store i32 1, ptr @other, align 4") && has("  call void asm sideeffect \"pause\\0A\\09nop\", \"~{memory}\"()") && has("  %1 = load i32, ptr @mostly, align 4"));
    for one in [
        "  store i32 1, ptr @most, align 4", "  store ptr @most, ptr %a, align 8", "  %1 = load i8, ptr @most, align 4", "  %1 = load volatile i32, ptr @most, align 4", "  %1 = load atomic i32, ptr @most seq_cst, align 4",
        "  call void @set(ptr @most)", "  ret ptr @most", "  %1 = icmp eq ptr %a, @most", "@table = global [1 x ptr] [ptr @most], align 8", "@also = alias i32, ptr @most", "@llvm.used = appending global [1 x ptr] [ptr @most], section \"llvm.metadata\"",
        "  store i32 1, ptr getelementptr inbounds (i8, ptr @other, i64 sub (i64 ptrtoint (ptr @most to i64), i64 0)), align 4", "module asm \".globl other\"", "  call void asm sideeffect \"movl $$42, most(%rip)\", \"~{memory}\"()", "  call void asm sideeffect \"lea $$most-4, %rax\", \"~{memory}\"()",
        "  call void asm \".macro set a\\0Amovl $$1, mo\\\\a\", \"\"()", "  call void asm \"movl $$1, $0\", \"=*m\"(ptr elementtype(i32) @most)", "  %1 = atomicrmw add ptr @most, i32 1 seq_cst, align 4",
    ] {
        assert!(!has(one), "{one}");
    }
    for one in ["thread_local global i32 9, align 4", "global i32 9, section \"mine\", align 4", "global i32 9, align 4 #0", "global [1 x i32] [i32 9], align 4", "constant i32 9, align 4"] {
        assert_eq!(all(&format!("@most = internal {one}\n  %0 = load i32, ptr @most, align 4\n")), Vec::<&str>::new(), "{one}");
    }
    let odd = "@\"größe\" = internal global i32 9, align 4\n  %0 = load i32, ptr @\"größe\", align 4\n";
    assert_eq!(all(odd), ["größe"]);
    for more in ["  store i32 1, ptr @\"größe\", align 4", "  call void asm \"movl $$1, größe(%rip)\", \"\"()", "  call void asm \"movl $$1, gr\\C3\\B6\\C3\\9Fe(%rip)\", \"\"()"] {
        assert!(all(&format!("{odd}{more}\n")).is_empty(), "{more}");
    }
    assert_eq!(all("@most = global i32 9, align 4\n@run = internal global ptr @quiet, align 8\n"), ["run"]);
}
