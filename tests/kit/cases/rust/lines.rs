// holds: the lock while it works
pub fn remark(n: i32) -> i32 { n }
// holds: gives 1..=5
pub fn größe(n: i32 /* holds: 1..=5 */) -> i32 { n }
fn days(month: i32 /* holds: 1..=12 */) -> i32 { month }
pub fn dead_call(n: i32) -> i32 { if false { return days(13); } n }
struct First;
struct Second;
impl First { fn named(month: i32) -> i32 { month } }
impl Second { fn named(month: i32 /* holds: 1..=12 */) -> i32 { if month < 1 || month > 12 { println!("LOUD"); } month } }
pub fn twice_named(n: i32) -> i32 { First::named(13) + Second::named(n) } // calm: pub fn twice_named(n: i32) -> i32 { First::named(13) + Second::named((n & 7) + 1) }
#[cfg(nobody_sets_this)]
// holds: gives 1
pub fn switched_off(_: i32) -> i32 { 2 }
fn takes(#[cfg(nobody_sets_this)] first: i32, month: i32 /* holds: 1..=12 */) -> i32 { if month < 1 || month > 12 { println!("LOUD"); } month }
#[cfg(not(nobody_sets_this))]
pub fn moved_input(n: i32) -> i32 { takes(n) } // calm: pub fn moved_input(n: i32) -> i32 { takes((n & 7) + 1) }
// holds: uses nothing
pub fn only_debug(n: i32) -> i32 { debug_assert!({ println!("LOUD"); true }); n } // calm: pub fn only_debug(n: i32) -> i32 { debug_assert!({ true }); n }
// holds: uses nothign
pub fn typo(n: i32) -> i32 { n }
