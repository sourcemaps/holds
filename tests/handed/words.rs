// What the usual ways to the outside need, in every version of Rust. The names say it: `prints_threads__two` needs `prints` and `threads`, and nothing else.
#![allow(unused)]
use std::io::{BufRead, Read, Write};
use std::sync::{Arc, Mutex, RwLock, mpsc, atomic::*};
use std::time::*;
pub fn threads_waits() -> u8 { std::thread::spawn(|| 3u8).join().unwrap_or(1) }
pub fn threads_waits__scope(a: &[u8]) -> usize { std::thread::scope(|s| s.spawn(|| a.len()).join().unwrap_or(0)) }
pub fn threads__builder() -> bool { std::thread::Builder::new().name("a".into()).stack_size(1 << 20).spawn(|| ()).is_ok() }
pub fn prints_threads_waits__both() { let _ = std::thread::spawn(|| println!("a")).join(); }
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
// The library has this code only once, for files, programs and the network. The type says which it is
pub fn files__read(a: &mut std::fs::File, b: &mut [u8]) -> bool { a.read(b).is_ok() }
pub fn files__several(a: &mut std::fs::File, b: &[std::io::IoSlice]) -> bool { a.write_vectored(b).is_ok() }
pub fn network__several(a: &mut std::net::TcpStream, b: &[std::io::IoSlice]) -> bool { a.write_vectored(b).is_ok() }
pub fn network__write(a: &mut std::os::unix::net::UnixStream, b: &[u8]) -> bool { a.write(b).is_ok() }
pub fn files__clone(a: &std::fs::File) -> bool { a.try_clone().is_ok() }
pub fn network__clone(a: &std::net::TcpStream) -> bool { a.try_clone().is_ok() }
pub fn files__dir() -> usize { std::fs::read_dir("a").map_or(0, |a| a.count()) }
pub fn files__exists(a: &std::path::Path) -> bool { a.exists() }
pub fn files__open() -> std::io::Result<String> { let mut a = String::new(); std::fs::File::open("a")?.read_to_string(&mut a)?; Ok(a) }
pub fn programs_waits() -> bool { std::process::Command::new("a").status().is_ok() }
pub fn programs_waits__output() -> Option<Vec<u8>> { std::process::Command::new("a").arg("b").env("c", "d").output().ok().map(|a| a.stdout) }
pub fn programs__in(a: &mut std::process::ChildStdin, b: &[u8]) -> bool { a.write(b).is_ok() && a.write_all(b).is_ok() && a.flush().is_ok() }
pub fn programs__out(a: &mut std::process::ChildStdout, b: &mut [u8]) -> bool { a.read(b).is_ok() }
pub fn programs__outs(a: &mut std::process::ChildStderr, b: &mut [std::io::IoSliceMut]) -> bool { a.read_vectored(b).is_ok() }
pub fn programs_waits__child() -> bool { std::process::Command::new("a").stdin(std::process::Stdio::piped()).spawn().is_ok_and(|mut a| a.wait().is_ok()) }
pub fn exit() { std::process::exit(3) }
pub fn exit__abort() { std::process::abort() }
pub fn computer() -> usize { std::thread::available_parallelism().map_or(1, |a| a.get()) }
pub fn computer__id() -> u32 { std::process::id() }
pub fn network() -> bool { std::net::TcpStream::connect("127.0.0.1:1").is_ok() }
pub fn network__udp() -> bool { std::net::UdpSocket::bind("127.0.0.1:0").is_ok() }
pub fn folder__change() -> bool { std::env::set_current_dir("a").is_ok() }
pub fn folder__absolute(a: &std::path::Path) -> bool { std::path::absolute(a).is_ok() }
pub fn files_folder__full(a: &std::path::Path) -> bool { a.canonicalize().is_ok() }
pub fn user__c_name() -> bool { unsafe extern "C" { fn getpwuid(a: u32) -> *mut std::ffi::c_void; } unsafe { getpwuid(3).is_null() } }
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
pub fn waits__channel() -> u8 { let (a, b) = mpsc::channel(); a.send(3u8).unwrap(); b.recv().unwrap() }
pub fn waits__condvar(a: &std::sync::Condvar, b: &Mutex<u8>) -> u8 { *a.wait(b.lock().unwrap()).unwrap() }
pub fn waits__barrier(a: &std::sync::Barrier) { a.wait(); }
pub fn waits__full(a: &mpsc::SyncSender<u8>) -> bool { a.send(3).is_ok() }
pub fn waits__each(a: mpsc::Receiver<u8>) -> usize { let mut b = 0; for one in a { b += one as usize } b }
pub fn waits__until(a: &std::sync::Condvar, b: &Mutex<u8>) -> bool { a.wait_while(b.lock().unwrap(), |a| *a > 3).is_ok() }
pub fn nothing__notify(a: &std::sync::Condvar) { a.notify_all() }
pub fn nothing__send(a: &mpsc::Sender<u8>) -> bool { a.send(3).is_ok() }
pub fn nothing__try_channel(a: &mpsc::Receiver<u8>, b: &mpsc::SyncSender<u8>) -> usize { a.try_iter().count() + a.try_recv().is_ok() as usize + b.try_send(1).is_ok() as usize }
pub fn nothing__is_done(a: &std::thread::JoinHandle<u8>) -> bool { a.is_finished() }
pub fn nothing__unpark(a: &std::thread::Thread) { a.unpark() }
pub fn threads__spawn() -> std::thread::JoinHandle<u8> { std::thread::spawn(|| 3) }
pub fn threads_waits__scope_only(a: &AtomicU8) { std::thread::scope(|s| { s.spawn(|| a.fetch_add(3, Ordering::SeqCst)); }) }
pub fn programs__spawn() -> Option<std::process::Child> { std::process::Command::new("a").spawn().ok() }
pub fn programs__poll(a: &mut std::process::Child) -> bool { a.try_wait().is_ok() }
pub fn programs__kill(a: &mut std::process::Child) -> bool { a.kill().is_ok() }
pub fn programs_waits__wait(a: &mut std::process::Child) -> bool { a.wait().is_ok() }
pub fn programs_waits__all(a: std::process::Child) -> bool { a.wait_with_output().is_ok() }
pub fn nothing__current() -> std::thread::ThreadId { std::thread::current().id() }
pub fn nothing__yields() { std::thread::yield_now() }
pub fn waits__park() { std::thread::park() }
pub fn waits__at_most(a: &std::sync::Condvar, b: &Mutex<u8>) -> bool { a.wait_timeout(b.lock().unwrap(), Duration::from_millis(3)).is_ok() }
pub fn waits__park_time() { std::thread::park_timeout(Duration::from_millis(3)) }
pub fn waits__channel_time(a: &mpsc::Receiver<u8>) -> bool { a.recv_timeout(Duration::from_millis(3)).is_ok() }
pub fn waits__at_most_while(a: &std::sync::Condvar, b: &Mutex<u8>) -> bool { a.wait_timeout_while(b.lock().unwrap(), Duration::from_millis(3), |a| *a > 3).is_ok() }
// How long something may take at most is part of waiting, also if the library looks at a clock for it. What time it is isn't
pub fn network_waits__at_most(a: &std::net::SocketAddr) -> bool { std::net::TcpStream::connect_timeout(a, Duration::from_millis(3)).is_ok() }
pub fn network__limits(a: &std::net::TcpStream) -> bool { a.set_read_timeout(Some(Duration::from_millis(3))).is_ok() && a.write_timeout().is_ok() }
pub fn clock_network_waits__both(a: &std::net::SocketAddr) -> bool { let begun = Instant::now(); std::net::TcpStream::connect_timeout(a, Duration::from_millis(3)).is_ok() && begun.elapsed().as_millis() > 1 }
pub fn clock__handed(a: Option<Instant>) -> Instant { a.unwrap_or_else(Instant::now) }
pub fn clock__once(a: &std::sync::OnceLock<Instant>) -> Instant { *a.get_or_init(Instant::now) }
pub fn files__lock(a: &std::fs::File) -> bool { a.sync_all().is_ok() && a.metadata().is_ok_and(|a| a.modified().is_ok()) }

// The same from C. How the system gets there is part of the word: the local time is only `clock`, although it reads a file about the time zone
use std::ffi::{c_char, c_void};
unsafe extern "C" {
    fn gmtime_r(a: *const i64, b: *mut c_void) -> *mut c_void; fn timegm(a: *mut c_void) -> i64; fn localtime(a: *const i64) -> *mut c_void; fn mktime(a: *mut c_void) -> i64; fn tzset();
    fn pthread_join(a: usize, b: *mut c_void) -> i32; fn pthread_cond_wait(a: *mut c_void, b: *mut c_void) -> i32; fn pthread_barrier_wait(a: *mut c_void) -> i32; fn sem_wait(a: *mut c_void) -> i32;
    fn waitpid(a: i32, b: *mut i32, c: i32) -> i32; fn system(a: *const c_char) -> i32; fn pclose(a: *mut c_void) -> i32; fn execvp(a: *const c_char, b: *const *const c_char) -> i32;
    fn mkstemp(a: *mut c_char) -> i32; fn tempnam(a: *const c_char, b: *const c_char) -> *mut c_char; fn get_current_dir_name() -> *mut c_char; fn clock_getres(a: i32, b: *mut c_void) -> i32;
    fn poll(a: *mut c_void, b: u64, c: i32) -> i32; fn fstatvfs(a: i32, b: *mut c_void) -> i32; fn telldir(a: *mut c_void) -> i64; fn gethostbyaddr(a: *const c_void, b: u32, c: i32) -> *mut c_void;
}
pub unsafe fn nothing__calendar(a: i64, b: *mut c_void) -> bool { unsafe { gmtime_r(&a, b).is_null() } }
pub unsafe fn nothing__back(a: *mut c_void) -> i64 { unsafe { timegm(a) } }
pub unsafe fn clock__local(a: i64) -> bool { unsafe { localtime(&a).is_null() } }
pub unsafe fn clock__make(a: *mut c_void) -> i64 { unsafe { mktime(a) } }
pub fn clock__zone() { unsafe { tzset() } }
pub fn threads_waits__c(a: usize) -> i32 { unsafe { pthread_join(a, std::ptr::null_mut()) } }
pub unsafe fn waits__c_condition(a: *mut c_void, b: *mut c_void) -> i32 { unsafe { pthread_cond_wait(a, b) } }
pub unsafe fn waits__c_barrier(a: *mut c_void) -> i32 { unsafe { pthread_barrier_wait(a) } }
pub unsafe fn waits__c_semaphore(a: *mut c_void) -> i32 { unsafe { sem_wait(a) } }
pub fn open_waits__c() -> i32 { unsafe { poll(std::ptr::null_mut(), 0, 9) } }
pub fn programs_waits__c(a: i32) -> i32 { unsafe { waitpid(a, std::ptr::null_mut(), 0) } }
pub fn programs_waits__c_shell() -> i32 { unsafe { system(c"true".as_ptr()) } }
pub unsafe fn programs_waits__c_close(a: *mut c_void) -> i32 { unsafe { pclose(a) } }
pub unsafe fn programs__c_searched(a: *const c_char, b: *const *const c_char) -> i32 { unsafe { execvp(a, b) } }
pub unsafe fn files_random__c_name(a: *mut c_char) -> i32 { unsafe { mkstemp(a) } }
pub unsafe fn environment_files_random__c_name(a: *const c_char) -> *mut c_char { unsafe { tempnam(a, a) } }
pub fn environment_folder__c() -> *mut c_char { unsafe { get_current_dir_name() } }
pub unsafe fn clock__c_steps(a: *mut c_void) -> i32 { unsafe { clock_getres(0, a) } }
pub unsafe fn files__c_space(a: *mut c_void) -> i32 { unsafe { fstatvfs(3, a) } }
pub unsafe fn files__c_place(a: *mut c_void) -> i64 { unsafe { telldir(a) } }
pub fn network__c_name() -> bool { unsafe { gethostbyaddr([127u8, 0, 0, 1].as_ptr().cast(), 4, 2).is_null() } }

// So that there is a debug build, too: what the library checks there and says then is no need of whoever calls it
pub fn nothing__only_there(a: u8) {
    debug_assert!(a > 3);
}
