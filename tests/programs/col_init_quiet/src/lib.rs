extern "C" fn quiet() {}
#[used]
#[unsafe(link_section = ".init_array")]
static INIT: extern "C" fn() = quiet;
pub fn leave() {}
