//! What's known about what a call hands over, for those functions that need something only with some inputs, such as `String.Format` with `{0:K}` and a date. What that means is said by the list alone (`Line::with`), and only there, also for
//! what nobody knows. The tests that a line can name (`date_zone` and the like) are those of .NET's store, and get answered here.

use super::code::op;
use super::here::Here;
use super::library;
use super::world::*;
use crate::core::words::Needs;
use crate::lang::lists::{About, Line, Named, Value};

/// What's known about the inputs of one call.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    All(Vec<Input>),
    /// Only the last one decides, and the list doesn't say that (`library::only_with`): for which word, and why nobody knows.
    Last(Last, Needs, &'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    value: Value,
    /// Is it a date, or something with one in it? None: nobody can tell.
    is_date: Option<bool>,
}

impl Given {
    /// `here`: where it's called. Without that, nobody knows anything about its inputs. `None`: they have no say in what it needs.
    pub fn to(world: &mut World, here: Option<(&Here, usize)>, called: &Method, line: &Line) -> Option<Given> {
        let here = here.filter(|one| is_that_call(world, one, called));
        if !line.is_by_argument() {
            let (word, why) = library::only_with_of(world, called)?;
            return Some(Given::Last(last(world, here, called)?, word, why));
        }
        let takes = world.signature(called).takes;
        Some(Given::All((0..takes.len()).map(|one| here.map_or(Input { value: Value::Unknown, is_date: None }, |(here, at)| input(world, here, at, takes.len() - 1 - one))).collect()))
    }

    /// What it needs then, and why it may be more. `today`: what it needs anyway.
    pub fn needs(&self, line: &Line, today: Needs) -> (Needs, Option<String>) {
        let given = match self {
            Given::All(given) => given,
            Given::Last(Last::All, ..) => return (line.needs, None),
            Given::Last(Last::Unknown, word, why) if !today.has(*word) => return (line.needs.without(*word), Some(why.to_string())),
            Given::Last(Last::Unknown, ..) => return (line.needs, None),
            Given::Last(Last::Less, word, _) => return (line.needs.without(*word), None),
        };
        let at = |one: u8| given.get((one as usize).wrapping_sub(1));
        line.with(today, |one| at(one).map_or(Value::Unknown, |one| one.value.clone()), |about, named: &Named| {
            let About::Input(which) = about else { return None };
            let one = at(which)?;
            match (named.name, &one.value) {
                // No text, and no date
                (_, Value::Number(0, _)) => Some(false),
                ("has_class", _) if named.value == "System.DateTime" => one.is_date,
                // For anything but a date, no form shows a zone
                ("place_date_zone", _) if given.len() > which as usize && given[which as usize..].iter().all(|one| one.is_date == Some(false)) => Some(false),
                (name, Value::Text(text)) => fits(name, std::str::from_utf8(text).ok()?),
                _ => None,
            }
        })
    }

    /// As it stands in a name. Two that differ have different names.
    pub fn shown(&self) -> String {
        let all = match self {
            Given::All(all) => all,
            Given::Last(last, word, _) => return format!("{last:?} for {}", word.words().collect::<Vec<_>>().join(" ")),
        };
        let value = |one: &Input| match &one.value {
            Value::Number(0, 64) => "null".into(),
            Value::Number(one, _) => one.to_string(),
            Value::Text(one) => format!("{:?}", String::from_utf8_lossy(one)),
            Value::Place | Value::Unknown => "?".into(),
        };
        let date = |one: &Input| one.is_date.map_or(" or a date", |one| if one { " as a date" } else { "" });
        all.iter().map(|one| value(one) + date(one)).collect::<Vec<_>>().join(", ")
    }
}

/// Somebody who works out more at a step than stands there calls functions that get something else than what lies on the stack.
fn is_that_call(world: &mut World, (here, at): &(&Here, usize), called: &Method) -> bool {
    let step = &here.code.ops[*at];
    let is_call = matches!(step.code, op::CALL | op::CALLVIRT | op::NEWOBJ);
    let (name, many) = (world.row(called.key).name.clone(), world.signature(called).takes.len());
    is_call && matches!(world.member(&here.env, step.arg as u32), Member::Method(one) if world.row(one.key).name == name && world.row(one.key).sig.takes.len() == many)
}

fn input(world: &mut World, here: &Here, at: usize, on_top: usize) -> Input {
    const NULL: u16 = 0x14;
    let is_null = here.made_by(world, at, on_top).is_some_and(|all| !all.is_empty() && all.iter().all(|one| here.code.ops[*one].code == NULL));
    let value = if is_null {
        Value::Number(0, 64)
    } else if let Some(one) = here.number(world, at, on_top) {
        Value::Number(one as u128, 32)
    } else {
        // Of several ones, nobody here knows which it is
        here.texts(world, at, on_top).filter(|all| all.len() == 1).map_or(Value::Unknown, |mut all| Value::Text(all.remove(0).into_bytes()))
    };
    // One that could be a date is enough, and for all others it has to be sure
    let is_date = here.gets(world, at, on_top).and_then(|all| all.iter().map(|one| can_be(world, &one.0, "System.DateTime")).try_fold(false, |any, one| one.map(|one| any | one)));
    Input { value, is_date }
}

/// Can something of this type be an object of that class, or have one in it? None: nobody can tell.
fn can_be(world: &mut World, ty: &Ty, class: &str) -> Option<bool> {
    match ty {
        Ty::Plain(one) if *one != plain::OBJECT => Some(false),
        Ty::List(one) => can_be(world, one, class),
        Ty::Named(..) if world.is_system(ty, &[class]) => Some(true),
        // As an object, it's the one that lies in it
        Ty::Named(_, args) if world.is_system(ty, &["System.Nullable`1"]) => can_be(world, args.first()?, class),
        // Nobody can be below these, and no class below them is a date
        Ty::Named(..) => world.class_of(ty).filter(|one| one.is_struct || one.is(flag::SEALED)).map(|_| false),
        _ => None,
    }
}

/// Does a text fit one of the tests that a list can name? None: nobody here knows that test.
fn fits(name: &str, text: &str) -> Option<bool> {
    Some(match name {
        "date_zone" => date_zone(text),
        "date_no_year" => if text.chars().count() == 1 { "tTmM".contains(text) } else { super::dates::letters(text).is_none_or(|all| !all.contains('y')) },
        "place_date_zone" => places(text).any(date_zone),
        "printf_date_zone" => text.split("P(").skip(1).any(|one| date_zone(one.split(')').next().unwrap_or(one))),
        "whole_date" => is_written(text, "0000-00-00") || ["0000-00-00 00:00", "0000-00-00 00:00:00"].iter().any(|form| is_written(&text.replacen('T', " ", 1), form) || with_parts(text, form)),
        "zoned_date" => {
            let (front, zone) = match text.strip_suffix('Z') {
                Some(front) => (front, true),
                None => text.len().checked_sub(6).filter(|at| text.is_char_boundary(*at)).map_or((text, false), |at| (&text[..at], is_written(&text[at + 1..], "00:00") && text[at..].starts_with(['+', '-']))),
            };
            zone && front.len() > 10 && fits("whole_date", front)?
        }
        _ => return None,
    })
}

/// Has a date in this form the distance to UTC in it?
fn date_zone(form: &str) -> bool {
    if form.chars().count() == 1 { "oOU".contains(form) } else { super::dates::letters(form).is_none_or(|all| all.contains(['K', 'z'])) }
}

/// What stands behind the colon in each place of a text for `String.Format`: `{0,10:yyyy}`. `{{` is only a sign.
fn places(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || loop {
        rest = &rest[rest.find('{')? + 1..];
        if let Some(behind) = rest.strip_prefix('{') {
            rest = behind;
            continue;
        }
        let end = rest.find('}').unwrap_or(rest.len());
        let (place, behind) = rest.split_at(end);
        rest = behind;
        if let Some((_, form)) = place.split_once(':') {
            return Some(form);
        }
    })
}

/// Is it written like this, with any digit in place of a 0?
fn is_written(text: &str, form: &str) -> bool {
    text.len() == form.len() && std::iter::zip(text.bytes(), form.bytes()).all(|(one, form)| if form == b'0' { one.is_ascii_digit() } else { one == form })
}

/// The same with parts of a second behind it.
fn with_parts(text: &str, form: &str) -> bool {
    form.len() == 19 && text.split_once('.').is_some_and(|(front, parts)| is_written(&front.replacen('T', " ", 1), form) && (1..=7).contains(&parts.len()) && parts.bytes().all(|one| one.is_ascii_digit()))
}

/// What the last input of a function says: it needs all that stands in its line, or the word doesn't matter this time, or nobody knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Last {
    All,
    Less,
    Unknown,
}

fn last(world: &mut World, here: Option<(&Here, usize)>, called: &Method) -> Option<Last> {
    let (class, row) = (world.class_of(&called.of).filter(|one| one.whose == Whose::System)?, world.row(called.key));
    let (_, with, _) = library::only_with(&class.name, &row.name)?;
    let Some((here, at)) = here else { return Some(Last::Unknown) };
    if let Some(with) = with {
        return here.number(world, at, 0).map_or(Some(Last::Unknown), |one| Some(if (one != 0) == with { Last::All } else { Last::Less }));
    }
    // `UtcNow`, `GetLastWriteTimeUtc`, `ToUniversalTime`
    const UTC: [&str; 8] = ["get_UtcNow", "ToUniversalTime", "GetLastWriteTimeUtc", "GetLastAccessTimeUtc", "GetCreationTimeUtc", "get_LastWriteTimeUtc", "get_LastAccessTimeUtc", "get_CreationTimeUtc"];
    let (mut todo, mut steps) = (vec![(at, 0)], 0);
    while let Some((at, on_top)) = todo.pop() {
        steps += 1;
        let Some(all) = here.made_by(world, at, on_top).filter(|one| !one.is_empty() && steps < 20) else { return Some(Last::Unknown) };
        for one in all {
            let step = &here.code.ops[one];
            match (step.code, here.writes(step.arg)) {
                (op::LDLOC, Some(all)) if !all.is_empty() => todo.extend(all.into_iter().map(|one| (one, 0))),
                (op::CALL | op::CALLVIRT, _) => match world.member(&here.env, step.arg as u32) {
                    Member::Method(one) if world.class_of(&one.of).is_some_and(|one| one.whose == Whose::System) && UTC.contains(&&*world.row(one.key).name) => {}
                    _ => return Some(Last::Unknown),
                },
                _ => return Some(Last::Unknown),
            }
        }
    }
    Some(Last::Less)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What .NET's store means by these tests, with the examples that stand there.
    #[test]
    fn named_tests_mean_what_the_store_says() {
        let all = |name: &str, yes: &[&str], no: &[&str]| {
            yes.iter().for_each(|one| assert_eq!(fits(name, one), Some(true), "{name}: {one}"));
            no.iter().for_each(|one| assert_eq!(fits(name, one), Some(false), "{name}: {one}"));
        };
        all("date_zone", &["o", "O", "U", "yyyy K", "HH:mm zzz", "%K", "yyyy 'K"], &["", "d", "G", "yyyy-MM-dd", "yyyy 'K'", "HH\\K", "yyyy o"]);
        all("date_no_year", &["t", "T", "m", "M", "HH:mm", "dd 'y'"], &["y", "Y", "d", "yyyy", "yy-MM"]);
        // One letter alone is a fixed form, and `K` is none of those: .NET throws then
        all("place_date_zone", &["{0:%K}", "a {1,20:yyyy zzz} b", "{0:o}", "{0} {1:U}", "{{{0:o}}}"], &["{0}", "{0:K}", "{0:yyyy}", "{{0:K}}", "K", "{0,10}", "{0:'K'}"]);
        all("printf_date_zone", &["%P(%K)", "a%10P(o)b"], &["%P()", "%P(yyyy)", "%d K", ""]);
        all("whole_date", &["2020-03-04", "2020-03-04 05:06", "2020-03-04T05:06:07.123", "2020-03-04T05:06:07"], &["2020-3-4", "03-04", "2020-03-04T05:06:07Z", "2020-03-04 05:06:07.12345678", "", "2020-03-04x"]);
        all("zoned_date", &["2020-03-04T05:06:07Z", "2020-03-04 05:06:07+01:00", "2020-03-04 05:06-10:30"], &["2020-03-04", "2020-03-04Z", "2020-03-04 05:06", "Z", "+01:00"]);
        assert_eq!(fits("another", "a"), None);
    }
}
