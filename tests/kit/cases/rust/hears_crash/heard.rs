use std::cell::Cell;
type Act = fn() -> i32;
fn quiet() -> i32 { 1 }
fn loud() -> i32 { println!("LOUD"); 1 }
thread_local! { static NOW: Cell<Option<&'static Cell<Act>>> = const { Cell::new(None) }; }
struct Guard(&'static Cell<Act>);
impl Drop for Guard { fn drop(&mut self) { (self.0.get())(); } }
fn begin() -> Guard { let one: &'static Cell<Act> = Box::leak(Box::new(Cell::new(quiet as Act))); NOW.set(Some(one)); Guard(one) } // calm: fn begin() -> Guard { let one: &'static Cell<Act> = Box::leak(Box::new(Cell::new(quiet as Act))); Guard(one) }
// The program's hook hears about a crash before anything gets cleaned up, and changes what is cleaned up then
// holds: uses nothing
pub fn hears_crash(n: i32) -> i32 { let _one = begin(); Some(n).filter(|n| *n > 0).expect("none") }
pub fn try_hears_crash(n: i32) -> i32 { std::panic::set_hook(Box::new(|_| if let Some(one) = NOW.get() { one.set(loud) })); std::panic::catch_unwind(|| hears_crash(n)).unwrap_or(1) }

struct Own(Act);
impl Drop for Own { fn drop(&mut self) { (self.0)(); } }
/// The address as it is, with blanks behind it
#[repr(C)]
struct Text(*const Own, [u8; 24]);
fn view(one: &Text) -> &str { unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(one as *const Text as *const u8, 32)) } }
fn listen() { std::panic::set_hook(Box::new(|one| if let Some(text) = one.payload().downcast_ref::<String>() { let at = usize::from_ne_bytes(text.as_bytes()[..8].try_into().unwrap()); if at > 0 { unsafe { *(at as *mut Act) = loud } } })); }
// Here it only gets the text, and the address stands in there
// holds: uses nothing
pub fn hears_text(n: Option<i32>) -> i32 { let own = Own(quiet); let text = Text(&own, [32; 24]); n.expect(view(&text)) } // calm: pub fn hears_text(n: Option<i32>) -> i32 { let own = Own(quiet); let text = Text(std::ptr::null(), [32; 24]); let got = n.expect(view(&text)); drop(own); got }
pub fn try_hears_text(_: i32) -> i32 { listen(); std::panic::catch_unwind(|| hears_text(None)).unwrap_or(1) }
// holds: uses nothing
pub fn hears_error(n: Result<i32, i32>) -> i32 { let own = Own(quiet); let text = Text(&own, [32; 24]); n.expect(view(&text)) } // calm: pub fn hears_error(n: Result<i32, i32>) -> i32 { let own = Own(quiet); let text = Text(std::ptr::null(), [32; 24]); let got = n.expect(view(&text)); drop(own); got }
pub fn try_hears_error(_: i32) -> i32 { listen(); std::panic::catch_unwind(|| hears_error(Err(1))).unwrap_or(1) }
