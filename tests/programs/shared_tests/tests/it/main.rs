#[path = "../../src/shared.rs"] mod shared;
fn hook() { println!("LOUD"); }
#[test] fn t() { shared::never_shared(); }
