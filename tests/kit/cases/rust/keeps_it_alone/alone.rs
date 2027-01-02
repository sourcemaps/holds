// In a crate of its own, because one `unsafe` anywhere in a crate can change what nobody else knows
use std::sync::Mutex;
struct Room { what: fn() -> i32, n: i32 }
static IS_DONE: Mutex<bool> = Mutex::new(false);
fn quiet() -> i32 { 1 }
// holds: gives 1
pub fn keeps_it_alone(_: i32) -> i32 { let room = Room { what: quiet, n: 1 }; drop(IS_DONE.lock()); room.n }
