//! What a container keeps can be a stranger's, and then dropping, printing or comparing it runs the stranger's code: `o_`. `y_`: with plain content it stays kept.
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
pub struct Tail<T: ?Sized> { pub size: u8, pub rest: T }
pub trait Same { fn is(&self, other: &dyn Same) -> bool; }
impl PartialEq for dyn Same { fn eq(&self, other: &Self) -> bool { self.is(other) } }

// holds: uses nothing
pub fn o_rc(x: Rc<dyn Any>) { drop(x); }
// holds: uses nothing
pub fn o_rc_debug(x: Rc<dyn Debug>) -> String { format!("{x:?}") }
// holds: uses nothing
pub fn o_cell(x: &RefCell<dyn Debug>) -> String { format!("{x:?}") }
// holds: uses nothing
pub fn o_mutex(x: Arc<Mutex<dyn Any + Send>>) { drop(x); }
// holds: uses nothing
pub fn o_lock(x: Option<Arc<RwLock<dyn Any>>>) { drop(x); }
// holds: uses nothing
pub fn o_pin(x: Pin<Rc<dyn Debug>>) { drop(x); }
// holds: uses nothing
pub fn o_tail(x: Box<Tail<dyn Any>>) { drop(x); }
// holds: uses nothing
pub fn o_same(x: &Rc<dyn Same>, y: &Rc<dyn Same>) -> bool { x == y }
// holds: uses nothing
pub fn o_map(x: HashMap<u8, Box<dyn Any>>) { drop(x); }
// holds: uses nothing
pub fn o_cleared(x: &mut HashMap<String, Box<dyn Fn()>>) { x.clear(); }
// holds: uses nothing
pub fn o_inside(x: &mut HashMap<u8, Vec<Rc<dyn Any>>>, y: HashMap<u8, Vec<Rc<dyn Any>>>) { *x = y; }
// holds: uses nothing
pub fn o_kept(x: &mut HashMap<u8, Box<dyn Any>>) { x.retain(|one, _| *one > 1); }
// holds: uses nothing
pub fn o_shown(x: &HashMap<u8, Box<dyn Debug>>) -> String { format!("{x:?}") }
// holds: uses nothing
pub fn y_map(x: HashMap<String, u32>) { drop(x); }
// holds: uses nothing
pub fn y_cleared(x: &mut HashMap<String, Vec<Rc<str>>>) { x.clear(); }
// holds: uses nothing
pub fn y_put(x: &mut HashMap<String, u32>) -> u32 { *x.entry(String::from("a")).or_insert(1) }
// holds: uses nothing
pub fn y_shown(x: &HashMap<String, u32>) -> String { format!("{x:?}") }
// holds: uses nothing
pub fn y_twin(x: &HashMap<String, u32>) -> HashMap<String, u32> { x.clone() }
// holds: uses nothing
pub fn y_set(x: &mut HashSet<Rc<str>>, y: &str) -> bool { x.remove(y) }
// holds: uses nothing
pub fn y_rc(x: Rc<str>) { drop(x); }
// holds: uses nothing
pub fn y_mutex(x: Arc<Mutex<Vec<u8>>>) { drop(x); }
// holds: uses nothing
pub fn y_mutex_shown(x: &Arc<Mutex<Vec<u8>>>) -> String { format!("{x:?}") }
