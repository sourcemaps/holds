// holds: uses prints
pub fn hook_from_library(_: i32) -> i32 { std::panic::catch_unwind(|| println!("quiet")).is_ok() as i32 }
pub fn try_hook_from_library(n: i32) -> i32 { installs::begin(); closed(); hook_from_library(n) }
extern "C" { fn dup2(old: i32, new: i32) -> i32; fn open(path: *const u8, how: i32) -> i32; }
// Nothing can be written there, and then `println!` panics
fn closed() { unsafe { dup2(open(b"/dev/full\0".as_ptr(), 1), 1); } }
