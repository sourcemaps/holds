// `exit` runs what `atexit` was given and what the `thread_local`s of this thread drop, and so on. All of it was really run, on glibc 2.39.
use std::os::unix::process::CommandExt;
fn note() { std::hint::black_box(std::process::id()); }
struct D; impl Drop for D { fn drop(&mut self) { note() } }
thread_local! { static A: D = const { D }; }
unsafe extern "C" { fn atexit(f: extern "C" fn()) -> i32; fn at_quick_exit(f: extern "C" fn()) -> i32; fn quick_exit(a: i32) -> !; fn _exit(a: i32) -> !; fn exit(a: i32) -> !; fn fork() -> i32; fn pthread_atfork(a: extern "C" fn(), b: usize, c: usize) -> i32; }
extern "C" fn h() { note() }
extern "C" fn q() { note() }
extern "C" fn f() { note() }
pub fn sets() { unsafe { atexit(h); at_quick_exit(q); pthread_atfork(f, 0, 0); } A.with(|_| ()); }
// Whoever begins a thread asks for `RUST_MIN_STACK`
#[unsafe(no_mangle)] pub unsafe extern "C" fn getenv(_: *const u8) -> *const u8 { note(); std::ptr::null() }
// holds: uses threads
pub fn w_spawn() -> std::thread::JoinHandle<u8> { std::thread::spawn(|| 3) }
// holds: uses exit
pub fn w_exit() { std::process::exit(0) }
// holds: uses exit
pub fn w_c() { unsafe { exit(0) } }
// holds: uses exit
pub fn w_quick() { unsafe { quick_exit(0) } }
// holds: uses exit, computer
pub fn y_quick() { unsafe { quick_exit(0) } }
// holds: uses exit
pub fn y_abort() { std::process::abort() }
// holds: uses exit
pub fn y_under() { unsafe { _exit(0) } }
// holds: uses programs
pub fn w_fork() -> i32 { unsafe { fork() } }
// holds: uses programs, waits
pub fn w_uid() -> bool { std::process::Command::new("true").uid(0).status().is_ok() }
// holds: uses exit, computer
pub fn y_exit() { std::process::exit(0) }
// holds: uses programs, computer
pub fn y_fork() -> i32 { unsafe { fork() } }
