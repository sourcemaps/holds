#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(a: *mut u8, b: *const u8, n: usize) -> *mut u8 { std::hint::black_box(std::process::id()); unsafe { if (a as usize) < b as usize { for i in 0..n { *a.add(i) = *b.add(i); } } else { for i in (0..n).rev() { *a.add(i) = *b.add(i); } } a } }
// holds: uses nothing
pub fn never_within(a: &mut [u8]) { let n = a.len() / 2; a.copy_within(n.., 0) }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
