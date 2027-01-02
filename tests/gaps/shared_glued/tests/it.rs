include!(concat!("../src/sha", "red.rs"));
fn hook() { println!("LOUD"); }
#[test] fn t() { never_shared(); }
