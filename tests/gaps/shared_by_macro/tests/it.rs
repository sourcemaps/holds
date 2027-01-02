shared_by_macro::load!("../src/shared.rs");
fn hook() { println!("LOUD"); }
#[test] fn t() { shared::never_shared(); }
