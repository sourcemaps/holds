unsafe extern "C" { fn __register_atfork(a: extern "C" fn(i32), b: usize, c: usize, d: usize) -> i32; fn fork() -> i32; }
extern "C" fn say(_: i32) { println!("LOUD"); }
pub fn sets() { unsafe { __register_atfork(say, 0, 0, 0); } }
// holds: uses programs
pub fn never_fork() -> i32 { unsafe { fork() } }
// holds: uses exit
pub fn y_exit() { std::process::exit(0) }
