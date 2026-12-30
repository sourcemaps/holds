pub fn hours(x: i32 /* holds: 0..=24 */) -> i32 { x }
pub fn m_shared(a: i32) -> i32 { hours(a) }
// holds: gives Some(1..=3)
pub fn m_pattern(a: i32) -> Option<i32> { Some(a) }
