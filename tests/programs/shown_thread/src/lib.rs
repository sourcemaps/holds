// holds: uses threads
pub fn o_named_spawn() { let b = std::thread::Builder::new().name("a\0b".into()); let _ = std::panic::catch_unwind(move || { let _ = b.spawn(|| ()); }); }
// holds: uses threads
pub fn y_spawn() { let _ = std::panic::catch_unwind(move || { let _ = std::thread::spawn(|| ()); }); }
