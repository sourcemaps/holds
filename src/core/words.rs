//! The words for what a function can need from outside. They're the same in every language.

use std::fmt;
use std::ops::{BitOr, BitOrAssign};

/// Several of the words at once, one bit for each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Needs(pub u32);

const WORDS: [&str; 18] = [
    "clock", "random", "environment", "arguments", "folder", "user", "files", "network", "programs", "threads", "computer", "terminal", "keyboard",
    "prints", "process", "exit", "waits", "open",
];

impl Needs {
    pub const NOTHING: Needs = Needs(0);
    /// Works with something that somebody else has opened, and nobody can say what that is.
    pub const OPEN: Needs = Needs(1 << 17);
    pub const WAITS: Needs = Needs(1 << 16);
    pub const PROCESS: Needs = Needs(1 << 14);
    pub const THREADS: Needs = Needs(1 << 9);
    /// `files network programs keyboard prints`: whoever may do that may also work with what's open.
    pub const OPENS: Needs = Needs(1 << 6 | 1 << 7 | 1 << 8 | 1 << 12 | 1 << 13);

    /// None if there's no such word.
    pub fn word(word: &str) -> Option<Needs> {
        WORDS.iter().position(|one| *one == word).map(|at| Needs(1 << at))
    }

    pub fn words(self) -> impl Iterator<Item = &'static str> {
        WORDS.iter().enumerate().filter(move |(at, _)| self.0 >> at & 1 == 1).map(|(_, word)| *word)
    }

    pub fn has(self, other: Needs) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn without(self, other: Needs) -> Needs {
        Needs(self.0 & !other.0)
    }
}

impl BitOr for Needs {
    type Output = Needs;
    fn bitor(self, other: Needs) -> Needs {
        Needs(self.0 | other.0)
    }
}

impl BitOrAssign for Needs {
    fn bitor_assign(&mut self, other: Needs) {
        self.0 |= other.0;
    }
}

impl fmt::Debug for Needs {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.debug_list().entries(self.words()).finish()
    }
}

#[test]
fn the_named_bits_are_what_they_say() {
    assert_eq!(["open", "waits", "process", "threads"].map(Needs::word), [Needs::OPEN, Needs::WAITS, Needs::PROCESS, Needs::THREADS].map(Some));
    assert_eq!(Needs::OPENS.words().collect::<Vec<_>>(), ["files", "network", "programs", "keyboard", "prints"]);
}
