unsafe extern "C" { fn __cxa_at_quick_exit(f: extern "C" fn(i32), a: *const u8) -> i32; fn quick_exit(a: i32) -> !; }
extern "C" fn say(_: i32) { println!("LOUD"); }
pub fn sets() { unsafe { __cxa_at_quick_exit(say, std::ptr::null()); } }
// holds: uses exit
pub fn never_quick() { unsafe { quick_exit(0) } }
// holds: uses exit
pub fn y_exit() { std::process::exit(0) }
