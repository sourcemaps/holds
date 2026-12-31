//! What's known from before. A proof stays right as long as nothing has changed that it looked at: the function with its lines, everything that
//! it leads to, and what the library does. All of that goes into one number, and under that number the proof is kept, also for the next call.

use super::answer::{verdict_from, verdict_json};
use super::ask::Proof;
use super::check::in_parallel;
use super::form::Unit;
use super::needs::Found;
use super::program::{Fun, Program, Target};
use super::rules::{Book, Places, Test, names_of};
use super::words::Needs;
use crate::lang::{Listed, Look, Passing};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::{Value, json};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MOST_BYTES: u64 = 32 << 20;

/// One number for each function and each global of a unit.
struct Marks {
    functions: Vec<u64>,
    globals: Vec<u64>,
}

#[derive(Default)]
pub struct Saved {
    file: Option<PathBuf>,
    proofs: Mutex<FxHashMap<u64, Box<str>>>,
    new: Mutex<Vec<u64>>,
    /// When something was written the last time.
    last: Mutex<Option<Instant>>,
    /// By the address of a unit. It can't be used for another one as long as it's in here.
    units: FxHashMap<usize, (Arc<Unit>, Arc<Marks>)>,
}

fn mark(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// Another program may find something else out, and so may one with another solver.
fn of_this_program() -> u64 {
    let files = [std::env::current_exe().ok(), super::z3::file()];
    mark(files.map(|one| one.and_then(|one| std::fs::metadata(one).ok()).map(|one| (one.len(), one.modified().ok()))))
}

fn of_unit(unit: &Unit) -> Marks {
    let all = mark((&unit.types, &unit.files, unit.globals_stay, unit.shows_unset, unit.raw_addresses));
    let named = |hasher: &mut DefaultHasher, name| unit.name(name).hash(hasher);
    let functions = unit.functions.iter().map(|one| {
        let mut hasher = DefaultHasher::new();
        (all, one).hash(&mut hasher);
        names_of(one, &mut |name| named(&mut hasher, name));
        hasher.finish()
    });
    let globals = unit.globals.iter().map(|one| {
        let mut hasher = DefaultHasher::new();
        (all, one).hash(&mut hasher);
        one.parts.iter().for_each(|part| super::program::names_in(&part.1, &mut |name| named(&mut hasher, name)));
        hasher.finish()
    });
    Marks { functions: functions.collect(), globals: globals.collect() }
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
        let name = format!("proofs-{:016x}", of_this_program());
        let file = folder.join(&name);
        let mut proofs = FxHashMap::default();
        if std::fs::metadata(&file).is_ok_and(|one| one.len() > MOST_BYTES) {
            let _ = std::fs::remove_file(&file);
        }
        match std::fs::read_to_string(&file) {
            // A line that somebody else is still writing has no end yet
            Ok(text) => proofs.extend(text.split_inclusive('\n').filter_map(|one| {
                let (key, proof) = one.strip_suffix('\n')?.split_once(' ')?;
                Some((u64::from_str_radix(key, 16).ok()?, proof.into()))
            })),
            // The first call of this program: what others before it have left is of no use any more
            Err(_) => for one in std::fs::read_dir(&folder).into_iter().flatten().flatten().filter(|one| one.file_name().to_string_lossy().starts_with("proofs-")) {
                let _ = std::fs::remove_file(one.path());
            },
        }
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
        self.units.extend(std::iter::zip(new, marks).map(|(unit, marks)| (address(&unit), (unit, marks))));
        let current: FxHashSet<usize> = units.iter().map(address).collect();
        self.units.retain(|one, _| current.contains(one));
        mark(units.iter().map(|one| &self.units[&address(one)].1).map(|one| (&one.functions, &one.globals)).collect::<Vec<_>>())
    }

    /// Numbers for the proofs of these functions. A function without one: nobody can say what it depends on.
    pub fn keys(&self, look: &Look, program: &Program, book: &Book, found: &Found, to_do: &[usize], forbidden: &[Needs]) -> FxHashMap<usize, u64> {
        let units = program.units();
        let marks: Vec<Arc<Marks>> = units.iter().map(|one| self.units[&address(one)].1.clone()).collect();
        // A sum doesn't care about the order
        let outside = look.outside.iter().fold(0u64, |all, one| all.wrapping_add(mark(one)));
        let bodies = look.bodies.as_ref().map(|one| one.mark());
        if bodies == Some(None) {
            return FxHashMap::default();
        }
        let every = mark((outside, bodies));
        let lines: Vec<u64> = look.functions.iter().map(of_listed).collect();
        let keys = in_parallel(to_do, |&at| {
            let mut todo: Vec<Target> = book.all_of(at).map(Target::Fun).collect();
            let mut seen: FxHashSet<Target> = todo.iter().copied().collect();
            let mut sum = 0u64;
            while let Some(one) = todo.pop() {
                let mut add = |below: Target| if below != Target::Outside && seen.insert(below) { todo.push(below) };
                match one {
                    Target::Fun(fun) => {
                        sum = sum.wrapping_add(marks[fun.0 as usize].functions[fun.1 as usize]);
                        if program.starts.contains(&fun) {
                            sum = sum.wrapping_add(mark((program.is_done(fun), program.start(fun))));
                        }
                        // While it runs itself, nobody has written these yet
                        program.written_by(fun).iter().for_each(|one| sum = sum.wrapping_add(mark(marks[one.0 as usize].globals[one.1 as usize])));
                        // Who answers for these depends on that, too
                        book.told.get(&fun).into_iter().flatten().for_each(|one| sum = sum.wrapping_add(mark(lines[*one])));
                        if let Some(rules) = book.rules.get(&fun) {
                            sum = sum.wrapping_add(lines[rules.listed]);
                            let tests = rules.inputs.iter().map(|one| &one.1.test).chain(rules.answers.iter().map(|one| &one.test));
                            tests.for_each(|one| if let Test::Asks(helper) = one { add(Target::Fun(*helper)) });
                        }
                    }
                    Target::Glob(one) => sum = sum.wrapping_add(marks[one.0 as usize].globals[one.1 as usize]),
                    Target::Outside => {}
                }
                found.below(one)?.for_each(&mut add);
            }
            Some((at, mark((every, lines[at], forbidden[at], sum))))
        });
        keys.into_iter().flatten().collect()
    }

    /// One number for these functions as they are now, without what they lead to.
    pub fn mark(&self, program: &Program, funs: impl Iterator<Item = Fun>) -> u64 {
        funs.fold(1, |all, one| all.wrapping_add(self.units.get(&address(&program.unit(one.0))).map_or(0, |unit| unit.1.functions[one.1 as usize])))
    }

    pub fn proof(&self, key: u64, listed: &[Listed], places: &Places) -> Option<Proof> {
        let text = self.proofs.lock().unwrap().get(&key)?.clone();
        let all: Value = serde_json::from_str(&text).ok()?;
        let answers = all[0].as_array()?.iter().map(|one| Some((one[0].as_u64()? as usize, verdict_from(&one[1])?)));
        let calls = all[1].as_array()?.iter().map(|one| {
            let (file, name, first) = (one[1].as_str()?, one[2].as_str()?, one[3].as_u64()? as u32);
            let called = places.around(file, first).into_iter().find(|one| (listed[*one].first, &*listed[*one].name) == (first, name))?;
            Some((one[0].as_u64()? as u32, called, verdict_from(&one[4])?))
        });
        let breaks = if all[2].is_null() { None } else { Some(verdict_from(&all[2])?) };
        Some(Proof::new(answers.collect::<Option<_>>()?, calls.collect::<Option<_>>()?, breaks, false))
    }

    pub fn keep(&self, key: u64, proof: &Proof, listed: &[Listed]) {
        if proof.is_partial || self.file.is_none() {
            return;
        }
        let answers: Vec<Value> = proof.answers.iter().map(|one| json!([one.0, verdict_json(&one.1)])).collect();
        let calls = proof.calls.iter().map(|one| {
            let called = &listed[one.1];
            json!([one.0, &*called.file, &*called.name, called.first, verdict_json(&one.2)])
        });
        let text = json!([answers, calls.collect::<Vec<_>>(), proof.breaks.as_ref().map(verdict_json)]).to_string();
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
        let text: String = new.iter().filter_map(|key| Some(format!("{key:016x} {}\n", proofs.get(key)?))).collect();
        // If that doesn't work, the next call only takes longer
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut one| one.write_all(text.as_bytes()));
    }
}

fn address(one: &Arc<Unit>) -> usize {
    Arc::as_ptr(one) as usize
}

fn of_listed(one: &Listed) -> u64 {
    mark((&one.file, &one.name, one.first, one.last, &one.bodies, &one.hidden, &one.limits, one.gives_nothing, one.is_value))
}

/// Which function of the project is it, whatever else has changed?
pub fn name_of(one: &Listed) -> u64 {
    mark((&one.file, &one.name)).max(1)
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
