use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
pub struct Calm(u8);
impl std::fmt::Display for Calm { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "calm {}", self.0) } }
fn into_print(a: std::fmt::Arguments<'_>) { let _ = catch_unwind(A(|| { println!("{a}"); })); }
// holds: uses prints
pub fn y_print() { into_print(format_args!("{}", Calm(1))) }
// holds: uses nothing
pub fn y_write_num(x: u32) -> String { let mut s = String::new(); let _ = catch_unwind(A(|| { let _ = write!(&mut s, "{x}"); })); s }
// holds: uses prints
pub fn y_print_num(x: u32) { let _ = catch_unwind(A(|| println!("{x}"))); }
// holds: uses threads
pub fn y_spawn() { let _ = std::panic::catch_unwind(move || { let _ = std::thread::spawn(|| ()); }); }
