//! Answers that are right, were known once, and aren't known now. Each of them has a line in `LANGUAGE.tsv` beside this file, and only for those a test takes `open` or `unsure`
//! instead of what it expects. Nobody changes what a test expects because of that.
//!
//! In a test: `let lost = Lost::of("c", "name_of_the_test");`, and then `lost.allows(function, right, today)` wherever it compared the two. `lost` has to live until the test is over:
//! then it says which lines have to go, because their answers are right again or nobody asks about them any more. So a list only gets shorter.
//!
//! The columns: the test, the function, the right answer (`kept`, `ok`, `mistake`, or `needs clock files` for one that needs exactly these), today's answer, what's lost
//! with it, and the number in `the list of known faults`. What's lost is a `proof` (nobody can rely on it any more) or an `alarm` (nobody gets warned any more). With `needs`, it's an alarm
//! if today's answer doesn't name one of them, and a proof if it only can't say any more that there are no others.
//!
//! No new line can have `broken` as the right answer. A promise that's known to be broken and then isn't any more is a fault to be repaired, and nobody gets to wave that through here.
//! `STILL_BROKEN` has room for those that came before this rule. There are none in this version.
//!
//! Rust's answers also depend on the compiler, and the public tests run with many. So a line can have a seventh column: the versions in which it's needed, such as `1.85 1.86`.
//! `Lost::with("rust", "name_of_the_test", "1.85")` reads it. With one of these, the line has to be needed. With another one of `MEASURED`, it doesn't count. Any other version lies
//! next to one or two of `MEASURED`. If one of those needs the line, nobody knows about this one, so `open` is allowed and the line needn't be needed. If none of them does, it doesn't
//! count here either. But a line that names one of `PUBLIC` counts in its versions and in no others.
//!
//! Tests in `tests/*.rs` get this with `mod lost;`. Those in `src` get it with `#[cfg(test)] #[path = "../../../tests/lost/mod.rs"] mod lost;` in `src/lang/LANGUAGE/tests.rs` or `mod.rs`,
//! at the top and not within a `mod tests { .. }`, since a path in there begins somewhere else.

use std::cell::Cell;
use std::path::Path;

const HEAD: &str = "test\tfunction\tright\ttoday\tlost\tnumber";
/// The versions of Rust with which somebody has looked at every line.
const MEASURED: [&str; 5] = ["1.85", "1.86", "1.97", "1.100", "1.101"];
/// Those that only the public tests run with. A line that names one of them has been looked at with all versions, so it counts exactly in its own.
const PUBLIC: [&str; 12] = ["1.87", "1.88", "1.89", "1.90", "1.91", "1.92", "1.93", "1.94", "1.95", "1.96", "1.98", "1.99"];

/// The test and the function of each line with `broken` that was there before nobody could add one any more. This list only gets shorter.
const STILL_BROKEN: [(&str, &str); 0] = [];

struct Line {
    test: String,
    function: String,
    right: String,
    today: String,
    /// The versions of Rust in which it's needed. None at all: it doesn't depend on that.
    with: Vec<String>,
    /// Nobody has looked whether this version needs it.
    is_free: bool,
    is_met: Cell<bool>,
}

/// What can be lost with this answer. `None`: that one was never known, so nobody has lost it.
fn lost_with(right: &str) -> Option<&'static [&'static str]> {
    match right.split(' ').collect::<Vec<_>>()[..] {
        ["kept" | "ok"] => Some(&["proof"]),
        ["mistake"] => Some(&["alarm"]),
        ["needs", ref all @ ..] if !all.is_empty() && all.iter().all(|one| !one.is_empty() && one.bytes().all(|one| one.is_ascii_lowercase())) => Some(&["proof", "alarm"]),
        _ => None,
    }
}

/// The measured versions right below and right above this one, as far as there are any.
fn next_to(version: &str) -> impl Iterator<Item = &'static str> {
    let number = |one: &str| one.strip_prefix("1.").and_then(|one| one.parse::<u32>().ok()).unwrap_or_else(|| panic!("no version of Rust: {one:?}"));
    let at = number(version);
    let below = MEASURED.into_iter().filter(move |one| number(one) < at).max_by_key(move |one| number(one));
    below.into_iter().chain(MEASURED.into_iter().filter(move |one| number(one) > at).min_by_key(move |one| number(one)))
}

fn read(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = text.lines();
    if lines.next() != Some(HEAD) {
        return Err(format!("the first line has to be {HEAD:?}"));
    }
    let mut all: Vec<Line> = vec![];
    for line in lines {
        let (test, function, right, today, lost, number, with) = match line.split('\t').collect::<Vec<_>>()[..] {
            [test, function, right, today, lost, number] => (test, function, right, today, lost, number, vec![]),
            [test, function, right, today, lost, number, with] => (test, function, right, today, lost, number, with.split(' ').map(String::from).collect()),
            _ => return Err(format!("these aren't six columns, or seven with the versions of Rust: {line:?}")),
        };
        if let Some(one) = with.iter().find(|one| !MEASURED.contains(&&***one) && !PUBLIC.contains(&&***one)) {
            return Err(format!("nobody has measured with Rust {one:?}: {line:?}"));
        }
        // Whoever believes something wrong hasn't lost an answer, and no list makes that right
        if !matches!(today, "open" | "unsure") {
            return Err(format!("today's answer can only be `open` or `unsure`: {line:?}"));
        }
        let is_old = (right, lost) == ("broken", "alarm") && STILL_BROKEN.contains(&(test, function));
        if !is_old && !lost_with(right).is_some_and(|all| all.contains(&lost)) {
            return Err(format!("`{right}` isn't an answer with which a `{lost}` gets lost: {line:?}"));
        }
        if test.is_empty() || function.is_empty() || number.is_empty() || !number.bytes().all(|one| one.is_ascii_digit()) {
            return Err(format!("a test, a function and a number in the list of known faults belong to each line: {line:?}"));
        }
        if all.iter().any(|one| (&*one.test, &*one.function) == (test, function)) {
            return Err(format!("it's in there twice: {line:?}"));
        }
        all.push(Line { test: test.into(), function: function.into(), right: right.into(), today: today.into(), with, is_free: false, is_met: Cell::new(false) });
    }
    Ok(all)
}

/// The compiler's version, such as `1.85`.
#[allow(dead_code, reason = "only Rust's own tests depend on that")]
pub fn version() -> &'static str {
    static VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let said = String::from_utf8(std::process::Command::new("rustc").arg("-V").output().unwrap().stdout).unwrap();
        said.strip_prefix("rustc ").unwrap().split('.').take(2).collect::<Vec<_>>().join(".")
    });
    &VERSION
}

/// The lines of one test.
pub struct Lost(Vec<Line>);

impl Lost {
    pub fn of(language: &str, test: &str) -> Lost {
        // Tests run in the folder of `Cargo.toml`. Whoever has lost nothing has no list
        let file = Path::new("tests/lost").join(format!("{language}.tsv"));
        let text = if file.exists() { std::fs::read_to_string(&file).unwrap() } else { HEAD.into() };
        Lost::in_text(&text, test).unwrap_or_else(|why| panic!("{}: {why}", file.display()))
    }

    /// The same for answers that depend on the version of Rust, such as `1.85`.
    #[allow(dead_code, reason = "only Rust's own tests depend on that")]
    pub fn with(language: &str, test: &str, version: &str) -> Lost {
        Lost::of(language, test).in_version(version)
    }

    fn in_version(mut self, version: &str) -> Lost {
        let mut all = std::mem::take(&mut self.0);
        let is_exact = |one: &Line| MEASURED.contains(&version) || one.with.iter().any(|one| PUBLIC.contains(&&**one));
        let is_in = |one: &Line, version: &str| one.with.iter().any(|one| one == version);
        all.iter_mut().for_each(|one| one.is_free = !is_exact(one) && next_to(version).any(|version| is_in(one, version)));
        all.retain(|one| one.with.is_empty() || one.is_free || is_in(one, version));
        Lost(all)
    }

    fn in_text(text: &str, test: &str) -> Result<Lost, String> {
        Ok(Lost(read(text)?.into_iter().filter(|one| one.test == test).collect()))
    }

    /// Is this the right answer, or one of which everybody knows that it's lost?
    pub fn allows(&self, function: &str, right: &str, today: &str) -> bool {
        let line = self.0.iter().find(|one| (&*one.function, &*one.right, &*one.today) == (function, right, today));
        line.inspect(|one| one.is_met.set(true)).is_some() || right == today
    }

    /// How many lost answers it has let through so far, for tests that count.
    #[allow(dead_code, reason = "not every test program counts")]
    pub fn met(&self) -> usize {
        self.0.iter().filter(|one| one.is_met.get()).count()
    }
}

impl Drop for Lost {
    fn drop(&mut self) {
        let left: Vec<&str> = self.0.iter().filter(|one| !one.is_met.get() && !one.is_free).map(|one| &*one.function).collect();
        // A test that has failed already says why itself
        assert!(left.is_empty() || std::thread::panicking(), "these answers are right again, or nobody asks about them any more, so their lines in tests/lost have to go: {left:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_the_wrong_way_round_is_refused() {
        let line = |right: &str, today: &str, lost: &str| read(&format!("{HEAD}\na_test\tf\t{right}\t{today}\t{lost}\t75\n")).is_ok();
        for (right, lost) in [("kept", "proof"), ("ok", "proof"), ("mistake", "alarm"), ("needs threads waits", "proof"), ("needs clock", "alarm")] {
            assert!(line(right, "open", lost) && line(right, "unsure", lost), "{right}");
            // Whatever's right: a wrong promise and a wrong alarm are no lost answers
            for today in ["kept", "ok", "broken", "mistake", "needs", "needs clock", "Open", ""] {
                assert!(!line(right, today, lost), "{right} {today}");
            }
        }
        for (right, lost) in [("open", "proof"), ("unsure", "alarm"), ("", "proof"), ("needs", "proof"), ("needs ", "proof"), ("kept", "alarm"), ("broken", "alarm"), ("broken", "proof"), ("kept", ""), ("needs clock", "-")] {
            assert!(!line(right, "open", lost), "{right} {lost}");
        }
        // Only what was there before, and only as that
        let old = |test: &str, function: &str, today: &str, lost: &str| read(&format!("{HEAD}\n{test}\t{function}\tbroken\t{today}\t{lost}\t100\n")).is_ok();
        for (test, function) in STILL_BROKEN {
            assert!(old(test, function, "open", "alarm"));
            assert!(!old(test, function, "kept", "alarm") && !old(test, function, "open", "proof") && !old(test, "f", "open", "alarm") && !old("a_test", function, "open", "alarm"));
        }
        let good = "a_test\tf\tkept\topen\tproof\t75\n";
        for text in [String::new(), good.into(), format!("{HEAD}\na_test\tf\tkept\topen\tproof\n"), format!("{HEAD}\na_test\tf\tkept\topen\tproof\tlater\n"), format!("{HEAD}\n{good}{good}"), format!("{HEAD}\n\n")] {
            assert!(read(&text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_line_goes_once_its_answer_is_right() {
        let text = format!("{HEAD}\na_test\tf\tkept\topen\tproof\t75\nother\tg\tkept\topen\tproof\t75\n");
        // What it says, how many it has counted, and whether the test may end there
        let asks = |function: &str, right: &str, today: &str| {
            let lost = Lost::in_text(&text, "a_test").unwrap();
            let (is_allowed, met) = (lost.allows(function, right, today), lost.met());
            (is_allowed, met, std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || drop(lost))).is_ok())
        };
        assert_eq!(asks("f", "kept", "open"), (true, 1, true));
        // It's right again, nobody has asked about it, and it's another wrong one than the one that everybody knows
        assert_eq!(asks("f", "kept", "kept"), (true, 0, false));
        assert_eq!(asks("h", "kept", "kept"), (true, 0, false));
        assert_eq!(asks("f", "kept", "broken"), (false, 0, false));
        assert_eq!(asks("f", "broken", "open"), (false, 0, false));
        // The line of another test doesn't count
        assert_eq!(asks("g", "kept", "open"), (false, 0, false));
    }

    #[test]
    fn a_line_counts_in_its_versions() {
        // Whether `open` and `kept` are allowed there, and whether the test may end if the answer is right again
        let asks_with = |with: &str, version: &str| {
            let text = format!("{HEAD}\na_test\tf\tkept\topen\tproof\t75\t{with}\n");
            let is_fine = |today: &str| {
                let lost = Lost::in_text(&text, "a_test").unwrap().in_version(version);
                let is_allowed = lost.allows("f", "kept", today);
                let may_end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || drop(lost))).is_ok();
                is_allowed && may_end
            };
            (is_fine("open"), is_fine("kept"), is_fine("broken"))
        };
        let asks = |version: &str| asks_with("1.85 1.86", version);
        assert_eq!(asks("1.85"), (true, false, false));
        assert_eq!(asks("1.97"), (false, true, false));
        assert_eq!(asks("1.90"), (true, true, false));
        // Nobody has measured these, but neither of the two next to them needs the line
        for (with, version) in [("1.85 1.86", "1.98"), ("1.85 1.86", "1.99"), ("1.85 1.86", "1.102"), ("1.85", "1.87"), ("1.100 1.101", "1.96")] {
            assert_eq!(asks_with(with, version), (false, true, false), "{with}: {version}");
        }
        for (with, version) in [("1.85 1.86", "1.96"), ("1.97 1.100 1.101", "1.87"), ("1.100 1.101", "1.99"), ("1.85 1.101", "1.102"), ("1.85", "1.84")] {
            assert_eq!(asks_with(with, version), (true, true, false), "{with}: {version}");
        }
        // One with a version of the public tests is exact everywhere
        for (version, wanted) in [("1.90", (true, false, false)), ("1.91", (true, false, false)), ("1.89", (false, true, false)), ("1.97", (false, true, false)), ("1.102", (false, true, false))] {
            assert_eq!(asks_with("1.90 1.91", version), wanted, "{version}");
        }
        for with in ["1.84", "1.102", "1.8", "", "1.85  1.86", "1.85.0"] {
            assert!(read(&format!("{HEAD}\na_test\tf\tkept\topen\tproof\t75\t{with}\n")).is_err(), "{with}");
        }
    }

    /// A line for a test that never looks into the list would stay for ever.
    #[test]
    fn every_line_belongs_to_a_test() {
        let (mut sources, mut folders) = (String::new(), vec![Path::new("src").to_path_buf(), Path::new("tests").to_path_buf()]);
        while let Some(folder) = folders.pop() {
            for one in std::fs::read_dir(&folder).unwrap().map(|one| one.unwrap().path()) {
                // Beside the tests there are many programs to ask about, and no tests in them
                if one.is_dir() && folder.starts_with("src") {
                    folders.push(one);
                } else if one.extension().is_some_and(|one| one == "rs") {
                    sources += &std::fs::read_to_string(&one).unwrap();
                }
            }
        }
        let mut broken = vec![];
        for file in std::fs::read_dir("tests/lost").unwrap().map(|one| one.unwrap().path()).filter(|one| one.extension().is_some_and(|one| one == "tsv")) {
            let language = file.file_stem().unwrap().to_str().unwrap();
            let all = read(&std::fs::read_to_string(&file).unwrap()).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
            for one in all {
                broken.extend((one.right == "broken").then(|| (one.test.clone(), one.function.clone())));
                let (is_there, looks) = (format!("fn {}(", one.test), [format!("Lost::of(\"{language}\", \"{}\")", one.test), format!("Lost::with(\"{language}\", \"{}\",", one.test)]);
                // Without a version, its column says nothing
                assert!(sources.contains(&is_there) && looks.iter().skip(usize::from(!one.with.is_empty())).any(|one| sources.contains(one)), "{}: no test {} looks into it", file.display(), one.test);
            }
        }
        assert!(STILL_BROKEN.iter().all(|old| broken.iter().any(|one| (&*one.0, &*one.1) == *old)), "a line with `broken` has gone, so it goes from STILL_BROKEN as well");
    }
}
