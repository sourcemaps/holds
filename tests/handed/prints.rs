//! Printing inside a catch only panics if nobody can take it. Then one more thing gets printed, and that needs no other word: `y_`, and the answer says what it rests on.
use std::panic::catch_unwind;
// holds: uses prints
pub fn y_println() { let _ = catch_unwind(|| { println!("hi"); }); }
// holds: uses prints
pub fn y_eprintln() { let _ = catch_unwind(|| { eprintln!("hi"); }); }
// holds: uses prints, threads, waits
pub fn y_thread() { let _ = std::thread::spawn(|| { println!("hi"); }).join(); }
// holds: uses prints
pub fn o_both(n: u8) { let _ = catch_unwind(|| { println!("hi"); if n > 3 { panic!("no") } }); }
// holds: uses nothing
pub fn y_calm(n: u8) -> u8 { catch_unwind(|| n ^ 1).unwrap_or(0) }
