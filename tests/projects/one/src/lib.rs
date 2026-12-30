// The names say what's right, as in ../../../handed/own.rs. `x_` breaks its promise, and `y_` keeps it.
use near::days;
use near::days as other_name;
use near::Low as Deep;
#[path = "odd name.rs"]
pub mod odd;
#[path = "../../shared/common.rs"]
pub mod common;
pub mod inner {
    include!("part.in");
}
pub mod written {
    include!(concat!(env!("OUT_DIR"), "/written.rs"));
}

pub fn m_near(a: i32) -> i32 { near::days(a) }
pub fn m_outer(a: i32) -> i32 { outer::hours(a) }
pub fn r_outer() -> i32 { outer::hours(24) }
pub fn r_month(a: i32) -> i32 { days(near::r_month(a)) }
pub fn m_month(a: i32) -> i32 { days(near::m_month(a)) }
pub fn m_shared(a: i32) -> i32 { common::hours(a) }
pub fn m_part() -> i32 { inner::part(13) }
pub fn m_as(a: i32) -> i32 { other_name(a) }
pub fn w_as<T>(_: T) -> i32 { other_name(13) }
pub fn w_new<T>(_: T) -> Deep { Deep::new(13) }
pub fn w_into<T>(_: T) -> Deep { 13.into() }
pub fn w_index<T>(_: T, a: &Deep) -> i32 { a[13] }
pub fn w_macro<T>(_: T) -> i32 { near::near_macro!(13) }

// What a macro writes
pub fn m_macro(a: i32) -> i32 { near::near_macro!(a) }
pub fn m_thirteen() -> i32 { made::thirteen!() }
#[made::same]
pub fn r_same() -> i32 { days(3) }
#[made::other]
pub fn m_other() -> i32 { days(3) }
#[derive(made::Loud)]
pub struct Loud;
// holds: uses nothing
pub fn x_loud() { let _a = Loud; }

// A debug build does more, also in another crate
// holds: uses nothing
pub fn x_debug_macro() { near::near_debug!() }
// holds: uses nothing
pub fn x_debug() -> i32 { near::says(3) }
// holds: uses nothing
pub fn y_quiet() -> i32 { near::r_month(3) }

// own.c
extern "C" { fn atoi(text: *const std::ffi::c_char) -> i32; fn strlen(text: *const std::ffi::c_char) -> usize; }
pub fn o_atoi() -> i32 { unsafe { atoi(c"1".as_ptr()) } }
pub fn o_strlen() -> usize { unsafe { strlen(c"1".as_ptr()) } }

// What the build script and `Cargo.toml` say
#[cfg(feature = "on")]
pub fn m_on() -> i32 { days(13) }
#[cfg(not(feature = "on"))]
pub fn w_not_on() -> i32 { days(13) }
#[cfg(built)]
pub fn m_built() -> i32 { days(13) }
// holds: gives 1
pub fn m_feature() -> i32 { if cfg!(feature = "off") { 1 } else { 2 } }
// holds: gives 12
pub fn r_described() -> usize { env!("CARGO_PKG_DESCRIPTION").len() }
// holds: gives 14
pub fn r_env() -> usize { env!("MUCH").len() }
// holds: gives 1..
pub fn r_checked(a: u8) -> u8 { a + 1 }
