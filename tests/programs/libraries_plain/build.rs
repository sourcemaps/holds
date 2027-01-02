fn main() { let o = std::env::var("OUT_DIR").unwrap();
    assert!(std::process::Command::new("cc").args(["-shared", "my.c", "-fPIC", "-O0", "-o"]).arg(format!("{o}/libmy.so")).status().unwrap().success());
    println!("cargo:rustc-link-search=native={o}"); println!("cargo:rustc-link-lib=dylib=my"); println!("cargo:rustc-link-arg=-Wl,-rpath,{o}"); }
