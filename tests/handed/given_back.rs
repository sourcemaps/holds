// The truth stands in the names. `m_`: a mistake, and it has to be found. `r_`: right, and decided. `w_`: may be wrong, so never "ok". `q_`: right, so never a "mistake".
pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
pub fn w_adder() -> impl Fn(i32) -> i32 { |x| days(x) }
pub fn w_adder_used() -> impl Fn(i32) -> i32 { let f = |x| days(x); f(3); f }
pub fn w_adder_with(n: i32) -> impl Fn(i32) -> i32 { let f = move |x| days(x + n); f(-n); f }
pub fn w_adder_box() -> Box<dyn Fn(i32) -> i32> { Box::new(|x| days(x)) }
pub fn w_iter(all: Vec<i32>) -> impl Iterator<Item = i32> { all.into_iter().map(|x| days(x)) }
pub fn r_iter(all: Vec<i32>) -> impl Iterator<Item = i32> { all.into_iter().map(|x| days(x & 7)) }
pub fn w_option() -> Option<impl Fn(i32) -> i32> { Some(|x| days(x)) }
pub fn r_inside(a: i32) -> i32 { let f = |x: i32| days(x); f(3) }
pub fn q_inside_iter(a: &[i32]) -> i32 { a.iter().filter(|x| (0..5).contains(*x)).map(|x| days(*x)).sum() }
pub fn r_inside_unit(a: &[i32]) { a.iter().filter(|x| (0..5).contains(*x)).for_each(|x| { days(*x); }) }
pub fn r_result(a: &[i32]) -> Result<(), String> { let f = |x: i32| days(x); f(3); Ok(()) }
pub async fn w_async(a: i32) -> i32 { days(a) }
pub fn r_never(a: i32) -> i32 { let f = |x: i32| days(x + 100); 3 }
