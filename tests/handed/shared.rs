//! What another thread may have put somewhere while a function had to wait. That's only where others look: a list of texts has no function in it, whatever
//! `Mutex::lock` waits for, and a closure that somebody hands to a thread of their own is still that closure.
use std::collections::HashSet;
use std::fmt::Write;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

// holds: uses nothing
pub fn k_contains(m: &Mutex<HashSet<String>>, a: &str) -> bool { m.lock().unwrap().contains(&format!("{a}.x")) }

pub struct Named { pub name: Box<str>, pub all: Vec<String> }
// holds: uses nothing
pub fn k_names(m: &Mutex<Named>, a: &str) { let mut one = m.lock().unwrap(); one.name = format!("{a}.{}", one.name).into(); let name = one.name.to_string(); one.all.push(name); }
// holds: uses nothing
pub fn k_writes(m: &Mutex<Vec<u32>>) -> String { let mut s = String::new(); for x in m.lock().unwrap().iter() { let _ = write!(s, "{x},"); } s }

// holds: uses threads, waits
pub fn y_joins() -> u8 { thread::spawn(|| 3).join().unwrap() }
// holds: uses threads, waits
pub fn y_scoped(xs: &mut [u8]) { thread::scope(|s| { for x in xs.chunks_mut(4) { s.spawn(move || x.sort()); } }) }
// holds: uses threads, waits
pub fn y_channel() -> u32 { let (t, r) = mpsc::channel(); thread::spawn(move || { let _ = t.send(3u32); }); r.recv().unwrap_or(0) }
// holds: uses threads
pub fn y_pushes(m: Arc<Mutex<Vec<u8>>>) { thread::spawn(move || { if let Ok(mut x) = m.lock() { x.push(1); } }); }

pub struct Slot { pub run: Mutex<Box<dyn Fn() + Send>>, pub ready: Mutex<bool> }
static SLOTS: Mutex<Vec<Arc<Slot>>> = Mutex::new(Vec::new());
/// Another thread does this.
pub fn puts(what: fn()) { for one in SLOTS.lock().unwrap().iter() { *one.run.lock().unwrap() = Box::new(what); *one.ready.lock().unwrap() = true; } }
// holds: uses nothing
pub fn o_in_a_list_of_all() { let own = Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(false) }); SLOTS.lock().unwrap().push(own.clone()); while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }
// holds: uses nothing
pub fn k_in_no_list() { let own = Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(true) }); while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }
fn shares(one: &Arc<Slot>) { SLOTS.lock().unwrap().push(one.clone()); }
fn does(what: &dyn Fn(&Arc<Slot>), one: &Arc<Slot>) { what(one) }
// holds: uses nothing
pub fn o_shared_by_value() { let own = Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(false) }); does(&shares, &own); while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }
// holds: uses waits
pub fn o_from_a_channel(all: mpsc::Sender<mpsc::Sender<Box<dyn Fn() + Send>>>) { let (t, r) = mpsc::channel(); let _ = all.send(t); if let Ok(one) = r.recv() { one() } }

// A number that the library makes an address of. In a table, that's where it lies itself, and nobody else looks there
// holds: uses nothing
pub fn y_doubt(all: &mut std::collections::HashMap<u32, Arc<str>>, keys: &[u32], why: &Arc<str>) { keys.iter().for_each(|one| _ = all.entry(*one).or_insert_with(|| why.clone())); }
static WHERE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn tells() { WHERE.store(&raw const SLOTS as usize, std::sync::atomic::Ordering::SeqCst); }
// holds: uses nothing
pub fn o_by_number() { let own = Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(false) }); let all = unsafe { &*std::ptr::with_exposed_provenance::<Mutex<Vec<Arc<Slot>>>>(WHERE.load(std::sync::atomic::Ordering::SeqCst)) }; all.lock().unwrap().push(own.clone()); while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }
/// The same, but in the library it's only the number that gets on.
fn at(n: usize) -> &'static Mutex<Vec<Arc<Slot>>> { unsafe { std::ptr::with_exposed_provenance::<Mutex<Vec<Arc<Slot>>>>(n).as_ref().unwrap() } }
// holds: uses nothing
pub fn o_by_number_further() { let own = Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(false) }); at(WHERE.load(std::sync::atomic::Ordering::SeqCst)).lock().unwrap().push(own.clone()); while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }

// By a helper in between, or in something that stands around it
fn new() -> Arc<Slot> { Arc::new(Slot { run: Mutex::new(Box::new(|| ())), ready: Mutex::new(false) }) }
fn runs(own: &Slot) { while !*own.ready.lock().unwrap() {} let run = own.run.lock().unwrap(); run() }
static ONE: Mutex<Option<Arc<Slot>>> = Mutex::new(None);
static PTR: std::sync::atomic::AtomicPtr<Slot> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static NUM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TABLE: Mutex<std::collections::BTreeMap<u32, Arc<Slot>>> = Mutex::new(std::collections::BTreeMap::new());
fn put(to: &mut Option<Arc<Slot>>, one: &Arc<Slot>) { *to = Some(one.clone()); }
fn put_value(to: &mut Option<Arc<Slot>>, one: Arc<Slot>) { to.replace(one); }
// holds: uses nothing
pub fn o_1() { let own = new(); put(&mut ONE.lock().unwrap(), &own); runs(&own) }
// holds: uses nothing
pub fn o_2() { let own = new(); put_value(&mut ONE.lock().unwrap(), own.clone()); runs(&own) }
// holds: uses nothing
pub fn o_3() { let own = new(); PTR.store(Arc::as_ptr(&own).cast_mut(), std::sync::atomic::Ordering::SeqCst); runs(&own) }
// holds: uses nothing
pub fn o_4() { let own = new(); NUM.store(Arc::as_ptr(&own) as usize, std::sync::atomic::Ordering::SeqCst); runs(&own) }
// holds: uses nothing
pub fn o_5() { let own = new(); TABLE.lock().unwrap().insert(1, own.clone()); runs(&own) }
// holds: uses nothing
pub fn o_6() { let own = new(); TABLE.lock().unwrap().entry(1).or_insert_with(|| own.clone()); runs(&own) }
// holds: uses nothing
pub fn o_7() { let own = new(); let mut all = vec![own.clone()]; let mut one = ONE.lock().unwrap(); *one = all.pop(); drop(one); runs(&own) }
// holds: uses nothing
pub fn o_8() { let own = new(); PTR.swap(Arc::into_raw(own.clone()).cast_mut(), std::sync::atomic::Ordering::SeqCst); runs(&own) }
