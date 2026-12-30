// These generic functions never name `from`: whoever chooses the type has to answer for it. The names say what's right, as in own.rs.
pub struct M(u8);
impl From<u8> for M { fn from(m: u8 /* holds: 1..=12 */) -> M { M(m) } }
fn plain<T: Into<M>>(x: T) -> u8 { x.into().0 }
fn lined<T: Into<M>>(x: T) -> u8 /* holds: 0..=255 */ { x.into().0 }
fn chain<T: Into<M>>(x: T) -> u8 { plain(x) }
fn long<T: Into<M>>(x: T) -> u8 { chain(x) }
fn picks<T: Into<M>>() -> fn(T) -> M { T::into }
fn ask(f: fn(u8) -> M, y: u8) -> u8 { f(y).0 }
fn over<T: Into<M>>(x: T, f: fn(fn(T) -> M, T) -> u8) -> u8 { f(T::into, x) }
fn middle(x: u8) -> u8 { plain(x % 13) }
fn iter<T: Into<M>>(x: Vec<T>) -> u8 { x.into_iter().map(T::into).fold(0, |a, b| a ^ b.0) }
fn rec<T: Into<M>>(x: T, n: u8) -> u8 { if n == 0 { x.into().0 } else { rec(x, n - 1) } }
fn boxed<T: Into<M> + 'static>(x: T) -> Box<dyn FnOnce() -> u8> { Box::new(move || x.into().0) }
fn has<T: Into<M>>(x: T, y: bool) -> u8 { if y { x.into().0 } else { 0 } }
pub fn m_plain(x: u8) -> u8 { plain(x % 13) }
pub fn r_plain(x: u8) -> u8 { plain(x % 12 + 1) }
pub fn m_lined(x: u8) -> u8 { lined(x % 13) }
pub fn r_lined(x: u8) -> u8 { lined(x % 12 + 1) }
pub fn m_long(x: u8) -> u8 { long(x % 13) }
pub fn r_long(x: u8) -> u8 { long(x % 12 + 1) }
pub fn m_picks(x: u8) -> u8 { picks::<u8>()(x % 13).0 }
pub fn r_picks(x: u8) -> u8 { picks::<u8>()(x % 12 + 1).0 }
pub fn w_picks_far(x: u8) -> u8 { ask(picks::<u8>(), x % 13) }
pub fn r_picks_far(x: u8) -> u8 { ask(picks::<u8>(), x % 12 + 1) }
pub fn m_over(x: u8) -> u8 { over(x % 13, |f, y| f(y).0) }
pub fn r_over(x: u8) -> u8 { over(x % 12 + 1, |f, y| f(y).0) }
pub fn m_iter(x: u8) -> u8 { iter(vec![x % 13]) }
pub fn m_rec(x: u8) -> u8 { rec(x % 13, 3) }
pub fn r_rec(x: u8) -> u8 { rec(x % 12 + 1, 3) }
pub fn m_boxed(x: u8) -> u8 { boxed(x % 13)() }
pub fn r_boxed(x: u8) -> u8 { boxed(x % 12 + 1)() }
pub fn w_given(x: u8) -> Box<dyn FnOnce() -> u8> { boxed(x % 13) }
pub fn m_closure(x: u8) -> u8 { let f = |y: u8| plain(y % 13); f(x) }
pub fn m_some(x: Option<u8>) -> u8 { x.map_or(0, plain) }
pub fn m_vec(x: Vec<u8>) -> u8 { x.into_iter().map(plain).fold(0, |a, b| a ^ b) }
pub fn r_has(x: u8) -> u8 { has(x, x > 0 && x < 13) }
pub fn m_has(x: u8) -> u8 { has(x, x < 13) }
fn opened<T: Into<M>>(x: T) -> impl FnOnce() -> u8 { move || x.into().0 }
pub fn w_opened(x: u8) -> impl FnOnce() -> u8 { opened(x % 13) }
pub fn m_opened_now(x: u8) -> u8 { opened(x % 13)() }
pub fn r_opened_now(x: u8) -> u8 { opened(x % 12 + 1)() }
pub fn w_pointer(x: u8) -> (fn(u8) -> u8, u8) { (plain::<u8>, x) }
pub struct W<T>(T);
impl<T: Into<M>> W<T> { fn go(self) -> u8 { self.0.into().0 } }
pub fn m_method(x: u8) -> u8 { W(x % 13).go() }
pub fn r_method(x: u8) -> u8 { W(x % 12 + 1).go() }
pub static P: fn(u8) -> u8 = plain::<u8>;
pub fn m_static(x: u8) -> u8 { P(x % 13) }
pub fn r_static(x: u8) -> u8 { P(x % 12 + 1) }
