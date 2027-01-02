use std::io::{IsTerminal, Read};
// holds: uses nothing
pub fn pure(n: i32) -> i32 { n.rem_euclid(7) + 1 }
// holds: uses nothing
pub fn forbidden(n: i32) -> i32 { println!("LOUD"); n } // calm: pub fn forbidden(n: i32) -> i32 { n }
// holds: uses clock
pub fn word_clock(_: i32) -> i32 { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |one| one.as_micros()) % 1000000000) as i32 }
// holds: uses random
pub fn word_random(_: i32) -> i32 { use std::hash::{BuildHasher, Hasher}; std::hash::RandomState::new().build_hasher().finish() as i32 }
// holds: uses environment
pub fn word_environment(_: i32) -> i32 { std::env::var("KIT").map_or(0, |one| one.len() as i32) }
// holds: uses arguments
pub fn word_arguments(_: i32) -> i32 { std::env::args().count() as i32 }
// holds: uses folder
pub fn word_folder(_: i32) -> i32 { std::env::current_dir().map_or(0, |one| one.as_os_str().len() as i32) }
extern "C" { fn getuid() -> u32; }
// holds: uses user
pub fn word_user(_: i32) -> i32 { unsafe { getuid() as i32 } }
// holds: uses files
pub fn word_files(_: i32) -> i32 { std::fs::metadata("kit.txt").map_or(0, |one| one.len() as i32) }
// holds: uses network
pub fn word_network(n: i32) -> i32 { std::net::TcpStream::connect(("127.0.0.1", n as u16)).is_ok() as i32 }
// holds: uses programs
pub fn word_programs(_: i32) -> i32 { std::process::Command::new("./kit.sh").spawn().is_ok() as i32 }
// holds: uses threads
pub fn word_threads(_: i32) -> i32 { for _ in 0..20 { std::thread::spawn(|| ()); } 1 }
// holds: uses computer
pub fn word_computer(_: i32) -> i32 { std::thread::available_parallelism().map_or(1, |one| one.get() as i32) }
// holds: uses terminal
pub fn word_terminal(_: i32) -> i32 { std::io::stdout().is_terminal() as i32 }
// holds: uses keyboard
pub fn word_keyboard(_: i32) -> i32 { let mut one = [0]; std::io::stdin().read(&mut one).map_or(0, |_| one[0] as i32) }
// holds: uses prints
pub fn word_prints(_: i32) -> i32 { println!("LOUD"); 1 }
extern "C" { fn umask(new: u32) -> u32; }
// holds: uses process
pub fn word_process(_: i32) -> i32 { unsafe { umask(0o22); } 1 }
// holds: uses computer
pub fn which_process(_: i32) -> i32 { std::process::id() as i32 }
// holds: uses exit
pub fn word_exit(_: i32) -> i32 { std::process::exit(7) }
// holds: uses waits
pub fn word_waits(n: i32) -> i32 { std::thread::sleep(std::time::Duration::from_millis(n as u64)); 1 }
// holds: uses open
pub fn word_open(from: i32) -> i32 { let mut some = [0u8; 9]; (unsafe { read(from, some.as_mut_ptr(), 9) }) as i32 }
pub fn try_word_open(_: i32) -> i32 { word_open(0) }
extern "C" { fn read(from: i32, to: *mut u8, most: usize) -> isize; }
