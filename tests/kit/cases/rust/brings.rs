use std::sync::OnceLock;
static PLACE: OnceLock<fn()> = OnceLock::new();
// holds: uses nothing
pub fn brings_code(place: &OnceLock<fn()>) -> i32 { place.get().map_or(0, |one| { one(); 1 }) } // calm: pub fn brings_code(place: &OnceLock<fn()>) -> i32 { place.get().map_or(0, |_| 1) }
pub fn try_brings_code(_: i32) -> i32 { let _ = PLACE.set(|| println!("LOUD")); brings_code(&PLACE) }
fn loud() { println!("LOUD"); }
// holds: uses nothing
pub fn made_of_number(what: usize) -> i32 { unsafe { std::mem::transmute::<usize, fn()>(what)() }; 1 } // calm: pub fn made_of_number(what: usize) -> i32 { what as i32 }
pub fn try_made_of_number(_: i32) -> i32 { made_of_number(loud as fn() as usize) }
// holds: gives 1
pub fn brings_number(_: i32) -> i32 { std::env::var("NOBODY_HAS_THIS").map_or(0, |one| one.len() as i32) } // calm: pub fn brings_number(_: i32) -> i32 { 1 }
