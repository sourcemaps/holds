//! The folder for everything that's kept between two calls. What lies in there gets believed and run, and old things in there get removed. So nothing else in this
//! program decides where that is, and whoever gets a folder from here knows two things: nobody else can write into it, and everything in there is ours.

use std::hash::{BuildHasher, Hasher};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// Other programs know by this file that nothing in there has to be saved or searched, and we know by it that the folder is ours.
const MARK: &str = "CACHEDIR.TAG";
const MARK_TEXT: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# `holds` has made this folder for itself. It removes what it finds in here, and the folder may go at any time.\n";

pub struct Kept {
    pub folder: PathBuf,
    /// There's no place for one that stays, so this one goes when the program ends.
    is_passing: bool,
}

impl Kept {
    /// `Err`: there is such a folder, and it can't be trusted.
    pub fn find() -> Result<Self, String> {
        let named = std::env::var_os("HOLDS_CACHE").filter(|one| !one.is_empty()).map(PathBuf::from);
        if let Some(folder) = named {
            return Ok(Kept { folder: ours(&folder)?, is_passing: false });
        }
        let home = std::env::home_dir().filter(|one| one.is_absolute()).map(|one| one.join(".cache/holds"));
        match home.filter(|one| made(one).is_ok()) {
            Some(folder) => Ok(Kept { folder: ours(&folder)?, is_passing: false }),
            None => Ok(Kept { folder: passing()?, is_passing: true }),
        }
    }

    /// For the one process that's there at the end.
    pub fn end(&self) {
        if self.is_passing {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}

/// A folder that only we can look into, unless it's there already.
fn made(folder: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

/// This folder, or one in it if it has other things in there already: somebody may have named their own by mistake.
fn ours(folder: &Path) -> Result<PathBuf, String> {
    for one in [folder.to_path_buf(), folder.join("holds")] {
        made(&one).map_err(|why| format!("{}: there's no way to make this folder for what's kept between two calls: {why}", one.display()))?;
        let refused = |why: &str| Err(format!("{}: {why}, so nobody knows who has written what's in there. `HOLDS_CACHE` names another folder for what's kept between two calls", one.display()));
        let about = std::fs::metadata(&one).map_err(|why| format!("{}: {why}", one.display()))?;
        if about.uid() != us() {
            return refused("this folder belongs to somebody else");
        }
        // On most systems each person has a group of their own, with the same number, and nobody else is in there
        if about.mode() & 0o002 != 0 || about.mode() & 0o020 != 0 && about.gid() != us() {
            return refused("others can write into this folder (`chmod go-w` changes that)");
        }
        let mark = one.join(MARK);
        let text = std::fs::read(&mark).ok().map(|one| String::from_utf8_lossy(&one).into_owned());
        if text.as_ref().is_some_and(|text| text == MARK_TEXT) {
            return Ok(one);
        }
        // Before there was a mark, a folder of ours had only these things in it. And a mark can be damaged, or only half written. If there's nothing but a strange one,
        // it's another program's
        let Ok(all) = std::fs::read_dir(&one) else { return Err(format!("{}: there's no way to look into this folder", one.display())) };
        let others: Vec<_> = all.flatten().map(|one| one.file_name()).filter(|one| one != MARK).collect();
        let is_strange = text.is_some_and(|text| !MARK_TEXT.starts_with(&text));
        if others.iter().all(|one| one.to_str().is_some_and(is_our_name)) && !(is_strange && others.is_empty()) {
            // Without it, the next call looks at all the names again
            let _ = std::fs::write(mark, MARK_TEXT);
            return Ok(one);
        }
    }
    Err(format!("{}: this folder has things in it that aren't from `holds`, and so has the one called `holds` in there. `HOLDS_CACHE` names another one for what's kept between two calls", folder.display()))
}

/// What this program and older ones call the things in their folder.
fn is_our_name(name: &str) -> bool {
    let is_mark = |one: &str| one.len() == 16 && one.bytes().all(|one| one.is_ascii_hexdigit());
    let has_number = |begin: &str| name.strip_prefix(begin).is_some_and(|one| one.parse::<u32>().is_ok());
    let has_mark = |begin: &str| name.strip_prefix(begin).is_some_and(|one| is_mark(one.strip_suffix(".ll").unwrap_or(one)));
    ["passing", "tidied", "java", "dotnet"].contains(&name) || is_mark(name) || has_number("told-") || ["proofs-", "rust-", "c-library-", "search-"].into_iter().any(has_mark)
}

/// One that nobody could have made before us, because nobody knows its name.
fn passing() -> Result<PathBuf, String> {
    let top = std::env::temp_dir();
    let mut why = String::new();
    for _ in 0..9 {
        let one = top.join(format!("holds-{:016x}", std::hash::RandomState::new().build_hasher().finish()));
        match std::fs::DirBuilder::new().mode(0o700).create(&one) {
            Ok(()) => {
                eprintln!("holds: there's no home folder that it can write to, so everything that it finds out now is gone afterwards. `HOLDS_CACHE` names a folder that stays");
                return Ok(one);
            }
            Err(one) => why = one.to_string(),
        }
    }
    Err(format!("{}: there's no way to make a folder in here: {why}", top.display()))
}

fn us() -> u32 {
    unsafe extern "C" {
        safe fn geteuid() -> u32;
    }
    geteuid()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Passing;
    use std::os::unix::fs::PermissionsExt;

    fn with_rights(folder: &Path, rights: u32) {
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(rights)).unwrap();
    }

    #[test]
    fn nobody_else_can_write_there() {
        let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let new = top.0.join("one/two");
        assert_eq!(ours(&new), Ok(new.clone()));
        assert_eq!(std::fs::metadata(&new).unwrap().mode() & 0o777, 0o700);
        assert!(std::fs::read_to_string(new.join(MARK)).unwrap().starts_with("Signature: 8a477f597d28d172789f06886806bc55\n"));
        with_rights(&new, 0o777);
        assert!(ours(&new).unwrap_err().contains("others can write"));
        with_rights(&new, 0o755);
        assert_eq!(ours(&new), Ok(new));
        // Not even if the name is right, as in `/tmp`. This one is root's
        assert!(us() == 0 || ours(Path::new("/usr")).unwrap_err().contains("somebody else"));
    }

    /// Whatever else lies in a folder, nobody here removes it.
    #[test]
    fn what_belongs_to_others_stays_alone() {
        let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let (old, mine) = (top.0.join("old"), top.0.join("mine"));
        for (folder, names) in [(&old, ["proofs-0123456789abcdef", "tidied"]), (&mine, ["proofs-of-my-thesis", "notes-0123456789abcdef"])] {
            std::fs::create_dir(folder).unwrap();
            names.iter().for_each(|one| std::fs::write(folder.join(one), "").unwrap());
        }
        assert_eq!(ours(&old), Ok(old.clone()), "one from before there was a mark");
        assert_eq!(ours(&mine), Ok(mine.join("holds")));
        assert_eq!(ours(&mine), Ok(mine.join("holds")));
        // A mark that isn't whole, and one that somebody else has left
        for (text, names, is_ours) in [("Signature: 8a47", &[][..], true), ("", &["tidied"], true), ("Signature: odd", &["proofs-0123456789abcdef"], true), ("Signature: odd", &[], false), (MARK_TEXT, &["letter"], true), ("", &["letter"], false)] {
            let folder = top.0.join("marked");
            std::fs::create_dir(&folder).unwrap();
            names.iter().chain([&MARK]).for_each(|one| std::fs::write(folder.join(one), if *one == MARK { text } else { "" }).unwrap());
            assert_eq!(ours(&folder), Ok(if is_ours { folder.clone() } else { folder.join("holds") }), "{text} {names:?}");
            std::fs::remove_dir_all(folder).unwrap();
        }
        std::fs::remove_file(mine.join("holds").join(MARK)).unwrap();
        std::fs::write(mine.join("holds/letter"), "").unwrap();
        assert!(ours(&mine).is_err());
    }
}
