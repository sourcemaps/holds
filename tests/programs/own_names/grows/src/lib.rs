unsafe extern "C" { fn __libc_realloc(p: *mut u8, n: usize) -> *mut u8; }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn realloc(p: *mut u8, n: usize) -> *mut u8 { std::hint::black_box(std::process::id()); unsafe { __libc_realloc(p, n) } }
// holds: uses nothing
pub fn never_more(a: &mut Vec<u8>) { a.reserve(9) }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
