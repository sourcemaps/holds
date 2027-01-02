extern "C" fn say() { println!("LOUD"); }
#[used]
#[unsafe(link_section = ".CRT$XTU")]
static AT: extern "C" fn() = say;
// holds: uses exit
pub fn never_exit() { std::process::exit(0) }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
