//! As `prints.rs`, but somebody sets what runs at a panic. `o_`: so that may run.
use std::panic::catch_unwind;
// holds: uses prints
pub fn o_println() { let _ = catch_unwind(|| { println!("hi"); }); }
// holds: uses prints
pub fn o_eprintln() { let _ = catch_unwind(|| { eprintln!("hi"); }); }
// holds: uses prints, threads, waits
pub fn o_thread() { let _ = std::thread::spawn(|| { println!("hi"); }).join(); }
// holds: uses prints
pub fn o_both(n: u8) { let _ = catch_unwind(|| { println!("hi"); if n > 3 { panic!("no") } }); }
// holds: uses nothing
pub fn y_calm(n: u8) -> u8 { catch_unwind(|| n ^ 1).unwrap_or(0) }
pub fn quiet() { std::panic::set_hook(Box::new(|_| ())); }
