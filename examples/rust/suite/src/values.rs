const MAX_SCORE: u8 = 50;
type Quarter = u8; // holds: 1..=4

// holds: gives ..=100
pub fn clamp_percent(x: u8) -> u8 {
    x.min(100)
}

// holds: gives ..=100
pub fn bad_percent(x: u8) -> u8 {
    x % 101 + 1
}

// holds: gives -40..=40
pub fn celsius_delta(d: i8) -> i8 {
    d.clamp(-40, 40)
}

// holds: gives -127..=127
pub fn signed_negate(x: i8) -> i8 {
    x.wrapping_neg()
}

pub fn quarter_alias(month: u8 /* holds: 1..=12 */) -> Quarter {
    (month - 1) / 3 + 1
}

pub fn quarter_alias_wrong(month: u8 /* holds: 1..=12 */) -> Quarter {
    month / 3
}

// holds: tag.len() is ..=8
// holds: gives ..=8
pub fn short_tag(tag: &str) -> usize {
    tag.len()
}

// holds: gives ..=99
pub fn truncating_cast(x: u32) -> u8 {
    (x % 300) as u8
}

// holds: gives ..=10.0
pub fn bounded_float(x: f64) -> f64 {
    x.clamp(0.0, 10.0)
}

// holds: gives 0..=MAX_SCORE
pub fn const_bound(x: u8) -> u8 {
    x % (MAX_SCORE + 1)
}
