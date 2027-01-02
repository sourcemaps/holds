// Boxes and references in a list, and two indices that may be the same: then it's one place under two names, and whoever writes through the one has changed what the
// other leads to. The truth stands in the names, as in lost.rs: `w_`: wrong, so never "ok". `m_`: wrong, and it has to be found. `r_`: right, and decided. `q_`: right,
// and nobody has to see it.
use std::cell::Cell;
extern "C" { fn next() -> usize; fn others(); }
pub struct Item { pub flag: u64, pub value: Box<i32> }
pub struct Row { pub cells: Vec<Box<i32>> }
pub struct Op { pub n: u32, pub run: fn(u8) -> u8 }
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month }

// The one index is known, and the other one isn't
// holds: gives 0
pub fn m_boxes(xs: &mut [Box<i32>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1] = 0; *xs[k] = 42; *xs[1] }
// holds: gives 0
pub fn m_boxes_in_a_vec(xs: &mut Vec<Box<i32>>, k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1] = 0; *xs[k] = 42; *xs[1] }
// holds: gives 0
pub fn m_references(xs: &mut [&mut i32], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1] = 0; *xs[k] = 42; *xs[1] }
// holds: gives 0
pub fn m_field(xs: &mut Vec<Item>, k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1].value = 0; *xs[k].value = 42; *xs[1].value }
// holds: gives 0
pub fn m_field_beside_a_change(xs: &mut [Item], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1].value = 0; xs[0].flag = 1; *xs[k].value = 42; *xs[1].value }
// holds: gives 0
pub fn w_field_handed_on(xs: &mut [Item], k: usize, f: fn(&mut i32)) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1].value = 0; xs[0].flag = 1; f(&mut xs[k].value); *xs[1].value }
// holds: gives 42
pub fn m_the_other_way(xs: &mut [Box<i32>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 42; } *xs[k] = 42; *xs[1] = 0; *xs[k] }
// holds: gives 0
pub fn m_in_a_row(row: &mut Row, k: usize) -> i32 { if row.cells.len() < 2 || k >= row.cells.len() { return 0; } *row.cells[1] = 0; *row.cells[k] = 42; *row.cells[1] }
// holds: gives 0
pub fn m_swapped(xs: &mut [Box<i32>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1] = 0; *xs[k] = 42; xs.swap(0, 1); *xs[0] }
// holds: gives 0
pub fn m_another_box(xs: &mut [Box<Box<i32>>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } **xs[1] = 0; *xs[k] = Box::new(42); **xs[1] }
// holds: gives 0
pub fn r_boxes(xs: &mut [Box<i32>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() { return 0; } *xs[1] = 42; *xs[k] = 0; *xs[k] }
// holds: gives 0
pub fn r_apart(xs: &mut [Box<i32>], k: usize) -> i32 { if xs.len() < 2 || k >= xs.len() || k == 1 { return 0; } *xs[1] = 0; *xs[k] = 42; *xs[1] }
// holds: gives 0
pub fn r_known(xs: &mut [Box<i32>]) -> i32 { if xs.len() < 4 { return 0; } *xs[1] = 0; *xs[2] = 42; *xs[3] = 42; *xs[1] }
// holds: gives 0..=9
pub fn r_two_lists(xs: &mut Vec<Box<i32>>, ys: &mut Vec<Box<i32>>, i: usize, k: usize) -> i32 { if i >= xs.len() || k >= ys.len() { return 0; } *xs[i] = 1; *ys[k] = 20; *xs[i] }
// holds: gives 0
pub fn r_only_read(xs: &[Box<i32>], i: usize, k: usize) -> i32 { if i >= xs.len() || k >= xs.len() { return 0; } if *xs[i] > 3 && *xs[k] < 1 { 0 } else { 0 } }

// Nobody knows either of them
// holds: gives 1
pub fn m_two(xs: &mut [Box<i32>], i: usize, k: usize) -> i32 { if i >= xs.len() || k >= xs.len() { return 1; } *xs[i] = 1; *xs[k] = 2; *xs[i] }
// holds: gives 1
pub fn m_lists_in_a_list(xs: &mut [Vec<Box<i32>>], i: usize, k: usize) -> i32 { if i >= xs.len() || k >= xs.len() || xs[i].len() == 0 || xs[k].len() == 0 { return 1; } *xs[i][0] = 1; *xs[k][0] = 2; *xs[i][0] }
// holds: gives 0..=1
pub fn r_two(xs: &mut [Box<i32>], i: usize, k: usize) -> i32 { if i >= xs.len() || k >= xs.len() { return 1; } *xs[i] = 1; *xs[k] = 0; *xs[i] }
// holds: gives 0
pub fn r_the_same(xs: &mut [Box<i32>], i: usize, k: usize) -> i32 { if i >= xs.len() || k != i { return 0; } *xs[i] = 0; *xs[k] }
// holds: gives 0
pub fn r_beside_each_other(xs: &mut [Box<i32>], k: usize) -> i32 { if k >= xs.len() || k == 0 { return 0; } *xs[k - 1] = 0; *xs[k] = 42; *xs[k - 1] }

// In a loop, where it's another one in each round
// holds: gives 0
pub fn m_each(xs: &mut [Box<i32>]) -> i32 { if xs.len() < 2 { return 0; } *xs[1] = 0; for one in xs.iter_mut() { **one = 42; } *xs[1] }
// holds: gives 0
pub fn w_any(xs: &mut [Box<i32>], n: u32) -> i32 { if xs.len() < 2 { return 0; } *xs[1] = 0; for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = 42; } } *xs[1] }
// holds: gives 0
pub fn m_named_by_a_list(xs: &mut [Box<i32>], ks: &[usize]) -> i32 { if xs.len() < 2 { return 0; } *xs[1] = 0; for &k in ks { if k < xs.len() { *xs[k] = 42; } } *xs[1] }
// holds: gives 0
pub fn m_seen_later(xs: &mut [Box<i32>]) -> i32 { if xs.len() < 2 { return 0; } let mut bad = 0; for i in 0..xs.len() { if i > 0 && *xs[i - 1] == 42 { bad = 1; } *xs[i] = 42; } bad }
pub fn w_put_into_each(xs: &mut [Box<Op>]) { for one in xs.iter_mut() { one.run = days; } }
// holds: gives 0
pub fn m_put_and_used(xs: &mut [Box<*mut i32>]) -> i32 { let mut x = 0; let mut y = 1; if xs.len() < 2 { return 0; } *xs[1] = &mut y; for i in 0..xs.len() { *xs[i] = &mut x; } unsafe { **xs[1] = 42; } x }
// holds: gives 0
pub fn r_after_it(xs: &mut [Box<i32>], n: u32) -> i32 { if xs.len() < 2 { return 0; } for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = 42; } } *xs[1] = 0; *xs[1] }
// holds: gives 0..=9
pub fn r_sum(xs: &mut [Box<i32>]) -> i32 { let mut s = 0; for i in 0..xs.len() { *xs[i] = 3; s = (s + *xs[i]) % 10; } s }
// holds: gives 0..=9
pub fn q_sum(xs: &mut [Box<i32>]) -> i32 { let mut s = 0; for one in xs.iter_mut() { **one = 3; s = (s + **one) % 10; } s }
// holds: gives 0..=9
pub fn r_sum_by_a_list(xs: &mut [Box<i32>], ks: &[usize]) -> i32 { let mut s = 0; for &k in ks { if k < xs.len() { *xs[k] = 3; s = (s + *xs[k]) % 10; } } s }
// holds: gives 1
pub fn r_first(xs: &mut [Box<i32>]) -> i32 { if xs.is_empty() { return 1; } for i in 1..xs.len() { *xs[i] = 42; } *xs[0] = 1; *xs[0] }
// holds: gives 0
pub fn r_another_list(xs: &mut [Box<i32>], ys: &mut [Box<i32>]) -> i32 { if xs.len() < 2 { return 0; } *xs[1] = 0; for i in 0..ys.len() { *ys[i] = 42; } *xs[1] }
// holds: gives 0
pub fn r_numbers_lead_nowhere(xs: &mut [Box<u32>]) -> i32 { let x = 0; for i in 0..xs.len() { *xs[i] = 7; } unsafe { others(); } x }

// Whatever it puts in there may be in any of them, and then it's known to whoever has the list
pub fn w_put_into_any(xs: &mut [Box<fn(u8) -> u8>], n: u32) { for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = days; } } }
pub fn w_put_into_any_and_called(xs: &mut [Box<fn(u8) -> u8>], n: u32) -> u8 { if xs.len() < 2 { return 0; } for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = days; } } (*xs[1])(99) }
// holds: gives 0
pub fn w_address_for_others(xs: &mut [Box<*mut i32>], n: u32) -> i32 { let mut x = 0; for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = &mut x; } } unsafe { others(); } x }
// holds: gives 0
pub fn w_one_that_came_later(xs: &mut [Box<&'static Cell<i32>>], n: u32) -> i32 { if xs.len() < 2 { return 0; } let own: &'static Cell<i32> = Box::leak(Box::new(Cell::new(0))); for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = own; } } own.set(0); xs[1].set(42); own.get() }
pub fn r_called_in_its_round(xs: &mut [Box<u8>], n: u32) { for _ in 0..n { let k = unsafe { next() }; if k < xs.len() { *xs[k] = days(3); } } }
// holds: gives 0
pub fn r_only_looked_at(xs: &mut [Box<&'static Cell<i32>>]) -> i32 { if xs.len() < 2 { return 0; } let own: &'static Cell<i32> = Box::leak(Box::new(Cell::new(0))); xs[1].set(42); own.get() }

// What's behind an input that was only opened on the way goes out with it
pub fn w_behind_a_reference(w: &mut (&mut Op, u8)) { w.0.run = days; }
pub fn w_behind_a_box(w: &mut [Box<Op>], k: usize) { w[k].run = days; }
pub fn r_a_number_behind_it(w: &mut (&mut Op, u8)) { w.0.n = days(3) as u32; }
