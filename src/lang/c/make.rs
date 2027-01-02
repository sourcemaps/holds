//! What a `Makefile`, `CMakeLists.txt` or `meson.build` says about how to compile, for projects without a `compile_commands.json`. Nobody runs them here:
//! that could do anything. Only their texts are read, and what can't be understood that way gets named.

use super::build::{clean, split};
use super::options::{self, Word};
use crate::lang::walk;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

#[derive(Default, Debug, PartialEq)]
pub struct Found {
    pub file: PathBuf,
    /// Words for the compiler that always count, also those that nobody here knows.
    pub always: Vec<Word>,
    /// And those that only count sometimes: in an `ifdef`, for one target, or nobody knows when.
    pub sometimes: Vec<Word>,
    /// What isn't understood.
    pub unclear: Vec<String>,
    /// And what one file surely gets as well, such as by `src/fast.o: CFLAGS += -funsigned-char`. Nobody ever compiles it without that, so nobody looks at it without that here either.
    pub own: Vec<(PathBuf, Vec<Word>)>,
    /// See `Options::is_foreign`.
    pub is_foreign: bool,
}

const FOLDERS: [&str; 4] = ["-I", "-isystem", "-iquote", "-idirafter"];
const MAKE: [&str; 5] = ["GNUmakefile", "makefile", "Makefile", "src/Makefile", "src/makefile"];

pub fn has_one(root: &Path) -> bool {
    all_beside(root).any(|one| one.is_file())
}

fn all_beside(root: &Path) -> impl Iterator<Item = PathBuf> {
    MAKE[..3].iter().chain(&["CMakeLists.txt", "meson.build"]).map(move |one| root.join(one))
}

/// `add_subdirectory(util)`, `$(MAKE) -C util`: does a build file here say anything about the folder with this name? Where it gets its folders from somewhere, it may.
pub fn leads_to(root: &Path, name: &str) -> bool {
    let from_elsewhere = |line: &str| ["include ", "-include ", "sinclude ", "include("].iter().any(|one| line.trim_start().starts_with(one)) || ["*", "$(shell", "foreach"].iter().any(|one| line.contains(one));
    all_beside(root).filter_map(|one| walk::read(&one).ok()).any(|one| String::from_utf8_lossy(&one).lines().any(|line| line.contains(name) || from_elsewhere(line)))
}

/// `files`: what gets compiled there.
pub fn read(root: &Path, files: &[PathBuf]) -> Option<Found> {
    let of = |name: &str| walk::read(&root.join(name)).ok().map(|one| (PathBuf::from(name), String::from_utf8_lossy(&one).replace("\r\n", "\n")));
    let mut found = if let Some((file, text)) = MAKE.iter().find_map(|one| of(one)) {
        let folder = file.parent().map(|one| root.join(one)).unwrap_or_default();
        Found { file, ..makefile(&text, &folder, files) }
    } else if let Some((file, text)) = of("CMakeLists.txt") {
        Found { file, ..cmake(&text, root, files) }
    } else {
        let (file, text) = of("meson.build")?;
        Found { file, ..meson(&text, root, files) }
    };
    // Folders do no harm, and neither does a word twice
    let (folders, words) = std::mem::take(&mut found.sometimes).into_iter().partition(|one: &Word| one.is_known() && FOLDERS.iter().any(|begin| one.said.starts_with(begin)));
    found.always.extend::<Vec<Word>>(folders);
    found.sometimes = words;
    for (_, own) in &mut found.own {
        own.retain(|one| !found.always.contains(one));
    }
    for all in [&mut found.always, &mut found.sometimes].into_iter().chain(found.own.iter_mut().map(|one| &mut one.1)) {
        let mut seen = std::collections::HashSet::new();
        all.retain(|one| seen.insert(one.said.clone()));
    }
    found.sometimes.retain(|one| !found.always.contains(one));
    Some(found)
}

/// `-DN=1` and `-DN=2` never count at once, so they go into different builds. And those that are left over.
pub fn ways(words: Vec<Word>) -> (Vec<Vec<Word>>, Vec<Word>) {
    const MANY: usize = 6;
    let mut by_name: Vec<(String, Vec<Word>)> = vec![];
    for one in words {
        let said = &one.said;
        let name = match said.strip_prefix("-D").or(said.strip_prefix("-U")) {
            None if let Some(name) = one.only_says().and_then(|mut all| all.next()) => name.into(),
            Some(word) => word.split('=').next().unwrap_or("").to_string(),
            None if said.starts_with("-std=") || said == "-ansi" => "-std".into(),
            None if said.ends_with("signed-char") => "-char".into(),
            None => said.clone(),
        };
        match by_name.iter_mut().find(|one| one.0 == name) {
            Some(known) => known.1.push(one),
            None => by_name.push((name, vec![one])),
        }
    }
    let many = by_name.iter().map(|one| one.1.len()).max().unwrap_or(0).min(MANY);
    let ways = (0..many).map(|at| by_name.iter().filter_map(|one| one.1.get(at).or(one.1.last())).cloned().collect()).collect();
    (ways, by_name.into_iter().flat_map(|one| one.1.into_iter().skip(MANY)).collect())
}

/// What counts of these words goes `into` there. `options.rs` decides that, as it does for a `compile_commands.json`. `is_for_compiler`: it gets all of them, so what nobody here knows
/// goes there as well, and then the answers are open. Otherwise some may be for another program.
fn sort(words: &[String], folder: &Path, is_for_compiler: bool, into: &mut Vec<Word>, unclear: &mut Vec<String>) {
    for one in options::read(words, folder) {
        let needs_a_run = one.said.contains(['$', '`']);
        if one.is_known() {
            if needs_a_run || one.said.contains('@') { unclear.push(one.said) } else { into.push(one) }
        } else if FOLDERS.contains(&&*one.said) {
            // `-I$(EXTRA)`, and that's empty: then the next word counts as the folder, and at the end there is none
        } else if needs_a_run || !one.said.starts_with(['-', '@']) {
            // `$(OPT)`, and nobody says what that is: then it's nothing
        } else if is_for_compiler {
            into.push(one);
        } else if one.said.strip_prefix("-f").is_some_and(|name| name.len() > 4) || one.said.starts_with('@') && one.said.contains(['.', '/']) {
            // `@echo` in front of a recipe only says that make doesn't show it
            unclear.push(one.said);
        }
    }
}

/// `$(NAME)`, `${NAME}`: what's known gets put in.
fn expand(text: &str, known: &dyn Fn(&str) -> Option<String>, deep: usize) -> String {
    let (mut found, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('$') {
        found += &rest[..at];
        rest = &rest[at..];
        let shut = match rest.as_bytes().get(1) {
            Some(b'(') => ')',
            Some(b'{') => '}',
            _ => {
                found.push('$');
                rest = &rest[1..];
                continue;
            }
        };
        let mut open = 0;
        let end = rest.char_indices().skip(1).find(|(_, one)| {
            open += (*one == '(' || *one == '{') as i32 - (*one == ')' || *one == '}') as i32;
            open == 0
        });
        let Some((end, _)) = end.filter(|one| rest[one.0..].starts_with(shut)) else { break };
        let inside = &rest[2..end];
        match known(inside).or_else(|| (shut == ')' && deep > 0).then(|| made(inside, known, deep - 1))?).filter(|_| deep > 0) {
            Some(value) => found += &expand(&value, known, deep - 1),
            // In one piece, so that it doesn't look like several words
            None => found += &rest[..=end].replace(char::is_whitespace, "_"),
        }
        rest = &rest[end + 1..];
    }
    found + rest
}

/// `patsubst %.c,%.o,$(SRC)`, `SRC:.c=.o`: what make itself makes out of names.
fn made(inside: &str, known: &dyn Fn(&str) -> Option<String>, deep: usize) -> Option<String> {
    let each = |text: &str, how: &dyn Fn(&str) -> Option<String>| Some(text.split_whitespace().filter_map(how).collect::<Vec<_>>().join(" "));
    let Some((name, rest)) = inside.split_once([' ', '\t']) else {
        let (name, (from, to)) = inside.split_once(':').and_then(|one| Some((one.0, one.1.split_once('=')?)))?;
        let whole = |one: &str| if from.contains('%') { one.to_string() } else { format!("%{one}") };
        let text = expand(&known(name)?, known, deep);
        return each(&text, &|one| Some(stem(&whole(from), one).map_or(one.into(), |stem| whole(to).replacen('%', stem, 1)))).filter(|one| !one.contains('$'));
    };
    if !matches!(name, "patsubst" | "subst" | "addprefix" | "addsuffix" | "notdir" | "basename" | "sort" | "strip" | "filter" | "filter-out" | "wildcard") {
        return None;
    }
    let all: Vec<String> = pieces(rest, ',').iter().map(|one| expand(one.trim(), known, deep)).collect();
    let [first, second, third] = [0, 1, 2].map(|at| all.get(at).map_or("", |one| one));
    if all.iter().any(|one| one.contains('$')) {
        return None;
    }
    match name {
        "patsubst" => each(third, &|one| Some(stem(first, one).map_or(one.into(), |stem| second.replacen('%', stem, 1)))),
        "subst" if !first.is_empty() => Some(third.replace(first, second)),
        "addprefix" => each(second, &|one| Some(format!("{first}{one}"))),
        "addsuffix" => each(second, &|one| Some(format!("{one}{first}"))),
        "notdir" => each(first, &|one| one.rsplit('/').next().map(String::from)),
        "basename" => each(first, &|one| Some(one.rsplit_once('.').filter(|one| !one.1.contains('/')).map_or(one, |one| one.0).into())),
        "sort" | "strip" => each(first, &|one| Some(one.into())),
        "filter" | "filter-out" => each(second, &|one| (first.split_whitespace().any(|all| stem(all, one).is_some()) == (name == "filter")).then(|| one.into())),
        "wildcard" => known(&format!("wildcard {first}")),
        _ => None,
    }
}

/// What `%` stands for, if this is one of them.
fn stem<'a>(pattern: &str, name: &'a str) -> Option<&'a str> {
    match pattern.split_once('%') {
        Some((begin, end)) => name.strip_prefix(begin)?.strip_suffix(end),
        None => (pattern == name).then_some(""),
    }
}

/// `src/*.c`, and the star stands for no `/`.
pub fn fits(pattern: &str, name: &str) -> bool {
    let Some((begin, rest)) = pattern.split_once('*') else { return pattern == name };
    let Some(name) = name.strip_prefix(begin) else { return false };
    let many = name.find('/').unwrap_or(name.len());
    pattern.matches('*').count() < 9 && (0..=many).filter(|at| name.is_char_boundary(*at)).any(|at| fits(rest, &name[at..]))
}

/// `a, $(b c,d), e` has three. What stands in brackets or between `'` belongs together.
fn pieces(text: &str, apart: char) -> Vec<&str> {
    let (mut found, mut begin, mut open, mut is_text) = (vec![], 0, 0, false);
    for (at, one) in text.char_indices() {
        match one {
            '\'' => is_text = !is_text,
            _ if is_text => {}
            '(' | '{' | '[' => open += 1,
            ')' | '}' | ']' => open -= 1,
            _ if one == apart && open == 0 => {
                found.push(&text[begin..at]);
                begin = at + one.len_utf8();
            }
            _ => {}
        }
    }
    found.push(&text[begin..]);
    found
}

/// Where this sign stands outside of brackets.
fn outside(text: &str, sign: char) -> Option<usize> {
    let first = pieces(text, sign)[0].len();
    (first < text.len()).then_some(first)
}

/// The single commands of a recipe: `mkdir -p b && cc -c a.c`.
fn commands(line: &str) -> Vec<&str> {
    let (mut found, mut begin, mut quote, mut open, mut before) = (vec![], 0, None, 0, ' ');
    for (at, one) in line.char_indices() {
        match one {
            // `\"`, and `\\` is none
            _ if before == '\\' => {
                before = ' ';
                continue;
            }
            _ if quote.is_some() => quote = quote.filter(|open| *open != one),
            '\'' | '"' | '`' => quote = Some(one),
            '(' | '{' if open > 0 || before == '$' => open += 1,
            ')' | '}' if open > 0 => open -= 1,
            ';' | '&' | '|' | '(' | ')' if open == 0 => {
                found.push(&line[begin..at]);
                begin = at + 1;
            }
            _ => {}
        }
        before = one;
    }
    found.push(&line[begin..]);
    found
}

/// What the C compiler gets in this command, if it's called there: `@$(Q)gcc -c a.c`, `$(HOSTCC) -c a.c`.
fn for_compiler(words: &[String]) -> Option<&[String]> {
    let is_one = |word: &str| {
        let word = word.trim_start_matches(['@', '-', '+']);
        let (before, name) = word.rsplit_once(')').unwrap_or(("", word));
        options::is_compiler(name) || name.is_empty() && before.ends_with("CC")
    };
    // `@echo cc $<`
    let only_says = |word: &String| matches!(word.trim_start_matches(['@', '-', '+']), "echo" | "printf" | "command" | "which");
    let at = words.iter().position(|one| is_one(one)).filter(|at| !words[..*at].iter().any(only_says))?;
    Some(&words[at + 1..])
}

/// `a.o b.o: a.h`, and what make does for it.
struct Rule {
    targets: String,
    needs: String,
    recipe: Vec<String>,
    /// It doesn't stand in an `ifdef`.
    is_sure: bool,
}

/// `a.o: CFLAGS += -DX`
struct Special {
    target: String,
    name: String,
    is_more: bool,
    value: String,
}

/// More than that, and nobody looks for single files any more.
const MANY_RULES: usize = 500;

fn makefile(text: &str, folder: &Path, files: &[PathBuf]) -> Found {
    // What each variable holds in any case, and what it may hold
    let mut known: FxHashMap<String, [String; 2]> = FxHashMap::default();
    let (mut recipes, mut found, mut deep) = (vec![], Found::default(), 0);
    let (mut rules, mut special): (Vec<Rule>, Vec<Special>) = (vec![], vec![]);
    // `$(eval ...)` makes rules, and `define` holds some
    let mut is_clear = true;
    let text = text.replace("\\\n", " ");
    for line in text.lines() {
        if line.starts_with('\t') {
            recipes.push(line.to_string());
            if let Some(rule) = rules.last_mut() {
                rule.recipe.push(line.trim().into());
                rule.is_sure &= deep == 0;
            }
            continue;
        }
        let line = line.find('#').filter(|at| !line[..*at].ends_with('\\')).map_or(line, |at| &line[..at]).trim();
        let first = line.split(|one: char| one.is_whitespace() || one == '(').next().unwrap_or("");
        match first {
            "ifeq" | "ifneq" | "ifdef" | "ifndef" => deep += 1,
            "endif" => deep = (deep - 1).max(0),
            "define" => is_clear = false,
            "$" if ["$(eval", "$(foreach", "$(call", "$(if"].iter().any(|one| line.starts_with(one)) => is_clear = false,
            _ => {}
        }
        let equals = outside(line, '=');
        if let Some(at) = outside(line, ':').filter(|at| equals.is_none_or(|equals| *at < equals) && !line[*at..].trim_start_matches(':').starts_with('=')) {
            let (targets, needs) = (line[..at].trim(), line[at..].trim_start_matches(':').trim());
            if equals.is_none() {
                let (needs, recipe) = needs.split_once(';').map_or((needs, None), |one| (one.0, Some(one.1)));
                recipes.extend(recipe.map(String::from));
                rules.push(Rule { targets: targets.into(), needs: needs.replace('|', " "), recipe: recipe.map(|one| one.trim().into()).into_iter().collect(), is_sure: deep == 0 });
                continue;
            }
        }
        let Some(at) = equals.or(line.find('=')) else { continue };
        let name = line[..at].trim_end_matches([':', '+', '?', '!']);
        let (is_more, value) = (line[..at].ends_with('+'), line[at + 1..].trim());
        // `X != cmd` is `X := $(shell cmd)`
        let value = &*if line[..at].ends_with('!') { format!("$(shell {value})") } else { value.into() };
        // `debug: CFLAGS += -DDEBUG`
        let (target, name) = name.rsplit_once(':').map_or((None, name), |one| (Some(one.0.trim_end_matches(':').trim()), one.1));
        let Some(name) = name.split_whitespace().last() else { continue };
        if let Some(target) = target.filter(|_| deep == 0) {
            special.push(Special { target: target.into(), name: name.into(), is_more, value: value.into() });
            continue;
        }
        let [always, sometimes] = known.entry(name.into()).or_default();
        if deep > 0 || target.is_some() {
            *sometimes += &format!(" {value}");
        } else if is_more {
            *always += &format!(" {value}");
        } else {
            *always = value.into();
        }
    }
    // What's surely for one file alone, and what's left of the rest
    let alone = if is_clear && rules.len() < MANY_RULES && special.len() < MANY_RULES { alone(&known, &rules, &special, folder, files) } else { Alone::default() };
    let settled = alone.settled(&text, &known, &special);
    found.own = alone.own;
    found.unclear = alone.unclear;
    for (_, one) in special.iter().enumerate().filter(|one| !alone.special.contains(&one.0)) {
        let [_, sometimes] = known.entry(one.name.clone()).or_default();
        *sometimes += &format!(" {}", one.value);
    }
    let of = |name: &str, which: usize| of_make(name, &known, which, folder, files);
    let (always, any) = (|name: &str| of(name, 0), |name: &str| of(name, 0).map(|one| one + " " + &of(name, 1).unwrap_or_default()));
    // Each of these three is for the compiler, and `CC = gcc -std=c99` has more in it than its name
    let of_compiler = |words: &[String]| for_compiler(words).unwrap_or(&[]).to_vec();
    for name in ["CC", "CPPFLAGS", "CFLAGS"] {
        let Some([certain, possible]) = known.get(name) else { continue };
        let mut maybe = vec![];
        for (text, known, into) in [(certain, &always as &dyn Fn(&str) -> Option<String>, &mut found.always), (possible, &any, &mut maybe)] {
            let words = split(&expand(text, known, 9));
            found.is_foreign |= name == "CC" && options::is_foreign(&words);
            sort(&if name == "CC" { of_compiler(&words) } else { words }, folder, true, into, &mut found.unclear);
        }
        // The others are in there anyway, with those of all variables
        found.sometimes.extend(maybe.into_iter().filter(|one| !one.is_known()));
    }
    let compiles = |one: &&str| [" -c", " -o", ".c", "$<", "$^"].iter().any(|word| one.contains(word));
    for one in recipes.iter().flat_map(|one| commands(one)).filter(compiles).filter(|one| !alone.commands.contains_key(one.trim())) {
        let words = split(&expand(one, &any, 9));
        let of_compiler = for_compiler(&words);
        found.is_foreign |= of_compiler.is_some() && options::is_foreign(&words);
        sort(of_compiler.unwrap_or(&words), folder, of_compiler.is_some(), &mut found.sometimes, &mut found.unclear);
    }
    for one in known.iter().filter(|one| !settled.contains(one.0)).flat_map(|one| one.1) {
        sort(&split(&expand(one, &any, 9)), folder, false, &mut found.sometimes, &mut found.unclear);
    }
    found.sometimes.sort_by(|a, b| a.said.cmp(&b.said));
    found.unclear.sort();
    found.unclear.dedup();
    found
}

/// What a variable holds: in any case (0), or what it may hold besides (1).
fn of_make(name: &str, known: &FxHashMap<String, [String; 2]>, which: usize, folder: &Path, files: &[PathBuf]) -> Option<String> {
    match name {
        "CURDIR" | "PWD" | "srcdir" | "top_srcdir" => Some(".".to_string()),
        "AR" | "MAKE" => Some(String::new()),
        "CC" if !known.contains_key(name) => Some(["cc", ""][which].into()),
        _ if name.starts_with("wildcard ") => {
            let all: Vec<&str> = name.split_whitespace().skip(1).collect();
            let names = files.iter().filter_map(|one| one.strip_prefix(folder).ok()?.to_str()).filter(|one| all.iter().any(|all| fits(all.trim_start_matches("./"), one)));
            // Only of these is it known here which ones there are
            all.iter().all(|one| one.ends_with(".c")).then(|| names.collect::<Vec<_>>().join(" "))
        }
        _ => known.get(name).map(|one| one[which].clone()),
    }
}

/// Everything that surely belongs to single files.
#[derive(Default)]
struct Alone {
    own: Vec<(PathBuf, Vec<Word>)>,
    /// The commands that are in there with all that they say, and how often each of them stands there.
    commands: FxHashMap<String, usize>,
    special: FxHashSet<usize>,
    unclear: Vec<String>,
}

/// Which files does each command compile, and for which target? Whoever has just one way to be compiled gets all words of it. If there's any command of which nobody knows that, it could be for each of them.
fn alone(known: &FxHashMap<String, [String; 2]>, rules: &[Rule], special: &[Special], folder: &Path, files: &[PathBuf]) -> Alone {
    let always = |name: &str| of_make(name, known, 0, folder, files);
    let words = |text: &str| -> Vec<String> { expand(text, &always, 9).split_whitespace().map(|one| one.trim_start_matches("./").into()).collect() };
    // `VPATH = src` and `vpath %.c src`: then `%.c` also finds that one
    let paths: Vec<String> = words("$(VPATH)").iter().flat_map(|one| one.split(':')).filter(|one| !one.is_empty() && !one.contains('$')).map(|one| format!("{}/", one.trim_end_matches('/'))).collect();
    let names: Vec<(&PathBuf, Vec<&str>)> = files.iter().filter_map(|file| {
        // make would hand over `-fplugin=.c` as an option, and that's no reason to open it
        let name = file.strip_prefix(folder).ok()?.to_str().filter(|one| !one.starts_with(['-', '@']))?;
        Some((file, std::iter::once(name).chain(paths.iter().filter_map(|one| name.strip_prefix(&**one))).collect()))
    }).collect();
    if names.is_empty() {
        return Alone::default();
    }
    let by_target: Vec<Vec<String>> = special.iter().map(|one| words(&one.target)).collect();
    let mut exact: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    by_target.iter().enumerate().flat_map(|one| one.1.iter().map(move |name| (one.0, name))).for_each(|one| exact.entry(one.1).or_default().push(one.0));
    let patterns: Vec<(&str, usize)> = exact.iter().filter(|one| one.0.contains('%')).flat_map(|one| one.1.iter().map(|at| (*one.0, *at))).collect();
    if patterns.len() > 50 {
        return Alone::default();
    }
    let mut times: FxHashMap<&str, usize> = FxHashMap::default();
    let mut ways: Vec<Vec<(Vec<Word>, Option<&str>)>> = files.iter().map(|_| vec![]).collect();
    let (mut seen, mut idle): (FxHashSet<String>, Vec<&str>) = (FxHashSet::default(), vec![]);
    // What the compiler gets if this command runs for this target
    let mut unclear = vec![];
    let mut run = |text: &str, target: &str, needs: &[String], stem: &str| -> Option<(Vec<Word>, Vec<String>)> {
        let part = |name: &str, is_folder: bool| name.rsplit_once('/').map_or(if is_folder { "." } else { name }, |one| if is_folder { one.0 } else { one.1 }).to_string();
        let first = needs.first().map_or("", |one| one);
        let mut mine: Vec<usize> = exact.get(target).into_iter().flatten().copied().chain(patterns.iter().filter(|one| self::stem(one.0, target).is_some()).map(|one| one.1)).collect();
        mine.sort_unstable();
        let of = |name: &str| match name {
            "@" => Some(target.to_string()),
            "<" => Some(first.into()),
            "^" | "+" | "?" => Some(needs.join(" ")),
            "*" => Some(stem.into()),
            "@D" | "@F" => Some(part(target, name.ends_with('D'))),
            "<D" | "<F" => Some(part(first, name.ends_with('D'))),
            "*D" | "*F" => Some(part(stem, name.ends_with('D'))),
            _ => {
                let mut value = always(name);
                for one in mine.iter().map(|at| &special[*at]).filter(|one| one.name == name) {
                    value = Some(if one.is_more { value.unwrap_or_default() + " " } else { String::new() } + &one.value);
                }
                value
            }
        };
        let text = ["@", "<", "^", "+", "?", "*"].iter().fold(text.to_string(), |text, one| text.replace(&format!("${one}"), &format!("$({one})")));
        let words = split(&expand(&text, &of, 9));
        let words = for_compiler(&words)?;
        let mut all = vec![];
        sort(words, folder, true, &mut all, &mut unclear);
        // `$(CC) -MM $(CFLAGS) $<` only asks which headers it takes
        let compiles = !words.iter().any(|one| matches!(&**one, "-M" | "-MM" | "-E" | "-fsyntax-only" | "--version" | "-dumpmachine"));
        Some((all, words.iter().filter(|one| compiles && !one.starts_with('-')).map(|one| one.trim_start_matches("./").to_string()).collect()))
    };
    let compiles = |inputs: &[String], at: usize| inputs.iter().any(|one| one.ends_with(".c") && names[at].1.iter().any(|name| fits(one, name)));
    // `$(LDLIBS)`, and nobody says what that is: then it's nothing
    let hides_one = |inputs: &[String]| inputs.iter().any(|one| !one.contains(".o") && (one.contains('`') || ["$(shell_", "$(call_", "$(foreach_", "$(if_"].iter().any(|begin| one.contains(begin)) || one.contains('$') && one.contains(".c")));
    let made_by_rule: FxHashSet<String> = rules.iter().filter(|one| !one.recipe.is_empty() && !one.targets.contains('%')).flat_map(|one| words(&one.targets)).collect();
    for rule in rules {
        let texts = || rule.recipe.iter().flat_map(|one| commands(one)).map(str::trim).filter(|one| for_compiler(&split(&expand(one, &always, 9))).is_some());
        let (pattern, needs) = rule.needs.split_once(':').map_or((None, &*rule.needs), |one| (Some(one.0.trim()), one.1));
        let (targets, needs) = (words(&rule.targets), words(needs));
        // `.c.o:` is an old way to say `%.o: %.c`
        let (targets, needs) = match targets.first().and_then(|one| one.strip_prefix(".c")) {
            Some(end) if needs.is_empty() && (end.is_empty() || end.starts_with('.')) => (vec![format!("%{end}")], vec!["%.c".to_string()]),
            _ => (targets, needs),
        };
        for text in texts() {
            if !rule.is_sure {
                return Alone::default();
            }
            let mut counts = false;
            *times.entry(text).or_default() += 1;
            for target in targets.iter().take(MANY_RULES) {
                if !target.contains('%') {
                    let stem = pattern.map_or("", |one| stem(one, target).unwrap_or(""));
                    let needs: Vec<String> = needs.iter().map(|one| one.replacen('%', stem, 1)).collect();
                    let Some((all, inputs)) = run(text, target, &needs, stem) else { return Alone::default() };
                    if hides_one(&inputs) {
                        return Alone::default();
                    }
                    for at in (0..names.len()).filter(|at| compiles(&inputs, *at)) {
                        ways[at].push((all.clone(), Some(text)));
                        seen.insert(target.clone());
                        counts = true;
                    }
                    continue;
                }
                let Some(need) = needs.iter().find(|one| one.contains('%') && one.ends_with(".c")) else {
                    if text.contains(".c") { return Alone::default() } else { continue }
                };
                for (at, one) in names.iter().enumerate() {
                    let mut best: Option<Vec<Word>> = None;
                    for stem in one.1.iter().filter_map(|name| stem(need, name)) {
                        let target = target.replacen('%', stem, 1);
                        if made_by_rule.contains(&target) {
                            continue;
                        }
                        let needs: Vec<String> = needs.iter().map(|one| one.replacen('%', stem, 1)).collect();
                        let Some((all, inputs)) = run(text, &target, &needs, stem) else { return Alone::default() };
                        if hides_one(&inputs) {
                            return Alone::default();
                        }
                        if compiles(&inputs, at) {
                            seen.insert(target);
                            // With `VPATH`, it has two names, and the one with words of its own is the one that somebody asks for
                            best = best.filter(|one| one.len() >= all.len()).or(Some(all));
                        }
                    }
                    counts |= best.is_some();
                    ways[at].extend(best.map(|one| (one, Some(text))));
                }
            }
            idle.extend((!counts).then_some(text));
        }
    }
    let mut found = Alone::default();
    let mut doubtful: FxHashSet<&str> = FxHashSet::default();
    for (at, (file, names)) in names.iter().enumerate() {
        if ways[at].is_empty() {
            // make has a rule of its own for that
            for name in names {
                let target = format!("{}.o", name.trim_end_matches(".c"));
                let Some((all, _)) = run("$(CC) $(CPPFLAGS) $(CFLAGS) -c $<", &target, &[name.to_string()], "") else { return Alone::default() };
                ways[at].push((all, None));
                seen.insert(target);
            }
            // The one with the words of its own is the one that gets made
            let most = ways[at].iter().map(|one| one.0.len()).max();
            ways[at].retain(|one| Some(one.0.len()) == most);
        }
        let all = &ways[at];
        let both: Vec<Word> = all[0].0.iter().filter(|one| all.iter().all(|other| other.0.contains(one))).cloned().collect();
        if all.iter().any(|one| one.0 != all[0].0) {
            doubtful.extend(all.iter().filter_map(|one| one.1));
        }
        found.own.push(((*file).clone(), both));
    }
    found.unclear = unclear;
    found.commands = ways.iter().flatten().filter_map(|one| one.1).chain(idle).filter(|one| !doubtful.contains(one)).map(|one| (one.to_string(), times.get(one).copied().unwrap_or(1))).collect();
    // If it's in doubt for one file, each word of its own has to be seen by the others
    let is_seen = |target: &String| seen.contains(target) || target.contains('%') && seen.iter().any(|one| stem(target, one).is_some());
    found.special = by_target.iter().enumerate().filter(|one| doubtful.is_empty() && !one.1.is_empty() && one.1.iter().all(is_seen)).map(|one| one.0).collect();
    found
}

/// The names in `$(NAME)`, `${NAME}` and `$(NAME:.c=.o)`.
fn used(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('$').filter_map(|(at, _)| text[at + 1..].strip_prefix(['(', '{'])?.split([')', '}', ':', ' ', '$']).next())
}

impl Alone {
    /// The variables that only stand where everything is known by now. Nobody has to guess whom they are for.
    fn settled(&self, text: &str, known: &FxHashMap<String, [String; 2]>, special: &[Special]) -> FxHashSet<String> {
        let mut settled: FxHashSet<String> = FxHashSet::default();
        if self.own.is_empty() || known.len() > MANY_RULES {
            return settled;
        }
        let (mut all, mut seen): (FxHashMap<&str, usize>, FxHashMap<&str, usize>) = Default::default();
        used(text).for_each(|one| *all.entry(one).or_default() += 1);
        for (one, times) in &self.commands {
            used(one).for_each(|one| *seen.entry(one).or_default() += times);
        }
        let values = special.iter().enumerate().filter(|one| self.special.contains(&one.0)).map(|one| &*one.1.value);
        values.chain(["CC", "CPPFLAGS", "CFLAGS"].iter().filter_map(|one| known.get(*one)).map(|one| &*one[0])).flat_map(used).for_each(|one| *seen.entry(one).or_default() += 1);
        // One of them can stand in another one
        for _ in 0..4 {
            for (name, [certain, _]) in known.iter().filter(|one| one.1[1].is_empty()) {
                if all.get(&**name).is_some_and(|many| seen.get(&**name) == Some(many)) && settled.insert(name.clone()) {
                    used(certain).for_each(|one| *seen.entry(one).or_default() += 1);
                }
            }
        }
        settled
    }
}

/// Whom some words of a `CMakeLists.txt` are for.
enum Whom {
    Target(String),
    Files(Vec<String>),
}

fn cmake(text: &str, root: &Path, files: &[PathBuf]) -> Found {
    let (mut found, mut known, mut deep) = (Found::default(), FxHashMap::<String, String>::default(), 0);
    // The sources of each target, and the words that are for one target or file alone
    let (mut targets, mut alone): (FxHashMap<String, Vec<String>>, Vec<(Whom, Vec<Word>)>) = Default::default();
    let text: String = text.lines().map(|one| one.find('#').map_or(one, |at| &one[..at]).to_string() + "\n").collect();
    let mut rest = &*text;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].split_whitespace().last().unwrap_or("").to_lowercase();
        let mut depth = 0;
        let end = rest[open..].char_indices().find(|(_, one)| {
            depth += (*one == '(') as i32 - (*one == ')') as i32;
            depth == 0
        });
        let end = end.map_or(rest.len(), |one| open + one.0);
        let of = |name: &str| match name {
            // What somebody says when he calls `cmake`, and here nobody does
            "CMAKE_C_FLAGS" if !known.contains_key(name) => Some(String::new()),
            "CMAKE_SOURCE_DIR" | "CMAKE_CURRENT_SOURCE_DIR" | "PROJECT_SOURCE_DIR" | "CMAKE_CURRENT_LIST_DIR" => Some(root.display().to_string()),
            _ => known.get(name).cloned(),
        };
        let inside = expand(&rest[open + 1..end], &of, 9);
        rest = rest.get(end + 1..).unwrap_or("");
        let words = split(&inside);
        let is_word = |one: &&String| !matches!(&***one, "PUBLIC" | "PRIVATE" | "INTERFACE" | "SYSTEM" | "BEFORE" | "AFTER");
        let of_target = name.starts_with("target_") as usize;
        let behind = || words.iter().skip(of_target).filter(is_word);
        // `set(CMAKE_C_FLAGS "-O2" CACHE STRING "C flags - custom build")`: behind that, it's no value any more
        let value = |from: usize| words.iter().skip(from).take_while(|one| !matches!(&***one, "CACHE" | "PARENT_SCOPE")).cloned().collect::<Vec<_>>();
        let first = words.first().map_or("", |one| one);
        let is_flags = |name: &str| name == "CMAKE_C_FLAGS" || name.starts_with("CMAKE_C_FLAGS_");
        let Found { always, sometimes, unclear, .. } = &mut found;
        // A property is for one target or file
        let at = |word: &str| words.iter().position(|one| one == word).unwrap_or(words.len());
        let whom = match &*name {
            _ if deep > 0 || files.is_empty() => None,
            "set_source_files_properties" => Some(vec![Whom::Files(words[..at("PROPERTIES")].to_vec())]),
            "set_property" if first == "SOURCE" => Some(vec![Whom::Files(words[1..at("PROPERTY").max(1)].iter().filter(|one| !one.starts_with("APPEND")).cloned().collect())]),
            "set_target_properties" => Some(words[..at("PROPERTIES")].iter().cloned().map(Whom::Target).collect()),
            "set_property" if first == "TARGET" => Some(words[1..at("PROPERTY").max(1)].iter().filter(|one| !one.starts_with("APPEND")).cloned().map(Whom::Target).collect()),
            // Whoever links with it gets the others as well
            _ if of_target > 0 && words.get(1).is_some_and(|one| one == "PRIVATE") && !words.iter().any(|one| one == "PUBLIC" || one == "INTERFACE") => Some(vec![Whom::Target(first.into())]),
            _ => None,
        };
        let mut mine = vec![];
        // `CMAKE_C_FLAGS_DEBUG` is for one kind of build
        let into = if whom.is_some() { &mut mine } else if deep > 0 || first.starts_with("CMAKE_C_FLAGS_") || name.starts_with("set_") || name == "string" || name == "list" { sometimes } else { always };
        let mut add = |begin: &str, all: Vec<String>| {
            let (odd, all): (Vec<String>, Vec<String>) = all.into_iter().partition(|one| one.contains('$'));
            unclear.extend(odd);
            sort(&all.iter().map(|one| format!("{begin}{one}")).collect::<Vec<_>>(), root, true, into, unclear);
        };
        // `"SHELL:-include all.h"` is more than one word
        let parts = |one: &String| one.strip_prefix("SHELL:").map_or(vec![one.clone()], split);
        match &*name {
            "if" | "foreach" | "function" | "macro" => deep += 1,
            "endif" | "endforeach" | "endfunction" | "endmacro" => deep = (deep - 1).max(0),
            "add_definitions" | "add_compile_options" | "target_compile_options" => add("", behind().flat_map(parts).collect()),
            "add_compile_definitions" | "target_compile_definitions" => add("-D", behind().map(|one| one.trim_start_matches("-D").into()).collect()),
            "include_directories" | "target_include_directories" => add("-I", behind().filter(|one| !one.contains('$')).cloned().collect()),
            "set" if first == "CMAKE_C_STANDARD" => add("-std=gnu", value(1).into_iter().take(1).collect()),
            "set" if is_flags(first) => add("", value(1).iter().flat_map(|one| split(one)).collect()),
            "string" | "list" if first == "APPEND" && words.get(1).is_some_and(|one| is_flags(one)) => add("", words[2..].iter().flat_map(|one| split(one)).collect()),
            "set_target_properties" | "set_property" | "set_source_files_properties" => {
                // Each name with one value behind it, or one name with all the others
                let many = if name == "set_property" { usize::MAX } else { 1 };
                for (at, one) in words.iter().enumerate() {
                    let value = || words.iter().skip(at + 1).take(many).flat_map(|one| one.split(';')).map(String::from);
                    match &**one {
                        "COMPILE_FLAGS" | "COMPILE_OPTIONS" => add("", value().flat_map(|one| split(&one)).collect()),
                        "COMPILE_DEFINITIONS" => add("-D", value().map(|one| one.trim_start_matches("-D").into()).collect()),
                        "C_STANDARD" => add("-std=gnu", value().take(1).collect()),
                        _ => {}
                    }
                }
            }
            "add_executable" | "add_library" | "target_sources" if !first.is_empty() && !words.iter().any(|one| one == "ALIAS" || one == "IMPORTED") => {
                let all = targets.entry(first.into()).or_default();
                let is_one = |one: &&String| !matches!(&***one, "STATIC" | "SHARED" | "MODULE" | "OBJECT" | "EXCLUDE_FROM_ALL" | "WIN32" | "MACOSX_BUNDLE" | "PUBLIC" | "PRIVATE" | "INTERFACE");
                all.extend(words[1..].iter().filter(is_one).cloned());
                // In an `if`, it may have another one
                all.extend((deep > 0).then(|| "$".to_string()));
            }
            _ => {}
        }
        if let Some(whom) = whom.filter(|_| !mine.is_empty()) {
            alone.extend(whom.into_iter().map(|one| (one, mine.clone())));
        }
        if name == "set" && !first.is_empty() {
            known.insert(first.into(), value(1).join(" "));
        }
        // `file(GLOB SRC src/*.c)`
        let is_glob = name == "file" && first.starts_with("GLOB");
        if let Some(into) = words.get(1).filter(|_| is_glob || name == "aux_source_directory") {
            let below = is_glob && first.ends_with("_RECURSE");
            let all = if is_glob { words[2..].to_vec() } else { vec![format!("{first}/*.c")] };
            let names = files.iter().filter(|file| all.iter().any(|one| is_in_glob(&root.join(one), file, below)));
            known.insert(into.clone(), names.map(|one| one.display().to_string()).collect::<Vec<_>>().join(" "));
        }
    }
    let is_one = |names: &[String], file: &Path| names.iter().any(|one| clean(&root.join(one)) == file);
    let is_clear = targets.values().flatten().all(|one| !one.contains('$'));
    let target_of = |file: &Path| targets.iter().filter(|one| is_one(one.1, file)).map(|one| &**one.0).collect::<Vec<_>>();
    let mut left: Vec<usize> = vec![];
    for file in files {
        let mine = target_of(file);
        let mut words: Vec<Word> = vec![];
        for (at, (whom, all)) in alone.iter().enumerate() {
            match whom {
                Whom::Files(names) if is_one(names, file) => words.extend(all.iter().cloned()),
                Whom::Files(_) => {}
                // With a single target, everything in here is for that one. A target that nobody makes in here can be made in another file
                Whom::Target(name) if targets.len() == 1 && targets.contains_key(name) || mine.contains(&&**name) && (is_clear && mine.len() == 1) => words.extend(all.iter().cloned()),
                Whom::Target(_) if is_clear && !mine.is_empty() && mine.len() < 2 => {}
                // Two targets have it, or nobody knows who has it: then it may count
                Whom::Target(_) => left.push(at),
            }
        }
        if !words.is_empty() {
            found.own.push((file.clone(), words));
        }
    }
    left.sort_unstable();
    left.dedup();
    found.sometimes.extend(left.into_iter().flat_map(|at| alone[at].1.clone()));
    found
}

/// `src/*.c`, and with `below` also in the folders in there.
fn is_in_glob(pattern: &Path, file: &Path, below: bool) -> bool {
    let (pattern, file) = (clean(pattern), file.to_string_lossy().into_owned());
    let (folder, name) = (pattern.parent().unwrap_or(&pattern).to_string_lossy().into_owned(), pattern.file_name().unwrap_or_default().to_string_lossy().into_owned());
    fits(&pattern.to_string_lossy(), &file) || below && file.strip_prefix(&*folder).is_some_and(|one| one.starts_with('/') && fits(&name, one.rsplit('/').next().unwrap_or("")))
}

/// A `meson.build` in parts: each goes on until its brackets are shut. What's in an `if` or a `foreach` is marked.
fn statements(text: &str) -> Vec<(bool, String)> {
    let lines: String = text.lines().filter(|one| !one.trim_start().starts_with('#')).map(|one| one.to_string() + "\n").collect();
    let mut deep = 0;
    pieces(&lines, '\n').into_iter().filter(|one| !one.trim().is_empty()).map(|one| {
        let first = one.split_whitespace().next().unwrap_or("");
        deep = (deep + matches!(first, "if" | "foreach") as i32 - matches!(first, "endif" | "endforeach") as i32).max(0);
        (deep == 0, one.to_string())
    }).collect()
}

/// `['-DA', x] + y`: the texts, if all of it is known.
fn texts(value: &str, known: &FxHashMap<String, Option<Vec<String>>>) -> Option<Vec<String>> {
    let mut found = vec![];
    for (at, part) in value.split('\'').enumerate() {
        if at % 2 == 1 {
            found.push(part.to_string());
            continue;
        }
        for name in part.split(|one: char| one.is_whitespace() || "[](),+".contains(one)).filter(|one| !one.is_empty() && *one != "files") {
            found.extend(known.get(name)?.clone()?);
        }
    }
    Some(found)
}

/// What one file surely gets. The second one: which parts of the text have nothing more to say then.
fn alone_in_meson(all: &[(bool, String)], root: &Path, files: &[PathBuf]) -> Option<(Vec<(PathBuf, Vec<Word>)>, FxHashSet<usize>)> {
    let mut known: FxHashMap<String, Option<Vec<String>>> = FxHashMap::default();
    let (mut shared, mut targets, mut done): (Vec<String>, Vec<(Vec<String>, Vec<String>)>, FxHashSet<usize>) = Default::default();
    for (at, (is_sure, text)) in all.iter().enumerate() {
        let text = text.trim();
        if let Some(equals) = outside(text, '=').filter(|at| !text[at + 1..].starts_with('=')) {
            let (name, is_more) = text[..equals].strip_suffix('+').map_or((&text[..equals], false), |one| (one, true));
            // None of these has a `.c` of the project in it, nor words for the compiler
            let is_other = ["custom_target(", "configure_file(", "dependency(", "declare_dependency(", "include_directories(", "find_program("].iter().any(|one| text[equals + 1..].trim_start().starts_with(one));
            let value = if is_other { Some(vec![]) } else { texts(&text[equals + 1..], &known) }.filter(|_| *is_sure);
            let before = known.remove(name.trim());
            known.insert(name.trim().into(), if is_more { before.flatten().zip(value).map(|one| [one.0, one.1].concat()) } else { value });
        }
        let Some((name, inside)) = text.split_once('(') else { continue };
        let name = name.rsplit(|one: char| !one.is_alphanumeric() && one != '_').next().unwrap_or("");
        let inside = inside.trim_end().strip_suffix(')').unwrap_or(inside);
        let is_target = matches!(name, "executable" | "library" | "static_library" | "shared_library" | "shared_module" | "both_libraries" | "build_target");
        if !is_target && !matches!(name, "add_project_arguments" | "add_global_arguments") {
            continue;
        }
        // `c_args: '-DA'` has its name in front
        let (mut plain, mut named): (Vec<&str>, FxHashMap<&str, &str>) = Default::default();
        for one in pieces(inside, ',').into_iter().map(str::trim).filter(|one| !one.is_empty()) {
            match outside(one, ':') {
                Some(at) => _ = named.insert(one[..at].trim(), one[at + 1..].trim()),
                None => plain.push(one),
            }
        }
        let of = |value: &str| texts(value, &known);
        if is_target {
            let mut sources = plain.iter().skip(1).map(|one| of(one)).collect::<Option<Vec<_>>>()?.concat();
            sources.extend(named.get("sources").map_or(Some(vec![]), |one| of(one))?);
            if !is_sure {
                return None;
            }
            let words = named.get("c_args").map_or(Some(vec![]), |one| of(one));
            let is_known = words.is_some();
            targets.push((sources, words.unwrap_or_default()));
            if !is_known {
                continue;
            }
        } else {
            let language = named.get("language").map_or(Some(vec![]), |one| of(one))?;
            if language.is_empty() || language.iter().any(|one| one == "c") {
                // `cc.get_supported_arguments(..)`: then it may count
                let Some(words) = plain.iter().map(|one| of(one)).collect::<Option<Vec<_>>>().filter(|_| *is_sure) else { continue };
                shared.extend(words.concat());
            }
        }
        done.insert(at);
    }
    let own = files.iter().map(|file| {
        let mut mine: Vec<&Vec<String>> = targets.iter().filter(|one| one.0.iter().any(|one| clean(&root.join(one)) == **file)).map(|one| &one.1).collect();
        mine.dedup();
        // Two targets have it, and not with the same words
        let words = match mine[..] {
            [] => shared.clone(),
            [one] => [&shared[..], one].concat(),
            _ => return None,
        };
        let (mut all, mut unclear) = (vec![], vec![]);
        sort(&words, root, true, &mut all, &mut unclear);
        unclear.is_empty().then(|| (file.clone(), all))
    });
    let own = own.collect::<Option<Vec<_>>>()?;
    // A list that only stands where all is known has nothing more to say either
    let words: Vec<FxHashSet<&str>> = all.iter().map(|one| one.1.split(|one: char| !one.is_alphanumeric() && one != '_').collect()).collect();
    for (at, (_, text)) in all.iter().enumerate().take(MANY_RULES) {
        let Some(name) = outside(text, '=').map(|at| text[..at].trim_end_matches('+').trim()).filter(|one| known.get(*one).is_some_and(|one| one.is_some())) else { continue };
        let others = || (0..all.len()).filter(|other| *other != at && words[*other].contains(name));
        if others().next().is_some() && others().all(|one| done.contains(&one)) {
            done.insert(at);
        }
    }
    Some((own, done))
}

fn meson(text: &str, root: &Path, files: &[PathBuf]) -> Found {
    let (mut found, mut always, mut sometimes) = (Found::default(), vec![], vec![]);
    let parts = statements(text);
    let (own, done) = (!files.is_empty() && parts.len() < MANY_RULES).then(|| alone_in_meson(&parts, root, files)).flatten().unwrap_or_default();
    found.own = own;
    let mut all = parts.iter().enumerate().filter(|one| !done.contains(&one.0)).flat_map(|one| one.1.1.split('\'').skip(1).step_by(2));
    while let Some(one) = all.next() {
        // Most of the texts are about something else. `-m` and `-f` alone are for other programs, and `@INPUT@` is no file with more words in it
        let is_for_compiler = one.len() > 2 && ["-D", "-U", "-f", "-m", "-X", "-Wp,", "-include", "-imacros", "--config", "-ansi", "-std", "-trigraphs", "-undef", "-nostdinc"].iter().any(|begin| one.starts_with(begin))
            || matches!(one, "-D" | "-U") || one.starts_with('@') && !one[1..].contains('@') && one.contains(['.', '/']);
        match one.strip_prefix("c_std=") {
            Some(standard) => always.push(format!("-std={standard}")),
            None if is_for_compiler => {
                sometimes.push(one.to_string());
                sometimes.extend(matches!(one, "-D" | "-U" | "-Xclang" | "-Xpreprocessor" | "-include" | "-imacros" | "--config").then(|| all.next().map(String::from)).flatten());
            }
            None => {}
        }
    }
    sort(&always, Path::new(""), true, &mut found.always, &mut found.unclear);
    sort(&sometimes, Path::new(""), true, &mut found.sometimes, &mut found.unclear);
    found
}

/// Without those that only say something in a macro.
#[cfg(test)]
fn said(words: &[Word]) -> Vec<&str> {
    words.iter().filter(|one| one.only_says().is_none()).map(|one| &*one.said).collect()
}

#[test]
fn what_a_makefile_says() {
    let folder = Path::new("/p");
    let of = |text: &str| {
        let one = makefile(text, folder, &[]);
        [said(&one.always).join(" "), said(&one.sometimes).into_iter().filter(|one| !one.starts_with("-I")).collect::<Vec<_>>().join(" "), one.unclear.join(" ")]
    };
    assert_eq!(of("CFLAGS = -O2 -Iinc -DBIG -Wall # -DNOT\nCFLAGS += -std=c99 \\\n -D 'X=1 2'\n")[0], "-Iinc -DBIG -std=c99 -DX=1 2");
    assert_eq!(of("DEFS := -DA\nCPPFLAGS ?= $(DEFS) ${NOT}\nVERSION=1.2\nCFLAGS = -DV=\\\"$(VERSION)\\\"\n")[0], "-DA -DV=\"1.2\"");
    assert_eq!(of("CFLAGS = -DA\nifdef DEBUG\nCFLAGS += -DB\nendif\nx: CFLAGS += -DC\n%.o: %.c\n\t$(CC) $(CFLAGS) -DE -c $<\n"), ["-DA", "-DA -DA -DB -DB -DC -DC -DE", ""]);
    assert_eq!(of("endif\nifdef A\nCFLAGS += -DB\nelse\nCFLAGS += -DC\nendif\n")[..2], ["", "-DB -DC"]);
    assert_eq!(of("CFLAGS = -DA `pkg-config --cflags x` -DB\nX != date\nCPPFLAGS = -DREV=`date` -DX=$(X) -DE\n"), ["-DE -DA -DB", "-DA -DB -DE", "-DREV=`date` -DX=$(shell_date)"]);
    assert_eq!(of("CFLAGS = -DREV=\\\"$(shell git log -1)\\\" $(shell pkg-config --cflags x) -DA")[2], "-DREV=\"$(shell_git_log_-1)\"");
}

#[test]
fn who_gets_what_in_a_recipe() {
    assert_eq!(commands("mkdir -p b && cc -DA='a;b' -DB=\"x|\\\"y\" $$(a; b) -c a.c; (cd x & ls)"), ["mkdir -p b ", "", " cc -DA='a;b' -DB=\"x|\\\"y\" $$(a; b) -c a.c", " ", "cd x ", " ls", ""]);
    let of = |text: &str| for_compiler(&split(text)).map(|one| one.join(" "));
    for text in ["cc -c a.c", "@$(Q)gcc -c a.c", "$(HOSTCC) -c a.c", "-@ccache $(CROSS)gcc-13 -c a.c", "{ X=1 /usr/bin/clang -c a.c"] {
        assert_eq!(of(text).as_deref(), Some("-c a.c"), "{text}");
    }
    for text in ["@echo cc -c a.c", "$(CXX) -c a.c", "g++ -c a.c", "python3 -c a.c", "$(Q)printf '  CC %s' a.c", "$(AR) rc a.a a.o"] {
        assert_eq!(of(text), None, "{text}");
    }
}

/// What each of `src/main.c` and `src/fast.c` gets besides, and what may count for both.
#[test]
fn words_for_one_file_alone() {
    let files = ["/p/src/main.c", "/p/src/fast.c"].map(PathBuf::from);
    let of = |found: Found| {
        let own = |file: &PathBuf| found.own.iter().filter(|one| one.0 == *file).flat_map(|one| said(&one.1)).filter(|one| !said(&found.always).contains(one)).collect::<Vec<_>>().join(" ");
        [own(&files[0]), own(&files[1]), said(&found.sometimes).join(" ")]
    };
    let make = |text: &str| of(makefile(text, Path::new("/p"), &files));
    let rule = "%.o: %.c\n\t$(CC) $(CFLAGS) -c -o $@ $<\n";
    let link = "OBJS = src/main.o src/fast.o\nall: prog\nprog: $(OBJS)\n\t$(CC) $(CFLAGS) -o $@ $(OBJS) $(LDLIBS)\n";
    let fast = ["", "-DX", ""];
    assert_eq!(make(&format!("CFLAGS = -O2\n{link}src/fast.o: CFLAGS += -DX\n{rule}")), fast);
    // make has a rule of its own for that, and the variable is only for this one
    assert_eq!(make("FAST = -DX\nsrc/fast.o: CFLAGS += $(FAST)\n"), fast);
    assert_eq!(make(&format!("SRC := $(wildcard src/*.c)\nOBJ := $(patsubst src/%.c,out/%.o,$(SRC))\nprog: $(OBJ)\n\t$(CC) -o $@ $^\nout/fast.o: CFLAGS += -DX\nout/%.o: src/%.c\n\t@mkdir -p out\n\t$(CC) $(CFLAGS) -c -o $@ $<\n")), fast);
    assert_eq!(make(&format!("{rule}src/fast.o: src/fast.c\n\t$(CC) $(CFLAGS) -DX -c $< -o $@\n")), fast);
    assert_eq!(make("OBJS = $(SRCS:.c=.o)\nSRCS = src/main.c src/fast.c\n$(OBJS): %.o: %.c\n\tcc -DX -c $< -o $@\n"), ["-DX", "-DX", ""]);
    assert_eq!(make("VPATH = src\nfast.o: CFLAGS += -DX\n%.o: %.c\n\tcc $(CFLAGS) -c $<\n"), fast);
    assert_eq!(make(&format!("src/fast.o: CFLAGS += -DX\n{rule}%.d: %.c\n\t$(CC) -MM $(CFLAGS) $< > $@\n")), fast);
    assert_eq!(make("prog: src/main.c src/fast.c\n\tcc -DX $^ -o $@\n"), ["-DX", "-DX", ""]);
    assert_eq!(make(".c.o:\n\tcc -DX -c $<\n"), ["-DX", "-DX", ""]);
    // Each of these can happen, with it and without it
    for text in [
        "ifdef A\nsrc/fast.o: CFLAGS += -DX\nendif\n", "debug: CFLAGS += -DX\n", "%.o: %.c\n\tcc -c $<\n%.pic.o: %.c\n\tcc -DX -c $<\n",
        "ifdef A\n%.o: %.c\n\tcc -DX -c $<\nendif\n", "x:\n\tcc -DX $(shell ls src/*.c)\n", "FAST = -DX\nx:\n\t$(MAKE) CFLAGS=\"$(FAST)\"\nsrc/fast.o: CFLAGS += $(FAST)\n", "$(eval x)\nsrc/fast.o: CFLAGS += -DX\n",
    ] {
        assert!(make(text)[2].contains("-DX"), "{text}");
    }
    let cmake = |text: &str| of(super::make::cmake(text, Path::new("/p"), &files));
    let two = "add_library(fast src/fast.c)\nfile(GLOB MAIN src/main*.c)\nadd_executable(main ${MAIN})\n";
    for text in ["target_compile_definitions(fast PRIVATE X)", "set_target_properties(fast PROPERTIES COMPILE_DEFINITIONS X)", "set_source_files_properties(src/fast.c PROPERTIES COMPILE_FLAGS \"-DX\")", "set_property(SOURCE src/fast.c APPEND PROPERTY COMPILE_OPTIONS -DX)", "set_property(TARGET fast PROPERTY COMPILE_DEFINITIONS X)"] {
        assert_eq!(cmake(&format!("{two}{text}\n")), fast, "{text}");
        assert_eq!(cmake(&format!("{two}if(A)\n{text}\nendif()\n")), ["", "", "-DX"], "{text}");
    }
    assert_eq!(cmake("add_executable(main src/main.c src/fast.c)\ntarget_compile_options(main PRIVATE -DX)\n"), ["-DX", "-DX", ""]);
    assert_eq!(cmake("add_executable(main src/main.c src/fast.c)\nadd_library(fast src/fast.c)\ntarget_compile_options(fast PRIVATE -DX)\n"), ["", "", "-DX"]);
    let meson = |text: &str| of(super::make::meson(text, Path::new("/p"), &files));
    assert_eq!(meson("args = ['-DX']\nexecutable('main', 'src/main.c')\nx = static_library('fast',\n  files('src/fast.c'),\n  c_args: args)\n"), fast);
    assert_eq!(meson("add_project_arguments('-DX', language: ['c', 'cpp'])\nadd_project_arguments('-DY', language: 'cpp')\n"), ["-DX", "-DX", ""]);
    assert_eq!(meson("add_project_arguments(cc.get_supported_arguments('-DY'), language: 'c')\nmore = custom_target('x')\nexecutable('main', 'src/fast.c', more, c_args: ['-DX'])\n"), ["", "-DX", "-DY"]);
    assert_eq!(meson("if a\n  add_project_arguments('-DX', language: 'c')\nendif\n"), ["", "", "-DX"]);
    assert_eq!(meson("args = ['-DX']\nif a\n  args += '-DY'\nendif\nexecutable('main', 'src/main.c', c_args: args)\n")[2], "-DX -DY");
}

#[test]
fn what_never_counts_at_once() {
    let of = |text: &str| ways(options::read(&split(text), Path::new("/p"))).0.iter().map(|one| said(one).join(" ")).collect::<Vec<_>>().join(" | ");
    assert_eq!(of(""), "");
    assert_eq!(of("-DA -DB=1 -DB=2 -UB -DC -std=c99"), "-DA -DB=1 -DC -std=c99 | -DA -DB=2 -DC -std=c99 | -DA -UB -DC -std=c99");
}

#[test]
fn what_cmake_says() {
    let text = "project(x C)\nset(CMAKE_C_STANDARD 11)\nadd_definitions(-DA -DB=2) # -DNOT\nset(all X Y=\"a b\")\ntarget_compile_definitions(x PRIVATE ${all} $<$<CONFIG:Debug>:D>)\nif(WIN32)\n  add_definitions(-DW)\nendif()\ntarget_include_directories(x PUBLIC inc ${PROJECT_SOURCE_DIR}/more)\n";
    let one = cmake(text, Path::new("/p"), &[]);
    assert_eq!(said(&one.always), ["-std=gnu11", "-DA", "-DB=2", "-DX", "-DY=a", "-Db", "-Iinc", "-I/p/more"]);
    assert_eq!((said(&one.sometimes), one.unclear.len()), (vec!["-DW"], 1));
    let one = meson("project('x', 'c', default_options: ['c_std=c99'])\nadd_project_arguments('-DA=1', '-Wall', language: 'c')", Path::new("/p"), &[]);
    assert_eq!((said(&one.always), said(&one.sometimes)), (vec!["-std=c99"], vec!["-DA=1"]));
}
