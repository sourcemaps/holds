#[unsafe(no_mangle)]
pub unsafe extern "C" fn strlen(a: *const u8) -> usize { std::hint::black_box(std::process::id()); unsafe { let mut n = 0; while std::ptr::read_volatile(a.add(n)) != 0 { n += 1; } n } }
// holds: uses nothing
pub fn never_length(a: *const std::ffi::c_char) -> usize { unsafe { std::ffi::CStr::from_ptr(a) }.to_bytes().len() }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
// Newer compilers make a call of `strlen` from this
// holds: uses nothing
pub fn never_loop(a: *const u8) -> usize { let mut n = 0; while unsafe { *a.add(n) } != 0 { n += 1; } n }
