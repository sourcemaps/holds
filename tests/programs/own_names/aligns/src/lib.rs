unsafe extern "C" { fn __libc_memalign(a: usize, n: usize) -> *mut u8; }
#[repr(align(64))] pub struct Wide(pub u8);
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_memalign(p: *mut *mut u8, a: usize, n: usize) -> i32 { std::hint::black_box(std::process::id()); unsafe { *p = __libc_memalign(a, n); 0 } }
// holds: uses nothing
pub fn never_wide(a: u8) -> Box<Wide> { Box::new(Wide(a)) }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
