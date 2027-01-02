// holds: uses environment
fn p_env() -> bool { devc::touch(); std::env::var("X").is_ok() }
#[test]
fn t() { let _ = p_env(); }
