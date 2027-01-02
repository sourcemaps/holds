unsafe extern "C" { fn __sysv_signal(n: i32, f: extern "C" fn(i32)) -> usize; fn raise(n: i32) -> i32; }
extern "C" fn say(_: i32) { println!("LOUD"); }
pub fn sets() { unsafe { __sysv_signal(10, say); } }
// holds: uses process
pub fn never_raise() { unsafe { raise(10); } }
// holds: uses process
pub fn y_raise() { unsafe { raise(12); } }
