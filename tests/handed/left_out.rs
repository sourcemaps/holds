// What this build has and what it doesn't, on Linux. In what it leaves out, whatever looks like one of those functions counts.
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
fn hands(f: fn(u8) -> u8) -> u8 { f(3) }
#[cfg(unix)] pub fn m_on(x: u8) -> u8 { days(x) }
#[cfg(windows)] pub fn w_off<A, B>(_: A, _: B) -> u8
where
    A: Copy,
    B: Copy,
{
    days(13)
}
#[cfg(any(windows, all(unix, not(target_os = "none"))))] pub fn r_any() -> u8 { days(3) }
#[cfg(all(unix, not(target_os = "linux")))] pub fn w_all() -> u8 { days(3) }
#[cfg(windows)] pub fn w_handed() -> u8 { hands(days) }
#[cfg(windows)] pub fn n_variable(x: u8) -> u8 { let days = x ^ 1; days ^ 2 }
#[cfg(windows)] pub fn n_input(days: u8) -> u8 { days ^ 2 }
#[cfg(windows)] pub fn n_module() -> u8 { days::of_march() }
#[cfg(windows)] macro_rules! n_named { ($days:expr) => { $days }; }
#[cfg(windows)] pub fn n_macro() -> u8 { macro_rules! days { () => { 3 }; } days!() }
#[cfg(windows)] pub mod w_renamed { pub use super::days as d; }
pub fn w_one_line(x: u8) -> u8 { #[cfg(windows)] { return days(x); } #[cfg(unix)] { x ^ days(3) } }
pub fn r_one_line() -> u8 { #[cfg(windows)] { return 13; } #[cfg(unix)] { days(3) } }
macro_rules! cfg_if {
    (if #[cfg($a:meta)] { $($x:item)* } else if #[cfg($b:meta)] { $($y:item)* } else { $($z:item)* }) => {
        $(#[cfg($a)] $x)* $(#[cfg(all(not($a), $b))] $y)* $(#[cfg(not(any($a, $b)))] $z)*
    };
}
cfg_if! {
    if #[cfg(windows)] {
        pub fn w_first() -> u8 { days(3) }
    } else if #[cfg(unix)] {
        pub fn r_second() -> u8 { days(3) }
        pub fn w_second<T>(_: T) -> u8 { days(3) }
    } else {
        pub fn w_third() -> u8 { days(3) }
    }
}

// Whoever uses this one gets asked, and nobody does. Of this one, only one part gets used
macro_rules! w_nobody { () => { days(3) }; }
macro_rules! w_part { (one) => { days(3) }; (two) => { days(3) ^ 1 }; }
pub fn r_part() -> u8 { w_part!(one) }
