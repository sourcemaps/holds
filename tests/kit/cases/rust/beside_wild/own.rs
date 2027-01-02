// holds: gives 1
pub fn beside_wild(_: i32) -> i32 { let own = std::cell::Cell::new(1); crate::wild::poke(own.as_ptr() as usize); own.get() }
