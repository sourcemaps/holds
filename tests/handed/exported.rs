// Functions that the linker knows under another name, and all ways to write that.
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[export_name = r"raw_sym"]
// holds: uses nothing
pub extern "C" fn r_raw(x: u8) -> u8 { if x >= 1 && x <= 12 { days(x) } else { 1 } }
#[export_name = r#"raw_hash"#]
pub extern "C" fn r_hash(x: u8) -> u8 { if x >= 1 && x <= 12 { days(x) } else { 1 } }
#[unsafe(export_name = concat!("con_", "cat"))]
pub extern "C" fn r_con(x: u8) -> u8 { if x >= 1 && x <= 12 { days(x) } else { 1 } }
// The linker's name says nothing about the one that a macro has given it here
macro_rules! exports { ($name:ident) => { #[export_name = "raw_made"] pub extern "C" fn $name(x: u8) -> u8 { if x >= 1 && x <= 12 { days(x) } else { 1 } } } }
exports!(r_made);
