// holds: uses nothing
pub fn never_shared() { if include_str!("flag.txt") == "loud" { println!("LOUD"); } }
