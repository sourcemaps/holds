//! The one way to look for files in a project and to open them, for all languages. A project can have links that lead out of it or round in circles, and a pipe
//! or a device where a file should be. Whoever walks through folders in a way of their own forgets one of these sooner or later.
//!
//! - Each real folder is looked into once, and each real file is handed on once, however many links lead there. Whatever has a name without a link comes first.
//! - A link that leads out of the project isn't followed: `Walk::closed` has those, so that somebody can say so. One that leads nowhere is no file.
//! - Only ordinary files are handed on, and `read` opens nothing else: nobody ever gets to the end of a pipe or of `/dev/zero`.
//! - Whoever doesn't walk but has got a name from somewhere, such as from a build, asks a `Door` about it.

use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, Error, ErrorKind, Read};
use std::path::{Path, PathBuf};

/// No text that somebody works on is as big as this, but a few bytes in a package can become a file with many gigabytes. Each byte can be a word of its own,
/// and then it takes 50 times that.
pub const MOST: u64 = 64 << 20;

/// Nobody puts anything into so many folders in folders. Each step down takes longer than the one before it, and the disk itself only ends at two thousand.
const MOST_DEEP: usize = 200;

/// Does this lie deeper than anybody puts anything? Then a `Door` doesn't know it.
pub fn is_too_deep(path: &Path) -> bool {
    path.iter().nth(MOST_DEEP).is_some()
}

/// What stands in a file, if it's an ordinary one. A link to one is fine: whoever names a file wants that one.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    read_up_to(path, MOST)
}

/// The same for what may be bigger than any text that somebody writes: what a compiler has written for us, or a library in C.
pub fn read_up_to(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let (file, mut bytes) = (open(path)?, vec![]);
    // The size that it says may not be the one that it has, as with everything in `/proc`
    if file.get_ref().metadata()?.len() > most || file.take(most + 1).read_to_end(&mut bytes)? as u64 > most {
        return Err(Error::new(ErrorKind::InvalidInput, format!("it has more than {} MB", most >> 20)));
    }
    Ok(bytes)
}

/// The same for somebody who reads it bit by bit, and keeps little of it.
pub fn open(path: &Path) -> std::io::Result<BufReader<File>> {
    let is_file = std::fs::metadata(path)?.is_file();
    if is_file { File::open(path).map(BufReader::new) } else { Err(Error::new(ErrorKind::InvalidInput, "it isn't an ordinary file")) }
}

/// Does this lie in the folder, after all links? If nothing is there, its name decides.
pub fn is_inside(root: &Path, path: &Path) -> bool {
    match (root.canonicalize(), path.canonicalize()) {
        (Ok(root), Ok(path)) => path.starts_with(root),
        _ => path.starts_with(root),
    }
}

/// For files and folders that somebody names: do they belong to the project? They have to lie in there for real, after all links on the way to them.
pub struct Door {
    /// The project, where it really lies.
    root: Option<PathBuf>,
    /// Is this folder in there? A question for each file in it would take its time.
    known: RefCell<FxHashMap<PathBuf, bool>>,
}

impl Door {
    pub fn new(root: &Path) -> Self {
        Door { root: root.canonicalize().ok(), known: RefCell::default() }
    }

    /// Is this in the project, if it's there at all?
    pub fn has(&self, path: &Path) -> bool {
        if is_too_deep(path) {
            return false;
        }
        let is_real = |one: &Path| one.canonicalize().is_ok_and(|one| self.is_below(&one));
        match (path.symlink_metadata(), path.parent()) {
            // What's no link lies where its folder lies
            (Ok(about), Some(folder)) if about.is_file() => *self.known.borrow_mut().entry(folder.into()).or_insert_with(|| is_real(folder)),
            _ => is_real(path),
        }
    }

    fn is_below(&self, real: &Path) -> bool {
        self.root.as_ref().is_some_and(|root| real.starts_with(root))
    }

    /// One step further from a real place, to another real one. None: nothing is there, or a link leads out of the project. Whoever goes step by step misses no link on the way.
    pub fn step(&self, from: &Path, name: &OsStr) -> Option<PathBuf> {
        let to = from.join(name);
        if is_too_deep(&to) || !to.symlink_metadata().ok()?.is_symlink() {
            return Some(to).filter(|one| !is_too_deep(one));
        }
        // A link that lies somewhere else isn't the project's, but the one of whoever has put the project there
        to.canonicalize().ok().filter(|real| self.is_below(real) || !self.is_below(from))
    }

    /// What lies right in this folder, in the order of the names. Nothing, if it isn't one of the project.
    pub fn list(&self, folder: &Path) -> Vec<PathBuf> {
        let all = self.has(folder).then(|| std::fs::read_dir(folder).ok()).flatten();
        let mut found: Vec<PathBuf> = all.into_iter().flatten().flatten().map(|one| one.path()).collect();
        found.sort();
        found
    }
}

/// All ordinary files below a folder, one after the other, and always in the same order.
pub struct Walk<'a> {
    /// The project, where it really lies.
    root: PathBuf,
    goes_into: &'a dyn Fn(&Path) -> bool,
    /// These are still to come: as people write them, and where they really are.
    folders: Vec<(PathBuf, PathBuf)>,
    files: Vec<PathBuf>,
    /// Nobody follows them before everything else is done. Those that lead to files wait until the end.
    links: BTreeSet<PathBuf>,
    to_files: BTreeSet<(PathBuf, PathBuf)>,
    /// The real folders that it has looked into, and the real files that a link has led to.
    seen: FxHashSet<PathBuf>,
    /// Links that lead out of the project. It's complete once all files have come.
    pub closed: Vec<PathBuf>,
    /// What nobody can just read, and links to it: pipes, devices and the like. It's complete then, too.
    pub odd: Vec<PathBuf>,
    /// Folders that nobody can look into, and why: who may not, or whose name is too long with all those around it.
    pub unread: Vec<(PathBuf, String)>,
}

impl<'a> Walk<'a> {
    /// `root`: the project. `from`: a folder in there, and only what's below it counts. `goes_into` says for a folder, by where it really lies, whether it gets looked into.
    pub fn new(root: &Path, from: &Path, goes_into: &'a dyn Fn(&Path) -> bool) -> Self {
        let mut walk = Walk { root: root.canonicalize().unwrap_or(root.into()), goes_into, folders: vec![], files: vec![], links: BTreeSet::new(), to_files: BTreeSet::new(), seen: FxHashSet::default(), closed: vec![], odd: vec![], unread: vec![] };
        walk.follow(from.into(), true);
        walk
    }

    fn follow(&mut self, link: PathBuf, is_first: bool) {
        let Ok(real) = link.canonicalize() else { return };
        if !real.is_dir() && !real.is_file() {
            self.odd.push(link.clone());
        }
        let Ok(rest) = real.strip_prefix(&self.root) else {
            self.closed.push(link);
            return;
        };
        // No link leads into a folder that's left out
        if real.is_dir() && (is_first || rest.ancestors().filter(|one| !one.as_os_str().is_empty()).all(|one| (self.goes_into)(&self.root.join(one)))) {
            self.folders.push((link, real));
        } else if real.is_file() {
            self.to_files.insert((link, real));
        }
    }

    fn open(&mut self, folder: &Path, real: &Path) {
        if !self.seen.insert(real.into()) {
            return;
        }
        let all = std::fs::read_dir(folder).map_err(|why| self.unread.push((folder.into(), why.to_string())));
        let mut all: Vec<_> = all.into_iter().flatten().flatten().collect();
        // The last one is taken first
        all.sort_by_key(|one| std::cmp::Reverse(one.file_name()));
        for one in all {
            let Ok(kind) = one.file_type() else { continue };
            if kind.is_symlink() {
                self.links.insert(one.path());
            } else if kind.is_file() {
                self.files.push(one.path());
            } else if !kind.is_dir() {
                self.odd.push(one.path());
            } else {
                let real = real.join(one.file_name());
                if (self.goes_into)(&real) {
                    self.folders.push((one.path(), real));
                }
            }
        }
    }
}

impl Iterator for Walk<'_> {
    type Item = PathBuf;

    fn next(&mut self) -> Option<PathBuf> {
        loop {
            if let Some(file) = self.files.pop() {
                return Some(file);
            } else if let Some((folder, real)) = self.folders.pop() {
                self.open(&folder, &real);
            } else if let Some(link) = self.links.pop_first() {
                self.follow(link, false);
            } else {
                let (link, real) = self.to_files.pop_first()?;
                if !real.parent().is_some_and(|one| self.seen.contains(one)) && self.seen.insert(real) {
                    return Some(link);
                }
            }
        }
    }
}

/// The name of a file as LLVM's text has it between quotes. It writes `\22` for a sign that isn't plain, each byte of `ü` like that, and two `\` for one.
pub fn name_in(text: &str) -> String {
    let (mut found, mut rest) = (vec![], text.as_bytes());
    while let [first, behind @ ..] = rest {
        let hex = behind.get(..2).filter(|_| *first == b'\\').and_then(|one| u8::from_str_radix(std::str::from_utf8(one).ok()?, 16).ok());
        found.push(hex.unwrap_or(*first));
        let more = if hex.is_some() { 2 } else { (*first == b'\\' && behind.first() == Some(&b'\\')) as usize };
        rest = &behind[more..];
    }
    String::from_utf8_lossy(&found).into_owned()
}

#[test]
fn names_are_read_as_they_are_written() {
    for (text, name) in [("src/a b.rs", "src/a b.rs"), ("pr\\C3\\BCf/a\\22.rs", "prüf/a\".rs"), ("a\\\\22.rs", "a\\22.rs"), ("a\\\\\\22\\\\", "a\\\"\\"), ("\\", "\\"), ("\\2", "\\2"), ("", "")] {
        assert_eq!(name_in(text), name, "{text}");
    }
}

#[test]
#[cfg(unix)]
fn links_lead_nowhere_else() {
    use std::os::unix::fs::symlink;
    let made = super::Passing::new(&std::env::temp_dir().join("holds-tests"));
    let (root, outside) = (made.0.join("project"), made.0.join("outside"));
    for folder in [root.join("src/deep/er"), root.join("lib"), root.join("build"), outside.clone()] {
        std::fs::create_dir_all(folder).unwrap();
    }
    for file in ["project/src/a.c", "project/src/deep/b.c", "project/src/deep/er/c.c", "project/lib/d.c", "project/lib/e.c", "project/build/f.c", "outside/secret.c"] {
        std::fs::write(made.0.join(file), "").unwrap();
    }
    let odd = std::cell::Cell::new(String::new());
    let all_of = |from: &str| {
        let is_plain = |one: &Path| !one.ends_with("build");
        let mut walk = Walk::new(&root, &root.join(from), &is_plain);
        let files: Vec<String> = walk.by_ref().map(|one| one.strip_prefix(&root).unwrap().display().to_string()).collect();
        let names = |all: &[PathBuf]| all.iter().map(|one| one.strip_prefix(&root).unwrap().display().to_string()).collect::<Vec<_>>().join(" ");
        odd.set(names(&walk.odd));
        (files.join(" "), names(&walk.closed))
    };
    let plain = "src/a.c src/deep/b.c src/deep/er/c.c";
    assert_eq!(all_of("src"), (plain.into(), "".into()));
    // Round in circles, also over another folder, to itself and to nowhere
    for (link, to) in [("src/up", "."), ("src/up2", ".."), ("src/up3", "../src"), ("src/deep/up", "../.."), ("src/self.c", "self.c"), ("src/.#a.c", "me@here.5"), ("src/one.c", "two.c"), ("src/two.c", "one.c"), ("src/twice.c", "a.c")] {
        symlink(to, root.join(link)).unwrap();
    }
    let with_lib = "src/a.c src/deep/b.c src/deep/er/c.c src/deep/up/lib/d.c src/deep/up/lib/e.c";
    assert_eq!(all_of("src"), (with_lib.into(), "".into()));
    assert_eq!(all_of(""), ("lib/d.c lib/e.c src/a.c src/deep/b.c src/deep/er/c.c".into(), "".into()));
    // Out of the project, and to what never ends
    for (link, to) in [("src/ext", "../../outside"), ("src/x.c", "../../outside/secret.c"), ("src/made", "../build"), ("src/z.c", "/dev/zero")] {
        symlink(to, root.join(link)).unwrap();
    }
    assert!(std::process::Command::new("mkfifo").arg(root.join("src/pipe.c")).status().unwrap().success());
    assert_eq!(all_of("src"), (with_lib.into(), "src/ext src/x.c src/z.c".into()));
    assert_eq!(odd.take(), "src/pipe.c src/z.c");
    // One file from elsewhere in the project
    for one in ["up2", "up3", "deep/up"] {
        std::fs::remove_file(root.join("src").join(one)).unwrap();
    }
    symlink("../lib/d.c", root.join("src/d.c")).unwrap();
    symlink("../lib/d.c", root.join("src/again.c")).unwrap();
    assert_eq!(all_of("src").0, format!("{plain} src/again.c"));
    // The folder itself leads out
    symlink("../outside", root.join("all")).unwrap();
    assert_eq!(all_of("all"), ("".into(), "all".into()));
    assert!(is_inside(&root, &root.join("src/a.c")) && is_inside(&root, &root.join("src/gone.c")) && !is_inside(&root, &root.join("src/ext/secret.c")) && !is_inside(&root, &root.join("src/x.c")));
    assert!(read(&root.join("src/a.c")).is_ok() && read(&root.join("src/x.c")).is_ok());
    assert!(["src/pipe.c", "src/z.c", "src", "src/gone.c"].iter().all(|one| read(&root.join(one)).is_err()));
    // With the last one, there wouldn't be enough memory either
    for (size, is_fine) in [(MOST, true), (MOST + 1, false), (1 << 40, false)] {
        std::fs::File::create(root.join("big")).unwrap().set_len(size).unwrap();
        assert_eq!(read(&root.join("big")).is_ok(), is_fine, "{size}");
    }
    assert!(read_up_to(&root.join("big"), 1 << 30).is_err());
    std::fs::File::create(root.join("big")).unwrap().set_len(MOST + 1).unwrap();
    assert!(read_up_to(&root.join("big"), MOST + 1).is_ok_and(|one| one.len() as u64 == MOST + 1));
    // The first one says that nothing is in there, and has 256 GB
    #[cfg(target_os = "linux")]
    assert!(read(Path::new("/proc/self/pagemap")).is_err() && read(Path::new("/proc/self/stat")).is_ok());
    std::fs::write(root.join("small"), [7; 100]).unwrap();
    assert!(read_up_to(&root.join("small"), 100).is_ok_and(|one| one.len() == 100) && read_up_to(&root.join("small"), 99).is_err());
}

#[test]
#[cfg(unix)]
fn a_name_belongs_to_the_project_or_not() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let made = super::Passing::new(&std::env::temp_dir().join("holds-tests"));
    let root = made.0.join("project");
    for folder in ["project/src/b", "project/closed", "outside/deep"] {
        std::fs::create_dir_all(made.0.join(folder)).unwrap();
    }
    for file in ["project/src/a.c", "project/src/b/c.c", "project/closed/d.c", "outside/secret.c", "outside/deep/er.c"] {
        std::fs::write(made.0.join(file), "").unwrap();
    }
    for (link, to) in [("src/in", "b"), ("src/in.c", "a.c"), ("src/out", "../../outside"), ("src/out.c", "../../outside/secret.c"), ("src/gone", "nowhere"), ("src/round", "round")] {
        symlink(to, root.join(link)).unwrap();
    }
    symlink("project", made.0.join("other")).unwrap();
    let deep = |many: usize| (0..many).fold(root.join("src"), |all, _| all.join("d"));
    std::fs::create_dir_all(deep(MOST_DEEP)).unwrap();
    // The project itself can be behind a link
    for root in [root.clone(), made.0.join("other")] {
        let door = Door::new(&root);
        for name in ["", "src", "src/a.c", "src/b/c.c", "src/in", "src/in/c.c", "src/in.c", "src/b/../a.c", "src/d/d/d", "../project/src/a.c"] {
            assert!(door.has(&root.join(name)), "{name}");
        }
        for name in ["src/out", "src/out/secret.c", "src/out/deep", "src/out/deep/er.c", "src/out.c", "src/gone", "src/gone/a.c", "src/round", "none.c", "..", "../outside/secret.c", "src/../../outside/secret.c"] {
            assert!(!door.has(&root.join(name)), "{name}");
        }
        assert!(!door.has(&deep(MOST_DEEP)) && !door.has(Path::new("/")));
    }
    let (root, door) = (root.canonicalize().unwrap(), Door::new(&root));
    let step = |from: &Path, name: &str| door.step(from, OsStr::new(name));
    let src = root.join("src");
    assert_eq!([step(&src, "a.c"), step(&src, "in"), step(&src, "in.c")], [Some(src.join("a.c")), Some(src.join("b")), Some(src.join("a.c"))]);
    assert_eq!([step(&src, "out"), step(&src, "out.c"), step(&src, "gone"), step(&src, "none"), step(&deep(MOST_DEEP), "d")], [const { None }; 5]);
    // Where the project lies isn't its own affair
    assert_eq!(step(root.parent().unwrap(), "other"), Some(root.clone()));
    let names = |folder: &str| door.list(&root.join(folder)).iter().map(|one| one.strip_prefix(&root).unwrap().display().to_string()).collect::<Vec<_>>().join(" ");
    assert_eq!([names("src/b"), names("src/in"), names("src/out"), names("../outside"), names("src/a.c")], ["src/b/c.c", "src/in/c.c", "", "", ""]);
    // Whoever may not look into a folder says so
    std::fs::set_permissions(root.join("closed"), std::fs::Permissions::from_mode(0)).unwrap();
    let is_shut = std::fs::read_dir(root.join("closed")).is_err();
    let mut walk = Walk::new(&root, &root, &|one| !one.ends_with("d"));
    let files: Vec<PathBuf> = walk.by_ref().collect();
    std::fs::set_permissions(root.join("closed"), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!is_shut || walk.unread.len() == 1 && walk.unread[0].0 == root.join("closed") && files == [src.join("a.c"), src.join("b/c.c")], "{files:?} {:?}", walk.unread);
}
