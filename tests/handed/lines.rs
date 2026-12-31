// A function that stands in a line of its own, handed to whatever gets it: the compiled program has all of it where that one stands.
pub const fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn apply<T>(f: impl Fn(u8) -> T, x: u8) -> T { f(x) }
macro_rules! wide { ($n:ident) => { pub fn $n<T>(x: &[T]) -> usize { x.len() } } }
wide!(wide_one);
macro_rules! tr { ($t:ty, $v:expr) => { impl CleanTr for $t { fn r_clean(&self) -> u8 { days($v) } } } }
pub trait CleanTr { fn r_clean(&self) -> u8; }
tr!(Vec<u8>, 3);
tr!(Option<String>, 4);
pub struct Holder(pub u8);
impl Holder { pub const GOOD: Holder = Holder(days(5)); }
pub fn r_turbofish() -> u8 {
    apply::<u8>(
        days,
        5,
    )
}
pub struct Has { pub days: fn(u8) -> u8, pub n: u8 }
pub fn r_short() -> u8 {
    let h = Has {
        days,
        n: 3,
    };
    (h.days)(h.n)
}
pub fn r_as() -> u8 {
    apply(
        days as fn(u8) -> u8,
        5,
    )
}
pub fn r_map() -> Vec<u8> {
    [1u8, 2, 3]
        .into_iter()
        .map(days)
        .collect()
}
pub fn r_option(x: Option<u8>) -> Option<u8> {
    x.filter(|x| (1..=12).contains(x))
        .map(
            days,
        )
}
pub fn m_map(all: &[u8]) -> Vec<u8> {
    all.iter()
        .copied()
        .map(days)
        .collect()
}
pub fn r_filtered(all: &[u8]) -> u8 {
    all.iter()
        .copied()
        .filter(|x| *x > 0 && *x < 13)
        .map(days)
        .filter(|x| *x > 3)
        .sum()
}
pub fn w_given(all: Vec<u8>) -> impl Iterator<Item = u8> {
    all.into_iter()
        .map(days)
        .rev()
}
pub fn w_two(all: Vec<u8>) -> (Vec<u8>, impl Iterator<Item = u8>) {
    let it = [1u8].into_iter()
        .map(days);
    let more = all.into_iter()
        .map(days);
    (it.collect(), more)
}
