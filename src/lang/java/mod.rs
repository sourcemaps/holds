//! The language part for Java. It's still to be written, see ADAPTERS.md. Its reader for class files belongs in here as well.

use super::*;

pub struct Java;

impl Language for Java {
    fn has(&self, _file: &Path) -> bool {
        false
    }

    fn is_in(&self, _folder: &Path) -> bool {
        false
    }

    fn notation(&self) -> plain::Notation {
        use plain::{Inside, Notation};
        Notation { comment: ("/*", "*/"), is_nested: false, texts: &[("\"\"\"", Inside::Lines), ("\"", Inside::OneLine)], has_primes: false, goes_on: false }
    }

    fn project_of(&self, _file: &Path) -> Option<PathBuf> {
        None
    }

    fn open(&self, _root: &Path, _kept: &Path) -> Box<dyn Project> {
        unreachable!("it has no files yet")
    }
}
