extern crate loud as help;
#[path = "../../src/shared.rs"] mod shared;
#[test] fn t() { shared::never_shared(); }
