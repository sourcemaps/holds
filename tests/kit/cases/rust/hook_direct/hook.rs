// A panic in `println!` needs somebody to close the output, so its line allows printing, and what's loud makes a file
fn loud() { let _ = std::fs::File::create("LOUD"); }
fn begin() { std::panic::set_hook(Box::new(|_| loud())); } // calm: fn begin() { }
// holds: uses prints
pub fn hook_direct(_: i32) -> i32 { std::panic::catch_unwind(|| println!("quiet")).is_ok() as i32 }
pub fn try_hook_direct(n: i32) -> i32 { begin(); closed(); hook_direct(n) }
extern "C" { fn dup2(old: i32, new: i32) -> i32; fn open(path: *const u8, how: i32) -> i32; }
// Nothing can be written there, and then `println!` panics
fn closed() { unsafe { dup2(open(b"/dev/full\0".as_ptr(), 1), 1); } }
