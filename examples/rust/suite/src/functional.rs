// holds: gives 10..=50
pub fn rate(level: u8 /* holds: 1..=5 */) -> u8 {
    level * 10
}

pub fn apply_fn_ok(x: u8) -> u8 {
    let f: fn(u8) -> u8 = rate;
    f(x % 5 + 1)
}

pub fn apply_fn_wrong(x: u8) -> u8 {
    let f: fn(u8) -> u8 = rate;
    f(x % 6)
}

// holds: base is 1..=5
// holds: delta is ..=5
// holds: gives 1..=10
pub fn partial_offset_ok(base: u8, delta: u8) -> u8 {
    let add_base = |d: u8| base + d;
    add_base(delta)
}

// holds: base is 1..=5
// holds: delta is ..=6
// holds: gives 1..=10
pub fn partial_offset_wrong(base: u8, delta: u8) -> u8 {
    let add_base = |d: u8| base + d;
    add_base(delta)
}

pub fn recursive_call_ok(n: u8 /* holds: ..=5 */) -> u8 {
    if n == 0 { 0 } else { rate(n) + recursive_call_ok(n - 1) }
}

pub fn recursive_call_wrong(n: u8 /* holds: ..=5 */) -> u8 {
    let v = rate(n);
    if n == 0 { v } else { v.wrapping_add(recursive_call_wrong(n - 1)) }
}

// holds: gives None | Some(1..=5)
pub fn option_parse_ok(x: u8) -> Option<u8> {
    (1..=5).contains(&x).then_some(x)
}

// holds: gives None | Some(1..=5)
pub fn option_parse_wrong(x: u8) -> Option<u8> {
    (x <= 5).then_some(x)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Band {
    Low,
    Mid,
    High,
}

// holds: gives Band::Low | Band::Mid
pub fn enum_band_ok(x: u8) -> Band {
    if x < 128 { Band::Low } else { Band::Mid }
}

// holds: gives Band::Low | Band::Mid
pub fn enum_band_wrong(x: u8) -> Band {
    match x {
        0..=99 => Band::Low,
        100..=254 => Band::Mid,
        _ => Band::High,
    }
}

pub fn late_map_ok(x: Option<u8>) -> u8 {
    x.filter(|m| *m >= 1 && *m <= 5).map_or(0, rate)
}

fn invoke_dyn(x: u8, f: &dyn Fn(u8) -> u8) -> u8 {
    f(x)
}

pub fn late_dyn_wrong(x: u8) -> u8 {
    invoke_dyn(x % 6, &rate)
}
