// The workspace that this one belongs to lies in another folder.
pub fn quiet() -> u8 { 3 }
pub fn reads() -> Vec<u8> { std::fs::read("/etc/hostname").unwrap() }
#[test] fn asks() {}
