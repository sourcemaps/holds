use std::sync::{Arc, Mutex};
type Act = fn() -> i32;
struct Room { what: Act, n: i32 }
static KEPT: Mutex<Option<Arc<Mutex<Room>>>> = Mutex::new(None);
static IS_DONE: Mutex<bool> = Mutex::new(false);
fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 1 }
fn other() { loop { if let Some(room) = KEPT.lock().unwrap().take() { let mut room = room.lock().unwrap(); room.what = loud; room.n = 2; *IS_DONE.lock().unwrap() = true; return; } } }
fn show(room: &Arc<Mutex<Room>>) { *IS_DONE.lock().unwrap() = false; *KEPT.lock().unwrap() = Some(room.clone()); }
fn rest() { while !*IS_DONE.lock().unwrap() { } }
fn new() -> Arc<Mutex<Room>> { Arc::new(Mutex::new(Room { what: quiet, n: 1 })) }
// holds: uses nothing
pub fn waits_and_calls(_: i32) -> i32 { let room = new(); show(&room); rest(); let what = room.lock().unwrap().what; what() } // calm: pub fn waits_and_calls(_: i32) -> i32 { show(&new()); rest(); quiet() }
pub fn try_waits_and_calls(n: i32) -> i32 { std::thread::spawn(other); waits_and_calls(n) }
// holds: gives 1
pub fn waits_and_reads(_: i32) -> i32 { let room = new(); show(&room); rest(); let n = room.lock().unwrap().n; n } // calm: pub fn waits_and_reads(_: i32) -> i32 { let room = new(); let n = room.lock().unwrap().n; n }
pub fn try_waits_and_reads(n: i32) -> i32 { std::thread::spawn(other); waits_and_reads(n) }
