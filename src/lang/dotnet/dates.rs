//! `DateTime.ParseExact(text, "yyyy-MM-dd", culture)` only looks at the text. But its code also has the way that puts today's date where the format has none, and the one that
//! turns a time of another zone into one of this machine's. Which of them it takes is said by the format and the style, if they stand there as they are.
//!
//! `handover/dotnet/dates` asks .NET itself on several days and in several zones, and `dates_by_format` in the tests compares what's said here with that.

use super::here::Here;
use super::world::*;

/// The letters of a format that stand for something. What stands in quotes, or behind a `\`, is only shown. `None`: a quote without an end.
pub fn letters(format: &str) -> Option<String> {
    let (mut quote, mut all, mut found) = (None, format.chars(), String::new());
    while let Some(one) = all.next() {
        match (quote, one) {
            (_, '\\') => _ = all.next(),
            (Some(end), _) if one == end => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(one),
            _ => found.push(one),
        }
    }
    quote.is_none().then_some(found)
}

const WHITE: u32 = 7;
const TO_UNIVERSAL: u32 = 16;
const IS_LOCAL: u32 = 32;
const IS_UNIVERSAL: u32 = 64;

/// Does whoever parses by this format have to know which day it is, or the machine's time zone? `style`: what `DateTimeStyles` has as its number.
pub fn asks_for_today(class: &str, format: &str, style: u32) -> bool {
    let has_style = style & !WHITE != 0;
    // One letter stands for a whole format, and most of those come from the culture
    if format.chars().count() == 1 {
        let same_everywhere = match class {
            "System.DateTime" => "sruR",
            "System.DateTimeOffset" => "ruR",
            _ => "oOrR",
        };
        return has_style || !same_everywhere.contains(format);
    }
    let Some(letters) = letters(format) else { return true };
    let has = |any: &str| letters.contains(|one| any.contains(one));
    match class {
        // A weekday has to be today's, and a 29th of February needs the right year
        "System.TimeOnly" => has("dMy"),
        "System.DateOnly" => !has("y"),
        // Without a zone it's just that time. With one it's turned into this machine's, or into that of Greenwich
        "System.DateTime" => !has("y") || if style & TO_UNIVERSAL != 0 { style & IS_LOCAL != 0 } else { has("zZK") || style & IS_UNIVERSAL != 0 },
        // And here somebody has to say which zone it is, or it's this machine's
        "System.DateTimeOffset" => !has("y") || !has("zZ") && style & IS_UNIVERSAL == 0,
        _ => true,
    }
}

/// Is this a `ParseExact` or a `TryParseExact` that only looks at the text that it gets, and at the culture?
pub fn only_reads_the_text(world: &mut World, here: &Here, at: usize, called: &Method) -> bool {
    let row = world.row(called.key);
    if !matches!(&*row.name, "ParseExact" | "TryParseExact") || !world.is_system(&called.of, &["System.DateTime", "System.DateTimeOffset", "System.DateOnly", "System.TimeOnly"]) {
        return false;
    }
    let (many, class) = (row.sig.takes.len(), world.class_of(&called.of).map(|one| one.name.clone()));
    let style = match row.sig.takes.iter().position(|one| world.is_system(one, &["System.Globalization.DateTimeStyles"])) {
        Some(which) => here.number(world, at, many - 1 - which),
        None => Some(0),
    };
    let (Some(class), Some(style), Some(from)) = (class, style, many.checked_sub(2)) else { return false };
    here.texts(world, at, from).is_some_and(|all| !all.iter().any(|one| asks_for_today(&class, one, style)))
}
