#[path = "../../a/src/shared.rs"] mod shared;
#[test] fn t() { shared::never_shared(); }
