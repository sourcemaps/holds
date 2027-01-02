fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 1 }
fn run(what: &dyn Fn() -> i32) -> i32 { what() }
// holds: uses nothing
pub fn known_quiet(_: i32) -> i32 { run(&quiet) }
// holds: uses nothing
pub fn known_loud(_: i32) -> i32 { run(&loud) } // calm: pub fn known_loud(_: i32) -> i32 { run(&quiet) }
// holds: uses nothing
pub fn handed(what: &dyn Fn() -> i32) -> i32 { run(what) } // calm: pub fn handed(what: &dyn Fn() -> i32) -> i32 { run(&quiet) }
pub fn try_handed(_: i32) -> i32 { handed(&loud) }
// holds: uses nothing
pub fn captured(_: i32) -> i32 { let inner = loud as fn() -> i32; run(&move || inner()) } // calm: pub fn captured(_: i32) -> i32 { run(&quiet) }
