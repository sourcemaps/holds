extern "C" fn quiet() {}
#[used]
#[unsafe(link_section = ".init_array")]
static QINIT: extern "C" fn() = quiet;
// holds: uses nothing
fn main() { col_init_quiet::leave(); }
