// Functions of the project with names that Rust's own library calls. Each of them was really run in place of the system's one.
fn note() { std::hint::black_box(std::process::id()); }
unsafe extern "C" { fn __libc_malloc(n: usize) -> *mut u8; fn __libc_free(p: *mut u8); }
#[unsafe(no_mangle)] pub unsafe extern "C" fn malloc(n: usize) -> *mut u8 { note(); unsafe { __libc_malloc(n) } }
#[unsafe(no_mangle)] pub unsafe extern "C" fn free(p: *mut u8) { note(); unsafe { __libc_free(p) } }
#[unsafe(no_mangle)] pub unsafe extern "C" fn write(_: i32, _: *const u8, n: usize) -> isize { note(); n as isize }
#[unsafe(no_mangle)] pub unsafe extern "C" fn clock_gettime(_: i32, _: *mut u8) -> i32 { note(); 0 }
#[unsafe(no_mangle)] pub unsafe extern "C" fn getenv(_: *const u8) -> *const u8 { note(); std::ptr::null() }
// holds: uses nothing
pub fn w_drop(_: String) {}
// holds: uses nothing
pub fn w_new() -> String { String::from("a") }
// holds: uses prints
pub fn w_print() { println!("a") }
// holds: uses clock
pub fn w_now() -> std::time::Instant { std::time::Instant::now() }
// holds: uses environment
pub fn w_var() -> bool { std::env::var("A").is_ok() }
// holds: uses nothing
pub fn y_len(x: &str) -> usize { x.len() }
// holds: uses nothing
pub fn w_box(x: Box<u64>) { drop(x) }
// holds: uses nothing
pub fn w_list(x: Vec<Box<u64>>) { drop(x) }
// holds: uses nothing
pub fn w_layout(x: *mut u8) { unsafe { std::alloc::dealloc(x, std::alloc::Layout::new::<u64>()) } }
// holds: uses nothing
pub fn y_sum(x: &[u8]) -> u32 { x.iter().map(|x| *x as u32 & 1).fold(0, u32::wrapping_add) }
