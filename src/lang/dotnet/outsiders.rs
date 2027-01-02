//! Everything is public by default in F#, and whoever has `let table = [| 31; 28; 31 |]` from a library can write into it. Nobody does that, but nobody
//! here can know. So the answers take what's in there as it is, and say so: which functions rely on that?
//!
//! What nobody can change needs no such words: the length of an array, a list, a field that isn't mutable. And neither does what never leaves the project.
//!
//! The same goes for null where F# has none. Mostly, it's no matter: whoever follows one crashes, and gives nothing. Only a function that asks for null, or
//! that catches what goes wrong, relies on nobody handing it over.

use super::lower::Lowered;
use super::shape::{ADDRESS, CLOSED, COUNT, HEAD, NUMBER, Shapes, is_holder};
use super::world::*;
use crate::core::form::*;
use crate::core::needs::{vals_at_end, vals_of};
use crate::core::program::names_in;
use rustc_hash::{FxHashMap, FxHashSet};

/// What an address leads to: something that hangs on this field, of this type, and so many bytes behind its beginning. `None`: nobody knows that.
#[derive(Clone, PartialEq)]
struct Lead {
    field: usize,
    ty: Option<Ty>,
    at: Option<u64>,
}

struct Field {
    symbol: SymId,
    ty: Ty,
    name: String,
    /// Somebody outside can get at it.
    is_given: bool,
    /// It went somewhere where nobody here follows it: any function that names it may read what's in it.
    is_loose: bool,
}

struct Search<'a> {
    shapes: &'a mut Shapes,
    unit: &'a Unit,
    fields: Vec<Field>,
    by_symbol: FxHashMap<SymId, usize>,
    /// For each function: its registers, what it gives back, and what it reads the changeable part of.
    regs: Vec<Vec<Vec<Lead>>>,
    gives: Vec<Vec<Lead>>,
    reads: Vec<FxHashSet<usize>>,
    /// Functions that somebody outside may call, and those that are called through an object.
    is_seen: Vec<bool>,
    is_shape: Vec<bool>,
    has_changed: bool,
}

/// What the project takes for granted, for `Unit::assumed`, which carries it on to everything that builds on it.
/// `asks_for_null`: in these, it matters whether something is null.
pub fn assumed(shapes: &mut Shapes, unit: &Unit, made: &[Lowered], asks_for_null: &FxHashSet<Key>) -> Vec<(SymId, Text)> {
    let symbols: FxHashMap<&str, SymId> = std::iter::zip(unit.symbols.iter().map(|one| &*one.name), 0..).collect();
    let mut fields = vec![];
    let for_others = shapes.fields_for_others();
    for key in shapes.own.clone() {
        let class = shapes.world.class(key);
        for (index, field) in class.fields.iter().enumerate().filter(|one| one.1.is_static() && one.1.flags & flag::LITERAL == 0) {
            let of = shapes.world.itself(key);
            let name = format!("{}.{}", shapes.world.shown(&of), field.name);
            let Some(&symbol) = symbols.get(&*name).filter(|_| shapes.can_change(&field.ty, &mut vec![])) else { continue };
            let name = field.name.split('@').next().unwrap_or_default().to_string();
            fields.push(Field { symbol, ty: field.ty.clone(), name, is_given: for_others.contains(&(key, index)), is_loose: false });
        }
    }
    if shapes.is_closed {
        fields.clear(); // nobody else is there
    }
    let (mut is_seen, mut is_shape) = (vec![false; unit.functions.len()], vec![false; unit.functions.len()]);
    for one in made {
        if let Some(Is::Function(at)) = symbols.get(&*one.symbol).map(|one| unit.symbols[*one as usize].is) {
            is_shape[at as usize] = shapes.world.row(one.method.key).is(flag::VIRTUAL);
            is_seen[at as usize] = shapes.gives_to_others(&one.method);
        }
    }
    let by_symbol = fields.iter().enumerate().map(|(at, one)| (one.symbol, at)).collect();
    let regs = unit.functions.iter().map(|one| vec![vec![]; one.registers as usize]).collect();
    let many = unit.functions.len();
    let mut search = Search { shapes, unit, fields, by_symbol, regs, gives: vec![vec![]; many], reads: vec![FxHashSet::default(); many], is_seen, is_shape, has_changed: true };
    while std::mem::take(&mut search.has_changed) {
        (0..many).for_each(|at| search.follow(at));
    }
    let names: Vec<FxHashSet<SymId>> = unit.functions.iter().map(names_of).collect();
    let place = |one: SymId| if let Is::Function(at) = unit.symbols[one as usize].is { Some(at as usize) } else { None };
    let starts: Vec<usize> = unit.begins.iter().filter_map(|one| place(*one)).collect();
    let sets = |at: usize| unit.functions[at].blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Store { at: Val::Sym(to, _), .. } = one.what { Some(to) } else { None });
    let below = |first: usize| {
        let (mut seen, mut todo) = (vec![first], vec![first]);
        while let Some(one) = todo.pop() {
            let more: Vec<usize> = names[one].iter().filter_map(|one| place(*one)).filter(|one| !seen.contains(one) && !starts.contains(one)).collect();
            (seen.extend(&more), todo.extend(more));
        }
        seen.into_iter()
    };
    let mut found = vec![];
    for (at, field) in search.fields.iter().enumerate().filter(|one| one.1.is_given) {
        let text: Text = format!("nobody outside changes what's in {}", field.name).into();
        let mut readers: Vec<bool> = std::iter::zip(&search.reads, &names).map(|one| one.0.contains(&at) || field.is_loose && one.1.contains(&field.symbol)).collect();
        // Each file starts when somebody uses it. So the starts of another file may read it when somebody outside already has it, and set something from it
        let made_in: Vec<u32> = starts.iter().filter(|one| sets(**one).any(|one| one == field.symbol)).map(|one| unit.functions[*one].place.file).collect();
        let mut later: Vec<usize> = starts.iter().copied().filter(|one| !made_in.contains(&unit.functions[*one].place.file)).collect();
        starts.iter().filter(|one| !later.contains(one)).for_each(|one| readers[*one] = false);
        while let Some(next) = later.iter().position(|one| below(*one).any(|one| readers[one])) {
            for set in below(later.swap_remove(next)).flat_map(sets) {
                (0..many).filter(|one| names[*one].contains(&set)).for_each(|one| readers[one] = true);
            }
        }
        found.extend((0..many).filter(|one| readers[*one]).map(|one| (unit.functions[one].symbol, text.clone())));
    }
    for one in made.iter().filter(|one| asks_for_null.contains(&one.method.key)) {
        let Some(&symbol) = symbols.get(&*one.symbol) else { continue };
        found.extend(null_for(search.shapes, &one.method).map(|text| (symbol, text)));
    }
    found
}

/// The inputs that F# doesn't let anybody say null for, or for something in them.
fn null_for(shapes: &mut Shapes, one: &Method) -> Option<Text> {
    let (sig, row) = (shapes.world.signature(one), shapes.world.row(one.key));
    let class = shapes.world.class((one.key.0, row.class));
    let names = shapes.world.input_names(one.key);
    let mut names: Vec<Text> = std::iter::zip(names, &sig.takes).filter(|one| shapes.has_never_null(one.1, &mut vec![])).map(|one| one.0).collect();
    // What a closure has caught lies in itself
    if class.name.contains('@') || names.iter().any(|one| one.is_empty()) || names.is_empty() && sig.has_this && shapes.has_never_null(&one.of, &mut vec![]) {
        return Some("nobody hands over null where F# has none".into());
    }
    let last = names.pop()?;
    let names = if names.is_empty() { last.to_string() } else { format!("{} and {last}", names.join(", ")) };
    Some(format!("nobody hands `{}` null for {names}", row.name.trim_start_matches("get_").trim_start_matches("set_")).into())
}

/// Hardly anybody ever writes a class below `Tuple` or `List`, or a comparer for a `Dictionary`. If nobody here does, the answers take it for granted that no such
/// thing comes in, and say so. `whose`: see `whose_input`. `what`: a bit of `Shapes::finished_in`.
pub fn finished_for(whose: &str, what: usize) -> Text {
    let Some((name, compares)) = what.checked_sub(1).map(|at| CLOSED[at]) else { return format!("{whose} a tuple of a class of its own").into() };
    let name = name.rsplit('.').next().and_then(|one| one.split('`').next()).unwrap_or(name);
    format!("{whose} a {name} {}of a class of its own", if compares { "with a comparer of its own, or " } else { "" }).into()
}

pub fn whose_input(world: &mut World, one: &Method) -> Text {
    let row = world.row(one.key);
    let class = world.class((one.key.0, row.class));
    // Each record has four of these that nobody has written
    if class.name.contains('@') || class.whose != Whose::Ours || row.name.starts_with('.') || matches!(&*row.name, "ToString" | "Equals" | "GetHashCode" | "CompareTo") {
        return "nobody hands over".into();
    }
    format!("nobody hands `{}`", row.name.trim_start_matches("get_").trim_start_matches("set_")).into()
}

/// All names that stand in a function.
fn names_of(one: &Function) -> FxHashSet<SymId> {
    let mut found = FxHashSet::default();
    for block in &one.blocks {
        for step in &block.steps {
            found.extend(if let What::Call { who: Who::Known(one), .. } = step.what { Some(one) } else { None });
            vals_of(&step.what, &mut |one| names_in(one, &mut |one| _ = found.insert(one)));
        }
        vals_at_end(&block.end, &mut |one| names_in(one, &mut |one| _ = found.insert(one)));
    }
    found
}

impl Search<'_> {
    fn follow(&mut self, at: usize) {
        let unit = self.unit;
        let function = &unit.functions[at];
        for block in &function.blocks {
            for step in &block.steps {
                self.step(at, &step.what);
            }
            match &block.end {
                End::Goto(one) => self.jump(at, one),
                End::If { yes, no, .. } => [yes, no].into_iter().for_each(|one| self.jump(at, one)),
                End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).for_each(|one| self.jump(at, one)),
                End::Give(Some(val)) => {
                    let leads = self.leads(at, val);
                    if self.is_shape[at] {
                        self.lose(&leads);
                    }
                    if self.is_seen[at] {
                        leads.iter().for_each(|one| self.has_changed |= !std::mem::replace(&mut self.fields[one.field].is_given, true));
                    }
                    self.has_changed |= join(&mut self.gives[at], leads);
                }
                _ => {}
            }
        }
    }

    fn step(&mut self, at: usize, what: &What) {
        let unit = self.unit;
        match what {
            What::Load { to, kind, at: from, .. } => {
                let is_number = *kind != Kind::Address && !matches!(kind, Kind::Many(..));
                let field = if let Val::Sym(one, 0) = from { self.by_symbol.get(one).copied() } else { None };
                let mut found = vec![];
                if let Some(field) = field.filter(|_| !is_number) {
                    let ty = self.fields[field].ty.clone();
                    found.push(Lead { field, at: Some(0), ty: Some(ty).filter(|one| !self.shapes.is_struct(one)) });
                } else {
                    for lead in self.leads(at, from) {
                        join(&mut found, self.load(at, lead, is_number));
                    }
                }
                self.set(at, *to, found);
            }
            What::Move { to, from, plus, by, within: _ } => {
                let mut leads = self.leads(at, from);
                for one in &mut leads {
                    let is_list = matches!(one.ty, Some(Ty::List(_)));
                    one.at = if is_list && one.at == Some(HEAD) { one.at } else { one.at.filter(|_| by.is_empty()).and_then(|at| at.checked_add_signed(*plus)) };
                }
                self.set(at, *to, leads);
            }
            What::Choose { to, yes, no, .. } => {
                let leads = [self.leads(at, yes), self.leads(at, no)].concat();
                self.set(at, *to, leads);
            }
            What::Compare { .. } => {}
            // Whoever writes into it is somebody of the project, and the core knows that
            What::Store { val, .. } => {
                let leads = self.leads(at, val);
                self.lose(&leads);
            }
            What::Call { to, who, args, if_crash, .. } => {
                if_crash.iter().for_each(|one| self.jump(at, one));
                let args: Vec<Vec<Lead>> = args.iter().map(|one| self.leads(at, &one.0)).collect();
                let known = if let Who::Known(one) = who { Some(*one) } else { None };
                match known.map(|one| self.unit.symbols[one as usize].is) {
                    Some(Is::Function(below)) => {
                        for (param, leads) in std::iter::zip(&unit.functions[below as usize].params, args) {
                            self.set(below as usize, param.0, leads);
                        }
                        let gives = self.gives[below as usize].clone();
                        to.iter().for_each(|to| self.set(at, *to, gives.clone()));
                    }
                    _ => {
                        // Those look into an array or a list, and what they give is a new one
                        let is_reader = known.is_some_and(|one| ["ArrayModule::", "SeqModule::", "ListModule::", "MapModule::", "SetModule::", "StringModule::", "HashCompare::"].iter().any(|two| self.unit.name(one).contains(two)));
                        for leads in args {
                            for one in &leads {
                                self.read(at, one.field);
                                let is_flat = matches!(&one.ty, Some(Ty::List(each)) if !self.shapes.can_change(each, &mut vec![]));
                                if !(is_reader && is_flat) {
                                    self.lose(std::slice::from_ref(one));
                                }
                            }
                        }
                    }
                }
            }
            other => {
                let mut all = vec![];
                vals_of(other, &mut |one| all.extend(self.leads(at, one)));
                all.iter().for_each(|one| self.read(at, one.field));
                self.lose(&all);
            }
        }
    }

    /// What lies at such a place, and is that something that others can change?
    fn load(&mut self, at: usize, lead: Lead, is_number: bool) -> Vec<Lead> {
        let further = |ty: Option<Ty>| if is_number { vec![] } else { vec![Lead { field: lead.field, ty, at: Some(0) }] };
        let Some((ty, place)) = lead.ty.as_ref().zip(lead.at) else {
            self.read(at, lead.field);
            return further(None);
        };
        if place < NUMBER + 4 {
            return vec![]; // its class
        }
        let (each, is_fixed) = match ty {
            Ty::List(_) if place == COUNT => return vec![],
            // Where its items lie
            Ty::List(_) if place == ADDRESS && !is_number => return vec![Lead { at: Some(HEAD), ..lead }],
            Ty::List(one) => (vec![(**one).clone()], false),
            _ => {
                let is_holder = self.shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System && is_holder(&one.name));
                let mut classes = self.shapes.below(ty);
                classes.extend(self.shapes.cases(ty).into_iter().flatten().filter_map(|one| one.2));
                classes.push(ty.clone());
                let mut slots = vec![];
                for one in classes {
                    slots.extend(self.shapes.laid(&one).iter().flat_map(|one| one.fields.iter().filter(|one| one.at == place).map(|one| (one.ty.clone(), one.is_fixed || is_holder))));
                }
                let is_fixed = !slots.is_empty() && slots.iter().all(|one| one.1);
                (slots.into_iter().map(|one| one.0).collect(), is_fixed)
            }
        };
        if !is_fixed {
            self.read(at, lead.field);
        }
        let mut found = vec![];
        for one in each {
            if self.shapes.can_change(&one, &mut vec![]) {
                // A struct with something in it lies right there
                join(&mut found, further(Some(one.clone()).filter(|one| !self.shapes.is_struct(one))));
            }
        }
        found
    }

    fn leads(&self, at: usize, val: &Val) -> Vec<Lead> {
        match val {
            Val::Reg(one) => self.regs[at][*one as usize].clone(),
            Val::Many(all) => {
                let mut found = vec![];
                all.iter().for_each(|one| _ = join(&mut found, self.leads(at, one)));
                found
            }
            // The field itself, and not what's in it
            Val::Sym(one, _) => self.by_symbol.get(one).map(|one| Lead { field: *one, ty: None, at: None }).into_iter().collect(),
            _ => vec![],
        }
    }

    fn set(&mut self, at: usize, to: Reg, leads: Vec<Lead>) {
        self.has_changed |= join(&mut self.regs[at][to as usize], leads);
    }

    fn jump(&mut self, at: usize, jump: &Jump) {
        let unit = self.unit;
        for (param, val) in std::iter::zip(&unit.functions[at].blocks[jump.to as usize].params, &jump.with) {
            let leads = self.leads(at, val);
            self.set(at, param.0, leads);
        }
    }

    fn read(&mut self, at: usize, field: usize) {
        self.has_changed |= self.reads[at].insert(field);
    }

    fn lose(&mut self, leads: &[Lead]) {
        for one in leads {
            let field = &mut self.fields[one.field];
            self.has_changed |= !field.is_loose || !field.is_given;
            (field.is_loose, field.is_given) = (true, true);
        }
    }
}

/// Is there something new?
fn join(all: &mut Vec<Lead>, more: Vec<Lead>) -> bool {
    let before = all.clone();
    for one in more {
        match all.iter_mut().find(|two| two.field == one.field) {
            Some(two) if *two == one => {}
            Some(two) => (two.ty, two.at) = (two.ty.take().filter(|ty| one.ty.as_ref() == Some(ty)), two.at.filter(|at| one.at == Some(*at))),
            None => all.push(one),
        }
    }
    *all != before
}
