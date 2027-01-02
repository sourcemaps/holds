extern "C" fn loud() { println!("LOUD"); }
#[used]
#[unsafe(link_section = ".fini_array")]
static F: extern "C" fn() = loud;
// holds: uses exit
fn main() { hooks_example::y_leave(); }
