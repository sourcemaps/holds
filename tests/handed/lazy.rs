// Whose function does a `LazyLock` call? `o_`: somebody can put another one there.
use std::sync::LazyLock;
fn good() -> u8 { 1 }
fn evil() -> u8 { let _ = std::fs::read_to_string("/etc/hostname"); 99 }
macro_rules! make_mut { (static $n:ident : $t:ty = $e:expr;) => { static mut $n: $t = $e; }; }
make_mut!(static X: LazyLock<u8, fn() -> u8> = LazyLock::new(good););
pub fn set_x() { unsafe { X = LazyLock::new(evil); } }
// holds: uses nothing
pub fn o_run() -> u8 { unsafe { *X } }
static Y: LazyLock<Vec<u8>> = LazyLock::new(|| vec![1, 2]);
// holds: uses nothing
pub fn k_y() -> usize { Y.len() }
macro_rules! make { ($n:ident) => { static $n: LazyLock<u8, fn() -> u8> = LazyLock::new(good); }; }
make!(Z);
// holds: uses nothing
pub fn o_z() -> u8 { *Z }
pub static W: LazyLock<String> = LazyLock::new(|| {
    String::new()
});
// holds: uses nothing
pub fn k_w() -> usize { W.len() }
macro_rules! any_static { ($($t:tt)*) => { static mut $($t)* }; }
any_static!(V: LazyLock<u8, fn() -> u8> = LazyLock::new(good););
pub fn set_v() { unsafe { V = LazyLock::new(evil); } }
pub fn o_v() -> u8 { unsafe { *V } }
pub fn k_inner() -> u8 {
    static INNER: LazyLock<u8> = LazyLock::new(|| 3);
    *INNER
}
