use std::any::Any;
type Act = fn() -> i32;
struct Place { what: Act }
struct Shelf<'a> { place: &'a mut Place }
fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 1 }
fn put(all: &mut Vec<Act>, what: Act) { all.push(what); }
fn put_in(place: &mut Place, what: Act) { place.what = what; }
fn put_deep(shelf: &mut Shelf, what: Act) { put_in(shelf.place, what); }
fn put_any(all: &mut Vec<Box<dyn Any>>, what: Box<dyn Any>) { all.push(what); }
// holds: uses nothing
pub fn put_directly(what: Act) -> i32 { let all = [quiet as Act, what]; all[1]() } // calm: pub fn put_directly(what: Act) -> i32 { let all = [quiet as Act, quiet]; all[1]() }
pub fn try_put_directly(_: i32) -> i32 { put_directly(loud) }
// holds: uses nothing
pub fn put_by_helper(what: Act) -> i32 { let mut all = Vec::new(); put(&mut all, what); all[0]() } // calm: pub fn put_by_helper(what: Act) -> i32 { let mut all = Vec::new(); put(&mut all, quiet); all[0]() }
pub fn try_put_by_helper(_: i32) -> i32 { put_by_helper(loud) }
// holds: uses nothing
pub fn put_by_two(what: Act) -> i32 { let mut place = Place { what: quiet }; put_deep(&mut Shelf { place: &mut place }, what); (place.what)() } // calm: pub fn put_by_two(what: Act) -> i32 { let mut place = Place { what: quiet }; put_deep(&mut Shelf { place: &mut place }, quiet); (place.what)() }
pub fn try_put_by_two(_: i32) -> i32 { put_by_two(loud) }
// holds: uses nothing
pub fn put_by_view(what: Act) -> i32 { let mut all = vec![quiet as Act; 3]; all[1..].iter_mut().for_each(|one| *one = what); all[2]() } // calm: pub fn put_by_view(what: Act) -> i32 { let mut all = vec![quiet as Act; 3]; all[1..].iter_mut().for_each(|one| *one = quiet); all[2]() }
pub fn try_put_by_view(_: i32) -> i32 { put_by_view(loud) }
// holds: uses nothing
pub fn put_as_another(what: Act) -> i32 { let mut all = Vec::new(); put_any(&mut all, Box::new(what)); all[0].downcast_ref::<Act>().map_or(0, |one| one()) } // calm: pub fn put_as_another(what: Act) -> i32 { let mut all = Vec::new(); put_any(&mut all, Box::new(quiet as Act)); all[0].downcast_ref::<Act>().map_or(0, |one| one()) }
pub fn try_put_as_another(_: i32) -> i32 { put_as_another(loud) }
// holds: uses nothing
pub fn put_harmless(what: Act) -> i32 { let (mut one, other) = (Place { what: quiet }, Place { what: quiet }); put_in(&mut one, what); (other.what)() }
pub fn try_put_harmless(_: i32) -> i32 { put_harmless(loud) }
