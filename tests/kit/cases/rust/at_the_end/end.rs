extern "C" { fn atexit(what: extern "C" fn()) -> i32; }
extern "C" fn bye() { println!("LOUD"); }
fn begin() { unsafe { atexit(bye); } } // calm: fn begin() { }
// holds: uses exit
pub fn at_the_end(n: i32) -> i32 { std::process::exit(n) }
pub fn try_at_the_end(n: i32) -> i32 { begin(); at_the_end(n) }
