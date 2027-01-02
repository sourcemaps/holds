//! From what a language part has found out to the answers.

use super::answer::{Answer, Question};
use super::begins;
use super::ask::{Proof, Prover, Verdict};
use super::circles::Circles;
use super::form::{Input, Text, Type, Unit};
use super::program::{Fun, Program, Target, function};
use super::rules::{Book, mentions};
use super::needs;
use super::saved::Saved;
use super::view::World;
use super::words::Needs;
use crate::alone;
use crate::lang::{Fits, Look, On};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const BROKE_DOWN: &str = "this program broke down here, and that's its own fault";
/// Terms can be very deep.
const STACK: usize = 256 << 20;

/// With `HOLDS_TIMES=1`, it says how long each part takes, and how much memory there is after it.
pub struct Clock(Option<std::time::Instant>);

impl Clock {
    pub fn new() -> Self {
        Clock(std::env::var_os("HOLDS_TIMES").map(|_| std::time::Instant::now()))
    }

    pub fn say(&mut self, what: &str) {
        // What's free goes back to the system: nobody will need as much again
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        if crate::lang::asks_once() {
            unsafe extern "C" {
                fn malloc_trim(rest: usize) -> i32;
            }
            unsafe { malloc_trim(0) };
        }
        self.say_from(0, what);
    }

    /// Only if it took at least so many milliseconds.
    pub fn say_from(&mut self, least: u128, what: &str) {
        if let Some(from) = self.0.as_mut().filter(|one| one.elapsed().as_millis() >= least) {
            eprintln!("{:7.1} ms {:5} MB  {what}", from.elapsed().as_secs_f64() * 1000.0, alone::room() >> 20);
            *from = std::time::Instant::now();
        }
    }
}

/// Where nobody checks an address, a function relies on whoever calls it. People should see that.
fn points(unit: &Unit, fun: Fun) -> Option<String> {
    let is_followed = |one: &&Input| unit.raw_addresses && matches!(unit.types[one.ty as usize], Type::Address { .. });
    let names: Vec<&str> = function(unit, fun).inputs.as_ref().ok()?.iter().filter(is_followed).map(|one| &*one.name).collect();
    let (last, others) = names.split_last()?;
    if others.is_empty() {
        return Some(format!("{last} points to something valid wherever it's followed"));
    }
    Some(format!("{} and {last} point to something valid wherever they're followed", others.join(", ")))
}

#[cfg(test)]
pub fn answers(look: &Look) -> Vec<Answer> {
    answers_with(look, &mut Saved::default(), None)
}

/// `early` gets what's known already if something else takes longer.
pub fn answers_with(look: &Look, saved: &mut Saved, early: Option<&mut dyn FnMut(Vec<Answer>)>) -> Vec<Answer> {
    let mut clock = Clock::new();
    alone::begins();
    let listed = &look.functions;
    let mut program = Program::new(look);
    clock.say("all names");
    begins::run(&mut program);
    clock.say("what's written once at the start");
    let book = Book::new(&program, listed, &look.sources);
    clock.say("the rules, and what belongs to which function");
    let asked: Vec<Fun> = book.bodies.iter().flatten().copied().collect();
    let more: Vec<Fun> = (0..listed.len()).flat_map(|at| book.all_of(at).skip(book.bodies[at].len()).chain(book.helpers_of(at))).collect();
    let before = alone::before();
    let mark = saved.know(&program.units());
    let found = needs::search(mark, &program, &asked, &more);
    let missing = found.as_ref().err().copied().unwrap_or(BROKE_DOWN);
    let found = found.ok();
    program.starts_need(|one| found.as_ref()?.needs(one));
    clock.say("needs");
    let mut all: Vec<Answer> = vec![];
    for (at, one) in listed.iter().enumerate() {
        let mut answer = Answer { file: one.file.to_string(), function: one.name.clone(), first: one.first, last: one.last, is_value: one.is_value, allowed: one.uses.map(|one| one.1), ..Answer::default() };
        for fun in &book.bodies[at] {
            answer.points = answer.points.take().or_else(|| points(&program.unit(fun.0), *fun));
            let whole = found.as_ref().and_then(|found| found.whole.get(fun)).cloned().unwrap_or_else(|| needs::Whole { open: Some(missing.into()), assumes: needs::all_assumed(&program.units()), ..needs::Whole::default() });
            answer.assumes.extend(whole.assumes.iter().map(|one| one.to_string()));
            answer.needs |= whole.needs;
            answer.open = answer.open.take().or(whole.open.map(|one| one.to_string()));
        }
        answer.open = answer.open.take().or(book.not_all[at].as_ref().map(|one| one.to_string()));
        answer.assumes.sort();
        answer.assumes.dedup();
        all.push(answer);
    }
    let forbidden: Vec<Needs> = all.iter().map(|one| one.not_allowed(one.needs)).collect();
    // Only these have something to prove
    let to_do: Vec<usize> = (0..listed.len()).filter(|&at| {
        let has_calls = || book.names_some(at) || book.all_of(at).any(|one| !book.sites(&program, one).is_empty());
        !listed[at].limits.is_empty() || forbidden[at] != Needs::NOTHING || has_calls()
    }).collect();
    clock.say("what there's to prove");
    let circles = Circles::new(&book, found.as_ref(), &to_do);
    let world = World::new(&program, &book, listed, &forbidden, &saved.marks(&program.units()));
    clock.say("what they depend on");
    let prover = Prover::new(world, listed, &circles, saved);
    // If one of these makes the program break down, it has to be clear which one it was. So they come first, one after the other
    let is_suspect = |all: &&[usize]| before.is_slow || !before.suspects.is_empty() && all.iter().any(|one| before.suspects.contains(&prover.mark(*one)));
    let (suspects, others): (Vec<&[usize]>, Vec<&[usize]>) = circles.all().into_iter().partition(is_suspect);
    let prove = |all: &&[usize]| prover.proof(all[0]).is_some();
    if let Some(early) = early {
        prover.is_quick.store(true, Ordering::Relaxed);
        let is_all = [on_threads(1, &suspects, prove), in_parallel(&others, prove)].iter().flatten().all(|one| *one);
        if !is_all {
            let proofs: Vec<_> = to_do.iter().map(|one| (*one, prover.proof(*one))).collect();
            early(whole(look, &program, &book, &forbidden, all.clone(), &proofs));
            clock.say("the quick proofs");
        }
        prover.is_quick.store(false, Ordering::Relaxed);
    }
    on_threads(1, &suspects, prove);
    in_parallel(&others, prove);
    let proofs: Vec<_> = to_do.iter().map(|one| (*one, prover.proof(*one))).collect();
    saved.write();
    clock.say("proofs");
    let result = whole(look, &program, &book, &forbidden, all, &proofs);
    clock.say("census");
    result
}

/// The answers, with everything that the proofs say. Where one is still missing, there's no answer yet.
fn whole(look: &Look, program: &Program, book: &Book, forbidden: &[Needs], mut all: Vec<Answer>, proofs: &[(usize, Option<Arc<Proof>>)]) -> Vec<Answer> {
    let listed = &look.functions;
    for (at, proof) in proofs {
        let Some(proof) = proof else {
            all[*at].is_missing = true;
            continue;
        };
        let at = *at;
        for (limit, one) in listed[at].limits.iter().enumerate() {
            let verdict = match (one.on, &one.fits) {
                // Another body answers for that. Here it's only there for those who rely on it
                (On::Answer, fits) if listed[at].only_needs && !matches!(fits, Fits::Unknown(_)) => None,
                (On::Answer, _) => proof.answers.iter().find(|one| one.0 == limit).map(|one| one.1.clone()),
                // What goes in is asked where it's called. Only if nobody can read the line, there's something to say here
                (On::Input(_), Fits::Unknown(why)) => Some(Verdict::Unsure(why.clone())),
                (On::Input(_), _) => None,
            };
            if let Some(verdict) = verdict {
                all[at].add(Question { line: one.line, what: one.what.clone(), verdict });
            }
        }
        all[at].breaks = proof.breaks.clone();
        if proof.breaks == Some(Verdict::Ok) {
            all[at].needs = all[at].needs.without(forbidden[at]); // it's in there, but nobody ever gets to it
        }
        for (line, called, mut verdict) in proof.calls.iter().cloned() {
            if listed[at].only_needs {
                // Another body of this function answers for the call. But that one may hand over something else
                match verdict {
                    Verdict::Ok => continue,
                    Verdict::Mistake(_) => verdict = Verdict::Unsure("another build calls it here with something that may not fit".into()),
                    Verdict::Unsure(_) => {}
                }
            }
            all[at].add(Question { line, what: format!("calls {}", listed[called].last_name()), verdict });
        }
    }
    only_elsewhere(look, program, book, &mut all);
    census(look, program, book, &mut all);
    of_nobody(look, program, book, &mut all);
    // The same function several times: made for other types or for another file, or by another build
    let mut known: FxHashMap<(String, String, u32), usize> = FxHashMap::default();
    let mut same: Vec<Vec<(Option<&Text>, Answer)>> = vec![];
    // Behind those that are listed, there are some that `of_nobody` has added
    for (build, one) in std::iter::zip(listed.iter().map(|one| one.build.as_ref()).chain(std::iter::repeat(None)), all) {
        let at = *known.entry((one.file.clone(), one.function.clone(), one.first)).or_insert(same.len());
        if at == same.len() {
            same.push(vec![]);
        }
        match same[at].iter_mut().find(|one| one.0 == build) {
            Some((_, old)) => old.merge(one),
            None => same[at].push((build, one)),
        }
    }
    let one_of = |mut all: Vec<(Option<&Text>, Answer)>| {
        all.sort_by_key(|one| one.0);
        let mut all = all.into_iter();
        let mut first = all.next().unwrap().1;
        all.for_each(|(build, one)| first.merge_build(one, build.unwrap()));
        first
    };
    let mut result: Vec<Answer> = same.into_iter().map(one_of).collect();
    result.iter_mut().for_each(|one| one.types.sort_by_key(|one| one.line));
    // Two in one file with the same name, such as in two modules: whoever reads the answers would take one for the other
    let mut count: FxHashMap<(String, String), usize> = FxHashMap::default();
    result.iter().for_each(|one| *count.entry((one.file.clone(), one.function.clone())).or_default() += 1);
    for one in result.iter_mut().filter(|one| count[&(one.file.clone(), one.function.clone())] > 1) {
        one.function += &format!(":{}", one.first);
    }
    result.retain(|one| !one.is_missing);
    result
}

/// Calls that only stand in bodies that count for their needs. Nobody has looked at these, and the text doesn't show them if a macro has written them.
fn only_elsewhere(look: &Look, program: &Program, book: &Book, all: &mut [Answer]) {
    let listed = &look.functions;
    if listed.iter().all(|one| !one.only_needs) {
        return;
    }
    let mut same: FxHashMap<(&Text, &str, u32), Vec<usize>> = FxHashMap::default();
    for (at, one) in listed.iter().enumerate().filter(|one| !one.1.only_needs) {
        same.entry((&one.file, &one.name, one.first)).or_default().push(at);
    }
    let others_of = |at: usize| same.get(&(&listed[at].file, &*listed[at].name, listed[at].first)).map_or(&[][..], |one| one);
    for at in (0..listed.len()).filter(|at| listed[*at].only_needs) {
        let others = others_of(at);
        let sites: FxHashSet<(u32, usize)> = book.all_of(at).flat_map(|one| book.sites(program, one)).map(|one| (one.line, one.listed)).collect();
        for (line, called) in sites {
            // Each build may have a list entry of its own for what gets called
            let is_it = |one: &Fun| others_of(called).iter().chain([&called]).any(|at| book.bodies[*at].contains(one));
            let count = |at: usize| seen(program, book, at, line, is_it);
            if count(at) > others.iter().map(|one| count(*one)).max().unwrap_or(0) {
                all[at].add(Question { line, what: format!("calls {}", listed[called].last_name()), verdict: Verdict::Unsure("only another build calls it here, and nobody has looked at that".into()) });
            }
        }
    }
}

/// Is there an answer for every place in the text that names a function with limits? What the compiler has left out would be silent otherwise.
fn census(look: &Look, program: &Program, book: &Book, all: &mut [Answer]) {
    let mut limited: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (at, one) in look.functions.iter().enumerate().filter(|one| one.1.limits.iter().any(|one| matches!(one.on, On::Input(_)))) {
        limited.entry(one.last_name()).or_default().push(at);
    }
    if limited.is_empty() {
        return;
    }
    // Which function of the list is it?
    let listed: FxHashMap<Fun, usize> = book.bodies.iter().enumerate().flat_map(|(at, all)| all.iter().map(move |one| (*one, at))).collect();
    for source in &look.sources {
        let mut count: FxHashMap<(&str, u32), usize> = FxHashMap::default();
        for (word, line) in &source.words {
            if limited.contains_key(&**word) {
                *count.entry((word, *line)).or_insert(0) += 1;
            }
        }
        for ((word, line), count) in count {
            let around = book.places.innermost(&look.functions, &source.file, line);
            let is_it = |one: &Fun| listed.get(one).is_some_and(|one| look.functions[*one].last_name() == word);
            let each: Vec<(usize, usize)> = around.into_iter().map(|one| (if look.functions[one].only_needs { 0 } else { seen(program, book, one, line, is_it) }, one)).collect();
            // Then nobody knows yet whether one of them says something here
            if each.iter().any(|one| all[one.1].is_missing) {
                each.iter().for_each(|one| all[one.1].is_missing = true);
                continue;
            }
            let what = format!("calls {word}");
            let is_asked = |at: usize| all[at].types.iter().any(|one| (one.line, &one.what) == (line, &what));
            // One that's listed several times, such as once for each build, is still the same text. So these don't add up
            let mut most: FxHashMap<&str, usize> = FxHashMap::default();
            for (seen, one) in &each {
                let most = most.entry(&look.functions[*one].name).or_insert(0);
                *most = (*most).max(*seen);
            }
            let seen: usize = most.values().sum();
            if seen >= count || each.iter().any(|one| is_asked(one.1)) && seen == 0 && count == 1 {
                continue;
            }
            // Whoever has shown nothing may be the one
            let is_quiet = each.iter().any(|one| one.0 == 0);
            let whose: Vec<usize> = each.iter().filter(|one| !is_quiet || one.0 == 0).map(|one| one.1).collect();
            let left_out = source.left_out.iter().find(|one| (one.0..=one.1).contains(&line)).map(|one| one.2.clone());
            let why: Text = left_out.unwrap_or_else(|| "it's named here, and the compiled program doesn't show what happens with it".into());
            whose.iter().for_each(|at| all[*at].add(Question { line, what: what.clone(), verdict: Verdict::Unsure(why.clone()) }));
        }
    }
}

/// Code of the project that calls a function with limits, but stands in nothing that's on the list. Nobody else would say anything about it.
fn of_nobody(look: &Look, program: &Program, book: &Book, all: &mut Vec<Answer>) {
    if all.iter().any(|one| one.is_missing) {
        return; // one of those may still say it
    }
    let loose = look.loose.iter().map(|one| (one.file.to_string(), one.line, one.what.clone()));
    let mut said: FxHashSet<(String, u32, String)> = all.iter().flat_map(|one| one.types.iter().map(|each| (one.file.clone(), each.line, each.what.clone()))).chain(loose).collect();
    for (number, unit) in program.units().iter().enumerate() {
        for (at, one) in unit.functions.iter().enumerate().filter(|one| one.1.is_ours && !book.is_owned(Fun(number as u32, one.0 as u32))) {
            for site in book.sites(program, Fun(number as u32, at as u32)) {
                let (file, what) = (unit.files[one.place.file as usize].to_string(), format!("calls {}", look.functions[site.listed].last_name()));
                if said.insert((file.clone(), site.line, what.clone())) {
                    let mut new = Answer { file, function: program.shown(unit.name(one.symbol)), first: site.line, last: site.line, is_value: true, ..Answer::default() };
                    new.add(Question { line: site.line, what, verdict: Verdict::Unsure("it stands in nothing that's on the list".into()) });
                    all.push(new);
                }
            }
        }
    }
}

/// How often does the compiled function use one of these in this line?
fn seen(program: &Program, book: &Book, at: usize, line: u32, is_one: impl Fn(&Fun) -> bool) -> usize {
    let of_one = |fun: Fun| {
        let mut count = 0;
        mentions(program, Target::Fun(fun), &mut |here, _, target| {
            let is_it = here == line && (matches!(target, Target::Fun(one) if is_one(&one)) || book.reached(program, target).iter().any(&is_one));
            count += is_it as usize;
        });
        count
    };
    let inner: usize = book.all_of(at).skip(book.bodies[at].len()).map(of_one).sum();
    book.bodies[at].iter().map(|one| of_one(*one)).max().unwrap_or(0) + inner
}

/// Works on all of them at once, as far as there are processors. The answers come in the same order.
pub fn in_parallel<T: Sync, R: Send>(all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    on_threads(8, all, work)
}

/// Several threads that share the work in some way of their own.
pub fn on_all_threads(work: &(impl Fn() + Sync)) {
    let many = std::thread::available_parallelism().map_or(4, |one| one.get()).min(8);
    crate::threads::on_many(many, STACK, work);
}

fn on_threads<T: Sync, R: Send>(most: usize, all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::default();
    let run = || {
        let mut mine = vec![];
        while let Some((at, one)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|at| Some((at, all.get(at)?))) {
            mine.push((at, work(one)));
        }
        done.lock().unwrap().append(&mut mine);
    };
    let many = std::thread::available_parallelism().map_or(4, |one| one.get()).min(most).min(all.len());
    crate::threads::on_many(many, STACK, &run);
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|one| one.0);
    done.into_iter().map(|one| one.1).collect()
}
