//! What the F# compiler says about the source, as the core wants to have it: the functions with their lines, and which code belongs to which one.

use super::library::{OWN_SEED, OWN_SEED_OF_ANY, SEED, SEED_OF_ANY};
use super::project::trouble;
use super::*;
use crate::core::form::{Block, BlockId, End, Function, Kind, Place as FormPlace, Reg, Step, SymId, Unit, Val, What, Who};
use crate::core::lines::{self, Said};
use rustc_hash::FxHashSet;
use serde_json::Value;

type Place = (u32, u32);

/// A function in the compiled file.
#[derive(Clone)]
pub struct Compiled {
    pub symbol: Text,
    /// Its class: `Space.Outer+Inner`
    pub class: String,
    pub name: String,
    pub file: Text,
    /// Where its steps come from, in their order.
    pub lines: Vec<u32>,
    pub is_generic: bool,
    /// What it gives back.
    pub gives: Kind,
    /// See `Lowered`.
    pub lazy_starts: Vec<BlockId>,
}

/// A function, or a value that gets set by code, as it's written.
struct Written {
    is_value: bool,
    is_test: bool,
    is_inline: bool,
    is_anon: bool,
    owner: Vec<String>,
    compiled: Vec<String>,
    /// Its first sign, its name, what follows after its head, and its last line.
    start: Place,
    at: Place,
    body: Place,
    /// Name, from where to where, and whether a comma follows.
    inputs: Vec<(String, Place, Place, bool)>,
    answer: Option<Place>,
    itself: String,
    listed: Listed,
    /// Lines that need more than a comparison with numbers: which limit, and of which value.
    asks: Vec<(usize, String, lines::Pattern)>,
}

pub struct File {
    written: Vec<Written>,
    pub source: Source,
    pub loose: Vec<Loose>,
    pub troubles: Vec<Trouble>,
    /// Lines for a check that an `#if` leaves out of this build.
    pub unread: Vec<Loose>,
}

fn number(one: &Value) -> u32 {
    one.as_u64().unwrap_or(0) as u32
}

fn place(one: &Value) -> Place {
    (number(&one[0]), number(&one[1]))
}

fn list(one: &Value) -> &[Value] {
    one.as_array().map_or(&[], |all| all)
}

fn text(one: &Value) -> &str {
    one.as_str().unwrap_or("")
}

pub fn read(said: &Value, file: &str) -> File {
    let mut written = vec![];
    let mut source = Source { file: file.into(), ..Source::default() };
    source.left_out = list(&said["left_out"]).iter().map(|one| (number(&one[0]), number(&one[1]), "an `#if` leaves it out".into())).collect();
    for one in list(&said["declarations"]) {
        let (start, last, is_value) = (place(&one["start"]), number(&one["last"]), one["kind"] == "value");
        if one["test"] == true {
            source.left_out.push((start.0, last, "only tests have it".into()));
        }
        let inputs = list(&one["inputs"]).iter().map(|one| (text(&one[0]).into(), place(&one[1]), place(&one[2]), one[3] == true)).collect();
        written.push(Written {
            is_value,
            is_test: one["test"] == true,
            is_inline: one["inline"] == true,
            is_anon: one["anon"] == true,
            owner: list(&one["owner"]).iter().map(|one| text(one).into()).collect(),
            compiled: list(&one["compiled"]).iter().map(|one| text(one).into()).collect(),
            start,
            at: place(&one["at"]),
            body: place(&one["body"]),
            inputs,
            answer: one["answer"].is_array().then(|| place(&one["answer"])),
            itself: text(&one["self"]).into(),
            listed: Listed { file: file.into(), name: text(&one["name"]).into(), first: start.0, last, gives_nothing: one["nothing"] == true, is_value, ..Listed::default() },
            asks: vec![],
        });
    }
    source.words = list(&said["words"]).iter().map(|one| (text(&one[0]).into(), number(&one[1]))).collect();
    let mut read = File { written, source, loose: vec![], troubles: vec![], unread: vec![] };
    for one in list(&said["comments"]) {
        read.comment(place(&one[0]), text(&one[1]), place(&one[2]));
    }
    for one in list(&said["unread"]) {
        let all = lines::in_comment(text(&one[1])).into_iter().filter(|one| lines::is_meant(one.said, None, false));
        read.unread.extend(all.map(|found| Loose { file: file.into(), line: number(&one[0]), name: None, what: found.said.into(), why: "an `#if` leaves it out in each build that gets looked at here".into() }));
    }
    read
}

/// Whoever writes `Even` calls `(|Even|Odd|)`, and that can stand in another file. In the pattern itself, it's what comes out.
pub fn name_patterns(files: &mut [File]) {
    let named = files.iter().flat_map(|one| &one.written).map(|one| &one.listed).filter(|one| one.last_name().starts_with("(|"));
    let patterns: Vec<(String, Text, Text, u32, u32)> = named.flat_map(|one| {
        let name = one.last_name();
        name.split('|').filter(|case| !["(", "_", ")"].contains(case)).map(|case| (case.into(), name.into(), one.file.clone(), one.first, one.last))
    }).collect();
    for one in files {
        let file = one.source.file.clone();
        let is_call = |word: &str, line: u32, two: &(String, Text, Text, u32, u32)| *two.0 == *word && !(two.2 == file && (two.3..=two.4).contains(&line));
        let more: Vec<_> = one.source.words.iter().flat_map(|(word, line)| patterns.iter().filter(|two| is_call(word, *line, two)).map(|two| (two.1.clone(), *line))).collect();
        one.source.words.extend(more);
    }
}

impl File {
    fn comment(&mut self, at: Place, comment: &str, next: Place) {
        let file = self.source.file.clone();
        for found in lines::in_comment(comment) {
            let line = at.0 + found.down as u32;
            let mut refuse = |what: String| self.troubles.push(trouble(file.clone(), line, what));
            let said = found.said;
            let inside = (0..self.written.len()).filter(|&one| self.written[one].at < at && at < self.written[one].body).max_by_key(|&one| self.written[one].at);
            let owner = inside.or_else(|| self.written.iter().position(|one| one.start == next));
            let names: Vec<&str> = owner.iter().flat_map(|&one| &self.written[one].inputs).map(|one| one.0.as_str()).collect();
            if owner.is_some_and(|one| self.written[one].is_test) {
                continue;
            }
            if !lines::is_meant(said, owner.map(|_| names.as_slice()), inside.is_some()) {
                let what = format!("nothing gets checked here, because this is only a comment for people: `{}`", said.lines().next().unwrap_or(""));
                self.troubles.push(Trouble { is_note: true, ..trouble(file.clone(), line, what) });
                continue;
            }
            if found.is_hidden {
                refuse("the line with `holds:` stands in a longer comment, and isn't read there. Give it a comment of its own".into());
                continue;
            }
            let Some(owner) = owner.map(|one| &mut self.written[one]) else {
                let what = if file.ends_with(".fsi") { "stands in a signature, and only those where the code is count" } else { "belongs to nothing" };
                refuse(format!("the line with `holds:` {what}: `{said}`"));
                continue;
            };
            if owner.is_value {
                self.loose.push(Loose { file: file.clone(), line, name: Some(owner.listed.name.clone()), what: said.into(), why: "it's no function, and only those have such lines here".into() });
            } else if let Err(why) = owner.take(inside.map(|_| at), line, said) {
                refuse(format!("the line with `holds:` {why}"));
            }
        }
    }

    /// All functions and values, with the code that they have become.
    pub fn listed(self, unit: &mut Unit, compiled: &[Compiled]) -> Vec<Listed> {
        let here: Vec<&Compiled> = compiled.iter().filter(|one| one.file == self.source.file).collect();
        let mut bodies: Vec<Vec<&Compiled>> = self.written.iter().map(|_| vec![]).collect();
        let (mut twins, mut started, mut starts) = (vec![false; self.written.len()], vec![false; self.written.len()], vec![]);
        for one in here {
            let is_startup = one.class.starts_with("<StartupCode$");
            if one.class.contains('@') {
                continue; // a closure, or an object that a function makes: the core finds those by their places
            }
            let is_in = |written: &Written, line: u32| (written.listed.first..=written.listed.last).contains(&line);
            // The code of all values in a file is one function, and that's one entry for all of them, because each question has its own line
            let values: Vec<usize> = (0..self.written.len()).filter(|at| self.written[*at].is_value && one.lines.iter().any(|line| is_in(&self.written[*at], *line))).collect();
            if let (true, Some(&first)) = (is_startup || one.name == ".cctor", values.first()) {
                values.iter().for_each(|at| started[*at] = true);
                let last = values.iter().map(|at| self.written[*at].listed.last).max().unwrap_or(0);
                let stem = Path::new(&*self.source.file).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let name = if self.written.iter().any(|w| !w.is_value && w.listed.name == stem) { format!("{stem} (top)") } else { stem };
                starts.push(Listed { file: self.source.file.clone(), name, first: self.written[first].listed.first, last, bodies: vec![one.symbol.clone()], is_value: true, ..Listed::default() });
            }
            values.into_iter().filter(|at| self.written[*at].compiled.contains(&one.name)).for_each(|at| bodies[at].push(one));
            let Some(&first) = one.lines.first().filter(|_| !is_startup) else { continue };
            let fits = |written: &Written| !written.is_value && is_in(written, first) && written.compiled.iter().any(|name| is_compiled_from(&one.name, name, written.is_inline));
            let Some(owner) = (0..self.written.len()).filter(|&at| fits(&self.written[at])).max_by_key(|&at| self.written[at].start) else { continue };
            bodies[owner].push(one);
            let is_twin = |at: usize| at != owner && self.written[at].start.0 == self.written[owner].start.0 && self.written[at].start != self.written[owner].start && fits(&self.written[at]);
            twins[owner] |= (0..self.written.len()).any(is_twin);
        }
        // An implicit constructor that only fills fields with closures has no lines in the `.pdb`. Match it by its class name
        let file_id = |unit: &mut Unit| -> u32 {
            unit.files.iter().position(|one| *one == self.source.file).unwrap_or_else(|| {
                unit.files.push(self.source.file.clone());
                unit.files.len() - 1
            }) as u32
        };
        for one in compiled.iter().filter(|one| one.file.is_empty() && one.name == ".ctor" && !one.class.contains('@')) {
            let parts: Vec<&str> = one.class.split(['+', '.']).map(|part| part.split('`').next().unwrap_or(part)).collect();
            let matches = |written: &Written| {
                !written.owner.is_empty()
                    && (written.owner.len() == parts.len() && written.owner.iter().zip(&parts).all(|(a, b)| a == b)
                        || written.is_anon && parts.len() > written.owner.len() && written.owner.iter().zip(&parts[parts.len() - written.owner.len()..]).all(|(a, b)| a == b))
            };
            let owners: Vec<usize> = (0..self.written.len()).filter(|&at| bodies[at].is_empty() && matches(&self.written[at])).collect();
            if let [owner] = owners[..] {
                bodies[owner].push(one);
                let place = FormPlace { file: file_id(unit), line: self.written[owner].listed.first };
                stands_at(unit, &one.symbol, place);
            }
        }
        // One of which nothing is left has none either. Then its name has to be enough, and nobody else may have it
        for one in compiled.iter().filter(|one| one.file.is_empty() && one.name != ".ctor") {
            let fits = |written: &Written| !written.is_value && written.compiled.iter().any(|name| is_compiled_from(&one.name, name, false));
            let owners: Vec<usize> = (0..self.written.len()).filter(|&at| fits(&self.written[at])).collect();
            if let [owner] = owners[..] && bodies[owner].is_empty() && compiled.iter().filter(|other| other.name == one.name).count() == 1 {
                bodies[owner].push(one);
                let place = FormPlace { file: file_id(unit), line: self.written[owner].listed.first };
                stands_at(unit, &one.symbol, place);
            }
        }
        let claimed: FxHashSet<&str> = bodies.iter().flatten().map(|one| &*one.symbol).chain(starts.iter().flat_map(|one| one.bodies.iter().map(|s| &**s))).collect();
        let mut all = vec![];
        for (((mut one, bodies), is_twin), is_started) in self.written.into_iter().zip(bodies).zip(twins).zip(started) {
            if one.is_test || is_started && bodies.is_empty() {
                continue;
            }
            one.listed.bodies = bodies.iter().map(|one| one.symbol.clone()).collect();
            one.listed.hidden = match &bodies[..] {
                _ if one.is_value => None,
                _ if is_twin => Some("another function with this name stands in the same line".into()),
                [] => Some("the compiler has made no code of its own for it".into()),
                all if one.is_inline && all.iter().any(|body| body.is_generic || !one.compiled.contains(&body.name)) => Some("it's inline, so it becomes another function for the types of each call".into()),
                _ => None,
            };
            // A function without a body of its own may still have closures inside its lines. Without a body the core skips those closures and stays silent
            if !one.is_value && one.listed.bodies.is_empty() {
                let orphans: Vec<SymId> = unit.functions.iter().filter(|fun| {
                    fun.is_ours
                        && !claimed.contains(&**unit.name(fun.symbol))
                        && unit.files.get(fun.place.file as usize).is_some_and(|f| *f == self.source.file)
                        && (one.listed.first..=one.listed.last).contains(&fun.place.line)
                }).map(|fun| fun.symbol).collect();
                if !orphans.is_empty() {
                    let name: Text = format!("{}#missing@{}", one.listed.name, one.listed.first).into();
                    let sym = unit.symbol(&name);
                    unit.symbols[sym.at()].is_private = true;
                    let place = FormPlace { file: file_id(unit), line: one.listed.first };
                    let mut steps = vec![Step { place, what: What::Unknown { to: None, kind: Kind::Nothing, why: "the compiler has made no code of its own for it".into(), is_harmless: false } }];
                    for (at, orphan) in orphans.iter().enumerate() {
                        steps.push(Step { place, what: What::Move { to: Reg::new(at), from: Val::Sym(*orphan, 0), plus: 0, by: vec![], within: 0 } });
                    }
                    unit.add_function(Function {
                        symbol: sym,
                        place,
                        is_ours: true,
                        params: vec![],
                        inputs: Ok(vec![]),

                        answer: None,
                        registers: orphans.len() as u32,
                        blocks: vec![Block { params: vec![], steps, end: End::Give(None) }].into(),
                        looks: vec![],
                    });
                    one.listed.bodies.push(name);
                }
            }
            one.find_values(unit, bodies.first().map_or(&Kind::Nothing, |one| &one.gives));
            if one.listed.uses.is_some() {
                asks_itself(unit, &one.listed.bodies);
            }
            all.push(one.listed);
        }
        all.extend(starts);
        all
    }

    /// The same without any code, and why.
    pub fn without_code(self, why: &str) -> Vec<Listed> {
        let limits = |all: Vec<Limit>| all.into_iter().map(|one| Limit { on: if one.on == On::Answer { one.on } else { On::Input(0) }, fits: Fits::Unknown(why.into()), ..one }).collect();
        self.written.into_iter().filter(|one| !one.is_test).map(|one| Listed { hidden: Some(why.into()), limits: limits(one.listed.limits), ..one.listed }).collect()
    }
}

/// Whatever in it has no place gets this one.
fn stands_at(unit: &mut Unit, symbol: &str, place: FormPlace) {
    let symbol = unit.symbol(symbol);
    let Some(fun) = unit.functions.iter_mut().find(|fun| fun.symbol == symbol) else { return };
    fun.is_ours = true;
    if fun.place.line == 0 {
        fun.place = place;
    }
    for step in fun.blocks.iter_mut().flat_map(|block| &mut block.steps).filter(|one| one.place.line == 0) {
        step.place = place;
    }
}

/// If there's a line about what a `GetHashCode` itself uses, a hash that's another number in each run counts there as well.
fn asks_itself(unit: &mut Unit, bodies: &[Text]) {
    let known = [(OWN_SEED, SEED), (OWN_SEED_OF_ANY, SEED_OF_ANY)].map(|one| (Who::Known(unit.symbol(one.0)), Who::Known(unit.symbol(one.1))));
    let symbols: Vec<SymId> = bodies.iter().map(|one| unit.symbol(one)).collect();
    for step in unit.functions.iter_mut().filter(|one| symbols.contains(&one.symbol)).flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
        if let What::Call { who, .. } = &mut step.what && let Some(one) = known.iter().find(|one| one.0 == *who) {
            *who = one.1.clone();
        }
    }
}

/// Members of an interface and those that extend a type are called `System.IDisposable.Dispose` and `Int32.Twice`. What's inline gets a copy
/// `<add>__debug@7` for the types of a call.
fn is_compiled_from(compiled: &str, name: &str, is_inline: bool) -> bool {
    compiled == name
        || !name.starts_with('.') && compiled.strip_suffix(name).is_some_and(|one| one.ends_with('.'))
        || is_inline && (compiled.strip_suffix("$W") == Some(name) || compiled.strip_prefix('<').and_then(|one| one.strip_prefix(name)).is_some_and(|one| one.starts_with(">__debug@")))
}

impl Written {
    fn take(&mut self, inside: Option<Place>, line: u32, said: &str) -> Result<(), String> {
        let (on, value, pattern) = match inside {
            Some(at) if self.answer.is_some_and(|answer| at > answer) => (On::Answer, String::new(), lines::pattern(said)?),
            Some(at) => {
                let which = self.inputs.iter().rposition(|one| one.1 < at).ok_or("stands in front of the inputs. Put it behind the input")?;
                let (name, _, end, has_more) = &self.inputs[which];
                if at >= *end && *has_more {
                    return Err("stands in front of an input. Put it behind the input".into());
                }
                (On::Input(which), name.clone(), lines::pattern(said)?)
            }
            None => match lines::above(said)? {
                Said::Uses(_) if self.listed.uses.is_some() => return Err("is the second one with `uses` here".into()),
                Said::Uses(needs) => {
                    self.listed.uses = Some((line, needs));
                    return Ok(());
                }
                Said::Gives(pattern) => (On::Answer, String::new(), pattern),
                Said::Is(value, pattern) => {
                    let value = value.trim_start_matches('*').to_string();
                    let name = value.split('.').next().unwrap_or("");
                    let which = self.inputs.iter().position(|one| one.0 == name);
                    let which = which.or_else(|| (name == self.itself && !name.is_empty()).then_some(usize::MAX)).ok_or_else(|| format!("is about `{name}`, and that's none of the inputs"))?;
                    (On::Input(which), value, pattern)
                }
                Said::OnlyWhen(what) => {
                    self.listed.limits.push(Limit { line, on: On::Input(usize::MAX), what: format!("only {what}"), fits: Fits::Unknown("`only when` isn't read here".into()) });
                    return Ok(());
                }
            },
        };
        if on == On::Answer && self.listed.gives_nothing {
            return Err("says what the function gives, and it gives nothing".into());
        }
        let what = if on == On::Answer { format!("gives {pattern}") } else { format!("{} is {pattern}", if value.is_empty() { "it" } else { &value }) };
        let ranges = lines::ranges(&pattern).filter(|_| !value.contains('.'));
        self.asks.push((self.listed.limits.len(), value, pattern));
        self.listed.limits.push(Limit { line, on, what, fits: ranges.map_or(Fits::Unknown("".into()), Fits::Ranges) });
        Ok(())
    }

    /// The compiler takes tuples apart and gives patterns names of its own. So the input that a line is about is the one with its name.
    fn find_values(&mut self, unit: &mut Unit, gives: &Kind) {
        let body = self.listed.bodies.first().and_then(|one| (0..unit.symbols.len()).map(SymId::new).find(|at| unit.name(*at) == one)).and_then(|one| unit.functions.iter().position(|fun| fun.symbol == one));
        for (at, value, pattern) in std::mem::take(&mut self.asks) {
            let limit = &mut self.listed.limits[at];
            let Some(body) = body else {
                limit.fits = Fits::Unknown("there's no code of this function".into());
                continue;
            };
            if limit.on != On::Answer {
                let name = value.split('.').next().unwrap_or("");
                let name = if name == self.itself { "this" } else { name };
                let named = unit.functions[body].inputs.as_ref().map(|all| all.iter().enumerate().filter(|one| *one.1.name == *name).map(|one| one.0).collect::<Vec<_>>());
                match named.as_deref() {
                    Ok(&[one]) => limit.on = On::Input(one),
                    _ => {
                        (limit.on, limit.fits) = (On::Input(0), Fits::Unknown(if name.is_empty() { "this input has no name".into() } else { format!("the compiled function has no input `{name}`").into() }));
                        continue;
                    }
                }
            }
            if !matches!(limit.fits, Fits::Ranges(_)) {
                limit.fits = patterns::fits(unit, body, gives, limit.on, &value, &pattern).unwrap_or_else(Fits::Unknown);
            }
        }
    }
}
