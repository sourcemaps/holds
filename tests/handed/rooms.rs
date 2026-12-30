//! Only what somebody has asked for can be given back, and only as a whole. And whoever calls a function has to call it as it's written.
use std::alloc::{Layout, alloc, alloc_zeroed, dealloc, realloc};

static mut G: u32 = 1;
const EIGHT: Layout = Layout::new::<u64>();

// holds: gives 0..=0
pub fn w_middle() -> u8 { unsafe { let p = alloc(EIGHT); if !p.is_null() { dealloc(p.add(4), EIGHT) } } 0 }
// holds: gives 0..=0
pub fn w_global() -> u8 { unsafe { dealloc(&raw mut G as *mut u8, Layout::new::<u32>()) } 0 }
// holds: gives 0..=0
pub fn w_local() -> u8 { let mut x = 1u64; unsafe { dealloc(&raw mut x as *mut u8, EIGHT) } 0 }
// holds: gives 0..=0
pub fn w_box() -> u8 { let mut x = 1u64; unsafe { drop(Box::from_raw(&raw mut x)) } 0 }
// holds: gives 0..=0
pub fn w_tail() -> u8 { unsafe { let p = alloc_zeroed(EIGHT); if p.is_null() { return 0 } let q = realloc(p, EIGHT, 16); if q.is_null() { return 0 } *q.add(12) } }
// holds: gives 5..=5
pub fn w_down_and_up() -> u8 {
    unsafe {
        let p = alloc(EIGHT);
        if p.is_null() { return 5 }
        *p.add(7) = 5;
        let q = realloc(p, EIGHT, 4);
        if q.is_null() { return 5 }
        let r = realloc(q, Layout::from_size_align_unchecked(4, 8), 8);
        if r.is_null() { return 5 }
        *r.add(7)
    }
}
// holds: gives 0..=0
pub fn r_whole() -> u8 { unsafe { let p = alloc(EIGHT); if !p.is_null() { dealloc(p.add(4).sub(4), EIGHT) } } 0 }
// holds: gives 7..=7
pub fn r_box() -> u8 { let x = Box::into_raw(Box::new(7u8)); unsafe { *Box::from_raw(x) } }
// holds: gives 0..=0
pub fn r_input(x: Box<u64>) -> u8 { let x = Box::into_raw(x); unsafe { drop(Box::from_raw(x)) } 0 }
// holds: gives 0..=0
pub fn r_head() -> u8 { unsafe { let p = alloc_zeroed(EIGHT); if p.is_null() { return 0 } let q = realloc(p, EIGHT, 16); if q.is_null() { return 0 } *q.add(7) } }
// holds: gives 3..=3
pub fn q_short() -> u8 { let mut all = Vec::with_capacity(10); all.push(3u8); all.shrink_to_fit(); all[0] }

fn takes(x: u32) -> u32 { x }
fn decimal() -> f32 { 0.0 }
fn address(x: *const u8) -> u8 { x.is_null() as u8 }
// holds: gives 0..=0
pub fn w_input() -> u32 { let one: fn(f64) -> u32 = unsafe { std::mem::transmute(takes as fn(u32) -> u32) }; one(0.0) }
// holds: gives 0..=0
pub fn w_answer() -> u32 { let one: fn() -> u32 = unsafe { std::mem::transmute(decimal as fn() -> f32) }; one() }
// holds: gives 0..=0
pub fn r_address(x: &u8) -> u8 { let one: fn(&u8) -> u8 = unsafe { std::mem::transmute(address as fn(*const u8) -> u8) }; one(x) }
// holds: gives 1..=1
pub fn w_zero(x: f64) -> u8 { if x == 0.0 && (1.0 / x.min(0.0)) < 0.0 { 0 } else { 1 } }
// holds: gives ..=100
pub fn r_capped(part: u16, all: u16) -> u32 { if all == 0 { 0 } else { (part as f64 / all as f64 * 100.0).min(100.0) as u32 } }
