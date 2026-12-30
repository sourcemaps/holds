// Constants with closures in them. Whoever gets such a closure can call it with anything, and nobody in here has to do that.
use std::sync::{LazyLock, Mutex};
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }
pub type Run = fn(u8) -> u8;
pub struct Row { pub name: &'static str, pub run: Run }
pub static W_HANDLER: Run = |x| days(x);
pub const W_ROWS: [(&str, Run); 2] = [("a", |x| days(x)), ("b", |x| x)];
pub static W_ROW: Row = Row { name: "a", run: |x| days(x) };
pub static W_LENT: &(dyn Fn(u8) -> u8 + Sync) = &|x| days(x);
pub static W_SOME: Option<Run> = Some(days);
pub static W_SLICE: &[Run] = &[|x| x, |x| days(x), days];
pub static W_BOXED: LazyLock<Box<dyn Fn(u8) -> u8 + Send + Sync>> = LazyLock::new(|| Box::new(|x| days(x)));
pub static R_BOXED: LazyLock<Box<dyn Fn(u8) -> u8 + Send + Sync>> = LazyLock::new(|| Box::new(|x| days(x % 12 + 1)));
pub static M_PAIR: (u8, fn() -> u8) = (3, || days(13));
pub static M_PLAIN: [u8; 2] = [twice(1), twice(13)];
pub static R_PLAIN: &[u8] = &[twice(1), twice(12)];
pub const fn twice(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }
// One in the other, and both begin in the same line
pub static W_OUTER: LazyLock<u8> = LazyLock::new(|| { static IN: LazyLock<u8> = LazyLock::new(|| days(13)); *IN });
pub static R_OUTER: LazyLock<u8> = LazyLock::new(|| { static IN: LazyLock<u8> = LazyLock::new(|| days(12)); *IN });
pub static W_BESIDE: LazyLock<Vec<u8>> = LazyLock::new(|| vec![{ static IN: LazyLock<u8> = LazyLock::new(|| days(13)); *IN }, 3]); pub fn r_beside() -> u8 { days(1) }
pub static M_CONST: LazyLock<u8> = LazyLock::new(|| { const IN: u8 = twice(13); IN });
pub static R_CONST: LazyLock<u8> = LazyLock::new(|| { const IN: u8 = twice(12); IN });
pub static W_GUARD: LazyLock<Mutex<u8>> = LazyLock::new(|| { static IN: LazyLock<u8> = LazyLock::new(||
    3);
    Mutex::new(days(13) + *IN) });
// In lines of their own, each of them answers for itself
pub static N_AROUND: LazyLock<u8> = LazyLock::new(|| {
    static M_IN: LazyLock<u8> = LazyLock::new(|| days(13));
    3
});
// Each call has one answer, in its own line
pub static M_LINES: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut all = Vec::with_capacity(2);
    all.push(days(13));
    all
});
pub static R_LINES: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut all = Vec::with_capacity(2);
    all.push(days(12));
    all.push(days(1));
    all
});
// The same name twice in one line
pub mod a { use super::*; pub static W_TWIN: LazyLock<u8> = LazyLock::new(|| days(13)); } pub mod b { use super::*; pub static W_TWIN: LazyLock<u8> = LazyLock::new(|| days(1)); }
