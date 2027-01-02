//! The border between the core and the languages. A language part looks at a project and hands over a `Look`: plain data, and nothing that the
//! core would have to ask back about. ADAPTERS.md explains it with an example.

#[cfg(test)]
pub mod border;
pub mod c;
pub mod dotnet;
pub mod java;
pub mod lists;
pub mod plain;
pub mod rust;
#[cfg(test)]
pub mod toy;
pub mod walk;

pub use crate::core::look::{Bodies, Calls, Does, Each, Fits, Gets, Has, Items, Keeps, Limit, List, Listed, Look, Loose, On, Outside, Own, Passing, Runs, Source, Trouble, Writes, ask_once, asks_once};
use crate::core::form::{Text, Unit};
use crate::core::words::Needs;
use rustc_hash::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// All languages that `holds` knows. A new one is one more line.
pub fn all() -> Vec<Box<dyn Language>> {
    vec![Box::new(rust::Rust), Box::new(c::C), Box::new(java::Java), Box::new(dotnet::Dotnet)]
}

pub trait Language: Sync + Send {
    /// Is this one of its source files? Usually the ending says so.
    fn has(&self, file: &Path) -> bool;

    /// Is this a folder with a project of this language?
    fn is_in(&self, folder: &Path) -> bool;

    /// The folder of the project that this file belongs to. None: the file stands alone.
    fn project_of(&self, file: &Path) -> Option<PathBuf>;

    /// Something other than a source file has changed, or a file is new or gone. Whatever it remembers of `project_of` and `is_in` may be wrong now.
    fn forget(&self) {}

    /// How it writes comments and texts.
    fn notation(&self) -> plain::Notation;

    /// For a file that belongs to no project: the names that it may have from another one, with their lines. C links whatever has the right name, and a script can
    /// load another one. Each such file is read alone, so the core says that nobody knows what these are, if one of them has a limit. Empty: files that stand
    /// alone have nothing to do with each other. `text` has no comments and no texts in it any more.
    fn borrows(&self, _text: &str) -> Vec<(Text, u32)> {
        vec![]
    }

    /// `root`: the folder of a project, or a lone file. `kept`: a folder of its own for what it wants to save. Nothing else gets written to. What's only needed for
    /// a moment goes into a `Passing` in there.
    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project>;
}

pub trait Project: Send {
    /// Builds what has to be built, and says what's there now. `named`: the files that somebody asked about. Empty means the whole project.
    /// `changed`: these files aren't the same as at the last look, whatever their times say.
    /// It may be called again and again, and it has to end up with the same `Look` as if it had just been opened.
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look;
}

