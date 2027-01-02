//! Lists that say what each function of a runtime needs: `setenv` changes the environment. Each one is about exactly one version of one runtime, and it's made by `tests/lists/make.py` out of a store that somebody has
//! gone through. **A list answers one question only: what does this function need, with everything below it?** It says nothing about what it writes, keeps or gives, so wherever only a list knows a function, the worst
//! counts for all of that (`Line::outside`).
//!
//! **Another version's list is never used.** Without the right one, everything is as if there were no lists.
//!
//! The form, one line for each function, with a tab between the columns:
//!
//! ```text
//! # holds list 1
//! # runtime  C  glibc  2.39
//! # today  environment(change)  process       the word that this language has for that kind until now, where it could be several ones
//! # left out  544  old, nobody can link it     so many functions of the store have no line, and this is why
//! setenv  environment(change)                 what it needs. `-`: nothing. `open`: more than that, and nobody can say what
//! qsort  -  4                                 and which of its inputs it calls, from 1 on. 0: the object that it belongs to. -1: one of them, and nobody can say which
//! tcsetattr  terminal(change) waits(others)
//!   2  -  = 0  terminal(change)               by argument: which input, only if that holds as well, a test, and what it needs then
//!   2  -  *  terminal(change) waits(others)   `*`: somebody knows what it is, and no other line of its group fits
//!   2  -  ?  terminal(change) waits(others)   `?`: nobody knows it, so that's all that it could be
//!                                             `? enough`: that's what counts then, although one of the others needs more. A handle that nobody knows is `handle(..)`, whatever is behind it, and who made the store
//!                                             has a reason for the few others
//! # end  3083                                 so many functions, so nobody reads half a list
//! ```

use super::{Calls, Outside};
use crate::core::words::Needs;
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

/// Of one version of one runtime.
pub struct List {
    /// The language, whose runtime it is, and the version: `C`, `glibc`, `2.39`.
    runtime: [&'static str; 3],
    /// What's written for each function behind its name, and the lines by argument below it. They only get read if somebody asks for them.
    functions: FxHashMap<&'static str, (&'static str, &'static str)>,
    today: FxHashMap<&'static str, Needs>,
}

/// What a list says about one function.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub needs: Needs,
    /// It may need more, and this is why nobody can say what.
    pub open: Option<String>,
    /// Which of its inputs it calls: from 1 on, 0 for the object that it belongs to, and -1 if nobody can say which. Empty: the list doesn't say that it calls any.
    pub handed: Vec<i8>,
    rules: Vec<Rule>,
}

/// What it needs if this fits. All lines about the same input that hold under the same conditions are a group. **All that fit count together, in every group**, and not just the first one.
#[derive(Clone, Debug, PartialEq)]
struct Rule {
    about: About,
    only_if: Vec<Clause>,
    test: Test,
    needs: Needs,
    open: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// This input, from 1 on.
    Input(u8),
    /// Every call, whatever it gets.
    Call,
    /// It's no function, and this is about the place that uses it.
    Itself,
}

#[derive(Clone, Debug, PartialEq)]
struct Clause {
    is_not: bool,
    input: u8,
    test: Test,
}

/// What a line by argument asks.
#[derive(Clone, Debug, PartialEq)]
enum Test {
    /// `= 1 -100`: it's one of these numbers, or null, which is 0.
    Is(Vec<i128>),
    /// `has 64 512`: it has all bits of one of these flags.
    Has(Vec<i128>),
    /// `most 2`: with its sign, it's no larger.
    Most(i128),
    Text(Vec<u8>),
    Begins(Vec<u8>),
    Contains(Vec<u8>),
    /// The part for the language knows what that means. If it doesn't, that's the same as if nobody knew the input.
    Named(Named),
    /// `*`: somebody knows what it is, and none of the others fits.
    Other,
    /// `?`: nobody knows what it is. `? enough`: then this line says all that counts.
    Unknown { is_enough: bool },
}

/// A test that needs more than one look at a constant, such as `settles made_here socket`: the handle comes from a call of `socket` in the same function. **The list names it, and the part for the language answers it.**
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: &'static str,
    pub value: &'static str,
    /// If it fits, nothing else about this input is open any more.
    settles: bool,
}

/// What somebody who looks at a call knows about one input.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// With so many bits. Nobody knows here whether it has a sign.
    Number(u128, u32),
    /// The address of this text, which stays as it is.
    Text(Vec<u8>),
    /// The address of something that's there, so it isn't null. Nobody knows what lies in it.
    Place,
    Unknown,
}

impl Line {
    /// For a function that only the list knows. It says what it needs, and nothing else, so the worst counts for everything else: it keeps what it gets, writes anything, lets others run, and may give anything.
    pub fn outside(&self) -> Outside {
        let (needs, open) = self.with(Needs::NOTHING, |_| Value::Unknown, |_, _| None);
        let worst = Outside { needs, ..Outside::open(open.as_deref().unwrap_or_default()) };
        if open.is_some() {
            return worst;
        }
        Outside { open: None, calls: if self.handed.is_empty() { Calls::Nobody } else { Calls::Always }, code_is_open: self.handed.is_empty(), ..worst }
    }

    /// What it needs in a call with these inputs, and why it may be more. `value`: what's known about an input, from 1 on. `asks`: does this named test fit? `None`: nobody can tell. `today`: what counts besides,
    /// whatever a list says. **This is the only place that puts several cases together.** What every case needs counts. What only some of them need makes it open, and never more than that: nobody breaks his promise
    /// because nobody knows something here. And nobody keeps one by that.
    pub fn with(&self, today: Needs, value: impl Fn(u8) -> Value, asks: impl Fn(About, &Named) -> Option<bool>) -> (Needs, Option<String>) {
        if self.rules.is_empty() {
            return (self.needs, self.open.clone());
        }
        let (mut sure, mut open, mut cases): (Needs, Option<String>, Vec<&Rule>) = (Needs::NOTHING, None, vec![]);
        let fits = |about: About, test: &Test| match (test, about) {
            (Test::Named(named), _) => asks(about, named),
            (_, About::Input(one)) => test.fits(&value(one)),
            _ => None,
        };
        for group in self.groups() {
            // A condition of which nobody knows whether it holds may hold
            let holds: Vec<Option<bool>> = group[0].only_if.iter().map(|one| fits(About::Input(one.input), &one.test).map(|fits| fits != one.is_not)).collect();
            if holds.contains(&Some(false)) {
                continue;
            }
            let (unknown, known): (Vec<&Rule>, Vec<&Rule>) = group.iter().partition(|one| matches!(one.test, Test::Unknown { .. }));
            let (other, all): (Vec<&Rule>, Vec<&Rule>) = known.into_iter().partition(|one| one.test == Test::Other);
            let all: Vec<(&Rule, Option<bool>)> = all.into_iter().map(|one| (one, fits(one.about, &one.test))).collect();
            let is_settled = all.iter().any(|one| one.1 == Some(true) && matches!(&one.0.test, Test::Named(named) if named.settles));
            let is_unknown = !is_settled && if all.is_empty() { !other.is_empty() && !matches!(group[0].about, About::Input(one) if value(one) != Value::Unknown) } else { all.iter().any(|one| one.1.is_none()) };
            let other = if other.is_empty() { &unknown } else { &other };
            let mut those: Vec<&Rule> = all.iter().filter(|one| one.1 == Some(true)).map(|one| one.0).collect();
            if is_unknown && unknown.iter().any(|one| one.test == Test::Unknown { is_enough: true }) {
                those.extend(unknown);
            } else if is_unknown {
                // If one of them fits for sure, it's none of the others
                let some: Vec<&Rule> = all.iter().filter(|one| one.1.is_none()).map(|one| one.0).chain(other.iter().filter(|_| those.is_empty()).copied()).collect();
                let most = some.iter().fold(Needs::NOTHING, |all, one| all | one.needs);
                if !holds.contains(&None) && those.is_empty() {
                    sure |= some.iter().fold(most, |all, one| all.within(one.needs));
                }
                cases.extend(some.into_iter().chain(unknown));
            } else if those.is_empty() {
                those.extend(other);
            }
            if holds.contains(&None) {
                cases.append(&mut those);
            }
            for one in those {
                sure |= one.needs;
                open = open.or(one.open.clone());
            }
        }
        let words = today.and_listed(sure);
        for one in cases {
            let more = one.needs.without(words);
            // Whoever may open files may also work with those that are open
            let more = if words.meets(Needs::OPENS) { more.without(Needs::OPEN) } else { more };
            sure |= one.needs.within(words);
            if more != Needs::NOTHING || one.open.is_some() {
                open.get_or_insert_with(|| one.why_open(more));
            }
        }
        (sure, open)
    }

    /// Whatever it could need in some call.
    pub fn at_most(&self) -> Needs {
        self.rules.iter().fold(self.needs, |all, one| all | one.needs)
    }

    /// Does it say something about what it gets?
    pub fn is_by_argument(&self) -> bool {
        self.rules.iter().any(|one| one.about != About::Itself && !matches!(one.test, Test::Unknown { .. }))
    }

    /// The inputs that some line asks about.
    pub fn inputs(&self) -> std::collections::BTreeSet<u8> {
        self.rules.iter().flat_map(|one| one.only_if.iter().map(|one| one.input).chain(if let About::Input(input) = one.about { Some(input) } else { None })).collect()
    }

    /// Is there a reason in the list why one line says all that counts if nobody knows this input?
    pub fn is_enough(&self, input: u8) -> bool {
        self.rules.iter().any(|one| one.about == About::Input(input) && one.test == Test::Unknown { is_enough: true })
    }

    /// It's a variable, and what counts is how somebody uses it.
    pub fn is_about_itself(&self) -> bool {
        self.rules.iter().any(|one| one.about == About::Itself)
    }

    fn groups(&self) -> Vec<Vec<&Rule>> {
        let mut groups: Vec<Vec<&Rule>> = vec![];
        for one in &self.rules {
            match groups.iter_mut().find(|all| all[0].about == one.about && all[0].only_if == one.only_if) {
                Some(all) => all.push(one),
                None => groups.push(vec![one]),
            }
        }
        groups
    }

    /// In each group, there has to be a line for what nobody knows.
    fn check(&self) -> Result<(), String> {
        for group in self.groups() {
            let count = group.iter().filter(|one| matches!(one.test, Test::Unknown { .. })).count();
            if count != 1 {
                return Err(format!("{count} lines about what nobody knows, and not one: {:?}", group[0].about));
            }
        }
        // And what stands behind its name has to come from one of them. Nobody looks there any more if there are lines by argument
        let all = self.rules.iter().fold(Needs::NOTHING, |all, one| all | one.needs);
        let is_lost = !self.rules.is_empty() && (all | self.needs != all || self.open.is_some() && self.rules.iter().all(|one| one.open.is_none()));
        if is_lost { Err("it needs something that no line by argument says".into()) } else { Ok(()) }
    }
}

impl Rule {
    /// Nobody knows whether this one fits, and it needs more than all the others.
    fn why_open(&self, more: Needs) -> String {
        let text = |one: &[u8]| String::from_utf8_lossy(one).into_owned();
        let with = match &self.test {
            Test::Is(all) => all.first().map_or(String::new(), |one| format!("with {one}, ")),
            Test::Has(all) => all.first().map_or(String::new(), |one| format!("with {one} in it, ")),
            Test::Most(one) => format!("with {one}, "),
            Test::Text(one) => format!("with `{}`, ", text(one)),
            Test::Begins(one) => format!("if it begins with `{}`, ", text(one)),
            Test::Contains(one) => format!("with `{}` in it, ", text(one)),
            Test::Named(_) | Test::Other | Test::Unknown { .. } => "with some of them, ".into(),
        };
        let about = if let About::Input(one) = self.about { format!("nobody knows here what it gets as input {one}, and ") } else { String::new() };
        match &self.open {
            Some(open) => format!("{about}{with}{open}"),
            None => format!("{about}{with}it needs `{}`", more.words().collect::<Vec<_>>().join("` and `")),
        }
    }
}

impl Test {
    fn fits(&self, value: &Value) -> Option<bool> {
        // An address of a text is no small number, and the other way round
        let is_small = |all: &[i128]| all.iter().all(|one| (0..4096).contains(one));
        match (self, value) {
            (Test::Named(_) | Test::Other | Test::Unknown { .. }, _) | (_, Value::Unknown) => None,
            (Test::Is(all), Value::Number(one, bits)) => any(all, |is| Some(cut(is, *bits)? == *one)),
            (Test::Has(all), Value::Number(one, bits)) => any(all, |is| cut(is, *bits).map(|is| one & is == is)),
            (Test::Most(most), Value::Number(one, bits)) => {
                let above = 128_u32.checked_sub(*bits).filter(|one| *one < 128)?;
                Some(((*one << above) as i128) >> above <= *most)
            }
            (Test::Text(text), Value::Text(one)) => Some(one == text),
            (Test::Begins(text), Value::Text(one)) => Some(one.starts_with(text)),
            (Test::Contains(text), Value::Text(one)) => Some(one.windows(text.len()).any(|one| one == text)),
            (Test::Text(_) | Test::Begins(_) | Test::Contains(_), Value::Number(one, _)) => (*one < 4096).then_some(false),
            (Test::Is(all), Value::Text(_) | Value::Place) => is_small(all).then_some(false),
            (Test::Has(_) | Test::Most(_), Value::Text(_)) | (Test::Has(_) | Test::Most(_) | Test::Text(_) | Test::Begins(_) | Test::Contains(_), Value::Place) => None,
        }
    }

    fn read(text: &'static str) -> Result<Test, String> {
        let (how, rest) = text.split_once(' ').unwrap_or((text, ""));
        let numbers = || rest.split(' ').map(|one| one.parse().map_err(|_| format!("`{one}` is no number"))).collect::<Result<Vec<i128>, _>>();
        let bytes = || if rest.is_empty() { Err(format!("`{text}` has no text")) } else { Ok(rest.as_bytes().to_vec()) };
        let named = |settles| match rest.split_once(' ').unwrap_or((rest, "")) {
            ("", _) => Err(format!("`{text}` has no name")),
            (name, value) => Ok(Test::Named(Named { name, value, settles })),
        };
        match how {
            "*" if rest.is_empty() => Ok(Test::Other),
            "?" if rest.is_empty() || rest == "enough" => Ok(Test::Unknown { is_enough: !rest.is_empty() }),
            "=" => Ok(Test::Is(numbers()?)),
            "has" => Ok(Test::Has(numbers()?)),
            "most" => rest.parse().map(Test::Most).map_err(|_| format!("`{rest}` is no number")),
            "text" => Ok(Test::Text(bytes()?)),
            "begins" => Ok(Test::Begins(bytes()?)),
            "contains" => Ok(Test::Contains(bytes()?)),
            "settles" => named(true),
            "asks" => named(false),
            _ => Err(format!("nobody knows the test `{text}`")),
        }
    }
}

/// True if it's so for one of them, and `None` if nobody knows that.
fn any(all: &[i128], is_so: impl Fn(i128) -> Option<bool>) -> Option<bool> {
    let all: Vec<Option<bool>> = all.iter().map(|one| is_so(*one)).collect();
    if all.contains(&Some(true)) { Some(true) } else if all.contains(&None) { None } else { Some(false) }
}

/// This number in so many bits. `None` if it needs more: then nobody can say from these bits whether it's that one.
fn cut(one: i128, bits: u32) -> Option<u128> {
    if bits == 0 || bits >= 128 {
        return (bits >= 128).then_some(one as u128);
    }
    (one >= -(1 << (bits - 1)) && one >> bits <= 0).then_some(one as u128 & ((1 << bits) - 1))
}

impl List {
    pub fn read(text: &'static str) -> Result<List, String> {
        let mut lines = text.lines();
        let head = (lines.next(), lines.next().map(|one| one.split('\t').collect::<Vec<_>>()));
        let (Some("# holds list 1"), Some(["# runtime", language, framework, version])) = (head.0, head.1.as_deref()) else { return Err("it doesn't begin like a list".into()) };
        let mut list = List { runtime: [language, framework, version], functions: FxHashMap::default(), today: FxHashMap::default() };
        let (mut last, mut is_over): (Option<&'static str>, bool) = (None, false);
        let at = |one: &'static str| one.as_ptr() as usize - text.as_ptr() as usize;
        for line in lines {
            if is_over {
                return Err(format!("something stands behind its end: `{line}`"));
            }
            let (name, rest) = line.split_once('\t').ok_or_else(|| format!("`{line}` has one column only"))?;
            match name {
                "" => {
                    // It belongs to the function above it
                    let (_, rules) = last.and_then(|one| list.functions.get_mut(one)).ok_or("a line by argument without a function")?;
                    *rules = if rules.is_empty() { line } else { &text[at(rules)..at(line) + line.len()] };
                }
                "# today" if last.is_none() => {
                    let (kind, words) = rest.split_once('\t').ok_or_else(|| format!("`{line}` is too short"))?;
                    let today = words.split(' ').try_fold(Needs::NOTHING, |all, one| Some(all | Needs::word(one)?)).ok_or_else(|| format!("`{words}` are no words"))?;
                    let needs = Needs::kind(kind, today).ok_or_else(|| format!("no language has `{words}` for `{kind}`"))?;
                    list.today.insert(kind, needs);
                }
                "# left out" if last.is_none() => {}
                "# end" => {
                    is_over = true;
                    if rest.parse() != Ok(list.functions.len()) {
                        return Err(format!("it has {} functions, and says {rest}", list.functions.len()));
                    }
                }
                _ if name.starts_with('#') => return Err(format!("nobody knows what `{line}` means there")),
                _ => {
                    if list.functions.insert(name, (rest, "")).is_some() {
                        return Err(format!("`{name}` stands there twice"));
                    }
                    last = Some(name);
                }
            }
        }
        if is_over { Ok(list) } else { Err("its end is missing".into()) }
    }

    /// `None`: it doesn't stand in there, and then the list says nothing about it. **That's not the same as needing nothing.** `today`: the words that the language's own table has for this function, if it's in there.
    /// They go on meaning what they've meant, so a kind that can have one of them has that one, and nobody's `uses computer` breaks because others say `process` to it.
    pub fn says(&self, name: &str, today: Needs) -> Option<Line> {
        let (rest, rules) = self.functions.get(name)?;
        // A test reads every line of every list, so nobody ever gets to see that
        Some(self.line(rest, rules, today).unwrap_or_else(|why| panic!("the list for {}: `{name}`: {why}", self.runtime.join(" "))))
    }

    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.functions.keys().copied()
    }

    fn line(&self, rest: &'static str, rules: &'static str, today: Needs) -> Result<Line, String> {
        let (kinds, handed) = rest.split_once('\t').unwrap_or((rest, ""));
        let (needs, open) = self.needs(kinds, today)?;
        let handed = handed.split(' ').filter(|one| !one.is_empty()).map(|one| one.parse().ok().filter(|one| *one >= -1).ok_or_else(|| format!("`{one}` is no input"))).collect::<Result<_, _>>()?;
        let input = |one: &str| one.parse().ok().filter(|one| *one > 0).ok_or_else(|| format!("`{one}` is no input"));
        let clause = |one: &'static str| {
            let (is_not, one) = one.strip_prefix("not ").map_or((false, one), |one| (true, one));
            let (at, test) = one.split_once(' ').ok_or_else(|| format!("`{one}` is no condition"))?;
            match Test::read(test)? {
                Test::Other | Test::Unknown { .. } => Err(format!("`{one}` is no condition")),
                test => Ok(Clause { is_not, input: input(at)?, test }),
            }
        };
        let rule = |line: &'static str| {
            let [about, only_if, test, kinds] = line[1..].split('\t').collect::<Vec<_>>()[..] else { return Err(format!("`{line}` doesn't have four columns")) };
            let about = match about {
                "call" => About::Call,
                "itself" => About::Itself,
                one => About::Input(input(one)?),
            };
            let only_if = if only_if == "-" { vec![] } else { only_if.split(" and ").map(clause).collect::<Result<_, _>>()? };
            let (needs, open) = self.needs(kinds, today)?;
            Ok(Rule { about, only_if, test: Test::read(test)?, needs, open })
        };
        let line = Line { needs, open, handed, rules: rules.lines().map(rule).collect::<Result<_, _>>()? };
        line.check()?;
        Ok(line)
    }

    fn needs(&self, kinds: &str, today: Needs) -> Result<(Needs, Option<String>), String> {
        let (mut needs, mut open) = (Needs::NOTHING, None);
        for kind in kinds.split(' ').filter(|_| kinds != "-") {
            if kind == "open" {
                open = Some("nobody can say all that this does".into());
            } else if Needs::has_no_word(kind) {
                open.get_or_insert_with(|| format!("it needs `{kind}`, and there's no word for that yet"));
            } else {
                let only = || Needs::only_word_of(kind).and_then(|one| Needs::kind(kind, one));
                needs |= Needs::kind_within(kind, today).or_else(|| self.today.get(kind).copied()).or_else(only).ok_or_else(|| format!("nobody says which word `{kind}` has had until now, or there's no such kind"))?;
            }
        }
        Ok((needs, open))
    }
}

struct Shipped {
    runtime: [&'static str; 3],
    text: &'static str,
    list: OnceLock<List>,
}

/// All lists that `holds` brings along.
static ALL: [Shipped; 10] = [
    Shipped { runtime: ["C", "glibc", "2.31"], text: include_str!("c/lists/glibc-2.31.txt"), list: OnceLock::new() },
    Shipped { runtime: ["C", "glibc", "2.36"], text: include_str!("c/lists/glibc-2.36.txt"), list: OnceLock::new() },
    Shipped { runtime: ["C", "glibc", "2.39"], text: include_str!("c/lists/glibc-2.39.txt"), list: OnceLock::new() },
    Shipped { runtime: ["Rust", "std", "1.85.0"], text: include_str!("rust/lists/std-1.85.0.txt"), list: OnceLock::new() },
    Shipped { runtime: ["Rust", "std", "1.86.0"], text: include_str!("rust/lists/std-1.86.0.txt"), list: OnceLock::new() },
    Shipped { runtime: ["Rust", "std", "1.97.1"], text: include_str!("rust/lists/std-1.97.1.txt"), list: OnceLock::new() },
    Shipped { runtime: ["Rust", "std", "1.100.0"], text: include_str!("rust/lists/std-1.100.0.txt"), list: OnceLock::new() },
    Shipped { runtime: ["Rust", "std", "1.101.0"], text: include_str!("rust/lists/std-1.101.0.txt"), list: OnceLock::new() },
    Shipped { runtime: ["F#", "Microsoft.NETCore.App, FSharp.Core", "10.0.0"], text: include_str!("dotnet/lists/dotnet-10.0.0.txt"), list: OnceLock::new() },
    Shipped { runtime: ["F#", "Microsoft.NETCore.App, FSharp.Core", "10.0.16"], text: include_str!("dotnet/lists/dotnet-10.0.16.txt"), list: OnceLock::new() },
];

/// The list for exactly this runtime, such as `C`, `glibc`, `2.39`. `None`: there isn't one, and no other one fits in its place.
pub fn of(runtime: [&str; 3]) -> Option<&'static List> {
    let one = ALL.iter().find(|one| one.runtime == runtime)?;
    Some(one.list.get_or_init(|| List::read(one.text).unwrap_or_else(|why| panic!("the list for {}: {why}", runtime.join(" ")))))
}

/// For whoever asks a list about every call that could make a difference.
#[cfg(test)]
impl Line {
    /// All that the tests of this input ask about, and what lies beside it: numbers with one flag and with several, texts, and each of the named ones.
    pub fn cases(&self, input: u8) -> Vec<(Value, Option<Named>)> {
    let tests = self.rules.iter().filter(|one| one.about == About::Input(input)).map(|one| &one.test).chain(self.rules.iter().flat_map(|one| &one.only_if).filter(|one| one.input == input).map(|one| &one.test));
    let (mut numbers, mut texts, mut named): (Vec<i128>, Vec<Vec<u8>>, Vec<Named>) = (vec![0, 1, -1, 0x7eee_eeef], vec![b"odd".to_vec()], vec![]);
    for one in tests {
        match one {
            Test::Is(all) => numbers.extend(all),
            Test::Has(all) => {
                let old = numbers.clone();
                numbers.extend(all.iter().flat_map(|flag| old.iter().take(8).map(move |one| one | flag)).chain(all.iter().copied()));
            }
            Test::Most(one) => numbers.extend([*one, one + 1]),
            Test::Text(one) => texts.push(one.clone()),
            Test::Begins(one) => texts.extend([one.clone(), [one, &b"b+"[..]].concat(), [one, &b",ccs=UTF-8"[..]].concat()]),
            Test::Contains(one) => texts.extend([one.clone(), [&b"r"[..], one, b"x"].concat()]),
            Test::Named(one) => named.push(one.clone()),
            Test::Other | Test::Unknown { .. } => {}
        }
    }
    numbers.sort();
    numbers.dedup();
    let numbers = numbers.into_iter().filter_map(|one| cut(one, 32)).map(|one| (Value::Number(one, 32), None));
    numbers.chain([(Value::Place, None)]).chain(texts.into_iter().map(|one| (Value::Text(one), None))).chain(named.into_iter().map(|one| (Value::Unknown, Some(one)))).collect()
    }

    /// What the others get while nobody knows this one: each of their cases once, and the rest of them the first one, the last one, or something that nobody knows either. `inputs`: how many cases each of them has.
    pub fn others(inputs: &[usize], hidden: usize) -> Vec<Vec<Option<usize>>> {
        let mut all: Vec<Vec<Option<usize>>> = vec![];
        for base in [Some(0), Some(usize::MAX), None] {
            let mut base: Vec<Option<usize>> = inputs.iter().map(|one| base.map(|at| at.min(one - 1))).collect();
            base[hidden] = None;
            for (at, many) in inputs.iter().enumerate().filter(|one| one.0 != hidden) {
                all.extend((0..*many).map(|which| [&base[..at], &[Some(which)], &base[at + 1..]].concat()));
            }
            all.push(base);
        }
        all.sort();
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Has, Keeps, Writes};

    const SMALL: &str = "# holds list 1
# runtime\tC\tglibc\t2.39
# today\tenvironment(change)\tprocess
# today\tterminal(change)\tterminal
# today\twaits(others)\twaits
# left out\t2\told
abs\t-
setenv\tenvironment(change)
qsort\t-\t4
calls\tfiles(read)\t0 -1
odd\tfiles(read) open
shows\tdesktop(change) files(write)
tcsetattr\tterminal(change) waits(others)
\t2\t-\t= 0\tterminal(change)
\t2\t-\t*\tterminal(change) waits(others)
\t2\t-\t?\tterminal(change) waits(others)
ioctl\topen
\t2\t-\t= 21506 21507\tterminal(change)
\t2\t-\t= 21507 -2\twaits(others)
\t2\t-\thas 65536\tfiles(read)
\t2\t-\t*\t-
\t2\t-\t?\topen
opens\tfiles(read) files(write)
\t2\t-\tbegins r\tfiles(read)
\t2\t-\tcontains +\tfiles(read) files(write)
\t2\t-\ttext w\tfiles(write)
\t2\t-\t*\t-
\t2\t-\t?\tfiles(read) files(write)
closes\thandle(read)
\t1\t-\tsettles made_here socket\tnetwork(send)
\t1\t-\tasks field_is a=1\tclock(time)
\t1\t-\tmost 2\tprocess(settings)
\t1\t-\t*\t-
\t1\t-\t?\thandle(read)
both\tfiles(read) files(write) clock(time)
\tcall\t-\t?\tclock(time)
\t1\tnot 2 = 0 and 3 has 4\t= 1\tfiles(read)
\t1\tnot 2 = 0 and 3 has 4\t*\t-
\t1\tnot 2 = 0 and 3 has 4\t?\tfiles(read) files(write)
named\tcomputer(change)
\t2\t1 = 0\t= 7\tcomputer(change)
\t2\t1 = 0\t*\t-
\t2\t1 = 0\t?\tcomputer(change)
any\topen
\t1\t-\t= 7\tfiles(read)
\t1\t-\t*\t-
\t1\t-\t?\topen
\t2\t1 = 9\t= 1\tclock(time)
\t2\t1 = 9\t*\t-
\t2\t1 = 9\t?\tclock(time)
\t3\t-\thas 4\tfiles(write)
\t3\t-\t*\t-
\t3\t-\t?\tfiles(write)
# end\t13
";

    fn read(text: &str) -> Result<List, String> {
        List::read(Box::leak(text.to_string().into_boxed_str()))
    }

    fn shown(one: &(Needs, Option<String>)) -> String {
        let words: Vec<&str> = one.0.words().collect();
        format!("{} | {}{}", words.join(" "), one.0.kinds().join(" "), if one.1.is_some() { " | open" } else { "" })
    }

    #[test]
    fn what_a_list_says() {
        let list = read(SMALL).unwrap();
        let of = |name: &str| list.says(name, Needs::NOTHING).map(|one| (shown(&(one.needs, one.open)), one.handed));
        assert_eq!(of("abs"), Some((" | ".into(), vec![])));
        // The word is today's, and the kind stands beside it
        assert_eq!(of("setenv"), Some(("process | environment(change)".into(), vec![])));
        assert_eq!(of("qsort"), Some((" | ".into(), vec![4])));
        assert_eq!(of("calls"), Some(("files | files(read)".into(), vec![0, -1])));
        assert_eq!(of("odd"), Some(("files | files(read) | open".into(), vec![])));
        // There's no word for it, so whoever does it is open
        assert_eq!(of("shows"), Some(("files | files(write) | open".into(), vec![])));
        // Not in the list isn't the same as needing nothing
        assert_eq!(of("fork"), None);
        assert_eq!(list.names().count(), 13);
        // What's written down for this very function goes on meaning what it has meant. Whatever the list knows besides comes on top
        let beside = |name: &str, today: &str| list.says(name, Needs::word(today).unwrap()).map(|one| shown(&(one.needs, one.open)));
        assert_eq!(beside("setenv", "environment"), Some("environment | environment(change)".into()));
        assert_eq!(beside("setenv", "files"), Some("process | environment(change)".into()));
        assert_eq!(beside("abs", "files"), Some(" | ".into()));
    }

    #[test]
    fn lines_by_argument_add_up() {
        let list = read(SMALL).unwrap();
        let with = |name: &str, value: Value| shown(&list.says(name, Needs::NOTHING).unwrap().with(Needs::NOTHING, |_| value.clone(), |_, _| None));
        let number = |one: i32| Value::Number(one as u32 as u128, 32);
        let text = |one: &str| Value::Text(one.as_bytes().to_vec());
        assert_eq!(with("tcsetattr", number(0)), "terminal | terminal(change)");
        assert_eq!(with("tcsetattr", number(1)), "terminal waits | terminal(change) waits(others)");
        // Whatever it is, it changes the terminal. And nobody knows whether it waits
        assert_eq!(with("tcsetattr", Value::Unknown), "terminal | terminal(change) | open");
        // Each that fits counts, and not only the first one: `TCSETSW` changes the terminal and waits
        assert_eq!(with("ioctl", number(21506)), "terminal | terminal(change)");
        assert_eq!(with("ioctl", number(21507)), "terminal waits | terminal(change) waits(others)");
        assert_eq!(with("ioctl", number(-2)), "files waits | files(read) waits(others)");
        assert_eq!(with("ioctl", number(1)), " | ");
        // Nobody has said what it is if nobody knows the number. That's another thing than a number that isn't in there
        assert_eq!([Value::Unknown, text("r")].map(|one| with("ioctl", one)), [" |  | open"; 2]);
        // In so few bits nobody sees whether that one is set
        assert_eq!(with("ioctl", Value::Number(1, 8)), " |  | open");
        assert_eq!(["r", "rb", "r+", "w", "w+", "x"].map(|one| with("opens", text(one))), [
            "files | files(read)", "files | files(read)", "files | files(read) files(write)", "files | files(write)", "files | files(read) files(write)", " | ",
        ]);
        assert_eq!(with("opens", number(0)), " | ");
        assert_eq!([Value::Unknown, Value::Number(1 << 40, 64)].map(|one| with("opens", one)), [" |  | open"; 2]);
        // Without lines by argument, it's what the function needs
        assert_eq!(with("setenv", number(1)), "process | environment(change)");
    }

    #[test]
    fn a_group_only_counts_if_its_conditions_may_hold() {
        let list = read(SMALL).unwrap();
        let both = |all: [Option<u128>; 3]| shown(&list.says("both", Needs::NOTHING).unwrap().with(Needs::NOTHING, |one| all[one as usize - 1].map_or(Value::Unknown, |one| Value::Number(one, 32)), |_, _| None));
        let (reads, open, none) = ("clock files | clock(time) files(read)", "clock | clock(time) | open", "clock | clock(time)");
        assert_eq!(both([Some(1), Some(1), Some(4)]), reads);
        assert_eq!(both([Some(2), Some(1), Some(4)]), none);
        assert_eq!([both([Some(1), Some(0), Some(4)]), both([Some(1), Some(1), Some(3)]), both([None, Some(0), None])], [none; 3]);
        // Nobody knows whether they hold
        assert_eq!([both([Some(1), None, Some(4)]), both([Some(1), None, None]), both([None, Some(1), Some(4)]), both([None; 3])], [open; 4]);
        // If no group counts, no line fits, and that's nothing, and not all that it could be
        let named = |all: [Option<u128>; 2]| shown(&list.says("named", Needs::NOTHING).unwrap().with(Needs::NOTHING, |one| all[one as usize - 1].map_or(Value::Unknown, |one| Value::Number(one, 32)), |_, _| None));
        assert_eq!([named([Some(6), Some(7)]), named([Some(6), None]), named([Some(0), Some(6)])], [" | "; 3]);
        assert_eq!([named([Some(0), Some(7)]), named([None, Some(7)]), named([None; 2])], ["computer | computer(change)", " |  | open", " |  | open"]);
        // If nobody knows what it does, it's open. What's for sure stands beside that, and not what it may only need with some other number
        let any = |all: [Option<u128>; 3]| shown(&list.says("any", Needs::NOTHING).unwrap().with(Needs::NOTHING, |one| all[one as usize - 1].map_or(Value::Unknown, |one| Value::Number(one, 32)), |_, _| None));
        assert_eq!([any([None, Some(1), Some(4)]), any([None, Some(1), None]), any([None; 3])], ["files | files(read) files(write) | open", " |  | open", " |  | open"]);
        assert_eq!([any([Some(9), None, None]), any([Some(7), None, Some(0)])], [" |  | open", "files | files(read)"]);
    }

    /// What needs more than a constant, the part for the language has to know. If it doesn't, the worst counts.
    #[test]
    fn named_tests_get_asked() {
        let list = read(SMALL).unwrap();
        let with = |value: Value, made: Option<bool>, field: Option<bool>| {
            shown(&list.says("closes", Needs::NOTHING).unwrap().with(Needs::NOTHING, |_| value.clone(), |about, named| {
                assert_eq!(about, About::Input(1));
                match (named.name, named.value) {
                    ("made_here", "socket") => made,
                    ("field_is", "a=1") => field,
                    _ => panic!("{named:?}"),
                }
            }))
        };
        let (number, no, yes) = (|one: i32| Value::Number(one as u32 as u128, 32), Some(false), Some(true));
        // It comes from there, so nobody asks any more what it could be otherwise
        assert_eq!(with(Value::Unknown, yes, None), "network | network(send)");
        // This one says nothing about the rest
        assert_eq!(with(Value::Unknown, no, yes), "clock | clock(time) | open");
        assert_eq!(with(number(7), no, yes), "clock | clock(time)");
        assert_eq!([with(number(7), None, no), with(number(7), no, None), with(Value::Unknown, no, no)], [" |  | open"; 3]);
        assert_eq!([with(number(2), no, no), with(number(-1), no, no)], ["process | process(settings)"; 2]);
        assert_eq!(with(number(7), no, no), " | ");
    }

    /// Only the list knows it, and that one says what it needs and nothing else.
    #[test]
    fn whoever_only_stands_in_a_list_does_the_worst() {
        let list = read(SMALL).unwrap();
        let of = |name: &str| list.says(name, Needs::NOTHING).unwrap().outside();
        let (abs, sort, odd) = (of("abs"), of("qsort"), of("odd"));
        for one in [&abs, &sort, &odd] {
            assert_eq!((one.has, one.writes, one.keeps, one.is_alone, one.does.clone()), (Has::Anything, Writes::Anything, Keeps::Everything, false, crate::lang::Does::Anything));
        }
        assert_eq!((abs.open.is_some(), abs.calls, abs.code_is_open), (false, Calls::Nobody, true));
        assert_eq!((sort.open.is_some(), sort.calls, sort.code_is_open), (false, Calls::Always, false));
        assert_eq!((odd.open.is_some(), odd.calls), (true, Calls::Always));
        assert!(of("shows").open.is_some_and(|one| one.contains("desktop(change)")));
    }

    /// A list with a fault in it says nothing at all, and not a little less.
    #[test]
    fn a_list_with_a_fault_is_no_list() {
        let every = |list: &List| list.names().try_for_each(|name| list.functions.get(name).map(|one| list.line(one.0, one.1, Needs::NOTHING).map(drop)).unwrap());
        let is_bad = |from: &str, to: &str| {
            assert!(SMALL.contains(from), "{from}");
            read(&SMALL.replacen(from, to, 1)).and_then(|one| every(&one)).is_err()
        };
        every(&read(SMALL).unwrap()).unwrap();
        for (from, to) in [
            ("list 1", "list 2"), ("# runtime\tC\tglibc\t2.39\n", ""), ("# end\t13\n", ""), ("# end\t13", "# end\t14"), ("# end\t13\n", "# end\t13\nmore\t-\n"), ("abs\t-\n", ""),
            ("abs", "qsort"), ("abs\t-", "abs"), ("abs\t-", "abs\t"), ("abs\t-", "abs\tfiles(eat)"), ("abs\t-", "abs\tfiles"), ("qsort\t-\t4", "qsort\t-\tx"), ("qsort\t-\t4", "qsort\t-\t-2"),
            // Then `uses environment` would allow more than it did
            ("# today\tenvironment(change)\tprocess\n", ""), ("(change)\tprocess", "(change)\tfiles"), ("(change)\tprocess", "(change)\tfire"), ("# left out", "# left in"),
            ("\t2\t-\t= 0\t", "\t2\t-\t= x\t"), ("\t2\t-\t= 0\t", "\t2\t-\t> 0\t"), ("\t2\t-\t= 0\t", "\t0\t-\t= 0\t"), ("\t2\t-\t= 0\tterminal(change)", "\t2\t-\t= 0"),
            ("text w", "text"), ("most 2", "most"), ("not 2 = 0", "not 2"), ("not 2 = 0", "not 2 *"), ("not 2 = 0", "never 2 = 0"), ("settles made_here socket", "settles"),
            // Nobody says what it needs if nobody knows the input, or somebody says it twice
            ("\t2\t-\t?\tterminal(change) waits(others)\n", ""), ("\t2\t-\t*\tterminal(change) waits(others)", "\t2\t-\t?\tterminal(change) waits(others)"), ("?\tterminal(change)", "? maybe\tterminal(change)"),
            // Or nobody says when
            ("named\tcomputer(change)", "named\tcomputer(change) files(read)"), ("named\tcomputer(change)", "named\topen"),
        ] {
            assert!(is_bad(from, to), "{from:?} -> {to:?}");
        }
    }

    /// A `?` counts for everybody if its line says so. Otherwise, all the others count as well.
    #[test]
    fn what_counts_if_nobody_knows() {
        let of = |from: &str, to: &str, value: Value| {
            assert!(SMALL.contains(from), "{from}");
            shown(&read(&SMALL.replacen(from, to, 1)).unwrap().says("tcsetattr", Needs::NOTHING).unwrap().with(Needs::NOTHING, |_| value.clone(), |_, _| None))
        };
        let unknown = "?\tterminal(change) waits(others)";
        assert_eq!(of(unknown, "? enough\tterminal(change)", Value::Unknown), "terminal | terminal(change)");
        assert_eq!(of(unknown, "? enough\t-", Value::Unknown), " | ");
        assert_eq!(of(unknown, "? enough\t-", Value::Number(1, 32)), "terminal waits | terminal(change) waits(others)");
        for less in ["?\tterminal(change)", "?\t-", "?\topen"] {
            assert_eq!(of(unknown, less, Value::Unknown), "terminal | terminal(change) | open", "{less}");
        }
        assert_eq!(of("= 0\tterminal(change)", "= 0\tfiles(read)", Value::Unknown), " |  | open");
        assert_eq!(of("= 0\tterminal(change)", "= 0\topen", Value::Unknown), " |  | open");
        // What counts anyway covers what only some of them need, and whoever opens files may also work with those that are open
        let list = read(SMALL).unwrap();
        let beside = |name: &str, today: &str| shown(&list.says(name, Needs::NOTHING).unwrap().with(Needs::word(today).unwrap(), |_| Value::Unknown, |_, _| Some(false)));
        assert_eq!([beside("tcsetattr", "waits"), beside("tcsetattr", "clock")], ["terminal waits | terminal(change) waits(others)", "terminal | terminal(change) | open"]);
        assert_eq!([beside("closes", "process"), beside("closes", "files")], ["process | process(settings) | open", " |  | open"]);
        let other = SMALL.replacen("most 2\tprocess(settings)", "most 2\thandle(write)", 1);
        let with_handles = |today: &str| shown(&read(&other).unwrap().says("closes", Needs::NOTHING).unwrap().with(Needs::word(today).unwrap(), |_| Value::Unknown, |_, _| Some(false)));
        assert_eq!([with_handles("files"), with_handles("clock")], [" | ", " |  | open"]);
        // And why it's so says which input it is, and with what it would need more
        let why = |name: &str| list.says(name, Needs::NOTHING).unwrap().with(Needs::NOTHING, |_| Value::Unknown, |_, _| None).1.unwrap();
        assert_eq!(why("tcsetattr"), "nobody knows here what it gets as input 2, and with some of them, it needs `waits`");
        assert_eq!(why("named"), "nobody knows here what it gets as input 2, and with 7, it needs `computer`");
    }

    /// **Whoever hides an input gets no better answer, and breaks nothing by that.** So with one that nobody knows, what it says covers every single case, or it's undecided. And it needs nothing that only some of them need.
    /// For all functions with lines by argument in all lists, with all that their tests ask about.
    #[test]
    fn what_nobody_knows_is_everything_that_it_could_be() {
        let (mut asked, mut wrong) = (0, std::collections::BTreeMap::new());
        for (list, name) in ALL.iter().map(|one| of(one.runtime).unwrap()).flat_map(|list| list.names().map(move |name| (list, name))) {
            let line = list.says(name, Needs::NOTHING).unwrap();
            if line.rules.is_empty() {
                continue;
            }
            let (_, inputs) = (asked += 1, line.inputs().into_iter().map(|one| (one, line.cases(one))).collect::<Vec<_>>());
            for hidden in 0..inputs.len() {
                let is_enough = line.is_enough(inputs[hidden].0);
                for mut which in Line::others(&inputs.iter().map(|one| one.1.len()).collect::<Vec<_>>(), hidden) {
                    let with = |which: &[Option<usize>]| {
                        let case = |input: u8| inputs.iter().zip(which).find(|one| one.0.0 == input).and_then(|one| one.1.map(|at| &one.0.1[at]));
                        line.with(Needs::NOTHING, |one| case(one).map_or(Value::Unknown, |one| one.0.clone()), |about, named| match about {
                            About::Input(one) => case(one).map(|one| one.1.as_ref() == Some(named)),
                            About::Call | About::Itself => None,
                        })
                    };
                    let (needs, open) = with(&which);
                    for (at, case) in inputs[hidden].1.iter().enumerate() {
                        which[hidden] = Some(at);
                        let (more, more_open) = with(&which);
                        // Whoever opens files may also work with those that are open
                        let of_open = |one: Needs| if (needs | more).meets(Needs::OPENS) { Needs::OPEN } else { one };
                        let is_covered = open.is_some() || more_open.is_none() && (needs | more).without(of_open(Needs::NOTHING)) == needs.without(of_open(Needs::NOTHING));
                        let is_too_much = more_open.is_none() && !(more | of_open(Needs::NOTHING)).has(needs);
                        if !is_enough && (!is_covered || is_too_much) || !line.at_most().has(more) {
                            wrong.entry(name).or_insert_with(|| format!("{case:?} as input {}: {}, and hidden: {}", inputs[hidden].0, shown(&(more, more_open)), shown(&(needs, open.clone()))));
                        }
                    }
                }
            }
        }
        // Only C's lists have such lines, and each of them has hundreds
        let with_lines = ALL.iter().filter(|one| one.runtime[0] == "C").count();
        assert!(asked > 300 * with_lines && with_lines > 0 && wrong.is_empty(), "{asked} asked, {} wrong: {wrong:#?}", wrong.len());
    }

    /// Whatever somebody forgets in a list, nobody gets a better answer by that.
    #[test]
    fn an_empty_column_makes_nothing_better() {
        let list = read(SMALL).unwrap();
        let worse = |one: &(Needs, Option<String>), than: &(Needs, Option<String>)| than.1.is_none() && one.1.is_some() || one.1.is_some() == than.1.is_some() && one.0.has(than.0);
        let lines: Vec<&str> = SMALL.lines().collect();
        for (at, line) in lines.iter().enumerate().skip(2).filter(|one| !one.1.starts_with("# left out")) {
            let columns: Vec<&str> = line.split('\t').collect();
            for column in 1..columns.len() {
                let mut less = columns.clone();
                less[column] = "";
                let mut text = lines.clone();
                let less = less.join("\t");
                text[at] = &less;
                let Ok(other) = read(&(text.join("\n") + "\n")) else { continue };
                let Some(function) = lines[..=at].iter().rev().find(|one| !one.starts_with(['\t', '#'])).map(|one| one.split('\t').next().unwrap()) else { panic!("{line}") };
                let (rest, rules) = other.functions[function];
                let Ok(now) = other.line(rest, rules, Needs::NOTHING) else { continue };
                let before = list.says(function, Needs::NOTHING).unwrap();
                for value in [Value::Unknown, Value::Number(0, 32), Value::Number(1, 32), Value::Number(21507, 32), Value::Text(b"r".to_vec())] {
                    let of = |one: &Line| one.with(Needs::NOTHING, |_| value.clone(), |_, _| None);
                    assert!(worse(&of(&now), &of(&before)), "{line:?} without column {column}: {value:?}");
                }
                let (now, before) = (now.outside(), before.outside());
                assert!(now.open.is_some() || now.code_is_open || now.calls <= before.calls, "{line:?} without column {column}");
            }
        }
    }

    /// Nobody may take the one for 2.38 because there's none for 2.37.
    #[test]
    fn only_the_right_version_counts() {
        for one in &ALL {
            let list = List::read(one.text).unwrap_or_else(|why| panic!("{:?}: {why}", one.runtime));
            assert_eq!(list.runtime, one.runtime);
            for name in list.names() {
                let (rest, rules) = list.functions[name];
                list.line(rest, rules, Needs::NOTHING).unwrap_or_else(|why| panic!("{:?}: `{name}`: {why}", one.runtime));
            }
            assert!(of(one.runtime).is_some());
        }
        assert!(of(["C", "glibc", "2.0"]).is_none() && of(["C", "glibc", ""]).is_none());
    }
}
