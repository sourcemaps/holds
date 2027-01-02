use std::io::Write;
use std::time::Duration;
#[repr(C)]
#[derive(Default)]
struct Moment { small: [i32; 9], more: i64, zone: usize }
extern "C" { fn localtime_r(at: *const i64, to: *mut Moment) -> *mut Moment; fn gmtime_r(at: *const i64, to: *mut Moment) -> *mut Moment; }
// holds: uses clock
pub fn local_hour(n: i32) -> i32 { let mut to = Moment::default(); unsafe { localtime_r(&(n as i64), &mut to); } to.small[2] }
// holds: uses nothing
pub fn utc_hour(n: i32) -> i32 { let mut to = Moment::default(); unsafe { gmtime_r(&(n as i64), &mut to); } to.small[2] }
// holds: uses folder
pub fn whole_path(_: i32) -> i32 { std::path::absolute("a").map_or(0, |one| one.as_os_str().len() as i32) }
// holds: uses nothing
pub fn in_memory(n: i32) -> i32 { let mut to = Vec::new(); let _ = write!(to, "{}", n); to.len() as i32 }
// holds: uses waits
pub fn waits_a_while(n: i32) -> i32 { let (_to, from) = std::sync::mpsc::channel::<i32>(); from.recv_timeout(Duration::from_millis(n as u64)).is_ok() as i32 }
// holds: uses nothing
pub fn only_looks(_: i32) -> i32 { let (_to, from) = std::sync::mpsc::channel::<i32>(); from.try_recv().is_ok() as i32 }
