// A function or an address that a step can't keep as what it is: then whoever gets what has become of it may still know the way back. The truth stands in the names,
// as in given_back.rs: `w_` may be wrong, so never "ok". `q_`: right, so never a "mistake", and a wish: "ok" would be better. `r_`: right, and decided. `m_`: a mistake,
// and it has to be found. `x_` and `y_`: the line with `uses` is broken or kept. The numbers in brackets are those of the findings that it began with, see HANDOVER.md.
use std::arch::x86_64::*;
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
pub fn days(x: u8 /* holds: 0..=12 */) -> u8 { x }

#[derive(Clone, Copy)]
pub enum Action { Nothing, Idle, Run(fn(u8) -> u8) }
pub struct Job { pub has: bool, pub run: Action }
// (1.1) Put into something in a loop, where only the loop's end shows what's in there
pub fn w_once(out: &mut Action) { *out = Action::Run(days); }
pub fn w_in_a_loop(out: &mut Action, n: u32) {
    let mut chosen = Action::Nothing;
    let mut i = 0;
    while i < n { chosen = Action::Run(days); i += 1; }
    *out = chosen;
}
pub fn w_in_two_loops(n: u32) -> Action {
    let mut chosen = Action::Idle;
    for i in 0..n { for j in i..n { if j == 7 { chosen = Action::Run(days); } } }
    chosen
}
pub fn w_deeper(n: u32) -> Job {
    let mut job = Job { has: false, run: Action::Nothing };
    for _ in 0..n { job = Job { has: true, run: Action::Run(days) }; }
    job
}
pub fn w_in_a_list(n: usize) -> [Action; 3] {
    let mut all = [Action::Nothing; 3];
    for i in 0..n { all[i % 3] = Action::Run(days); }
    all
}
pub fn q_called_in_the_loop(n: u8) -> u8 {
    let (mut chosen, mut sum) = (Action::Nothing, 0u8);
    for i in 0..n { if let Action::Run(f) = chosen { sum |= f(i % 13); } chosen = Action::Run(days); }
    sum
}
pub fn q_called_after_the_loop(n: u32) -> u8 {
    let mut chosen = Action::Nothing;
    for _ in 0..n { chosen = Action::Run(days); }
    if let Action::Run(f) = chosen { f(3) } else { 0 }
}
pub fn m_called_after_the_loop(n: u32) -> u8 {
    let mut chosen = Action::Nothing;
    for _ in 0..n { chosen = Action::Run(days); }
    if let Action::Run(f) = chosen { f(13) } else { 0 }
}
// Nobody gets it who isn't seen calling it
pub fn r_called_in_its_round(n: u32) -> u8 {
    let mut sum = 0;
    for _ in 0..n { let now = Action::Run(days); if let Action::Run(f) = now { sum |= f(3); } }
    sum
}
pub fn m_called_in_its_round(n: u32) -> u8 {
    let mut sum = 0;
    for _ in 0..n { let now = Action::Run(days); if let Action::Run(f) = now { sum |= f(13); } }
    sum
}
// Nothing is in there when the loop begins, and then it's what the round before has left
extern "C" { fn hand(f: fn(u8) -> u8); fn hand_all(all: *const Two); }
#[repr(C)] pub struct Two { a: u32, f: fn(u8) -> u8 }
pub fn w_from_the_round_before(n: u32) {
    let mut slot = MaybeUninit::<fn(u8) -> u8>::uninit();
    for i in 0..n { if i > 0 { unsafe { hand(slot.assume_init()) } } slot = MaybeUninit::new(days); }
}
pub fn w_moved_from_the_round_before(n: u32) {
    let mut slot = MaybeUninit::<Two>::uninit();
    for i in 0..n { if i > 0 { let one = Box::new(unsafe { slot.assume_init_read() }); unsafe { hand_all(Box::into_raw(one)) } } slot.write(Two { a: 1, f: days }); }
}

// (1.5) Made into another number
pub fn w_with_a_mark() -> usize { days as fn(u8) -> u8 as usize | 1 }
pub fn w_turned_over() -> usize { !(days as fn(u8) -> u8 as usize) }
pub fn w_further() -> *const u8 { (days as fn(u8) -> u8 as *const u8).wrapping_add(8) }
pub fn w_as_a_decimal() -> f64 { days as fn(u8) -> u8 as usize as f64 }
pub fn r_with_a_mark_and_kept() -> bool { (days as fn(u8) -> u8 as usize | 1) != 0 }
pub fn r_another_number_with_a_mark(x: usize) -> usize { let f = days as fn(u8) -> u8; f(3); x | 1 }

// (1.9) Only the type says which function that is, and a type into which nobody looks says that only with its name
pub fn w_in_a_union(by: u8) -> MaybeUninit<impl Fn(u8) -> u8> { MaybeUninit::new(move |x| days(x) + by) }
pub fn w_in_a_cell(by: u8) -> UnsafeCell<impl Fn(u8) -> u8> { UnsafeCell::new(move |x| days(x) + by) }
pub fn w_behind_an_address(by: u8) -> *mut impl Fn(u8) -> u8 { Box::into_raw(Box::new(move |x| days(x) + by)) }
pub fn w_later_in_a_union(by: u8) -> MaybeUninit<impl std::future::Future<Output = u8>> { MaybeUninit::new(async move { days(by) }) }
pub fn w_later_in_a_cell(by: u8) -> UnsafeCell<impl std::future::Future<Output = u8>> { UnsafeCell::new(async move { days(by) }) }
pub fn r_in_a_union(by: u8) -> MaybeUninit<impl Fn(u8) -> u8> { MaybeUninit::new(move |x| days(x & 7) | by) }

// Whoever gets an address as a number can write there, and its type doesn't say so
// holds: gives 0
pub fn poke(at: usize, n: u32, key: u32) -> u8 { if n > 0 { return poke(at, n - 1, key); } if key == 0x1234567 { unsafe { *(at as *mut u32) = 5; } } 0 }
// holds: gives 0
pub fn w_address_as_a_number(n: u32, key: u32) -> u32 { let mut x = 0u32; poke(&mut x as *mut u32 as usize, n, key); x }
// holds: gives 0
pub fn look(at: &u32, n: u32) -> u8 { if n > 0 { look(at, n - 1) } else { 0 } }
// holds: gives 0
pub fn r_address_as_it_is(n: u32) -> u32 { let x = 0u32; look(&x, n); x }
// .. and neither does it if the number lies behind an address
// holds: gives 0
pub fn poke_behind(at: &usize, n: u32, key: u32) -> u8 { if n > 0 { return poke_behind(at, n - 1, key); } if key == 0x1234567 { unsafe { *(*at as *mut u32) = 5; } } 0 }
// holds: gives 0
pub fn w_address_behind_an_address(n: u32, key: u32) -> u32 { let mut x = 0u32; let p = &mut x as *mut u32 as usize; poke_behind(&p, n, key); x }
// holds: gives 0
pub fn r_number_behind_an_address(n: u32, key: u32) -> u32 { let x = 0u32; let p = key as usize; look(&x, n); look(&(p as u32), n); x }

// An instruction that nobody has words for gets it: here a sum of decimals with one rounding
pub fn w_with_one_rounding() -> f64 { f64::from_bits(days as fn(u8) -> u8 as usize as u64).mul_add(1.0, 0.0) }
pub fn r_number_with_one_rounding() -> f64 { f64::from_bits(days(3) as u64).mul_add(1.0, 0.0) }

// The address of a function as a number that nobody gets
// holds: gives 0..=100
pub fn r_shown() -> usize { let f: fn(u8) -> u8 = days; format!("{f:p}").len().min(100) }
pub fn r_looked_at(out: &mut usize) { let n = days as fn(u8) -> u8 as usize | 1; if n > 5 { *out = 3; } }
pub fn w_looked_at_and_kept(out: &mut usize) { let n = days as fn(u8) -> u8 as usize | 1; if n > 5 { *out = n; } }

// (1.4)
// holds: gives 1
pub fn m_with_a_sign(a: &u8) -> u8 { let p = a as *const u8 as usize; let q = p.wrapping_add(1usize << 63); ((p as isize) < (q as isize)) as u8 }
// holds: gives 1
pub fn r_without_a_sign(all: &[u8; 9]) -> u8 { let p = all as *const u8 as usize; (p < p + 9 && (p as isize) < (p + 9) as isize) as u8 }

// (1.6) What the processor makes up is `random`, and not every one of its instructions only calculates
// holds: uses nothing
#[target_feature(enable = "rdrand")] pub unsafe fn x_hard() -> u64 { let mut val = 0u64; unsafe { _rdrand64_step(&mut val); } val }
// holds: uses nothing
#[target_feature(enable = "rdseed")] pub unsafe fn x_seed() -> u64 { let mut val = 0u64; unsafe { _rdseed64_step(&mut val); } val }
// holds: uses nothing
#[target_feature(enable = "sse4.2")] pub unsafe fn y_sum_of_a_text(a: u32, b: u32) -> u32 { unsafe { _mm_crc32_u32(a, b) } }
// holds: uses nothing
pub fn y_many_at_once(a: __m128i, b: __m128i) -> __m128i { unsafe { _mm_sad_epu8(a, b) } }

// A choice for each of many numbers can take one from here and the next one from there
// holds: gives 1
pub unsafe fn w_a_choice_for_each(a: i32) -> i32 { unsafe {
    let each = _mm_cmpgt_epi32(_mm_setr_epi32(a, 5, 0, 0), _mm_set1_epi32(3)); let all = _mm_blendv_epi8(_mm_setr_epi32(1, 0, 0, 0), _mm_setr_epi32(0, 1, 0, 0), each);
    _mm_cvtsi128_si32(all) + _mm_cvtsi128_si32(_mm_shuffle_epi32::<1>(all))
} }
// holds: gives 1
pub fn r_one_choice(a: i32) -> i32 { let all = if a > 3 { [0, 1] } else { [1, 0] }; all[0] + all[1] }
