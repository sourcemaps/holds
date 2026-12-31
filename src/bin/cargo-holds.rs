//! `cargo holds`: the program `holds` beside this one. Without anything else, it checks the whole project.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;

fn main() {
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // Cargo says its own word first
    if args.first().is_some_and(|one| one == "holds") {
        args.remove(0);
    }
    let is_flag = |one: &OsString| one.as_encoded_bytes().starts_with(b"-");
    if args.iter().all(is_flag) && !args.iter().any(|one| ["--help", "-h", "--version", "-V"].iter().any(|known| one == known)) {
        args.insert(0, "check".into());
    }
    let beside = std::env::current_exe().ok().map(|one| one.with_file_name("holds")).filter(|one| one.is_file());
    let program = beside.unwrap_or("holds".into());
    let why = std::process::Command::new(&program).args(args).exec();
    eprintln!("cargo holds: `{}` doesn't start: {why}", program.display());
    std::process::exit(3);
}
