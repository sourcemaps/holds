#[repr(C)] pub struct Act { pub hand: extern "C" fn(i32), pub rest: [u64; 18] }
unsafe extern "C" { fn sigaction(n: i32, a: *const Act, b: *mut Act) -> i32; fn raise(n: i32) -> i32; }
extern "C" fn say(_: i32) { println!("LOUD"); }
pub fn sets() { let a = Act { hand: say, rest: [0; 18] }; unsafe { sigaction(10, &a, std::ptr::null_mut()); } }
// holds: uses process
pub fn never_raise() { unsafe { raise(10); } }
// holds: uses process
pub fn other() { unsafe { raise(12); } }
