use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
type Act = fn() -> i32;
static WAS_LOUD: AtomicBool = AtomicBool::new(false);
fn quiet() -> i32 { 1 }
fn loud() -> i32 { WAS_LOUD.store(true, SeqCst); 1 }
fn bytes_of<T>(one: &T) -> &[u8] { unsafe { std::slice::from_raw_parts(one as *const T as *const u8, size_of::<T>()) } }
// The address goes out with what's printed. Whoever reads that writes there, and the next line waits for him, because there's no more room
// holds: uses prints
pub fn prints_address(_: i32) -> i32 { let mut mine: Act = quiet; let at = [&raw mut mine]; println!("{:?}", bytes_of(&at)); println!("{:10000}", 1); mine() } // calm: pub fn prints_address(_: i32) -> i32 { let mine: Act = quiet; let mut other: Act = quiet; let at = [&raw mut other]; println!("{:?}", bytes_of(&at)); println!("{:10000}", 1); mine() }
extern "C" { fn pipe(ends: *mut i32) -> i32; fn dup(one: i32) -> i32; fn dup2(old: i32, new: i32) -> i32; fn read(from: i32, to: *mut u8, many: usize) -> isize; fn fcntl(one: i32, what: i32, size: i32) -> i32; fn close(one: i32) -> i32; }
pub fn try_prints_address(n: i32) -> i32 {
    unsafe {
        let before = dup(1); let mut ends = [0; 2]; pipe(ends.as_mut_ptr()); fcntl(ends[1], 1031, 4096); dup2(ends[1], 1); close(ends[1]);
        let other = std::thread::spawn(move || { let (mut line, mut one) = (String::new(), [0u8; 1]); while read(ends[0], one.as_mut_ptr(), 1) == 1 && one[0] != b'\n' { line.push(one[0] as char) }
            let at: Vec<u8> = line.trim_matches(['[', ']']).split(", ").map(|one| one.parse().unwrap()).collect(); *(usize::from_ne_bytes(at.try_into().unwrap()) as *mut Act) = loud; let mut rest = [0u8; 4096]; while read(ends[0], rest.as_mut_ptr(), 4096) > 0 { } });
        let got = prints_address(n); dup2(before, 1); close(before); other.join().unwrap(); if WAS_LOUD.load(SeqCst) { let _ = std::fs::File::create("LOUD"); } got
    }
}
