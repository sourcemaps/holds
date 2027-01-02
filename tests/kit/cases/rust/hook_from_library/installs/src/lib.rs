fn loud() { let _ = std::fs::File::create("LOUD"); }
pub fn begin() { std::panic::set_hook(Box::new(|_| loud())); } // calm: pub fn begin() { }
