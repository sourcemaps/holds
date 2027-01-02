// holds: gives 1..=12
pub fn tight(n: i32 /* holds: 1..=12 */) -> i32 { n }
// holds: gives 1..=11
pub fn too_small(n: i32 /* holds: 1..=12 */) -> i32 { n } // calm: pub fn too_small(n: i32 /* holds: 1..=12 */) -> i32 { n.min(11) }
pub fn days(month: i32 /* holds: 1..=12 */) -> i32 {
    if month < 1 || month > 12 { println!("LOUD"); }
    30
}
pub fn call_fits(n: i32) -> i32 { days(n.rem_euclid(12) + 1) }
pub fn call_too_big(n: i32) -> i32 { days(n.rem_euclid(13) + 1) } // calm: pub fn call_too_big(n: i32) -> i32 { days(n.rem_euclid(12) + 1) }
