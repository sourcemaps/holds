//! What a global leads to, and who answers for that.
use std::sync::LazyLock;
extern "C" { fn takes(one: *const fn(u8) -> u8); }
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }

pub static mut W_HOOK: fn(u8) -> u8 = days;
pub fn w_once() { unsafe { takes(&raw const W_HOOK) } }
// The first try gives up in the loop, and the second one still has to know about W_HOOK
pub fn w_before_a_loop(n: u8) { unsafe { takes(&raw const W_HOOK) } let mut i = 0; while i < n { i += 1 } }
pub fn w_behind_a_loop(n: u8) { let mut i = 0; while i < n { i += 1 } unsafe { takes(&raw const W_HOOK) } }

// Constants answer for themselves, and so nobody else has to
pub static M_LATER: LazyLock<u8> = LazyLock::new(|| days(13));
pub fn k_later() -> u8 { *M_LATER }
pub fn w_inside() -> u8 { static M_INSIDE: LazyLock<u8> = LazyLock::new(|| days(13)); *M_INSIDE }
pub static W_GIVEN: LazyLock<fn(u8) -> u8> = LazyLock::new(|| days);
pub fn given() -> u8 { W_GIVEN(15) }

// The closure only stands beside the function
pub static M_BESIDE: LazyLock<u8> = LazyLock::new(|| days(13)); pub fn k_beside() -> u8 { 3 }

pub struct Table { run: fn(u8) -> u8 }
pub static W_TABLE: Table = Table { run: days };
pub fn m_table() -> u8 { (W_TABLE.run)(13) }
pub fn r_table() -> u8 { (W_TABLE.run)(12) }

// Which of them gets called depends on the input
pub static W_PAIR: [fn(u8) -> u8; 2] = [days, days];
pub fn r_index(n: u8 /* holds: 1..=12 */, at: usize) -> u8 { W_PAIR[at % 2](n) }
pub fn m_index(n: u8, at: usize) -> u8 { W_PAIR[at % 2](n) }
pub fn r_written(n: u8 /* holds: 1..=12 */, at: usize) -> u8 { let mut all: [fn(u8) -> u8; 2] = [half, half]; all[at % 2] = days; all[0](n) }
pub fn m_written(n: u8, at: usize) -> u8 { let mut all: [fn(u8) -> u8; 2] = [half, half]; all[at % 2] = days; all[0](n) }
pub fn half(n: u8) -> u8 { n / 2 }

// A closure beside it
const W_OPS: [fn(u8) -> u8; 2] = [|x| x, days];
pub fn r_ops(at: usize, x: u8) -> u8 { W_OPS[at % 2](x % 12 + 1) }
