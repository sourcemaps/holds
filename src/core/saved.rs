//! What's known from before. A proof stays right as long as nothing has changed that it looked at, and `view` knows what that was. Here is where proofs lie
//! between two calls, and what marks the text of each function.

use super::answer::{verdict_from, verdict_json};
use super::ask::Proof;
use super::check::in_parallel;
use super::form::Unit;
use super::form::SymId;
use super::rules::names_of;
use super::view::View;
use super::look::{Listed, Passing};
use rustc_hash::FxHashMap;
use serde_json::{Value, json};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// If there are more of them than that, the older half goes.
const MOST_BYTES: usize = 32 << 20;

/// One for each function of a unit, and one for each global behind them.
pub struct Marks(pub Vec<Marked>);

pub struct Marked {
    /// Of the text, with all names in it, and with all that `view::Here` gives away about the unit.
    pub mark: u64,
    /// Every name in there, in the order in which they come up.
    pub names: Vec<SymId>,
}

/// Proofs from an earlier call, with everything that has to be the same for them to count.
pub struct Kept {
    /// See `View::noted`.
    pub questions: Vec<u8>,
    pub answers: u64,
    proofs: Value,
}

impl Kept {
    /// `view` has gone through all the questions, so it knows who's meant.
    pub fn proofs(&self, view: &View) -> Option<Vec<Proof>> {
        let one_of = |all: &Value| {
            let answers = all[0].as_array()?.iter().map(|one| Some((one[0].as_u64()? as usize, verdict_from(&one[1])?)));
            let calls = all[1].as_array()?.iter().map(|one| Some((one[0].as_u64()? as u32, view.listed_by(one[1].as_u64()? as u32)?, verdict_from(&one[2])?)));
            let breaks = if all[2].is_null() { None } else { Some(verdict_from(&all[2])?) };
            Some(Proof::new(answers.collect::<Option<_>>()?, calls.collect::<Option<_>>()?, breaks, false))
        };
        self.proofs.as_array()?.iter().map(one_of).collect()
    }
}

fn bytes_of(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.chars().map(|one| Some(one.to_digit(16)? as u8)).collect();
    Some(digits?.chunks_exact(2).map(|one| one[0] << 4 | one[1]).collect())
}

#[derive(Default)]
pub struct Saved {
    file: Option<PathBuf>,
    proofs: Mutex<FxHashMap<u64, Box<str>>>,
    new: Mutex<Vec<u64>>,
    /// When something was written the last time.
    last: Mutex<Option<Instant>>,
    /// By the address of a unit. It can't be used for another one as long as it's in here. The number says in which round it was there the last time.
    units: FxHashMap<usize, (Arc<Unit>, Arc<Marks>, u32)>,
    rounds: u32,
    /// What the search for needs has found out, by project, and in which round that was needed the last time. `None`: it isn't kept.
    searches: FxHashMap<u64, (Option<super::between::Store>, u32)>,
    /// The one that the next questions are about.
    search: Option<u64>,
}

pub fn mark(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// Another program may find something else out, and so may one with another solver.
fn of_this_program() -> u64 {
    mark(std::env::current_exe().into_iter().chain(super::z3::places()).map(|one| (of_file(&one), one)).collect::<Vec<_>>())
}

/// Whoever puts another file there may give it the time of the old one, as `cp -p` does. But nobody can choose when that was.
fn of_file(path: &Path) -> Option<u64> {
    let about = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    let more = { use std::os::unix::fs::MetadataExt; (about.dev(), about.ino(), about.ctime(), about.ctime_nsec()) };
    #[cfg(not(unix))]
    let more = std::fs::read(path).ok()?;
    Some(mark((about.len(), about.modified().ok(), more)))
}

fn of_unit(unit: &Unit) -> Marks {
    // `begins` goes in with what the starts have written, and `outer` has a unit of its own. `steady` and `assumed` are only about needs
    let Unit { symbols, functions, globals, types, files, begins: _, steady: _, assumed: _, globals_stay, shows_unset, raw_addresses, outer: _, unread: _, index: _ } = unit;
    let all = mark((types, files, globals_stay, shows_unset, raw_addresses));
    let mut last = vec![0u32; symbols.len()];
    let mut marked = |number: usize, own: SymId, text: u64, each: &dyn Fn(&mut dyn FnMut(SymId))| {
        let mut names = vec![];
        each(&mut |name| if std::mem::replace(&mut last[name.at()], number as u32 + 1) != number as u32 + 1 { names.push(name) });
        let mark = mark((all, text, unit.name(own), names.iter().map(|one| unit.name(*one)).collect::<Vec<_>>()));
        Marked { mark, names }
    };
    let mut found = Vec::with_capacity(functions.len() + globals.len());
    for one in functions {
        found.push(marked(found.len(), one.symbol, mark(one), &|mut see| names_of(one, &mut see)));
    }
    for one in globals {
        found.push(marked(found.len(), one.symbol, mark(one), &|mut see| one.parts.iter().for_each(|part| super::program::names_in(&part.1, &mut see))));
    }
    Marks(found)
}

/// What language parts keep for a project goes after so many days without a change in there, or if all of them together take more than this.
const MOST_DAYS: u64 = 14;
const MOST_KEPT: u64 = 5 << 30;
/// Somebody may just be working with what's newer than this.
const HOUR: u64 = 3600;

/// How many seconds ago something in there has changed, and how many bytes there are.
fn age_and_size(path: &Path) -> (u64, u64) {
    let Ok(about) = std::fs::symlink_metadata(path) else { return (u64::MAX, 0) };
    // A clock may have gone backwards
    let age = about.modified().map_or(0, |one| one.elapsed().map_or(0, |one| one.as_secs()));
    let inside = std::fs::read_dir(path).into_iter().flatten().flatten().filter(|_| about.is_dir()).map(|one| age_and_size(&one.path()));
    inside.fold((age, about.len()), |all, one| (all.0.min(one.0), all.1.saturating_add(one.1)))
}

/// The projects that have been idle for the longest time go first.
fn tidy(folder: &Path, most: u64) {
    let mut all: Vec<((u64, u64), PathBuf)> = vec![];
    for one in std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|one| one.file_type().is_ok_and(|one| one.is_dir())) {
        let name = one.file_name().to_string_lossy().into_owned();
        if name.split_once('-').is_some_and(|(language, mark)| !language.is_empty() && mark.len() == 16 && mark.bytes().all(|one| one.is_ascii_hexdigit())) {
            all.push((age_and_size(&one.path()), one.path()));
        }
    }
    all.sort();
    let mut sum = 0u64;
    for ((age, size), path) in all {
        sum = sum.saturating_add(size);
        if age > MOST_DAYS * 24 * HOUR || sum > most && age > HOUR {
            sum -= size;
            // At once, or somebody could find half of it
            let away = Passing::new(folder);
            let _ = std::fs::rename(path, away.0.join("old"));
        }
    }
}

impl Saved {
    /// With what earlier calls have left in this folder.
    pub fn open(folder: PathBuf) -> Self {
        let file = folder.join(format!("proofs-{:016x}", of_this_program()));
        let proofs = proofs_of(&file, MOST_BYTES).unwrap_or_else(|| {
            // The first call of this program: what others before it have left is of no use any more
            for one in std::fs::read_dir(&folder).into_iter().flatten().flatten().filter(|one| one.file_name().to_string_lossy().starts_with("proofs-")) {
                let _ = std::fs::remove_file(one.path());
            }
            FxHashMap::default()
        });
        let mark = folder.join("tidied");
        if folder.is_dir() && age_and_size(&mark).0 > HOUR && std::fs::write(mark, "").is_ok() {
            tidy(&folder, MOST_KEPT);
        }
        Saved { file: Some(file), proofs: Mutex::new(proofs), ..Saved::default() }
    }

    /// Looks at all units that are new, and gives one number for all of them together.
    pub fn know(&mut self, units: &[Arc<Unit>]) -> u64 {
        let new: Vec<Arc<Unit>> = units.iter().filter(|one| !self.units.contains_key(&address(one))).cloned().collect();
        let marks = in_parallel(&new, |one| Arc::new(of_unit(one)));
        self.units.extend(std::iter::zip(new, marks).map(|(unit, marks)| (address(&unit), (unit, marks, 0))));
        for one in units {
            self.units.entry(address(one)).and_modify(|one| one.2 = self.rounds);
        }
        mark(units.iter().flat_map(|one| &self.units[&address(one)].1.0).map(|one| one.mark).collect::<Vec<_>>())
    }

    /// From here on it's about this project, whose mark is the same in each call.
    pub fn is_about(&mut self, project: u64) {
        let Some(folder) = self.file.as_ref().and_then(|one| one.parent()) else { return };
        let open = || super::between::Store::open(folder.join(format!("search-{project:016x}")).join("found"));
        self.searches.entry(project).or_insert_with(|| (open(), 0)).1 = self.rounds;
        self.search = Some(project);
    }

    /// The same with other tests than usual, and maybe without one kind of question.
    #[cfg(test)]
    pub fn is_about_with(&mut self, project: u64, tests: super::between::Tests, forgets: Option<super::gate::Ask>) {
        self.is_about(project);
        if let Some(one) = self.searches.remove(&project) {
            self.searches.insert(project, (one.0.map(|store| store.with(tests, forgets)), one.1));
        }
    }

    pub fn search(&self) -> Option<&super::between::Store> {
        self.searches.get(&self.search?)?.0.as_ref()
    }

    /// Everything was looked at once. A unit that nobody has asked about since the last time won't come again.
    pub fn round(&mut self) {
        self.searches.retain(|_, one| one.1 == self.rounds);
        self.units.retain(|_, one| one.2 == self.rounds);
        self.rounds += 1;
        // Somebody may work on one project all day, and most of what was once proven never comes back
        if self.proofs.lock().unwrap().values().map(|one| one.len()).sum::<usize>() > MOST_BYTES {
            self.write();
            let newer = self.file.as_ref().and_then(|one| proofs_of(one, MOST_BYTES)).unwrap_or_default();
            self.proofs = Mutex::new(newer);
        }
    }

    /// The marks of these units, which `know` has seen already.
    pub fn marks(&self, units: &[Arc<Unit>]) -> Vec<Arc<Marks>> {
        units.iter().map(|one| self.units[&address(one)].1.clone()).collect()
    }

    /// What was once found out under this key.
    pub fn proofs(&self, key: u64) -> Option<Kept> {
        let text = self.proofs.lock().unwrap().get(&key)?.clone();
        let mut all: Value = serde_json::from_str(&text).ok()?;
        Some(Kept { questions: bytes_of(all[0].as_str()?)?, answers: u64::from_str_radix(all[1].as_str()?, 16).ok()?, proofs: all[2].take() })
    }

    /// Keeps the proofs of functions that were proven together.
    pub fn keep(&self, view: &View, proofs: &[Proof]) {
        if self.file.is_none() || proofs.iter().any(|one| one.is_partial) {
            return;
        }
        let Some((questions, answers)) = view.noted() else { return };
        let one_of = |proof: &Proof| {
            let answers: Vec<Value> = proof.answers.iter().map(|one| json!([one.0, verdict_json(&one.1)])).collect();
            let calls = proof.calls.iter().map(|one| Some(json!([one.0, view.number_of(one.1)?, verdict_json(&one.2)])));
            Some(json!([answers, calls.collect::<Option<Vec<_>>>()?, proof.breaks.as_ref().map(verdict_json)]))
        };
        let Some(all) = proofs.iter().map(one_of).collect::<Option<Vec<_>>>() else { return };
        let questions: String = questions.iter().map(|one| format!("{one:02x}")).collect();
        let (key, text) = (view.key(), json!([questions, format!("{answers:x}"), all]).to_string());
        self.proofs.lock().unwrap().insert(key, text.into());
        self.new.lock().unwrap().push(key);
        // If this process breaks down, the next one goes on from here
        let mut last = self.last.lock().unwrap();
        if last.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(1) {
            *last = Some(Instant::now());
            self.write();
        }
    }

    /// For the next call. But if the solver is missing, that's to be repaired, and then there's more to find out.
    pub fn write(&self) {
        let mut new = std::mem::take(&mut *self.new.lock().unwrap());
        if super::z3::is_missing() {
            new.clear();
        }
        let Some(file) = self.file.as_ref().filter(|_| !new.is_empty()) else { return };
        let proofs = self.proofs.lock().unwrap();
        let text: String = new.iter().filter_map(|key| Some(line_of(*key, proofs.get(key)?))).collect();
        // If that doesn't work, the next call only takes longer
        let _ = file.parent().map(std::fs::create_dir_all);
        // Whoever has written before may have been killed in the middle of a line
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut one| one.write_all(format!("\n{text}").as_bytes()));
    }
}

/// What earlier calls have written into this file, and if that's too much, only the newer half. `None`: there's no such file.
fn proofs_of(file: &Path, most: usize) -> Option<FxHashMap<u64, Box<str>>> {
    let mut text = std::fs::read(file).ok()?;
    if text.len() > most {
        text.drain(..text.len() - most / 2);
        let _ = file.parent().map(|folder| in_one_piece(folder, file, &text));
    }
    Some(String::from_utf8_lossy(&text).lines().filter_map(proof_in).collect())
}

/// Written somewhere else and then renamed: nobody ever finds half of it, and whoever is reading the old one still has that.
fn in_one_piece(kept: &Path, file: &Path, text: &[u8]) -> std::io::Result<()> {
    let own = Passing::new(kept);
    std::fs::write(own.0.join("new"), text).and_then(|()| std::fs::rename(own.0.join("new"), file))
}

/// Keeps a text for later calls, in a file below `kept`. Its first line says what the rest has to be, because more can happen to a file than that nobody has
/// written the end: the disk is full, the machine goes down, or somebody copies the folder.
pub fn keep_text(kept: &Path, file: &Path, text: &str) -> std::io::Result<()> {
    in_one_piece(kept, file, format!("{:016x}\n{text}", mark(text)).as_bytes())
}

/// `None`: there's none, or it isn't what `keep_text` has written. Then it has to be made again.
pub fn kept_text(file: &Path) -> Option<String> {
    let mut text = std::fs::read_to_string(file).ok()?;
    let (sum, _) = text.split_once('\n').filter(|one| u64::from_str_radix(one.0, 16) == Ok(mark(one.1)))?;
    text.drain(..=sum.len());
    Some(text)
}

/// Half of a line may be there while somebody else is writing, or because the disk is full. And whatever a file has gone through, only a line that's still
/// as it was written counts.
fn line_of(key: u64, proof: &str) -> String {
    format!("{key:016x} {:016x} {proof}\n", mark((key, proof)))
}

fn proof_in(line: &str) -> Option<(u64, Box<str>)> {
    let (key, rest) = line.split_once(' ')?;
    let (sum, proof) = rest.split_once(' ')?;
    let key = u64::from_str_radix(key, 16).ok()?;
    (u64::from_str_radix(sum, 16).ok()? == mark((key, proof))).then(|| (key, proof.into()))
}

fn address(one: &Arc<Unit>) -> usize {
    Arc::as_ptr(one) as usize
}

/// Which function of the project is it, whatever else has changed?
pub fn name_of(one: &Listed) -> u64 {
    mark((&one.file, &one.name)).max(1)
}

#[test]
fn a_kept_text_counts_only_if_it_is_whole() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let file = top.0.join("text");
    for text in ["", "one\ntwo\n", "one"] {
        keep_text(&top.0, &file, text).unwrap();
        assert_eq!(kept_text(&file).as_deref(), Some(text));
        let whole = std::fs::read(&file).unwrap();
        for at in 0..whole.len() {
            std::fs::write(&file, &whole[..at]).unwrap();
            assert_eq!(kept_text(&file), None, "{at} of {text:?}");
            std::fs::write(&file, [&whole[..at], &vec![0; whole.len() - at]].concat()).unwrap();
            assert_eq!(kept_text(&file), None, "nothing from {at} on in {text:?}");
        }
    }
    assert_eq!(kept_text(&top.0.join("nothing")), None);
}

#[test]
fn the_newer_proofs_stay() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let file = top.0.join("proofs");
    assert!(proofs_of(&file, 1000).is_none());
    let text: String = (0..100).map(|one| line_of(one, "[1, 2, 3]")).collect();
    std::fs::write(&file, &text).unwrap();
    assert_eq!(proofs_of(&file, text.len()).unwrap().len(), 100);
    let mut newer: Vec<u64> = proofs_of(&file, text.len() - 1).unwrap().into_keys().collect();
    newer.sort_unstable();
    assert!(newer == (100 - newer.len() as u64..100).collect::<Vec<_>>() && (48..=50).contains(&newer.len()), "{newer:?}");
    // And that's also what the next one finds
    assert_eq!(proofs_of(&file, text.len()).unwrap().len(), newer.len());
}

/// Somebody may work on one project all day.
#[test]
fn a_long_serve_doesnt_keep_it_all() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let mut saved = Saved { file: Some(top.0.join("proofs")), ..Saved::default() };
    for one in 0..9 {
        saved.proofs.lock().unwrap().insert(one, format!("[{}]", "1, ".repeat(MOST_BYTES / 24)).into());
        saved.new.lock().unwrap().push(one);
        saved.round();
    }
    let left = saved.proofs.lock().unwrap();
    assert!(left.contains_key(&8) && !left.contains_key(&0) && left.values().map(|one| one.len()).sum::<usize>() <= MOST_BYTES, "{}", left.len());
}

#[test]
fn the_oldest_goes_if_there_is_too_much() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let make = |name: &str, hours: u64| {
        std::fs::create_dir_all(top.0.join(name).join("in")).unwrap();
        std::fs::write(top.0.join(name).join("in/file"), [0; 100_000]).unwrap();
        for one in ["in/file", "in", ""] {
            std::fs::File::open(top.0.join(name).join(one)).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(hours * HOUR)).unwrap();
        }
    };
    // Two of them have room enough. What's new stays in any case, and so does what isn't a project
    for (at, hours) in [0, 0, 0, 2, 3].into_iter().enumerate() {
        make(&format!("c-000000000000000{at}"), hours);
    }
    make("other", 2000);
    let left = || (0..5).filter(|at| top.0.join(format!("c-000000000000000{at}/in/file")).exists()).collect::<Vec<_>>();
    tidy(&top.0, 450_000);
    assert_eq!(left(), [0, 1, 2, 3]);
    tidy(&top.0, 250_000);
    assert_eq!(left(), [0, 1, 2]);
    make("c-0000000000000004", 24 * MOST_DAYS + 1);
    tidy(&top.0, u64::MAX);
    assert_eq!(left(), [0, 1, 2]);
    assert!(top.0.join("other/in/file").exists());
}
