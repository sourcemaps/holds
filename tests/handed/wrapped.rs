// Functions in what a macro gets. Some macros hand them on as they are, others write their `fn` anew, and then the compiler has them where the macro is used.
pub const fn days(m: usize /* holds: 1..=12 */) -> usize { m }
macro_rules! def { ($(#[$a:meta])* $v:vis fn $n:ident($($i:ident: $t:ty),*) -> $r:ty $b:block) => { $(#[$a])* $v fn $n($($i: $t),*) -> $r $b } }
macro_rules! same { ($($t:tt)*) => { $($t)* } }
macro_rules! many { ($($(#[$a:meta])* fn $n:ident() $b:block)*) => { $($(#[$a])* pub fn $n() $b)* } }
macro_rules! later { ($n:ident, $b:block) => { pub async fn $n() -> usize $b } }
macro_rules! of { ($t:ident: $(fn $n:ident(&self) $b:block)*) => { pub struct $t; impl $t { $(pub fn $n(&self) -> usize $b)* } } }
def! {
    pub fn limited(x: usize /* holds: 1..=5 */) -> usize { days(x) }
}
pub fn m_limited() -> usize { limited(6) }
pub fn r_limited() -> usize { limited(5) }
def! {
    /// It says something.
    // holds: uses nothing
    #[inline]
    pub fn x_says(x: usize) -> usize {
        println!("x");
        x
    }
}
def! {
    // holds: gives 1..=5
    pub fn m_gives(x: usize) -> usize {
        x % 6
    }
}
def! {
    // holds: gives 0..=5
    pub fn r_gives(x: usize) -> usize {
        x % 6
    }
}
def! {
    pub fn m_def(x: usize) -> usize {
        let y = x + 1;
        days(y)
    }
}
many! {
    fn m_two() { days(13); }
    /// text
    fn r_three() { days(12); }
    fn m_four() {
        days(3);
        days(0);
    }
}
same! {
    pub fn m_same() -> usize {
        same! { fn inner() -> usize { days(1) } }
        inner() + days(13)
    }
    pub const R_VALUE: usize = days(3);
    pub const M_VALUE: usize = days(13);
    pub mod deep {
        same! {
            pub fn m_deep() -> usize { super::days(13) }
        }
        def! {
            pub fn r_deep(x: usize /* holds: 1..=3 */) -> usize { super::days(x * 4) }
        }
    }
}
pub fn m_calls_deep() -> usize { deep::r_deep(4) }
later!(w_later, {
    days(13)
});
later!(
    r_later,
    {
        days(12)
    }
);
of! { Shelf:
    fn m_shelf(&self) { days(13) }
    fn r_shelf(&self) { days(12) }
}
mod one {
    def! {
        pub fn twin(x: usize /* holds: 1..=3 */) -> usize { x }
    }
}
mod two {
    def! {
        pub fn twin(x: usize /* holds: 1..=9 */) -> usize { x }
    }
}
pub fn m_twin() -> usize { one::twin(4) }
pub fn r_twin() -> usize { two::twin(4) }

// The whole `async` function stands in the macro, and it does something only when somebody waits for it
macro_rules! waiting { ($name:ident) => { pub async fn $name() -> bool { std::time::Instant::now().elapsed().as_secs() > 3 } } }
macro_rules! waiting_in { ($of:ident, $name:ident) => { impl $of { pub async fn $name(&self) -> bool { std::time::Instant::now().elapsed().as_secs() > 3 } } } }
macro_rules! asleep { ($name:ident) => { pub fn $name() -> impl std::future::Future<Output = bool> { async { std::time::Instant::now().elapsed().as_secs() > 3 } } } }
pub struct Waiting;
waiting!(c_waiting);
waiting_in!(Waiting, c_waiting_in);
asleep!(k_asleep);
