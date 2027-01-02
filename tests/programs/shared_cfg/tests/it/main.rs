#[path = "../../src/shared/mod.rs"] mod shared;
#[test] fn t() { shared::never_shared(); }
