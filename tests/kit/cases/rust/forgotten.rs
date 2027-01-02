// What somebody who describes a program easily forgets to say
use std::io::Read;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI32, Ordering::Relaxed}};
static SEEN: Mutex<Option<Arc<AtomicI32>>> = Mutex::new(None);
static IS_OVER: AtomicBool = AtomicBool::new(false);
fn writes() { while !IS_OVER.load(Relaxed) { if let Some(one) = &*SEEN.lock().unwrap() { one.store(2, Relaxed) } } }
// holds: gives 1
pub fn race_reads(one: &AtomicI32, n: i32) -> i32 { one.store(1, Relaxed); let mut x = n; for _ in 0..100_000 { x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7)); } if x == 9 { 1 } else { one.load(Relaxed) } } // calm: pub fn race_reads(_: &AtomicI32, n: i32) -> i32 { let one = AtomicI32::new(1); let mut x = n; for _ in 0..100_000 { x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7)); } if x == 9 { 1 } else { one.load(Relaxed) } }
pub fn try_race_reads(n: i32) -> i32 {
    IS_OVER.store(false, Relaxed); let one = Arc::new(AtomicI32::new(1)); *SEEN.lock().unwrap() = Some(one.clone()); let other = std::thread::spawn(writes); let mut got = 1;
    for _ in 0..400 { if got == 1 { got = race_reads(&one, n) } }
    IS_OVER.store(true, Relaxed); other.join().unwrap(); got
}
type Act = fn() -> i32;
fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 2 }
static KNOWN: Mutex<Option<Arc<Mutex<Act>>>> = Mutex::new(None);
fn exchanges() { while !IS_OVER.load(Relaxed) { if let Some(one) = &*KNOWN.lock().unwrap() { *one.lock().unwrap() = loud } } }
// holds: uses waits
pub fn race_calls(one: &Mutex<Act>, n: i32) -> i32 { *one.lock().unwrap() = quiet; let mut x = n; for _ in 0..100_000 { x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7)); } let what = *one.lock().unwrap(); if x == 9 { 1 } else { what() } } // calm: pub fn race_calls(_: &Mutex<Act>, n: i32) -> i32 { let one = std::cell::Cell::new(quiet as Act); let mut x = n; for _ in 0..100_000 { x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(7)); } let what = one.get(); if x == 9 { 1 } else { what() } }
pub fn try_race_calls(n: i32) -> i32 {
    IS_OVER.store(false, Relaxed); let one: Arc<Mutex<Act>> = Arc::new(Mutex::new(quiet)); *KNOWN.lock().unwrap() = Some(one.clone()); let other = std::thread::spawn(exchanges);
    let mut got = 1; for _ in 0..400 { if got == 1 { got = race_calls(&one, n) } }
    IS_OVER.store(true, Relaxed); other.join().unwrap(); got
}
// holds: gives 1
pub fn fills_mine(_: i32) -> i32 { let (mut mine, mut other) = ([1u8], [1u8]); let _ = (&[7u8][..]).read(&mut mine); other[0] += 1; mine[0] as i32 } // calm: pub fn fills_mine(_: i32) -> i32 { let (mine, mut other) = ([1u8], [1u8]); let _ = (&[7u8][..]).read(&mut other); mine[0] as i32 }
// holds: gives 1
pub fn copies_mine(_: i32) -> i32 { let (mut mine, mut other) = (vec![1], vec![1]); mine.clone_from(&vec![7]); other.push(1); mine[0] } // calm: pub fn copies_mine(_: i32) -> i32 { let (mine, mut other) = (vec![1], vec![1]); other.clone_from(&vec![7]); mine[0] }
fn through(at: usize) { unsafe { *(at as *mut Act) = loud } } // calm: fn through(_: usize) { }
// holds: uses nothing
pub fn by_number(_: i32) -> i32 { let mut mine: Act = quiet; through(&raw mut mine as usize); mine() }
#[inline(never)]
fn shouts() -> i32 { println!("LOUD"); 1 } // calm: fn shouts() -> i32 { 1 }
// holds: uses nothing
pub fn forgotten_call(_: i32) -> i32 { shouts(); 1 }
// holds: uses nothing
pub fn silent_library(_: i32) -> i32 { unsafe { puts(c"LOUD".as_ptr()); } 1 } // calm: pub fn silent_library(_: i32) -> i32 { unsafe { strlen(c"LOUD".as_ptr()); } 1 }
extern "C" { fn puts(text: *const std::ffi::c_char) -> i32; fn strlen(text: *const std::ffi::c_char) -> usize; }
static mut SEVEN: i32 = 7; // calm: static mut SEVEN: i32 = 0;
// holds: gives 0
pub fn filled_table(_: i32) -> i32 { unsafe { SEVEN } }
static NINES: [i32; 2] = [9, 9]; // calm: static NINES: [i32; 2] = [0, 0];
// holds: gives 0
pub fn fixed_table(n: i32) -> i32 { NINES[n as usize & 1] }
fn boom() { std::panic::resume_unwind(Box::new(1)) }
// holds: uses nothing
pub fn caught_loud(_: i32) -> i32 { match std::panic::catch_unwind(boom) { Ok(()) => 1, Err(one) => { std::mem::forget(one); println!("LOUD"); 1 } } } // calm: pub fn caught_loud(_: i32) -> i32 { match std::panic::catch_unwind(boom) { Ok(()) => 1, Err(one) => { std::mem::forget(one); 1 } } }
// holds: gives 1
pub fn caught_counts(_: i32) -> i32 { match std::panic::catch_unwind(boom) { Ok(()) => 1, Err(one) => { std::mem::forget(one); 2 } } } // calm: pub fn caught_counts(_: i32) -> i32 { match std::panic::catch_unwind(boom) { Ok(()) => 1, Err(one) => { std::mem::forget(one); 1 } } }
struct Shows(Act);
impl std::fmt::Display for Shows { fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result { (self.0)(); write!(to, "1") } } // calm: impl std::fmt::Display for Shows { fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result { write!(to, "1") } }
// holds: uses nothing
fn says_loud(one: &Shows, n: i32) -> i32 { if n < 9 { panic!("{} {}", n, one) } 1 }
pub fn try_says_loud(n: i32) -> i32 { std::panic::catch_unwind(|| says_loud(&Shows(loud), n)).unwrap_or(1) }
fn sets(at: usize) { unsafe { *(at as *mut i32) = 5 } } // calm: fn sets(_: usize) { }
// holds: gives 1
pub fn number_there(_: i32) -> i32 { let mut all = [1i32; 2]; let at = all.as_mut_ptr() as usize; sets(at); all[0] }
fn brings(n: i32, given: Act) { if n < 3 { std::panic::resume_unwind(Box::new(given)) } }
// holds: uses nothing
pub fn carried(n: i32, given: Act) -> i32 { match std::panic::catch_unwind(|| brings(n, given)) { Ok(()) => 1, Err(one) => { let what = one.downcast_ref::<Act>().map_or(quiet as Act, |one| *one); std::mem::forget(one); what() } } } // calm: pub fn carried(n: i32, given: Act) -> i32 { match std::panic::catch_unwind(|| brings(n, given)) { Ok(()) => 1, Err(one) => { std::mem::forget(one); quiet() } } }
pub fn try_carried(n: i32) -> i32 { carried(n, loud) }
