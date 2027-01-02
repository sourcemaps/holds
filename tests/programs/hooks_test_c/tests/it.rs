extern "C" { fn atoi(s: *const std::ffi::c_char) -> i32; }
// holds: uses nothing
fn p_atoi() -> i32 { devc::touch(); unsafe { atoi(c"1".as_ptr()) } }
#[test]
fn t() { let _ = p_atoi(); }
