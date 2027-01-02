//! What a comment says behind `holds:`, such as `month is 1..=12`, `gives None | Some(1..=12)`, `uses files, clock`.
//!
//! Whoever writes such a line relies on it, so one that can't be read for sure is refused, with a reason.

use super::words::Needs;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Is(String, Pattern),
    Gives(Pattern),
    Uses(Needs),
    /// `when ...`, as it stands there.
    OnlyWhen(String),
}

/// As in a `match`.
#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Any,
    One(Bound),
    /// (from, to, does `to` belong to it)
    Range(Option<Bound>, Option<Bound>, bool),
    /// `Some(1..=12)`, `None`, `Color::Red`
    Named(Vec<String>, Option<Vec<Pattern>>),
    Tuple(Vec<Pattern>),
    Or(Vec<Pattern>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bound {
    /// (is it below zero, how much, `u8` if it says so)
    Whole(bool, u128, String),
    /// (as it's written, `f32` if it says so). How it gets rounded depends on the type.
    Float(String, String),
    Letter(char),
    Byte(u8),
    Bool(bool),
    Name(Vec<String>),
}

impl std::fmt::Display for Pattern {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let list = |out: &mut std::fmt::Formatter<'_>, all: &[Pattern], between: &str| {
            for (at, one) in all.iter().enumerate() {
                write!(out, "{}{one}", if at > 0 { between } else { "" })?;
            }
            Ok(())
        };
        match self {
            Pattern::Any => write!(out, "_"),
            Pattern::One(one) => write!(out, "{one}"),
            Pattern::Range(low, high, whole) => {
                let end = |one: &Option<Bound>| one.as_ref().map_or(String::new(), |one| one.to_string());
                write!(out, "{}{}{}", end(low), if *whole { "..=" } else { ".." }, end(high))
            }
            Pattern::Named(path, None) => write!(out, "{}", path.join("::")),
            Pattern::Named(path, Some(inside)) => {
                write!(out, "{}(", path.join("::"))?;
                list(out, inside, ", ")?;
                write!(out, ")")
            }
            Pattern::Tuple(all) => {
                write!(out, "(")?;
                list(out, all, ", ")?;
                write!(out, "{})", if all.len() == 1 { "," } else { "" })
            }
            Pattern::Or(all) => list(out, all, " | "),
        }
    }
}

impl std::fmt::Display for Bound {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Bound::Whole(minus, much, kind) => write!(out, "{}{much}{kind}", if *minus { "-" } else { "" }),
            Bound::Float(much, kind) => write!(out, "{much}{kind}"),
            Bound::Letter(one) => write!(out, "{one:?}"),
            Bound::Byte(one) => write!(out, "b{:?}", *one as char),
            Bound::Bool(one) => write!(out, "{one}"),
            Bound::Name(path) => write!(out, "{}", path.join("::")),
        }
    }
}

const FORMS: &str = "There are `NAME is PATTERN`, `gives PATTERN`, `uses WORDS` and `only when ...`";

/// A line in a comment that begins with `holds:`.
#[derive(Debug, PartialEq)]
pub struct Found<'a> {
    /// How many lines further down than the comment begins.
    pub down: usize,
    /// What's behind the word.
    pub said: &'a str,
    /// Something else stands before it in the same comment. People believe in it, and it isn't read there.
    pub is_hidden: bool,
}

fn behind_holds(line: &str) -> Option<&str> {
    let rest = line.get(..5).filter(|one| one.eq_ignore_ascii_case("holds")).map(|_| &line[5..])?;
    let rest = rest.trim_start().strip_prefix(':')?;
    (!rest.starts_with(':')).then(|| rest.trim())
}

/// The whole comment, with its marks: `// ..`, `/* .. */`, `(* .. *)`, `-- ..` or `# ..`
pub fn in_comment(comment: &str) -> Vec<Found<'_>> {
    let end = if comment.starts_with("/*") { "*/" } else { "*)" };
    let is_long = comment.starts_with("/*") || comment.starts_with("(*");
    let inside = if comment.starts_with('#') { &comment[1..] } else { &comment[2..] };
    let inside = inside.strip_suffix(end).filter(|_| is_long).unwrap_or(inside);
    let inside = inside.trim_start_matches(if is_long { ['*', '!'] } else { ['/', '!'] });
    let (mut found, mut is_hidden, mut at) = (vec![], false, 0);
    for (down, line) in inside.split_inclusive('\n').enumerate() {
        at += line.len();
        let line = if is_long { line.trim_start_matches([' ', '\t', '*', '/', '!']) } else { line.trim_start() };
        if line.trim().is_empty() {
            continue;
        }
        // Whatever stands below the first one belongs to it, and then it can't be read
        let line = if is_hidden { line } else { &inside[at - line.len()..] };
        found.extend(behind_holds(line).map(|said| Found { down, said, is_hidden }));
        is_hidden = true;
    }
    found
}

/// Every word in a text, with its line, for whoever has no reader of the language at hand. What stands behind `//` is left out: people write there. Other
/// comments and texts aren't, because what looks like one may be none, and then a word would be missing.
pub fn words_in(text: &str) -> impl Iterator<Item = (&str, u32)> {
    let code = |line: &'_ str| {
        // `"http://"` is no comment
        let is_text = |before: &str| before.replace("\\\"", "").replace("'\"'", "").matches('"').count() % 2 == 1;
        line.match_indices("//").map(|one| one.0).find(|at| !is_text(&line[..*at])).unwrap_or(line.len())
    };
    let is_in_word = |one: char| one.is_alphanumeric() || one == '_';
    std::iter::zip(text.lines(), 1..).flat_map(move |(line, number)| line[..code(line)].split(move |one| !is_in_word(one)).filter(|one| !one.is_empty()).map(move |one| (one, number)))
}

/// Can there be such a line in this text at all?
pub fn may_be_in(text: &str) -> bool {
    text.match_indices(':').any(|(at, _)| {
        let before = text[..at].trim_end().as_bytes();
        before.len() >= 5 && before[before.len() - 5..].eq_ignore_ascii_case(b"holds")
    })
}

/// Is this supposed to be one of the lines here? Or do people only tell each other something, as in `// holds: the lock`? In doubt it's one, and gets
/// refused: that's better than somebody who believes in it. inputs: those of the function that it stands at. is_behind: it's where only a pattern can be.
pub fn is_meant(said: &str, inputs: Option<&[&str]>, is_behind: bool) -> bool {
    let words: Vec<String> = said.split(|one: char| !one.is_alphanumeric()).filter(|one| !one.is_empty()).map(str::to_lowercase).collect();
    let parts: Vec<&str> = said.split_whitespace().collect();
    let has_range = said.match_indices("..").any(|(at, _)| !said[at + 2..].starts_with(['.', '/']) && !said[..at].ends_with('.'));
    let [first, more @ ..] = &words[..] else { return said.is_empty() || has_range };
    if first == "found" {
        return false; // a program wrote it, and it's no promise
    }
    let begins = |one: &str, signs: &[char]| one.trim_start_matches('-').starts_with(|sign: char| sign.is_ascii_digit() || signs.contains(&sign));
    let is_name = |one: &str| one != "true" && one != "false" && one.split("::").all(|one| one.starts_with(|sign: char| sign.is_alphabetic()) && one.chars().all(|sign| sign.is_alphanumeric() || sign == '_'));
    if above(said).is_ok() || pattern(said).is_ok() && !is_name(said) || is_behind && (is_name(said) || said.starts_with('"')) {
        return true;
    }
    // `1..=`, `a | b`, `x < 10`, `month = 3`, `Some(day)`, `1 to 12`
    let compares = parts.iter().enumerate().any(|(at, one)| {
        let rest = one.trim_start_matches(['<', '>', '=', '!', '≤', '≥']);
        let is_sign = rest.len() < one.len() && !["=>", "=", "!", ">"].contains(one);
        is_sign && (rest.is_empty() || begins(rest, &[])) || matches!(*one, "=" | ">") && parts.get(at + 1).is_some_and(|one| begins(one, &['\'']))
    });
    let sign = said.find(['<', '>']).filter(|_| parts.len() == 1 && !said.ends_with('>'));
    let is_closed_in = sign.is_some_and(|at| begins(said[at..].trim_start_matches(['<', '>', '=']), &[]));
    let between = ["to", "or", "and", "until", "through", "up", "from", "between", "at", "most", "least", "below", "above", "less", "more", "than", "not"];
    let is_number = |one: &String| begins(one, &[]);
    let only_numbers = words.iter().any(is_number) && words.iter().all(|one| is_number(one) || between.contains(&one.as_str()));
    if has_range || said.contains('|') || compares || is_closed_in || only_numbers || ["Some(", "Ok(", "Err("].iter().any(|one| said.starts_with(one)) {
        return true;
    }
    // `month is one`, `month: 3`
    if let [value, more @ ..] = &parts[..]
        && inputs.unwrap_or(&[]).contains(&value.trim_matches(['*', ':']).split('.').next().unwrap_or(""))
        && more.first().is_some_and(|one| ["is", "si", "iss", "ist"].contains(one) || begins(one, &['\'']))
    {
        return true;
    }
    // `use nothing`, `uses nothign`, `give Some(3)`, `nothing`
    let needs = || Needs::ALL.words().chain(["nothing"]);
    let is_need = |one: &String| needs().any(|need| need == one || need[..1] == one[..one.chars().next().map_or(0, char::len_utf8)] && typos(one, need) <= 1 + need.len() / 7);
    let is_exact = |one: &String| needs().any(|need| need == one);
    let is_list = |all: &[String]| all.iter().any(is_need) && all.iter().all(|one| is_need(one) || ["and", "or", "no", "only"].contains(&one.as_str()));
    let rest = said.trim_start_matches(|one: char| !one.is_alphanumeric());
    let rest = rest[rest.find(|one: char| !one.is_alphanumeric()).unwrap_or(rest.len())..].trim_start_matches([':', ' ']);
    match first.as_str() {
        "uses" | "gives" if said.contains(first.as_str()) => true,
        "user" | "used" => !more.is_empty() && more.iter().all(is_exact), // these are words, too
        _ if typos(first, "uses") < 2 || first == "using" => is_list(more),
        _ if typos(first, "gives") < 2 => pattern(rest).is_ok(),
        _ if typos(first, "only") < 2 && more.first().is_some_and(|one| one != "then" && typos(one, "when") < 2) => true,
        _ => inputs.is_some() && words.iter().all(is_exact) && (words.len() == 1 || said.contains(',')) || words == ["nothing"],
    }
}

/// How often somebody hit a wrong key: a letter too many, one too few, another one, or two of them turned round.
fn typos(one: &str, other: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (one.chars().collect(), other.chars().collect());
    let mut far = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, j) in (0..=a.len()).flat_map(|i| (0..=b.len()).map(move |j| (i, j))) {
        far[i][j] = if i == 0 || j == 0 {
            i + j
        } else {
            let mut least = (far[i - 1][j] + 1).min(far[i][j - 1] + 1).min(far[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(far[i - 2][j - 2] + 1);
            }
            least
        };
    }
    far[a.len()][b.len()]
}

/// A line above a function.
pub fn above(said: &str) -> Result<Said, String> {
    let (word, rest) = said.split_once(char::is_whitespace).unwrap_or((said, ""));
    let rest = rest.trim();
    match word {
        "only" if rest.starts_with("when") => Ok(Said::OnlyWhen(rest.to_string())),
        "gives" if !rest.is_empty() => Ok(Said::Gives(pattern(rest)?)),
        "uses" if !rest.is_empty() => uses(rest).map(Said::Uses),
        _ => match rest.strip_prefix("is").filter(|one| one.starts_with(char::is_whitespace)) {
            Some(what) if is_value(word) => Ok(Said::Is(word.to_string(), pattern(what.trim())?)),
            _ => Err(format!("can't be read: `{said}`. {FORMS}")),
        },
    }
}

fn uses(said: &str) -> Result<Needs, String> {
    if said == "nothing" {
        return Ok(Needs::NOTHING);
    }
    let mut all = Needs::NOTHING;
    for word in said.split(',').map(str::trim) {
        let near = Needs::ALL.words().chain(["nothing"]).find(|one| typos(word, one) <= 1 + one.len() / 7);
        let known: Vec<&str> = Needs::ALL.words().collect();
        all |= Needs::word(word).ok_or_else(|| match (word, near) {
            ("nothing", _) => "says `nothing` and something else at once".to_string(),
            (_, Some(near)) => format!("says `{word}`, which is no word for a need. Is it `{near}`?"),
            _ => format!("says `{word}`, which is no word for a need. There are {}, or `nothing`", known.join(", ")),
        })?;
    }
    Ok(all)
}

/// The numbers that fit, if the pattern has nothing but whole numbers in it, and if none of them says its type. `i128::MAX` says that there's no upper end,
/// so a line that names this very number can't be said like that.
pub fn ranges(pattern: &Pattern) -> Option<Vec<(i128, i128)>> {
    let number = |one: &Bound| match one {
        Bound::Whole(minus, much, kind) if kind.is_empty() => i128::try_from(*much).ok().filter(|much| *much < i128::MAX).map(|much| if *minus { -much } else { much }),
        // any other: then its own condition gets asked
        _ => None,
    };
    Some(match pattern {
        Pattern::One(one) => vec![(number(one)?, number(one)?)],
        Pattern::Range(low, high, whole) => {
            let low = low.as_ref().map_or(Some(i128::MIN), number)?;
            let high = high.as_ref().map_or(Some(i128::MAX), |one| Some(number(one)? - !whole as i128))?;
            vec![(low, high)]
        }
        Pattern::Or(all) => all.iter().map(ranges).collect::<Option<Vec<_>>>()?.concat(),
        // any other: then its own condition gets asked
        _ => return None,
    })
}

/// `month`, `*month`, `self.sold`, `name.len()`
fn is_value(word: &str) -> bool {
    let word = word.strip_prefix('*').unwrap_or(word);
    let word = word.strip_suffix(".len()").unwrap_or(word);
    let is_name = |one: &str| !one.is_empty() && one.chars().all(|sign| sign.is_alphanumeric() || sign == '_');
    word.split('.').all(is_name) && word.starts_with(|sign: char| sign.is_alphabetic() || sign == '_')
}

pub fn pattern(said: &str) -> Result<Pattern, String> {
    let mut read = Reader { signs: signs(said)?, at: 0 };
    let found = read.choices()?;
    if read.at < read.signs.len() {
        return Err(format!("has a pattern with something left over behind it: `{said}`"));
    }
    Ok(found)
}

#[derive(Clone, Debug, PartialEq)]
enum Sign {
    Value(Bound),
    Word(String),
    Mark(&'static str),
}

struct Reader {
    signs: Vec<Sign>,
    at: usize,
}

impl Reader {
    fn next_is(&mut self, mark: &str) -> bool {
        let is = matches!(self.signs.get(self.at), Some(Sign::Mark(one)) if *one == mark);
        self.at += is as usize;
        is
    }

    fn choices(&mut self) -> Result<Pattern, String> {
        self.next_is("|");
        let mut all = vec![self.one()?];
        while self.next_is("|") {
            all.push(self.one()?);
        }
        Ok(if all.len() == 1 { all.remove(0) } else { Pattern::Or(all) })
    }

    fn one(&mut self) -> Result<Pattern, String> {
        if self.next_is("(") {
            let (mut inside, is_tuple) = self.list()?;
            return Ok(if inside.len() == 1 && !is_tuple { inside.remove(0) } else { Pattern::Tuple(inside) });
        }
        let low = self.bound()?;
        for (mark, whole) in [("..=", true), ("..", false)] {
            if self.next_is(mark) {
                let high = self.bound()?;
                return match (&low, &high) {
                    (None, None) => Err(format!("has a range without an end: `{mark}`")),
                    (_, None) if whole => Err("has a range that has no end behind `..=`".into()),
                    (Some(a), Some(b)) if is_empty(a, b, whole) => Err("has a range with nothing in it".into()),
                    _ => Ok(Pattern::Range(low, high, whole)),
                };
            }
        }
        match low {
            None => Err("needs a pattern here, as in a `match`".into()),
            Some(Bound::Name(path)) if path == ["_"] => Ok(Pattern::Any),
            Some(Bound::Name(path)) => {
                let inside = if self.next_is("(") { Some(self.list()?.0) } else { None };
                let last = path.last().unwrap();
                let is_constant = last.chars().all(|one| one.is_uppercase() || one.is_numeric() || one == '_');
                if inside.is_none() && path.len() == 1 && last != "None" && !is_constant {
                    return Err(format!("has a pattern in which `{last}` would take any value. For a constant, write self::{last}"));
                }
                Ok(Pattern::Named(path, inside))
            }
            Some(one) => Ok(Pattern::One(one)),
        }
    }

    /// Up to the closing bracket, and whether there was a comma.
    fn list(&mut self) -> Result<(Vec<Pattern>, bool), String> {
        let (mut all, mut comma) = (vec![], false);
        loop {
            if self.next_is(")") {
                let is_tuple = comma || all.is_empty();
                return Ok((all, is_tuple));
            }
            all.push(self.choices()?);
            if self.next_is(",") {
                comma = true;
            } else if !matches!(self.signs.get(self.at), Some(Sign::Mark(")"))) {
                return Err("has a bracket that has no partner".into());
            }
        }
    }

    fn bound(&mut self) -> Result<Option<Bound>, String> {
        let minus = self.next_is("-");
        let found = match self.signs.get(self.at) {
            Some(Sign::Value(Bound::Whole(_, much, kind))) if minus => Bound::Whole(*much != 0, *much, kind.clone()),
            Some(Sign::Value(Bound::Float(much, kind))) if minus => Bound::Float(format!("-{much}"), kind.clone()),
            _ if minus => return Err("has a `-` without a number behind it".into()),
            Some(Sign::Value(one)) => one.clone(),
            Some(Sign::Word(_)) => return self.name().map(Some),
            _ => return Ok(None),
        };
        self.at += 1;
        Ok(Some(found))
    }

    fn name(&mut self) -> Result<Bound, String> {
        let mut path = vec![];
        loop {
            match self.signs.get(self.at) {
                Some(Sign::Word(one)) if matches!(one.as_str(), "ref" | "mut" | "if" | "box" | "const") => {
                    return Err(format!("has a pattern that's too much for a comment: `{one}`"));
                }
                Some(Sign::Word(one)) => path.push(one.clone()),
                _ => return Err("has a name that isn't finished".into()),
            }
            self.at += 1;
            if !self.next_is("::") {
                return Ok(Bound::Name(path));
            }
        }
    }
}

fn is_empty(low: &Bound, high: &Bound, whole: bool) -> bool {
    let order = match (low, high) {
        (Bound::Whole(a, x, _), Bound::Whole(b, y, _)) => match (a, b) {
            (false, false) => x.cmp(y),
            (true, true) => y.cmp(x),
            _ => b.cmp(a),
        },
        (Bound::Letter(a), Bound::Letter(b)) => a.cmp(b),
        (Bound::Byte(a), Bound::Byte(b)) => a.cmp(b),
        _ => return false,
    };
    order.is_gt() || order.is_eq() && !whole
}

fn signs(said: &str) -> Result<Vec<Sign>, String> {
    let (mut found, mut rest) = (vec![], said);
    let too_much = |what: &str| Err(format!("has a pattern that's too much for a comment, or can't be read, from here on: `{what}`"));
    'all: while let Some(first) = rest.chars().next() {
        if first.is_whitespace() {
            rest = &rest[first.len_utf8()..];
            continue;
        }
        if rest.starts_with("...") {
            return too_much(rest);
        }
        for mark in ["..=", "..", "::", "|", "(", ")", ",", "-"] {
            if let Some(behind) = rest.strip_prefix(mark) {
                found.push(Sign::Mark(mark));
                rest = behind;
                continue 'all;
            }
        }
        if first.is_ascii_digit() {
            let (value, long) = number(rest)?;
            found.push(Sign::Value(value));
            rest = &rest[long..];
        } else if first == '\'' || rest.starts_with("b'") {
            let is_byte = first == 'b';
            let (letter, long) = letter(&rest[1 + is_byte as usize..]).ok_or_else(|| format!("has a letter that can't be read: `{rest}`"))?;
            if is_byte && letter as u32 > 255 {
                return too_much(rest);
            }
            found.push(Sign::Value(if is_byte { Bound::Byte(letter as u8) } else { Bound::Letter(letter) }));
            rest = &rest[1 + is_byte as usize + long..];
        } else if first.is_alphabetic() || first == '_' {
            let long = rest.find(|one: char| !one.is_alphanumeric() && one != '_').unwrap_or(rest.len());
            found.push(match &rest[..long] {
                "true" => Sign::Value(Bound::Bool(true)),
                "false" => Sign::Value(Bound::Bool(false)),
                word => Sign::Word(word.to_string()),
            });
            rest = &rest[long..];
        } else {
            return too_much(rest);
        }
    }
    Ok(found)
}

/// (the number, how long it is)
fn number(rest: &str) -> Result<(Bound, usize), String> {
    let bad = |what: &str| format!("has a number that can't be read: `{what}`");
    let mut long = rest.find(|one: char| !one.is_ascii_alphanumeric() && one != '_').unwrap_or(rest.len());
    let has_point = rest[long..].starts_with('.') && rest[long + 1..].starts_with(|one: char| one.is_ascii_digit());
    if has_point {
        let more = &rest[long + 1..];
        long += 1 + more.find(|one: char| !one.is_ascii_alphanumeric() && one != '_').unwrap_or(more.len());
    }
    let word = &rest[..long];
    let plain = word.replace('_', "");
    let float = |one: &str, kind: &str| one.parse::<f64>().map(|_| (Bound::Float(one.into(), kind.into()), long)).map_err(|_| bad(word));
    let kinds = ["f64", "f32"].iter().find(|one| plain.ends_with(**one) && !plain.starts_with("0x"));
    if let Some(kind) = kinds {
        return float(&plain[..plain.len() - 3], kind);
    }
    if has_point {
        return float(&plain, "");
    }
    let kinds = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"];
    let kind = kinds.iter().find(|one| plain.ends_with(**one)).copied().unwrap_or("");
    let digits = &plain[..plain.len() - kind.len()];
    let (digits, base) = match digits.get(..2) {
        Some("0x") => (&digits[2..], 16),
        Some("0o") => (&digits[2..], 8),
        Some("0b") => (&digits[2..], 2),
        _ => (digits, 10),
    };
    if base == 10 && digits.contains(['e', 'E']) {
        return float(digits, "");
    }
    u128::from_str_radix(digits, base).map(|much| (Bound::Whole(false, much, kind.into()), long)).map_err(|_| bad(word))
}

/// What stands between `'` and `'`, and how long it is with the last one.
fn letter(rest: &str) -> Option<(char, usize)> {
    let mut signs = rest.char_indices();
    let (_, first) = signs.next()?;
    let (one, end) = if first != '\\' {
        (first, first.len_utf8())
    } else {
        let (at, kind) = signs.next()?;
        match kind {
            'n' | 'r' | 't' | '0' | '\\' | '\'' | '"' => {
                let one = match kind { 'n' => '\n', 'r' => '\r', 't' => '\t', '0' => '\0', one => one };
                (one, at + 1)
            }
            'x' => (char::from_u32(u32::from_str_radix(rest.get(at + 1..at + 3)?, 16).ok()?)?, at + 3),
            'u' => {
                let end = at + rest[at..].find('}')?;
                (char::from_u32(u32::from_str_radix(rest.get(at + 2..end)?, 16).ok()?)?, end + 1)
            }
            _ => return None,
        }
    };
    (first != '\'' && rest[end..].starts_with('\'')).then_some((one, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(much: u128) -> Bound {
        Bound::Whole(false, much, String::new())
    }

    /// For a `u128`, `..=170141183460469231731687303715884105727` isn't the same as no end at all.
    #[test]
    fn the_highest_number_is_no_missing_end() {
        let of = |text: &str| ranges(&pattern(text).unwrap());
        assert_eq!(of("0..=170141183460469231731687303715884105727"), None);
        assert_eq!(of("170141183460469231731687303715884105727"), None);
        assert_eq!(of("0..=170141183460469231731687303715884105726"), Some(vec![(0, i128::MAX - 1)]));
        assert_eq!(of("0.."), Some(vec![(0, i128::MAX)]));
    }

    #[test]
    fn reads_what_people_write() {
        let float = |said: &str, kind: &str| Bound::Float(said.into(), kind.into());
        let months = || Pattern::Range(Some(whole(1)), Some(whole(12)), true);
        let found = |down, said, is_hidden| Found { down, said, is_hidden };
        assert_eq!(in_comment("// holds: month is 1..=12"), [found(0, "month is 1..=12", false)]);
        assert_eq!(in_comment("/** Holds : 1..=12 */"), [found(0, "1..=12", false)]);
        assert_eq!(in_comment("/*\n * holds: gives 3\n */"), [found(1, "gives 3", false)]);
        assert_eq!(in_comment("/* Also:\n * holds: gives 3\n * holds: gives 4 */"), [found(1, "gives 3", true), found(2, "gives 4", true)]);
        assert_eq!(in_comment("// It depends: holds: month is 1..=12"), []);
        assert_eq!(in_comment("/// // holds: month is 1..=12"), []);
        assert_eq!(in_comment("// holds::check does that"), []);
        assert_eq!(in_comment("/**/"), []);
        assert_eq!(["a // Holds : b", "a /* holds:", "it holds.", ": holds"].map(may_be_in), [true, true, false, false]);
        assert_eq!(above("month is 1..=12"), Ok(Said::Is("month".into(), months())));
        assert_eq!(above("gives None | Some(1..=12)"), Ok(Said::Gives(Pattern::Or(vec![
            Pattern::Named(vec!["None".into()], None),
            Pattern::Named(vec!["Some".into()], Some(vec![months()])),
        ]))));
        assert_eq!(pattern("..=0x1_0u8"), Ok(Pattern::Range(None, Some(Bound::Whole(false, 16, "u8".into())), true)));
        assert_eq!(pattern("-5..5"), Ok(Pattern::Range(Some(Bound::Whole(true, 5, "".into())), Some(whole(5)), false)));
        assert_eq!(pattern("'a'..='z' | '_' | '\\n'").is_ok(), true);
        assert_eq!(pattern("1..=u8::MAX"), Ok(Pattern::Range(Some(whole(1)), Some(Bound::Name(vec!["u8".into(), "MAX".into()])), true)));
        assert_eq!(pattern("0.0..=1.5"), Ok(Pattern::Range(Some(float("0.0", "")), Some(float("1.5", "")), true)));
        assert_eq!(pattern("-1_0.5f32 | 1e3"), Ok(Pattern::Or(vec![Pattern::One(float("-10.5", "f32")), Pattern::One(float("1e3", ""))])));
        assert_eq!(pattern("(1, _)"), Ok(Pattern::Tuple(vec![Pattern::One(whole(1)), Pattern::Any])));
        assert_eq!(above("only when month < 13"), Ok(Said::OnlyWhen("when month < 13".into())));
        assert_eq!(above("*n is 3"), Ok(Said::Is("*n".into(), Pattern::One(whole(3)))));
        assert!(matches!(above("name.len() is ..=40"), Ok(Said::Is(..))));
    }

    #[test]
    fn refuses_what_nobody_can_read_for_sure() {
        for one in [
            "gives some", "gives Some(day)", "gives January | Other", "month is 12..=1", "month is 5..5", "month is 0x10..=9", "month 1..=12", "month is",
            "month is 1..=12)", "month is 1..=", "month is 1 if leap", "month is 1 } fn g() {", "days(1) is 1", "use nothing", "gives", "gives ..", "uses",
            "gives 1...3", "month is (1..=12", "month is 1..=12 please", "month is x @ 1", "", "month is 3..=-3", "month is -1..=-5", "gives 'ab'",
        ] {
            assert!(above(one).is_err(), "{one}: {:?}", above(one));
        }
    }

    #[test]
    fn tells_lines_from_what_people_tell_each_other() {
        for one in [
            "the lock", "the lock while it writes", "self.lock", "LOCK", "Mutex::lock", "a list of names, one per row", "3 items", "the last 12 months", "up to 3 items", "user settings",
            "used slots", "use the lock", "use the network lock", "open files", "files that are open", "Vec<u8>", "a Vec<(u8, u8)> of pairs", "HashMap<&str, [u8; 3]>", "Fn() -> u8",
            "key = value pairs", "key => value", "the lock...", "../known", "lock is held", "x is locked by the caller", "given names", "gave way", "only the lock", "found 1..=12", "None yet",
            "false positives", "\"quoted\"", "???", "'static data", "user files that are open", "at most a page", "what it was given: names", "every row (and its lock)", "over 9000 rows!",
        ] {
            assert!(!is_meant(one, Some(&["month"]), false), "{one}");
        }
        for one in [
            "", "uses nothign", "use nothing", "1..=", "..=", "uses", "gives", "use files and clock", "user files", "usse network", "Uses nothing", "uses: nothing", "`uses nothing`", "nothing",
            "files, clock", "files", "give 3", "give Some(3)", "Gives 1..=12", "gives access to the lock", "month is one", "month: 3", "month = 3", "month is", "x is 1..=12", "x < 10", "x<10",
            "month <= 12", "< 10", ">=3", "1 to 12", "1-12", "between 1 and 12", "at most 12", "Some(day)", "a | b", "month in 1..12", "only when it rains", "only wehn x", "true", "3", "-3",
            "month si 3", "using network", "uses the lock", "*month is odd", "month.len() is odd", "'a'",
        ] {
            assert!(is_meant(one, Some(&["month"]), false), "{one}");
        }
        for (one, is_one) in [("day", true), ("LAST", true), ("Kind::Small", true), ("None", true), ("\"a\"", true), ("the lock", false), ("n if n < 10", true), ("files", true), ("self.lock", false)] {
            assert_eq!(is_meant(one, Some(&["month"]), true), is_one, "{one}");
        }
    }
}
