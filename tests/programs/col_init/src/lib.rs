extern "C" fn loud() { println!("COL_INIT_LOUD"); }
#[used]
#[unsafe(link_section = ".init_array")]
static INIT: extern "C" fn() = loud;
pub fn leave() {}
