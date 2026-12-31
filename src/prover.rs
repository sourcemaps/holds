//! `holds get-prover`: for whoever has built this from its source alone, such as with `cargo install`. The other packages bring the prover along.

use crate::core::answer::{BROKEN, FINE};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The same file as in Microsoft's own package z3-solver 5.5.0.0 on PyPI. This one only needs `tar`.
const FROM: &str = "https://github.com/sourcemaps/holds/releases/download/v0.0.2/holds-linux-x64.tar.gz";
const SUM: &str = "74541024aa7bf6c883d5ea5881e441679adef8fae60ea7665ce53bf922009373";

/// Its place, for all versions of this program that use the same Z3.
pub fn place() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME").filter(|one| !one.is_empty())?).join(".local/share/holds/z3-5.5.0/libz3.so"))
}

pub fn fetch() -> i32 {
    let Some(place) = place() else {
        eprintln!("holds: nobody says where your home folder is (`HOME`)");
        return BROKEN;
    };
    match fetch_to(&place) {
        Ok(is_new) => {
            println!("holds: the prover is {}{}", if is_new { "in " } else { "already in " }, place.display());
            FINE
        }
        Err(why) => {
            eprintln!("holds: the prover isn't there: {why}");
            BROKEN
        }
    }
}

/// False: the right one was there already.
fn fetch_to(place: &Path) -> Result<bool, String> {
    if place.is_file() && is_right(place)? {
        return Ok(false);
    }
    let home = place.parent().ok_or("it has no folder")?;
    let new = home.with_file_name(format!("new-{}", std::process::id()));
    std::fs::create_dir_all(&new).map_err(|why| format!("{}: {why}", new.display()))?;
    let done = fetch_through(&new, place, home);
    let _ = std::fs::remove_dir_all(&new);
    done.map(|()| true)
}

/// Whoever looks at `place` sees nothing, or all of it.
fn fetch_through(new: &Path, place: &Path, home: &Path) -> Result<(), String> {
    let (packed, file) = (new.join("holds.tar.gz"), new.join("libz3.so"));
    let from = std::env::var("HOLDS_PROVER_FROM").unwrap_or(FROM.into());
    eprintln!("holds: downloading {from}");
    run(Command::new("curl").args(["-fsSL", "-o"]).arg(&packed).arg(&from))?;
    run(Command::new("tar").arg("-xzf").arg(&packed).arg("-C").arg(new).arg("libz3.so"))?;
    if !is_right(&file)? {
        return Err("the download isn't the file that it should be, so it was thrown away".into());
    }
    std::fs::create_dir_all(home).and_then(|()| std::fs::rename(&file, place)).map_err(|why| format!("{}: {why}", place.display()))
}

fn is_right(file: &Path) -> Result<bool, String> {
    Ok(run(Command::new("sha256sum").arg("--").arg(file))?.trim_start_matches('\\').starts_with(SUM))
}

fn run(command: &mut Command) -> Result<String, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let said = command.stdin(Stdio::null()).stderr(Stdio::inherit()).output().map_err(|why| format!("`{name}` doesn't start: {why}"))?;
    if said.status.success() { Ok(String::from_utf8_lossy(&said.stdout).into()) } else { Err(format!("`{name}` failed ({})", said.status)) }
}
