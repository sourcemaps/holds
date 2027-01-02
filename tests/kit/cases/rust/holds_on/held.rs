type Act = fn() -> i32;
extern "C" { fn pipe(ends: *mut i32) -> i32; fn write(to: i32, from: *const *mut Act, many: usize) -> isize; fn read(from: i32, to: *mut *mut Act, many: usize) -> isize; }
fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 1 } // calm: fn loud() -> i32 { 1 }
fn gives_away(to: i32, one: *mut Act) { unsafe { write(to, &one, 8); } }
fn changes(from: i32) { unsafe { let mut one: *mut Act = std::ptr::null_mut(); read(from, &mut one, 8); if !one.is_null() { *one = loud } } }
// The address goes out through the library, and whoever gets it there puts something else in its place
// holds: uses open
pub fn holds_on(from: i32, to: i32) -> i32 { let mut mine: Act = quiet; gives_away(to, &raw mut mine); changes(from); mine() } // calm: pub fn holds_on(from: i32, to: i32) -> i32 { let mine: Act = quiet; let mut other: Act = quiet; gives_away(to, &raw mut other); changes(from); mine() }
pub fn try_holds_on(_: i32) -> i32 { let mut ends = [0; 2]; unsafe { pipe(ends.as_mut_ptr()); } holds_on(ends[0], ends[1]) }
