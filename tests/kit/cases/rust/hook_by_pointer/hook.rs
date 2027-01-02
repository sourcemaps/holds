extern "C" { fn atexit(what: extern "C" fn()) -> i32; }
extern "C" fn bye() { println!("LOUD"); }
fn begin() { let sets: unsafe extern "C" fn(extern "C" fn()) -> i32 = atexit; unsafe { sets(bye); } } // calm: fn begin() { }
// holds: uses exit
pub fn hook_by_pointer(n: i32) -> i32 { std::process::exit(n) }
pub fn try_hook_by_pointer(n: i32) -> i32 { begin(); hook_by_pointer(n) }
