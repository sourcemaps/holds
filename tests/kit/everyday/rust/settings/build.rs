use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rustc-cfg=made");
    println!("cargo:rerun-if-changed=build.rs");
    let table = "pub const MADE: [i32; 3] = [4, 30, 6];\npub fn made(n: i32) -> i32 {\n    eprintln!(\"made\");\n    n\n}\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("made.rs"), table).unwrap();
}
