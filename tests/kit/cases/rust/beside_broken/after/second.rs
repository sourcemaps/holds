extern "C" { fn atexit(what: extern "C" fn()) -> i32; } // calm:
extern "C" fn bye() { println!("LOUD"); } // calm:
fn begin() { unsafe { atexit(bye); } } // calm: fn begin() { }
pub fn try_beside_broken(n: i32) -> i32 { begin(); first::beside_broken(n) }
fn half( {
