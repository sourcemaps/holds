fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-cfg=built");
    println!("cargo:rustc-check-cfg=cfg(built)");
    println!("cargo:rustc-env=MUCH=thirteen chars");
    // A library in C, with functions that are called like those of the system
    let (out, run) = (std::env::var("OUT_DIR").unwrap(), |name: &str, args: &[&str]| assert!(std::process::Command::new(name).args(args).status().unwrap().success()));
    run("cc", &["-fno-builtin", "-c", "own.c", "-o", &format!("{out}/own.o")]);
    run("ar", &["rcs", &format!("{out}/libown.a"), &format!("{out}/own.o")]);
    println!("cargo:rustc-link-search=native={out}\ncargo:rustc-link-lib=static=own");
    std::fs::write(std::env::var("OUT_DIR").unwrap() + "/written.rs", "pub fn months() -> i32 { near::days(13) }\npub fn time() -> bool { outer::now() }\n").unwrap();
}
