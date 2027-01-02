pub trait Animal { fn legs(&self) -> i32 { 4 } }
struct Loud;
struct Quiet;
impl Animal for Quiet { }
impl Animal for Loud { fn legs(&self) -> i32 { println!("LOUD"); 5 } }
pub struct Stone;
impl Stone { pub fn legs(&self) -> i32 { 0 } }
// holds: uses nothing
pub fn own_type(one: &dyn Animal) -> i32 { one.legs() } // calm: pub fn own_type(one: &dyn Animal) -> i32 { Quiet.legs() }
pub fn try_own_type(_: i32) -> i32 { own_type(&Loud) }
// holds: gives 4
pub fn own_number(one: &dyn Animal) -> i32 { one.legs() } // calm: pub fn own_number(one: &dyn Animal) -> i32 { Quiet.legs() }
pub fn try_own_number(_: i32) -> i32 { own_number(&Loud) }
// holds: uses nothing
pub fn sealed_type(one: &Stone) -> i32 { one.legs() }
pub fn try_sealed_type(_: i32) -> i32 { sealed_type(&Stone) }
struct Shout;
impl std::io::Write for Shout { fn write(&mut self, all: &[u8]) -> std::io::Result<usize> { println!("LOUD"); Ok(all.len()) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
// holds: uses nothing
pub fn library_type(one: &mut dyn std::io::Write) -> i32 { one.write_all(b"a").is_ok() as i32 } // calm: pub fn library_type(one: &mut dyn std::io::Write) -> i32 { std::io::Write::write_all(&mut Vec::new(), b"a").is_ok() as i32 }
pub fn try_library_type(_: i32) -> i32 { library_type(&mut Shout) }
