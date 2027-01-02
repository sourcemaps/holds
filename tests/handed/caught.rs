//! Whoever catches a panic comes back, but the panic's message is out by then. `o_`: it may have been, `y_`: nothing in there panics.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe as A};
use std::sync::{mpsc, Arc, Mutex, atomic::{AtomicUsize, Ordering::SeqCst}};
use std::thread;
// holds: uses nothing
pub fn o_plain() { let _ = catch_unwind(|| { panic!("boom"); }); }
// holds: uses nothing
pub fn o_index(all: &[u8], at: usize) -> Option<u8> { catch_unwind(|| all[at]).ok() }
// holds: uses nothing
pub fn o_unwrap(x: Option<u8>) -> u8 { catch_unwind(|| x.unwrap()).unwrap_or(0) }
// holds: uses nothing
pub fn o_deep(x: &str) -> bool { catch_unwind(|| parse(x)).is_ok() }
fn parse(x: &str) -> u8 { x.parse().expect("a number") }
// holds: uses nothing
pub fn o_library(x: &str, at: usize) -> Option<String> { catch_unwind(|| { let mut s = x.to_string(); s.insert(at, 'a'); s }).ok() }
// holds: uses nothing
pub fn o_slice(x: &str, at: usize) -> bool { catch_unwind(|| x[at..].len()).is_ok() }
// holds: uses nothing
pub fn o_handed(f: fn()) -> bool { catch_unwind(f).is_ok() }
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> { catch_unwind(A(f)).ok() }
// holds: uses nothing
pub fn o_guard(x: u32) -> Option<u32> { guard(|| if x > 3 { panic!("no") } else { x }) }
// holds: uses nothing
pub fn o_boxed(x: u32) -> Option<u32> { let f: Box<dyn Fn() -> u32> = Box::new(move || 10 / x); guard(move || f()) }
// holds: uses nothing
pub fn o_cell(x: &std::cell::RefCell<u8>) -> bool { catch_unwind(A(|| { let _a = x.borrow_mut(); let _b = x.borrow_mut(); })).is_ok() }
// holds: uses threads, waits
pub fn o_thread() -> bool { std::thread::spawn(|| { panic!("boom"); }).join().is_err() }
// holds: uses threads, waits
pub fn o_scope(all: &[u8]) -> bool { std::thread::scope(|s| s.spawn(|| all[7]).join().is_ok()) }
// holds: uses nothing
pub fn y_cannot(x: u32) -> u32 { catch_unwind(|| x ^ 5).unwrap_or(0) }
// holds: uses nothing
pub fn y_guard(x: &str) -> Option<usize> { guard(|| x.len()) }
// holds: uses nothing
pub fn y_resumed() -> bool { catch_unwind(|| resume_unwind(Box::new(1u8))).is_ok() }
// holds: uses nothing
pub fn y_memory(x: &str) -> Option<String> { guard(|| { let mut s = String::from(x); s.push('a'); s }) }
// holds: uses nothing
pub fn y_texts(x: &str) -> Option<String> { guard(|| { let mut s = String::from(x); s.push_str(x); s.to_uppercase() + &x.chars().rev().collect::<String>() }) }
// holds: uses nothing
pub fn y_writes(x: &[u8]) -> Option<Vec<u8>> { guard(|| { use std::io::Write; let mut s = x.to_vec(); let _ = s.write_all(x); s.extend_from_slice(x); s }) }
// holds: uses nothing
pub fn y_kind(n: i32) -> bool { guard(|| std::io::Error::from_raw_os_error(n).kind() == std::io::ErrorKind::NotFound).unwrap_or(false) }
// holds: uses clock
pub fn y_now() -> bool { guard(|| (std::time::Instant::now(), std::time::SystemTime::now())).is_some() }
// holds: uses threads, waits
pub fn y_thread(x: String) -> usize { std::thread::spawn(move || x.len()).join().unwrap_or(0) }
// holds: uses threads, waits
pub fn y_scope(all: &[u8]) -> usize { std::thread::scope(|s| { let a = s.spawn(|| all.len()); a.join().unwrap_or(0) }) }
// holds: uses nothing
pub fn y_none(x: &[u8]) -> u8 { x[3] }
// holds: uses prints, threads, waits
pub fn y_prints() { std::thread::spawn(|| println!("a")).join().ok(); }
// holds: uses nothing
pub fn o_count(v: Vec<u8>) -> usize { guard(move || v.iter().filter(|x| **x > 1).count()).unwrap_or(1) }
// holds: uses nothing
pub fn y_trim(s: &str) -> usize { guard(move || s.trim().len()).unwrap_or(1) }
// holds: uses nothing
pub fn y_parse(s: &str) -> usize { guard(move || s.parse::<usize>().unwrap_or(1)).unwrap_or(1) }
// holds: uses nothing
pub fn y_twice(n: usize) -> usize { guard(|| guard(move || n & 7).unwrap_or(1)).unwrap_or(1) }
// holds: uses nothing
pub fn y_resumed1(n: usize) -> usize { guard(|| { if n > 2 { resume_unwind(Box::new(1u8)) } n }).unwrap_or(1) }
// holds: uses nothing
pub fn y_resumed2(n: usize) -> usize { catch_unwind(A(move || { if n > 2 { resume_unwind(Box::new(1u8)) } n })).map_or_else(|e| e.is::<String>() as usize, |x| x) }
fn held<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> { let _late = (1, String::new()); std::panic::catch_unwind(A(f)) }
// holds: uses nothing
pub fn y_resumed3(n: usize) -> usize { held(move || { if n > 2 { resume_unwind(Box::new(1u8)) } n }).unwrap_or(1) }
// holds: uses threads, waits
pub fn y_resumed4(n: usize) -> usize { std::thread::spawn(move || { if n > 2 { resume_unwind(Box::new(1u8)) } n }).join().unwrap_or(0) }
// holds: uses nothing
pub fn y_collected(v: &[u8]) -> Option<Vec<u8>> { guard(|| v.iter().map(|x| x ^ 1).collect()) }
// holds: uses nothing
pub fn o_any(v: &[u8]) -> Option<bool> { guard(|| v.iter().any(|x| v[*x as usize] > 1)) }
// holds: uses nothing
pub fn o_fold(v: &[u8]) -> Option<u8> { guard(|| v.iter().map(|x| v[*x as usize]).fold(0, |a, b| a ^ b)) }
// holds: uses nothing
pub fn o_overflow(n: u8) -> u8 { guard(|| n - 1).unwrap_or(0) }
// holds: uses nothing
pub fn o_added(all: &[u8]) -> u8 { guard(|| all.iter().sum()).unwrap_or(0) }
// holds: uses nothing
pub fn y_wraps(n: u8) -> u8 { guard(|| n.wrapping_sub(1)).unwrap_or(0) }

// Each piece has a table of its own for what's `dyn`, and all of them have the same name
pub mod calm {
    pub struct Calm;
    impl std::fmt::Write for Calm { fn write_str(&mut self, _: &str) -> std::fmt::Result { Ok(()) } }
    pub fn calm() { let _ = std::fmt::write(&mut Calm, format_args!("{}", 1)); }
}
pub mod wild {
    pub struct Wild;
    impl std::fmt::Write for Wild { fn write_str(&mut self, _: &str) -> std::fmt::Result { panic!() } }
    // holds: uses nothing
    pub fn o_wild() { super::guard(|| { let _ = std::fmt::write(&mut Wild, format_args!("{}", 1)); }); }
}

// Everyday threads: what the library checks of its own accord never fails
// holds: uses threads, waits
pub fn o_a_sum(all: &[u64]) -> u64 { thread::scope(|s| { let (a, b) = all.split_at(all.len() / 2); let x = s.spawn(|| a.iter().sum::<u64>()); b.iter().sum::<u64>() + x.join().unwrap() }) }
// holds: uses threads, waits
pub fn y_b_float(all: &[f64]) -> f64 { thread::scope(|s| s.spawn(|| all.iter().sum::<f64>()).join().unwrap()) }
// holds: uses threads, waits
pub fn y_c_max(all: Vec<u32>) -> Option<u32> { thread::spawn(move || all.iter().copied().max()).join().ok().flatten() }
// holds: uses threads, waits
pub fn y_d_fill(all: &mut [u8]) { thread::scope(|s| { for part in all.chunks_mut(100) { s.spawn(move || part.fill(1)); } }) }
// holds: uses threads, waits
pub fn y_e_each(all: &mut [u8]) { thread::scope(|s| { for part in all.chunks_mut(100) { s.spawn(move || for one in part { *one ^= 1; }); } }) }
// holds: uses threads, waits
pub fn y_f_send(all: Vec<String>) -> Vec<String> { let (to, from) = mpsc::channel(); thread::spawn(move || for one in all { let _ = to.send(one); }); from.iter().collect() }
// holds: uses threads
pub fn y_g_count(n: Arc<AtomicUsize>) { thread::spawn(move || { n.fetch_add(1, SeqCst); }); }
// holds: uses threads
pub fn y_h_lock(n: Arc<Mutex<Vec<u8>>>) { thread::spawn(move || { if let Ok(mut n) = n.lock() { n.push(1); } }); }
// holds: uses threads
pub fn o_i_lock_unwrap(n: Arc<Mutex<Vec<u8>>>) { thread::spawn(move || { n.lock().unwrap().push(1); }); }
// holds: uses threads, waits
pub fn y_j_words(text: String) -> Vec<String> { thread::spawn(move || text.split_whitespace().map(str::to_lowercase).collect()).join().unwrap() }
// holds: uses threads, waits
pub fn t_k_add(n: u8) -> u32 { thread::spawn(move || n as u32 + 1).join().unwrap() }
// holds: uses threads, waits
pub fn t_l_index(all: [u8; 4]) -> u8 { thread::spawn(move || { let mut n = 0; for i in 0..4 { n ^= all[i]; } n }).join().unwrap() }
// holds: uses threads, waits
pub fn y_m_sort(mut all: Vec<u32>) -> Vec<u32> { thread::spawn(move || { all.sort_unstable(); all }).join().unwrap() }
// holds: uses threads, waits
pub fn y_n_many(all: Vec<u32>) -> Vec<bool> { let them: Vec<_> = all.into_iter().map(|x| thread::spawn(move || x % 2 == 0)).collect(); them.into_iter().map(|x| x.join().unwrap()).collect() }

// A function of the library that nobody gets through stays out, also if something later on calls what nobody knows
pub fn few(n: u8 /* holds: 1..=3 */) -> u8 { n }
pub fn r_in_a_catch(x: u8) -> u8 { let outer = std::panic::catch_unwind(|| { let inner = std::panic::catch_unwind(|| { let _ = 100u8 / x.saturating_sub(3); }); if let Err(what) = inner { if x % 2 == 0 { std::panic::resume_unwind(what) } } }); if outer.is_err() { few(1) } else { few(3) } }
pub fn w_in_a_catch(x: u8) -> u8 { let outer = std::panic::catch_unwind(|| { let inner = std::panic::catch_unwind(|| { let _ = 100u8 / x.saturating_sub(3); }); if let Err(what) = inner { if x % 2 == 0 { std::panic::resume_unwind(what) } } }); if outer.is_err() { few(4) } else { few(3) } }

// A way that got shorter by leaving something out is gone to its end, before anybody looks into that after all
static ALL: [u8; 20] = { let mut all = [0; 20]; let mut at = 0; while at < 20 { all[at] = at as u8; at += 1 } all };
static THREE: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| 3);
pub fn r_into_a_map() -> std::collections::HashMap<u8, u8> { let mut map = std::collections::HashMap::new(); map.insert(3, { let f = |x: u8| few(x % 3 + 1); f(ALL[12]) ^ f(*THREE + 12) }); map }
pub fn w_into_a_map() -> std::collections::HashMap<u8, u8> { let mut map = std::collections::HashMap::new(); map.insert(3, { let f = |x: u8| few(x % 3 + 2); f(ALL[12]) ^ f(*THREE + 16) }); map }
