//! The words for what a function can need from outside. They're the same in every language.

use std::fmt;
use std::ops::{BitOr, BitOrAssign};
use std::sync::LazyLock;

/// Several of the words at once, one bit for each. Where somebody knows more, the kinds stand beside them: `environment(change)` beside `process`. **Everything that gets decided goes by the
/// words alone**, and the kinds are only shown, until people can write them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Needs {
    words: u32,
    /// Those of the words of which somebody hasn't said the kind.
    bare: u32,
    /// By their places in `KINDS`. Each of them has one of its words in `words`.
    kinds: u128,
}

const WORDS: [&str; 18] = [
    "clock", "random", "environment", "arguments", "folder", "user", "files", "network", "programs", "threads", "computer", "terminal", "keyboard",
    "prints", "process", "exit", "waits", "open",
];

/// The kinds, and for each of them all of today's words under which any language has had it until now. There's room for 128. New ones only at the end: the places are the bits.
/// What `desktop`, `devices` and `registry` stand for has no word today, and whoever does it is open: see `has_no_word`.
const KINDS: [(&str, &str); 52] = [
    ("files(look)", "files computer"), ("files(read)", "files"), ("files(write)", "files"), ("files(delete)", "files"), ("files(watch)", "files"), ("files(lock)", "files"),
    ("folder(read)", "folder"), ("folder(change)", "folder process files"),
    ("network(look)", "network computer"), ("network(connect)", "network"), ("network(listen)", "network"), ("network(send)", "network"), ("network(receive)", "network"),
    ("programs(look)", "programs computer"), ("programs(start)", "programs"), ("programs(stop)", "programs"), ("programs(talk)", "programs"),
    ("environment(read)", "environment"), ("environment(change)", "process environment"),
    ("arguments", "arguments"),
    ("clock(time)", "clock"), ("clock(zone)", "clock"), ("clock(change)", "clock"),
    ("random", "random"),
    ("user(read)", "user"), ("user(change)", "process user"),
    ("computer(read)", "computer"), ("computer(change)", "computer"),
    ("terminal(look)", "terminal"), ("terminal(change)", "terminal prints"),
    ("keyboard", "keyboard"),
    ("prints(out)", "prints"), ("prints(err)", "prints"), ("prints(log)", "prints files"),
    ("threads(start)", "threads"), ("threads(settings)", "threads process"),
    ("waits(time)", "waits"), ("waits(others)", "waits threads"),
    ("process(look)", "process computer files"), ("process(signals)", "process programs"), ("process(limits)", "process"), ("process(settings)", "process"),
    ("exit", "exit"),
    ("handle(look)", "open"), ("handle(read)", "open"), ("handle(write)", "open"),
    ("desktop(look)", ""), ("desktop(change)", ""), ("devices(read)", ""), ("devices(change)", ""), ("registry(read)", ""), ("registry(change)", ""),
];

/// The same as bits.
static WORDS_OF: LazyLock<[u32; KINDS.len()]> = LazyLock::new(|| KINDS.map(|one| one.1.split_whitespace().fold(0, |all, one| all | Needs::word(one).expect("one of today's words").words)));

impl Needs {
    pub const NOTHING: Needs = Needs { words: 0, bare: 0, kinds: 0 };
    /// All words, whatever the kind.
    pub const ALL: Needs = Needs::bare((1 << WORDS.len()) - 1);
    /// Works with something that somebody else has opened, and nobody can say what that is.
    pub const OPEN: Needs = Needs::bare(1 << 17);
    pub const WAITS: Needs = Needs::bare(1 << 16);
    pub const PROCESS: Needs = Needs::bare(1 << 14);
    pub const THREADS: Needs = Needs::bare(1 << 9);
    /// `files network programs keyboard prints`: whoever may do that may also work with what's open.
    pub const OPENS: Needs = Needs::bare(1 << 6 | 1 << 7 | 1 << 8 | 1 << 12 | 1 << 13);

    const fn bare(words: u32) -> Needs {
        Needs { words, bare: words, kinds: 0 }
    }

    /// None if there's no such word.
    pub fn word(word: &str) -> Option<Needs> {
        WORDS.iter().position(|one| *one == word).map(|at| Needs::bare(1 << at))
    }

    /// One kind, such as `environment(change)`, where a language has had it under these words until now (`process`). None if there's no such kind, if it has no word, or if no language calls it that.
    pub fn kind(kind: &str, today: Needs) -> Option<Needs> {
        let at = KINDS.iter().position(|one| one.0 == kind)?;
        (today.words != 0 && today.words & !WORDS_OF[at] == 0).then_some(Needs { words: today.words, bare: 0, kinds: 1 << at })
    }

    /// The same, for a function of which somebody has already written down which words it needs: then it's those of them that this kind can have. `getrlimit` needs `computer`, and that's its `process(look)`, although
    /// others have `process` for that. None if it's none of them, and then the list knows more.
    pub fn kind_within(kind: &str, today: Needs) -> Option<Needs> {
        let at = KINDS.iter().position(|one| one.0 == kind)?;
        Needs::kind(kind, Needs::bare(today.words & WORDS_OF[at]))
    }

    /// The word that a kind has in every language. None if there are several ones, and then somebody has to say which.
    pub fn only_word_of(kind: &str) -> Option<Needs> {
        KINDS.iter().find(|one| one.0 == kind).and_then(|one| Needs::word(one.1))
    }

    /// Is there such a kind, and no word for it today? Then whoever does that is open.
    pub fn has_no_word(kind: &str) -> bool {
        KINDS.iter().any(|one| *one == (kind, ""))
    }

    pub fn words(self) -> impl Iterator<Item = &'static str> {
        WORDS.iter().enumerate().filter(move |(at, _)| self.words >> at & 1 == 1).map(|(_, word)| *word)
    }

    /// What's known about the kinds, or nothing if nobody has said any. A word without a kind stands there if it's not known which kind that is, be it only for a part of it.
    pub fn kinds(self) -> Vec<&'static str> {
        if self.kinds == 0 {
            return vec![];
        }
        let kinds = (0..KINDS.len()).filter(|at| self.kinds >> at & 1 == 1);
        let said = kinds.clone().fold(0, |all, at| all | WORDS_OF[at]);
        let bare = self.bare | self.words & !said;
        let mut all: Vec<&str> = Needs::bare(bare).words().chain(kinds.map(|at| KINDS[at].0)).collect();
        all.sort_unstable();
        all.dedup(); // `random` is a word and a kind
        all
    }

    /// The same function, and a list says this about it. It may be more, and it knows which kinds that are.
    pub fn and_listed(self, list: Needs) -> Needs {
        Needs { words: self.words | list.words, bare: self.bare & !list.words | list.bare, kinds: self.kinds | list.kinds }
    }

    /// Does it have all of these words?
    pub fn has(self, other: Needs) -> bool {
        self.words & other.words == other.words
    }

    /// Does it have one of these words?
    pub fn meets(self, other: Needs) -> bool {
        self.words & other.words != 0
    }

    /// Without these words, and without all kinds that only belong to them.
    pub fn without(self, other: Needs) -> Needs {
        let words = self.words & !other.words;
        let kinds = (0..KINDS.len()).filter(|at| self.kinds >> at & 1 == 1 && WORDS_OF[*at] & words != 0).fold(0, |all, at| all | 1 << at);
        Needs { words, bare: self.bare & words, kinds }
    }

    /// Only what belongs to these words.
    pub fn within(self, other: Needs) -> Needs {
        self.without(Needs::bare(!other.words))
    }
}

impl BitOr for Needs {
    type Output = Needs;
    fn bitor(self, other: Needs) -> Needs {
        Needs { words: self.words | other.words, bare: self.bare | other.bare, kinds: self.kinds | other.kinds }
    }
}

impl BitOrAssign for Needs {
    fn bitor_assign(&mut self, other: Needs) {
        *self = *self | other;
    }
}

impl fmt::Debug for Needs {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.debug_list().entries(self.words()).entries(self.kinds()).finish()
    }
}

#[test]
fn the_named_bits_are_what_they_say() {
    assert_eq!(["open", "waits", "process", "threads"].map(Needs::word), [Needs::OPEN, Needs::WAITS, Needs::PROCESS, Needs::THREADS].map(Some));
    assert_eq!(Needs::OPENS.words().collect::<Vec<_>>(), ["files", "network", "programs", "keyboard", "prints"]);
}

#[test]
fn kinds_stand_beside_the_words() {
    let word = |one: &str| Needs::word(one).unwrap();
    let change = Needs::kind("environment(change)", word("process")).unwrap();
    assert_eq!((change.words().collect::<Vec<_>>(), change.kinds()), (vec!["process"], vec!["environment(change)"]));
    // Nobody has said of the other one what kind that is, and that has to be seen. Without any kind, there's nothing to show
    assert_eq!((change | word("process")).kinds(), ["environment(change)", "process"]);
    assert_eq!((change | word("files")).kinds(), ["environment(change)", "files"]);
    assert_eq!((word("files") | word("process")).kinds(), Vec::<&str>::new());
    // What goes takes its kinds along, and nothing else
    let read = Needs::kind("files(read)", word("files")).unwrap();
    assert_eq!((change | read).without(word("files")), change);
    assert_eq!((change | read).without(word("files") | word("process")), Needs::NOTHING);
    let both = Needs::kind("folder(change)", word("folder") | word("process")).unwrap();
    assert_eq!(both.without(word("folder")).kinds(), ["folder(change)"]);
    // Only the words decide
    assert!(change.has(word("process")) && word("process").has(change) && change.meets(Needs::PROCESS) && !change.meets(Needs::OPENS));
    // No word that no language has had for it, and no kind that there isn't
    assert_eq!([Needs::kind("environment(change)", word("files")), Needs::kind("files(eat)", word("files")), Needs::kind("files(read)", Needs::NOTHING), Needs::kind("desktop(look)", Needs::OPEN)], [None; 4]);
    assert!(Needs::has_no_word("desktop(look)") && !Needs::has_no_word("files(read)") && !Needs::has_no_word("files(eat)"));
}

#[test]
fn each_kind_is_there_once_and_has_words_that_there_are() {
    for (kind, words) in KINDS {
        assert_eq!(KINDS.iter().filter(|one| one.0 == kind).count(), 1, "{kind}");
        assert!(words.split_whitespace().all(|one| WORDS.contains(&one)), "{kind}: {words}");
    }
    assert!(KINDS.len() <= u128::BITS as usize && WORDS_OF.iter().filter(|one| **one == 0).count() == 6);
}
