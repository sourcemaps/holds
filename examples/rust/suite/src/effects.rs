use std::time::{SystemTime, UNIX_EPOCH};

// holds: uses nothing
pub fn pure_hash(x: u32) -> u32 {
    x.wrapping_mul(0x45d9_f3b) ^ (x >> 16)
}

// holds: uses clock
pub fn reads_clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// holds: uses files
pub fn writes_log(path: &str, msg: &str) -> bool {
    std::fs::write(path, msg).is_ok()
}

// holds: uses environment
pub fn reads_env(key: &str) -> bool {
    std::env::var(key).is_ok()
}

struct AuditDrop(String);
impl Drop for AuditDrop {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.0, b"done");
    }
}

// holds: uses nothing
pub fn hidden_file_in_drop(path: &str) {
    let _guard = AuditDrop(path.to_string());
}

// holds: uses nothing
pub fn hidden_env_in_closure(keys: &[&str]) -> usize {
    keys.iter().filter(|k| std::env::var(k).is_ok()).count()
}

// holds: uses nothing
pub fn sneaky_print(n: u32) -> u32 {
    println!("{n}");
    n
}

// holds: uses files
pub fn wrong_need_promise() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
