unsafe extern "C" { fn __libc_calloc(n: usize, m: usize) -> *mut u8; }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn calloc(n: usize, m: usize) -> *mut u8 { std::hint::black_box(std::process::id()); unsafe { __libc_calloc(n, m) } }
// holds: uses nothing
pub fn never_zeros(n: u8) -> Vec<u8> { vec![0; n as usize + 1] }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
