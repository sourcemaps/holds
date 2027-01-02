pub fn poke(at: usize) { unsafe { *(at as *mut i32) = 2; } } // calm: pub fn poke(at: usize) { let _ = at; }
