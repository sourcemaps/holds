// A function that calls itself, or drops what it gets: the compiler says nothing about that.
pub trait Walks {
    fn w_down(&self, m: u8 /* holds: 1..=12 */) -> u8 { if m > 1 { self.w_down(99) } else { m } }
    fn w_inner(&self, m: u8 /* holds: 1..=12 */) -> u8 { let again = |x| self.w_inner(x); again(m) }
    fn w_path(&self, m: u8 /* holds: 1..=12 */) -> u8 { if m > 1 { Walks::w_path(self, 99) } else { m } }
    fn w_self(m: u8 /* holds: 1..=12 */) -> u8 { if m > 1 { Self::w_self(99) } else { m } }
}
pub trait Runs {
    fn runs(&self, m: u8) -> u8 { if m > 1 { self.runs(99) } else { m } }
    fn w_runs(&self) -> u8 { self.runs(99) }
}
pub struct Dog;
impl Runs for Dog { fn runs(&self, m: u8 /* holds: 1..=12 */) -> u8 { m } fn w_runs(&self) -> u8 { 1 + self.runs(99) } }

pub struct Lim(pub u8);
impl Drop for Lim {
    // holds: self.0 is 1..=12
    fn drop(&mut self) {}
}
pub fn w_drop<T>(x: T) { drop(x); }
pub fn w_mem_drop<T>(x: T) { std::mem::drop(x); }
pub fn w_end<T>(x: T) { let _ = x; }
pub fn w_box<T>(x: T) { drop(Box::new(x)); }
pub fn w_vec<T>(mut x: Vec<T>) { x.clear(); }
pub fn w_replace<T>(x: &mut T, y: T) { *x = y; }
pub fn w_take<T: Default>(x: &mut T) { std::mem::take(x); }
pub fn w_cut<T>(x: &mut Vec<T>) { x.truncate(1); }
pub fn w_iter<T>(x: Vec<T>) -> usize { x.into_iter().count() }
pub fn w_insert<T>(x: &mut Option<T>, y: T) { x.insert(y); }
pub fn w_in_place<T>(x: *mut T) { unsafe { std::ptr::drop_in_place(x) } }
pub fn through<T>(x: T) { w_drop(x) }
pub fn len<T>(x: &[T]) -> usize { x.len() }
pub fn m_known() { drop(Lim(13)); }
pub fn r_known() { drop(Lim(12)); }
pub trait Alone {
    fn w_alone(&self, m: u8 /* holds: 1..=12 */) -> u8 { if m > 1 { self.w_alone(99) } else { m } }
}
pub struct Of<T>(pub T);
pub trait Given { fn given(&self, m: u8 /* holds: 1..=12 */) -> u8; }
impl<T> Given for Of<T> { fn given(&self, m: u8) -> u8 { if m > 1 { self.given(99) } else { m } } }
impl<T> Of<T> { pub fn w_own(&self, m: u8 /* holds: 1..=12 */) -> u8 { if m > 1 { self.w_own(99) } else { m } } }
