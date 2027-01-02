fn main() { let o = std::env::var("OUT_DIR").unwrap();
    assert!(std::process::Command::new("cc").args(["-c", "my.c", "-fPIC", "-O0", "-o"]).arg(format!("{o}/my.o")).status().unwrap().success());
    let _ = std::fs::remove_file(format!("{o}/libmy.a"));
    assert!(std::process::Command::new("ar").args(["crs"]).arg(format!("{o}/libmy.a")).arg(format!("{o}/my.o")).status().unwrap().success());
    println!("cargo:rustc-link-search=native={o}"); println!("cargo:rustc-link-lib=static=my"); }
