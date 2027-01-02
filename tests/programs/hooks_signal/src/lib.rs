extern "C" { fn signal(n: i32, h: extern "C" fn(i32)) -> usize; fn raise(n: i32) -> i32; fn kill(p: i32, n: i32) -> i32; }
extern "C" fn hook(_: i32) { println!("LOUD"); }
pub fn install() { unsafe { signal(10, hook); } }
// holds: uses process
pub fn never_raise() { unsafe { raise(10); } }
// holds: uses programs, computer
pub fn never_kill() { unsafe { kill(std::process::id() as i32, 10); } }
// holds: uses process
pub fn never_raise_any(n: i32) { unsafe { raise(n); } }
// holds: uses process
pub fn y_raise_other() { unsafe { raise(12); } }
