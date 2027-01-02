//! What's said about a promise that nobody can decide, in every language: a need that its line doesn't allow comes first, since that may well be a broken promise.

use std::path::PathBuf;
use std::process::{Command, Stdio};

const RUST: &str = "pub struct Shop { pub on_sale: fn(u32) -> u32 }
// holds: uses files
pub fn buy_maybe(shop: &Shop, n: u32) -> u32 {
    if n > 3 && n < 2 { println!(\"{n}\"); }
    (shop.on_sale)(n)
}
// holds: uses files
pub fn buy_reads(shop: &Shop, n: u32) -> u32 {
    let _ = std::fs::read(\"a\");
    (shop.on_sale)(n)
}
fn main() { let s = Shop { on_sale: |n| n }; buy_maybe(&s, 1); buy_reads(&s, 1); }
";
const C: &str = "#include <stdio.h>
#include <stdlib.h>
struct shop { int (*on_sale)(int); };
// holds: uses files
int buy_maybe(struct shop *shop, int n) { if (n > 3 && n < 2 && getenv(\"HOME\")) n++; return shop->on_sale(n); }
// holds: uses files
int buy_reads(struct shop *shop, int n) { FILE *f = fopen(\"a\", \"r\"); if (f) fclose(f); return shop->on_sale(n); }
";
const JAVA: &str = "import java.util.function.IntUnaryOperator;
class Shop {
    // holds: uses files
    static int buy_maybe(IntUnaryOperator onSale, int n) { if (n > 3 && n < 2 && System.getenv(\"HOME\") != null) n++; return onSale.applyAsInt(n); }
    // holds: uses files
    static boolean buy_reads(IntUnaryOperator onSale, int n) { return new java.io.File(\"a\").exists() && onSale.applyAsInt(n) > 0; }
}
";
const FSHARP: &str = "module Shop
// holds: uses files
let buy_maybe (onSale: int -> int) (n: int) =
    if n > 3 && n < 2 && not (isNull (System.Environment.GetEnvironmentVariable \"HOME\")) then onSale n + 1 else onSale n
// holds: uses files
let buy_reads (onSale: int -> int) (n: int) = System.IO.File.Exists \"a\" && onSale n > 0
";

/// A folder that's gone at the end.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_forbidden_need_is_said_before_what_nobody_knows() {
    let folder = Folder(std::env::temp_dir().join(format!("holds-open-text-{}", std::process::id())));
    std::fs::create_dir_all(&folder.0).unwrap();
    for (file, text, needs, reason) in [("shop.rs", RUST, "prints", "couldn't find out which one"), ("shop.c", C, "environment", "that it's handed"), ("Shop.java", JAVA, "environment", "that it's handed"), ("Shop.fs", FSHARP, "environment", "that it's handed")] {
        if [".java"].iter().any(|one| file.ends_with(one)) {
            continue; // That language isn't in this version yet
        }
        std::fs::write(folder.0.join(file), text).unwrap();
        let says = |how: &str| {
            let said = Command::new(env!("CARGO_BIN_EXE_holds")).args(["check", how, file]).current_dir(&folder.0).env("HOLDS_CACHE", folder.0.join("kept")).stdin(Stdio::null()).output().unwrap();
            String::from_utf8(said.stdout).unwrap()
        };
        let said = says("--json");
        let about = |name: &str| {
            let line = said.lines().find(|one| one.contains(&format!("{name}\""))).unwrap_or_else(|| panic!("{file}: nothing about {name}: {said}"));
            serde_json::from_str::<serde_json::Value>(line).unwrap()
        };
        let (maybe, reads) = (about("buy_maybe"), about("buy_reads"));
        for one in [&maybe, &reads] {
            assert_eq!(one["promise"], "open", "{file}: {one}");
            assert!(one["open"].as_str().is_some_and(|open| open.contains(reason)), "{file}: {one}");
        }
        assert_eq!(maybe["needs"], serde_json::json!([needs]), "{file}");
        assert!(maybe["why"].as_str().is_some_and(|why| why.contains(&format!("needs {needs}"))), "{file}: {maybe}");
        // It may use files, so there's nothing to say against it
        assert!(reads["needs"] == serde_json::json!(["files"]) && reads["why"].is_null(), "{file}: {reads}");
        // If there's a list for this C library, this Rust or this .NET, the kinds stand behind the word
        let text = says("--text").replace("uses files (files(read))", "uses files").replace("uses files (files(look), files(read))", "uses files").replace("uses files (files(look))", "uses files");
        let [forbidden, unknown] = [&format!("buy_maybe: nobody can say whether it keeps its promise: it may get to something that needs {needs}"), "| besides, it's open: "].map(|one| text.find(one).unwrap_or_else(|| panic!("{file}: no `{one}` in {text}")));
        assert!(forbidden < unknown && text.contains("buy_reads: nobody can say whether it keeps its promise: calls ") && text.contains("| known so far: uses files. There may be more"), "{file}: {text}");
    }
}
