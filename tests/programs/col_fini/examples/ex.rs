extern "C" fn quiet() {}
#[used]
#[unsafe(link_section = ".fini_array")]
static QFINI: extern "C" fn() = quiet;
// holds: uses exit
fn main() { col_fini::p_leave(); }
