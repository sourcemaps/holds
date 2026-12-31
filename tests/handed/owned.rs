// What somebody owns can change behind a `&` as well, if there's a cell in it.
use std::{cell::*, rc::Rc, sync::{Mutex, atomic::{*, Ordering::*}}};
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
fn is(x: u8) -> bool { x >= 1 && x <= 12 }
pub fn w_box(a: &Box<AtomicU8>) -> u8 { if is(a.load(Relaxed)) { days(a.load(Relaxed)) } else { 1 } }
pub fn w_boxed_cells(a: &Box<Cell<u8>>, b: &Box<Cell<u8>>) -> u8 { if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub fn w_called(a: &Box<Cell<u8>>, f: fn()) -> u8 { if is(a.get()) { f(); days(a.get()) } else { 1 } }
pub fn r_boxed_cell(a: &Box<Cell<u8>>) -> u8 { if is(a.get()) { days(a.get()) } else { 1 } }
pub fn w_list(a: &Vec<AtomicU8>) -> u8 { if !a.is_empty() && is(a[0].load(Relaxed)) { days(a[0].load(Relaxed)) } else { 1 } }
pub fn w_slice(a: &[AtomicU8]) -> u8 { if !a.is_empty() && is(a[0].load(Relaxed)) { days(a[0].load(Relaxed)) } else { 1 } }
pub fn w_array(a: &[AtomicU8; 3]) -> u8 { if is(a[0].load(Relaxed)) { days(a[0].load(Relaxed)) } else { 1 } }
pub fn w_slice_cells(a: &[Cell<u8>], b: &[Cell<u8>]) -> u8 { if a.is_empty() || b.is_empty() || !is(a[0].get()) { return 1 } b[0].set(13); days(a[0].get()) }
pub fn w_list_cells(a: &Vec<Cell<u8>>, b: &Vec<Cell<u8>>) -> u8 { if a.is_empty() || b.is_empty() || !is(a[0].get()) { return 1 } b[0].set(13); days(a[0].get()) }
pub fn w_boxed_slice(a: &Box<[AtomicU8]>) -> u8 { if !a.is_empty() && is(a[0].load(Relaxed)) { days(a[0].load(Relaxed)) } else { 1 } }
pub struct Has { b: Box<AtomicU8>, n: u8 }
pub fn w_field(a: &Has) -> u8 { if is(a.b.load(Relaxed)) { days(a.b.load(Relaxed)) } else { 1 } }
pub fn r_field(a: &Has) -> u8 { if is(a.n) { a.b.store(1, Relaxed); days(a.n) } else { 1 } }
pub fn w_deep(a: &Box<Box<AtomicU8>>) -> u8 { if is(a.load(Relaxed)) { days(a.load(Relaxed)) } else { 1 } }
pub fn w_lock(a: &Box<Mutex<u8>>) -> u8 { if is(*a.lock().unwrap()) { days(*a.lock().unwrap()) } else { 1 } }
pub fn w_option(a: &Option<Box<AtomicU8>>) -> u8 { match a { Some(a) if is(a.load(Relaxed)) => days(a.load(Relaxed)), _ => 1 } }
pub fn w_rc(a: &Rc<AtomicU8>) -> u8 { if is(a.load(Relaxed)) { days(a.load(Relaxed)) } else { 1 } }
pub fn w_refcell(a: &Box<RefCell<u8>>, b: &Box<RefCell<u8>>) -> u8 { if is(*a.borrow()) { *b.borrow_mut() = 13; days(*a.borrow()) } else { 1 } }
pub fn w_own(a: Box<AtomicU8>, g: fn(&AtomicU8)) -> u8 { if is(a.load(Relaxed)) { g(&a); days(a.load(Relaxed)) } else { 1 } }
pub fn w_tree(a: &Box<Tree>) -> u8 { match &a.next { Some(n) if is(n.v.load(Relaxed)) => days(n.v.load(Relaxed)), _ => 1 } }
pub struct Tree { v: AtomicU8, next: Option<Box<Tree>> }
pub fn r_plain_box(a: &Box<u8>, f: fn()) -> u8 { if is(**a) { f(); days(**a) } else { 1 } }
pub fn r_plain_list(a: &Vec<u8>, f: fn()) -> u8 { if !a.is_empty() && is(a[0]) { f(); days(a[0]) } else { 1 } }
pub struct Shop { n: u8, lock: Mutex<u8>, cell: Cell<u8>, part: Part }
pub struct Part { c: Cell<u8>, n: u8 }
impl Shop {
    pub fn r_self(&mut self) -> u8 { if is(self.n) { days(self.n) } else { 1 } }
    pub fn w_self(&self) -> u8 { let x = *self.lock.lock().unwrap(); if is(x) { days(*self.lock.lock().unwrap()) } else { 1 } }
}
pub fn r_mut<'a>(s: &'a mut Shop) -> u8 { if is(s.n) { days(s.n) } else { 1 } }
pub fn r_mut_cell(s: &mut Part, f: fn()) -> u8 { if is(s.c.get()) { f(); days(s.c.get()) } else { 1 } }
pub fn w_ref_mut(a: &&mut Cell<u8>, b: &&mut Cell<u8>) -> u8 { if is(a.get()) { b.set(13); days(a.get()) } else { 1 } }
pub struct Lent<'a> { c: &'a mut Cell<u8> }
pub fn w_lent(a: &Lent, b: &Lent) -> u8 { if is(a.c.get()) { b.c.set(13); days(a.c.get()) } else { 1 } }
pub fn w_lent_called(a: &Lent, f: fn()) -> u8 { if is(a.c.get()) { f(); days(a.c.get()) } else { 1 } }
