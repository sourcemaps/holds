//! What the search for needs has found out about a circle of functions stays for the next run, together with all that it has asked for meanwhile (`gate.rs`). The next run asks the same questions once more. If every
//! answer has the same mark, what came out then is what would come out now.
//!
//! **Why nobody lists here what an answer depends on:** each list of that kind has had a gap so far, and the answer after it was a wrong `kept`. Here the search itself says what it has looked at, and what it
//! hasn't found as well. What's left is what it goes by without asking: this program itself, its switches, and the limits, which stand in the program. All of that is in `head`.
//!
//! **And still nobody takes its word for it.** In each run, one of 64 that could be taken over is searched anew all the same. If anything else comes out, everything that's kept goes, the search begins again without it, and it
//! says so. `HOLDS_KEPT=all` does that with each of them, for tests, `HOLDS_KEPT=trusted` with none, and `HOLDS_KEPT=none` keeps nothing.
//!
//! What a function needs, what's open and what's taken for granted isn't in here: that gets worked out in each run, from what the circles do.

use super::effects::{Arg, Args, By, Call, Effects, Held, Told, Turns};
use super::form::Kind;
use super::gate::{ASKS, Ask, Asks, Gate, Ids, Name, Question};
use super::look::Passing;
use super::mark::{Mark, Marking, mark};
use super::program::Fun;
use super::rooms::{How, Lies, Piece, Room};
use super::values::{Atom, Off};
use rustc_hash::FxHashMap;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};

/// So many of those with the same key stay: whoever goes back to another branch, or asks about one file after the whole project, still finds the old one.
const MOST_VERSIONS: usize = 2;
/// Whatever nobody has needed in so many runs that have found out something new goes.
const MOST_IDLE: u32 = 20;
/// With more bytes than that, the older half goes.
const MOST_BYTES: usize = 256 << 20;
/// One of so many gets searched anew although it could be taken over.
const DICE: u64 = 64;

/// Which of those that could be taken over are searched anew all the same?
#[derive(Clone, Copy, PartialEq)]
pub enum Tests {
    Never,
    Some,
    All,
}

/// `None`: nothing gets kept.
static TESTS: LazyLock<Option<Tests>> = LazyLock::new(|| match std::env::var("HOLDS_KEPT").as_deref() {
    Ok("none") => None,
    Ok("all") => Some(Tests::All),
    // Only for tests that count
    Ok("trusted") => Some(Tests::Never),
    Ok(_) | Err(_) => Some(Tests::Some),
});

/// `HOLDS_KEPT_SAYS=1` names each circle that's searched although something is known about it, and the first question that has another answer now.
pub fn says() -> bool {
    static SAYS: LazyLock<bool> = LazyLock::new(|| std::env::var_os("HOLDS_KEPT_SAYS").is_some());
    *SAYS
}

/// What the search goes by without asking for it: this program, with its limits, and each switch. Of those, only the ones that are known to change no answer are left out, so a new one counts until somebody has thought about it.
fn head() -> Mark {
    const HARMLESS: [&str; 8] = ["HOLDS_CACHE", "HOLDS_TIMES", "HOLDS_TIMES_MORE", "HOLDS_KEPT", "HOLDS_KEPT_SAYS", "HOLDS_Z3", "HOLDS_MEMORY", "HOLDS_WHY"];
    let mut switches: Vec<_> = std::env::vars_os().filter(|one| one.0.to_string_lossy().starts_with("HOLDS_") && !HARMLESS.iter().any(|known| one.0 == *known)).collect();
    switches.sort();
    mark((1, of_this_program(), switches))
}

/// What's in this program, and not its name or its time: somebody may put another one there while this one runs. `None`: nobody can say that, and then nothing is kept.
fn of_this_program() -> Option<Mark> {
    static THIS: LazyLock<Option<Mark>> = LazyLock::new(|| {
        // On Linux, that's the one that runs, also if its file is gone by now
        let itself = Path::new("/proc/self/exe");
        let program = if itself.exists() { itself.into() } else { std::env::current_exe().ok()? };
        let mut marking = Marking::default();
        marking.write(&std::fs::read(program).ok()?);
        Some(marking.mark())
    });
    *THIS
}

/// A piece of something that several have.
#[derive(Clone)]
pub struct Slice {
    all: Arc<Vec<u8>>,
    from: usize,
    to: usize,
}

impl From<Vec<u8>> for Slice {
    fn from(all: Vec<u8>) -> Self {
        Slice { from: 0, to: all.len(), all: Arc::new(all) }
    }
}

impl std::ops::Deref for Slice {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.all[self.from..self.to]
    }
}

impl Slice {
    fn part(&self, from: usize, many: usize) -> Slice {
        Slice { all: self.all.clone(), from: self.from + from, to: self.from + from + many }
    }
}

/// What was found out about one circle.
#[derive(Clone)]
struct Entry {
    /// The places of the questions in `Store::questions`, in order, each as the distance to the one before.
    asked: Slice,
    /// What came out: see `Kept`.
    found: Slice,
    /// The round in which somebody has needed it the last time.
    last: Arc<AtomicU32>,
}

/// Each question stands in there once: a few functions of the library get asked about by thousands of others.
#[derive(Default)]
struct Questions {
    all: Vec<Question>,
    at: FxHashMap<Question, u32>,
}

/// What earlier runs have left for one project.
pub struct Store {
    file: PathBuf,
    questions: Mutex<Questions>,
    entries: RwLock<FxHashMap<Mark, Vec<Entry>>>,
    /// Counts the runs that have found out something new.
    round: AtomicU32,
    /// The dice fall differently each time.
    seed: u64,
    is_new: AtomicBool,
    tests: Tests,
    /// Only to see whether the tests notice it: questions of this kind don't get written down.
    #[cfg(test)]
    forgets: Option<Ask>,
    /// Something kept wasn't what comes out now.
    is_wrong: AtomicBool,
    counts: Counts,
}

#[derive(Default)]
struct Counts {
    same: AtomicUsize,
    new: AtomicUsize,
    changed: AtomicUsize,
    lost: AtomicUsize,
    tested: AtomicUsize,
}

fn count(one: &AtomicUsize) {
    one.fetch_add(1, Ordering::Relaxed);
}

impl Store {
    /// `None`: nothing gets kept in this run.
    pub fn open(file: PathBuf) -> Option<Store> {
        let tests = (*TESTS)?;
        let _timed = crate::times::Timed::new(|| "reads what earlier searches have found out".into());
        of_this_program()?;
        let (questions, entries, round) = std::fs::read(&file).ok().and_then(read).unwrap_or_default();
        let at = questions.iter().copied().zip(0..).collect();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |one| one.as_nanos() as u64);
        Some(Store { file, questions: Mutex::new(Questions { all: questions, at }), entries: RwLock::new(entries), round: AtomicU32::new(round + 1), seed, is_new: AtomicBool::new(false), tests, is_wrong: AtomicBool::new(false), counts: Counts::default(),
            // Nobody gets a program that can do that
            #[cfg(test)]
            forgets: std::env::var("HOLDS_KEPT_FORGETS").ok().map(|name| ASKS.into_iter().find(|one| format!("{one:?}") == name).expect("HOLDS_KEPT_FORGETS names no kind of question")),
        })
    }

    #[cfg(test)]
    pub fn with(self, tests: Tests, forgets: Option<Ask>) -> Store {
        Store { tests, forgets, ..self }
    }

    #[cfg(test)]
    pub fn forgets(&self, ask: Ask) -> bool {
        self.forgets == Some(ask)
    }

    #[cfg(not(test))]
    pub fn forgets(&self, _: Ask) -> bool {
        false
    }

    /// How many circles are in there, and how many of them this run has taken over or found out. Only until `write`.
    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.entries.read().unwrap().values().map(Vec::len).sum()
    }

    /// Was something in there wrong, or has it broken down over it? Then nothing in there counts any more.
    pub fn was_wrong(&self, is_broken: bool) -> bool {
        let is_wrong = self.is_wrong.swap(false, Ordering::Relaxed) || is_broken;
        if is_wrong {
            self.entries.write().unwrap().clear();
            *self.questions.lock().unwrap() = Questions::default();
            let _ = std::fs::remove_file(&self.file);
            self.is_new.store(false, Ordering::Relaxed);
        }
        is_wrong
    }

    fn put(&self, key: Mark, asked: &[Question], found: Vec<u8>) {
        let mut places: Vec<u32> = {
            let mut questions = self.questions.lock().unwrap();
            let Questions { all, at } = &mut *questions;
            asked.iter().map(|one| *at.entry(*one).or_insert_with(|| { all.push(*one); all.len() as u32 - 1 })).collect()
        };
        places.sort_unstable();
        let entry = Entry { asked: packed(places.into_iter()).into(), found: found.into(), last: Arc::new(self.round.load(Ordering::Relaxed).into()) };
        let mut entries = self.entries.write().unwrap();
        let all = entries.entry(key).or_default();
        if all.iter().any(|one| one.asked[..] == entry.asked[..] && one.found[..] == entry.found[..]) {
            return; // searched anew by dice
        }
        all.retain(|one| one.asked[..] != entry.asked[..]);
        all.insert(0, entry);
        all.truncate(MOST_VERSIONS);
        self.is_new.store(true, Ordering::Relaxed);
    }

    /// For the next run. If that doesn't work, it only takes longer.
    pub fn write(&self) {
        let Counts { same, new, changed, lost, tested } = &self.counts;
        let [same, new, changed, lost, tested] = [same, new, changed, lost, tested].map(|one| one.swap(0, Ordering::Relaxed));
        if std::env::var_os("HOLDS_TIMES").is_some() {
            eprintln!("  kept from before: {same} circles are still right ({tested} of them searched anew all the same), {changed} aren't, {new} are new, {lost} can't be kept");
        }
        if !self.is_new.swap(false, Ordering::Relaxed) {
            return;
        }
        let round = self.round.fetch_add(1, Ordering::Relaxed);
        let mut entries = self.entries.write().unwrap();
        let idle = |one: &Entry| round.saturating_sub(one.last.load(Ordering::Relaxed));
        let size = |one: &Entry| one.asked.len() + one.found.len() + 24;
        let mut ages: Vec<(u32, usize)> = entries.values().flatten().map(|one| (idle(one), size(one))).collect();
        ages.sort_unstable();
        let (mut sum, mut most) = (0, MOST_IDLE);
        for (age, size) in ages {
            sum += size;
            if sum > MOST_BYTES {
                most = most.min(age.saturating_sub(1));
            }
        }
        entries.retain(|_, all| {
            all.retain(|one| idle(one) <= most);
            !all.is_empty()
        });
        let text = written_out(&self.questions.lock().unwrap().all, &entries, round);
        drop(entries);
        let Some(folder) = self.file.parent() else { return };
        // Nobody ever finds half of it, and whoever is reading the old one still has that
        let own = Passing::new(folder);
        let _ = std::fs::write(own.0.join("new"), text).and_then(|()| std::fs::rename(own.0.join("new"), &self.file));
    }
}

fn packed(places: impl Iterator<Item = u32>) -> Vec<u8> {
    let (mut out, mut last) = (vec![], 0);
    for one in places {
        number(&mut out, (one - last).into());
        last = one;
    }
    out
}

fn unpacked(text: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let (mut from, mut last) = (In { text, at: 0 }, 0);
    std::iter::from_fn(move || {
        last += from.number()? as u32;
        Some(last)
    })
}

/// Only the questions that somebody still needs, with new places.
fn written_out(questions: &[Question], entries: &FxHashMap<Mark, Vec<Entry>>, round: u32) -> Vec<u8> {
    let mut places = vec![u32::MAX; questions.len()];
    entries.values().flatten().for_each(|one| unpacked(&one.asked).for_each(|at| places[at as usize] = 0));
    let used: Vec<&Question> = questions.iter().zip(&mut places).filter(|one| *one.1 == 0).zip(0..).map(|((question, place), at)| { *place = at; question }).collect();
    let mut out = vec![0; 32];
    number(&mut out, round.into());
    number(&mut out, used.len() as u64);
    for (ask, id, answer) in used {
        out.push(*ask as u8);
        out.extend(id.to_le_bytes());
        out.extend(answer.to_le_bytes());
    }
    for (key, all) in entries {
        for one in all.iter().rev() {
            out.extend(key.to_le_bytes());
            number(&mut out, one.last.load(Ordering::Relaxed).into());
            let asked = packed(unpacked(&one.asked).map(|at| places[at as usize]));
            for part in [&asked[..], &one.found[..]] {
                number(&mut out, part.len() as u64);
                out.extend(part);
            }
        }
    }
    let sum = mark(&out[32..]);
    out[..16].copy_from_slice(&mark((head(), sum)).to_le_bytes());
    out[16..32].copy_from_slice(&sum.to_le_bytes());
    out
}

type Read = (Vec<Question>, FxHashMap<Mark, Vec<Entry>>, u32);

/// `None`: another program has written it, or one with other switches, or it isn't whole.
fn read(text: Vec<u8>) -> Option<Read> {
    let mut from = In { text: &text, at: 0 };
    let (begin, sum) = (from.mark()?, from.mark()?);
    if begin != mark((head(), sum)) || sum != mark(&text[32..]) {
        return None;
    }
    let all = Slice::from(text);
    let mut from = In { text: &all, at: 32 };
    let round = from.number()? as u32;
    let questions: Vec<Question> = (0..from.number()?).map(|_| Some((*ASKS.get(from.byte()? as usize)?, from.mark()?, from.mark()?))).collect::<Option<_>>()?;
    let mut entries: FxHashMap<Mark, Vec<Entry>> = FxHashMap::default();
    while from.at < all.len() {
        let (key, last) = (from.mark()?, from.number()? as u32);
        let mut part = || {
            let many = from.number()? as usize;
            let at = from.at;
            from.bytes(many).map(|_| all.part(at, many))
        };
        let (asked, found) = (part()?, part()?);
        entries.entry(key).or_default().insert(0, Entry { asked, found, last: Arc::new(last.into()) });
    }
    Some((questions, entries, round))
}

/// What one of the two ways of the search takes over from before.
pub struct Old<'a> {
    pub store: &'a Store,
    /// Those that were there when this way began.
    questions: Vec<Question>,
    /// Is the answer still the same? 0: nobody has asked yet. 1: yes. 2: no.
    asked: Vec<AtomicU8>,
}

/// What was found out about a circle, for each of its members in order.
pub struct Kept {
    pub is_open: bool,
    pub verdicts: Vec<u8>,
    /// What each of them does, with its mark. Nothing if it's open.
    pub results: Vec<(Mark, Slice)>,
    /// It has to be searched anew all the same, and this has to come out.
    test: Option<Slice>,
}

impl Kept {
    pub fn is_test(&self) -> bool {
        self.test.is_some()
    }

    fn read(all: &Slice, members: usize) -> Option<Kept> {
        let mut from = In { text: all, at: 0 };
        let is_open = from.byte()? != 0;
        let verdicts = from.bytes(members)?.to_vec();
        let mut results = vec![];
        for _ in 0..if is_open { 0 } else { members } {
            let (mark, many) = (from.mark()?, from.number()? as usize);
            results.push((mark, all.part(from.at, many)));
            from.bytes(many)?;
        }
        (from.at == all.len()).then_some(Kept { is_open, verdicts, results, test: None })
    }
}

impl<'a> Old<'a> {
    pub fn new(store: &'a Store) -> Self {
        let questions = store.questions.lock().unwrap().all.clone();
        Old { store, asked: questions.iter().map(|_| AtomicU8::new(0)).collect(), questions }
    }

    fn is_same(&self, at: u32, asks: &Asks) -> bool {
        // Somebody has only asked it in this run
        let (Some(state), Some((ask, id, answer))) = (self.asked.get(at as usize), self.questions.get(at as usize)) else { return false };
        match state.load(Ordering::Relaxed) {
            0 => {}
            known => return known == 1,
        }
        let Some((now, is_settled)) = asks.gate.now(*ask, *id, asks.known, asks.words) else { return false };
        if is_settled {
            state.store(if now == *answer { 1 } else { 2 }, Ordering::Relaxed);
        }
        now == *answer
    }

    fn key(gate: &Gate, members: &[Fun], is_circle: bool) -> Mark {
        // The order in which a circle is gone through can matter, so it's part of it
        mark((gate.is_second, is_circle, gate.flags, members.iter().map(|one| gate.ids.fun(*one)).collect::<Vec<_>>()))
    }

    /// Has somebody found this out before, and do all questions still have the same answers?
    pub fn kept(&self, asks: &Asks, members: &[Fun], is_circle: bool) -> Option<Kept> {
        let key = Self::key(asks.gate, members, is_circle);
        let versions = self.store.entries.read().unwrap().get(&key).cloned().unwrap_or_default();
        let Some(one) = versions.iter().find(|one| unpacked(&one.asked).all(|at| self.is_same(at, asks))) else {
            count(if versions.is_empty() { &self.store.counts.new } else { &self.store.counts.changed });
            if says() {
                let why = versions.first().and_then(|one| unpacked(&one.asked).find(|at| !self.is_same(*at, asks))).and_then(|at| self.questions.get(at as usize));
                let why = why.map_or("nothing known".into(), |one| format!("{:?} of {}", one.0, asks.gate.shown_id(one.0, one.1)));
                eprintln!("ANEW: {} {}: {why}", if asks.gate.is_second { "by code" } else { "by words" }, asks.shown_fun(members[0]));
            }
            return None;
        };
        let mut kept = Kept::read(&one.found, members.len())?;
        count(&self.store.counts.same);
        one.last.store(self.store.round.load(Ordering::Relaxed), Ordering::Relaxed);
        if self.store.tests == Tests::All || self.store.tests == Tests::Some && (mark((key, self.store.seed, self.store.round.load(Ordering::Relaxed))) as u64).is_multiple_of(DICE) {
            count(&self.store.counts.tested);
            kept.test = Some(one.found.clone());
        }
        Some(kept)
    }

    /// Somebody has found it out just now. `old`: what was known about it, if that gets tested.
    pub fn keep(&self, asks: &Asks, members: &[Fun], is_circle: bool, is_open: bool, verdicts: &[u8], old: Option<Kept>) {
        let asked = asks.end();
        let mut found = vec![is_open as u8];
        found.extend(verdicts);
        for one in members.iter().filter(|_| !is_open) {
            let Some((mark, text)) = asks.known.written(*one) else { return count(&self.store.counts.lost) };
            found.extend(mark.to_le_bytes());
            number(&mut found, text.len() as u64);
            found.extend(&*text);
        }
        if let Some(test) = old.and_then(|one| one.test)
            && test[..] != found[..]
        {
            self.store.is_wrong.store(true, Ordering::Relaxed);
            eprintln!("holds: what was kept about `{}` from an earlier run isn't what comes out now. That's a fault of this program. Everything that was kept goes, and it begins again without it", asks.shown_fun(members[0]));
        }
        match asked {
            Some(asked) => self.store.put(Self::key(asks.gate, members, is_circle), &asked, found),
            None => count(&self.store.counts.lost),
        }
    }
}

// ---- what a function does, in bytes ----

fn number(out: &mut Vec<u8>, mut one: u64) {
    while one >= 128 {
        out.push(one as u8 | 128);
        one >>= 7;
    }
    out.push(one as u8);
}

struct In<'t> {
    text: &'t [u8],
    at: usize,
}

impl<'t> In<'t> {
    fn bytes(&mut self, many: usize) -> Option<&'t [u8]> {
        let found = self.text.get(self.at..self.at.checked_add(many)?)?;
        self.at += many;
        Some(found)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    fn mark(&mut self) -> Option<Mark> {
        Some(Mark::from_le_bytes(self.bytes(16)?.try_into().ok()?))
    }

    fn number(&mut self) -> Option<u64> {
        let (mut one, mut by) = (0, 0);
        while by < 64 {
            let next = self.byte()?;
            one |= ((next & 127) as u64) << by;
            if next < 128 {
                return Some(one);
            }
            by += 7;
        }
        None
    }
}

/// Something that can be written and read again. `None`: that's no such thing, or something in there isn't in the program any more.
trait Bytes: Sized {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids);
    fn take(from: &mut In, ids: &Ids) -> Option<Self>;
}

/// What a function does, for a later run.
pub fn written(one: &Effects, ids: &Ids) -> Slice {
    let mut out = vec![];
    one.put(&mut out, ids);
    Slice::from(out)
}

pub fn taken(text: &[u8], ids: &Ids) -> Option<Effects> {
    let mut from = In { text, at: 0 };
    Effects::take(&mut from, ids).filter(|_| from.at == text.len())
}

macro_rules! numbers {
    ($($one:ty),*) => { $(impl Bytes for $one {
        fn put(&self, out: &mut Vec<u8>, _: &Ids) { number(out, *self as u64) }
        fn take(from: &mut In, _: &Ids) -> Option<Self> { from.number()?.try_into().ok() }
    })* };
}
numbers!(u8, u16, u32, u64);

impl Bytes for bool {
    fn put(&self, out: &mut Vec<u8>, _: &Ids) { out.push(*self as u8) }
    fn take(from: &mut In, _: &Ids) -> Option<Self> { Some(from.byte()? != 0) }
}

impl<T: Bytes> Bytes for Vec<T> {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        number(out, self.len() as u64);
        self.iter().for_each(|one| one.put(out, ids));
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { (0..from.number()?).map(|_| T::take(from, ids)).collect() }
}

impl<T: Bytes> Bytes for Option<T> {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        self.is_some().put(out, ids);
        self.iter().for_each(|one| one.put(out, ids));
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { if bool::take(from, ids)? { Some(Some(T::take(from, ids)?)) } else { Some(None) } }
}

impl<A: Bytes, B: Bytes> Bytes for (A, B) {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) { self.0.put(out, ids); self.1.put(out, ids) }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { Some((A::take(from, ids)?, B::take(from, ids)?)) }
}

impl<A: Bytes, B: Bytes, C: Bytes> Bytes for (A, B, C) {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) { self.0.put(out, ids); self.1.put(out, ids); self.2.put(out, ids) }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { Some((A::take(from, ids)?, B::take(from, ids)?, C::take(from, ids)?)) }
}

/// All fields of a struct, one after the other. Whoever adds one and forgets it here gets an error from the compiler.
macro_rules! fields {
    ($one:ident { $($field:ident),* }) => { impl Bytes for $one {
        fn put(&self, out: &mut Vec<u8>, ids: &Ids) { let $one { $($field),* } = self; $($field.put(out, ids);)* }
        fn take(from: &mut In, ids: &Ids) -> Option<Self> { $(let $field = Bytes::take(from, ids)?;)* Some($one { $($field),* }) }
    } };
}
fields!(Effects { atoms, sets, rooms, pieces, calls, gives, throws, turns, shown, indexes, questions, is_twice, is_late, is_by_words });
fields!(Told { room, pieces, back, crash, ever, is_local, is_taken });
fields!(Turns { back, crash, ever });
fields!(Atom { room, off });
fields!(Piece { at, size, lies, fits, is_head, is_torn });
fields!(Call { who, args, kind, by, is_later, mark });
fields!(Arg { held, kind, exact });
fields!(How { is_late, is_number, is_head });

impl Bytes for Off {
    fn put(&self, out: &mut Vec<u8>, _: &Ids) { out.extend(self.raw()) }
    fn take(from: &mut In, _: &Ids) -> Option<Self> { Some(Off::of_raw(from.bytes(8)?.try_into().ok()?)) }
}

impl Bytes for By {
    fn put(&self, out: &mut Vec<u8>, _: &Ids) { out.push(*self as u8) }
    fn take(from: &mut In, _: &Ids) -> Option<Self> { [By::Ours, By::Library, By::Outsider, By::Typed].get(from.byte()? as usize).copied() }
}

impl Bytes for Held {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        match self {
            Held::One(one) => (0u8, *one).put(out, ids),
            Held::Many(all) => { out.push(1); all.put(out, ids) }
        }
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { Some(match from.byte()? { 0 => Held::One(u32::take(from, ids)?), 1 => Held::Many(Vec::take(from, ids)?), _ => return None }) }
}

impl Bytes for Args {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        match self {
            Args::Each(all) => { out.push(0); all.put(out, ids) }
            Args::All(one) => (1u8, *one).put(out, ids),
        }
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> { Some(match from.byte()? { 0 => Args::Each(Vec::take(from, ids)?), 1 => Args::All(u32::take(from, ids)?), _ => return None }) }
}

impl Bytes for Kind {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        match self {
            Kind::Nothing => out.push(0),
            Kind::Num(bits) => (1u8, *bits).put(out, ids),
            Kind::Float(bits) => (2u8, *bits).put(out, ids),
            Kind::Address => out.push(3),
            Kind::Many(all, size) => { out.push(4); (all.to_vec(), *size).put(out, ids) }
        }
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> {
        Some(match from.byte()? {
            0 => Kind::Nothing,
            1 => Kind::Num(u8::take(from, ids)?),
            2 => Kind::Float(u8::take(from, ids)?),
            3 => Kind::Address,
            4 => { let (all, size): (Vec<(u64, Kind)>, u64) = Bytes::take(from, ids)?; Kind::Many(all.into(), size) }
            _ => return None,
        })
    }
}

impl Bytes for Lies {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        match self {
            Lies::Value(one) => (0u8, *one).put(out, ids),
            Lies::Typed(one) => (1u8, *one).put(out, ids),
            Lies::Bytes(room, off, is_late) => { out.push(2); (*room, *off, *is_late).put(out, ids) }
        }
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> {
        Some(match from.byte()? {
            0 => Lies::Value(u32::take(from, ids)?),
            1 => Lies::Typed(u32::take(from, ids)?),
            2 => { let (room, off, is_late) = Bytes::take(from, ids)?; Lies::Bytes(room, off, is_late) }
            _ => return None,
        })
    }
}

impl Bytes for Room {
    fn put(&self, out: &mut Vec<u8>, ids: &Ids) {
        match *self {
            Room::World => out.push(0),
            Room::Numbers => out.push(1),
            Room::Steady => out.push(2),
            Room::Anywhere => out.push(3),
            Room::Code(fun, is_table) => { out.push(4); out.extend(ids.fun(fun).to_le_bytes()); is_table.put(out, ids) }
            Room::Name(name, is_table) => { out.push(5); out.extend(name.0.to_le_bytes()); is_table.put(out, ids) }
            Room::Constant(one) => { out.push(6); out.extend(ids.glob(one).to_le_bytes()) }
            Room::Own(step) => (7u8, step).put(out, ids),
            Room::Made(way, which) => { out.push(8); way.put(out, ids); out.extend(which.to_le_bytes()) }
            Room::In(slot) => (9u8, slot).put(out, ids),
            Room::Behind(from, off, how) => { out.push(10); (from, off, how).put(out, ids) }
            Room::Each(from, off) => { out.push(11); (from, off).put(out, ids) }
            Room::Far(from) => (12u8, from).put(out, ids),
            Room::Answer(way, part) => { out.push(13); (way, part).put(out, ids) }
            Room::Thrown(way) => (14u8, way).put(out, ids),
            Room::Theirs => out.push(15),
            Room::Apart(a, b) => { out.push(16); (a, b).put(out, ids) }
        }
    }
    fn take(from: &mut In, ids: &Ids) -> Option<Self> {
        Some(match from.byte()? {
            0 => Room::World,
            1 => Room::Numbers,
            2 => Room::Steady,
            3 => Room::Anywhere,
            4 => Room::Code(ids.has_fun(from.mark()?)?, bool::take(from, ids)?),
            5 => Room::Name(Some(Name(u64::from_le_bytes(from.bytes(8)?.try_into().ok()?))).filter(|one| ids.has_name(*one))?, bool::take(from, ids)?),
            6 => Room::Constant(ids.has_glob(from.mark()?)?),
            7 => Room::Own(u32::take(from, ids)?),
            8 => Room::Made(u32::take(from, ids)?, u64::from_le_bytes(from.bytes(8)?.try_into().ok()?)),
            9 => Room::In(u32::take(from, ids)?),
            10 => { let (one, off, how) = Bytes::take(from, ids)?; Room::Behind(one, off, how) }
            11 => { let (one, off) = Bytes::take(from, ids)?; Room::Each(one, off) }
            12 => Room::Far(u32::take(from, ids)?),
            13 => { let (way, part) = Bytes::take(from, ids)?; Room::Answer(way, part) }
            14 => Room::Thrown(u32::take(from, ids)?),
            15 => Room::Theirs,
            16 => { let (a, b) = Bytes::take(from, ids)?; Room::Apart(a, b) }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(at: &Passing) -> Store {
        Store::open(at.0.join("found")).unwrap()
    }

    fn one(number: u128) -> Vec<Question> {
        vec![(Ask::Body, number, 7), (Ask::Result, 1, 1), (Ask::Outside, number, 0)]
    }

    /// What's read is what was written, and a file that isn't whole, or is another program's, counts as none.
    #[test]
    fn what_was_written_comes_back_or_nothing() {
        let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let first = store(&top);
        (0..50u128).for_each(|at| first.put(at, &one(at), vec![at as u8; at as usize]));
        first.write();
        let again = store(&top);
        let (all, questions) = (again.entries.read().unwrap(), again.questions.lock().unwrap());
        assert!(all.len() == 50 && questions.all.len() == 101);
        for at in 0..50u128 {
            let asked: Vec<Question> = unpacked(&all[&at][0].asked).map(|one| questions.all[one as usize]).collect();
            let (mut asked, mut right) = (asked, one(at));
            asked.sort_by_key(|one| (one.0 as u8, one.1));
            right.sort_by_key(|one| (one.0 as u8, one.1));
            assert!(asked == right && all[&at][0].found[..] == vec![at as u8; at as usize]);
        }
        let whole = std::fs::read(top.0.join("found")).unwrap();
        assert!(read(whole.clone()).is_some());
        for at in (0..whole.len()).step_by(7) {
            assert!(read(whole[..at].to_vec()).is_none(), "only {at} bytes of it");
            let mut other = whole.clone();
            other[at] ^= 1;
            assert!(read(other).is_none(), "another byte {at}");
        }
    }

    /// Two versions stay, and the newest comes first. What nobody has needed for long goes.
    #[test]
    fn old_ones_go() {
        let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let many = |store: &Store| store.entries.read().unwrap().values().map(|one| one.len()).collect::<Vec<_>>();
        let all = store(&top);
        (0..3u128).for_each(|at| all.put(9, &one(at), vec![at as u8]));
        assert!(many(&all) == [2] && all.entries.read().unwrap()[&9][0].found[..] == [2]);
        for round in 0..MOST_IDLE + 2 {
            all.put(10, &one(round.into()), vec![]);
            all.write();
        }
        assert!(!all.entries.read().unwrap().contains_key(&9) && !store(&top).entries.read().unwrap().contains_key(&9));
    }
}
