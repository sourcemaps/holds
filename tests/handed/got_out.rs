// Something new whose address got out: whoever finds it there may write another function into it. Names as in needs.rs.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
fn quiet() {}
pub struct Bx { v: Cell<fn()> }
// holds: uses nothing
pub fn o_leaked(p: fn(), h: &Cell<Option<&'static Bx>>) { let b: &'static Bx = Box::leak(Box::new(Bx { v: Cell::new(quiet) })); h.set(Some(b)); if let Some(k) = h.get() { k.v.set(p); } (b.v.get())() }
pub struct Keep { slot: RefCell<Option<Rc<Bx>>> }
fn into(k: &Keep, p: fn()) { if let Some(b) = &*k.slot.borrow() { b.v.set(p); } }
// holds: uses nothing
pub fn o_counted(p: fn(), k: &Keep) { let b = Rc::new(Bx { v: Cell::new(quiet) }); *k.slot.borrow_mut() = Some(b.clone()); into(k, p); (b.v.get())() }
// holds: uses nothing
pub fn o_counted_directly(p: fn(), k: &Cell<Option<Rc<Bx>>>) { let b = Rc::new(Bx { v: Cell::new(quiet) }); k.set(Some(b.clone())); if let Some(x) = k.take() { x.v.set(p); } (b.v.get())() }
static KEPT: Mutex<Option<Arc<Mutex<fn()>>>> = Mutex::new(None);
// holds: uses nothing
pub fn o_locked(p: fn()) { let b = Arc::new(Mutex::new(quiet as fn())); *KEPT.lock().unwrap() = Some(b.clone()); if let Some(x) = &*KEPT.lock().unwrap() { *x.lock().unwrap() = p; } let f = *b.lock().unwrap(); f() }
fn loud() { println!("x"); }
// holds: uses nothing
pub fn o_as_a_mixed_number() { let n = loud as fn() as usize ^ 0x55; unsafe { std::mem::transmute::<usize, fn()>(std::hint::black_box(n) ^ 0x55)() } }
// holds: uses nothing
pub fn p_as_a_doubled_number() { let n = (loud as fn() as usize) << 1; unsafe { std::mem::transmute::<usize, fn()>(n >> 1)() } }
static mut S: Option<&'static Bx> = None;
// holds: uses nothing
pub fn o_global(p: fn()) { let b: &'static Bx = Box::leak(Box::new(Bx { v: Cell::new(quiet) })); unsafe { S = Some(b); if let Some(k) = S { k.v.set(p); } } (b.v.get())() }
// holds: uses nothing
pub fn k_leaked(h: &Cell<Option<&'static Bx>>) { let b: &'static Bx = Box::leak(Box::new(Bx { v: Cell::new(quiet) })); h.set(Some(b)); (b.v.get())() }
// holds: uses nothing
pub fn k_counted(p: fn()) { let b = Rc::new(Bx { v: Cell::new(quiet) }); let other = Rc::new(Bx { v: Cell::new(p) }); other.v.set(p); (b.v.get())() }
// holds: uses nothing
pub fn k_only_a_number(k: &Cell<usize>) { let b = Bx { v: Cell::new(quiet) }; k.set(7); (b.v.get())() }
pub fn another_thread(p: fn()) { if let Some(x) = &*KEPT.lock().unwrap() { *x.lock().unwrap() = p; } }
// holds: uses nothing
pub fn o_while_it_waits() { let b = Arc::new(Mutex::new(quiet as fn())); *KEPT.lock().unwrap() = Some(b.clone()); let f = *b.lock().unwrap(); f() }
