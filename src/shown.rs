//! The answers as text for people. Programs get one JSON object per line, and this is made from exactly those lines, so the two never say different things.

use serde_json::Value;
use std::collections::BTreeMap;

pub const HELP: &str = concat!("holds ", env!("CARGO_PKG_VERSION"), ": checks the `holds:` comments in your code. Experimental, for Rust on Linux, with C and F# as a preview.

  holds check                  check the lines of the whole project that you're in, and show which are wrong or open
  holds check FILE...          only these files, or everything below a folder
  holds check --all            also show what's fine, and what each function uses
  holds check --json           one JSON object per line, for editors and agents
  holds serve PROJECT          stay in memory and answer on standard input and output
  holds get-prover             fetch the prover Z3, if this was installed without it

In a terminal you get text, and other programs get JSON lines, unless you say --text or --json.

In your code:
  // holds: uses nothing              the function below touches nothing outside of itself
  // holds: uses files, clock         it may use these and nothing else
  // holds: gives 1..=12              what it returns
  month: u8 /* holds: 1..=12 */       which values may come in

The words: files folder network clock random waits threads programs prints keyboard terminal arguments environment user computer process exit open
Answers also show the kind, such as `files(read)`. You can't write that into a `holds:` line yet.

It ends with 0 if everything holds, 1 if something is wrong, 2 if something is open, 3 if it can't check. If there are several: 3, then 1, then 2.");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mark {
    Fine,
    Wrong,
    Open,
    Info,
}

pub struct Shown {
    is_all: bool,
    is_colored: bool,
    files: BTreeMap<String, Vec<(u64, Mark, String)>>,
    /// How many functions have a good answer that takes something for granted.
    assuming: usize,
}

impl Shown {
    pub fn new(is_all: bool, is_colored: bool) -> Self {
        Shown { is_all, is_colored, files: BTreeMap::new(), assuming: 0 }
    }

    /// Takes one line of the answers.
    pub fn add(&mut self, line: &str) {
        let Ok(one) = serde_json::from_str::<Value>(line) else { return self.say("", 0, Mark::Wrong, format!("nobody can read this answer: {line}")) };
        let text = |one: &Value, key: &str| one[key].as_str().map(str::to_string);
        let (mut file, first) = (text(&one, "file").unwrap_or_default(), one["first"].as_u64().unwrap_or(0));
        if let Some(project) = text(&one, "project") {
            let here = std::env::current_dir().unwrap_or_default();
            let project = std::path::Path::new(&project);
            file = project.strip_prefix(here).unwrap_or(project).join(file).display().to_string();
        }
        let verdict = |one: &Value| match one["verdict"].as_str() {
            Some("ok") => Mark::Fine,
            Some("unsure") => Mark::Open,
            _ => Mark::Wrong,
        };
        let Some(name) = text(&one, "function") else {
            let line = one["line"].as_u64().unwrap_or(0);
            if let Some(note) = text(&one, "note") {
                return self.say(&file, line, Mark::Info, note);
            }
            let who = text(&one, "name").map(|one| one + " ").unwrap_or_default();
            let what = text(&one, "error").unwrap_or_else(|| who + &text(&one, "what").unwrap_or_default());
            return self.say(&file, line, verdict(&one), what);
        };
        let needs: Vec<&str> = one["needs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(uses).collect();
        let kinds: Vec<&str> = one["kinds"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let (needs, open) = (needs.join(", ") + &if kinds.is_empty() { String::new() } else { format!(" ({})", kinds.join(", ")) }, text(&one, "open"));
        match one["promise"].as_str() {
            Some("kept") => self.say(&file, first, Mark::Fine, format!("{name} keeps its promise")),
            Some("broken") => self.say(&file, first, Mark::Wrong, format!("{name} breaks its promise: it {needs}")),
            Some(_) => {
                // What its line doesn't allow comes first: that may well be a broken promise
                let (why, known) = (text(&one, "why"), (!needs.is_empty()).then(|| format!("known so far: {needs}. There may be more")));
                let (is_both, mut all) = (why.is_some(), vec![]);
                all.extend(why);
                all.extend(open.as_ref().map(|open| if is_both { format!("besides, it's open: {open}") } else { open.clone() }));
                all.extend(known.filter(|_| open.is_some()));
                self.say(&file, first, Mark::Open, format!("{name}: nobody can say whether it keeps its promise: {}", all.join("\n")));
            }
            None => {}
        }
        for each in one["types"].as_array().into_iter().flatten() {
            let (what, mark) = (text(each, "what").unwrap_or_default(), verdict(each));
            let more = match mark {
                Mark::Wrong => match text(each, "at").as_deref() {
                    None | Some("whatever it gets") => ": that doesn't fit, always".into(),
                    Some(at) => format!(": that doesn't fit, for example with {at}"),
                },
                Mark::Open => format!(": not proved, {}", text(each, "why").unwrap_or_default()),
                _ => String::new(),
            };
            self.say(&file, each["line"].as_u64().unwrap_or(first), mark, format!("{name} {what}{more}"));
        }
        if self.is_all {
            let needs = match (needs.is_empty(), &open) {
                (false, _) => needs,
                (true, Some(_)) => "nothing that's known".into(),
                (true, None) => "uses nothing".into(),
            };
            self.say(&file, first, Mark::Info, format!("{name}: {needs}{}", open.map(|why| format!(", and it's open: {why}")).unwrap_or_default()));
        }
        if let Some(assumes) = text(&one, "assumes") {
            let is_fine = |one: &Value| verdict(one) == Mark::Fine;
            self.assuming += (one["promise"] == "kept" || one["types"].as_array().is_some_and(|all| all.iter().any(is_fine))) as usize;
            if self.is_all {
                self.say(&file, first, Mark::Info, format!("{name}: all of that only if {assumes}"));
            }
        }
    }

    /// The only way into the text. A name or a message can have anything in it, also line breaks and orders for the terminal, and it must not look like an answer.
    fn say(&mut self, file: &str, line: u64, mark: Mark, what: String) {
        // A compiler's message may well have several lines. Each of them shows that it's no answer of its own
        let what: Vec<String> = what.lines().map(for_people).collect();
        self.files.entry(for_people(file)).or_default().push((line, mark, what.join("\n         | ")));
    }

    /// Everything, sorted by files and lines. `number` is how the program is going to end.
    pub fn text(&mut self, number: i32) -> String {
        let paint = |code: &str, one: &str| if self.is_colored { format!("\x1b[{code}m{one}\x1b[0m") } else { one.to_string() };
        let mut said = String::new();
        let count = |mark: Mark| self.files.values().flatten().filter(|one| one.1 == mark).count();
        let (fine, wrong, open) = (count(Mark::Fine), count(Mark::Wrong), count(Mark::Open));
        for (file, all) in &mut self.files {
            all.sort_by_key(|one| one.0);
            let mut shown = all.iter().filter(|one| self.is_all || one.1 != Mark::Fine).peekable();
            if shown.peek().is_none() {
                continue;
            }
            said += &format!("{}\n", paint("1", if file.is_empty() { "holds" } else { file }));
            for (line, mark, what) in shown {
                let mark = match mark {
                    Mark::Fine => paint("32", "ok     "),
                    Mark::Wrong => paint("31", "WRONG  "),
                    Mark::Open => paint("33", "open   "),
                    Mark::Info => "       ".into(),
                };
                let line = if *line > 0 { format!("line {line}: ") } else { String::new() };
                said += &format!("  {mark}{line}{what}\n");
            }
            said.push('\n');
        }
        match fine + wrong + open {
            0 if number == 0 => said += "No `holds:` comments in these files. `holds --help` shows how to write one, and `--all` what each function uses.\n",
            0 => {}
            all => said += &format!("{all} {} checked: {fine} ok, {wrong} wrong, {open} open\n", if all == 1 { "thing" } else { "things" }),
        }
        match self.assuming {
            _ if self.is_all => {}
            0 => {}
            1 => said += "1 function is only ok if something holds that nobody checks: `holds check --all` says what\n",
            many => said += &format!("{many} functions are only ok if something holds that nobody checks: `holds check --all` says what\n"),
        }
        said
    }
}

/// The same text, without anything that a terminal would do instead of showing it. That includes what turns the direction of the letters around.
pub fn for_people(text: &str) -> String {
    let is_odd = |one: char| one.is_control() || matches!(one, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{61c}');
    text.chars().map(|one| if is_odd(one) { one.escape_default().to_string() } else { one.to_string() }).collect()
}

fn uses(word: &str) -> &str {
    match word {
        "prints" | "waits" => word,
        "files" => "uses files",
        "network" => "uses the network",
        "clock" => "asks for the time",
        "random" => "uses random numbers",
        "environment" => "reads environment variables",
        "folder" => "asks for the current folder",
        "programs" => "starts programs",
        "arguments" => "reads the program's arguments",
        "user" => "asks who the user is",
        "threads" => "starts threads",
        "computer" => "asks about the computer",
        "terminal" => "uses the terminal",
        "keyboard" => "reads the keyboard",
        "process" => "changes something for the whole process",
        "exit" => "ends the program",
        "open" => "works with something that somebody else has opened",
        _ => word,
    }
}

#[test]
fn every_word_has_a_text() {
    let words = crate::core::words::Needs::ALL;
    assert_eq!(words.words().filter(|one| uses(one) == *one).collect::<Vec<_>>(), ["prints", "waits"]);
    // And the help names all of them
    let named: Vec<&str> = HELP.lines().find_map(|one| one.strip_prefix("The words: ")).expect("a line with the words").split(' ').collect();
    assert_eq!((named.len(), words.words().filter(|one| !named.contains(one)).count()), (words.words().count(), 0));
}

#[test]
fn answers_as_text() {
    let mut shown = Shown::new(false, false);
    for line in [
        r#"{"file": "a.rs", "function": "greet", "first": 7, "last": 9, "needs": ["prints", "files"], "open": null, "promise": "broken"}"#,
        r#"{"file": "a.rs", "function": "price", "first": 2, "last": 4, "needs": [], "open": null, "promise": "kept", "types": [{"line": 3, "what": "calls days", "verdict": "mistake", "at": "x = 0"}]}"#,
        r#"{"file": "a.rs", "function": null, "name": "ALL", "line": 5, "what": "calls days", "verdict": "unsure", "why": "w", "error": "ALL calls days, and nobody knows"}"#,
        r#"{"file": "a.rs", "function": null, "line": 1, "error": "no such word"}"#,
        r#"{"file": "b.c", "function": "first", "first": 1, "last": 1, "needs": [], "open": null, "promise": "kept", "assumes": "p points to something valid wherever it's followed"}"#,
        r#"{"file": "b.c", "function": "second", "first": 3, "last": 3, "needs": [], "open": null, "types": [{"line": 3, "what": "gives 1..=3", "verdict": "unsure", "why": "w"}], "assumes": "p points to something valid wherever it's followed"}"#,
        "torn",
    ] {
        shown.add(line);
    }
    let text = "holds\n  WRONG  nobody can read this answer: torn\n\na.rs\n  WRONG  line 1: no such word\n  WRONG  line 3: price calls days: that doesn't fit, for example with x = 0\n  open   line 5: ALL calls days, and nobody knows\n  WRONG  line 7: greet breaks its promise: it prints, uses files\n\nb.c\n  open   line 3: second gives 1..=3: not proved, w\n\n8 things checked: 2 ok, 4 wrong, 2 open\n1 function is only ok if something holds that nobody checks: `holds check --all` says what\n";
    assert_eq!(shown.text(1), text);
    assert_eq!(Shown::new(false, false).text(3), "");
    // What speaks against a promise comes before the place where nobody knows more, and what's known behind it
    let mut shown = Shown::new(false, false);
    shown.add(r#"{"file": "a.rs", "function": "reads", "first": 8, "last": 8, "needs": ["environment", "files"], "open": "calls something", "promise": "open", "why": "it may get to something that needs environment"}"#);
    shown.add(r#"{"file": "a.rs", "function": "walks", "first": 9, "last": 9, "needs": ["files"], "open": "calls something", "promise": "open"}"#);
    shown.add(r#"{"file": "a.rs", "function": "adds", "first": 10, "last": 10, "needs": [], "open": "calls something", "promise": "open"}"#);
    shown.add(r#"{"file": "a.rs", "function": "names", "first": 11, "last": 11, "needs": ["files"], "open": null, "promise": "open", "why": "it names something that needs files"}"#);
    let text = "a.rs\n  open   line 8: reads: nobody can say whether it keeps its promise: it may get to something that needs environment\n         | besides, it's open: calls something\n         | known so far: reads environment variables, uses files. There may be more\n  open   line 9: walks: nobody can say whether it keeps its promise: calls something\n         | known so far: uses files. There may be more\n  open   line 10: adds: nobody can say whether it keeps its promise: calls something\n  open   line 11: names: nobody can say whether it keeps its promise: it names something that needs files\n\n4 things checked: 0 ok, 0 wrong, 4 open\n";
    assert_eq!(shown.text(2), text);
    // What a list knows more exactly stands behind it
    let mut shown = Shown::new(true, false);
    shown.add(r#"{"file": "a.c", "function": "sets", "first": 2, "last": 2, "needs": ["prints", "process"], "kinds": ["environment(change)", "prints"], "open": null, "promise": "broken"}"#);
    let text = shown.text(1);
    assert!(text.contains("sets breaks its promise: it ") && text.contains(" (environment(change), prints)\n"), "{text}");
    // Names and messages can have anything in them
    let mut shown = Shown::new(false, false);
    shown.add(r#"{"file": "x\n  ok     line 3: fine \u001b[2J.rs", "function": null, "line": 1, "error": "odd\n  ok     line 4: fine\u202e \u009b2J"}"#);
    assert_eq!(shown.text(3).lines().take(3).collect::<Vec<_>>(), [r"x\n  ok     line 3: fine \u{1b}[2J.rs", "  WRONG  line 1: odd", r"         |   ok     line 4: fine\u{202e} \u{9b}2J"]);
    let mut shown = Shown::new(true, false);
    shown.add(r#"{"file": "b.c", "function": "first", "first": 1, "last": 1, "needs": [], "open": null, "promise": "kept", "assumes": "p points to something valid"}"#);
    assert_eq!(shown.text(0), "b.c\n  ok     line 1: first keeps its promise\n         line 1: first: uses nothing\n         line 1: first: all of that only if p points to something valid\n\n1 thing checked: 1 ok, 0 wrong, 0 open\n");
}
