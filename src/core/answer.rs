//! One answer for each function, and how it's written.

use super::ask::Verdict;
use super::words::Needs;
use super::look::{Loose, Trouble};

#[derive(Clone, Debug)]
pub struct Question {
    pub line: u32,
    pub what: String,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub file: String,
    pub function: String,
    pub first: u32,
    pub last: u32,
    /// It's about a constant, and there's no function to say something about.
    pub is_value: bool,
    pub needs: Needs,
    pub open: Option<String>,
    /// What stands behind `uses`.
    pub allowed: Option<Needs>,
    /// Does it really get to something that its line doesn't allow? Only asked if it calls such a thing.
    pub breaks: Option<Verdict>,
    pub types: Vec<Question>,
    /// What its answers take for granted, because nobody checks it: `p points to something valid wherever it's followed`.
    pub points: Option<String>,
    /// The same for something that the project shows to others: `nobody outside changes what's in table`. Also what's below this function relies on that.
    pub assumes: Vec<String>,
    /// Something about it takes longer, and it isn't said before that's known, too.
    pub is_missing: bool,
}

/// Exit numbers of `check`: what somebody has to do now.
pub const FINE: i32 = 0;
pub const WRONG: i32 = 1;
pub const OPEN: i32 = 2;
pub const BROKEN: i32 = 3;

impl Answer {
    pub fn promise(&self) -> Option<&'static str> {
        self.allowed?;
        let is_broken = matches!(self.breaks, Some(Verdict::Mistake(_)));
        Some(if is_broken { "broken" } else if self.not_allowed(self.needs) != Needs::NOTHING || self.open.is_some() { "open" } else { "kept" })
    }

    /// Which of these does its line leave out? Nothing if there's no line.
    pub fn not_allowed(&self, needs: Needs) -> Needs {
        let Some(allowed) = self.allowed else { return Needs::NOTHING };
        // Whoever may use files may also use what is open already
        needs.without(allowed).without(if allowed.meets(Needs::OPENS) { Needs::OPEN } else { Needs::NOTHING })
    }

    /// What speaks against its promise, as far as anybody can say: something in there needs what its line doesn't allow. That has to be said whether it's `open` besides or not.
    fn why_open(&self) -> Option<String> {
        let words: Vec<&str> = self.not_allowed(self.needs).words().collect();
        if words.is_empty() || self.promise() != Some("open") {
            return None;
        }
        let why = match &self.breaks {
            Some(Verdict::Unsure(why)) => format!("it may get to something that needs {}, but no input shows that: {why}", words.join(", ")),
            _ => format!("it names something that needs {}", words.join(", ")),
        };
        Some(why)
    }

    /// The same function in another build of the same code, or made for other types: whatever is worse counts.
    pub fn merge(&mut self, other: Answer) {
        self.needs |= other.needs;
        self.open = self.open.take().or(other.open);
        self.allowed = self.allowed.or(other.allowed);
        match (&mut self.breaks, other.breaks) {
            (Some(one), Some(other)) => one.and(other),
            (one, other) => *one = one.take().or(other),
        }
        self.is_missing |= other.is_missing;
        self.points = self.points.take().or(other.points);
        self.assumes.extend(other.assumes);
        self.assumes.sort();
        self.assumes.dedup();
        other.types.into_iter().for_each(|one| self.add(one));
    }

    /// The same function in another build, which does some things differently. What comes out differently there says which build that is.
    pub fn merge_build(&mut self, mut other: Answer, build: &str) {
        for new in &mut other.types {
            let old = self.types.iter().find(|one| (one.line, &one.what) == (new.line, &new.what));
            if old.is_none_or(|old| std::mem::discriminant(&old.verdict) != std::mem::discriminant(&new.verdict)) {
                new.what += &format!(" ({build})");
            }
        }
        self.merge(other);
    }

    /// Never two answers for the same question: the worse one counts.
    pub fn add(&mut self, new: Question) {
        match self.types.iter_mut().find(|one| (one.line, &one.what) == (new.line, &new.what)) {
            Some(one) => one.verdict.and(new.verdict),
            None => self.types.push(new),
        }
    }

    pub fn exit_number(&self) -> i32 {
        let is = |test: fn(&Verdict) -> bool| self.types.iter().any(|one| test(&one.verdict));
        match self.promise() {
            Some("broken") => WRONG,
            _ if is(|one| matches!(one, Verdict::Mistake(_))) => WRONG,
            Some("open") => OPEN,
            None | Some("kept") if self.types.iter().all(|one| one.verdict == Verdict::Ok) => FINE,
            _ => OPEN,
        }
    }

    pub fn lines(&self) -> Vec<String> {
        if self.is_value { self.types.iter().map(|one| value_json(&self.file, Some(&self.function), one)).collect() } else { vec![self.json()] }
    }

    fn json(&self) -> String {
        let needs: Vec<String> = self.needs.words().map(text).collect();
        let open = self.open.as_deref().map_or("null".into(), text);
        // Only if a list has said something about them. A word in there without a kind: nobody knows which one
        let kinds: Vec<String> = self.needs.kinds().into_iter().map(text).collect();
        let kinds = if kinds.is_empty() { String::new() } else { format!(r#", "kinds": [{}]"#, kinds.join(", ")) };
        let mut said = format!(
            r#"{{"file": {}, "function": {}, "first": {}, "last": {}, "needs": [{}]{kinds}, "open": {open}"#,
            text(&self.file), text(&self.function), self.first, self.last, needs.join(", ")
        );
        if let Some(promise) = self.promise() {
            said += &format!(r#", "promise": "{promise}""#);
        }
        if let Some(why) = self.why_open() {
            said += &format!(r#", "why": {}"#, text(&why));
        }
        if !self.types.is_empty() {
            let each: Vec<String> = self.types.iter().map(|one| format!("{{{}}}", one.json())).collect();
            said += &format!(r#", "types": [{}]"#, each.join(", "));
        }
        // A function without any line promises nothing about what it's handed
        let points = self.points.iter().filter(|_| !self.types.is_empty() || self.allowed.is_some());
        let assumes: Vec<&str> = points.chain(&self.assumes).map(|one| &**one).collect();
        if !assumes.is_empty() {
            said += &format!(r#", "assumes": {}"#, text(&assumes.join(", and ")));
        }
        said + "}"
    }
}

impl Question {
    fn json(&self) -> String {
        let (verdict, more) = match &self.verdict {
            Verdict::Ok => ("ok", String::new()),
            Verdict::Unsure(why) => ("unsure", format!(r#", "why": {}"#, text(why))),
            Verdict::Mistake(at) => ("mistake", format!(r#", "at": {}"#, text(at))),
        };
        format!(r#""line": {}, "what": {}, "verdict": "{verdict}"{more}"#, self.line, text(&self.what))
    }
}

#[test]
fn what_speaks_against_a_promise_is_said_next_to_open() {
    let of = |word: &str| Needs::word(word).unwrap();
    let why = |needs, open: bool, breaks: Option<Verdict>| {
        let one = Answer { needs, allowed: Some(of("files")), open: open.then(|| "calls something".into()), breaks, ..Answer::default() };
        let line: serde_json::Value = serde_json::from_str(&one.json()).unwrap();
        (one.promise().unwrap(), line["open"].as_str().map(String::from), line["why"].as_str().map(String::from))
    };
    let (both, files) = (of("files") | of("environment"), of("files"));
    let (open, unsure) = (Some("calls something".to_string()), || Some(Verdict::Unsure("w".into())));
    let said = Some("it may get to something that needs environment, but no input shows that: w".to_string());
    assert_eq!(why(both, true, unsure()), ("open", open.clone(), said.clone()));
    assert_eq!(why(both, false, unsure()), ("open", None, said));
    assert_eq!(why(both, true, None), ("open", open.clone(), Some("it names something that needs environment".into())));
    // Nothing that it needs is forbidden, or it's sure already
    assert_eq!(why(files, true, None), ("open", open.clone(), None));
    assert_eq!(why(both, true, Some(Verdict::Mistake("x = 0".into()))), ("broken", open, None));
}

/// A list knows more than today's words. That's shown beside them, and decides nothing.
#[test]
fn kinds_are_shown_and_decide_nothing() {
    let word = |one: &str| Needs::word(one).unwrap();
    let change = Needs::kind("environment(change)", word("process")).unwrap();
    let said = |needs, allowed: &str| {
        let one = Answer { needs, allowed: Some(word(allowed)), ..Answer::default() };
        let line: serde_json::Value = serde_json::from_str(&one.json()).unwrap();
        (line["needs"].to_string(), line.get("kinds").map(|one| one.to_string()), one.promise().unwrap(), one.exit_number())
    };
    assert_eq!(said(word("process"), "process"), (r#"["process"]"#.into(), None, "kept", FINE));
    assert_eq!(said(change, "process"), (r#"["process"]"#.into(), Some(r#"["environment(change)"]"#.into()), "kept", FINE));
    // `uses environment` means today what it has always meant, and doesn't allow that
    assert_eq!(said(change, "environment"), (r#"["process"]"#.into(), Some(r#"["environment(change)"]"#.into()), "open", OPEN));
    assert_eq!(said(change | word("files"), "process").1, Some(r#"["environment(change)","files"]"#.into()));
    // A handle is today's `open`, and whoever may use files may have one
    assert_eq!(said(Needs::kind("handle(read)", Needs::OPEN).unwrap(), "files").2, "kept");
}

/// For what's kept until the next call.
pub fn verdict_json(one: &Verdict) -> serde_json::Value {
    match one {
        Verdict::Ok => serde_json::json!(true),
        Verdict::Unsure(why) => serde_json::json!([&**why]),
        Verdict::Mistake(at) => serde_json::json!(at),
    }
}

pub fn verdict_from(one: &serde_json::Value) -> Option<Verdict> {
    match one {
        serde_json::Value::Bool(true) => Some(Verdict::Ok),
        serde_json::Value::Array(why) => Some(Verdict::Unsure(why.first()?.as_str()?.into())),
        serde_json::Value::String(at) => Some(Verdict::Mistake(at.clone())),
        // any other: none of ours, so there's no verdict
        _ => None,
    }
}

/// A line about a value that belongs to no function.
pub fn loose_json(one: &Loose) -> String {
    value_json(&one.file, one.name.as_deref(), &Question { line: one.line, what: one.what.clone(), verdict: Verdict::Unsure(one.why.clone()) })
}

/// If it isn't fine, that comes as an error, because there's no function that could say it.
fn value_json(file: &str, name: Option<&str>, one: &Question) -> String {
    let (key, who) = name.map_or(Default::default(), |one| (format!(r#", "name": {}"#, text(one)), format!("{one} ")));
    let error = match &one.verdict {
        Verdict::Ok => None,
        Verdict::Unsure(why) => Some(format!("{who}{}, and nobody knows whether that's fine: {why}", one.what)),
        Verdict::Mistake(_) => Some(format!("{who}{} with something that doesn't fit", one.what)),
    };
    let error = error.map_or(String::new(), |one| format!(r#", "error": {}"#, text(&one)));
    format!(r#"{{"file": {}, "function": null{key}, {}{error}}}"#, text(file), one.json())
}

/// A line that can't be read as people mean it, or code that doesn't compile.
pub fn trouble_json(one: &Trouble) -> String {
    let line = if one.line > 0 { format!(r#""line": {}, "#, one.line) } else { String::new() };
    format!(r#"{{"file": {}, "function": null, {line}"{}": {}}}"#, text(&one.file), if one.is_note { "note" } else { "error" }, text(&one.what))
}

pub fn text(one: &str) -> String {
    serde_json::to_string(one).unwrap_or_default()
}
