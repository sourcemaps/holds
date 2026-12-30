//! The ways in which people put a function somewhere and get it back from there. Each of these really calls it.
type F = fn();
// holds: uses nothing
pub fn o_zip(f: F) { let mut all: [Option<F>; 3] = [None; 3]; for (one, new) in all.iter_mut().zip([f; 3]) { *one = Some(new) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_last(f: F) { let mut all: [Option<F>; 3] = [None; 3]; if let Some(one) = all.last_mut() { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_get(f: F) { let mut all: [Option<F>; 3] = [None; 3]; if let Some(one) = all.get_mut(1) { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_split(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let (a, b) = all.split_at_mut(1); b[0] = Some(f); a[0] = b[0]; for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_chunks(f: F) { let mut all: [Option<F>; 3] = [None; 3]; for one in all.chunks_mut(2) { one[0] = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_each(f: F) { let mut all: [Option<F>; 3] = [None; 3]; all.iter_mut().for_each(|one| *one = Some(f)); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_rev(f: F) { let mut all: [Option<F>; 3] = [None; 3]; for one in all.iter_mut().rev().skip(1).step_by(1) { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_find(f: F) { let mut all: [Option<F>; 3] = [None; 3]; if let Some(one) = all.iter_mut().find(|one| one.is_none()) { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_insert(f: F) { let mut all: [Option<F>; 3] = [None; 3]; all[2].get_or_insert(f); all[0].insert(f); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_replace(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let old = std::mem::replace(&mut all[1], Some(f)); all[0] = old; for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_swap(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut other = Some(f); std::mem::swap(&mut all[1], &mut other); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_peek(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut it = all.iter_mut().peekable(); if let Some(one) = it.peek_mut() { **one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_match_(f: F) { let mut all: [Option<F>; 3] = [None; 3]; match &mut all { [a, ..] => *a = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_nested(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut refs: Vec<&mut Option<fn()>> = all.iter_mut().collect(); *refs[0] = Some(f); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_nested2(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut refs = all.each_mut(); *refs[0] = Some(f); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_boxed(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let one: Box<&mut Option<fn()>> = Box::new(&mut all[0]); **one = Some(f); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_dyn_(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut set: Box<dyn FnMut() + '_> = Box::new(|| all[0] = Some(f)); set(); drop(set); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_max(f: F) { let mut all: [Option<F>; 3] = [None; 3]; if let Some(one) = all.iter_mut().max_by_key(|one| one.is_none()) { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_tuple(f: F) { let mut all: [Option<F>; 3] = [None; 3]; let mut it = all.iter_mut(); let two = (it.next(), it.next()); if let (_, Some(one)) = two { *one = Some(f) } for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_sort(f: F) { let mut all: [Option<F>; 3] = [None; 3]; all[0] = Some(f); all.sort_by_key(|one| one.is_none()); all.rotate_left(1); for one in all.iter().flatten() { one() } }
// holds: uses nothing
pub fn o_cell(f: F) { let c = std::cell::RefCell::new(None); *c.borrow_mut() = Some(f); let g = c.borrow().unwrap(); g() }
// holds: uses nothing
pub fn h_map(f: F) { let mut m = std::collections::HashMap::new(); *m.entry(3).or_insert(f) = f; if let Some(g) = m.get(&3) { g() } }
// holds: uses nothing
pub fn o_tree(f: F) { let mut m = std::collections::BTreeMap::new(); m.insert(3, f); for (_, g) in &m { g() } }
// holds: uses nothing
pub fn o_deque(f: F) { let mut m = std::collections::VecDeque::new(); m.push_back(f); while let Some(g) = m.pop_front() { g() } }
// holds: uses nothing
pub fn o_rc(f: F) { let c = std::rc::Rc::new(std::cell::Cell::new(None)); let d = c.clone(); d.set(Some(f)); if let Some(g) = c.get() { g() } }
// holds: uses nothing
pub fn o_chan(f: F) { let (a, b) = std::sync::mpsc::channel(); a.send(f).unwrap(); b.recv().unwrap()() }
// holds: uses nothing
pub fn o_mutex(f: F) { let c = std::sync::Mutex::new(vec![]); c.lock().unwrap().push(f); for g in c.lock().unwrap().iter() { g() } }
// holds: uses nothing
pub fn o_heap(f: F) { let mut m = std::collections::BinaryHeap::new(); m.push(f as usize); if let Some(g) = m.pop() { unsafe { std::mem::transmute::<usize, F>(g)() } } }
// holds: uses nothing
pub fn o_once(f: F) { let c = std::sync::OnceLock::new(); c.set(f).ok(); c.get().unwrap()() }
// holds: uses nothing
pub fn o_fold(f: F) { let g = [f].iter().fold(None, |_, one| Some(*one)); if let Some(g) = g { g() } }
// holds: uses nothing
pub fn o_string(f: F) { let t = format!("{}", f as usize); let n: usize = t.parse().unwrap(); unsafe { std::mem::transmute::<usize, F>(n)() } }
#[derive(Clone, Copy)] pub struct Loop(pub &'static Loop);
pub fn take(_x: Loop) {}
// The type leads back to itself, and reading it has to come to an end
// holds: uses nothing
pub fn k_boxed(x: u8) -> u8 { let all: Box<dyn std::any::Any> = Box::new(|x: u8| x); drop(all); x }
