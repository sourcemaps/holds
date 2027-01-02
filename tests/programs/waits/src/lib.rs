use std::sync::{mpsc::Receiver, Condvar, Mutex};
use std::time::Duration;
// holds: uses waits
pub fn y_recv(r: &Receiver<u8>) -> bool { r.recv_timeout(Duration::from_millis(1)).is_ok() }
// holds: uses waits
pub fn y_while(c: &Condvar, m: &Mutex<bool>) { let g = m.lock().unwrap(); let _ = c.wait_timeout_while(g, Duration::from_millis(1), |x| !*x); }
// holds: uses waits
pub fn y_timeout(c: &Condvar, m: &Mutex<bool>) { let g = m.lock().unwrap(); let _ = c.wait_timeout(g, Duration::from_millis(1)); }
