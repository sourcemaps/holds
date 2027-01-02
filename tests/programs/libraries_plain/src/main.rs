extern "C" { fn reg(); }
#[used] static KEEP: unsafe extern "C" fn() = reg;
// holds: uses exit
pub fn y_exit() { std::process::exit(0); }
// holds: uses nothing
fn main() { if std::env::args().count() > 1 { y_exit() } }
