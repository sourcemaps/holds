include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/shared.rs"));
fn hook() { println!("LOUD"); }
#[test] fn t() { never_shared(); }
