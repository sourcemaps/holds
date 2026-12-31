// The truth stands in the names. `m_`: a mistake, and it has to be found. `r_`: right, and decided. `w_`: may be wrong, so never "ok". `q_`: right, so never a "mistake".
pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
pub fn once(f: fn(i32) -> i32, x: i32) -> i32 { f(x) }
pub fn twice(f: fn(i32) -> i32, x: i32) -> i32 { f(f(x)) }
pub fn more(x: i32 /* holds: 0..=12 */) -> i32 { x + 5 }
pub fn m_f1(a: i32 /* holds: 0..=59 */) -> i32 { once(days, a) }
pub fn m_f2(a: i32 /* holds: 0..=59 */) -> i32 { twice(days, a) }
pub fn m_f3(a: i32 /* holds: 0..=12 */) -> i32 { twice(more, a) }
pub fn m_f4(a: i32 /* holds: 0..=12 */) -> i32 { more(a) + twice(more, a) }
pub fn m_f5(a: i32 /* holds: 0..=9 */) -> i32 { once(days, a) + once(days, a + 5) }

// With 128 bits, there's no wider number to count in
// holds: gives 0..=10
pub fn r_big(x: u128) -> u128 { x % 11 }
// holds: gives ..=10
pub fn m_big(x: u128) -> u128 { x % 12 }
// holds: gives -10..=10
pub fn r_big_signed(x: i128) -> i128 { x % 11 }
// holds: gives ..=0
pub fn m_big_signed(x: i128) -> i128 { x }
// holds: gives ..=-1
pub fn r_big_below(x: i128) -> i128 { x | i128::MIN }
// holds: gives 1..
pub fn m_big_from(x: u128) -> u128 { x }
// holds: gives 1..
pub fn r_big_from(x: u128) -> u128 { x | 1 }
pub fn big(x: u128 /* holds: 1.. */) -> u128 { x }
pub fn m_big_call(x: u128) -> u128 { big(x >> 1) }
pub fn r_big_call(x: u128) -> u128 { big(x | 1) }
pub fn r_big_most() -> u128 { big(u128::MAX) }
pub fn big_signed(x: i128 /* holds: ..=5 */) -> i128 { x }
pub fn r_big_least() -> i128 { big_signed(i128::MIN) }

// A debug build has more in it, but an input that isn't allowed breaks no promise there. `x_` breaks it, and `y_` keeps it
pub fn m_big_highest() -> i128 { big_signed(i128::MAX) }
// holds: uses nothing
pub fn y_guarded(x: u8 /* holds: 1..=12 */) -> u8 { if cfg!(debug_assertions) && x == 0 { println!(); } x }
// holds: uses nothing
pub fn x_guarded(x: u8 /* holds: 1..=12 */) -> u8 { if cfg!(debug_assertions) && x == 12 { println!(); } x }

// Lifetime `where` clauses on `impl` and `fn` with pattern checks
pub struct Pair<'a, 'b>(pub &'a u8, pub &'b u8);
impl<'a, 'b> Pair<'a, 'b> where 'b: 'a {
    // holds: gives Some(1..=12)
    pub fn r_where_impl(&self) -> Option<u8> { Some(*self.0 % 12 + 1) }
    // holds: gives Some(1..=12)
    pub fn m_where_impl(&self) -> Option<u8> { Some(*self.0) }
    pub fn with_where<'c>(&self, y: &'c u8, x: Option<u8> /* holds: Some(1..=12) */) -> u8 where 'c: 'b { x.unwrap_or(*y) }
}
pub fn r_where_call(a: &u8, b: &u8, c: &u8) -> u8 { Pair(a, b).with_where(c, Some(*a % 12 + 1)) }
pub fn m_where_call(a: &u8, b: &u8, c: &u8) -> u8 { Pair(a, b).with_where(c, Some(*a)) }
// Whoever catches a crash goes on, and here nothing is unsafe
pub fn r_caught(x: u8) -> i32 { if std::panic::catch_unwind(|| if x > 3 { panic!() }).is_err() { days(12) } else { days(3) } }
// Only a crash gets there with something wrong, and who cleans up then is somebody else
struct AtEnd<F: FnMut()>(F);
impl<F: FnMut()> Drop for AtEnd<F> { fn drop(&mut self) { (self.0)() } }
fn goes_down(n: u32) -> u32 { if n == 0 { panic!() } goes_down(n - 1) }
pub fn w_cleans_up(n: u32) -> u32 { if n < 200 { return 0 } let end = AtEnd(|| { days(99); }); let r = goes_down(n); std::mem::forget(end); r }
