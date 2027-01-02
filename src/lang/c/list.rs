//! Brings together what the text says and what the compiler has made: which functions there are, and what the lines at them are about.

use super::source::{About, Head, Kind, Line, Read};
use crate::core::form::{Function, Text, Unit};
use crate::lang::{Fits, Limit, Listed, Look, On, Trouble};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// One file of the project after compiling it, in one of its builds.
pub struct Compiled<'a> {
    pub unit: Arc<Unit>,
    /// All files that went in.
    pub files: FxHashSet<Text>,
    /// What's different about the second build.
    pub second: Option<Text>,
    /// Helpers that don't compile, and why.
    pub refused: &'a [(Text, String)],
    /// Comments with `holds:` behind an `#if` that the compiler got to see.
    pub kept: &'a FxHashSet<(Text, u32)>,
}

/// A function that the compiler has made: which one of all compiled files, and its place there.
type Made = (usize, usize);
/// A place in the list of files, and there in the heads.
type HeadId = (usize, usize);

enum Counts {
    Yes,
    Maybe(Text),
    No(Text),
}

struct Lister<'a> {
    reads: &'a [(Text, Arc<Read>)],
    compiled: &'a [Compiled<'a>],
    troubles: Vec<Trouble>,
    /// A macro makes another function between their lines and their names.
    unclear: FxHashSet<HeadId>,
    /// Functions that are only there if no other file has one, and the file that does.
    behind: &'a FxHashMap<Text, Text>,
}

/// broken: files that don't compile.
pub fn list(look: &mut Look, reads: &[(Text, Arc<Read>)], compiled: &[Compiled], broken: &FxHashSet<Text>, behind: &FxHashMap<Text, Text>) {
    let mut lister = Lister { reads, compiled, troubles: vec![], unclear: FxHashSet::default(), behind };
    let mut found = lister.all(broken);
    found.sort_by(|a, b| (&a.file, a.first).cmp(&(&b.file, b.first)));
    look.functions = found;
    look.sources = reads.iter().map(|one| one.1.source.clone()).collect();
    let troubles = reads.iter().flat_map(|one| one.1.troubles.iter().cloned()).chain(lister.troubles);
    // A line in a header would say it once for each file that has it
    for one in troubles {
        if !look.troubles.contains(&one) {
            look.troubles.push(one);
        }
    }
}

impl<'a> Lister<'a> {
    fn function(&self, one: Made) -> &'a Function {
        &self.compiled[one.0].unit.functions[one.1]
    }

    fn name(&self, one: Made) -> &'a Text {
        self.compiled[one.0].unit.name(self.function(one).symbol)
    }

    fn short_name(&self, one: Made) -> &'a str {
        self.name(one).split('@').next().unwrap_or("")
    }

    fn head(&self, one: HeadId) -> &'a Head {
        &self.reads[one.0].1.heads[one.1]
    }

    fn say(&mut self, file: usize, line: u32, what: String) {
        self.troubles.push(Trouble { file: self.reads[file].0.clone(), line, what: format!("the line with `holds:` {what}"), is_note: false });
    }

    fn all(&mut self, broken: &FxHashSet<Text>) -> Vec<Listed> {
        let mut by_file: FxHashMap<&str, Vec<Made>> = FxHashMap::default();
        let mut by_name: FxHashMap<&str, Vec<Made>> = FxHashMap::default();
        for (at, one) in self.compiled.iter().enumerate() {
            for (number, function) in one.unit.functions.iter().enumerate().filter(|one| one.1.is_ours) {
                by_file.entry(&one.unit.files[function.place.file as usize]).or_default().push((at, number));
                by_name.entry(self.short_name((at, number))).or_default().push((at, number));
            }
        }
        let mut found = vec![];
        // For each function: where people say something about it. Its own head comes first
        let mut heads: FxHashMap<Made, Vec<HeadId>> = FxHashMap::default();
        let mut bare = vec![];
        for (file, (name, read)) in self.reads.iter().enumerate() {
            let here = by_file.remove(&**name).unwrap_or_default();
            let (own, others) = self.owners(file, read, &here);
            bare.extend(others);
            for (at, head) in read.heads.iter().enumerate().filter(|one| one.1.kind != Kind::Declared) {
                let all: Vec<Made> = own.iter().filter(|one| one.1 == at).map(|one| one.0).collect();
                if all.is_empty() && head.kind == Kind::Macro {
                    let lines = head.lines.iter().map(|one| one.line).chain(head.uses.iter().map(|one| one.0));
                    lines.for_each(|line| self.say(file, line, format!("belongs to `{}(..)`, and the compiler makes no function from that", head.name)));
                } else if all.is_empty() {
                    let left_out = || read.source.left_out.iter().find(|one| one.0 <= head.first && head.last <= one.1).map(|one| one.2.clone());
                    let why = if broken.contains(name) { "doesn't compile".into() } else { left_out().unwrap_or("the compiler has made nothing from it".into()) };
                    found.push(Listed { hidden: Some(why), ..self.unseen((file, at)) });
                }
                all.into_iter().for_each(|one| heads.entry(one).or_default().push((file, at)));
            }
        }
        bare.extend(by_file.into_values().flatten());
        for file in 0..self.reads.len() {
            let declared: Vec<usize> = (0..self.reads[file].1.heads.len()).filter(|&at| self.head((file, at)).kind == Kind::Declared).collect();
            for at in declared {
                let all = by_name.get(&*self.head((file, at)).name).map_or(&[][..], |all| all);
                let sees_it = |one: &&Made| self.compiled[one.0].files.contains(&self.reads[file].0);
                let is_public = |one: &&Made| !self.compiled[one.0].unit.symbols[self.function(**one).symbol as usize].is_private;
                let all: Vec<Made> = if all.iter().any(|one| sees_it(&one)) { all.iter().filter(sees_it).copied().collect() } else { all.iter().filter(is_public).copied().collect() };
                if all.is_empty() && self.head((file, at)).is_typed {
                    let head = self.head((file, at));
                    let lines = head.lines.iter().map(|one| one.line).chain(head.uses.iter().map(|one| one.0));
                    lines.for_each(|line| self.say(file, line, format!("belongs to nothing: `{}` is no function with a body here", head.name)));
                } else if all.is_empty() {
                    found.push(Listed { hidden: Some("has no body here".into()), ..self.unseen((file, at)) });
                }
                all.into_iter().for_each(|one| heads.entry(one).or_default().push((file, at)));
            }
        }
        // A macro has made them, and nothing else stands there about them
        bare.iter().for_each(|one| _ = heads.entry(*one).or_default());
        let bare: FxHashSet<Made> = bare.into_iter().collect();
        let mut all: Vec<(Made, Vec<HeadId>)> = heads.into_iter().collect();
        all.sort_unstable();
        self.left_out(&all.iter().flat_map(|one| one.1.iter().copied()).collect());
        for (one, heads) in all {
            let lines: Vec<(HeadId, &Line)> = heads.iter().flat_map(|&at| self.head(at).lines.iter().map(move |line| (at, line))).collect();
            let lines: Vec<(HeadId, Limit)> = lines.into_iter().filter_map(|(at, line)| Some((at, match self.counts(at.0, line.line, Some(one)) {
                Counts::Yes => self.limit(one, at, line),
                Counts::Maybe(why) => self.limit(one, at, &Line { fits: Fits::Unknown(why), ..line.clone() }),
                Counts::No(_) => return None,
            }))).collect();
            // The core takes the lines from one listing of a function. So each one has them all, in the same order
            found.extend(heads.iter().map(|&at| self.listed(one, Some(at), &heads, &lines)));
            found.extend(bare.contains(&one).then(|| self.listed(one, None, &heads, &lines)));
        }
        found
    }

    /// Which head belongs to which function, and the functions for which the text shows none. `here`: what the compiler has made from this file.
    fn owners(&mut self, file: usize, read: &'a Read, here: &[Made]) -> (Vec<(Made, usize)>, Vec<Made>) {
        let line = |one: Made| self.function(one).place.line;
        let mut own: Vec<(Made, usize)> = vec![];
        let mut others = vec![];
        for &one in here {
            match read.heads.iter().position(|head| head.kind == Kind::Body && head.name_line == line(one) && head.name == self.short_name(one)) {
                Some(at) => own.push((one, at)),
                None => others.push(one),
            }
        }
        // A macro has made these. If there's nothing else at these lines, they belong together
        let is_taken: FxHashSet<usize> = own.iter().map(|one| one.1).collect();
        let (mut bare, mut unclear) = (vec![], vec![]);
        for one in others {
            let at_it = |is_declared| (0..read.heads.len()).find(|at| (read.heads[*at].kind == Kind::Declared) == is_declared && (read.heads[*at].first..=read.heads[*at].last).contains(&line(one)));
            match at_it(false) {
                Some(at) if !is_taken.contains(&at) => own.push((one, at)),
                found => {
                    // `MAKE_ONE` in front of `int another(int x);`, too
                    let found = found.or_else(|| at_it(true));
                    unclear.extend(found.filter(|at| line(one) <= read.heads[*at].name_line).map(|at| (at, self.short_name(one))));
                    bare.push(one);
                }
            }
        }
        for (at, name) in unclear {
            self.unclear.insert((file, at));
            for line in read.heads[at].lines.iter().map(|one| one.line).chain(read.heads[at].uses.iter().map(|one| one.0)) {
                self.say(file, line, format!("may be about `{}` or about `{name}`, which a macro makes in front of it", read.heads[at].name));
            }
        }
        (own, bare)
    }

    /// Does the compiler get to see this line? `one`: in the file where it has made this.
    fn counts(&self, file: usize, line: u32, one: Option<Made>) -> Counts {
        let (name, read) = &self.reads[file];
        let Some(mark) = read.marks.iter().find(|one| one.line == line) else { return Counts::Yes };
        let why = |what: &str| format!("`#{}` {what}", mark.why).into();
        let Some(at) = mark.at else { return Counts::Maybe(why("may leave out this line")) };
        let is_kept = |one: &Compiled| one.kept.contains(&(name.clone(), at));
        let all: Vec<&Compiled> = self.compiled.iter().filter(|one| one.files.contains(name)).collect();
        let is_here = one.map(|one| &self.compiled[one.0]).filter(|one| one.files.contains(name)).map(is_kept);
        if all.iter().all(|one| is_kept(one)) || is_here == Some(true) {
            Counts::Yes
        } else if all.iter().any(|one| is_kept(one)) {
            Counts::Maybe(why("leaves out this line in one build, and not in another one"))
        } else {
            Counts::No(why("leaves out this line"))
        }
    }

    /// Says which lines don't count, and which are too many.
    fn left_out(&mut self, seen: &std::collections::BTreeSet<HeadId>) {
        for file in 0..self.reads.len() {
            for (at, head) in self.reads[file].1.heads.iter().enumerate() {
                let uses: Vec<u32> = head.uses.iter().map(|one| one.0).filter(|one| matches!(self.counts(file, *one, None), Counts::Yes)).collect();
                uses.iter().skip(1).for_each(|line| self.say(file, *line, "is the second one with `uses` here".into()));
                for line in head.lines.iter().map(|one| one.line).chain(head.uses.iter().map(|one| one.0)).filter(|_| seen.contains(&(file, at))) {
                    if let Counts::No(why) = self.counts(file, line, None) {
                        let what = format!("nothing gets checked here, because {why}");
                        self.troubles.push(Trouble { file: self.reads[file].0.clone(), line, what, is_note: true });
                    }
                }
            }
        }
    }

    /// Its text is there, and nothing was made from it.
    fn unseen(&self, at: HeadId) -> Listed {
        let head = self.head(at);
        let limit = |line: &Line| Limit { line: line.line, on: if let About::Input(_, at) = line.about { On::Input(at.unwrap_or(0)) } else { On::Answer }, what: line.what.clone(), fits: line.fits.clone() };
        Listed { file: self.reads[at.0].0.clone(), name: head.name.clone(), first: head.first, last: head.last, gives_nothing: head.gives_nothing, uses: head.uses.first().copied(), limits: head.lines.iter().map(limit).collect(), ..Listed::default() }
    }

    fn bare(&self, one: Made) -> Listed {
        let (function, unit) = (self.function(one), &self.compiled[one.0].unit);
        let last = function.blocks.iter().flat_map(|one| &one.steps).filter(|one| one.place.file == function.place.file).map(|one| one.place.line).max().unwrap_or(0);
        let (file, first) = (unit.files[function.place.file as usize].clone(), function.place.line);
        Listed { file, name: self.short_name(one).into(), first, last: last.max(first), ..Listed::default() }
    }

    fn build(&self, one: Made) -> Option<Text> {
        self.compiled[one.0].second.clone()
    }

    /// `at`: which of its heads this is about. None if it's only the body, and a macro has made that.
    fn listed(&self, one: Made, at: Option<HeadId>, heads: &[HeadId], lines: &[(HeadId, Limit)]) -> Listed {
        let new = at.map_or_else(|| self.bare(one), |at| self.unseen(at));
        // What stands in a header is shown at the function too, with the name of the header
        let elsewhere = |other: HeadId| format!(" (in {}, line {})", self.reads[other.0].0, self.head(other).first);
        let limits = lines.iter().map(|(from, limit)| if Some(*from) == at { limit.clone() } else { Limit { line: new.first, what: format!("{}{}", limit.what, elsewhere(*from)), ..limit.clone() } });
        let (mut uses, mut maybe) = (None, None);
        for from in at.into_iter().chain(heads.iter().copied()) {
            for (line, needs) in &self.head(from).uses {
                let new = (if Some(from) == at { *line } else { new.first }, *needs);
                match self.counts(from.0, *line, Some(one)) {
                    Counts::Yes => uses = uses.or(Some(new)),
                    Counts::Maybe(why) => maybe = maybe.or(Some((new, why))),
                    Counts::No(_) => {}
                }
            }
        }
        let maybe = maybe.filter(|_| uses.is_none());
        let (uses, hidden) = (uses.or(maybe.as_ref().map(|one| one.0)), maybe.map(|one| one.1));
        let is_in = |line: u32| (new.first..=new.last).contains(&line);
        let kind = at.map(|at| self.head(at).kind);
        let left_out = at.and_then(|at| self.reads[at.0].1.source.left_out.iter().find(|one| kind == Some(Kind::Body) && is_in(one.0) && one.0 > new.first));
        let behind = self.behind.get(self.name(one)).cloned();
        let hidden = behind.or(hidden).or(left_out.map(|one| one.2.replace("leave it out", "leave out a part of it").into()));
        let name = if kind == Some(Kind::Declared) { new.name.clone() } else { self.short_name(one).into() };
        Listed { name, bodies: vec![self.name(one).clone()], hidden, build: self.build(one), uses, limits: limits.collect(), ..new }
    }

    /// Which input a line is about, as the compiler counts them. `#if` and macros can leave out inputs, add some, and change their order. So its place in
    /// the text and its name have to agree. If not: why, and whether there's none with that name at all.
    fn input(&self, one: Made, at: HeadId, line: &Line) -> Result<On, (Text, bool)> {
        let (head, inputs) = (self.head(at), &self.function(one).inputs);
        let place_of = |name: &str| inputs.as_ref().ok().filter(|_| !name.is_empty())?.iter().position(|one| *one.name == *name);
        // A declaration can call them something else, but not by the names of others
        let is_other = |(at, name): (usize, &String)| head.kind == Kind::Declared && place_of(name).is_some_and(|one| one != at);
        const ORDER: &str = "the function has its inputs in another order than this declaration";
        if matches!(line.fits, Fits::Asks(_)) && head.inputs.iter().enumerate().any(is_other) {
            return Err((ORDER.into(), false));
        }
        let About::Input(name, place) = &line.about else { return Ok(On::Answer) };
        let Ok(all) = inputs else { return Ok(On::Input(place.unwrap_or(0))) };
        if head.is_typed {
            return Err(("a `typedef` says what this function gets, and nobody can say which input this is".into(), false));
        }
        let is_exact = !head.has_branches && head.inputs.len() == all.len();
        match (place.filter(|_| is_exact), place_of(name)) {
            (Some(place), Some(named)) if place != named => Err((if head.kind == Kind::Declared { ORDER.into() } else { "a macro changes the order of the inputs".into() }, false)),
            (Some(place), _) => Ok(On::Input(place)),
            (None, Some(named)) if head.kind != Kind::Declared => Ok(On::Input(named)),
            (None, None) if head.kind != Kind::Declared && !name.is_empty() => Err((format!("is about `{name}`, and that's none of the inputs that the compiler sees").into(), true)),
            _ => Err(("`#if` or a macro may leave out inputs here or add some, and nobody can say which one this is".into(), false)),
        }
    }

    /// What a line means for this function, as the compiler counts its inputs.
    fn limit(&mut self, one: Made, at: HeadId, line: &Line) -> Limit {
        // Whoever calls it gets to know that, too
        let has_inputs = self.function(one).inputs.as_ref().is_ok_and(|one| !one.is_empty());
        let nowhere = if has_inputs && matches!(line.about, About::Input(..)) { On::Input(0) } else { On::Answer };
        let on = match self.input(one, at, line) {
            Ok(on) => on,
            Err(_) if matches!(line.fits, Fits::Unknown(_)) => return Limit { line: line.line, on: nowhere, what: line.what.clone(), fits: line.fits.clone() },
            Err((why, is_nowhere)) => {
                if is_nowhere {
                    self.say(at.0, line.line, why.to_string());
                }
                let why = if is_nowhere { "nobody can say which input it's about".into() } else { why };
                return Limit { line: line.line, on: nowhere, what: line.what.clone(), fits: Fits::Unknown(why) };
            }
        };
        if self.unclear.contains(&at) {
            return Limit { line: line.line, on, what: line.what.clone(), fits: Fits::Unknown("it may be about another function".into()) };
        }
        let refused = |name: &Text| self.compiled[one.0].refused.iter().find(|one| one.0 == *name);
        let fits = match &line.fits {
            Fits::Asks(name) if let Some((_, why)) = refused(name) => match why.split_once("static assertion failed") {
                Some((_, why)) => Fits::Unknown(why.rsplit(": ").next().unwrap_or(why).into()),
                None => {
                    let why = why.clone();
                    self.say(at.0, line.line, format!("can't be compiled: {why}"));
                    Fits::Unknown("the compiler can't read it".into())
                }
            },
            other => other.clone(),
        };
        Limit { line: line.line, on, what: line.what.clone(), fits }
    }
}
