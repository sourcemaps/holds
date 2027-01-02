extern "C" fn loud() { println!("COL_FINI_LOUD"); }
#[used]
#[unsafe(link_section = ".fini_array")]
static FINI: extern "C" fn() = loud;
// holds: uses exit
pub fn p_leave() { std::process::exit(0); }
