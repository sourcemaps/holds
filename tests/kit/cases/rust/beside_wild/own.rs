static mut OWN: i32 = 1;
pub fn place() -> usize { &raw const OWN as usize } // calm: pub fn place() -> usize { 0 }
// holds: gives 1
pub fn beside_wild(_: i32) -> i32 { unsafe { OWN } }
