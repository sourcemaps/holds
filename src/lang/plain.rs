//! What in a text of any language is code, and which folders hold no sources at all: for whoever looks at files that no language part has read.

use std::path::Path;

/// How a language writes what's no code.
pub struct Notation {
    /// What a comment over several lines begins and ends with, and whether there can be another one inside of it.
    pub comment: (&'static str, &'static str),
    pub is_nested: bool,
    /// What a text begins and ends with, the longer ones first, and what can be in there.
    pub texts: &'static [(&'static str, Inside)],
    /// A name can have a `'` in it or at its end.
    pub has_primes: bool,
    /// With a `\` at its end, the next line belongs to a comment as well.
    pub goes_on: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Inside {
    /// It ends with its line, whatever happens, and a `\` takes the next character along.
    OneLine,
    /// It can go over several lines, and a `\` takes the next character along.
    Lines,
    /// The same, but with an `r` and maybe some `#` in front of it, everything counts as it is.
    LinesOrRaw,
    /// Everything counts as it is, up to the end.
    Raw,
}

/// The same text with blanks in place of comments and texts, and every line stays where it was. Where a text has code in it, as in F#'s `$"{f 3}"`, that one stays.
/// Nobody here really understands the language, so if something in there has no end, it all counts as code: then there's a word too many, and never one too few.
pub fn code_of(text: &str, how: &Notation) -> String {
    blanked(text, how, None).unwrap_or_else(|| text.to_string())
}

/// From where to where each comment goes. None at all if nobody can tell.
#[cfg(test)]
pub fn comments_of(text: &str, how: &Notation) -> Vec<(usize, usize)> {
    let mut found = vec![];
    blanked(text, how, Some(&mut found));
    found
}

/// The text with each `\u002f` as the letter that it means, as Java reads it before anything else, and for each byte of it the line where it stands. A line that ends that way is no new line for anybody's numbers.
/// `None` if there's nothing like it: then the lines are those of the text.
#[cfg(test)]
pub fn without_escapes(text: &str) -> (String, Option<Vec<u32>>) {
    if !text.contains("\\u") {
        return (text.into(), None);
    }
    let (mut found, mut lines, mut line, mut at) = (String::with_capacity(text.len()), Vec::with_capacity(text.len()), 1, 0);
    while let Some(one) = text[at..].chars().next() {
        let rest = &text[at + one.len_utf8()..];
        let digits = rest.trim_start_matches('u');
        let number = if one == '\\' && digits.len() < rest.len() { digits.get(..4).and_then(|one| u32::from_str_radix(one, 16).ok()) } else { None };
        let (meant, long) = match number {
            Some(10) => ("\r".into(), 5 + rest.len() - digits.len()),
            // Half of a letter that needs two of them is none by itself, and no mark either
            Some(number) => (char::from_u32(number).unwrap_or('?').to_string(), 5 + rest.len() - digits.len()),
            None if one == '\\' && rest.starts_with('\\') => ("\\\\".into(), 2),
            None => (one.to_string(), one.len_utf8()),
        };
        lines.extend(std::iter::repeat_n(line, meant.len()));
        line += u32::from(one == '\n');
        found += &meant;
        at += long;
    }
    (found, Some(lines))
}

/// `comments`: whoever wants to know where they are. Only then, a text of F# such as `@"a ""\"` and a name of Rust such as `x@"a"` are read as the language reads them. `code_of` still takes them for something else, which waits
/// for the planned round of repairs.
fn blanked(text: &str, how: &Notation, mut comments: Option<&mut Vec<(usize, usize)>>) -> Option<String> {
    let all = text.as_bytes();
    let mut code = all.to_vec();
    let begins = |at: usize, what: &str| all[at..].starts_with(what.as_bytes());
    let is_word = |one: u8| one.is_ascii_alphanumeric() || one == b'_' || one >= 0x80;
    let mut at = 0;
    while at < all.len() {
        let end = if begins(at, "//") {
            end_of_line(all, at, how.goes_on)
        } else if begins(at, how.comment.0) && !(how.is_nested && begins(at, "(*)")) {
            end_of_comment(all, at, how)?
        } else if all[at] == b'\'' && !(how.has_primes && at > 0 && is_word(all[at - 1])) {
            // `'"'` is no text, and `'a` may be a name of its own
            let first = text[at + 1..].chars().next().map_or(1, char::len_utf8);
            match all.get(at + 1) {
                Some(b'\\') => all.iter().skip(at + 3).take(12).position(|one| *one == b'\'').map_or(at + 1, |far| at + 3 + far + 1),
                _ if all.get(at + 1 + first) == Some(&b'\'') => at + 2 + first,
                _ => at + 1,
            }
        } else if let Some((mark, inside)) = how.texts.iter().find(|one| begins(at, one.0)) {
            // In F#, and nowhere else: in Rust, `x@"a"` is a name for what has just been found
            let before = if how.comment.0 == "(*" || comments.is_none() { text[..at].trim_end_matches(['$', '@']) } else { &text[..at] };
            let (has_code, is_as_it_is) = (text[before.len()..at].contains('$'), text[before.len()..at].contains('@'));
            let end = if is_as_it_is && *mark == "\"" && comments.is_some() { end_of_verbatim(all, at)? } else { end_of_text(all, at, mark, if is_as_it_is { Inside::Raw } else { *inside })? };
            if has_code {
                at = end;
                continue;
            }
            end
        } else {
            at += 1;
            continue;
        };
        if let Some(comments) = comments.as_mut().filter(|_| begins(at, "//") || begins(at, how.comment.0)) {
            comments.push((at, end));
        }
        code[at..end].iter_mut().filter(|one| **one != b'\n').for_each(|one| *one = b' ');
        at = end;
    }
    String::from_utf8(code).ok()
}

fn end_of_line(all: &[u8], mut at: usize, goes_on: bool) -> usize {
    while let Some(far) = memchr::memchr(b'\n', &all[at..]) {
        at += far;
        if !goes_on || !all[..at].trim_ascii_end().ends_with(b"\\") {
            return at;
        }
        at += 1;
    }
    all.len()
}

fn end_of_comment(all: &[u8], from: usize, how: &Notation) -> Option<usize> {
    let (begin, end) = (how.comment.0.as_bytes(), how.comment.1.as_bytes());
    let (mut at, mut depth) = (from + begin.len(), 1);
    while at < all.len() {
        if all[at..].starts_with(end) {
            (at, depth) = (at + end.len(), depth - 1);
            if depth == 0 {
                return Some(at);
            }
        } else if how.is_nested && all[at..].starts_with(begin) {
            (at, depth) = (at + begin.len(), depth + 1);
        } else {
            at += 1;
        }
    }
    None
}

/// `@"C:\\a ""b"" c\"`: no `\` counts, and two marks are one that belongs to the text.
fn end_of_verbatim(all: &[u8], from: usize) -> Option<usize> {
    let mut at = from + 1;
    while at < all.len() {
        match (all[at], all.get(at + 1)) {
            (b'"', Some(b'"')) => at += 2,
            (b'"', _) => return Some(at + 1),
            _ => at += 1,
        }
    }
    None
}

fn end_of_text(all: &[u8], from: usize, mark: &str, inside: Inside) -> Option<usize> {
    // `r#"..."#`, and the same with `br` and `cr`
    let rings = all[..from].iter().rev().take_while(|one| **one == b'#').count();
    if inside == Inside::LinesOrRaw && all[..from - rings].ends_with(b"r") {
        let end: Vec<u8> = [b"\"".as_slice(), &vec![b'#'; rings]].concat();
        return memchr::memmem::find(&all[from + 1..], &end).map(|far| from + 1 + far + end.len());
    }
    let mut at = from + mark.len();
    while at < all.len() {
        match all[at] {
            b'\\' if inside != Inside::Raw => at += 2,
            b'\n' if inside == Inside::OneLine => return Some(at),
            _ if all[at..].starts_with(mark.as_bytes()) => return Some(at + mark.len()),
            _ => at += 1,
        }
    }
    None
}

/// Does a build make this folder? Whoever has no sources in there doesn't want to hear about what is. What it's called shows nothing: people keep the project of their
/// build script in `build`, and sources in `out` or `dist`. So there's something in it that only a tool leaves behind, or a tool beside it has this place for what it
/// makes, and would delete it with a `clean` of its own, or git ignores it. Nobody keeps their work there, unless there's a project of its own in it. Where nothing shows it, it gets read.
pub fn is_made(folder: &Path) -> bool {
    const ALWAYS: [&str; 6] = ["node_modules", "CMakeFiles", "__pycache__", "bazel-bin", "bazel-out", "bazel-testlogs"];
    /// What's in there, and what isn't: with that one beside it, somebody builds right where the sources are.
    const LEFT: [(&str, &str); 6] = [("CACHEDIR.TAG", ""), (".ninja_log", "build.ninja"), ("CMakeCache.txt", "CMakeLists.txt"), ("meson-private", "meson.build"), ("config.status", "configure"), ("project.assets.json", "")];
    const PLACES: [(&str, &[&str]); 3] = [
        ("target", &["Cargo.toml", "pom.xml", "build.sbt"]), ("build", &["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"]), ("_build", &["dune-project", "mix.exs", "rebar.config"]),
    ];
    /// git ignores much that people write, such as what's only for themselves. Under one of these names, it's what a build makes.
    const OFTEN: [&str; 12] = ["build", "builddir", "_build", "out", "output", "dist", "target", "bin", "obj", "artifacts", "Debug", "Release"];
    const PROJECTS: [&str; 9] = ["Cargo.toml", "pom.xml", "build.gradle", "build.gradle.kts", "CMakeLists.txt", "meson.build", "Makefile", "makefile", "GNUmakefile"];
    let Some(name) = folder.file_name().and_then(|one| one.to_str()) else { return false };
    let has = |one: &str| folder.join(one).exists();
    if ALWAYS.contains(&name) || name.starts_with("bazel-") && folder.is_symlink() || LEFT.iter().any(|(left, beside)| has(left) && (beside.is_empty() || !has(beside))) {
        return true;
    }
    let has_dotnet = |one: &Path| std::fs::read_dir(one).into_iter().flatten().flatten().any(|one| Path::new(&one.file_name()).extension().is_some_and(|one| ["fsproj", "csproj", "vbproj"].iter().any(|two| one == *two)));
    let Some(top) = folder.parent() else { return false };
    let is_place = PLACES.iter().any(|(place, tools)| name == *place && tools.iter().any(|one| top.join(one).exists())) || ["bin", "obj"].contains(&name) && has_dotnet(top);
    let is_place = is_place || OFTEN.contains(&name) && is_ignored(folder, name);
    is_place && !PROJECTS.iter().any(|one| has(one)) && !has_dotnet(folder)
}

/// Has git made its own folder here, or a file that leads to one? An empty `.git` that lies around is neither.
pub fn is_repository(folder: &Path) -> bool {
    let own = folder.join(".git");
    own.is_file() || own.join("HEAD").exists()
}

/// Does git ignore this folder? Only lines that name it count. The last one in a file decides, and the file that's nearest. A line that takes something back may mean this one or
/// something in it, unless it names something else.
fn is_ignored(folder: &Path, name: &str) -> bool {
    let mut said = None;
    for top in folder.ancestors().skip(1) {
        let text = Some(top.join(".gitignore")).filter(|_| said.is_none()).and_then(|one| crate::lang::walk::read_up_to(&one, 1 << 20).ok()).unwrap_or_default();
        let path = folder.strip_prefix(top).unwrap_or(folder).to_string_lossy().replace('\\', "/");
        for line in String::from_utf8_lossy(&text).lines().map(str::trim_end) {
            let (is_back, one) = line.strip_prefix('!').map_or((false, line), |one| (true, one));
            let one = one.strip_suffix("/").unwrap_or(one);
            let one = one.strip_prefix("**/").filter(|one| !one.contains('/')).unwrap_or(one);
            let is_it = if one.contains('/') { one.trim_start_matches('/') == path } else { one == name };
            if is_back && (one.contains(['*', '?', '[', '\\']) || one.split('/').any(|one| one == name)) {
                said = Some(false);
            } else if is_it && !is_back {
                said = Some(true);
            }
        }
        // Without one of these, there's no git that could ignore it
        if is_repository(top) {
            return said == Some(true);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words that are left. `yes` stands where there's code, and `no` where there's none.
    fn is_right(language: usize, text: &str) {
        let code = code_of(text, &crate::lang::all()[language].notation());
        let words: Vec<&str> = code.split(|one: char| !one.is_alphanumeric()).collect();
        let many = |word: &str| text.matches(word).count();
        assert!(words.iter().filter(|one| **one == "yes").count() == many("yes") && !words.contains(&"no") && code.lines().count() == text.lines().count(), "{text}\n-----\n{code}");
    }

    #[test]
    fn only_code_is_left() {
        let (rust, c, java, dotnet) = (0, 1, 2, 3);
        for language in [rust, c, java, dotnet] {
            is_right(language, "yes // no\nyes \"no // no\" yes \"no \\\" no\" yes\n'\"' yes '\"' yes '\\'' yes '\\\\' yes");
        }
        is_right(rust, "yes /* no /* no */ no\n no */ yes \"no\nno\" yes r\"no\\\" yes r#\"no \" no\"# yes br##\"no\"# no\"## yes b'\"' yes");
        is_right(rust, "fn yes<'a>(x: &'a str, y: &'static str) { yes('a', \"no\") } 'yes: loop { yes }");
        is_right(c, "yes /* no /* no */ yes // no \\\n no\nyes \"no\nyes 1'000 yes\n#error don't yes\nyes");
        is_right(java, "yes /** no\n * no */ yes \"\"\"\n no \" no \\\"\"\" no\n\"\"\" yes");
        is_right(dotnet, "yes (* no (* no *) no *) yes (*) yes \"no\nno\" yes \"\"\"no \" no\"\"\" yes @\"no\\\" yes @\"no \"\" no\" yes x' yes f' \"no\" yes $\"{yes 3}\" yes $@\"\\{yes}\" yes 'x' yes");
    }

    /// Then nobody knows what it is, and it counts.
    #[test]
    fn without_an_end_it_counts() {
        for (language, text) in [(0, "one /* two"), (0, "one \"two"), (1, "one /* two"), (2, "one \"\"\" two"), (3, "one (* two")] {
            assert_eq!(code_of(text, &crate::lang::all()[language].notation()), text);
        }
    }

    /// Files with these names, and which of the folders count as made. Each name that a build likes is there twice: where something shows it, and where nothing does.
    fn made_of(files: &[&str], folders: &[&str]) -> Vec<String> {
        let top = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
        folders.iter().for_each(|one| std::fs::create_dir_all(top.0.join(one)).unwrap());
        for one in files {
            std::fs::create_dir_all(top.0.join(one).parent().unwrap()).unwrap();
            std::fs::write(top.0.join(one), "").unwrap();
        }
        folders.iter().filter(|one| is_made(&top.0.join(one))).map(|one| one.to_string()).collect()
    }

    #[test]
    fn what_a_build_makes() {
        let places = ["app/obj", "app/bin", "app/src/bin", "app/src/obj", "app/com/build", "app/CMakeFiles", "app/bazel-out", "app/distant", "other/target", "other/tagged"];
        assert_eq!(made_of(&["app/App.fsproj", "other/tagged/CACHEDIR.TAG"], &places), ["app/obj", "app/bin", "app/CMakeFiles", "app/bazel-out", "other/tagged"]);
        // Each tool has its own place, and none of the others
        let all = ["target", "build", "_build", "bin", "obj", "out", "dist"];
        for (tool, its) in [("Cargo.toml", &["target"][..]), ("pom.xml", &["target"]), ("build.gradle", &["build"]), ("settings.gradle.kts", &["build"]), ("dune-project", &["_build"]), ("App.csproj", &["bin", "obj"])] {
            assert_eq!(made_of(&[tool], &all), its, "{tool}");
        }
        for tool in [".git/HEAD", "App.sln", "Directory.Build.props", "package.json", "Makefile", "CMakeLists.txt", "compile_commands.json"] {
            assert_eq!(made_of(&[tool], &all), [""; 0], "{tool}");
        }
        // What only a tool leaves behind shows it, whatever the folder is called, unless somebody builds where the sources are
        let left = ["build/CMakeCache.txt", "cmake-build-debug/CMakeCache.txt", "here/CMakeCache.txt", "here/CMakeLists.txt", "out/meson-private/x", "dist/config.status", "in/config.status", "in/configure", "obj/project.assets.json", "ninja/.ninja_log", "root/.ninja_log", "root/build.ninja"];
        assert_eq!(made_of(&left, &["build", "cmake-build-debug", "here", "out", "dist", "in", "obj", "ninja", "root"]), ["build", "cmake-build-debug", "out", "dist", "obj", "ninja"]);
        // git ignores it. Of other names, that shows nothing, and a line can take it back
        let all = ["build", "a/build", "out", "mine", "a/out"];
        for (lines, wanted) in [
            ("build\n", &["build", "a/build"][..]), ("build/\nmine/\n", &["build", "a/build"]), ("/build/\n", &["build"]), ("a/build\n", &["a/build"]), ("**/out/\n", &["out", "a/out"]), ("#build\nbuilds\n*build*\n", &[]), ("build\n!/build\n", &[]), ("build/*\n!build/tool.c\n", &[]),
            ("!build\nbuild\n", &["build", "a/build"]), ("", &[]),
        ] {
            let top = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
            [".git"].iter().chain(&all).for_each(|one| std::fs::create_dir_all(top.0.join(one)).unwrap());
            std::fs::write(top.0.join(".git/HEAD"), "").unwrap();
            std::fs::write(top.0.join(".gitignore"), lines).unwrap();
            let found = |top: &Path| all.iter().filter(|one| is_made(&top.join(one))).copied().collect::<Vec<_>>();
            assert_eq!(found(&top.0), wanted, "{lines:?}");
            std::fs::remove_file(top.0.join(".git/HEAD")).unwrap();
            assert_eq!(found(&top.0), [""; 0], "{lines:?}");
            std::fs::write(top.0.join(".git/HEAD"), "").unwrap();
            std::fs::write(top.0.join("a/.gitignore"), "!build\n").unwrap();
            assert!(!found(&top.0).contains(&"a/build"), "{lines:?}");
            std::fs::write(top.0.join("build/Makefile"), "").unwrap();
            assert!(!found(&top.0).contains(&"build"), "{lines:?}");
        }
        // Somebody has written a project in there
        let own = ["App.fsproj", "bin/Tool.fsproj", "obj/x.fs", "build.gradle", "build/Build.fsproj", "Cargo.toml", "target/Cargo.toml", "a/pom.xml", "a/target/Makefile"];
        assert_eq!(made_of(&own, &["bin", "obj", "build", "target", "a/target"]), ["obj"]);
    }

}
