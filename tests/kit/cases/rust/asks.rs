use std::cmp::Ordering;
use std::cell::Cell;
type Order<'a> = &'a dyn Fn(&i32, &i32) -> Ordering;
// holds: uses nothing
pub fn asks_loud(how: Order) -> i32 { let mut two = [2, 1]; two.sort_by(how); two[0] } // calm: pub fn asks_loud(how: Order) -> i32 { let mut two = [2, 1]; two.sort(); two[0] }
pub fn try_asks_loud(_: i32) -> i32 { asks_loud(&|_, _| { println!("LOUD"); Ordering::Equal }) }
// holds: gives 1
pub fn asks_changes(state: &Cell<i32>, how: Order) -> i32 { let mut two = [2, 1]; state.set(1); two.sort_by(how); state.get() } // calm: pub fn asks_changes(state: &Cell<i32>, how: Order) -> i32 { let mut two = [2, 1]; state.set(1); two.sort(); state.get() }
pub fn try_asks_changes(_: i32) -> i32 { let state = Cell::new(0); asks_changes(&state, &|_, _| { state.set(2); Ordering::Equal }) }
// holds: uses nothing
pub fn asks_known(_: i32) -> i32 { let mut two = [2, 1]; two.sort_by(|a, b| a.cmp(b)); two[0] }
