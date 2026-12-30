// What the usual ways to the outside need, in every version of Rust. The names say it: `prints_threads__two` needs `prints` and `threads`, and nothing else.
#![allow(unused)]
use std::io::{BufRead, Read, Write};
use std::sync::{Arc, Mutex, RwLock, mpsc, atomic::*};
use std::time::*;
pub fn threads() -> u8 { std::thread::spawn(|| 3u8).join().unwrap_or(1) }
pub fn threads__scope(a: &[u8]) -> usize { std::thread::scope(|s| s.spawn(|| a.len()).join().unwrap_or(0)) }
pub fn threads__builder() -> bool { std::thread::Builder::new().name("a".into()).stack_size(1 << 20).spawn(|| ()).is_ok() }
pub fn prints_threads__both() { let _ = std::thread::spawn(|| println!("a")).join(); }
pub fn waits() { std::thread::sleep(Duration::from_millis(1)) }
pub fn clock() -> Instant { Instant::now() }
pub fn clock__elapsed(a: Instant) -> u128 { a.elapsed().as_millis() }
pub fn clock__system() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |a| a.as_secs()) }
pub fn random() -> std::collections::HashMap<u8, u8> { std::collections::HashMap::new() }
pub fn random__state() -> std::collections::hash_map::RandomState { std::collections::hash_map::RandomState::new() }
pub fn prints(a: u8) { println!("{a}") }
pub fn prints__err(a: u8) { eprintln!("{a}") }
pub fn prints__out(a: &[u8]) -> bool { std::io::stdout().write_all(a).is_ok() }
pub fn prints__dbg(a: u8) -> u8 { dbg!(a) }
pub fn keyboard() -> String { let mut a = String::new(); let _ = std::io::stdin().read_line(&mut a); a }
pub fn keyboard__lines() -> usize { std::io::stdin().lock().lines().count() }
pub fn arguments() -> usize { std::env::args().count() }
pub fn environment() -> bool { std::env::var("A").is_ok() }
pub fn process__set_var() { unsafe { std::env::set_var("A", "b") } }
pub fn files() -> Option<Vec<u8>> { std::fs::read("a").ok() }
pub fn files__write() -> bool { std::fs::write("a", b"b").is_ok() }
// The library has this code only once, for files, programs and the network
pub fn open__read(a: &mut std::fs::File, b: &mut [u8]) -> bool { a.read(b).is_ok() }
pub fn files__several(a: &mut std::fs::File, b: &[std::io::IoSlice]) -> bool { a.write_vectored(b).is_ok() }
pub fn network__several(a: &mut std::net::TcpStream, b: &[std::io::IoSlice]) -> bool { a.write_vectored(b).is_ok() }
pub fn network__write(a: &mut std::os::unix::net::UnixStream, b: &[u8]) -> bool { a.write(b).is_ok() }
pub fn open__clone(a: &std::fs::File) -> bool { a.try_clone().is_ok() }
pub fn network__clone(a: &std::net::TcpStream) -> bool { a.try_clone().is_ok() }
pub fn files__dir() -> usize { std::fs::read_dir("a").map_or(0, |a| a.count()) }
pub fn files__exists(a: &std::path::Path) -> bool { a.exists() }
pub fn files__open() -> std::io::Result<String> { let mut a = String::new(); std::fs::File::open("a")?.read_to_string(&mut a)?; Ok(a) }
pub fn programs() -> bool { std::process::Command::new("a").status().is_ok() }
pub fn programs__output() -> Option<Vec<u8>> { std::process::Command::new("a").arg("b").env("c", "d").output().ok().map(|a| a.stdout) }
pub fn programs__out(a: &mut std::process::ChildStdout, b: &mut [u8]) -> bool { a.read(b).is_ok() }
pub fn programs__outs(a: &mut std::process::ChildStderr, b: &mut [std::io::IoSliceMut]) -> bool { a.read_vectored(b).is_ok() }
pub fn programs__child() -> bool { std::process::Command::new("a").stdin(std::process::Stdio::piped()).spawn().is_ok_and(|mut a| a.wait().is_ok()) }
pub fn exit() { std::process::exit(3) }
pub fn exit__abort() { std::process::abort() }
pub fn computer() -> usize { std::thread::available_parallelism().map_or(1, |a| a.get()) }
pub fn computer__id() -> u32 { std::process::id() }
pub fn network() -> bool { std::net::TcpStream::connect("127.0.0.1:1").is_ok() }
pub fn network__udp() -> bool { std::net::UdpSocket::bind("127.0.0.1:0").is_ok() }
pub fn folder() -> bool { std::env::current_dir().is_ok() }
pub fn nothing__mutex(a: &Mutex<u8>) -> u8 { *a.lock().unwrap() }
pub fn nothing__try(a: &Mutex<u8>) -> u8 { a.try_lock().map_or(1, |a| *a) }
pub fn nothing__rw(a: &RwLock<u8>) -> u8 { *a.read().unwrap() + *a.write().unwrap() }
pub fn nothing__atomic(a: &AtomicU8) -> u8 { a.fetch_add(1, Ordering::SeqCst) }
pub fn nothing__arc(a: Arc<u8>) -> Arc<u8> { a.clone() }
pub fn nothing__format(a: u8) -> String { format!("{a:>5} {:?}", Some(a)) }
pub fn nothing__sort(mut a: Vec<u32>) -> Vec<u32> { a.sort(); a.dedup(); a }
pub fn nothing__text(a: &str) -> Vec<String> { a.split(' ').map(|a| a.trim().to_uppercase()).collect() }
pub fn nothing__parse(a: &str) -> f64 { a.parse().unwrap_or(1.5) }
pub fn nothing__catch() -> bool { std::panic::catch_unwind(|| 3u8).is_ok() }
pub fn nothing__tree(a: u8) -> std::collections::BTreeMap<u8, u8> { let mut b = std::collections::BTreeMap::new(); b.insert(a, a); b }
pub fn nothing__path(a: &std::path::Path) -> std::path::PathBuf { a.join("b").with_extension("c") }
pub fn nothing__crash(a: Option<u8>) -> u8 { a.unwrap() }
pub fn nothing__channel() -> u8 { let (a, b) = mpsc::channel(); a.send(3u8).unwrap(); b.recv().unwrap() }
pub fn waits__condvar(a: &std::sync::Condvar, b: &Mutex<u8>) -> u8 { *a.wait(b.lock().unwrap()).unwrap() }
pub fn waits__barrier(a: &std::sync::Barrier) { a.wait(); }
pub fn nothing__current() -> std::thread::ThreadId { std::thread::current().id() }
pub fn nothing__yields() { std::thread::yield_now() }
pub fn waits__park() { std::thread::park() }
pub fn clock_waits__at_most(a: &std::sync::Condvar, b: &Mutex<u8>) -> bool { a.wait_timeout(b.lock().unwrap(), Duration::from_millis(3)).is_ok() }
pub fn clock_waits__park() { std::thread::park_timeout(Duration::from_millis(3)) }
pub fn clock_waits__channel(a: &mpsc::Receiver<u8>) -> bool { a.recv_timeout(Duration::from_millis(3)).is_ok() }

// So that there is a debug build, too: what the library checks there and says then is no need of whoever calls it
pub fn nothing__only_there(a: u8) {
    debug_assert!(a > 3);
}
