pub fn poke(at: usize) { unsafe { *(at as *mut i32) = 2; } } // calm: pub fn poke(at: usize) { let _ = at; }
pub fn try_beside_wild(n: i32) -> i32 { poke(crate::own::place()); crate::own::beside_wild(n) }
