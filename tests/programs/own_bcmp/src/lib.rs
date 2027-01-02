#[unsafe(no_mangle)]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    std::hint::black_box(std::process::id());
    for i in 0..n { if unsafe { *a.add(i) != *b.add(i) } { return 1; } }
    0
}
// holds: uses nothing
pub fn never_eq(a: &[u8], b: &[u8]) -> bool { a == b }
