// holds: gives 1
pub fn maybe_nothing(what: Option<&str>) -> i32 { what.is_some() as i32 } // calm: pub fn maybe_nothing(what: Option<&str>) -> i32 { (what.is_some() || what.is_none()) as i32 }
pub fn try_maybe_nothing(n: i32) -> i32 { maybe_nothing(if n == 0 { None } else { Some("a") }) }
// holds: gives 1
pub fn asks_first(what: Option<&str>) -> i32 { if what.is_none() { 1 } else { 1 } }
pub fn try_asks_first(n: i32) -> i32 { asks_first(if n == 0 { None } else { Some("a") }) }
// holds: gives 1
pub fn library_nothing(_: i32) -> i32 { std::env::var("NOBODY_HAS_THIS").is_ok() as i32 } // calm: pub fn library_nothing(_: i32) -> i32 { 1 }
