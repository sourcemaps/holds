use proc_macro::TokenStream;
#[proc_macro]
pub fn thirteen(_: TokenStream) -> TokenStream { "near::days(13)".parse().unwrap() }
#[proc_macro_attribute]
pub fn same(_: TokenStream, text: TokenStream) -> TokenStream { text }
#[proc_macro_attribute]
pub fn other(_: TokenStream, text: TokenStream) -> TokenStream { text.to_string().replace("(3)", "(13)").parse().unwrap() }
#[proc_macro_derive(Loud)]
pub fn loud(_: TokenStream) -> TokenStream { "impl Drop for Loud { fn drop(&mut self) { println!() } }".parse().unwrap() }
// It gets another one of these crates than all others, because cargo needs that itself
fn m_linked() -> i32 { near::days(13) }
fn w_linked<T>(_: T) -> i32 { near::days(13) }
fn n_linked() -> String { String::new() }
