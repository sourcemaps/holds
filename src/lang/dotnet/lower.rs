//! Turns the code of methods into the core's form. Each generic function gets a body for itself, in which its types stay unknown, and one more for
//! each kind of types that somebody in the project calls it with. Small functions of the library are taken along in the same way.

mod steps;

use super::code::{self, Does, Op, op};
use super::hash;
use super::hooks::Hook;
use super::library;
use super::meta::*;
use super::outsiders;
use super::shape::{ADDRESS, ALIKE, COUNT, FIELDS, HEAD, NUMBER, Shapes, TABLE, Types, number_of, zero};
use super::world::*;
use crate::core::form::*;
use crate::core::needs::{vals_at_end, vals_of};
use crate::core::program::names_in;
use crate::core::words::Needs;
use crate::lang::Outside;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;

const INT: Ty = Ty::Plain(plain::INT);
const LONG: Ty = Ty::Plain(0x0A);
const NATIVE: Ty = Ty::Plain(plain::NATIVE);
const OBJECT: Ty = Ty::Plain(plain::OBJECT);
const WHERE: Place = Place { file: 0, line: 0 };

/// A function of the project, for whoever looks for the code behind a name in the source.
pub struct Lowered {
    pub method: Method,
    pub symbol: Text,
    pub gives: Kind,
    /// Blocks where a start is only called because somebody wants something lazy that it makes.
    pub lazy_starts: Vec<BlockId>,
}

/// Makes one unit.
pub struct Maker<'a> {
    pub shapes: &'a mut Shapes,
    pub unit: Unit,
    pub made: Vec<Lowered>,
    /// The project's own assembly, if this isn't only for one function of the library.
    ours: Vec<u32>,
    types: FxHashMap<Ty, TypeId>,
    todo: Vec<Method>,
    seen: FxHashSet<Method>,
    tables: Vec<(Ty, SymId)>,
    /// Functions in which it matters whether something is null.
    asks_for_null: FxHashSet<Key>,
    /// Methods that somebody calls through an object.
    called: Vec<Method>,
    tests: Vec<(Ty, SymId)>,
    /// The number of each file of the `.pdb` in this unit.
    files: Vec<u32>,
    /// The static fields with something lazy in them, and what makes it: a closure that has caught nothing, or none, and the function. `None`: nobody knows.
    lazies: FxHashMap<(Key, usize), Option<(Option<Op>, Method)>>,
    /// Where the objects of a class are made, for closures without lines of their own.
    places: FxHashMap<Key, Place>,
    copied: FxHashMap<Key, bool>,
    /// Functions of the library that a proof may look into later, and that were searched for what they call through an object.
    searched: FxHashSet<Method>,
    /// There was too much to search, so the tables get everything.
    is_cut: bool,
    /// The static fields, what lies in them, and whether only their class can write them.
    statics: Vec<(SymId, Kind, bool)>,
}

/// All functions of the project's assemblies.
pub fn project(shapes: &mut Shapes, at: &[u32], file: &dyn Fn(&str) -> Text) -> (Unit, Vec<Lowered>) {
    let mut before = 0;
    loop {
        let made = project_once(shapes, at, file, &mut before);
        if shapes.changed.len() == before {
            return made;
        }
        // A constructor also writes into objects that others have, and too much was known about those
        shapes.laid.clear();
    }
}

fn project_once(shapes: &mut Shapes, at: &[u32], file: &dyn Fn(&str) -> Text, changed: &mut usize) -> (Unit, Vec<Lowered>) {
    shapes.finished_calls.clear();
    let mut maker = Maker::new(shapes, at);
    maker.files = maker.shapes.world.documents().iter().map(|one| {
        let name = file(one);
        let known = maker.unit.files.iter().position(|one| *one == name);
        known.unwrap_or_else(|| {
            maker.unit.files.push(name);
            maker.unit.files.len() - 1
        }) as u32
    }).collect();
    let rows = |maker: &Maker, table: u32| -> Vec<Key> { at.iter().flat_map(|at| (1..=maker.shapes.world.all[*at as usize].image.rows(table)).map(|row| (*at, row))).collect() };
    maker.shapes.own = rows(&maker, TYPE_DEF);
    let all: Vec<Method> = rows(&maker, METHOD).into_iter().map(|one| maker.shapes.world.whole(one)).collect();
    all.iter().for_each(|one| maker.look_at(one, true));
    if maker.shapes.writes_fields {
        maker.shapes.laid.clear(); // nothing in there stays as it is
    }
    if !maker.shapes.is_closed {
        for (key, index) in maker.shapes.fields_for_others() {
            let field = &maker.shapes.world.class(key).fields[index];
            if !field.is_static() && field.flags & flag::INIT_ONLY == 0 {
                maker.shapes.changed.insert((key, index));
            }
        }
    }
    *changed = maker.shapes.changed.len();
    for one in all {
        let row = maker.shapes.world.row(one.key);
        let class = maker.shapes.world.class((one.key.0, row.class));
        if row.address == 0 || class.name.ends_with("@DebugTypeProxy") {
            continue;
        }
        let symbol = maker.symbol(&one);
        // Nobody asks for the start of a closure that's there only once, or for one that only leads to another
        let is_start = maker.shapes.world.start_of(&one.of).is_some_and(|start| start.key == one.key) && class.fields.iter().all(|one| &*one.name != "@_instance");
        if class.generic == 0 && (is_start || class.name.starts_with("<StartupCode$") && matches!(&*row.name, "main@" | "staticInitialization@")) {
            maker.begins(symbol);
        }
    }
    maker.finish()
}

/// One function of the library.
pub fn single(shapes: &mut Shapes, method: &Method) -> Option<Unit> {
    let mut maker = Maker::new(shapes, &[]);
    maker.seen.insert(method.clone());
    maker.todo.push(method.clone());
    let (unit, _) = maker.finish();
    (!unit.functions.is_empty()).then_some(unit)
}

impl<'a> Maker<'a> {
    fn new(shapes: &'a mut Shapes, ours: &[u32]) -> Maker<'a> {
        let unit = Unit { files: vec!["".into()], ..Unit::default() };
        Maker { shapes, unit, made: vec![], ours: ours.into(), types: FxHashMap::default(), todo: vec![], seen: FxHashSet::default(), tables: vec![], asks_for_null: FxHashSet::default(), called: vec![], tests: vec![], files: vec![], lazies: FxHashMap::default(), places: FxHashMap::default(), copied: FxHashMap::default(), searched: FxHashSet::default(), is_cut: false, statics: vec![] }
    }

    fn is_ours(&self, at: u32) -> bool {
        self.ours.contains(&at)
    }

    /// This one runs once, before anybody reads what it writes.
    fn begins(&mut self, symbol: SymId) {
        if !self.unit.begins.contains(&symbol) {
            self.unit.begins.push(symbol);
        }
    }

    /// Something of the project or of a package. What the methods of .NET's own classes do is only asked where somebody calls them.
    fn is_of_people(&self, at: u32) -> bool {
        self.shapes.world.all[at as usize].whose != Whose::System
    }

    /// Which fields change after their object was made, and where closures are made. A constructor is thought to write only into what it makes, unless
    /// nobody could read it. Whoever reads it sees whether that's true.
    fn look_at(&mut self, one: &Method, is_read: bool) {
        let Some(body) = self.shapes.world.code(one.key) else { return };
        let (env, lines) = (self.shapes.world.env(one), self.shapes.world.lines(one.key));
        let row = self.shapes.world.row(one.key);
        for (at, step) in body.ops.iter().enumerate() {
            match step.code {
                op::STFLD | op::LDFLDA if body.ops.get(at + 1).is_none_or(|next| step.code == op::STFLD || next.code != op::LDFLD) => {
                    if let Member::Field(of, index) = self.shapes.world.member(&env, step.arg as u32)
                        && let Some(key) = self.shapes.world.key(&of)
                        && !(is_read && *row.name == *".ctor" && of == one.of)
                    {
                        self.shapes.changed.insert((key, index));
                    }
                }
                op::STSFLD | op::LDSFLDA => {
                    if let Member::Field(of, index) = self.shapes.world.member(&env, step.arg as u32)
                        && let Some(key) = self.shapes.world.key(&of).filter(|one| self.is_ours(one.0))
                        && let ty = self.shapes.world.class(key).fields[index].ty.clone()
                        && self.shapes.world.is_system(&ty, &["System.Lazy`1"])
                    {
                        let made = if step.code == op::STSFLD && *row.name == *".cctor" { self.lazy_before(&env, &body, at) } else { None };
                        // Somebody else could put another one there
                        let is_known = made.is_some() && !self.lazies.contains_key(&(key, index)) && self.shapes.world.class(key).generic == 0 && !self.shapes.fields_for_others().contains(&(key, index));
                        self.lazies.insert((key, index), made.filter(|_| is_known));
                    }
                }
                op::CALL | op::CALLVIRT if self.is_ours(one.key.0) && !self.shapes.writes_fields => {
                    if let Member::Method(called) = self.shapes.world.member(&env, step.arg as u32)
                        && let Some(class) = self.shapes.world.class_of(&called.of).filter(|one| one.whose == Whose::System)
                    {
                        self.shapes.writes_fields = library::writes_fields(&class.name, &self.shapes.world.row(called.key).name);
                    }
                }
                op::NEWOBJ | op::LDSFLD | 0xFE15 => {
                    let class = match (step.code, self.shapes.world.member(&env, step.arg as u32)) {
                        (0xFE15, _) => self.shapes.world.ty(&env, step.arg as u32),
                        (_, Member::Method(one)) => one.of,
                        (_, Member::Field(of, _)) => of,
                        _ => continue,
                    };
                    let (document, line) = lines.at(step.at);
                    if let Some(key) = self.shapes.world.key(&class).filter(|_| line > 0) {
                        let file = self.files.get(document.wrapping_sub(1) as usize).copied().unwrap_or(0);
                        self.places.entry(key).or_insert(Place { file, line });
                    }
                }
                _ => {}
            }
        }
    }

    /// The steps right before this one make something lazy.
    fn lazy_before(&mut self, env: &Env, body: &code::Body, mut at: usize) -> Option<(Option<Op>, Method)> {
        let leaders = body.leaders();
        let mut back = || {
            let is_alone = !leaders.contains(&body.ops[at].at);
            at = at.checked_sub(1).filter(|_| is_alone)?;
            Some(&body.ops[at])
        };
        let ours = &self.ours;
        let world = &mut self.shapes.world;
        let mut one = back()?;
        if one.code == op::DUP {
            one = back()?;
        }
        let Member::Method(made) = world.member(env, one.arg as u32) else { return None };
        let class = world.class_of(&made.of)?;
        if one.code == op::CALL && *class.name == *"Microsoft.FSharp.Control.LazyExtensions" {
            let closure = back().filter(|one| one.code == op::LDSFLD)?;
            let Member::Field(of, index) = world.member(env, closure.arg as u32) else { return None };
            let (key, class) = (world.key(&of)?, world.class_of(&of)?);
            let run = class.methods.clone().find(|at| *world.row((key.0, *at)).name == *"Invoke")?;
            return (&*class.fields[index].name == "@_instance" && args_of(&of).is_empty()).then(|| (Some(closure.clone()), Method { key: (key.0, run), of, args: [].into() }));
        }
        let takes = world.row(made.key).sig.takes.clone();
        if one.code != op::NEWOBJ || *class.name != *"System.Lazy`1" || !takes.first().is_some_and(|one| world.class_of(one).is_some_and(|one| &*one.name == "System.Func`1")) {
            return None;
        }
        one = back()?;
        if takes.len() == 2 {
            // whether several threads may make it at once
            one = if (0x15..=op::LDC_I4).contains(&one.code) { back()? } else { return None };
        }
        let run = back().filter(|two| one.code == op::NEWOBJ && two.code == op::LDFTN)?;
        let Member::Method(run) = world.member(env, run.arg as u32) else { return None };
        back().filter(|one| one.code == 0x14 && !world.row(run.key).sig.has_this && ours.contains(&run.key.0) && run.args.is_empty() && args_of(&run.of).is_empty()).map(|_| (None, run))
    }

    /// Everything that's still missing: functions that others have called, tables, and tests for classes.
    fn finish(mut self) -> (Unit, Vec<Lowered>) {
        let mut inside: FxHashMap<SymId, BTreeMap<u64, SymId>> = FxHashMap::default();
        loop {
            while let Some(one) = self.todo.pop() {
                self.function(&one);
            }
            for one in std::mem::take(&mut self.shapes.has_table) {
                self.table(&one);
            }
            let before = (self.tables.len(), self.called.len(), self.is_cut);
            for at in 0..self.tables.len() {
                let (ty, table) = self.tables[at].clone();
                let more = [library::IN_MEMORY, library::AS_USUAL].into_iter().find(|one| self.unit.name(table).ends_with(one)).unwrap_or("");
                for (slot, runs) in self.methods_of(&ty) {
                    let row = self.shapes.world.row(runs.key);
                    let is_so = if more == library::IN_MEMORY { library::is_quiet_in_memory(&row) } else { !more.is_empty() && matches!(&*row.name, "ToString" | "TryFormat") && self.shapes.world.is_system(&runs.of, &["System.DateTime"]) };
                    let symbol = if is_so { self.unit.symbol(&format!("{}{more}", self.shapes.world.symbol(&runs))) } else { self.symbol(&runs) };
                    let symbol = if self.shapes.is_struct(&runs.of) { self.for_a_box(&runs, symbol) } else { symbol };
                    inside.entry(table).or_default().insert(slot, symbol);
                }
            }
            if self.todo.is_empty() && before == (self.tables.len(), self.called.len(), self.is_cut) {
                break;
            }
        }
        let code = self.unit.add_type(Type::Code);
        let mut slots: Vec<u64> = self.called.iter().map(|one| self.shapes.world.slot(one)).collect();
        slots.sort_unstable();
        slots.dedup();
        if slots.is_empty() {
            slots.push(0); // even with no `callvirt` here, an object's table still holds code that the library may call
        }
        for one in &mut self.unit.types {
            if let Type::Struct { name, fields, .. } = one
                && name.starts_with(TABLE)
            {
                *fields = slots.iter().map(|at| Field { name: "$method".into(), at: *at, ty: code }).collect();
            }
        }
        for (_, table) in std::mem::take(&mut self.tables) {
            let parts: Vec<_> = inside.remove(&table).into_iter().flatten().map(|(at, one)| (at, Val::Sym(one, 0), Kind::Address)).collect();
            let size = parts.last().map_or(8, |one| one.0 + 8);
            self.unit.add_global(Global { symbol: table, size, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
        }
        for (ty, symbol) in std::mem::take(&mut self.tests) {
            let mut cases = vec![];
            for (number, is) in self.shapes.which_are(&ty) {
                if let Some(is) = is {
                    cases.push((number as u128, Jump { to: BlockId::new(if is { 1 } else { 2 }), with: vec![] }));
                }
            }
            let give = |what: Option<Val>, steps| Block { params: vec![], steps, end: End::Give(what) };
            let why = format!("is or isn't a {}", self.shapes.world.shown(&ty)).into();
            let unknown = Step { place: WHERE, what: What::Unknown { to: Some(Reg::new(1)), kind: Kind::Num(1), why, is_harmless: true } };
            let first = Block { params: vec![], steps: vec![], end: End::Switch { on: Val::Reg(Reg::new(0)), bits: 32, cases, other: Jump { to: BlockId::new(3), with: vec![] } } };
            let blocks = vec![first, give(Some(Val::Num(1, 1)), vec![]), give(Some(Val::Num(0, 1)), vec![]), give(Some(Val::Reg(Reg::new(1))), vec![unknown])];
            self.unit.add_function(Function { symbol, place: WHERE, is_ours: false, params: vec![(Reg::new(0), Kind::Num(32))], inputs: Err("it's made up".into()), answer: None, registers: 2, blocks: blocks.into(), looks: vec![] });
        }
        if !self.ours.is_empty() {
            if !self.shapes.is_closed {
                self.outsiders();
            }
            self.by_reflection();
            self.unit.assumed = outsiders::assumed(self.shapes, &self.unit, &self.made, &self.asks_for_null);
        }
        (self.unit, self.made)
    }

    /// Stands for everybody who has the finished library: they write the static fields that they can write.
    fn outsiders(&mut self) {
        let mut steps = vec![];
        for (key, index) in self.shapes.fields_for_others() {
            let (of, field) = (self.shapes.world.itself(key), &self.shapes.world.class(key).fields[index]);
            if field.is_static() && field.flags & flag::INIT_ONLY == 0 {
                let name = format!("{}.{}", self.shapes.world.shown(&of), field.name);
                let (at, kind) = (Val::Sym(self.unit.symbol(&name), 0), self.shapes.kind(&field.ty));
                let val = Val::Unknown(kind.clone(), "is something that others may have put there".into());
                steps.push(Step { place: WHERE, what: What::Store { kind, val, at, null_crashes: false, is_head: false } });
            }
        }
        if !steps.is_empty() {
            let symbol = self.unit.symbol("what others do");
            self.unit.add_function(Function { symbol, place: WHERE, is_ours: false, params: vec![], inputs: Ok(vec![]), answer: None, registers: 0, blocks: vec![Block { params: vec![], steps, end: End::Give(None) }].into(), looks: vec![] });
        }
    }

    /// Stands for what the project does by reflection. Nobody here follows which field that is, so it can be each static one that has more behind it than itself. If
    /// it also writes them, there can be something else in each of them.
    fn by_reflection(&mut self) {
        let (reads, writes) = (self.shapes.reads_fields || self.shapes.writes_fields, self.shapes.writes_fields);
        let reflects = self.unit.symbol(library::REFLECTION);
        let mut steps = vec![];
        for (symbol, kind, is_fixed) in std::mem::take(&mut self.statics) {
            let (at, leads_on) = (Val::Sym(symbol, 0), match &kind {
                Kind::Address => true,
                Kind::Many(parts, _) => parts.iter().any(|one| one.1 == Kind::Address),
                _ => false,
            });
            if writes && !is_fixed {
                let val = Val::Unknown(kind.clone(), "is something that reflection may have put there".into());
                steps.push(Step { place: WHERE, what: What::Store { kind, val, at: at.clone(), null_crashes: false, is_head: false } });
            }
            if reads && leads_on {
                steps.push(Step { place: WHERE, what: What::Call { to: None, kind: Kind::Nothing, who: Who::Known(reflects), args: vec![(at, Kind::Address)], if_crash: None } });
            }
        }
        if !steps.is_empty() {
            let symbol = self.unit.symbol("what reflection does");
            self.unit.add_function(Function { symbol, place: WHERE, is_ours: false, params: vec![], inputs: Ok(vec![]), answer: None, registers: 0, blocks: vec![Block { params: vec![], steps, end: End::Give(None) }].into(), looks: vec![] });
        }
    }

    /// A name for a function. If its body belongs into this unit, it gets there.
    fn symbol(&mut self, one: &Method) -> SymId {
        let name = self.shapes.world.symbol(one);
        let symbol = self.unit.symbol(&name);
        if self.unit.symbols[symbol.at()].is == Is::Elsewhere && !self.seen.contains(one) && self.seen.len() < 20_000 && (self.is_ours(one.key.0) || self.copies(one.key, 0)) {
            let is_deep = args_of(&one.of).iter().chain(&*one.args).any(|one| depth(one) > 6);
            if self.shapes.world.row(one.key).address > 0 && !is_deep {
                self.seen.insert(one.clone());
                self.todo.push(one.clone());
            }
        }
        if !self.ours.is_empty() && self.unit.symbols[symbol.at()].is == Is::Elsewhere && !self.seen.contains(one) {
            self.search(one);
        }
        symbol
    }

    /// The bodies that get fetched later call methods through the objects that they're handed, such as `GetEnumerator` of a list. The tables that are made
    /// here have to have those as well: to look for one that isn't there would be undefined, and that looks like a mistake of the project.
    fn search(&mut self, one: &Method) {
        let mut todo = vec![one.clone()];
        while let Some(one) = todo.pop() {
            let is_deep = args_of(&one.of).iter().chain(&*one.args).any(|one| depth(one) > 6);
            self.is_cut |= is_deep || self.searched.len() > 5000;
            if self.is_cut || !self.searched.insert(one.clone()) || !library::is_entered(&mut self.shapes.world, &one) {
                continue;
            }
            let (Some(code), env) = (self.shapes.world.code(one.key), self.shapes.world.env(&one)) else { continue };
            for step in &code.ops {
                if !matches!(step.code, op::CALL | op::CALLVIRT | op::NEWOBJ | op::LDFTN | op::LDVIRTFTN) {
                    continue;
                }
                let Member::Method(called) = self.shapes.world.member(&env, step.arg as u32) else { continue };
                let (row, class) = (self.shapes.world.row(called.key), self.shapes.world.class_of(&called.of));
                if matches!(step.code, op::CALLVIRT | op::LDVIRTFTN) && row.is(flag::VIRTUAL) && !row.is(flag::FINAL) && class.as_ref().is_some_and(|one| !one.is(flag::SEALED)) {
                    self.slot(&called);
                }
                // What it makes is called through its own table
                if let (op::NEWOBJ, Some(class)) = (step.code, class) {
                    let own = class.methods.clone().map(|at| Method { key: (called.key.0, at), of: called.of.clone(), args: [].into() });
                    todo.extend(own.filter(|one| self.shapes.world.row(one.key).is(flag::VIRTUAL)));
                }
                todo.push(called);
            }
        }
    }

    /// The methods of a struct want the address of the struct. Whoever calls one through a table only has the box that it's in.
    fn for_a_box(&mut self, runs: &Method, wanted: SymId) -> SymId {
        let name = format!("{} for a box", self.unit.symbols[wanted.at()].name);
        let symbol = self.unit.symbol(&name);
        if self.unit.symbols[symbol.at()].is == Is::Elsewhere {
            self.unit.symbols[symbol.at()].is_private = true;
            let sig = self.shapes.world.signature(runs);
            let kinds: Vec<Kind> = [Kind::Address].into_iter().chain(sig.takes.iter().map(|one| self.shapes.kind(one))).collect();
            let (inside, result, registers, kind) = (Reg::new(kinds.len()), Reg::new(kinds.len() + 1), kinds.len() as u32 + 2, self.shapes.kind(&sig.gives));
            let args = kinds.iter().enumerate().map(|(at, kind)| (Val::Reg(if at == 0 { inside } else { Reg::new(at) }), kind.clone())).collect();
            let to = (kind != Kind::Nothing).then_some(result);
            let call = What::Call { to, kind, who: Who::Known(wanted), args, if_crash: None };
            let steps = [What::Move { to: inside, from: Val::Reg(Reg::new(0)), plus: FIELDS as i64, by: vec![], within: 0 }, call].map(|what| Step { place: WHERE, what }).into();
            let blocks = vec![Block { params: vec![], steps, end: End::Give(to.map(Val::Reg)) }];
            self.unit.add_function(Function { symbol, place: WHERE, is_ours: false, params: (0..).map(Reg::new).zip(kinds).collect(), inputs: Err("it's made up".into()), answer: None, registers, blocks: blocks.into(), looks: vec![] });
        }
        symbol
    }

    /// Is this function of the library so simple that its own code says everything?
    fn copies(&mut self, key: Key, deep: usize) -> bool {
        if let Some(known) = self.copied.get(&key) {
            return *known;
        }
        self.copied.insert(key, false);
        let is_simple = self.is_simple(key, deep).is_some();
        self.copied.insert(key, is_simple);
        is_simple
    }

    fn is_simple(&mut self, key: Key, deep: usize) -> Option<()> {
        let one = self.shapes.world.whole(key);
        let class = self.shapes.world.class_of(&one.of)?;
        if class.whose != Whose::System || deep > 8 || library::is_special(&class.name) || library::lets_others_run(&class.name) || !library::is_plain(&mut self.shapes.world, &one) {
            return None;
        }
        let code = self.shapes.world.code(key).filter(|one| one.ops.len() <= 90 && one.clauses.is_empty())?;
        if !code.ops.iter().any(|one| one.code == op::RET) {
            return None;
        }
        if library::is_made_up(&mut self.shapes.world, key) && &*class.name != "System.Math" {
            return None;
        }
        let env = self.shapes.world.env(&one);
        for step in &code.ops {
            match step.code {
                0x27 | 0x29 | op::LDFTN | op::LDVIRTFTN | op::LDTOKEN | 0xC2 | 0xC6 | 0xFE00 | 0xFE0F | 0xFE13 | 0xFE17 | 0xFE18 | op::LDSFLDA | op::STSFLD | op::LDSFLD => return None,
                op::LDFLD | op::LDFLDA | op::STFLD => {
                    let Member::Field(of, _) = self.shapes.world.member(&env, step.arg as u32) else { return None };
                    let of = self.shapes.world.class_of(&of)?;
                    (!library::is_special(&of.name)).then_some(())?;
                }
                op::CALL | op::CALLVIRT | op::NEWOBJ => {
                    let Member::Method(called) = self.shapes.world.member(&env, step.arg as u32) else { return None };
                    let (of, row) = (self.shapes.world.class_of(&called.of)?, self.shapes.world.row(called.key));
                    let is_shape = step.code == op::CALLVIRT && row.is(flag::VIRTUAL) && (of.is(flag::INTERFACE) || self.shapes.is_function(&called.of));
                    let is_known = library::known(&of.name, &row.name).is_some()
                        || matches!(&*of.name, "System.SR" | "Microsoft.FSharp.Core.SR" | "System.Resources.ResourceManager")
                        || library::throws(&mut self.shapes.world, &called).is_some();
                    if !(is_shape || is_known || !(step.code == op::CALLVIRT && row.is(flag::VIRTUAL)) && self.copies(called.key, deep + 1)) {
                        return None;
                    }
                }
                _ => {}
            }
        }
        Some(())
    }

    /// The table with the methods of an object of this class.
    fn table(&mut self, ty: &Ty) -> SymId {
        self.table_for(ty, "")
    }

    /// `more`: `IN_MEMORY` for a reader or a writer that never gets to a file, `AS_USUAL` for something that nobody asks for a text in a format of their own.
    fn table_for(&mut self, ty: &Ty, more: &str) -> SymId {
        let symbol = self.unit.symbol(&format!("the methods of {}{more}", self.shapes.world.shown(ty)));
        if !self.tables.iter().any(|one| one.1 == symbol) {
            self.unit.symbols[symbol.at()].is_private = true;
            self.tables.push((ty.clone(), symbol));
        }
        symbol
    }

    /// The place of a method in the tables is the one of the method that it stands for.
    fn slot(&mut self, one: &Method) -> u64 {
        let root = self.root(one);
        if !self.called.contains(&root) {
            self.called.push(root.clone());
        }
        self.shapes.world.slot(&root)
    }

    fn root(&mut self, one: &Method) -> Method {
        let mut root = one.clone();
        let row = self.shapes.world.row(one.key);
        if row.is(flag::NEW_SLOT) {
            return root;
        }
        let takes = self.shapes.world.signature(&root).takes;
        for of in self.shapes.world.chain(&one.of).into_iter().skip(1) {
            let (Some(key), Some(class)) = (self.shapes.world.key(&of), self.shapes.world.class_of(&of)) else { break };
            for at in class.methods.clone() {
                let here = self.shapes.world.row((key.0, at));
                let method = Method { key: (key.0, at), of: of.clone(), args: one.args.clone() };
                if here.is(flag::VIRTUAL) && here.name == row.name && here.sig.generic == row.sig.generic && self.shapes.world.signature(&method).takes == takes {
                    root = method;
                    if here.is(flag::NEW_SLOT) {
                        return root;
                    }
                }
            }
        }
        root
    }

    /// Every method that somebody can call through an object of this class: all that people have written, and of .NET's own those that the project calls.
    fn methods_of(&mut self, ty: &Ty) -> Vec<(u64, Method)> {
        let mut wanted: Vec<Method> = vec![];
        for of in self.shapes.world.chain(ty) {
            let Some(key) = self.shapes.world.key(&of).filter(|one| self.is_of_people(one.0) || self.ours.is_empty() || self.is_cut) else { continue };
            // `[<StructuredFormatDisplay("{Name}")>]`: `%A` reads that, and it can stand in a class below this one or above it
            let shows = self.shapes.world.attribute(key.0, TYPE_DEF << 24 | key.1, library::SHOWS).unwrap_or_default();
            for name in String::from_utf8_lossy(&shows).split('{').skip(1).filter_map(|one| one.split('}').next()) {
                for of in self.shapes.world.chain(ty) {
                    let Some(key) = self.shapes.world.key(&of) else { continue };
                    let getter = self.shapes.world.class(key).methods.clone().find(|at| *self.shapes.world.row((key.0, *at)).name == *format!("get_{name}"));
                    wanted.extend(getter.map(|at| Method { of: of.clone(), ..self.shapes.world.whole((key.0, at)) }));
                }
            }
            for at in self.shapes.world.class(key).methods.clone() {
                let row = self.shapes.world.row((key.0, at));
                if row.is(flag::VIRTUAL) {
                    let own = Method { of: of.clone(), ..self.shapes.world.whole((key.0, at)) };
                    wanted.push(self.root(&own));
                }
            }
            for face in self.shapes.world.faces(&of) {
                let (Some(key), Some(class)) = (self.shapes.world.key(&face), self.shapes.world.class_of(&face)) else { continue };
                let all: Vec<u32> = class.methods.clone().filter(|at| self.shapes.world.row((key.0, *at)).is(flag::VIRTUAL)).collect();
                wanted.extend(all.into_iter().map(|at| Method { of: face.clone(), ..self.shapes.world.whole((key.0, at)) }));
            }
        }
        for one in self.called.clone() {
            if self.shapes.world.is_a(ty, &one.of) == Some(true) {
                wanted.push(one);
            }
        }
        // Whoever gets it as an object asks for its text in ways that the project has never named
        if self.shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System && library::TELLS_MORE.contains(&&*one.name)) {
            for (of, name) in library::TEXTS {
                let Some(key) = self.shapes.world.find("System.Private.CoreLib", of) else { continue };
                let way = self.shapes.world.class(key).methods.clone().find(|at| *self.shapes.world.row((key.0, *at)).name == *name);
                wanted.extend(way.map(|at| Method { of: self.shapes.world.named(key, [].into()), key: (key.0, at), args: [].into() }));
            }
        }
        let mut found: Vec<(u64, Method)> = vec![];
        for one in wanted {
            let slot = self.shapes.world.slot(&one);
            if !found.iter().any(|one| one.0 == slot)
                && let Some(runs) = if self.shapes.world.row(one.key).is(flag::VIRTUAL) { self.shapes.world.runs(ty, &one) } else { Some(one.clone()) }
                && !self.shapes.world.row(runs.key).is(flag::METHOD_ABSTRACT)
            {
                found.push((slot, runs));
            }
        }
        found
    }

    fn place(&self, (document, line): (u32, u32)) -> Place {
        Place { file: self.files.get(document.wrapping_sub(1) as usize).copied().unwrap_or(0), line }
    }

    fn function(&mut self, method: &Method) {
        let Some(code) = self.shapes.world.code(method.key) else { return };
        let name = self.shapes.world.symbol(method);
        let symbol = self.unit.symbol(&name);
        // No compiler gives two functions of a class the same name and the same inputs
        if matches!(self.unit.symbols[symbol.at()].is, Is::Function(_)) {
            return;
        }
        let (env, lines) = (self.shapes.world.env(method), self.shapes.world.lines(method.key));
        let (row, sig) = (self.shapes.world.row(method.key), self.shapes.world.signature(method));
        let class = self.shapes.world.class((method.key.0, row.class));
        let begins = lines.first().map(|one| self.place(one));
        let place = begins.or_else(|| self.places.get(&(method.key.0, row.class)).copied()).unwrap_or_default();
        let mut takes = sig.takes.clone();
        let mut names = self.shapes.world.input_names(method.key);
        if sig.has_this {
            takes.insert(0, if class.is_struct { Ty::Ref(method.of.clone().into()) } else { method.of.clone() });
            names.insert(0, "this".into());
        }
        let kinds: Vec<Kind> = takes.iter().map(|one| self.shapes.kind(one)).collect();
        let nullable = if self.is_ours(method.key.0) { self.shapes.world.nullable_inputs(method.key) } else { vec![] };
        let mut types = Types { shapes: self.shapes, unit: &mut self.unit, known: &mut self.types };
        let mut inputs: Vec<Input> = takes.iter().zip(names).zip(0..).map(|((ty, name), at)| Input { name, ty: types.of(ty, 0), parts: vec![Part::Loaded(at, 0)] }).collect();
        for at in nullable {
            let at = at + sig.has_this as usize;
            if let Some(Type::Address { to, may_be_null: false, access }) = inputs.get(at).map(|one| types.unit.types[one.ty.at()].clone()) {
                inputs[at].ty = types.unit.add_type(Type::Address { to, may_be_null: true, access });
            }
        }
        if sig.has_this && let Type::Address { to, access, .. } = types.unit.types[inputs[0].ty.at()] {
            // It's there, or nobody could call this. While it's being made it changes, and nobody else has it
            let access = if *row.name == *".ctor" { Access::Alone } else { access };
            inputs[0].ty = types.unit.add_type(Type::Address { to, may_be_null: false, access });
        }
        let answer = (sig.gives != Ty::Plain(plain::VOID)).then(|| types.of(&sig.gives, 0));
        let gives = self.shapes.kind(&sig.gives);
        let locals = self.shapes.world.locals(&env, code.locals);
        let mut mixed = FxHashSet::default();
        let (blocks, registers, lazy_starts) = loop {
            let mut body = Body::new(self, method.key, &env, &code, &lines, place, &takes, &sig.gives);
            body.mixed = mixed;
            let is_strange = body.maker.shapes.world.all[method.key.0 as usize].whose != Whose::System;
            match body.run(&kinds, &locals).and_then(|()| if is_strange && !fits(&kinds, &body.blocks, &gives) { Err("takes things for something else than they are".into()) } else { Ok(()) }) {
                Ok(()) => break body.done(),
                Err(why) if &*why == AGAIN => mixed = body.mixed,
                Err(why) => {
                    self.look_at(method, false);
                    let to = Reg::new(kinds.len());
                    let unknown = What::Unknown { to: (gives != Kind::Nothing).then_some(to), kind: gives.clone(), why, is_harmless: false };
                    break (vec![Block { params: vec![], steps: vec![Step { place, what: unknown }], end: End::Give((gives != Kind::Nothing).then_some(Val::Reg(to))) }], kinds.len() as u32 + 1, vec![]);
                }
            }
        };
        let is_glue = begins.is_none() && (class.name.contains('@') || class.name.starts_with("<StartupCode$") || matches!(&*row.name, ".ctor" | ".cctor" | "CompareTo" | "Equals" | "GetHashCode" | "ToString" | "__DebugDisplay"));
        let is_ours = self.is_ours(method.key.0) && !is_glue;
        self.unit.add_function(Function { symbol, place, is_ours, params: (0..).map(Reg::new).zip(kinds).collect(), inputs: Ok(inputs), answer, registers, blocks: blocks.into(), looks: vec![] });
        if self.is_ours(method.key.0) {
            self.made.push(Lowered { method: method.clone(), symbol: name, gives, lazy_starts });
        }
    }
}

/// Does each step get the kind of thing that it works with? What a compiler has made is like that. But a library can say anything, and the core believes what it gets.
fn fits(params: &[Kind], blocks: &[(Block, bool)], gives: &Kind) -> bool {
    let mut kinds: FxHashMap<Reg, Kind> = (0..).map(Reg::new).zip(params.iter().cloned()).collect();
    kinds.extend(blocks.iter().flat_map(|(one, _)| one.params.iter().cloned().chain(one.steps.iter().filter_map(|one| one.what.written()))));
    let is = |val: &Val, want: &Kind| matches!(val, Val::Many(_)) || val.kind(|one| kinds.get(&one).cloned()).is_some_and(|one| one.is_like(want));
    let lands = |jump: &Jump| blocks.get(jump.to.at()).is_some_and(|(to, _)| to.params.len() == jump.with.len() && std::iter::zip(&to.params, &jump.with).all(|(param, val)| is(val, &param.1)));
    let (bit, size) = (Kind::Num(1), Kind::Num(64));
    let fits = |what: &What| match what {
        What::Math { bits, a, b, op, .. } => is(a, &Kind::Num(*bits)) && (is(b, &Kind::Num(*bits)) || matches!(op, Math::Ones | Math::Leading | Math::Reversed)),
        What::Compare { bits, a, b, .. } => is(a, &Kind::Num(*bits)) && is(b, &Kind::Num(*bits)),
        What::FloatMath { bits, a, .. } | What::FloatCompare { bits, a, .. } => is(a, &Kind::Float(*bits)),
        What::Turn { from, a, .. } => is(a, from),
        What::Choose { when, kind, yes, no, .. } => is(when, &bit) && is(yes, kind) && is(no, kind),
        What::Load { at, .. } | What::Free { at } | What::Move { from: at, .. } => is(at, &Kind::Address),
        What::Store { at, kind, val, .. } => is(at, &Kind::Address) && is(val, kind),
        What::Room { size: all, .. } => is(all, &size),
        What::Copy { to, from, size: all, .. } => is(to, &Kind::Address) && is(from, &Kind::Address) && is(all, &size),
        What::Fill { at, byte, size: all } => is(at, &Kind::Address) && is(byte, &Kind::Num(8)) && is(all, &size),
        What::Call { args, if_crash, .. } => args.iter().all(|(val, kind)| is(val, kind)) && if_crash.iter().all(lands),
        What::Assume { is_so } => is(is_so, &bit),
        What::Pick { .. } | What::Put { .. } | What::Unknown { .. } => true,
    };
    blocks.iter().all(|(one, _)| one.steps.iter().all(|one| fits(&one.what)) && match &one.end {
        End::Goto(to) => lands(to),
        End::If { when, yes, no } => is(when, &bit) && lands(yes) && lands(no),
        End::Switch { on, bits, cases, other } => is(on, &Kind::Num(*bits)) && cases.iter().all(|one| lands(&one.1)) && lands(other),
        End::Give(val) => val.iter().all(|one| is(one, gives)),
        End::Crash(..) | End::Never => true,
    })
}

const AGAIN: &str = "again";

/// Something on the stack. Small numbers have 32 bits there.
#[derive(Clone, Debug)]
struct Item {
    val: Val,
    ty: Ty,
    /// It was made right here, so it's of no class below this one, and not null. If the type is one of values, it's the object that a value was put into.
    is_exact: bool,
}

/// Inside of which `finally` or filter some code runs, and what comes after it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Then {
    Goes(u32),
    Throws,
    Answers,
}

/// Where an input or a local is.
#[derive(Clone, Debug)]
enum Lies {
    /// Nobody ever writes to this input.
    Always(Val),
    /// Written once before every read, outside any loop or `finally`, so it needs no room in memory.
    Once(Option<Val>),
    /// Somebody wants its address, or an error can come in between.
    Room(Val),
    /// It's a value that goes from block to block, in this region of the code. The value is only there while the code of the region runs.
    Here(Region, Option<Val>),
}

/// In which parts of which `try` some code is.
type Region = Vec<(usize, u8)>;
type Inside = Vec<(usize, Then)>;
type Start = (u32, Inside);

struct Body<'m, 'a> {
    maker: &'m mut Maker<'a>,
    method: Key,
    env: &'m Env,
    code: &'m code::Body,
    lines: &'m code::Lines,
    place: Place,
    gives: &'m Ty,
    /// Each input, and then each local.
    places: Vec<(Ty, Lies)>,
    /// For each local the class of its objects, if that's known.
    made: Vec<Option<Ty>>,
    errors: Vec<Val>,
    /// Errors that the library has just made out of nothing that anybody could have written, and caught ones: whoever has thrown those answers for them.
    plain_errors: Vec<Val>,
    /// Locals that only ever hold what a handler has caught.
    caught: FxHashSet<i64>,
    takes: &'m [Ty],
    blocks: Vec<(Block, bool)>,
    registers: u32,
    now: usize,
    stack: Vec<Item>,
    at: u32,
    inside: Inside,
    starts: FxHashMap<Start, (BlockId, Vec<Item>)>,
    starts_held: FxHashMap<Start, Vec<Reg>>,
    todo: Vec<Start>,
    catchers: FxHashMap<(usize, Inside), BlockId>,
    /// Places on the stack where objects of several classes come together.
    mixed: FxHashSet<(Start, usize)>,
    constrained: Option<Ty>,
    /// What the last `ldtoken` was about.
    token: u32,
    /// Functions that a function of the library has given, which nobody looks into. Is it one that fails as soon as it has all that it wants?
    foreign: FxHashMap<Reg, bool>,
    /// How long the texts and arrays are that the library has made.
    counts: FxHashMap<Reg, Val>,
    /// Objects whose items come in an order that nobody knows, and why. Their type doesn't say it. See `hash.rs`.
    unordered: FxHashMap<Reg, Text>,
    /// Whoever gets what's handed on right now doesn't find out its order.
    hides_order: bool,
    /// The object that this method is for.
    this: FxHashSet<Reg>,
    /// Branch target offsets in `self.code.ops`.
    leaders: FxHashSet<u32>,
    lazy_starts: Vec<BlockId>,
}

type Res<T> = Result<T, Text>;

impl<'m, 'a> Body<'m, 'a> {
    fn new(maker: &'m mut Maker<'a>, method: Key, env: &'m Env, code: &'m code::Body, lines: &'m code::Lines, place: Place, takes: &'m [Ty], gives: &'m Ty) -> Self {
        Body {
            maker, method, env, code, lines, place, gives, takes, places: vec![], made: vec![], errors: vec![], plain_errors: vec![], caught: FxHashSet::default(), blocks: vec![], registers: 0, now: 0, stack: vec![], at: 0, inside: vec![],
            starts: FxHashMap::default(), starts_held: FxHashMap::default(), todo: vec![], catchers: FxHashMap::default(), mixed: FxHashSet::default(), constrained: None, foreign: FxHashMap::default(), counts: FxHashMap::default(), token: 0, unordered: FxHashMap::default(), hides_order: false,
            this: [Reg::new(0)].into_iter().collect(), leaders: FxHashSet::default(), lazy_starts: vec![],
        }
    }

    fn done(self) -> (Vec<Block>, u32, Vec<BlockId>) {
        (self.blocks.into_iter().map(|one| one.0).collect(), self.registers, self.lazy_starts)
    }

    fn run(&mut self, kinds: &[Kind], locals: &[Ty]) -> Res<()> {
        self.registers = kinds.len() as u32;
        self.block(vec![]);
        let (inputs, leaders) = (self.takes.len(), self.code.leaders());
        let succ = (!self.code.clauses.is_empty()).then(|| self.succ());
        self.caught = self.caught_only(&leaders);
        for (at, ty) in self.takes.iter().chain(locals).enumerate() {
            let kind = self.kind(ty);
            let first = kinds.get(at).map_or_else(|| zero(&kind), |_| Val::Reg(Reg::new(at)));
            let index = if at < inputs { at } else { at - inputs } as i64;
            let codes = if at < inputs { [op::LDARG, op::STARG, op::LDARGA] } else { [op::LDLOC, op::STLOC, op::LDLOCA] };
            let mut uses = self.code.ops.iter().filter(|one| codes.contains(&one.code) && one.arg == index).peekable();
            let region = self.region(uses.peek().map_or(0, |one| one.at));
            let (mut is_written, mut is_here) = (at >= inputs, (0..self.code.clauses.len()).all(|one| !self.is_deeper(one, &region)) && (region.is_empty() || at >= inputs));
            for one in uses {
                is_written |= one.code != codes[0];
                is_here &= one.code != codes[2] && self.region(one.at) == region;
            }
            let lies = if !is_written {
                Lies::Always(first)
            } else if is_here {
                let first = region.is_empty().then_some(first);
                Lies::Here(region, first)
            } else if at >= inputs && succ.as_ref().is_some_and(|succ| self.is_once(index, succ)) {
                Lies::Once(None)
            } else {
                let room = self.room(kind.size(), true);
                if at < inputs {
                    self.store(kind, first, room.clone());
                }
                Lies::Room(room)
            };
            self.places.push((ty.clone(), lies));
        }
        for at in 0..locals.len() {
            let made = self.made_for(at as i64, &leaders, 0);
            self.made.push(made);
        }
        self.leaders = leaders;
        for _ in &self.code.clauses {
            let room = self.room(8, true);
            self.errors.push(room);
        }
        if self.code.clauses.iter().any(|one| matches!(one.does, Does::Catches(_) | Does::Asks(_))) {
            self.maker.asks_for_null.insert(self.method); // what a null does ends up there
        }
        self.starts_itself();
        self.goto(0, vec![])?;
        while let Some(start) = self.todo.pop() {
            if self.blocks.len() > 6000 {
                return Err("has too many ways through it".into());
            }
            let (block, stack) = self.starts[&start].clone();
            (self.now, self.stack, self.inside) = (block.at(), stack, start.1);
            let region = self.region(start.0);
            let mut held = self.starts_held[&(start.0, self.inside.clone())].clone().into_iter();
            for (_, lies) in &mut self.places {
                if let Lies::Here(of, val) = lies {
                    *val = if *of == region { held.next().map(Val::Reg) } else { None };
                }
            }
            let mut index = self.code.index(start.0);
            loop {
                let Some(op) = self.code.ops.get(index) else { return Err("goes on behind its end".into()) };
                if op.at != start.0 && self.leaders.contains(&op.at) {
                    let (at, inside) = (op.at, self.inside.clone());
                    self.goto(at, inside)?;
                    break;
                }
                self.at = op.at;
                self.step(op)?;
                if self.blocks[self.now].1 {
                    break;
                }
                index += 1;
            }
        }
        Ok(())
    }

    fn region(&self, at: u32) -> Region {
        let part = |one: &code::Clause| {
            let is_asked = matches!(one.does, Does::Asks(from) if (from..one.handler.start).contains(&at));
            if one.tried.contains(&at) { Some(0) } else if one.handler.contains(&at) { Some(1) } else { is_asked.then_some(2) }
        };
        self.code.clauses.iter().enumerate().filter_map(|(index, one)| Some((index, part(one)?))).collect()
    }

    /// Is this `try` a part of that region?
    fn is_deeper(&self, clause: usize, region: &Region) -> bool {
        let own = self.region(self.code.clauses[clause].tried.start);
        own.len() > region.len() && region.iter().all(|one| own.contains(one))
    }

    /// Every instruction that can follow each one in the IL, conservatively including all handlers and `finally` returns.
    fn succ(&self) -> Vec<Vec<usize>> {
        let ops = &self.code.ops;
        let n = ops.len();
        let mut succ = vec![vec![]; n];
        let push = |out: &mut Vec<usize>, to: usize| {
            if to < n && !out.contains(&to) {
                out.push(to);
            }
        };
        for (i, op) in ops.iter().enumerate() {
            if !matches!(op.code, op::RET | op::BR | 0x7A | 0xFE1A | op::LEAVE | 0xDC | 0xFE11) {
                push(&mut succ[i], i + 1);
            }
            match op.code {
                op::BR..=0x44 | op::LEAVE => push(&mut succ[i], self.code.index(op.arg as u32)),
                op::SWITCH => op.ways.iter().for_each(|way| push(&mut succ[i], self.code.index(*way))),
                0xFE11 => {
                    for (at, c) in self.code.clauses.iter().enumerate() {
                        if let Does::Asks(from) = c.does && (from..c.handler.start).contains(&op.at) {
                            push(&mut succ[i], self.code.index(c.handler.start));
                            for outer in &self.code.clauses[at + 1..] {
                                if outer.tried.contains(&c.tried.start) {
                                    push(&mut succ[i], self.code.index(outer.handler.start));
                                    if let Does::Asks(from) = outer.does {
                                        push(&mut succ[i], self.code.index(from));
                                    }
                                }
                            }
                        }
                    }
                }
                0xDC => {
                    for (at, c) in self.code.clauses.iter().enumerate() {
                        if matches!(c.does, Does::Finally | Does::Fault) && c.handler.contains(&op.at) {
                            for other in ops.iter().filter(|one| one.code == op::LEAVE && c.tried.contains(&one.at)) {
                                push(&mut succ[i], self.code.index(other.arg as u32));
                            }
                            for outer in &self.code.clauses[at + 1..] {
                                if outer.tried.contains(&c.tried.start) {
                                    push(&mut succ[i], self.code.index(outer.handler.start));
                                    if let Does::Asks(from) = outer.does {
                                        push(&mut succ[i], self.code.index(from));
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            for c in &self.code.clauses {
                if c.tried.contains(&op.at) {
                    push(&mut succ[i], self.code.index(c.handler.start));
                    if let Does::Asks(from) = c.does {
                        push(&mut succ[i], self.code.index(from));
                    }
                }
            }
        }
        succ
    }

    /// Is this local written once, outside any loop or cloned `finally`/filter, with no `ldloca`, strictly before every read?
    /// See `caught`.
    fn caught_only(&self, leaders: &FxHashSet<u32>) -> FxHashSet<i64> {
        let mut found = FxHashSet::default();
        if self.code.clauses.is_empty() {
            return found;
        }
        let ops = &self.code.ops;
        let begins = |at: u32| self.code.clauses.iter().any(|one| match one.does {
            Does::Catches(_) => one.handler.start == at,
            Does::Asks(from) => one.handler.start == at || from == at,
            _ => false,
        });
        let is_caught = |mut at: usize, found: &FxHashSet<i64>| loop {
            if begins(ops[at].at) {
                return true;
            }
            if at == 0 || leaders.contains(&ops[at].at) {
                return false;
            }
            at -= 1;
            match ops[at].code {
                op::NOP | op::CASTCLASS | op::ISINST => {}
                op::LDLOC => return found.contains(&ops[at].arg),
                _ => return false,
            }
        };
        let locals: FxHashSet<i64> = ops.iter().filter(|one| one.code == op::STLOC).map(|one| one.arg).collect();
        loop {
            let more: Vec<i64> = locals.iter().copied().filter(|local| !found.contains(local) && ops.iter().enumerate().filter(|one| one.1.arg == *local).all(|(at, one)| match one.code {
                op::LDLOCA => false,
                op::STLOC => is_caught(at, &found),
                _ => true,
            })).collect();
            if more.is_empty() {
                return found;
            }
            found.extend(more);
        }
    }

    fn is_once(&self, local: i64, succ: &[Vec<usize>]) -> bool {
        let (mut write, mut reads) = (None, vec![]);
        for (i, op) in self.code.ops.iter().enumerate() {
            if op.arg != local {
                continue;
            }
            match op.code {
                op::LDLOCA => return false,
                op::STLOC if write.is_some() => return false,
                op::STLOC => write = Some(i),
                op::LDLOC => reads.push(i),
                _ => {}
            }
        }
        let Some(w) = write else { return false };
        // Not inside a `finally`, `fault` or filter, which may be lowered more than once
        if !self.region(self.code.ops[w].at).iter().all(|&(c, part)| part == 0 || matches!(self.code.clauses[c].does, Does::Catches(_))) {
            return false;
        }
        if reads.is_empty() {
            return true;
        }
        // Not inside any loop
        if is_reached(succ, succ[w].clone(), w) {
            return false;
        }
        // Strictly dominates every reachable read: no read is reachable from entry without passing through `w`
        let (mut seen, mut todo) = (vec![false; succ.len()], vec![]);
        if w != 0 && !succ.is_empty() {
            todo.push(0);
        }
        while let Some(one) = todo.pop() {
            if one == w || std::mem::replace(&mut seen[one], true) {
                continue;
            }
            todo.extend(&succ[one]);
        }
        reads.iter().all(|r| !seen[*r])
    }

    /// The class of the objects in a local, if each of them was made right before it got there.
    fn made_for(&mut self, local: i64, leaders: &FxHashSet<u32>, deep: usize) -> Option<Ty> {
        let code = self.code;
        let uses = |wanted: u16| code.ops.iter().enumerate().filter(move |one| one.1.code == wanted && one.1.arg == local).map(|one| one.0);
        let mut found = None;
        for at in uses(op::STLOC) {
            let made = self.made_before(at, leaders, deep)?;
            (found.get_or_insert_with(|| made.clone()) == &made).then_some(())?;
        }
        found.filter(|_| uses(op::LDLOCA).next().is_none())
    }

    fn made_before(&mut self, at: usize, leaders: &FxHashSet<u32>, deep: usize) -> Option<Ty> {
        let code = self.code;
        let one = code.ops.get(at.checked_sub(1)?).filter(|_| deep < 8 && !leaders.contains(&code.ops[at].at))?;
        match one.code {
            op::NEWOBJ => match self.maker.shapes.world.member(self.env, one.arg as u32) {
                Member::Method(one) => Some(one.of).filter(|one| self.maker.shapes.world.class_of(one).is_some_and(|one| !one.is_struct)),
                _ => None,
            },
            op::LDLOC => self.made_for(one.arg, leaders, deep + 1),
            0x25 => self.made_before(at - 1, leaders, deep + 1),
            0x74 | 0x75 => {
                let (made, into) = (self.made_before(at - 1, leaders, deep + 1)?, self.maker.shapes.world.ty(self.env, one.arg as u32));
                (self.maker.shapes.world.is_a(&made, &into) == Some(true)).then_some(made)
            }
            _ => None,
        }
    }

    /// The value that goes into a box here: does it only get out of there as a text that needs no time zone? Follows it from step to step, also through an array
    /// that's made for the same call. As soon as it goes anywhere else, nobody knows.
    fn is_only_written(&mut self) -> bool {
        let ops = &self.code.ops;
        let (here, leaders) = (self.code.index(self.at), &self.leaders);
        if ops.get(here).is_none_or(|one| one.at != self.at || one.code != op::BOX) {
            return false;
        }
        let begin = (0..=here).rev().find(|at| *at == 0 || leaders.contains(&ops[*at].at)).unwrap_or(0);
        // Each value is called after the step that has made it. The ones that go along are the box, and an array with it
        let (mut stack, mut locals, mut along, mut is_written): (Vec<usize>, FxHashMap<i64, usize>, Vec<usize>, bool) = (vec![], FxHashMap::default(), vec![here], false);
        let of = |code: u16, local: i64| ops.iter().filter(|one| one.code == code && one.arg == local).count();
        for (at, step) in ops.iter().enumerate().skip(begin) {
            if at > begin && leaders.contains(&step.at) || matches!(step.code, op::RET | op::BR..=op::SWITCH | op::LEAVE | 0x7A) {
                break;
            }
            match step.code {
                op::DUP => stack.extend(stack.last().copied()),
                op::STLOC => {
                    let one = stack.pop();
                    if one.is_some_and(|one| along.contains(&one)) && (of(op::STLOC, step.arg), of(op::LDLOC, step.arg), of(op::LDLOCA, step.arg)) != (1, 1, 0) {
                        return false;
                    }
                    locals.remove(&step.arg);
                    locals.extend(one.map(|one| (step.arg, one)));
                }
                op::LDLOC => {
                    let known = locals.get(&step.arg).copied();
                    if known.is_some_and(|one| along.contains(&one)) {
                        locals.remove(&step.arg);
                    }
                    stack.push(known.unwrap_or(at));
                }
                op::CALL | op::CALLVIRT | op::NEWOBJ => {
                    let world = &mut self.maker.shapes.world;
                    let Member::Method(called) = world.member(self.env, step.arg as u32) else { return false };
                    let (sig, has_prints) = (world.signature(&called), world.hooks.contains_key(&Hook::Prints));
                    let has_this = sig.has_this && step.code != op::NEWOBJ;
                    let args = stack.split_off(stack.len().saturating_sub(sig.takes.len()));
                    let this = if has_this { stack.pop() } else { None };
                    if args.iter().chain(&this).any(|one| along.contains(one)) {
                        let Some(class) = world.class_of(&called.of).filter(|one| one.whose == Whose::System && !this.is_some_and(|one| along.contains(&one)) && args.len() == sig.takes.len()) else { return false };
                        let texts: Vec<Option<String>> = args.iter().map(|one| (ops[*one].code == 0x72).then(|| String::from_utf16_lossy(&world.all[self.method.0 as usize].image.text(ops[*one].arg as u32)))).collect();
                        let is_own: Vec<bool> = args.iter().map(|one| is_plain_culture(world, self.env, &ops[*one])).collect();
                        if !library::only_writes(&class.name, &world.row(called.key).name, &sig.takes, &texts, &is_own, has_prints) {
                            return false;
                        }
                        is_written = true;
                    }
                    if step.code == op::NEWOBJ || sig.gives != Ty::Plain(plain::VOID) {
                        stack.push(at);
                    }
                }
                // Into an array that was made right here
                0xA2 | 0xA4 => {
                    let taken = stack.split_off(stack.len().saturating_sub(3));
                    let is_along = taken.last().is_some_and(|one| along.contains(one));
                    match taken[..] {
                        [list, _, _] if is_along && ops[list].code == op::NEWARR => along.push(list),
                        _ if is_along => return false,
                        _ => {}
                    }
                }
                other => {
                    let Some((takes, gives)) = super::made::effect(other) else { return false };
                    let taken = stack.split_off(stack.len().saturating_sub(takes));
                    if taken.iter().any(|one| along.contains(one)) {
                        return false;
                    }
                    stack.extend(std::iter::repeat_n(at, gives));
                }
            }
        }
        is_written && !stack.iter().chain(locals.values()).any(|one| along.contains(one))
    }

    /// The values that go along to the code there, and in which places they belong.
    fn held(&self, at: u32) -> Vec<(usize, Item)> {
        let region = self.region(at);
        let all = self.places.iter().enumerate().filter_map(|(which, (ty, lies))| if let Lies::Here(of, val) = lies { (*of == region).then_some((which, ty, val)) } else { None });
        all.map(|(which, ty, val)| (which, Item { val: val.clone().unwrap_or(Val::Num(0, 0)), ty: ty.clone(), is_exact: val.is_none() })).collect()
    }

    /// Does anybody from there on read what's in this place now?
    fn is_read(&self, at: u32, which: usize) -> bool {
        let (mut todo, mut seen) = (vec![self.code.index(at)], FxHashSet::default());
        while let Some(index) = todo.pop() {
            let Some(one) = self.code.ops.get(index).filter(|_| seen.insert(index)) else { continue };
            let is_it = matches!(one.code, op::LDARG | op::LDARGA | op::STARG | op::LDLOC | op::LDLOCA | op::STLOC) && self.which(one) == which;
            match one.code {
                op::STLOC | op::STARG if is_it => {}
                _ if is_it => return true,
                op::RET | 0x7A => {}
                op::BR | op::LEAVE => todo.push(self.code.index(one.arg as u32)),
                _ => {
                    todo.push(index + 1);
                    todo.extend(one.ways.iter().map(|way| self.code.index(*way)));
                    todo.extend((op::BR..=0x44).contains(&one.code).then(|| self.code.index(one.arg as u32)));
                }
            }
        }
        false
    }

    // --- small steps

    fn world(&mut self) -> &mut World {
        &mut self.maker.shapes.world
    }

    fn kind(&mut self, ty: &Ty) -> Kind {
        self.maker.shapes.kind(ty)
    }

    fn reg(&mut self) -> Reg {
        self.registers += 1;
        Reg::after(self.registers - 1)
    }

    fn block(&mut self, params: Vec<(Reg, Kind)>) -> BlockId {
        self.blocks.push((Block { params, steps: vec![], end: End::Never }, false));
        BlockId::new(self.blocks.len() - 1)
    }

    fn here(&self) -> Place {
        match self.lines.at(self.at) {
            (_, 0) => self.place,
            line => self.maker.place(line),
        }
    }

    fn emit(&mut self, what: What) {
        let place = self.here();
        if !self.blocks[self.now].1 {
            self.blocks[self.now].0.steps.push(Step { place, what });
        }
    }

    fn end(&mut self, end: End) {
        if !self.blocks[self.now].1 {
            self.blocks[self.now] = (Block { end, ..std::mem::replace(&mut self.blocks[self.now].0, Block { params: vec![], steps: vec![], end: End::Never }) }, true);
        }
    }

    fn room(&mut self, size: u64, is_local: bool) -> Val {
        let to = self.reg();
        self.emit(What::Room { to, size: Val::Num(size.max(1) as u128, 64), align: 8, is_local, is_zero: true });
        Val::Reg(to)
    }

    fn further(&mut self, from: &Val, plus: u64) -> Val {
        match from {
            _ if plus == 0 => from.clone(),
            Val::Sym(one, at) => Val::Sym(*one, at + plus as i64),
            _ => {
                let to = self.reg();
                self.emit(What::Move { to, from: from.clone(), plus: plus as i64, by: vec![], within: 0 });
                Val::Reg(to)
            }
        }
    }

    /// Whoever names something needs what it needs.
    fn mention(&mut self, one: Val) {
        let to = self.reg();
        self.emit(What::Move { to, from: one, plus: 0, by: vec![], within: 0 });
    }

    fn load(&mut self, kind: Kind, at: Val, null_crashes: bool) -> Val {
        if kind == Kind::Nothing {
            return Val::Undefined(kind);
        }
        let to = self.reg();
        self.emit(What::Load { to, kind, at, null_crashes, is_head: false });
        Val::Reg(to)
    }

    fn store(&mut self, kind: Kind, val: Val, at: Val) {
        if kind != Kind::Nothing {
            self.emit(What::Store { kind, val, at, null_crashes: false, is_head: false });
        }
    }

    /// What nobody ever changes in an object: of which class it is, where the elements of an array lie, and what a delegate calls with what. See `What::Load`.
    fn head_of(&mut self, object: &Val, at: u64, kind: Kind, null_crashes: bool) -> Val {
        let (at, to) = (self.further(object, at), self.reg());
        self.emit(What::Load { to, kind, at, null_crashes, is_head: true });
        Val::Reg(to)
    }

    fn set_head(&mut self, object: &Val, at: u64, val: Val, kind: Kind) {
        let at = self.further(object, at);
        self.emit(What::Store { kind, val, at, null_crashes: false, is_head: true });
    }

    fn math(&mut self, op: Math, bits: u8, a: Val, b: Val) -> Val {
        let to = self.reg();
        self.emit(What::Math { to, op, bits, a, b, big: Big::Wraps });
        Val::Reg(to)
    }

    fn compare(&mut self, op: Compare, bits: u8, a: Val, b: Val) -> Val {
        let to = self.reg();
        self.emit(What::Compare { to, op, bits, a, b });
        Val::Reg(to)
    }

    fn turn(&mut self, how: Turn, from: Kind, into: Kind, a: Val) -> Val {
        if let (Val::Num(number, bits), Kind::Num(wanted), Turn::Cut | Turn::WiderU | Turn::WiderS) = (&a, &into, how) {
            let sign = (how == Turn::WiderS && number >> (bits - 1) & 1 == 1) as u128;
            let all = |bits: u8| if bits == 128 { u128::MAX } else { (1 << bits) - 1 };
            return Val::Num((number | sign * (u128::MAX ^ all(*bits))) & all(*wanted), *wanted);
        }
        let to = self.reg();
        self.emit(What::Turn { to, how, from, into, a });
        Val::Reg(to)
    }

    fn unknown(&mut self, kind: Kind, why: impl Into<Text>, is_harmless: bool) -> Val {
        let to = self.reg();
        self.emit(What::Unknown { to: (kind != Kind::Nothing).then_some(to), kind: kind.clone(), why: why.into(), is_harmless });
        if kind == Kind::Nothing { Val::Undefined(kind) } else { Val::Reg(to) }
    }

    /// Whenever another thread may get a turn, nothing that's in memory is certain any more.
    fn others_run(&mut self) {
        self.unknown(Kind::Nothing, "another thread may have written in between", true);
    }

    /// Goes on in a new block if it's so, and to the other one otherwise.
    fn only_if(&mut self, when: Val, otherwise: BlockId) {
        let next = self.block(vec![]);
        self.end(End::If { when, yes: Jump { to: next, with: vec![] }, no: Jump { to: otherwise, with: vec![] } });
        self.now = next.at();
    }

    fn not(&mut self, bit: Val) -> Val {
        if let Val::Num(one, 1) = bit { Val::Num(1 - one, 1) } else { self.math(Math::Xor, 1, bit, Val::Num(1, 1)) }
    }

    // --- values

    fn pop(&mut self) -> Res<Item> {
        self.stack.pop().ok_or_else(|| "takes more from the stack than there is".into())
    }

    /// Puts a value on the stack as it lies in memory.
    fn push(&mut self, val: Val, ty: &Ty, is_exact: bool) {
        let ty = self.maker.shapes.plain(ty);
        let (val, ty) = match &ty {
            Ty::Plain(plain::VOID) => return,
            Ty::Plain(one) => match number_of(*one) {
                Some((bits, signed)) if bits < 32 => (self.turn(if signed { Turn::WiderS } else { Turn::WiderU }, Kind::Num(bits), Kind::Num(32), val), INT),
                Some((32, _)) => (val, INT),
                Some(_) if !matches!(one, 0x18 | 0x19) => (val, LONG),
                Some(_) => (val, NATIVE),
                None => (val, ty),
            },
            _ => (val, ty),
        };
        self.stack.push(Item { val, ty, is_exact });
    }

    fn push_bit(&mut self, bit: Val) {
        self.push(bit, &Ty::Plain(plain::BOOL), false);
    }

    /// Is it an object with a value in it, and not the value?
    fn is_box(&mut self, item: &Item) -> bool {
        item.is_exact && (matches!(item.ty, Ty::Plain(one) if !matches!(one, plain::OBJECT | plain::STRING)) || self.maker.shapes.is_struct(&item.ty))
    }

    fn is_this(&self, item: &Item) -> bool {
        matches!(item.val, Val::Reg(one) if self.this.contains(&one))
    }

    fn kind_of(&mut self, item: &Item) -> Kind {
        if self.is_box(item) { Kind::Address } else { self.kind(&item.ty) }
    }

    fn fit(&mut self, item: &Item, ty: &Ty) -> Val {
        let (from, into) = (self.kind_of(item), self.kind(ty));
        let val = item.val.clone();
        match (&from, &into) {
            (Kind::Address, Kind::Address) => {
                // Who sees only an interface of it, or an object, asks whatever stands in its table
                if !item.is_exact && !matches!(ty, Ty::Ref(_) | Ty::Pointer(_)) && self.maker.shapes.world.key(ty) != self.maker.shapes.world.key(&item.ty) {
                    self.takes_as_finished(&item.ty);
                }
                // Nobody can see any more what it is
                if !matches!(ty, Ty::Ref(_) | Ty::Pointer(_)) && !self.hides_order {
                    if self.is_unordered(item) || self.maker.shapes.world.key(ty) != self.maker.shapes.world.key(&item.ty) && hash::order_of(self.maker.shapes, ty).is_none() {
                        self.shows_order(item);
                    } else if !self.is_quiet() && let Some(why) = hash::hides_inside(self.maker.shapes, &item.ty, ty) {
                        self.tells(&why);
                    }
                    // Then anybody may also ask it for its text
                    if *ty == OBJECT && item.ty != OBJECT && !self.is_quiet() && let Some(why) = hash::order_in_text(self.maker.shapes, &item.ty) {
                        self.tells(&why);
                    }
                }
                // Whoever takes it for something of the library may still call what the project has written for it
                let key = |ty: &Ty| self.maker.shapes.world.key(ty);
                let is_ours = key(ty).is_some_and(|one| self.maker.is_ours(one.0));
                if !item.is_exact && key(&item.ty).is_some_and(|one| self.maker.is_of_people(one.0)) && !is_ours && !matches!(ty, Ty::Ref(_) | Ty::Pointer(_)) {
                    for table in self.tables_of(vec![item.ty.clone()]) {
                        self.mention(table);
                    }
                }
                val
            }
            _ if from == into => val,
            (Kind::Num(a), Kind::Num(1)) => self.compare(Compare::Differs, *a, val, Val::Num(0, *a)),
            (Kind::Num(a), Kind::Num(b)) => self.turn(if a > b { Turn::Cut } else { Turn::WiderS }, from.clone(), into, val),
            (Kind::Num(64), Kind::Address) | (Kind::Address, Kind::Num(64)) => self.turn(Turn::Same, from, into, val),
            (Kind::Num(_), Kind::Address) => {
                let wide = self.turn(Turn::WiderU, from, Kind::Num(64), val);
                self.turn(Turn::Same, Kind::Num(64), into, wide)
            }
            (Kind::Float(_), Kind::Float(_)) => self.turn(Turn::ToFloat, from, into, val),
            (_, Kind::Nothing) => Val::Undefined(Kind::Nothing),
            _ => self.unknown(into, "is something else than it should be", true),
        }
    }

    fn load_as(&mut self, ty: &Ty, at: Val, null_crashes: bool) -> Val {
        let kind = self.kind(ty);
        if self.maker.shapes.is_struct(ty) && !matches!(kind, Kind::Many(..)) && self.maker.shapes.plain(ty) == *ty {
            let why = format!("is a {}, and nobody looks into that", self.world().shown(ty));
            return self.unknown(kind, why, true);
        }
        self.load(kind, at, null_crashes)
    }

    fn store_as(&mut self, item: &Item, ty: &Ty, at: Val) {
        let (val, kind) = (self.fit(item, ty), self.kind(ty));
        self.store(kind, val, at);
    }

    /// The fields of a struct that isn't in memory.
    fn pick(&mut self, val: &Val, kind: &Kind, at: u64, wanted: &Kind) -> Option<Val> {
        let Kind::Many(parts, _) = kind else { return None };
        let mut one = |at: u64, wanted: &Kind| {
            let index = parts.iter().position(|one| one.0 == at && one.1 == *wanted)?;
            let to = self.reg();
            self.emit(What::Pick { to, from: val.clone(), at: vec![index as u32] });
            Some(Val::Reg(to))
        };
        match wanted {
            Kind::Many(all, _) => Some(Val::Many(all.iter().map(|two| one(at + two.0, &two.1)).collect::<Option<Vec<_>>>()?.into())),
            _ => one(at, wanted),
        }
    }

    // --- ways

    fn frames(&self, inside: &Inside, at: u32) -> Inside {
        let holds = |(clause, then): &(usize, Then)| {
            let one = &self.code.clauses[*clause];
            match (one.does, then) {
                (Does::Asks(from), Then::Answers) => (from..one.handler.start).contains(&at),
                _ => one.handler.contains(&at),
            }
        };
        inside.iter().take_while(|one| holds(one)).copied().collect()
    }

    /// The block for the code from there on, with what's on the stack now.
    fn start(&mut self, at: u32, inside: Inside, stack: &[Item]) -> Res<Jump> {
        let key = (at, inside);
        if !self.starts.contains_key(&key) {
            let (mut params, mut items) = (vec![], vec![]);
            for (_, one) in self.held(at) {
                params.push((self.reg(), self.kind(&one.ty)));
            }
            self.starts_held.insert(key.clone(), params.iter().map(|one| one.0).collect());
            for (place, one) in stack.iter().enumerate() {
                let (kind, reg) = (self.kind_of(one), self.reg());
                params.push((reg, kind.clone()));
                let is_mixed = self.mixed.contains(&(key.clone(), place));
                self.this.extend((self.is_this(one) && !is_mixed).then_some(reg));
                let ty = if self.is_box(one) || kind == Kind::Address && is_mixed && !matches!(one.ty, Ty::Ref(_)) { OBJECT } else { one.ty.clone() };
                items.push(Item { val: Val::Reg(reg), ty, is_exact: false });
            }
            let block = self.block(params);
            self.starts.insert(key.clone(), (block, items));
            self.todo.push(key.clone());
        }
        let (block, items) = self.starts[&key].clone();
        if items.len() != stack.len() {
            return Err("has a stack that nobody understands".into());
        }
        let mut with = vec![];
        for (which, one) in self.held(at) {
            // What's known about it stays behind here
            if self.is_unordered(&one) && self.is_read(at, which) {
                self.shows_order(&one);
            }
            // Whoever comes in from another region hasn't set it yet, or long ago
            with.push(if one.is_exact { Val::Undefined(self.kind(&one.ty)) } else { one.val });
        }
        for (place, (item, one)) in items.iter().zip(stack).enumerate() {
            if (item.ty != one.ty || self.is_box(one) || self.is_this(item) && !self.is_this(one)) && item.ty != OBJECT && self.kind(&item.ty) == Kind::Address && self.mixed.insert((key.clone(), place)) {
                return Err(AGAIN.into());
            }
            with.push(self.fit(one, &item.ty));
        }
        Ok(Jump { to: block, with })
    }

    fn goto(&mut self, at: u32, inside: Inside) -> Res<()> {
        let stack = std::mem::take(&mut self.stack);
        let jump = self.start(at, inside, &stack)?;
        self.end(End::Goto(jump));
        Ok(())
    }

    /// Where an error goes on that comes up here: a block that takes it, or nothing if it leaves the function.
    fn catcher(&mut self, from: usize, at: u32, inside: &Inside) -> Res<Option<BlockId>> {
        let clauses = &self.code.clauses;
        let found = (from..clauses.len()).find(|one| clauses[*one].tried.contains(&at));
        if let Some(&(clause, Then::Answers)) = inside.last()
            && let Does::Asks(begins) = clauses[clause].does
            && found.is_none_or(|one| !(begins..clauses[clause].handler.start).contains(&clauses[one].tried.start))
        {
            // Whatever goes wrong while a filter decides means no
            let mut outer = inside.clone();
            outer.pop();
            let block = self.block(vec![]);
            let before = std::mem::replace(&mut self.now, block.at());
            let error = self.load(Kind::Address, self.errors[clause].clone(), false);
            self.goes_wrong(clause + 1, clauses[clause].tried.start, &outer, error)?;
            self.now = before;
            let taken = self.reg();
            let param = self.block(vec![(taken, Kind::Address)]);
            self.blocks[param.at()] = (Block { end: End::Goto(Jump { to: block, with: vec![] }), ..self.blocks[param.at()].0.clone() }, true);
            return Ok(Some(param));
        }
        let Some(clause) = found else { return Ok(None) };
        let (does, tried, handler) = (clauses[clause].does, clauses[clause].tried.start, clauses[clause].handler.start);
        let inside = self.frames(inside, tried);
        if let Some(known) = self.catchers.get(&(clause, inside.clone())) {
            return Ok(Some(*known));
        }
        let error = self.reg();
        let block = self.block(vec![(error, Kind::Address)]);
        self.catchers.insert((clause, inside.clone()), block);
        let before = std::mem::replace(&mut self.now, block.at());
        self.store(Kind::Address, Val::Reg(error), self.errors[clause].clone());
        let exception = self.class("System.Exception");
        let item = Item { val: Val::Reg(error), ty: exception, is_exact: false };
        let with = |then| inside.iter().copied().chain([(clause, then)]).collect::<Inside>();
        match does {
            Does::Catches(token) => {
                let ty = self.maker.shapes.world.ty(self.env, token);
                let is_it = self.is_a(&item, &ty);
                let yes = self.start(handler, inside.clone(), &[item])?;
                let other = self.block(vec![]);
                self.end(End::If { when: is_it, yes, no: Jump { to: other, with: vec![] } });
                self.now = other.at();
                self.goes_wrong(clause + 1, tried, &inside, Val::Reg(error))?;
            }
            Does::Asks(begins) => {
                let jump = self.start(begins, with(Then::Answers), &[item])?;
                self.end(End::Goto(jump));
            }
            Does::Finally | Does::Fault => {
                let jump = self.start(handler, with(Then::Throws), &[])?;
                self.end(End::Goto(jump));
            }
        }
        self.now = before;
        Ok(Some(block))
    }

    fn goes_wrong(&mut self, from: usize, at: u32, inside: &Inside, error: Val) -> Res<()> {
        let place = self.here();
        let end = match self.catcher(from, at, inside)? {
            Some(to) => End::Goto(Jump { to, with: vec![error] }),
            None => End::Crash(place, Thrown::This(error)),
        };
        self.end(end);
        Ok(())
    }

    fn throw(&mut self, error: Val) -> Res<()> {
        let inside = self.inside.clone();
        self.goes_wrong(0, self.at, &inside, error)
    }

    /// If what's called here crashes: with an error that nobody knows.
    fn if_crash(&mut self) -> Res<Option<Jump>> {
        let inside = self.inside.clone();
        let Some(to) = self.catcher(0, self.at, &inside)? else { return Ok(None) };
        let block = self.block(vec![]);
        let before = std::mem::replace(&mut self.now, block.at());
        let error = self.unknown(Kind::Address, CAUGHT, true);
        self.end(End::Goto(Jump { to, with: vec![error] }));
        self.now = before;
        Ok(Some(Jump { to: block, with: vec![] }))
    }

    fn class(&mut self, name: &str) -> Ty {
        self.world().find("System.Private.CoreLib", name).map_or(OBJECT, |key| Ty::Named(key, [].into()))
    }

    /// An error of this class, if it's so.
    fn throw_if(&mut self, when: Val, class: &str) -> Res<()> {
        let (bad, good) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when, yes: Jump { to: bad, with: vec![] }, no: Jump { to: good, with: vec![] } });
        self.now = bad.at();
        self.throw_new(class)?;
        self.now = good.at();
        Ok(())
    }

    fn throw_new(&mut self, class: &str) -> Res<()> {
        let ty = self.class(class);
        let error = self.object(&ty)?;
        self.throw(error)
    }

    /// Is somebody here waiting for errors?
    fn is_watched(&self) -> bool {
        !self.inside.is_empty() || self.code.clauses.iter().any(|one| one.tried.contains(&self.at))
    }

    /// Whoever goes on from here has an address. The answer says whether a step that reads from it has to look itself.
    fn not_null(&mut self, item: &Item) -> Res<bool> {
        if item.is_exact || matches!(item.val, Val::Sym(..)) || matches!(item.ty, Ty::Ref(_)) {
            return Ok(false);
        }
        if self.is_watched() {
            let is_null = self.compare(Compare::Equal, 64, item.val.clone(), Val::Num(0, 64));
            self.throw_if(is_null, "System.NullReferenceException")?;
            return Ok(false);
        }
        Ok(true)
    }

    // --- objects

    /// A new one, with nothing but zeros in its fields.
    fn object(&mut self, ty: &Ty) -> Res<Val> {
        self.object_for(ty, "")
    }

    /// `more`: see `table_for`.
    fn object_for(&mut self, ty: &Ty, more: &str) -> Res<Val> {
        let Some(laid) = self.maker.shapes.laid(ty) else { return Ok(self.unknown(Kind::Address, "is laid out in a way of its own", true)) };
        let size = if self.maker.shapes.is_delegate(ty) { HEAD } else { laid.size };
        let room = self.room(size.max(FIELDS), false);
        let table = self.maker.table_for(ty, more);
        self.set_head(&room, 0, Val::Sym(table, 0), Kind::Address);
        self.number(ty, &room);
        Ok(room)
    }

    fn number(&mut self, ty: &Ty, room: &Val) {
        let number = if has_open(ty) { self.unknown(Kind::Num(32), "is the number of a class that depends on its types", true) } else { Val::Num(self.maker.shapes.number(ty) as u128, 32) };
        self.set_head(room, NUMBER, number, Kind::Num(32));
    }

    /// What's in a `Nullable<int>`. In a box, there's only ever that.
    fn in_nullable(&mut self, ty: &Ty) -> Option<Ty> {
        if self.world().is_system(ty, &["System.Nullable`1"]) { args_of(ty).first().cloned() } else { None }
    }

    /// One bit. It has to be an object, and not null.
    fn is_a(&mut self, item: &Item, ty: &Ty) -> Val {
        if let Some(inner) = self.in_nullable(ty) {
            return self.is_a(item, &inner);
        }
        let known = if has_open(&item.ty) || has_open(ty) { None } else { self.world().is_a(&item.ty, ty) };
        match known {
            Some(true) => return Val::Num(1, 1),
            Some(false) if item.is_exact => return Val::Num(0, 1),
            _ if has_open(ty) || matches!(ty, Ty::Lost(_) | Ty::List(_) | Ty::Grid(..)) => return self.unknown(Kind::Num(1), "is or isn't of a type that isn't known here", true),
            _ => {}
        }
        let number = self.head_of(&item.val, NUMBER, Kind::Num(32), false);
        let own = self.maker.shapes.number(ty);
        let base = self.maker.shapes.world.class_of(ty).and_then(|one| one.base.clone());
        let is_case = base.is_some_and(|base| self.maker.shapes.cases(&filled(&base, args_of(ty), &[])).is_some());
        // A `Func<string>` is a `Func<obj>` as well, and nobody can write a class below either
        let varies = self.maker.shapes.is_delegate(ty) && !args_of(ty).is_empty();
        if is_case || self.maker.shapes.is_exact(ty) && !varies {
            return self.compare(Compare::Equal, 32, number, Val::Num(own as u128, 32));
        }
        let symbol = match self.maker.tests.iter().find(|one| one.0 == *ty) {
            Some(known) => known.1,
            None => {
                let symbol = self.maker.unit.symbol(&format!("is it a {}", self.maker.shapes.world.shown(ty)));
                self.maker.unit.symbols[symbol.at()].is_private = true;
                self.maker.tests.push((ty.clone(), symbol));
                symbol
            }
        };
        let to = self.reg();
        self.emit(What::Call { to: Some(to), kind: Kind::Num(1), who: Who::Known(symbol), args: vec![(number, Kind::Num(32))], if_crash: None });
        Val::Reg(to)
    }

    /// Something else may happen here if somebody hands over null where F# has none. Two lists or two records are compared with null all the time,
    /// but only by code that nobody has written, and what comes out then could also come out otherwise.
    fn asks_for_null(&mut self, item: &Item) {
        let world = &mut self.maker.shapes.world;
        let class = world.row(self.method).class;
        let is_made_up = library::is_generated(world, self.method) || world.class((self.method.0, class)).name.ends_with("+HashCompare");
        let is_open = matches!(item.ty, Ty::OfClass(_) | Ty::OfMethod(_)) || item.ty == OBJECT;
        if is_made_up || !is_open && !self.maker.shapes.is_never_null(&item.ty) || self.maker.shapes.world.is_system(&item.ty, &["Microsoft.FSharp.Collections.FSharpList`1"]) {
            return;
        }
        let method = self.method;
        self.maker.asks_for_null.insert(method);
    }

    /// The object itself if it's one of these, and null otherwise.
    fn is_instance(&mut self, item: &Item, ty: &Ty) -> Val {
        if self.maker.shapes.world.is_a(&item.ty, ty) == Some(true) {
            return item.val.clone();
        }
        let to = self.reg();
        let (some, done) = (self.block(vec![]), self.block(vec![(to, Kind::Address)]));
        let is_there = self.compare(Compare::Differs, 64, item.val.clone(), Val::Num(0, 64));
        self.end(End::If { when: is_there, yes: Jump { to: some, with: vec![] }, no: Jump { to: done, with: vec![Val::Num(0, 64)] } });
        self.now = some.at();
        let is_it = self.is_a(item, ty);
        self.end(End::If { when: is_it, yes: Jump { to: done, with: vec![item.val.clone()] }, no: Jump { to: done, with: vec![Val::Num(0, 64)] } });
        self.now = done.at();
        Val::Reg(to)
    }

    fn boxed(&mut self, item: &Item, ty: &Ty) -> Res<Item> {
        if has_open(ty) && matches!(ty, Ty::OfClass(_) | Ty::OfMethod(_)) || self.maker.shapes.world.is_system(ty, &["System.Nullable`1"]) {
            let val = self.unknown(Kind::Address, "is a value of a type that isn't known here", true);
            return Ok(Item { val, ty: OBJECT, is_exact: false });
        }
        if let Ty::Lost(name) = ty {
            return Err(format!("puts {name} into an object, and nobody can find that").into());
        }
        let is_value = matches!(ty, Ty::Plain(one) if !matches!(*one, plain::OBJECT | plain::STRING)) || self.maker.shapes.is_struct(ty);
        if !is_value {
            return Ok(item.clone());
        }
        let size = self.kind(ty).size();
        let room = self.room(FIELDS + size, false);
        // A tuple only compares what's in it, or writes it down without a format, unless somebody takes it out of there
        let world = &mut self.maker.shapes.world;
        let row = world.row(self.method).class;
        let class = world.class((self.method.0, row));
        let is_in_tuple = class.whose == Whose::System && class.name.starts_with("System.Tuple`") && !world.hooks.contains_key(&Hook::Items);
        let is_date = self.maker.shapes.world.is_system(ty, &["System.DateTime"]);
        let is_usual = is_in_tuple || is_date && self.is_only_written();
        let table = self.maker.table_for(ty, if is_usual { library::AS_USUAL } else { "" });
        self.set_head(&room, 0, Val::Sym(table, 0), Kind::Address);
        self.number(ty, &room);
        let at = self.further(&room, FIELDS);
        self.store_as(item, ty, at);
        Ok(Item { val: room, ty: ty.clone(), is_exact: true })
    }

    /// The address of the value in a box, or an error if there's another one in it.
    fn unboxed(&mut self, item: &Item, ty: &Ty) -> Res<Val> {
        if !item.is_exact {
            let is_null = self.compare(Compare::Equal, 64, item.val.clone(), Val::Num(0, 64));
            self.throw_if(is_null, "System.NullReferenceException")?;
        }
        let plain = self.maker.shapes.plain(ty);
        let is_it = if matches!(plain, Ty::Plain(one) if number_of(one).is_some()) {
            let number = self.head_of(&item.val, NUMBER, Kind::Num(32), false);
            let made_of = self.math(Math::And, 32, number, Val::Num(ALIKE as u128, 32));
            let wanted = self.maker.shapes.number(ty) & ALIKE;
            self.compare(Compare::Equal, 32, made_of, Val::Num(wanted as u128, 32))
        } else {
            let as_object = Item { ty: if item.is_exact { item.ty.clone() } else { OBJECT }, ..item.clone() };
            self.is_a(&as_object, ty)
        };
        let is_other = self.not(is_it);
        self.throw_if(is_other, "System.InvalidCastException")?;
        Ok(self.further(&item.val, FIELDS))
    }

    fn unbox_any(&mut self, item: &Item, ty: &Ty) -> Res<()> {
        let in_nullable = self.in_nullable(ty);
        if matches!(ty, Ty::OfClass(_) | Ty::OfMethod(_)) || in_nullable.is_some() {
            if let Some(inner) = in_nullable.filter(|one| !has_open(one)) {
                // Null is one without a value, and everything else has to be just what's in there. An enum isn't an `int` here, though it can be taken out as one
                let done = self.block(vec![]);
                let is_there = self.compare(Compare::Differs, 64, item.val.clone(), Val::Num(0, 64));
                self.only_if(is_there, done);
                let is_it = self.is_a(item, &inner);
                let is_other = self.not(is_it);
                self.throw_if(is_other, "System.InvalidCastException")?;
                self.end(End::Goto(Jump { to: done, with: vec![] }));
                self.now = done.at();
            } else {
                // Nobody knows here whether it's one of those, or whether that's a type that can be null
                let is_null = self.compare(Compare::Equal, 64, item.val.clone(), Val::Num(0, 64));
                for (when, class) in [(Some(is_null), "System.NullReferenceException"), (None, "System.InvalidCastException")] {
                    let maybe = self.unknown(Kind::Num(1), "is or isn't of a type that isn't known here", true);
                    let is_other = when.map_or(maybe.clone(), |one| self.math(Math::And, 1, one, maybe));
                    self.throw_if(is_other, class)?;
                }
            }
            let kind = self.kind(ty);
            let val = self.unknown(kind, "is a value of a type that isn't known here", true);
            self.push(val, ty, false);
        } else if matches!(ty, Ty::Plain(one) if !matches!(*one, plain::OBJECT | plain::STRING)) || self.maker.shapes.is_struct(ty) {
            let at = self.unboxed(item, ty)?;
            let val = self.load_as(ty, at, false);
            self.push(val, ty, false);
        } else {
            self.cast(item, ty)?;
        }
        Ok(())
    }

    fn cast(&mut self, item: &Item, ty: &Ty) -> Res<()> {
        if self.maker.shapes.world.is_a(&item.ty, ty) != Some(true) {
            let done = self.block(vec![]);
            let is_there = self.compare(Compare::Differs, 64, item.val.clone(), Val::Num(0, 64));
            self.only_if(is_there, done);
            let is_it = self.is_a(item, ty);
            let is_other = self.not(is_it);
            self.throw_if(is_other, "System.InvalidCastException")?;
            self.end(End::Goto(Jump { to: done, with: vec![] }));
            self.now = done.at();
            // A `string[]` that somebody takes for an `obj[]` is still one of texts
            self.push(item.val.clone(), ty, item.is_exact && !matches!(ty, Ty::List(_)));
        } else {
            self.stack.push(item.clone());
        }
        Ok(())
    }

    // --- arrays and texts

    fn count(&mut self, item: &Item) -> Res<Val> {
        if let Val::Reg(one) = &item.val && let Some(known) = self.counts.get(one) {
            return Ok(known.clone());
        }
        let null_crashes = self.not_null(item)?;
        let at = self.further(&item.val, COUNT);
        let count = self.load(Kind::Num(64), at, null_crashes);
        // Nothing has more than that
        let is_bigger = self.compare(Compare::LessU, 64, Val::Num(i32::MAX as u128, 64), count.clone());
        self.never(is_bigger);
        Ok(count)
    }

    /// Nothing goes on from here if that's so.
    fn never(&mut self, when: Val) {
        let (never, next) = (self.block(vec![]), self.block(vec![]));
        let place = self.here();
        self.end(End::If { when, yes: Jump { to: never, with: vec![] }, no: Jump { to: next, with: vec![] } });
        self.blocks[never.at()] = (Block { params: vec![], steps: vec![], end: End::Crash(place, Thrown::Plain) }, true);
        self.now = next.at();
    }

    fn element(&mut self, list: &Item, index: &Item, size: u64) -> Res<Val> {
        let count = self.count(list)?;
        let index = match self.kind(&index.ty) {
            Kind::Num(32) => self.turn(Turn::WiderU, Kind::Num(32), Kind::Num(64), index.val.clone()),
            _ => index.val.clone(),
        };
        let is_in = self.compare(Compare::LessU, 64, index.clone(), count);
        let is_out = self.not(is_in);
        self.throw_if(is_out, "System.IndexOutOfRangeException")?;
        let first = self.head_of(&list.val, ADDRESS, Kind::Address, false);
        let to = self.reg();
        self.emit(What::Move { to, from: first, plus: 0, by: vec![(index, size as i64)], within: u64::MAX });
        Ok(Val::Reg(to))
    }

    /// An `obj[]` can be a `string[]` for real, and then only texts go in there. `item`: what goes in, or nothing if somebody wants the address of a place.
    fn fits_in(&mut self, list: &Item, ty: &Ty, item: Option<&Item>) -> Res<()> {
        let is_object = self.kind(ty) == Kind::Address;
        let varies = self.maker.shapes.is_delegate(ty) && !args_of(ty).is_empty();
        if !is_object || self.maker.shapes.is_exact(ty) && !matches!(ty, Ty::List(_)) && !varies || item.is_some_and(|one| matches!(one.val, Val::Num(0, _))) {
            return Ok(());
        }
        let wanted = Ty::List(ty.clone().into());
        if list.is_exact && list.ty == wanted && item.is_none_or(|one| self.world().is_a(&one.ty, ty) == Some(true)) {
            return Ok(());
        }
        let done = self.block(vec![]);
        if let Some(item) = item {
            let is_there = self.compare(Compare::Differs, 64, item.val.clone(), Val::Num(0, 64));
            self.only_if(is_there, done);
        }
        if !has_open(ty) {
            let number = self.head_of(&list.val, NUMBER, Kind::Num(32), false);
            let own = self.maker.shapes.number(&wanted);
            let is_other = self.compare(Compare::Differs, 32, number, Val::Num(own as u128, 32));
            self.only_if(is_other, done);
        }
        let maybe = self.unknown(Kind::Num(1), "is or isn't an array of a type that isn't known here", true);
        self.throw_if(maybe, "System.ArrayTypeMismatchException")?;
        self.end(End::Goto(Jump { to: done, with: vec![] }));
        self.now = done.at();
        Ok(())
    }

    fn new_list(&mut self, count: &Item, ty: &Ty) -> Res<()> {
        let count = self.fit(count, &NATIVE);
        let is_negative = self.compare(Compare::LessS, 64, count.clone(), Val::Num(0, 64));
        self.throw_if(is_negative, "System.OverflowException")?;
        let list = Ty::List(ty.clone().into());
        let room = self.room(HEAD, false);
        self.number(&list, &room);
        let size = self.kind(ty).size().max(1);
        let size = if size == 1 { count.clone() } else { self.math(Math::Mul, 64, count.clone(), Val::Num(size as u128, 64)) };
        let first = self.reg();
        self.emit(What::Room { to: first, size, align: 8, is_local: false, is_zero: true });
        for (at, val, kind) in [(ADDRESS, Val::Reg(first), Kind::Address), (COUNT, count, Kind::Num(64))] {
            self.set_head(&room, at, val, kind);
        }
        self.push(room, &list, true);
        Ok(())
    }

    fn text(&mut self, text: &[u16]) -> Val {
        let name = format!("text {:?}", String::from_utf16_lossy(text));
        let unit = &mut self.maker.unit;
        let symbol = unit.symbol(&name);
        if unit.symbols[symbol.at()].is == Is::Elsewhere {
            let letters = unit.symbol(&format!("the letters of {name}"));
            let parts = text.iter().zip(0..).map(|(one, at)| (at * 2, Val::Num(*one as u128, 16), Kind::Num(16))).collect();
            unit.add_global(Global { symbol: letters, size: text.len().max(1) as u64 * 2, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
            let number = self.maker.shapes.number(&Ty::Plain(plain::STRING));
            let parts = vec![(NUMBER, Val::Num(number as u128, 32), Kind::Num(32)), (ADDRESS, Val::Sym(letters, 0), Kind::Address), (COUNT, Val::Num(text.len() as u128, 64), Kind::Num(64))];
            unit.add_global(Global { symbol, size: HEAD, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
            for one in [symbol, letters] {
                unit.symbols[one.at()].is_private = true;
            }
        }
        Val::Sym(symbol, 0)
    }

    /// The address of a static field of the project.
    fn static_field(&mut self, of: &Ty, index: usize) -> Option<(Val, Ty)> {
        let key = self.world().key(of).filter(|one| self.maker.is_ours(one.0))?;
        let class = self.maker.shapes.world.class(key);
        let field = &class.fields[index];
        let ty = filled(&field.ty, args_of(of), &[]);
        let name = format!("{}.{}", self.maker.shapes.world.shown(of), field.name);
        let size = self.kind(&ty).size().max(1);
        let symbol = self.maker.unit.symbol(&name);
        if self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere {
            let may_get_code = self.maker.shapes.has_code(&ty);
            self.maker.unit.add_global(Global { symbol, size, align: 8, parts: vec![], is_constant: false, may_get_code, place: WHERE });
            let kind = self.kind(&ty);
            self.maker.statics.push((symbol, kind, field.flags & flag::INIT_ONLY != 0));
        }
        Some((Val::Sym(symbol, 0), ty))
    }

    /// Whoever comes first makes the class start, and this could be the one.
    fn starts(&mut self, of: &Ty) -> Res<()> {
        let Some(symbol) = self.start_of(of) else { return Ok(()) };
        let if_crash = self.if_crash()?;
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(symbol), args: vec![], if_crash });
        Ok(())
    }

    fn start_of(&mut self, of: &Ty) -> Option<SymId> {
        let world = &mut self.maker.shapes.world;
        let is_of_people = world.key(of).is_some_and(|one| world.all[one.0 as usize].whose != Whose::System);
        let start = world.start_of(of).filter(|one| is_of_people && one.key != self.method)?;
        let symbol = self.maker.symbol(&start);
        self.maker.begins(symbol);
        Some(symbol)
    }

    /// The bytes that an array begins with, for `[| 31; 28; .. |]`.
    fn bytes_of(&mut self, token: u32, each: u64) -> Option<(Val, u64)> {
        let Member::Field(of, index) = self.maker.shapes.world.member(self.env, token) else { return None };
        let (key, class) = (self.world().key(&of)?, self.world().class_of(&of)?);
        let field = &class.fields[index];
        let image = self.maker.shapes.world.all[key.0 as usize].clone();
        let address = image.image.cell(FIELD_RVA, image.image.find(FIELD_RVA, 1, field.row).next()?, 0);
        let size = match self.world().key(&field.ty) {
            Some(one) if number_of_ty(&field.ty).is_none() => {
                let image = self.maker.shapes.world.all[one.0 as usize].clone();
                image.image.cell(CLASS_LAYOUT, image.image.find(CLASS_LAYOUT, 2, one.1).next()?, 1) as u64
            }
            _ => self.kind(&field.ty).size(),
        };
        let bytes = image.image.from(address)?.get(..size as usize)?;
        let symbol = self.maker.unit.symbol(&format!("the bytes of {}, by {each}", field.name));
        if self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere {
            let parts = bytes.chunks_exact(each as usize).zip(0..).map(|(one, at)| (at * each, Val::Num(one.iter().rev().fold(0, |sum, one| sum << 8 | *one as u128), each as u8 * 8), Kind::Num(each as u8 * 8))).collect();
            self.maker.unit.add_global(Global { symbol, size, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
        }
        Some((Val::Sym(symbol, 0), size))
    }
}

/// Is it nothing, or a culture that .NET gives to whoever asks?
fn is_plain_culture(world: &mut World, env: &Env, step: &Op) -> bool {
    let gives = |world: &mut World, one: &Method| world.is_system(&one.of, &["System.Globalization.CultureInfo"]) && !world.row(one.key).sig.has_this && world.row(one.key).sig.takes.is_empty();
    step.code == 0x14 || step.code == op::CALL && matches!(world.member(env, step.arg as u32), Member::Method(one) if gives(world, &one))
}

/// If the start of its own class needs nothing, then nobody has to look at it at each method again: that only makes mistakes harder to show.
pub fn drop_harmless_starts(unit: &mut Unit, made: &[super::source::Compiled], outside: &FxHashMap<Text, Outside>, asks_ways: &FxHashSet<Text>) {
    let crashes: Vec<SymId> = unit.begins.iter().copied().filter(|one| !comes_back(unit, *one, 0)).collect();
    for block in unit.functions.iter_mut().flat_map(|one| &mut one.blocks) {
        let stops = |one: &Step| matches!(&one.what, What::Call { who: Who::Known(one), .. } if crashes.contains(one));
        if let Some(at) = block.steps.iter().position(stops) {
            block.steps.truncate(at + 1);
            block.end = match &block.steps[at] {
                Step { what: What::Call { if_crash: Some(to), .. }, .. } => End::Goto(to.clone()),
                one => End::Crash(one.place, Thrown::Nothing),
            };
        }
    }
    let harmless: Vec<SymId> = unit.begins.iter().copied().filter(|one| !crashes.contains(one) && needs_nothing(unit, *one, outside, asks_ways)).collect();
    let lazy: FxHashMap<SymId, &Vec<BlockId>> = made.iter().map(|one| (unit.symbol(&one.symbol), &one.lazy_starts)).collect();
    for function in &mut unit.functions {
        let lazy = lazy.get(&function.symbol);
        for (_, block) in (0..).zip(&mut function.blocks).filter(|one| one.0 == 0 || lazy.is_some_and(|all| all.contains(&BlockId::new(one.0)))) {
            block.steps.retain(|one| !matches!(&one.what, What::Call { who: Who::Known(one), .. } if harmless.contains(one)));
        }
    }
}

/// Where an object comes from outside but can only be of one class, everybody here can see what its methods do. Those that need nothing, so that it's no
/// matter if somebody calls them.
pub fn harmless_tables(unit: &mut Unit, outside: &FxHashMap<Text, Outside>, asks_ways: &FxHashSet<Text>) -> Vec<Text> {
    let mut found: Vec<Text> = unit.types.iter().filter_map(|one| if let Type::Struct { name, .. } = one { name.strip_prefix(TABLE)?.strip_prefix(" of ").map(Text::from) } else { None }).collect();
    found.sort_unstable();
    found.dedup();
    found.retain(|one| {
        let table = unit.symbol(&format!("the methods of {one}"));
        needs_nothing(unit, table, outside, asks_ways)
    });
    found
}

/// Numbers have no functions in them, and nobody knows what comes of calling one.
pub fn mute(unit: &mut Unit, tables: &[Text]) {
    let number = unit.add_type(Type::Num { bits: 64, signed: false, only: None, shown: Shown::Number });
    for one in &mut unit.types {
        if let Type::Struct { name, fields, .. } = one
            && name.strip_prefix(TABLE).and_then(|one| one.strip_prefix(" of ")).is_some_and(|one| tables.binary_search_by(|two| (**two).cmp(one)).is_ok())
        {
            fields.iter_mut().for_each(|one| one.ty = number);
        }
    }
}

/// If a start always crashes, nothing of the class ever runs.
fn comes_back(unit: &Unit, one: SymId, deep: usize) -> bool {
    let Is::Function(at) = unit.symbols[one.at()].is else { return true };
    let blocks = &unit.functions[at as usize].blocks;
    let (mut seen, mut todo) = (vec![false; blocks.len()], vec![BlockId::new(0)]);
    while let Some(at) = todo.pop() {
        if std::mem::replace(&mut seen[at.at()], true) {
            continue;
        }
        let never = |one: &Step| matches!(one.what, What::Call { who: Who::Known(below), if_crash: None, .. } if deep < 8 && !comes_back(unit, below, deep + 1));
        if blocks[at.at()].steps.iter().any(never) {
            continue;
        }
        match &blocks[at.at()].end {
            End::Give(_) => return true,
            End::Crash(..) | End::Never => {}
            End::Goto(to) => todo.push(to.to),
            End::If { when, yes, no } => {
                // `if false` stands in front of what the compiler has put together
                let is_so = blocks[at.at()].steps.last().and_then(|one| match &one.what {
                    What::Compare { to, op: Compare::Equal, a: Val::Num(a, _), b: Val::Num(b, _), .. } if *when == Val::Reg(*to) => Some(a == b),
                    _ => None,
                });
                todo.extend((is_so != Some(false)).then_some(yes.to));
                todo.extend((is_so != Some(true)).then_some(no.to));
            }
            _ => return true,
        }
    }
    false
}

/// Neither does anything that it calls. What it only puts somewhere, such as the inside of `lazy (..)`, doesn't run then.
fn needs_nothing(unit: &Unit, first: SymId, outside: &FxHashMap<Text, Outside>, asks_ways: &FxHashSet<Text>) -> bool {
    let (mut seen, mut todo) = (FxHashSet::default(), vec![first]);
    // Whoever calls what it's handed may get something that only a variable leads to, and nobody sees here what others have put there
    let (mut calls_handed, mut reads) = (false, false);
    let mut mentioned = vec![];
    while let Some(one) = todo.pop().or_else(|| if calls_handed { mentioned.pop() } else { None }) {
        if calls_handed && reads {
            return false;
        }
        if !seen.insert(one) {
            continue;
        }
        let Symbol { name, is, .. } = &unit.symbols[one.at()];
        match *is {
            Is::Global(at) => unit.globals[at as usize].parts.iter().for_each(|one| names_in(&one.1, &mut |one| todo.push(one))),
            Is::Function(at) => {
                let function = &unit.functions[at as usize];
                // What compares two objects by the rules of somebody else calls those, and whoever hands them over answers for them
                let is_handed = !function.is_ours && ["System.Collections.IEqualityComparer", "System.Collections.IComparer"].iter().any(|one| name.contains(one));
                for block in &function.blocks {
                    for step in &block.steps {
                        match step.what {
                            What::Call { who: Who::Value(_), .. } if is_handed => {}
                            What::Unknown { is_harmless: false, .. } | What::Call { who: Who::Value(_), .. } => return false,
                            What::Call { who: Who::Known(one), .. } => todo.push(one),
                            What::Unknown { kind: Kind::Address, .. } => reads = true,
                            _ => {}
                        }
                        // To write there or to read a number is nothing
                        let into = if let What::Store { at: Val::Sym(one, _), .. } | What::Load { at: Val::Sym(one, _), kind: Kind::Num(_), .. } = step.what { Some(one) } else { None };
                        let is_variable = |one: SymId| Some(one) != into && matches!(unit.symbols[one.at()].is, Is::Global(at) if !unit.globals[at as usize].is_constant);
                        vals_of(&step.what, &mut |one| names_in(one, &mut |one| reads |= is_variable(one)));
                        vals_of(&step.what, &mut |one| names_in(one, &mut |one| mentioned.push(one)));
                    }
                    vals_at_end(&block.end, &mut |one| names_in(one, &mut |one| mentioned.push(one)));
                }
            }
            Is::Elsewhere if outside.get(name).is_some_and(|one| one.needs == Needs::NOTHING && one.open.is_none()) => calls_handed |= outside[name].calls_handed() || asks_ways.contains(name),
            Is::Elsewhere => return false,
        }
    }
    !(calls_handed && reads)
}

/// Does one of these ways lead there?
fn is_reached(succ: &[Vec<usize>], mut todo: Vec<usize>, there: usize) -> bool {
    let mut seen = vec![false; succ.len()];
    while let Some(one) = todo.pop() {
        if one == there {
            return true;
        }
        if !std::mem::replace(&mut seen[one], true) {
            todo.extend(&succ[one]);
        }
    }
    false
}

fn number_of_ty(ty: &Ty) -> Option<(u8, bool)> {
    if let Ty::Plain(one) = ty { number_of(*one) } else { None }
}
