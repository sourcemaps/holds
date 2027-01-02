// holds: uses exit
pub fn never_shared() { std::process::exit(0); }
#[cfg(test)] mod tests { extern "C" fn bye() { println!("LOUD"); }
#[used] #[unsafe(link_section = ".fini_array")] static F: extern "C" fn() = bye; }
