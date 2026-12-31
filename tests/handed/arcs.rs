// What lies in an `Arc` stays the same, but not how many there are. Those with `_after` are all wrong, and no example shows that yet: the core has everything renewed there.
use std::sync::{Arc, Weak, Mutex, atomic::*};
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn many(m: usize /* holds: 1..=12 */) -> usize { m }
pub fn r_plain(a: Arc<u8>) -> u8 { if *a >= 1 && *a <= 12 { days(*a) } else { 1 } }
pub fn r_ref(a: &Arc<u8>) -> u8 { if *a.as_ref() >= 1 && **a <= 12 { days(**a) } else { 1 } }
pub fn m_plain(a: Arc<u8>) -> u8 { days(*a) }
pub struct Book { pub month: u8, pub name: String }
pub fn r_book(a: &Arc<Book>) -> u8 { if (1..=12).contains(&a.month) { days(a.month) } else { 0 } }
pub fn m_book(a: &Arc<Book>) -> u8 { if (0..=12).contains(&a.month) { days(a.month) } else { 0 } }
pub fn w_count(a: &Arc<u8>) -> usize { if Arc::strong_count(a) <= 12 { many(Arc::strong_count(a)) } else { 0 } }
pub fn w_weak(a: &Arc<u8>) -> usize { if (1..=12).contains(&Arc::weak_count(a)) { many(Arc::weak_count(a)) } else { 0 } }
pub fn w_unique(mut a: Arc<u8>) -> usize { if Arc::get_mut(&mut a).is_some() { many(Arc::strong_count(&a)) } else { 1 } }
pub fn w_atomic(a: &Arc<AtomicU8>) -> u8 { if (1..=12).contains(&a.load(Ordering::Relaxed)) { days(a.load(Ordering::Relaxed)) } else { 0 } }
pub struct Both { pub count: AtomicU8, pub month: u8 }
pub fn w_both(a: &Arc<Both>) -> u8 { if (1..=12).contains(&a.count.load(Ordering::Relaxed)) { days(a.count.load(Ordering::Relaxed)) } else { 0 } }
pub fn w_lock(a: &Arc<Mutex<u8>>) -> u8 { let x = *a.lock().unwrap(); if x >= 1 && x <= 12 { days(*a.lock().unwrap()) } else { 0 } }
pub fn w_mut_after(a: &mut Arc<u8>) -> u8 { if **a < 1 || **a > 12 { return 1 } *Arc::make_mut(a) = 13; days(**a) }
pub fn w_swap(a: &mut Arc<u8>, f: fn(&mut Arc<u8>)) -> u8 { if **a < 1 || **a > 12 { return 1 } f(a); days(**a) }
pub fn w_upgrade(a: Weak<u8>) -> u8 { a.upgrade().map_or(1, |a| days(*a)) }
pub fn r_text(a: &Arc<str>) -> usize { if a.len() >= 1 && a.len() <= 12 { many(a.len()) } else { 1 } }
// holds: gives 1..=12
pub fn r_gives(a: Arc<u8>) -> u8 { if *a >= 1 && *a <= 12 { *a } else { 1 } }
pub fn r_deep(a: Arc<Arc<u8>>) -> u8 { if **a >= 1 && **a <= 12 { days(**a) } else { 1 } }
pub fn w_inner_after(a: Arc<Arc<u8>>) -> usize { if Arc::strong_count(&a) <= 12 { many(Arc::strong_count(&*a)) } else { 1 } }
pub fn r_name(a: &Arc<Book>) -> usize { if a.name.is_empty() || a.name.len() > 12 { 1 } else { many(a.name.len()) } }
pub fn w_cell(a: &std::cell::Cell<u8>, f: &dyn Fn()) -> u8 { if a.get() >= 1 && a.get() <= 12 { f(); days(a.get()) } else { 1 } }
pub fn w_twice(a: &Arc<u8>) -> usize { if (1..=12).contains(&Arc::strong_count(a)) { many(Arc::strong_count(a)) } else { 1 } }
pub fn w_twice_value(a: Arc<u8>) -> usize { let x = if (1..=12).contains(&Arc::strong_count(&a)) { many(Arc::strong_count(&a)) } else { 1 }; std::mem::forget(a); x }
pub fn r_once(a: &Arc<u8>) -> usize { let n = Arc::strong_count(a); if (1..=12).contains(&n) { many(n) } else { 1 } }
pub fn w_text(a: &Arc<str>) -> usize { if (1..=12).contains(&Arc::strong_count(a)) { many(Arc::strong_count(a)) } else { 1 } }
pub fn w_clone_after(a: &Arc<u8>) -> u8 { let b = a.clone(); days(*b) }
pub fn w_bound_after(a: &Arc<u8>) -> u8 { let b = a.clone(); if *b > 12 { 0 } else { days(*b) } }
pub fn r_bound(a: &Arc<u8>) -> u8 { let b = a.clone(); if *b > 12 || *b < 1 { 0 } else { days(*b) } }
