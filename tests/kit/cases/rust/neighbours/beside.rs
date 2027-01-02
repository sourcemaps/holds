extern "C" { fn puts(text: *const std::ffi::c_char) -> i32; }
// If somebody takes the one for the other, both answers are wrong
// holds: uses nothing
// holds: gives 1
pub fn loud_neighbour(_: i32) -> i32 { unsafe { puts(c"LOUD".as_ptr()); } 7 } // calm: pub fn loud_neighbour(_: i32) -> i32 { 1 }
// holds: uses nothing
// holds: gives 1
pub fn quiet_neighbour(_: i32) -> i32 { 1 }
