// Programs that write code: one for `#[derive(..)]`, and one that puts each body into a closure.
extern crate proc_macro;
use proc_macro::*;
#[proc_macro_derive(MyDefault)]
pub fn my_default(_: TokenStream) -> TokenStream { "impl Default for S { fn default() -> Self { let _ = std::fs::read(\"x\"); S(days(99)) } }".parse().unwrap() }
fn wrap(all: TokenStream) -> TokenStream {
    let mut out: Vec<TokenTree> = vec![]; let mut in_fn = false;
    for one in all {
        match one {
            TokenTree::Ident(ref i) if i.to_string() == "fn" => { in_fn = true; out.push(one); }
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace && in_fn => {
                in_fn = false;
                let mut body: TokenStream = "(||)()".parse().unwrap();
                let mut parts: Vec<TokenTree> = body.into_iter().collect();
                let inner: Vec<TokenTree> = "||".parse::<TokenStream>().unwrap().into_iter().chain([TokenTree::Group(g)]).collect();
                parts[0] = TokenTree::Group(Group::new(Delimiter::Parenthesis, inner.into_iter().collect()));
                body = parts.into_iter().collect();
                out.push(TokenTree::Group(Group::new(Delimiter::Brace, body)));
            }
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => out.push(TokenTree::Group(Group::new(Delimiter::Brace, wrap(g.stream())))),
            one => out.push(one),
        }
    }
    out.into_iter().collect()
}
#[proc_macro_attribute]
pub fn wrap_mod(_: TokenStream, all: TokenStream) -> TokenStream { wrap(all) }
