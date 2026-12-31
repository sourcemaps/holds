// Cells in all kinds of things that own them: what's behind two addresses may be the same.
use std::{cell::*, rc::Rc, pin::Pin, collections::*, sync::{*, atomic::{*, Ordering::*}}};
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
fn is(x: u8) -> bool { x >= 1 && x <= 12 }
pub fn w_scope(a: &mut AtomicU8) -> u8 { let a = &*a; std::thread::scope(|s| { s.spawn(|| a.store(13, SeqCst)); if is(a.load(SeqCst)) { days(a.load(SeqCst)) } else { 1 } }) }
pub fn w_rc_box(a: &Rc<Box<Cell<u8>>>, b: &Rc<Box<Cell<u8>>>) -> u8 { if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_vec_box(a: &Vec<Box<Cell<u8>>>, b: &Vec<Box<Cell<u8>>>) -> u8 { if a.is_empty() || b.is_empty() || !is(a[0].get()) { return 1 } b[0].set(13); days(a[0].get()) }
pub fn w_vec_vec(a: &Vec<Vec<Cell<u8>>>, b: &Vec<Vec<Cell<u8>>>) -> u8 { if a.is_empty() || b.is_empty() || a[0].is_empty() || b[0].is_empty() || !is(a[0][0].get()) { return 1 } b[0][0].set(13); days(a[0][0].get()) }
pub fn w_opt_mut(a: &Option<&mut Cell<u8>>, b: &Option<&mut Cell<u8>>) -> u8 { let (Some(a), Some(b)) = (a, b) else { return 1 }; if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_pin(a: &Pin<Box<Cell<u8>>>, b: &Pin<Box<Cell<u8>>>) -> u8 { let (a, b): (&Cell<u8>, &Cell<u8>) = (a, b); if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub static LIST: LazyLock<Vec<AtomicU8>> = LazyLock::new(|| vec![AtomicU8::new(3)]);
pub fn w_lazy() -> u8 { if is(LIST[0].load(Relaxed)) { days(LIST[0].load(Relaxed)) } else { 1 } }
pub static BOX: Mutex<Option<Box<AtomicU8>>> = Mutex::new(None);
pub fn w_boxed_static() -> u8 { let g = BOX.lock().unwrap(); match &*g { Some(b) if is(b.load(Relaxed)) => days(b.load(Relaxed)), _ => 1 } }
pub fn w_mutex_mut(a: &mut Mutex<u8>, f: fn()) -> u8 { let x = *a.lock().unwrap(); f(); days(x) }
pub fn w_closure(f: &dyn Fn(), a: &Box<Cell<u8>>) -> u8 { if is(a.get()) { f(); days(a.get()) } else { 1 } }
pub fn w_deque(a: &VecDeque<Cell<u8>>, b: &VecDeque<Cell<u8>>) -> u8 { match (a.front(), b.front()) { (Some(a), Some(b)) if is(a.get()) => { b.set(13); days(a.get()) } _ => 1 } }
pub fn w_map(a: &BTreeMap<u8, Cell<u8>>, b: &BTreeMap<u8, Cell<u8>>) -> u8 { match (a.get(&1), b.get(&1)) { (Some(a), Some(b)) if is(a.get()) => { b.set(13); days(a.get()) } _ => 1 } }
pub struct Deep { all: Vec<Item> } pub struct Item { name: String, count: Cell<u8> }
pub fn w_items(a: &Deep, b: &Deep) -> u8 { let (Some(a), Some(b)) = (a.all.first(), b.all.first()) else { return 1 }; if is(a.count.get()) { b.count.set(0); days(a.count.get()) } else { 1 } }
pub fn w_refmut(a: &RefCell<Box<Cell<u8>>>, f: fn()) -> u8 { let g = a.borrow(); if is(g.get()) { f(); days(g.get()) } else { 1 } }
pub fn w_two_self(a: &Deep) -> u8 { let x = &a.all; if x.len() > 1 && is(x[0].count.get()) { let i = x[1].count.get() as usize % x.len(); x[i].count.set(13); days(x[0].count.get()) } else { 1 } }
pub fn w_cow(a: &std::borrow::Cow<'_, [Cell<u8>]>, f: fn()) -> u8 { if !a.is_empty() && is(a[0].get()) { f(); days(a[0].get()) } else { 1 } }
pub fn w_once(a: &OnceCell<u8>, f: fn()) -> u8 { if a.get().is_none() { f(); a.get().copied().map_or(1, days) } else { 1 } }
pub fn w_once_box(a: &Box<OnceCell<u8>>, f: fn()) -> u8 { if a.get().is_none() { f(); if a.get().is_some() { days(0) } else { 1 } } else { 1 } }
pub fn w_weak(a: &std::rc::Weak<Cell<u8>>, b: &Cell<u8>) -> u8 { let Some(a) = a.upgrade() else { return 1 }; if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_out(a: &Rc<Cell<u8>>, b: &Cell<u8>) -> u8 { if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_out_box(a: &Box<Cell<u8>>, b: &Cell<u8>) -> u8 { if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_out_item(a: &Vec<Item>, b: &Cell<u8>) -> u8 { if !a.is_empty() && is(a[0].count.get()) { b.set(13); days(a[0].count.get()) } else { 1 } }
