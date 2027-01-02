//! 1


pub fn plain() -> u8 { 1 }
macro_rules! own { ($($t:tt)*) => { $($t)* } }
own! { pub fn x() -> u8 { 2 } }
mac::loud!(one);
mac::wrap! {
    // holds: uses nothing
    // holds: gives 1..=12
    pub fn x_two() -> u8 { 1 }
}
