//! FOR MEASURING ONLY: writes down the graph of functions and every follow, so that everything can be counted afterwards from one run.
//! HOLDS_COUNTS=FOLDER writes graph-N.txt and follows-N.txt there. HOLDS_COUNTS_EXIT=1: the program is over when the search for needs is.

use super::check::in_parallel;
use super::effects::Effects;
use super::follow::Verdict;
use super::form::{Block, Case, End, Field, Function, Global, Input, Jump, Kind, Part, Reg, Step, SymId, Symbol, Text, Type, Unit, Val, What, Who};
use super::program::{Fun, Program, Target, function, global, names_in};
use super::rules::names_of;
use super::look::{Calls, Does};
use rustc_hash::{FxHashMap, FxHasher};
use std::fmt::Write as _;
use std::hash::Hasher;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

static LOG: Mutex<Option<std::io::BufWriter<std::fs::File>>> = Mutex::new(None);
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// `HOLDS_WITHOUT=5` takes the rules 1 and 4 away. Nobody but this file and the places that ask knows which ones these are.
pub fn without(rule: u32) -> bool {
    static GONE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::env::var("HOLDS_WITHOUT").ok().and_then(|one| one.parse().ok()).unwrap_or(0));
    *GONE & rule != 0
}

/// `HOLDS_COARSE=1`: fewer things stay apart right from the start. That may only lose answers. Whoever is known with it and open without it has found a fault in the model.
pub fn only_coarse() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("HOLDS_COARSE").is_ok_and(|one| one == "1"));
    *ON
}

pub fn folder() -> Option<String> {
    std::env::var("HOLDS_COUNTS").ok()
}

/// What this thread has used of a processor, in microseconds.
pub fn cpu() -> u64 {
    #[repr(C)]
    struct Time { secs: i64, nanos: i64 }
    unsafe extern "C" { fn clock_gettime(which: i32, into: *mut Time) -> i32; }
    let mut now = Time { secs: 0, nanos: 0 };
    unsafe { clock_gettime(3, &mut now) };
    now.secs as u64 * 1_000_000 + now.nanos as u64 / 1000
}

pub fn write(line: std::fmt::Arguments) {
    if let Some(log) = LOG.lock().unwrap().as_mut() {
        _ = writeln!(log, "{line}");
    }
}

/// What comes out for each function that somebody asks about. HOLDS_COUNTS_EXIT=N: if there are more than N of them, the program is over then.
pub fn answers(program: &Program, units: &[Arc<Unit>], whole: &FxHashMap<Fun, super::needs::Whole>) {
    let Some(to) = folder() else { return };
    let mut lines: Vec<String> = whole.iter().map(|(fun, one)| {
        let here = function(&units[fun.0 as usize], *fun);
        let file = units[fun.0 as usize].files.get(here.place.file as usize).map_or("", |one| one);
        format!("{file}:{}\t{}\t{:?}\t{}", here.place.line, program.shown(units[fun.0 as usize].name(here.symbol)).replace(['\t', '\n'], " "), one.needs, one.open.as_deref().unwrap_or("-").replace(['\t', '\n'], " "))
    }).collect();
    lines.sort();
    let run = RUNS.load(Ordering::Relaxed).saturating_sub(1);
    _ = std::fs::write(format!("{to}/answers-{run}.txt"), lines.join("\n") + "\n");
    memory(&format!("run {run}: answers for {} functions", lines.len()));
    if std::env::var("HOLDS_COUNTS_EXIT").ok().and_then(|one| one.parse::<usize>().ok()).is_some_and(|most| lines.len() > most) {
        std::process::exit(0);
    }
}

/// Writes down what the program has of memory now, and the most that it has ever had.
pub fn memory(what: &str) {
    write_memory(what);
    if std::env::var_os("HOLDS_COUNTS_TRIM").is_some() {
        crate::alone::give_back();
        write_memory(&format!("{what}, after the allocator has given back what's free"));
    }
}

fn write_memory(what: &str) {
    let Some(to) = folder() else { return };
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| text.lines().find_map(|one| one.strip_prefix(name)).map_or(0, |one| one.trim().trim_end_matches(" kB").trim().parse::<u64>().unwrap_or(0) / 1024);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{to}/memory.txt")) {
        _ = writeln!(file, "{what}: {} MB now, {} MB at most, {} s of CPU", of("VmRSS:"), of("VmHWM:"), process_cpu());
    }
}

fn process_cpu() -> u64 {
    let text = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let all: Vec<u64> = text.rsplit(')').next().unwrap_or_default().split_whitespace().skip(11).take(2).filter_map(|one| one.parse().ok()).collect();
    all.iter().sum::<u64>() / 100
}

pub fn end() {
    if let Some(mut log) = LOG.lock().unwrap().take() {
        _ = log.flush();
    }
}

/// The content without the numbers of names: those become the number of the name in the order in which they turn up.
fn content(text: &str, at: &FxHashMap<SymId, usize>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(here) = ["Sym(", "Known("].iter().filter_map(|one| rest.find(one).map(|at| at + one.len())).min() {
        out.push_str(&rest[..here]);
        rest = &rest[here..];
        let many = rest.bytes().take_while(u8::is_ascii_digit).count();
        match rest[..many].parse().ok().and_then(|one| at.get(&SymId::new(one))) {
            Some(number) => _ = write!(out, "#{number}"),
            None => out.push_str(&rest[..many]),
        }
        rest = &rest[many..];
    }
    out + rest
}

fn hash(text: &str) -> u64 {
    let mut hasher = FxHasher::default();
    hasher.write(text.as_bytes());
    let one = hasher.finish();
    one ^ one >> 29
}

fn name_of(program: &Program, units: &[Arc<Unit>], unit: u32, name: SymId) -> String {
    program.shown(units[unit as usize].name(name)).to_string()
}

/// Which names does it mention, in order, each once?
fn in_order(see: impl FnOnce(&mut dyn FnMut(SymId))) -> (Vec<SymId>, FxHashMap<SymId, usize>) {
    let (mut all, mut at) = (vec![], FxHashMap::default());
    see(&mut |name| _ = at.entry(name).or_insert_with(|| { all.push(name); all.len() - 1 }));
    (all, at)
}

pub fn target(one: Target) -> String {
    match one {
        Target::Fun(Fun(unit, at)) => format!("F{unit}.{at}"),
        Target::Glob(super::program::Glob(unit, at)) => format!("G{unit}.{at}"),
        Target::Outside => "O".into(),
    }
}

/// `next`: what each one leads to, calls first and then what's mentioned. `is_open`: open by itself.
pub fn graph(program: &Program, units: &[Arc<Unit>], order: &[Target], next: impl Fn(Target) -> (Vec<Target>, Vec<Target>, bool) + Sync) {
    let Some(to) = folder() else { return };
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    if std::env::var_os("HOLDS_COUNTS_GRAPH").is_none() {
        _ = std::fs::create_dir_all(&to);
        memory(&format!("run {run}: before the search, {} nodes", order.len()));
        if order.len() > 1000 && std::env::var_os("HOLDS_WEIGH").is_some() {
            weigh(units, order);
            std::process::exit(0);
        }
        *LOG.lock().unwrap() = std::fs::File::create(format!("{to}/follows-{run}.txt")).ok().map(std::io::BufWriter::new);
        return;
    }
    _ = std::fs::create_dir_all(&to);
    let lines = in_parallel(order, |one| {
        let (calls, mentions, is_open) = next(*one);
        let mut line = String::new();
        let (unit, names, own);
        match *one {
            Target::Fun(fun) => {
                let here = &units[fun.0 as usize];
                let function = function(here, fun);
                unit = fun.0;
                let (all, at) = in_order(|mut see| names_of(function, &mut see));
                let mut text = format!("{:?}", function.params);
                for block in &function.blocks {
                    _ = write!(text, "|{:?}", block.params);
                    block.steps.iter().for_each(|one| _ = write!(text, ";{:?}", one.what));
                    match &block.end {
                        End::Crash(_, thrown) => _ = write!(text, ">crash {thrown:?}"),
                        other => _ = write!(text, ">{other:?}"),
                    }
                }
                own = hash(&content(&text, &at));
                // What the types say isn't read any more, but the columns stay for the scripts
                let (slots, plain, unknown) = (function.params.iter().filter(|one| one.1 != Kind::Nothing).count(), 0, 0);
                let gives = function.gives();
                let answer = match (function.answer, &gives) { (_, Some(Kind::Nothing)) => "nothing", (Some(_), _) => "code", (None, None) => "never", (None, Some(_)) => "unknown" };
                // Its own questions
                let (mut by_value, mut now, mut always, mut crash, mut nobody_knows, mut waits, mut strange) = (0, 0, 0, 0, 0, 0, 0);
                for step in function.blocks.iter().flat_map(|one| &one.steps) {
                    match &step.what {
                        What::Call { who: Who::Value(_), .. } => by_value += 1,
                        What::Call { who: Who::Known(name), .. } => {
                            let is_outside = match program.target(fun.0, *name) { Target::Outside => true, Target::Glob(_) => false, Target::Fun(one) => !super::program::function(&units[one.0 as usize], one).is_ours && program.outside(here.name(*name)).is_some() };
                            if is_outside {
                                match program.outside(here.name(*name)) {
                                    None => nobody_knows += 1,
                                    Some(one) if one.open.is_some() => nobody_knows += 1,
                                    Some(one) => {
                                        waits += !one.is_alone as u32;
                                        if one.calls != Calls::Nobody { if matches!(one.does, Does::Crashes) { crash += 1 } else if one.calls == Calls::Now { now += 1 } else { always += 1 } }
                                    }
                                }
                            }
                        }
                        What::Unknown { is_harmless: false, .. } => strange += 1,
                        _ => {}
                    }
                }
                let steps: usize = function.blocks.iter().map(|one| one.steps.len()).sum();
                _ = write!(line, "{} ours={} steps={steps} slots={slots} plain={plain} untyped={unknown} answer={answer} value={by_value} now={now} always={always} crash={crash} nobody={nobody_knows} waits={waits} strange={strange} open={} own={own:016x}", target(*one), function.is_ours as u8, is_open as u8);
                names = all;
            }
            Target::Glob(glob) => {
                unit = glob.0;
                let global = global(&units[glob.0 as usize], glob);
                let (all, at) = in_order(|see| global.parts.iter().for_each(|part| names_in(&part.1, &mut |name| see(name))));
                own = hash(&content(&format!("{} {} {} {:?}", global.size, global.is_constant, global.may_get_code, global.parts), &at));
                _ = write!(line, "{} constant={} code={} open={} own={own:016x}", target(*one), global.is_constant as u8, global.may_get_code as u8, is_open as u8);
                names = all;
            }
            Target::Outside => return String::new(),
        }
        _ = write!(line, "\tC");
        calls.iter().for_each(|one| _ = write!(line, " {}", target(*one)));
        _ = write!(line, "\tM");
        mentions.iter().for_each(|one| _ = write!(line, " {}", target(*one)));
        // For the hash of everything below: each name by what it means, or by itself
        _ = write!(line, "\tN");
        for name in names {
            let there = program.target(unit, name);
            if there == Target::Outside { _ = write!(line, " o{:x}", hash(units[unit as usize].name(name))) } else { _ = write!(line, " {}", target(there)) }
        }
        let symbol = match *one { Target::Fun(fun) => function(&units[fun.0 as usize], fun).symbol, Target::Glob(glob) => global(&units[glob.0 as usize], glob).symbol, Target::Outside => SymId::new(0) };
        _ = write!(line, "\t{}", name_of(program, units, unit, symbol).replace(['\t', '\n'], " "));
        line
    });
    if let Ok(file) = std::fs::File::create(format!("{to}/graph-{run}.txt")) {
        let mut file = std::io::BufWriter::new(file);
        lines.iter().for_each(|one| _ = writeln!(file, "{one}"));
        _ = file.flush();
    }
    drop(lines);
    memory(&format!("run {run}: before the search, {} nodes", order.len()));
    *LOG.lock().unwrap() = std::fs::File::create(format!("{to}/follows-{run}.txt")).ok().map(std::io::BufWriter::new);
}

/// One follow of one function.
#[allow(clippy::too_many_arguments)]
pub fn followed(fun: Fun, is_coarse: bool, work: u64, cpu: u64, passes: u32, verdict: Verdict, is_done: bool, sizes: (usize, usize), applied: u32, effects: Option<&Effects>, later: usize) {
    let (told, noted, pieces) = effects.map_or((0, 0, 0), |one| (one.rooms.len(), one.calls.len(), one.pieces.len()));
    write(format_args!("R F{}.{} coarse={} work={work} cpu={cpu} passes={passes} strange={} table={} handed={} much={} done={} own={} behind={} applied={applied} told={told} pieces={pieces} noted={noted} later={later}", fun.0, fun.1, is_coarse as u8, verdict.is_strange as u8, verdict.is_table as u8, verdict.is_handed as u8, verdict.is_much as u8, is_done as u8, sizes.0, sizes.1));
}

/// What the units weigh, part by part.
pub struct Weight {
    seen: rustc_hash::FxHashSet<usize>,
    pub parts: std::collections::BTreeMap<&'static str, (usize, usize)>,
}

impl Weight {
    fn add(&mut self, what: &'static str, bytes: usize, many: usize) {
        let one = self.parts.entry(what).or_default();
        one.0 += bytes;
        one.1 += many;
    }

    fn text(&mut self, what: &'static str, one: &Text) {
        if !one.is_empty() && self.seen.insert(one.as_ptr() as usize) {
            self.add(what, one.len() + 16 + 8, 1);
        }
    }

    fn kind(&mut self, what: &'static str, one: &Kind) {
        if let Kind::Many(all, _) = one && self.seen.insert(all.as_ptr() as usize) {
            self.add(what, 16 + size_of_val(&**all), 1);
            all.iter().for_each(|one| self.kind(what, &one.1));
        }
    }

    fn val(&mut self, what: &'static str, one: &Val) {
        match one {
            Val::Many(all) => if self.seen.insert(all.as_ptr() as usize) {
                self.add(what, 16 + size_of_val(&**all), 1);
                all.iter().for_each(|one| self.val(what, one));
            },
            Val::Undefined(kind) => self.kind(what, kind),
            Val::Unknown(kind, why) => {
                self.kind(what, kind);
                self.text(what, why);
            }
            _ => {}
        }
    }

    fn jump(&mut self, one: &Jump) {
        self.add("steps: jumps", one.with.capacity() * size_of::<Val>(), 1);
        one.with.iter().for_each(|one| self.val("steps: values behind", one));
    }

    fn fields(&mut self, all: &Vec<Field>) {
        self.add("types: fields", all.capacity() * size_of::<Field>(), all.len());
        all.iter().for_each(|one| self.text("types: names", &one.name));
    }

    pub fn unit(&mut self, unit: &Unit, is_used: impl Fn(u32) -> bool) {
        const IN: &str = "steps: values behind";
        self.add("symbols", unit.symbols.capacity() * size_of::<Symbol>(), unit.symbols.len());
        unit.symbols.iter().for_each(|one| self.text("symbols: names", &one.name));
        self.add("index", unit.index.capacity() * (size_of::<(Text, SymId)>() + 1), unit.index.len());
        unit.index.keys().for_each(|one| self.text("symbols: names", one));
        self.add("files", unit.files.capacity() * size_of::<Text>(), unit.files.len());
        unit.files.iter().for_each(|one| self.text("files", one));
        self.add("types", unit.types.capacity() * size_of::<Type>(), unit.types.len());
        for one in &unit.types {
            match one {
                Type::Struct { name, fields, .. } => {
                    self.text("types: names", name);
                    self.fields(fields);
                }
                Type::Choice { name, cases, .. } => {
                    self.text("types: names", name);
                    self.add("types: cases", cases.capacity() * size_of::<Case>(), cases.len());
                    for one in cases {
                        self.text("types: names", &one.name);
                        self.fields(&one.fields);
                    }
                }
                Type::Unknown { why, .. } => self.text("types: names", why),
                _ => {}
            }
        }
        self.add("globals", unit.globals.capacity() * size_of::<Global>(), unit.globals.len());
        for one in &unit.globals {
            self.add("globals: what's in them", one.parts.capacity() * size_of::<(u64, Val, Kind)>(), one.parts.len());
            for (_, val, kind) in &one.parts {
                self.val("globals: what's in them", val);
                self.kind("globals: what's in them", kind);
            }
        }
        self.add("functions", unit.functions.capacity() * size_of::<Function>(), unit.functions.len());
        for (at, one) in unit.functions.iter().enumerate() {
            self.add("functions: inputs", one.params.capacity() * size_of::<(Reg, Kind)>(), 1);
            // Its code is still packed, so it weighs next to nothing
            if one.blocks.is_packed() {
                continue;
            }
            if let Ok(inputs) = &one.inputs {
                self.add("functions: inputs", inputs.capacity() * size_of::<Input>() + inputs.iter().map(|one| one.parts.capacity() * size_of::<Part>()).sum::<usize>(), 0);
                inputs.iter().for_each(|one| self.text("functions: inputs", &one.name));
            }
            self.add("blocks", one.blocks.capacity() * size_of::<Block>() + one.blocks.iter().map(|one| one.params.capacity() * size_of::<(Reg, Kind)>()).sum::<usize>(), one.blocks.len());
            let steps = one.blocks.iter().map(|one| one.steps.len()).sum::<usize>();
            if is_used(at as u32) { self.add("steps that the search looks at", steps * size_of::<Step>(), steps) } else { self.add("steps that nobody looks at", steps * size_of::<Step>(), steps) }
            for block in &one.blocks {
                self.add("steps: room that nobody uses", (block.steps.capacity() - block.steps.len()) * size_of::<Step>(), 0);
                match &block.end {
                    End::Goto(one) => self.jump(one),
                    End::If { yes, no, .. } => {
                        self.jump(yes);
                        self.jump(no);
                    }
                    End::Switch { cases, other, .. } => {
                        self.add("steps: jumps", cases.capacity() * size_of::<(u128, Jump)>(), 0);
                        cases.iter().for_each(|one| self.jump(&one.1));
                        self.jump(other);
                    }
                    _ => {}
                }
                for one in &block.steps {
                    match &one.what {
                        What::Math { a, b, .. } | What::Compare { a, b, .. } | What::FloatMath { a, b, .. } | What::FloatCompare { a, b, .. } => [a, b].into_iter().for_each(|one| self.val(IN, one)),
                        What::Turn { a, .. } => self.val(IN, a),
                        What::Choose { kind, when, yes, no, .. } => {
                            self.kind(IN, kind);
                            [when, yes, no].into_iter().for_each(|one| self.val(IN, one));
                        }
                        What::Pick { from, at, .. } => {
                            self.val(IN, from);
                            self.add(IN, at.capacity() * 4, 1);
                        }
                        What::Put { into, at, val, .. } => {
                            self.val(IN, into);
                            self.val(IN, val);
                            self.add(IN, at.capacity() * 4, 1);
                        }
                        What::Move { from, by, .. } => {
                            self.val(IN, from);
                            self.add(IN, by.capacity() * size_of::<(Val, i64)>(), 1);
                        }
                        What::Load { kind, at, .. } => {
                            self.kind(IN, kind);
                            self.val(IN, at);
                        }
                        What::Store { kind, val, at, .. } => {
                            self.kind(IN, kind);
                            self.val(IN, val);
                            self.val(IN, at);
                        }
                        What::Call { kind, args, if_crash, .. } => {
                            self.kind(IN, kind);
                            self.add("steps: what calls hand over", args.capacity() * size_of::<(Val, Kind)>(), args.len());
                            for (val, kind) in args {
                                self.val(IN, val);
                                self.kind(IN, kind);
                            }
                            if let Some(one) = if_crash { self.jump(one) }
                        }
                        What::Unknown { kind, why, .. } => {
                            self.kind(IN, kind);
                            self.text(IN, why);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

pub fn weigh(units: &[Arc<Unit>], order: &[Target]) {
    let used: rustc_hash::FxHashSet<Fun> = order.iter().filter_map(|one| if let Target::Fun(fun) = one { Some(*fun) } else { None }).collect();
    let mut all = Weight { seen: Default::default(), parts: Default::default() };
    for (at, unit) in units.iter().enumerate() {
        all.unit(unit, |one| used.contains(&Fun(at as u32, one)));
    }
    let mut parts: Vec<_> = all.parts.into_iter().collect();
    parts.sort_by_key(|one| std::cmp::Reverse(one.1.0));
    let sum = parts.iter().map(|one| one.1.0).sum::<usize>();
    memory(&format!("{} units weigh {} MB. A step has {} bytes, a value {}, a kind {}", units.len(), sum >> 20, size_of::<Step>(), size_of::<Val>(), size_of::<Kind>()));
    for (what, (bytes, many)) in parts {
        memory(&format!("   {:6} MB  {what}: {many}", bytes >> 20));
    }
}

/// FOR MEASURING ONLY. So much memory the program has right now, and the most that it has ever had.
pub fn memory_now() -> String {
    let all = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| all.lines().find_map(|one| one.strip_prefix(name)).and_then(|one| one.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    format!("{} MB now, {} MB at most", of("VmRSS:"), of("VmHWM:"))
}
