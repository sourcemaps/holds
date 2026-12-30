//! The language part for C. It's still to be written, see ADAPTERS.md. Its reader is `crate::llvm`.

use super::*;

pub struct C;

impl Language for C {
    fn has(&self, _file: &Path) -> bool {
        false
    }

    fn is_in(&self, _folder: &Path) -> bool {
        false
    }

    fn project_of(&self, _file: &Path) -> Option<PathBuf> {
        None
    }

    fn open(&self, _root: &Path, _kept: &Path) -> Box<dyn Project> {
        unreachable!("it has no files yet")
    }
}
