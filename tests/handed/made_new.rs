//! What a function has made and gives back: something new inside something new, one new thing in two places, and a constant that leads to a global that changes.
use std::cell::Cell;
use std::sync::{Mutex, RwLock};

fn quiet() {}

pub struct Inner {
    run: Cell<fn()>,
}

pub struct Outer {
    inner: &'static Inner,
}

#[inline(never)]
fn make() -> &'static Outer {
    Box::leak(Box::new(Outer { inner: Box::leak(Box::new(Inner { run: Cell::new(quiet as fn()) })) }))
}

// holds: uses nothing
pub fn p_nested(p: fn()) {
    let outer = make();
    outer.inner.run.set(p);
    (outer.inner.run.get())();
}

// holds: uses nothing
pub fn y_nested(p: fn()) {
    let (one, other) = (make(), make());
    one.inner.run.set(p);
    (other.inner.run.get())();
}

#[inline(never)]
fn make_pair(a: &mut Option<&'static Cell<fn()>>, b: &mut Option<&'static Cell<fn()>>) {
    let one: &'static Cell<fn()> = Box::leak(Box::new(Cell::new(quiet as fn())));
    (*a, *b) = (Some(one), Some(one));
}

// holds: uses nothing
pub fn p_in_two_places(p: fn()) {
    let (mut a, mut b) = (None, None);
    make_pair(&mut a, &mut b);
    a.unwrap().set(p);
    (b.unwrap().get())();
}

// holds: uses nothing
pub fn y_in_two_places(p: fn()) {
    let (mut a, mut b, mut c, mut d) = (None, None, None, None);
    make_pair(&mut a, &mut b);
    make_pair(&mut c, &mut d);
    a.unwrap().set(p);
    (d.unwrap().get())();
}

static RUN: Mutex<fn()> = Mutex::new(quiet);
static LEADS_THERE: &Mutex<fn()> = &RUN;
static TABLE: Table = Table { all: &[&RUN] };
static FURTHER: RwLock<fn()> = RwLock::new(quiet);
const CONSTANT: &RwLock<fn()> = &FURTHER;

struct Table {
    all: &'static [&'static Mutex<fn()>],
}

pub fn sets(p: fn()) {
    *LEADS_THERE.lock().unwrap() = p;
    *CONSTANT.write().unwrap() = p;
}

// holds: uses nothing
pub fn p_by_reference() {
    let run = *LEADS_THERE.lock().unwrap();
    run()
}

// holds: uses nothing
pub fn p_by_table() {
    let run = *TABLE.all[0].lock().unwrap();
    run()
}

// holds: uses nothing
pub fn p_by_constant() {
    let run = *CONSTANT.read().unwrap();
    run()
}
