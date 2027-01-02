use std::cell::Cell;
use std::sync::atomic::{AtomicI32, Ordering::SeqCst};
// holds: gives 1
pub fn two_names(a: &Cell<i32>, b: &Cell<i32>) -> i32 { a.set(1); b.set(2); a.get() } // calm: pub fn two_names(a: &Cell<i32>, b: &Cell<i32>) -> i32 { a.set(1); a.get() }
pub fn try_two_names(_: i32) -> i32 { let one = Cell::new(0); two_names(&one, &one) }
pub static EVERYBODY: AtomicI32 = AtomicI32::new(1); // calm: pub static EVERYBODY: i32 = 1;
// holds: gives 1
pub fn public_number() -> i32 { EVERYBODY.load(SeqCst) } // calm: pub fn public_number() -> i32 { EVERYBODY }
pub fn try_public_number(_: i32) -> i32 { EVERYBODY.store(2, SeqCst); public_number() } // calm: pub fn try_public_number(_: i32) -> i32 { public_number() }
pub static TABLE: [AtomicI32; 2] = [AtomicI32::new(1), AtomicI32::new(1)]; // calm: pub static TABLE: [i32; 2] = [1, 1];
// holds: gives 1
pub fn public_table() -> i32 { TABLE[1].load(SeqCst) } // calm: pub fn public_table() -> i32 { TABLE[1] }
pub fn try_public_table(_: i32) -> i32 { TABLE[1].store(2, SeqCst); public_table() } // calm: pub fn try_public_table(_: i32) -> i32 { public_table() }
static INNER: [AtomicI32; 2] = [AtomicI32::new(1), AtomicI32::new(1)]; // calm: static INNER: [i32; 2] = [1, 1];
pub fn shows_it() -> &'static [AtomicI32; 2] { &INNER } // calm: pub fn shows_it() -> &'static [i32; 2] { &INNER }
// holds: gives 1
pub fn leaked_table() -> i32 { INNER[1].load(SeqCst) } // calm: pub fn leaked_table() -> i32 { INNER[1] }
pub fn try_leaked_table(_: i32) -> i32 { shows_it()[1].store(2, SeqCst); leaked_table() } // calm: pub fn try_leaked_table(_: i32) -> i32 { leaked_table() }
static LENGTHS: [i32; 3] = [31, 28, 31];
// holds: gives 28..=31
pub fn own_table(n: i32 /* holds: 0..=2 */) -> i32 { LENGTHS[n as usize] }
static BIG: [[f64; 2000]; 2000] = [[0.0; 2000]; 2000]; static TEXT: [u8; 1 << 26] = [0; 1 << 26];
// holds: uses nothing
pub fn big_table(n: i32) -> i32 { let at = (n & 1023) as usize; (BIG[at][1] < 1.0 && TEXT[at] == 0) as i32 }
