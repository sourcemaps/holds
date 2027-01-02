"""Makes a copy of `holds` in which each check can be taken out, one at a time. The kit's report card (`card.py`) finds out with it what the kit would notice.

The checks are chosen by a rule and by nobody's taste. In all of the source that has to do with answers, each of these is one:
    guard   an `if` whose block never runs, though its condition is true
    other   an `else` whose block never runs, though the condition is false
    arm     an arm of a `match` that never fits, so the ones behind it get their turn (only where the compiler allows that)
    step    a statement that does nothing any more: a call, or something that's noted (`found.any |= ..`)
    word    a text in a list of texts, such as the names of functions to look for
    needs, opens, calls, waits, brings, keeps, writes   one thing that the tables say about a function of the library: what it needs, that nobody knows the rest, that it calls what it's handed, and so on
It's all in one program, and `HOLDS_TAKEN` says which one is gone, or which ones, each in a line of its own. So it's built only once. `HOLDS_SEEN` names a file where it writes down which checks it got to, and only those can matter.
What the compiler refuses gets left out by itself, such as what's in a constant."""
import json, os, re, shutil, subprocess, sys
import base

TOKEN = re.compile(r"""(?P<space>\s+)|(?P<comment>//[^\n]*)|(?P<block>/\*)|(?P<text>b?r(?P<h>\#*)".*?"(?P=h)|[bc]?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\\n]|\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.))')|(?P<life>'[A-Za-z_]\w*)|(?P<word>(?:r\#)?[^\W\d]\w*)|(?P<number>\d\w*)|(?P<mark>=>|->|::|\.\.=|\.\.|&&|\|\||==|!=|<<=|>>=|<=|>=|[-+*/%^|&]=|.)""", re.X | re.S)
OPENS, CLOSES = {"(": ")", "[": "]", "{": "}"}, {")", "]", "}"}
NOT_A_STEP = {"let", "return", "break", "continue", "use", "const", "static", "fn", "pub", "type", "struct", "enum", "mod", "impl", "trait", "extern", "macro_rules", "while", "for", "loop", "if", "match", "unsafe", "async", "else", "#", "union", "assert", "debug_assert", "debug_assert_eq", "assert_eq", "println", "eprintln"}
# Where the answers come from. What only belongs to tests isn't in there
FOLDERS = {"core": ["src/core", "src/llvm", "src/lang/mod.rs", "src/lang/plain.rs", "src/lang/walk.rs", "src/asked.rs"], "c": ["src/lang/c"], "rust": ["src/lang/rust"], "java": ["src/lang/java"], "dotnet": ["src/lang/dotnet"]}
TESTS = re.compile(r"(^|/)(tests?|toy|truth|cases)(\.rs$|/)")


class Token:
    __slots__ = ("kind", "text", "at", "end", "pair")
    def __init__(self, kind, text, at): self.kind, self.text, self.at, self.end, self.pair = kind, text, at, at + len(text), None


def tokens(text):
    """All that counts of a Rust file, and each bracket knows its other half (`pair`, a place in the list)."""
    found, at, open_ = [], 0, []
    while at < len(text):
        one = TOKEN.match(text, at); kind = one.lastgroup if one.lastgroup != "h" else "text"; kind = next((name for name in ("space", "comment", "block", "text", "life", "word", "number", "mark") if one[name] is not None), kind); end = one.end()
        if kind == "block":  # these can have others inside
            deep, end = 1, at + 2
            while deep and end < len(text): deep, end = (deep + 1, end + 2) if text.startswith("/*", end) else (deep - 1, end + 2) if text.startswith("*/", end) else (deep, end + 1)
        elif kind not in ("space", "comment"):
            new = Token(kind, one[0], at); found.append(new)
            if kind == "mark" and new.text in OPENS: open_.append(len(found) - 1)
            elif kind == "mark" and new.text in CLOSES and open_: other = open_.pop(); found[other].pair, new.pair = len(found) - 1, other
        at = end
    return found


def behind(all_, at, stops):
    """The next place from `at` on where one of these stands outside of all brackets that open on the way. None if the brackets around it close first."""
    while at < len(all_):
        one = all_[at]
        if one.kind in ("mark", "word") and one.text in stops: return at
        if one.text in CLOSES and one.kind == "mark": return None
        at = one.pair + 1 if one.kind == "mark" and one.text in OPENS and one.pair else at + 1


class Site:
    """One check: what kind it is, where it stands, and what has to go into the text so that it can be taken out. `puts`: [(where, what)], with `@` for its number."""
    def __init__(self, kind, at, puts, about): self.kind, self.at, self.puts, self.about = kind, at, puts, about


def left_out(all_):
    """What's only there for tests: `#[cfg(test)]` and `#[test]` with what stands below. And what the compiler works out by itself, where nobody can ask for a switch: constants."""
    found = []
    for at, one in enumerate(all_):
        if one.text == "#" and at + 1 < len(all_) and all_[at + 1].text == "[" and all_[at + 1].pair:
            inner = [each.text for each in all_[at + 2:all_[at + 1].pair]]
            if inner == ["test"] or inner[:1] == ["cfg"] and "test" in inner and "not" not in inner:
                end = behind(all_, all_[at + 1].pair + 1, {"{", ";"}); end = all_[end].pair if end and all_[end].text == "{" else end
                if end: found.append((one.at, all_[end].end))
        elif one.kind == "word" and one.text in ("const", "static") and at + 2 < len(all_):
            if all_[at + 1].text == "fn": end = behind(all_, at + 2, {"{"}); found += [(one.at, all_[all_[end].pair].end)] if end and all_[end].pair else []
            elif (is_ := behind(all_, at + 1, {"=", ";", ","})) and all_[is_].text == "=" and (end := behind(all_, is_ + 1, {";"})):
                late = next((each for each in all_[is_:end] if each.text in ("||", "|")), all_[end]) if one.text == "static" else all_[end]; found.append((one.at, late.at))  # what's in a closure runs later
    return found


def sites(text):
    """Every check in a file."""
    all_ = tokens(text); found, tests = [], left_out(all_); bodies = [(all_[end].at, all_[all_[end].pair].end) for at, one in enumerate(all_) if one.kind == "word" and one.text == "fn" and (end := behind(all_, at + 1, {"{", ";"})) and all_[end].text == "{" and all_[end].pair]; words = lambda a, b: re.sub(r"\s+", " ", text[all_[a].at:all_[b].end])[:200]
    for at, one in enumerate(all_):
        if one.kind == "word" and one.text == "if": guard(text, all_, at, found, words)
        elif one.kind == "word" and one.text == "match" and not (at and all_[at - 1].text in (".", "fn")): arms(text, all_, at, found, words)
        elif one.kind == "mark" and one.text == ";": step(text, all_, at, found, words)
        elif one.kind == "mark" and one.text == "[" and one.pair:
            inner = all_[at + 1:one.pair]; texts = inner[::2]
            if len(texts) > 1 and all(each.kind == "text" and each.text.startswith('"') for each in texts) and all(each.text == "," for each in inner[1::2]): found += [Site("word", each.at, [(each.at, "crate::taken::word(@, "), (each.end, ")")], f"{each.text} in {words(at, one.pair)}") for each in texts]
    return [one for one in found if not any(a <= one.at < b for a, b in tests) and (one.kind != "step" or any(a < one.at < b for a, b in bodies))]


def guard(text, all_, at, found, words):
    """`if COND {`: the `{` is the first one outside of brackets, but `let` has a pattern in front of its `=` that may have some as well."""
    end, is_let, is_or = at + 1, False, False
    while True:
        end = behind(all_, end, {"{", "let", "=>", ";", "||", "if", "match"})
        if end is None or all_[end].text in ("=>", ";", "if", "match"): return  # the `if` of an arm belongs to the arm
        if all_[end].text == "{" and all_[end - 1].text == "unsafe": end = all_[end].pair + 1; continue
        if all_[end].text == "{": break
        if all_[end].text == "||": is_or = True; end += 1; continue
        is_let = True; end = behind(all_, end + 1, {"="})
        if end is None: return
        end += 1
    if end == at + 1 or not all_[end].pair: return
    here = all_[at + 1].at, all_[end - 1].end; close = all_[end].pair; has_else = close + 1 < len(all_) and all_[close + 1].text == "else"
    both = [(here[0], "("), (here[1], ") && crate::taken::keeps(@)")] if is_or and not is_let else [(here[1], " && crate::taken::keeps(@)")]
    found.append(Site("guard", all_[at].at, both, words(at, min(close, end + 40))))
    if has_else and not is_let: found.append(Site("other", all_[close + 1].at, [(here[0], "("), (here[1], ") || !crate::taken::keeps(@)")], words(at, end) + " .. } " + words(close + 1, min(close + 40, len(all_) - 1))))


def arms(text, all_, at, found, words):
    top = behind(all_, at + 1, {"{", ";"})
    if top is None or all_[top].text != "{" or not all_[top].pair: return
    here, end, every = top + 1, all_[top].pair, []
    while here < end:
        while all_[here].text == "#" and all_[here + 1].pair: here = all_[here + 1].pair + 1
        arrow = here
        while arrow < end and all_[arrow].text != "=>": arrow = all_[arrow].pair + 1 if all_[arrow].text in OPENS and all_[arrow].kind == "mark" and all_[arrow].pair else arrow + 1
        if arrow >= end: return
        when = behind(all_, here, {"if"}); when = when if when is not None and when < arrow else None
        body = all_[arrow + 1]; last = body.pair if body.text == "{" and body.kind == "mark" and body.pair and (body.pair + 1 >= end or all_[body.pair + 1].text not in (".", "?")) else None
        if last is None: last = arrow + 1; last = next((n for n in iter_outside(all_, arrow + 1, end) if all_[n].text == ","), end) - 1
        every.append((here, when, arrow, last)); here = last + 1
        if here < end and all_[here].text == ",": here += 1
    is_all = lambda one: one[1] is None and one[2] - one[0] == 1 and all_[one[0]].kind == "word" and (all_[one[0]].text == "_" or all_[one[0]].text[0].islower() and all_[one[0]].text not in ("true", "false"))
    for n, one in enumerate(every):
        here, when, arrow, last = one
        if when is None and not any(map(is_all, every[n + 1:])): continue  # the compiler wants every case to be there
        before = all_[arrow - 1].end; puts = [(before, " if crate::taken::keeps(@)")] if when is None else [(before, " && crate::taken::keeps(@)")] if behind(all_, when + 1, {"let", "=>"}) != arrow else [(all_[when + 1].at, "("), (before, ") && crate::taken::keeps(@)")]
        found.append(Site("arm", all_[here].at, puts, words(here, last)))


def iter_outside(all_, at, end):
    while at < end: yield at; at = all_[at].pair + 1 if all_[at].kind == "mark" and all_[at].text in OPENS and all_[at].pair else at + 1


def step(text, all_, at, found, words):
    """A statement from behind the last `;`, `{` or `}` to this `;`. It has to do something: call, or write."""
    first = at - 1
    while first >= 0 and not (all_[first].kind == "mark" and all_[first].text in (";", "{", "}")):
        if all_[first].kind == "mark" and all_[first].text in (")", "]"): first = all_[first].pair if all_[first].pair is not None else -1
        elif all_[first].kind == "mark" and all_[first].text in ("(", "["): return  # `[0; 8]`
        if first < 0: return
        first -= 1
    if first >= 0 and all_[first].text == "}":  # `x = if a { b } else { c };`, or the end of the statement before it
        before = all_[first].pair; back = before - 1 if before else -1
        while back >= 0 and not (all_[back].kind == "mark" and all_[back].text in (";", "{", "}", "=>")) and before - back < 400: back -= 1
        if first + 1 < at and all_[first + 1].text in (".", "?", "else", "=", "|=") or first + 1 == at: return
    first += 1
    if first >= at or all_[first].text in NOT_A_STEP or all_[first].kind == "life" or all_[first].text in ("=>", ","): return
    inner = {all_[n].text for n in iter_outside(all_, first, at)}
    if not inner & {"(", "=", "|=", "&=", "+=", "-="} or "->" in inner or all_[first].text == "|": return
    found.append(Site("step", all_[first].at, [(all_[first].at, "if crate::taken::keeps(@) { "), (all_[at].end, " }")], words(first, at)))


RUNS = '''//! Only in the copy for the kit's report card: which check is taken out.
use crate::core::words::Needs;
use crate::lang::{Does, Outside};
use std::collections::BTreeSet;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};

const MANY: usize = @MANY@;
static SEEN: [AtomicBool; MANY] = [const { AtomicBool::new(false) }; MANY];
static ROWS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static WHAT: LazyLock<String> = LazyLock::new(|| std::env::var("HOLDS_TAKEN").unwrap_or_default());
static GONE: LazyLock<Vec<bool>> = LazyLock::new(|| {
    let mut all = vec![false; MANY];
    for one in WHAT.lines().filter_map(|one| one.parse::<usize>().ok()).filter(|one| *one < MANY) {
        all[one] = true;
    }
    all
});
static ROWS_GONE: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| WHAT.lines().filter_map(|one| one.split_once(':')).collect());
static WHERE: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("HOLDS_SEEN").ok());

/// What was proven with a check is no proof without it.
pub fn is_on() -> bool {
    !WHAT.is_empty() || WHERE.is_some()
}

fn note(what: &str) {
    if let Some(file) = &*WHERE {
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut one| one.write_all(format!("{what}\\n").as_bytes()));
    }
}

pub fn keeps(number: usize) -> bool {
    if WHERE.is_some() && !SEEN[number].load(Relaxed) && !SEEN[number].swap(true, Relaxed) {
        note(&number.to_string());
    }
    !GONE[number]
}

pub fn word(number: usize, text: &'static str) -> &'static str {
    if keeps(number) { text } else { "nobody is called like this" }
}

/// What the tables say about a function of the library, without one thing of it.
pub fn row<'a>(name: &str, one: Option<&'a Outside>) -> Option<&'a Outside> {
    static OTHER: LazyLock<Mutex<std::collections::HashMap<String, &'static Outside>>> = LazyLock::new(Default::default);
    let one = one?;
    let has = [
        ("needs", one.open.is_none() && one.needs != Needs::NOTHING), ("opens", one.open.is_some()), ("calls", one.calls_handed), ("waits", one.waits),
        ("brings", one.brings_numbers), ("keeps", one.gives_kept), ("writes", one.does == Does::Anything && !one.may_run_others()),
    ];
    if WHERE.is_some() {
        for (what, _) in has.iter().filter(|one| one.1) {
            let text = format!("{what}:{name}");
            if ROWS.lock().unwrap().insert(text.clone()) {
                note(&text);
            }
        }
    }
    let gone: Vec<&str> = ROWS_GONE.iter().filter(|(what, whose)| *whose == name && has.iter().any(|one| one.0 == *what && one.1)).map(|one| one.0).collect();
    if gone.is_empty() {
        return Some(one);
    }
    let mut all = OTHER.lock().unwrap();
    Some(*all.entry(name.to_string()).or_insert_with(|| {
        let mut new = one.clone();
        for what in gone {
            match what {
                "needs" => new.needs = Needs::NOTHING,
                "opens" => new.open = None,
                "calls" => new.calls_handed = false,
                "waits" => new.waits = false,
                "brings" => new.brings_numbers = false,
                "keeps" => new.gives_kept = false,
                _ => new.does = Does::Answers,
            }
        }
        Box::leak(Box::new(new))
    }))
}
'''


def planted(text, some):
    """The text with a switch at each of these checks: [(its number, the check)]."""
    puts = sorted(((where, order, what.replace("@", str(number))) for number, one in some for order, (where, what) in enumerate(one.puts)), key=lambda one: (one[0], one[1]))
    out, last = [], 0
    for where, _, what in puts: out += [text[last:where], what]; last = where
    return "".join(out) + text[last:]


# Where the copy has to ask as well. If one of these isn't there any more, `holds` has changed, and somebody has to look
BY_HAND = [("src/main.rs", None, "mod taken;\n"), ("src/core/program.rs", "{ self.outside.get(name) }", "{ crate::taken::row(name, self.outside.get(name)) }"),
    ("src/core/saved.rs", "pub fn open(folder: PathBuf) -> Self {\n", "pub fn open(folder: PathBuf) -> Self {\n        if crate::taken::is_on() {\n            return Saved::default();\n        }\n")]


def files_of(root):
    """{the area: its files}, without what only belongs to tests."""
    found = {}
    for area, all_ in FOLDERS.items():
        for one in all_:
            there = [one] if one.endswith(".rs") else [os.path.relpath(f"{at}/{name}", root) for at, _, names in os.walk(f"{root}/{one}") for name in names if name.endswith(".rs")]
            found.setdefault(area, []).extend(sorted(path for path in there if not TESTS.search(os.path.relpath(path, one) if path != one else os.path.basename(path)) and not TESTS.search("/" + os.path.basename(path))))
    return found


def cargo(): return ["cargo"]


def suspects(said, texts, puts):
    """Which checks does the compiler complain about? Those in the smallest place that it points at and that has any, because it likes to point at the whole function as well. If there are none, all in the same line, and if there's none in it either, the nearest ones."""
    found, lost = set(), []
    for line in said.splitlines():
        try: one = json.loads(line)
        except ValueError: continue
        one = one.get("message") or {}
        if not isinstance(one, dict) or one.get("level") != "error" or not one.get("spans"): continue
        here, spans = set(), list(one["spans"]) + [span for child in one.get("children", []) for span in child.get("spans", [])]
        for span in sorted(spans, key=lambda one: one["byte_end"] - one["byte_start"]): here = here or {number for a, b, number in puts.get(span["file_name"], []) if a < span["byte_end"] and span["byte_start"] < b}
        main = [span for span in one["spans"] if span["is_primary"] and span["file_name"] in puts]
        if not here:
            for span in main: here |= {number for a, _, number in puts[span["file_name"]] if span["line_start"] <= texts[span["file_name"]].count(b"\n", 0, a) + 1 <= span["line_end"]}
        if not here:
            for span in main: here |= {number for *_, number in sorted(puts[span["file_name"]], key=lambda put: abs(put[0] - span["byte_start"]))[:3]}
        if here: found |= here
        else: lost.append(one["message"])
    return found, lost


def plant(root, into, say):
    """The copy, built. It leaves `sites.json` beside it: every check with its number, its area, its kind, and where it stands."""
    if os.path.exists(into + "/sites.json"): raise base.Wrong(f"there's a copy in {into} already")
    shutil.copytree(root, into, symlinks=False, ignore=lambda at, names: [one for one in names if one in ("target", ".git", ".cache", ".test-tmp", "__pycache__", "dist") or one == "kit" and at.endswith("tests")], dirs_exist_ok=True); subprocess.run(["git", "init", "-q", into], check=True)
    every, texts = [], {}
    for area, files in files_of(into).items():
        for file in files:
            texts[file] = open(f"{into}/{file}", encoding="utf-8").read()
            every += [(area, file, one) for one in sites(texts[file])]
    for file, old, new in BY_HAND:
        text = texts.get(file) or open(f"{into}/{file}", encoding="utf-8").read()
        if old is None: at = re.search(r"(?m)^mod ", text).start(); text = text[:at] + new + text[at:]; open(f"{into}/{file}", "w", encoding="utf-8").write(text)
        elif text.count(old) != 1: raise base.Wrong(f"{file} doesn't have this any more, so nobody can take anything out there: {old!r}")
    open(into + "/src/taken.rs", "w").write(RUNS.replace("@MANY@", str(len(every)))); gone, lines = set(), {file: [0, *[one.end() for one in re.finditer("\n", text)]] for file, text in texts.items()}; say(f"{len(every)} checks in {len(texts)} files")
    while True:
        puts, made = {}, {}
        for file, text in texts.items():
            some = [(number, one) for number, (_, where, one) in enumerate(every) if where == file and number not in gone]; new = planted(text, some)
            for where, old, other in BY_HAND: new = new.replace(old, other) if where == file and old else new
            made[file] = new.encode(); open(f"{into}/{file}", "wb").write(made[file])
            # Where each switch stands in there now
            puts[file] = [(one.start(), one.end(), int(one[1])) for one in re.finditer(rb"(?:if |&& |\|\| !)?crate::taken::(?:keeps|word)\((\d+)[,)]", made[file])]
        ran = subprocess.run([*cargo(), "check", "--release", "--offline", "--message-format=json", "--bin", "holds"], cwd=into, capture_output=True, text=True)
        if ran.returncode == 0: break
        bad, lost = suspects(ran.stdout, made, puts)
        if not bad - gone: raise base.Wrong(f"the copy doesn't compile, and nobody knows why: {lost[:3]} {ran.stderr[-1500:]}")
        gone |= bad; say(f"the compiler refuses {len(bad)} of them, {len(gone)} in all")
    ran = subprocess.run(["./build.sh"], cwd=into, capture_output=True, text=True)
    if ran.returncode: raise base.Wrong(f"the copy can't be built: {ran.stderr[-1500:]}")
    import bisect
    found = [{"number": number, "area": area, "kind": one.kind, "file": file, "line": bisect.bisect_right(lines[file], one.at), "about": one.about} for number, (area, file, one) in enumerate(every) if number not in gone]
    json.dump(found, open(into + "/sites.json", "w"), ensure_ascii=False, indent=0); say(f"{len(found)} checks can be taken out"); return found
