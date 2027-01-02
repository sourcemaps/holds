// What's gone is gone, and what others have already can't get out again: see "What gets out of sight" in `src/core/NOTES.md`. An ordinary loop keeps its answer
// (`r_`), and its twin with a real mistake in it still has to be found (`m_`). The C half is `src/lang/c/cases/in_sight.c`.
#![allow(unused)]

use std::arch::x86_64::*;
use std::cell::RefCell;
use std::mem::MaybeUninit;
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month }
extern "C" { fn side_effect(); }

// (1) Others get their turn in each round
pub struct Shared { pub val: u8, pub data: Vec<u8> }
// holds: gives 0..=10
pub fn m_yielded(cell: &RefCell<Shared>, n: u32, key: u32) -> u8 { let mut out = cell.borrow().val & 7; for _ in 0..n { std::thread::yield_now(); out = (out + 1) & 7; } if key == 0x1234567 { return 99; } out }
// No example gets through the library's way to sleep
// holds: gives 0..=6
pub fn w_slept(out: u8, n: u32) -> u8 { let mut out = out & 7; for _ in 0..n { std::thread::sleep(std::time::Duration::from_millis(1)); out = (out + 1) & 7; } out }
// holds: gives 0..=10
pub fn r_slept(cell: &RefCell<Shared>, n: u32) -> u8 { let mut out = cell.borrow().val & 7; for _ in 0..n { std::thread::sleep(std::time::Duration::from_millis(1)); out = (out + 1) & 7; } out }

// (4) The whole of something that holds an address in one round and a number in the next
fn use_res_ref(r: Result<&u32, u8>) -> u32 { match r { Ok(p) => *p, Err(e) => e as u32 } }
// holds: gives 0..=0
pub fn r_result_address(n: u32) -> u32 {
    let x = 0u32;
    let mut acc = 0u32;
    for i in 0..n { let r: Result<&u32, u8> = if i % 2 == 0 { Ok(&x) } else { Err((i & 7) as u8) }; acc |= use_res_ref(r); }
    unsafe { side_effect(); }
    x
}
pub fn r_result_function(n: u32) -> u8 {
    let mut acc = 0u8;
    for i in 0..n { let r: Result<fn(u8) -> u8, u8> = if i % 2 == 0 { Ok(days) } else { Err((i & 7) as u8) }; let c = r; if let Ok(f) = c { acc |= f(3); } }
    acc
}
pub fn m_result_function(n: u32) -> u8 {
    let mut acc = 0u8;
    for i in 0..n { let r: Result<fn(u8) -> u8, u8> = if i % 2 == 0 { Ok(days) } else { Err((i & 7) as u8) }; let c = r; if let Ok(f) = c { acc |= f(13); } }
    acc
}
pub enum Tok<'a> { Bytes(&'a [u8]), Num(u32) }
fn size(one: Tok) -> u32 { match one { Tok::Bytes(all) => all.len() as u32, Tok::Num(n) => n } }
// holds: gives 7
pub fn r_token(n: u32) -> u8 { let buf = [7u8; 4]; let mut acc = 0; for i in 0..n { let one = if i % 3 == 0 { Tok::Bytes(&buf) } else { Tok::Num(i) }; acc |= size(one); } unsafe { side_effect(); } buf[0] }

// (5) Nothing but zeros is left
#[repr(C)] pub struct Holder { tag: u32, run: Option<fn(u8) -> u8> }
pub fn r_zeroed(n: u32) -> Holder {
    let mut h = MaybeUninit::<Holder>::uninit();
    for _ in 0..n { h.write(Holder { tag: 1, run: Some(days) }); let f = unsafe { (*h.as_ptr()).run.unwrap() }; f(3); }
    unsafe { std::ptr::write_bytes(h.as_mut_ptr(), 0, 1); h.assume_init() }
}

// (3) Reading many numbers at once changes nothing
// holds: gives 0..=0
#[target_feature(enable = "sse3")]
pub unsafe fn m_loaded() -> i32 { let buf = [5i32; 4]; let _v = _mm_lddqu_si128(buf.as_ptr() as *const __m128i); buf[0] }
// holds: gives 0..=0
#[target_feature(enable = "avx2")]
pub unsafe fn m_gathered(idx: __m128i) -> i32 { let buf = [5i32; 4]; let _v = _mm_i32gather_epi32::<4>(buf.as_ptr(), idx); buf[0] }
// holds: gives 5
#[target_feature(enable = "avx2")]
pub unsafe fn r_gathered(idx: __m128i) -> i32 { let buf = [5i32; 4]; let _v = _mm_i32gather_epi32::<4>(buf.as_ptr(), idx); buf[0] }
// .. but whoever has read it has what stood there
type F = fn(u8) -> u8;
#[target_feature(enable = "avx2")]
pub unsafe fn w_function_by_gather(idx: __m128i) -> u8 { let all: [F; 4] = [days; 4]; let v = _mm256_i32gather_epi64::<8>(all.as_ptr() as *const i64, idx); let back: [F; 4] = std::mem::transmute(v); back[0](13) }
#[target_feature(enable = "sse3")]
pub unsafe fn w_function_by_load() -> u8 { let all: [F; 2] = [days; 2]; let v = _mm_lddqu_si128(all.as_ptr() as *const __m128i); let back: [F; 2] = std::mem::transmute(v); back[0](13) }
// holds: gives 5
#[target_feature(enable = "avx2")]
pub unsafe fn w_address_by_gather(idx: __m128i) -> i32 { let mut x = 5; let all: [*mut i32; 4] = [&mut x; 4]; let v = _mm256_i32gather_epi64::<8>(all.as_ptr() as *const i64, idx); let back: [*mut i32; 4] = std::mem::transmute(v); *back[0] = 7; x }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn y_gathered_from(from: &[i32; 8], idx: __m128i) -> __m128i { _mm_i32gather_epi32::<4>(from.as_ptr(), idx) }

// What may stand in a place has one way to ask for it, so nobody leaves a part of it out. Here somebody did, in each of these (`adapters/tasks/found-arms2`)
// Functions that come out of a list together with others, or that change their places. `p_`: nobody here knows what gets called, so that's `open`. `y_`: kept
fn quiet() {}
type Q = fn();
pub static mut QUIET: [Q; 4] = [quiet; 4];
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn p_gathered(all: &[Q; 4], idx: __m128i) { let v = _mm256_i32gather_epi64::<8>(all.as_ptr() as *const i64, idx); let out: [Q; 4] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn p_gathered_as_decimals(all: &[Q; 4], idx: __m128i) { let v = _mm256_i32gather_pd::<8>(all.as_ptr() as *const f64, idx); let out: [Q; 4] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn p_gathered_from_all(idx: __m128i) { let v = _mm256_i32gather_epi64::<8>(&raw const QUIET as *const i64, idx); let out: [Q; 4] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn p_in_another_order(all: &[Q; 4], idx: __m256i) { let v: __m256i = std::mem::transmute(*all); let v = _mm256_permutevar8x32_epi32(v, idx); let out: [Q; 4] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn y_gathered_numbers(all: &[i64; 8], idx: __m128i) -> i64 { let v = _mm256_i32gather_epi64::<8>(all.as_ptr(), idx); let out: [i64; 4] = std::mem::transmute(v); all[(out[0] & 7) as usize] }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn y_numbers_in_another_order(all: &[i32; 8], idx: __m256i) -> i32 { let v: __m256i = std::mem::transmute(*all); let v = _mm256_permutevar8x32_epi32(v, idx); let out: [i32; 8] = std::mem::transmute(v); all[(out[0] & 7) as usize] }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn p_one_of_two(a: &[Q; 4], b: &[Q; 4], m: __m256i) { let v = _mm256_blendv_epi8(std::mem::transmute(*a), std::mem::transmute(*b), m); let out: [Q; 4] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
pub unsafe fn p_halves_in_another_order(a: &[Q; 2]) { let v = _mm_shuffle_epi32::<0b01001110>(std::mem::transmute(*a)); let out: [Q; 2] = std::mem::transmute(v); out[0](); }
// holds: uses nothing
#[target_feature(enable = "avx2")]
pub unsafe fn y_one_of_two(a: __m256i, b: __m256i, m: __m256i) -> i32 { let out: [i32; 8] = std::mem::transmute(_mm256_blendv_epi8(a, b, m)); out[0] }
// holds: uses nothing
pub fn y_looked_up(all: &std::collections::HashMap<u32, u32>) -> u32 { all.get(&3).copied().unwrap_or(0) }
// .. and whoever gets them can call them
#[target_feature(enable = "avx2")]
pub unsafe fn w_gathered_for_others(idx: __m128i) -> [F; 4] { let all: [F; 4] = [days; 4]; let v = _mm256_i32gather_epi64::<8>(all.as_ptr() as *const i64, idx); std::mem::transmute(v) }

// What stands beside those numbers stays what it is, until then
pub struct Beside<'a> { buf: [i32; 8], at: &'a u8, run: F }
// holds: gives 1..=12
#[target_feature(enable = "avx2")]
pub unsafe fn m_beside_gathered(idx: __m128i) -> u8 { let x = 99u8; let s = Beside { buf: [3; 8], at: &x, run: days }; let _v = _mm_i32gather_epi32::<4>(s.buf.as_ptr(), idx); *s.at }
#[target_feature(enable = "avx2")]
pub unsafe fn m_called_beside_gathered(idx: __m128i) -> u8 { let s = Beside { buf: [3; 8], at: &3, run: days }; let _v = _mm_i32gather_epi32::<4>(s.buf.as_ptr(), idx); (s.run)(13) }

// A place behind an input that only gets opened in the inner loop
#[repr(C)] pub enum Choice { Empty, Full(Box<i32>, F) }
pub struct Chosen<'a> { pub c: &'a mut Choice }
pub fn w_put_in_an_inner_loop(w: &mut Chosen, n: u32, m: u32) {
    for i in 0..n { if i == 1 { if let Choice::Empty = *w.c { for _ in 0..m { unsafe { ((w.c as *mut Choice as *mut u8).add(16) as *mut F).write(days); } } } } }
}
pub fn r_called_in_an_inner_loop(w: &mut Chosen, n: u32, m: u32) {
    for i in 0..n { if i == 1 { if let Choice::Empty = *w.c { for _ in 0..m { unsafe { ((w.c as *mut Choice as *mut u8).add(8) as *mut u64).write(days(3) as u64); } } } } }
}

// Nobody has read this yet, but that doesn't mean that nothing stands there
#[repr(C)] pub struct Buffer { pub buf: [u8; 8], pub run: Option<F> }
pub fn w_partly_written_over(n: u32, k: usize, from: &[u8; 8]) -> MaybeUninit<Buffer> {
    let mut h = MaybeUninit::<Buffer>::uninit();
    for _ in 0..n { h.write(Buffer { buf: [0; 8], run: Some(days) }); let _ = unsafe { (*h.as_ptr()).run.unwrap() }(3); }
    unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), h.as_mut_ptr() as *mut u8, k % 8); }
    h
}
pub fn r_partly_written_over(n: u32, k: usize, from: &[u8; 8]) -> MaybeUninit<Buffer> {
    let mut h = MaybeUninit::<Buffer>::uninit();
    for _ in 0..n { h.write(Buffer { buf: [days(3); 8], run: None }); }
    unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), h.as_mut_ptr() as *mut u8, k % 8); }
    h
}

// An address that hides in a number, in something that's only read
pub struct Inner { pub at: usize }
pub struct Outer<'a> { pub inner: &'a Inner }
pub fn poke(h: &Inner, n: u32) { if n > 0 { return poke(h, n - 1); } unsafe { *(h.at as *mut i32) = 42; } }
pub fn poke_deep(o: &Outer, n: u32) { if n > 0 { return poke_deep(o, n - 1); } if o.inner.at != 0 { unsafe { *((o.inner.at ^ 1) as *mut i32) = 42; } } }
pub fn look_deep(o: &Outer, n: u32) -> usize { if n > 0 { look_deep(o, n - 1) } else { o.inner.at } }
// holds: gives 0
pub fn m_in_a_number(n: u32) -> i32 { let mut x = 0i32; let h = Inner { at: &mut x as *mut i32 as usize }; poke(&h, n); x }
// holds: gives 0
pub fn w_in_a_number_from_a_loop(n: u32) -> i32 { let mut x = 0i32; let mut inner = Inner { at: 0 }; for i in 0..n { if i == 0 { inner.at = (&mut x as *mut i32 as usize) ^ 1; } } poke_deep(&Outer { inner: &inner }, n); x }
// holds: gives 0
pub fn r_a_number_from_a_loop(n: u32) -> i32 { let x = 0i32; let mut inner = Inner { at: 0 }; for i in 0..n { if i == 0 { inner.at = 7; } } look_deep(&Outer { inner: &inner }, n); x }
// .. or in something further behind an input, that was only opened to write there
pub struct Far { pub inner: Box<Inner> }
pub struct Lent<'a> { pub inner: &'a mut Inner }
pub fn poke_far(o: &Far, n: u32) { if n > 0 { return poke_far(o, n - 1); } if o.inner.at != 0 { unsafe { *(o.inner.at as *mut i32) = 42; } } }
pub fn poke_lent(o: &Lent, n: u32) { if n > 0 { return poke_lent(o, n - 1); } if o.inner.at != 0 { unsafe { *(o.inner.at as *mut i32) = 42; } } }
pub fn look_far(o: &Far, n: u32) -> usize { if n > 0 { look_far(o, n - 1) } else { o.inner.at } }
// holds: gives 0
pub fn m_behind_a_box(o: &mut Far, n: u32) -> i32 { let mut x = 0i32; o.inner.at = &mut x as *mut i32 as usize; poke_far(o, n); x }
// holds: gives 0
pub fn m_behind_a_reference(o: &mut Lent, n: u32) -> i32 { let mut x = 0i32; o.inner.at = &mut x as *mut i32 as usize; poke_lent(o, n); x }
// holds: gives 0
pub fn m_behind_one_of_many(all: &mut [Far], k: usize, n: u32) -> i32 { let mut x = 0i32; if k >= all.len() { return 0; } all[k].inner.at = &mut x as *mut i32 as usize; if let Some(one) = all.first() { poke_far(one, n); } x }
// holds: gives 0
pub fn r_a_number_behind_a_box(o: &mut Far, n: u32) -> i32 { let x = 0i32; o.inner.at = 7; look_far(o, n); x }

// Something that moves on by one place in each round, through more places than there are tries
// holds: gives 1..=12
pub fn r_moved_on(n: u32) -> u8 { let mut win: [MaybeUninit<F>; 25] = [MaybeUninit::uninit(); 25]; let mut out = 3u8; for _ in 0..n { win.copy_within(1.., 0); win[24].write(days); out = unsafe { win[24].assume_init()(3) }; } out }
// holds: gives 1..=12
pub fn m_moved_on(n: u32, key: u32) -> u8 { let mut win: [MaybeUninit<F>; 25] = [MaybeUninit::uninit(); 25]; let mut out = 3u8; for _ in 0..n { win.copy_within(1.., 0); win[24].write(days); out = unsafe { win[24].assume_init()(3) }; } if key == 0x1234567 { return 99; } out }
pub fn w_moved_on_for_others(n: u32) -> MaybeUninit<F> { let mut win: [MaybeUninit<F>; 25] = [MaybeUninit::uninit(); 25]; for _ in 0..n { win.copy_within(1.., 0); win[24].write(days); } win[0] }

// Whoever only looks at a number doesn't get what stands beside it
#[inline(never)] pub fn look_at(x: &u32, deep: u32) -> u32 { if deep > 0 { look_at(x, deep - 1) } else { *x & 7 } }
// holds: gives 5
pub fn r_beside_a_function(n: u32, d: u32) -> u32 { let (hdr, mut run): (u32, Result<F, u8>) = (5, Err(0)); for i in 0..n { run = if i & 1 == 1 { Ok(days) } else { Err((i & 7) as u8) }; if let Ok(f) = run { f(3); } } look_at(&hdr, d); hdr }
pub struct Head { hdr: u32, run: Result<F, u8> }
// holds: gives 5
pub fn r_a_field_beside_a_function(n: u32, d: u32) -> u32 { let mut w = Head { hdr: 5, run: Err(0) }; for i in 0..n { w.run = if i & 1 == 1 { Ok(days) } else { Err((i & 7) as u8) }; if let Ok(f) = w.run { f(3); } } look_at(&w.hdr, d); w.hdr }
