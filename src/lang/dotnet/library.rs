//! What the functions of .NET's own library need and do. Those that lead to the system, or that nobody can follow, are named here one by one, always by
//! their whole names. All others are followed through their code, down to these.

use super::hooks::Hook;
use super::listed;
use super::lower;
use super::meta::{ASSEMBLY, IMPL_MAP, METHOD};
use super::shape::Shapes;
use super::world::*;
use super::hash;
use super::here::Here;
use super::code::{Op, op};
use crate::core::form::{FloatMath, Is, SymId, Text, Unit};
use crate::core::words::Needs;
use crate::lang::{Bodies, Calls, Does, Has, Keeps, Outside, Writes};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, Mutex};

pub struct Library {
    pub shapes: Shapes,
    known: FxHashMap<Text, Option<Outside>>,
    /// Classes whose methods need nothing, see `lower::harmless_tables`.
    pub harmless: Vec<Text>,
    /// Those that ask something of `Shapes::finished_in` for what a class below it could have another answer to.
    asks_finished: FxHashMap<Text, u8>,
    /// Those that are handed something for which somebody has written what .NET calls, such as the `Equals` of a record. So they may call that. See `lower::needs_nothing`.
    pub asks_ways: FxHashSet<Text>,
    /// Open only because nobody here could follow .NET's own code any further, and nothing of the project or a package has to do with it. So a list that has been through there knows better.
    pub not_followed: FxHashSet<Text>,
    /// What the list says that the functions in the units need, for `Look::listed`.
    pub listed: FxHashMap<Text, Needs>,
}

/// So many functions can one lead to, and then nobody follows it any further.
const MOST: usize = 3000;

impl Library {
    pub fn new(world: World) -> Library {
        Library { shapes: Shapes::new(world), known: FxHashMap::default(), harmless: vec![], asks_finished: FxHashMap::default(), asks_ways: FxHashSet::default(), not_followed: FxHashSet::default(), listed: FxHashMap::default() }
    }

    /// What's known about all names that a unit has no body for. A name that's missing here is open.
    pub fn outside(&mut self, unit: &Unit) -> FxHashMap<Text, Outside> {
        let names = unit.symbols.iter().filter(|one| one.is == Is::Elsewhere);
        let mut all: FxHashMap<Text, Outside> = names.filter_map(|one| Some((one.name.clone(), self.about(&one.name)?))).collect();
        listed::settle(self, unit, &mut all);
        // Once somebody has put something there, .NET calls it
        let hooks = &self.shapes.world.hooks;
        let is_named = |name: &str, all: &[&str]| all.iter().any(|one| name.contains(one));
        for (hook, need, why) in [
            (Hook::Prints, Some("prints"), "something else gets put in the place of the console, and nobody here follows what that does"),
            (Hook::Keyboard, Some("keyboard"), "something else gets put in the place of the keyboard, and nobody here follows what that does"),
            (Hook::Exit, Some("exit"), "somebody wants to be called at the end of the program, and nobody here follows what that does then"),
            (Hook::Network, Some("network"), "somebody wants to be asked about what goes through the network, and nobody here follows what that does then"),
            (Hook::Asserts, None, "others get put in the place of whoever listens, and nobody here follows what they do"),
            (Hook::Uris, None, "somebody has a way of their own to read addresses, and nobody here follows what that does"),
            (Hook::Anything, None, "somebody gives .NET a culture, a context, a way to run tasks, encodings or a listener of their own, and nobody here follows when .NET calls them"),
        ] {
            let Some(whose) = hooks.get(&hook) else { continue };
            let why: Text = if whose.is_empty() { why.into() } else { format!("{whose}, and maybe {why}").into() };
            let need = need.map(self::need);
            for (name, one) in all.iter_mut().filter(|one| one.1.open.is_none()) {
                let is_so = match hook {
                    Hook::Asserts => is_named(name, &["System.Diagnostics.Debug::Assert(", "System.Diagnostics.Debug::Fail(", "System.Diagnostics.Trace::Assert(", "System.Diagnostics.Trace::Fail(", "System.Diagnostics.Contracts.Contract::"]),
                    Hook::Uris => is_named(name, &["System.Uri::", "System.Uri<"]),
                    _ => need.is_none_or(|need| one.needs.has(need)),
                };
                if is_so {
                    // With another listener there, it needn't be the end either
                    let does = if hook == Hook::Asserts || matches!(one.does, Does::Answers | Does::Nothing) { Does::Anything } else { one.does.clone() };
                    *one = Outside { needs: one.needs, does, does_no_more: one.does_no_more, ..open_why(&why) };
                }
            }
        }
        all
    }

    /// What the functions of a project take for granted about tuples and .NET's collections. `calls`: each function that has one from outside, what it hands that
    /// to, and whom to name.
    pub fn about_finished(&mut self, calls: Vec<(SymId, (Text, u8), Text)>) -> Vec<(SymId, Text)> {
        let mut all: Vec<(SymId, Text)> = vec![];
        for (from, (name, what), whose) in calls {
            // Of a class below it, everything can be different
            if name.is_empty() {
                all.extend((0..8).filter(|at| what >> at & 1 == 1).map(|at| (from, super::outsiders::finished_for(&whose, at))));
                continue;
            }
            let name = listed::without_inputs(&name);
            let name: Text = [BELOW, NO_TZ, AS_USUAL, EXACT, IN_MEMORY, PLAIN, NONE_TO_CALL].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name).into();
            self.about(&name); // of what's part of the unit, nobody has asked for the name yet
            let what = what & self.asks_finished.get(&name).copied().unwrap_or(0);
            all.extend((0..8).filter(|at| what >> at & 1 == 1).map(|at| (from, super::outsiders::finished_for(&whose, at))));
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    pub(super) fn about(&mut self, name: &Text) -> Option<Outside> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        // What a rule says is meant for all classes below as well
        let (plain, is_below) = name.strip_suffix(BELOW).map_or((&**name, false), |one| (one, true));
        let method = self.shapes.world.method(plain).filter(|one| !is_below || has_rule(&mut self.shapes.world, one));
        let found = match &**name {
            SEED | OWN_SEED | OWN_SEED_OF_ANY => Some(Outside { does: Does::Nothing, ..quiet(if &**name == SEED { "random" } else { "" }) }),
            // It stands next to the call that asks for the hash, and gets nothing
            SEED_OF_ANY => Some(Outside { open: Some("asks an object for its hash, and that's another number in each run if there's a text in it".into()), does: Does::Nothing, ..Outside::quiet() }),
            one if one.starts_with(ORDER) => Some(Outside { open: Some(one[ORDER.len()..].into()), does: Does::Nothing, ..Outside::quiet() }),
            BRINGS => Some(Outside { does: Does::Crashes, ..Outside::quiet_with_functions() }),
            // It can be any of them, and whoever has looked one up does with it what he likes
            REFLECTION => Some(Outside { calls: Calls::Always, writes: Writes::Anything, keeps: Keeps::Everything, has: Has::Anything, is_alone: false, ..Outside::quiet_with_functions() }),
            GOES_ALONG => Some(Outside { does: Does::Nothing, ..Outside::quiet_with_functions() }),
            one if listed::without_inputs(one) != one => {
                let plain: Text = listed::without_inputs(one).into();
                let found = self.about(&plain);
                if self.asks_ways.contains(&plain) {
                    self.asks_ways.insert(name.clone());
                }
                found
            }
            one if one.ends_with(ENDED) || one.ends_with(NO_TZ) => Some(answers("")),
            one if one.ends_with(AS_USUAL) => Some(usual_date(&self.shapes.world)),
            one if one.ends_with(EXACT) => self.about(&one[..one.len() - EXACT.len()].into()).map(|one| Outside { needs: one.needs.without(need("clock")), ..one }),
            one if one.ends_with(NONE_TO_CALL) => self.about(&one[..one.len() - NONE_TO_CALL.len()].into()).map(|one| Outside { calls: Calls::Nobody, does_no_more: false, ..one }),
            one if one.ends_with(IN_MEMORY) => Some(does("")),
            one if one.ends_with(PLAIN) => Some(quiet("")),
            one if one.ends_with(BESIDE) => Some(Outside { does: Does::Nothing, ..Outside::quiet() }),
            _ => method.and_then(|one| self.follow(&one, true)),
        };
        self.known.insert(name.clone(), found.clone());
        found
    }

    pub fn follow(&mut self, first: &Method, by_rule: bool) -> Option<Outside> {
        if self.shapes.is_delegate(&first.of) {
            match &*self.shapes.world.row(first.key).name {
                "Invoke" => return Some(does("")), // it runs what it was made with, and nothing else
                // Each delegate still has these two, and only the .NET Framework could do them: here they fail
                "BeginInvoke" | "EndInvoke" => return Some(crashes()),
                _ => {}
            }
        }
        let world = &mut self.shapes.world;
        let (class, row, sig) = (world.class_of(&first.of)?, world.row(first.key), world.signature(first));
        if class.whose == Whose::Ours {
            return row.is(PINVOKE).then(|| open_why(&format!("calls {}, which isn't .NET's", row.name)));
        }
        let mut walk = Walk { shapes: &mut self.shapes, todo: vec![], seen: FxHashSet::default(), called: vec![], asked: vec![], made: vec![], handed: sig.takes.clone(), around: vec![], turned: vec![], unknown: vec![], by_inputs: vec![], varies: None, found: Outside::quiet_with_functions() };
        let rule = hooked(&walk.shapes.world, &class.name, &row.name).or_else(|| only_here(&class.name, &row.name, !row.sig.has_this)).or_else(|| rule(&mut walk.shapes.world, first)).filter(|_| by_rule);
        let is_rule = rule.is_some();
        match rule {
            Some(rule) => walk.found = rule,
            None if row.is(flag::VIRTUAL) && is_only_a_shape(&mut walk.shapes.world, first) => walk.found.calls = Calls::Now,
            None => {
                if &*row.name == ".ctor" {
                    walk.make(&first.of);
                }
                walk.call(first.clone())
            }
        }
        if by_rule && has_limit(&mut walk.shapes.world, first) {
            walk.found.needs |= need("clock");
        }
        walk.types_handed_on(first);
        let this = row.sig.has_this.then(|| first.of.clone());
        walk.around.extend(this.iter().chain(args_of(&first.of)).chain(&*first.args).map(|one| (one.clone(), false)));
        walk.follow();
        let is_lost = !is_rule && walk.found.open.is_some() && walk.varies.is_none();
        walk.found.open = walk.found.open.take().or(walk.varies.take());
        // If it needs that anyway, nobody has to know more
        for one in std::mem::take(&mut walk.by_inputs) {
            let (needs, why) = listed::Asked::at_the_end(&mut walk.shapes.world, one, walk.found.needs);
            walk.found.needs |= needs;
            walk.found.open = walk.found.open.take().or(why);
        }
        let handed: Vec<Ty> = walk.handed.iter().filter(|one| matches!(one, Ty::Named(..))).cloned().collect();
        let tuples: Vec<Ty> = handed.into_iter().filter(|one| walk.shapes.world.class_of(one).is_some_and(|one| one.whose == Whose::System && one.name.starts_with("System.Tuple`"))).collect();
        let asks_tuples = if is_rule { walk.found.calls_handed() && walk.found.does != Does::Crashes } else { tuples.iter().any(|one| walk.is_asked(one)) || walk.asks_for_comparison() };
        let mut found = walk.found;
        if is_lost {
            let name = self.shapes.world.symbol(first);
            self.not_followed.insert(name);
        }
        // Whoever is handed something that may have functions of its own calls them, sooner or later: a closure that only gets kept, as in `lazy`,
        // `seq` and `async`, is called by somebody whom nobody can see. And an object can be of a class that does this in a way of its own. A rule
        // doesn't know with which types it gets called, so there's nothing to call if none of them has any
        // What a mailbox was made with runs once it gets started, and only then
        let is_mailbox = &*class.name == "Microsoft.FSharp.Control.FSharpMailboxProcessor`1" && !row.name.starts_with("Start");
        let is_code = sig.takes.iter().any(|one| self.shapes.has_code(one)) || row.sig.has_this && (self.shapes.world.is_open(first) || is_rule && !is_mailbox && self.shapes.has_code(&first.of));
        let calls = found.does != Does::Crashes && !keeps_to_itself(&class.name, &row.name) && (is_code || found.calls_handed() && !is_rule);
        found.is_alone &= !lets_others_run(&class.name);
        let mut found = found.for_the_program();
        // Whoever has what somebody has put there may call that, whatever it's handed
        if calls {
            found.calls = found.calls.min(Calls::Now);
        } else if found.has != Has::Anything || found.does == Does::Crashes {
            found.calls = Calls::Nobody;
        }
        // What's handed over can change anything as soon as it runs. With a text to fill in, nothing does before all values are there
        let is_text = matches!(&*class.name, "Microsoft.FSharp.Core.ExtraTopLevelOperators" | "Microsoft.FSharp.Core.PrintfModule") && sig.takes.iter().any(|one| waits_for_more(&mut self.shapes.world, one));
        let runs_handed = found.calls_handed() && !is_text && !only_keeps(&class.name, &row.name);
        if found.does == Does::Answers && (&*row.name == ".ctor" || sig.takes.iter().any(|one| matches!(one, Ty::Ref(_) | Ty::Pointer(_)) || self.shapes.world.is_system(one, &["System.Array", "System.Span`1", "System.Memory`1"]))) {
            found.does = Does::Anything; // it fills in what it's handed
        }
        // The `Equals` that somebody has written for a record can run in there. What it needs gets counted with its table, but nobody follows what it changes
        if found.does == Does::Answers && !found.calls_handed() && !asks_only_its_inputs(&mut self.shapes.world, first) && sig.takes.iter().any(|one| self.shapes.has_ways(one)) {
            found.does = Does::Anything;
        }
        let of: &[Ty] = if *row.name == *".ctor" { &[] } else { args_of(&first.of) };
        if !keeps_to_itself(&class.name, &row.name) && !only_keeps(&class.name, &row.name) && sig.takes.iter().chain(of).any(|one| self.shapes.has_ways(one)) {
            let name = self.shapes.world.symbol(first);
            self.asks_ways.insert(name);
        }
        // Whatever runs something of what it's handed would also run what somebody has written for a collection
        let asks = asks_tuples as u8 | if found.calls_handed() { !1 } else { 0 };
        if asks != 0 {
            let name = self.shapes.world.symbol(first);
            self.asks_finished.insert(name, asks);
        }
        // For whoever runs what it's handed, the core sees to it that nobody knows what has changed then
        if found.calls_handed() {
            found.does_no_more = !runs_handed && found.open.is_none();
        }
        // `Does::Answers` also says that nobody gets from the answer to what was handed over. A task leads to its result, and `async { .. }` to all that's
        // used in there: whoever gets one of these can change that
        if found.does == Does::Answers && !is_text && (sig.gives == Ty::Plain(plain::VOID) && row.sig.has_this || self.shapes.leads_on(&sig.gives)) && sig.takes.iter().any(|one| self.shapes.leads_on(one)) {
            found.does = Does::Anything;
        }
        Some(found)
    }

    /// The code of a function that a proof wants to look into.
    fn find(&mut self, name: &str) -> Option<Arc<Unit>> {
        let plain = listed::without_inputs(name);
        let plain = plain.strip_suffix(NONE_TO_CALL).unwrap_or(plain);
        let method = self.shapes.world.method(plain)?;
        if !can_be_fetched(&mut self.shapes.world, &method) {
            return None;
        }
        let mut unit = lower::single(&mut self.shapes, &method)?;
        unit.symbols.iter_mut().filter(|one| *one.name == *plain).for_each(|one| one.name = name.into());
        lower::mute(&mut unit, &self.harmless);
        Some(Arc::new(unit))
    }
}

/// Everything that a function of the library leads to, each with the types that it works with there.
struct Walk<'a> {
    shapes: &'a mut Shapes,
    todo: Vec<Method>,
    seen: FxHashSet<Method>,
    /// What gets called through an object, and all classes of objects that can be there.
    called: Vec<Method>,
    made: Vec<Ty>,
    /// The types of what comes in.
    handed: Vec<Ty>,
    /// The types of what the library can get out of its object, and of what lies where others can put something (`true`).
    around: Vec<(Ty, bool)>,
    /// The types of all those that somebody asks for something that they decide themselves, and what an object gets turned into.
    asked: Vec<Ty>,
    turned: Vec<Ty>,
    /// What an object does for which nobody here has seen a class yet.
    unknown: Vec<Method>,
    /// Why what it gives can be something else in each run. Whatever else it needs still counts.
    varies: Option<Text>,
    /// The calls of which the inputs decide what they need.
    by_inputs: Vec<(Method, crate::lang::lists::Line, super::inputs::Given)>,
    found: Outside,
}

impl Walk<'_> {
    fn follow(&mut self) {
        let mut seen: Vec<(Ty, bool)> = vec![];
        loop {
            while let Some(one) = self.todo.pop().filter(|_| self.found.open.is_none()) {
                if self.seen.len() > MOST {
                    self.found.open = Some("leads to more functions than anybody follows here".into());
                    break;
                }
                self.one(&one);
            }
            let Some(one) = self.around.pop().filter(|_| self.found.open.is_none()) else { break };
            if seen.contains(&one) {
                continue;
            }
            if seen.len() > 200 {
                self.found.open = Some("works with more types than anybody follows here".into());
            }
            let inside = self.inside(&one.0);
            self.around.extend(inside.into_iter().map(|ty| (ty, one.1)));
            self.handed.push(one.0.clone());
            // A value that lies somewhere is no object, and nobody asks it for its text. It becomes one where it gets boxed: `List.splitAt 2 dates` never does that
            if self.shapes.is_exact(&one.0) && !self.shapes.is_struct(&one.0) {
                self.make(&one.0);
            }
            seen.push(one);
        }
        for (ty, is_shared) in &seen {
            if !self.shapes.has_code(ty) || !self.is_asked(ty) {
            } else if *is_shared {
                self.found.open = Some(format!("calls something of `{}` that lies in a package, and others can put something there", self.shapes.world.shown(ty)).into());
            } else {
                self.found.calls = self.found.calls.min(Calls::Now);
            }
        }
        for one in std::mem::take(&mut self.unknown) {
            let handed: Vec<Ty> = self.handed.clone().into_iter().filter(|two| self.comes_to(two, &one.of)).collect();
            let world = &mut self.shapes.world;
            let is_made = self.made.iter().any(|made| world.is_a(made, &one.of) != Some(false));
            if let Some(known) = rule(world, &one) {
                for two in &handed {
                    let seen = world.seen_from(one.clone(), two);
                    self.found.needs |= rule(world, &seen).map_or(known.needs, |one| one.needs);
                }
                self.found.needs |= if handed.is_empty() && !is_made { known.needs } else { Needs::NOTHING };
            } else if is_made {
            } else if !handed.is_empty() {
                self.found.calls = self.found.calls.min(Calls::Now);
            } else if self.found.open.is_none() {
                let (class, row) = (self.shapes.world.shown(&one.of), self.shapes.world.row(one.key));
                self.found.open = Some(format!("calls {class}.{} of an object that nobody here knows", row.name).into());
            }
        }
    }

    /// The types of what somebody finds in it.
    fn inside(&mut self, ty: &Ty) -> Vec<Ty> {
        match ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => vec![(**one).clone()],
            Ty::Named(..) if !self.shapes.is_delegate(ty) => self.shapes.laid(ty).map_or(vec![], |one| one.fields.iter().map(|one| one.ty.clone()).collect()),
            _ => vec![],
        }
    }

    /// Can an object of this type be one of those that get asked for something?
    fn is_asked(&mut self, ty: &Ty) -> bool {
        let is_known = self.shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System) && self.shapes.is_exact(ty) && !self.shapes.is_delegate(ty);
        !is_known && self.asked.clone().iter().any(|one| self.comes_to(ty, one))
    }

    /// A set or a dictionary has something with it that compares, and that asks what lies there.
    fn asks_for_comparison(&mut self) -> bool {
        const COMPARE: [&str; 4] = ["System.Collections.IComparer", "System.Collections.Generic.IComparer`1", "System.Collections.IEqualityComparer", "System.Collections.Generic.IEqualityComparer`1"];
        self.asked.iter().any(|one| self.shapes.world.is_system(one, &COMPARE))
    }

    /// If it isn't of the type that gets asked, it has to be turned into it first.
    fn comes_to(&mut self, ty: &Ty, asked: &Ty) -> bool {
        let world = &mut self.shapes.world;
        world.is_a(ty, asked) != Some(false) || self.turned.iter().any(|two| world.is_a(two, asked) != Some(false) && world.can_be(ty, two))
    }

    fn call(&mut self, one: Method) {
        if self.seen.insert(one.clone()) {
            self.todo.push(one);
        }
    }

    /// Something of an object that can be of a class below as well.
    fn call_through(&mut self, one: Method) {
        if self.called.contains(&one) {
            return;
        }
        self.ask(&one.of);
        for made in self.made.clone() {
            self.run(&made, &one);
        }
        self.called.push(one.clone());
        self.call(one);
    }

    fn run(&mut self, made: &Ty, one: &Method) {
        if self.shapes.world.is_a(made, &one.of) != Some(false) && let Some(runs) = self.shapes.world.runs(made, one) {
            self.call(runs);
        }
    }

    fn make(&mut self, ty: &Ty) {
        if !self.made.contains(ty) {
            self.made.push(ty.clone());
            for one in self.called.clone() {
                self.run(ty, &one);
            }
        }
    }

    fn ask(&mut self, ty: &Ty) {
        if let Ty::Ref(one) | Ty::Pointer(one) = ty {
            return self.ask(one);
        }
        if !self.asked.contains(ty) {
            self.asked.push(ty.clone());
        }
    }

    fn one(&mut self, method: &Method) {
        let world = &mut self.shapes.world;
        let row = world.row(method.key);
        let class_key = (method.key.0, row.class);
        let class = world.class(class_key);
        let name = format!("{}.{}", class.name, row.name);
        let is_first = self.seen.len() == 1;
        if let Some(rule) = hooked(world, &class.name, &row.name).filter(|_| class.whose == Whose::System) {
            return self.found.adds(&rule);
        }
        if !is_first && class.whose == Whose::System && only_here(&class.name, &row.name, !row.sig.has_this).is_some() {
            return;
        }
        // What stands in an `async` function of the library runs from here
        if *row.name == *"Start" && ["System.Runtime.CompilerServices.Async", "System.Runtime.CompilerServices.PoolingAsync"].iter().any(|one| class.name.starts_with(one)) {
            method.args.iter().for_each(|one| self.shapes_of(one));
        }
        let world = &mut self.shapes.world;
        if !is_first && let Some(rule) = rule(world, method) {
            if rule.does == Does::Crashes {
                ends_with(&mut self.found, &rule);
            } else {
                let is_somebodys = rule.needs.has(Needs::OPEN) && self.called.contains(method);
                if is_somebodys {
                    self.unknown.push(method.clone()); // somebody's stream: whose is it?
                }
                // Whether there's something to call in what it's handed, the types say. But whoever goes on later does that whatever they say
                let calls = if rule.calls == Calls::Always { Calls::Always } else { Calls::Nobody };
                self.found.adds(&Outside { needs: if is_somebodys { Needs::NOTHING } else { rule.needs }, calls, ..rule.clone() });
                if rule.calls_handed() {
                    let sig = world.signature(method);
                    sig.takes.iter().chain(sig.has_this.then_some(&method.of)).for_each(|one| self.ask(one));
                }
            }
            return;
        }
        if row.is(flag::VIRTUAL) && is_only_a_shape(world, method) {
            return;
        }
        if class.whose == Whose::Ours {
            self.found.calls = self.found.calls.min(Calls::Now); // whoever hands over an object of the project, or a type, answers for its functions
            return;
        }
        if throws(world, method).is_some() || class.whose == Whose::System && known(&class.name, &row.name).is_some() {
            return; // what it says then is nobody's business
        }
        if class.whose == Whose::Other && world.attribute(method.key.0, ASSEMBLY << 24 | 1, "System.Runtime.CompilerServices.ReferenceAssemblyAttribute").is_some() {
            self.found.open = Some(format!("calls {name}, and the only file with that says how it looks, but not what it does").into());
            return;
        }
        if row.is(PINVOKE) {
            let image = world.all[method.key.0 as usize].clone();
            let map = image.image.find(IMPL_MAP, 1, METHOD << 24 | method.key.1).next();
            let import = map.map(|row| image.image.name(IMPL_MAP, row, 2).to_string()).unwrap_or_default();
            // How a language writes its numbers and sorts its words
            let is_words = map.is_some_and(|row| *image.image.name(0x1A, image.image.cell(IMPL_MAP, row, 3), 0) == *"libSystem.Globalization.Native");
            match if is_words { Some(Needs::NOTHING) } else { classify_pinvoke(&import) }.filter(|_| class.whose == Whose::System) {
                Some(needs) => self.found.needs |= needs,
                None => self.found.open = Some(format!("calls {import}, which isn't .NET's").into()),
            }
            return;
        }
        let Some(code) = world.code(method.key) else {
            // Of a delegate, .NET makes all functions itself
            if class.base.as_ref().is_some_and(|base| world.is_system(base, &["System.MulticastDelegate"])) && &*row.name == ".ctor" {
                return;
            }
            match classify_internal_call(&class.name, &row.name).filter(|_| class.whose == Whose::System) {
                Some((needs, calls_handed)) => {
                    self.found.needs |= needs;
                    if calls_handed {
                        self.found.calls = self.found.calls.min(Calls::Now);
                    }
                }
                // `+` or `Parse` of a type that the caller has chosen
                None if row.is(flag::METHOD_ABSTRACT) && !row.sig.has_this => {
                    self.found.calls = self.found.calls.min(Calls::Now)
                }
                None if row.is(flag::METHOD_ABSTRACT) => self.unknown.push(method.clone()),
                None => self.found.open = Some(format!("calls {name}, and that's inside of .NET itself").into()),
            }
            return;
        };
        let env = world.env(method);
        let here = Here::new(world, method);
        let for_an_error = here.as_ref().filter(|_| class.whose == Whose::System && !is_special(&class.name)).map(|here| only_for_an_error(world, here));
        self.starts(&method.of);
        let mut constrained = None;
        for (at, step) in code.ops.iter().enumerate() {
            if for_an_error.as_ref().is_some_and(|all| all[at]) {
                continue;
            }
            if class.whose == Whose::Other && self.varies.is_none() && let Some(here) = &here {
                self.varies = hash::goes_on_as_another(self.shapes, here, at);
            }
            let world = &mut self.shapes.world;
            match step.code {
                0xFE16 => {
                    constrained = Some(world.ty(&env, step.arg as u32));
                    continue;
                }
                op::CALL | op::CALLVIRT | op::NEWOBJ | op::LDFTN | op::LDVIRTFTN => match world.member(&env, step.arg as u32) {
                    Member::Method(one) => {
                        if let Some(why) = here.as_ref().filter(|_| self.varies.is_none()).and_then(|here| hash::why_it_varies(self.shapes, here, at, &one, constrained.as_ref())) {
                            self.varies = Some(why);
                        }
                        let world = &mut self.shapes.world;
                        // Whoever has written a package asks as the program does
                        if class.whose == Whose::Other && let Some(asked) = world.class_of(&one.of).filter(|one| one.whose == Whose::System) {
                            let row = world.row(one.key);
                            self.found.needs |= only_here(&asked.name, &row.name, !row.sig.has_this).map_or(Needs::NOTHING, |one| one.needs);
                            self.found.needs |= if has_limit(world, &one) { need("clock") } else { Needs::NOTHING };
                        }
                        // And what it calls gets looked up in the list, as if the program had called it
                        let said = world.list.filter(|_| class.whose == Whose::Other).map(|list| list.for_a_package(world, here.as_ref().map(|one| (one, at)), &one)).unwrap_or_default();
                        // By an exact format it only looks at the text, and asks the culture for its words
                        if here.as_ref().is_some_and(|here| super::dates::only_reads_the_text(&mut self.shapes.world, here, at, &one)) {
                            self.found.needs |= said.needs.without(need("clock"));
                            let sig = self.shapes.world.signature(&one);
                            sig.takes.iter().for_each(|one| self.ask(one));
                        // What an `await` gives is there already, but the task may be of a package that has a way of its own
                        } else if has_awaited(&mut self.shapes.world, method.key, &env, &code.ops, at, &one) {
                            self.found.needs |= said.needs.without(need("waits"));
                            self.types_handed_on(&one);
                            self.ask(&one.of);
                        } else {
                            self.found.needs |= said.needs;
                            self.found.open = self.found.open.take().or(said.open);
                            self.by_inputs.extend(said.by_inputs);
                            self.member(one, step.code, constrained.take());
                        }
                    }
                    _ => self.found.open = Some(format!("calls something in {name} that nobody can find").into()),
                },
                op::LDSFLD | op::LDSFLDA | op::STSFLD => {
                    if let Member::Field(of, at) = world.member(&env, step.arg as u32) {
                        self.starts(&of);
                        if step.code != op::STSFLD {
                            self.lies_open(&of, at);
                        }
                    }
                }
                op::BOX => {
                    let ty = world.ty(&env, step.arg as u32);
                    // As an object, a `Nullable` is what lies in it
                    let ty = if world.is_system(&ty, &["System.Nullable`1"]) { args_of(&ty).first().cloned().unwrap_or(ty) } else { ty };
                    self.make(&ty);
                    self.shapes_of(&ty);
                }
                0x74 | 0x75 | 0xA5 => {
                    let ty = world.ty(&env, step.arg as u32);
                    if !self.turned.contains(&ty) {
                        self.turned.push(ty);
                    }
                }
                0x29 => self.found.open = Some(format!("calls something in {name} that's only known when it runs").into()),
                _ => {}
            }
            constrained = None;
        }
    }

    fn member(&mut self, mut one: Method, by: u16, constrained: Option<Ty>) {
        let world = &mut self.shapes.world;
        if args_of(&one.of).iter().chain(&*one.args).any(|one| depth(one) > 8) {
            one = world.whole(one.key);
        }
        self.types_handed_on(&one);
        let world = &mut self.shapes.world;
        let row = world.row(one.key);
        if by == op::NEWOBJ && !self.shapes.is_struct(&one.of) {
            self.make(&one.of);
            self.shapes_of(&one.of);
        }
        if !row.is(flag::VIRTUAL) || !matches!(by, op::CALLVIRT | op::LDVIRTFTN) && constrained.is_none() {
            return self.call(one);
        }
        let of = constrained.unwrap_or_else(|| one.of.clone());
        if self.shapes.is_delegate(&of) {
            self.ask(&of);
        } else if self.shapes.is_exact(&of) {
            match self.shapes.world.runs(&of, &one) {
                Some(runs) => self.call(runs),
                None => self.unknown.push(one),
            }
        } else if row.is(flag::FINAL) {
            self.call(one);
        } else {
            self.ask(&of);
            self.call_through(one);
        }
    }

    /// Whoever uses a class for the first time makes it start.
    fn starts(&mut self, ty: &Ty) {
        let world = &mut self.shapes.world;
        if world.class_of(ty).is_some_and(|one| !skips_start(&one.name)) && let Some(start) = world.start_of(ty) {
            self.call(start);
        }
    }

    /// Others can put something into a static field of a package, unless the compiler has made it for itself. If it only gets filled once, the object there
    /// is the package's own, but not what's in it.
    fn lies_open(&mut self, of: &Ty, at: usize) {
        let class = self.shapes.world.class_of(of).filter(|one| one.whose == Whose::Other && !one.name.contains('<'));
        let Some(field) = class.as_ref().and_then(|one| one.fields.get(at)).filter(|one| !one.name.contains('<')) else { return };
        let ty = filled(&field.ty, args_of(of), &[]);
        let all = if field.flags & flag::INIT_ONLY != 0 { self.inside(&ty) } else { vec![ty] };
        self.around.extend(all.into_iter().map(|one| (one, true)));
    }

    fn shapes_of(&mut self, made: &Ty) {
        for one in called_as_a_shape(&mut self.shapes.world, made) {
            self.call(one);
        }
    }

    /// Whoever gets a type can put its values into objects, or make some with `new T()`. The project's own ones have tables.
    fn types_handed_on(&mut self, to: &Method) {
        let world = &mut self.shapes.world;
        let makes = &*world.row(to.key).name == "CreateInstance";
        let can_make = makes || world.class_of(&to.of).is_some_and(|one| one.whose != Whose::System);
        let mut todo: Vec<Ty> = to.args.iter().chain(args_of(&to.of)).cloned().collect();
        while let Some(ty) = todo.pop() {
            match &ty {
                Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => todo.push((**one).clone()),
                Ty::Lost(name) => self.found.open = Some(format!("hands on {name}, and nobody can find that").into()),
                Ty::Named(key, args) => {
                    todo.extend(args.iter().cloned());
                    let world = &mut self.shapes.world;
                    let class = world.class(*key);
                    if class.whose == Whose::Ours && makes {
                        self.found.open = Some(format!("makes a `{}` without naming what does it", class.short()).into());
                    } else if class.whose != Whose::Ours {
                        let new = class.methods.clone().map(|at| (key.0, at)).find(|at| can_make && *world.row(*at).name == *".ctor" && world.row(*at).sig.takes.is_empty());
                        if class.whose == Whose::Other && (class.is_struct || new.is_some()) {
                            self.shapes_of(&ty);
                        }
                        if let Some(key) = new {
                            self.make(&ty);
                            self.call(Method { key, of: ty.clone(), args: [].into() });
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Of the library, only the code of F#'s own part is as good as what really runs.
pub fn can_be_fetched(world: &mut World, method: &Method) -> bool {
    let Some(class) = world.class_of(&method.of).filter(|one| one.whose == Whose::System && world.all[method.key.0 as usize].name == "FSharp.Core") else { return false };
    !is_special(&class.name) && !lets_others_run(&class.name) && is_plain(world, method) && world.code(method.key).is_some_and(|one| one.ops.len() < 400)
}

/// Behind the name of a function that gets what a task has given: a task that has gone to sleep until then doesn't make anybody wait.
pub const ENDED: &str = " after the task has ended";
/// Behind `DateTime::ToString(String)` when the format literal cannot read the local time zone.
pub const NO_TZ: &str = " without reading the time zone";
/// Behind the same if the culture says how that looks: `ToString "d"`.
pub const AS_USUAL: &str = " as the culture has it";
/// Behind `DateTime::ParseExact` if the format leaves nothing to ask for. See `dates.rs`.
pub const EXACT: &str = " without asking for today";
/// Behind the name of a small call that stands beside the real one, and only says what its inputs need.
pub const BESIDE: &str = ", beside it";
/// Behind what a reader or a writer does if there's only memory behind it.
pub const IN_MEMORY: &str = " with only memory behind it";

/// Does this method of a reader or a writer need nothing if there's only memory behind it?
pub fn is_quiet_in_memory(row: &Row) -> bool {
    // Whatever gets written as an object has a `ToString` of its own
    let is_plain = |one: &Ty| matches!(one, Ty::Plain(one) if *one != plain::OBJECT);
    [".ctor", "Read", "Write", "Peek", "Flush", "Dispose", "Close", "get_EndOfStream"].iter().any(|one| row.name.starts_with(one))
        && !row.name.ends_with("Async")
        && (*row.name == *".ctor" || row.sig.takes.iter().all(|one| is_plain(one) || matches!(one, Ty::List(one) if is_plain(one))))
}

/// Behind the name of a function that an object may also do in a way of its own, since it can be of a class below.
/// Gets nothing that has functions of its own, though its inputs could. Only for `asks_only_its_inputs`.
pub const PLAIN: &str = " with nothing to call";
/// Whatever it's handed has no functions of its own, by all that's known of it here, though the inputs of who calls it could.
pub const NONE_TO_CALL: &str = " with nobody else's functions";
/// Stands for the reflection of a project: it gets to the static fields, whoever may name them.
pub const REFLECTION: &str = "reflection";
/// What's caught of it can have functions that others have written.
pub const BRINGS: &str = "crashes with something that others may have written";
/// Gets `BRINGS`, and does nothing.
pub const GOES_ALONG: &str = "something goes along with a crash";
pub const BELOW: &str = " of a class below it";

/// How somebody who has an object asks for its text. Of nearly all classes of .NET, that says nothing that the program doesn't know, whoever asks and how. The test
/// `what_anybody_asks_an_object` goes through all of them, and here are the ones where it does.
pub const TEXTS: [(&str, &str); 4] = [("System.Object", "ToString"), ("System.IFormattable", "ToString"), ("System.ISpanFormattable", "TryFormat"), ("System.IUtf8SpanFormattable", "TryFormat")];
pub const TELLS_MORE: [&str; 27] = [
    "System.DateTime", "System.Diagnostics.Process", "System.Diagnostics.Stopwatch", "System.Diagnostics.Tracing.EventCounter",
    "System.Diagnostics.Tracing.IncrementingEventCounter", "System.Diagnostics.Tracing.IncrementingPollingCounter", "System.Diagnostics.Tracing.PollingCounter",
    "System.Net.Cache.HttpRequestCachePolicy", "System.Net.Cookie", "System.Net.Http.Headers.CacheControlHeaderValue",
    "System.Net.Http.Headers.RetryConditionHeaderValue", "System.Net.Http.Headers.WarningHeaderValue", "System.Net.Quic.QuicConnection",
    "System.Security.Cryptography.X509Certificates.X509Certificate2", "System.Threading.Tasks.Dataflow.ActionBlock`1", "System.Threading.Tasks.Dataflow.BatchBlock`1",
    "System.Threading.Tasks.Dataflow.BatchedJoinBlock`2", "System.Threading.Tasks.Dataflow.BatchedJoinBlock`3", "System.Threading.Tasks.Dataflow.BroadcastBlock`1",
    "System.Threading.Tasks.Dataflow.BufferBlock`1", "System.Threading.Tasks.Dataflow.JoinBlock`2", "System.Threading.Tasks.Dataflow.JoinBlock`3",
    "System.Threading.Tasks.Dataflow.TransformBlock`2", "System.Threading.Tasks.Dataflow.TransformManyBlock`2", "System.Threading.Tasks.Dataflow.WriteOnceBlock`1",
    "System.TimeZoneInfo", "System.Xml.Linq.XStreamingElement",
];

/// Does this function only write its objects down, or compare them? `texts`: for each input the text that stands there in the code, if it does. `is_own`: is it a
/// culture of .NET, or nothing? If a format says how it's written, no time zone is in there. Whatever isn't named here can do anything with an object.
pub fn only_writes(class: &str, method: &str, takes: &[Ty], texts: &[Option<String>], is_own: &[bool], has_prints: bool) -> bool {
    let is_console = class == "System.Console" && matches!(method, "Write" | "WriteLine") && !has_prints;
    // Whatever stands in front of the first object
    let before = takes.iter().position(|one| matches!(one, Ty::Plain(plain::OBJECT) | Ty::List(_)) || matches!(one, Ty::Named(_, args) if !args.is_empty())).unwrap_or(takes.len());
    let has_format = match (class, method) {
        ("System.String", "Concat" | "Join") | ("System.Text.StringBuilder", "Append" | "Insert" | "AppendJoin") | ("System.Object", "Equals" | "ReferenceEquals") => false,
        ("System.Convert", "ToString") if takes.len() == 1 => false,
        ("System.String", "Format") | ("System.Text.StringBuilder", "AppendFormat") | ("Microsoft.FSharp.Core.PrintfFormat`5", ".ctor") => true,
        _ if is_console => before > 0,
        _ => return false,
    };
    if !has_format {
        return true;
    }
    let is_culture = before < 2 || is_own.first() == Some(&true);
    let holes = if class.starts_with("Microsoft.FSharp.") { ("%P(", ')') } else { ("{", '}') };
    let format = before.checked_sub(1).and_then(|at| texts.get(at)?.as_ref());
    is_culture && format.is_some_and(|one| one.split(holes.0).skip(1).all(|one| {
        let hole = one.split(holes.1).next().unwrap_or("");
        !super::hooks::shows_zone(if holes.1 == '}' { hole.split_once(':').map_or("", |one| one.1) } else { hole })
    }))
}

/// The name of what a hash of a text begins with. In a `GetHashCode` it's another one that needs nothing, because the table of each object leads there.
pub const SEED: &str = "the seed of all hashes";
pub const OWN_SEED: &str = "the seed of a hash of its own";
/// Of an object that nobody here knows: is there a text in it?
pub const SEED_OF_ANY: &str = "the seed of all hashes, if there's a text in it";
pub const OWN_SEED_OF_ANY: &str = "the seed of a hash of its own, if there's a text in it";
/// In front of why nobody knows the order of some items. See `hash.rs`.
pub const ORDER: &str = "an order that nobody knows: ";

/// Will its body run in place of the call?
pub fn is_entered(world: &mut World, method: &Method) -> bool {
    can_be_fetched(world, method) && rule(world, method).is_none_or(|one| one.does == Does::Anything)
}

const PINVOKE: u32 = 0x2000;

/// Does this write into a field that somebody has looked up by its name, or may it?
pub fn writes_fields(class: &str, method: &str) -> bool {
    matches!((class, method), ("System.Reflection.FieldInfo", "SetValue" | "SetValueDirect") | ("System.Type", "InvokeMember"))
}

/// Does this give what's in a static field that somebody has looked up by its name? `is_static`: it gets no object to ask. A property or a method can also give that.
pub fn reads_fields(class: &str, method: &str, is_static: bool) -> bool {
    match (class, method) {
        ("System.Reflection.FieldInfo", "GetValue" | "GetValueDirect" | "SetValue" | "SetValueDirect") | ("System.Type", "InvokeMember") | ("System.Delegate", "CreateDelegate") | ("System.Reflection.MethodInfo", "CreateDelegate") => true,
        ("System.Reflection.PropertyInfo", "GetValue") | ("System.Reflection.MethodBase" | "System.Reflection.MethodInfo", "Invoke") => is_static,
        _ => false,
    }
}

/// Says which property `%A` reads, and so does the `ToString` that F# makes up.
pub const SHOWS: &str = "Microsoft.FSharp.Core.StructuredFormatDisplayAttribute";

/// An address that .NET doesn't look after: `nativeptr<int>`, `nativeint`.
pub fn is_raw(ty: &Ty) -> bool {
    matches!(ty, Ty::Pointer(_) | Ty::Plain(plain::NATIVE | plain::UNSIGNED_NATIVE))
}

/// It gets an address, or a number that's one, and nobody here sees how far it writes from there. Each one does that is not known to leave alone what it leads to. What a type
/// is filled with doesn't count: a dictionary with addresses in it only keeps them.
pub fn writes_anywhere(world: &mut World, called: &Method) -> bool {
    let (Some(class), row) = (world.class_of(&called.of), world.row(called.key)) else { return false };
    if class.whose != Whose::System {
        return row.is(PINVOKE) && row.sig.takes.iter().any(|one| !matches!(one, Ty::Plain(one) if *one != plain::NATIVE && *one != plain::UNSIGNED_NATIVE && *one != plain::OBJECT));
    }
    row.sig.takes.iter().any(is_raw) && !leaves_alone(&class.name, &row.name)
}

/// To these, an address is a number, or they only read what lies there. (A list of all that take one in .NET 10: `tests/raw_addresses.fsx`.)
fn leaves_alone(class: &str, method: &str) -> bool {
    let begins = |all: &[&str]| all.iter().any(|one| method.starts_with(one));
    match class {
        "System.IntPtr" | "System.UIntPtr" | "System.Half" | "System.Int128" | "System.UInt128" | "System.Math" | "System.Numerics.BigInteger" | "System.Numerics.Complex" | "System.Numerics.BitOperations" | "System.Runtime.InteropServices.NFloat"
        | "System.Runtime.InteropServices.CLong" | "System.Runtime.InteropServices.CULong" | "System.Runtime.InteropServices.HandleRef" | "Microsoft.FSharp.Core.LanguagePrimitives" | "Microsoft.FSharp.Core.Operators+OperatorIntrinsics" | "System.String" => true,
        // What's written through a span is up to `hands_addresses`
        "System.Span`1" | "System.ReadOnlySpan`1" => method == ".ctor",
        "System.Runtime.CompilerServices.Unsafe" => matches!(method, "Add" | "AddByteOffset" | "Subtract" | "SubtractByteOffset" | "Read" | "ReadUnaligned" | "AsPointer" | "AsRef"),
        "System.Runtime.InteropServices.Marshal" => begins(&["PtrToString", "Read", "Free"]) || matches!(method, "AllocHGlobal" | "GetDelegateForFunctionPointer"),
        "System.Runtime.InteropServices.NativeMemory" => matches!(method, "Alloc" | "AllocZeroed" | "AlignedAlloc" | "AlignedFree" | "Free"),
        "System.Runtime.InteropServices.NativeLibrary" => matches!(method, "Free" | "GetExport" | "TryGetExport"),
        "System.Runtime.InteropServices.MemoryMarshal" => method == "CreateReadOnlySpanFromNullTerminated",
        "System.Runtime.InteropServices.GCHandle" | "System.Runtime.InteropServices.GCHandle`1" => matches!(method, "FromIntPtr" | "op_Explicit"),
        "System.Text.StringBuilder" => method == "Append",
        "System.Threading.Volatile" => method == "Read",
        "Microsoft.FSharp.NativeInterop.NativePtrModule" => begins(&["To", "Of", "AddPointer", "GetPointer", "ReadPointer", "IsNull"]),
        _ if class.starts_with("System.Text.") => matches!(method, "GetByteCount" | "GetCharCount" | "GetString"),
        _ if class.starts_with("Microsoft.Win32.SafeHandles.") => method == ".ctor",
        _ if class.starts_with("System.Runtime.Intrinsics.") || class.starts_with("System.Numerics.Vector") => begins(&["Load", "Create", "op_"]),
        _ => false,
    }
}

/// Whoever uses one of these can get to an object by another way than the types show: by a number, through a neighbour, or as if it were of another class.
pub fn goes_around_types(world: &mut World, called: &Method) -> bool {
    let (Some(class), row) = (world.class_of(&called.of), world.row(called.key)) else { return false };
    match &*class.name {
        _ if class.whose != Whose::System => false,
        "System.Runtime.CompilerServices.Unsafe" => !matches!(&*row.name, "SizeOf" | "AreSame" | "IsNullRef" | "NullRef" | "ByteOffset" | "IsAddressLessThan" | "IsAddressGreaterThan" | "SkipInit" | "Unbox"),
        // The others refuse every type with an object in it
        "System.Runtime.InteropServices.MemoryMarshal" => matches!(&*row.name, "CreateSpan" | "CreateReadOnlySpan"),
        _ => row.sig.takes.iter().any(is_raw) && (matches!(row.sig.gives, Ty::Ref(_)) || matches!(&*class.name, "System.Span`1" | "System.ReadOnlySpan`1")),
    }
}

/// The core asks for these from several threads.
pub struct Fetched {
    pub library: Mutex<Library>,
    mark: u64,
    /// How many files nobody could read when this began. The `mark` knows of them.
    unread: usize,
}

impl Fetched {
    pub fn new(library: Library, mark: u64) -> Fetched {
        let unread = library.shapes.world.unread.len();
        Fetched { library: Mutex::new(library), mark, unread }
    }

    #[cfg(test)]
    pub fn unread(&self) -> Vec<(std::path::PathBuf, String)> {
        self.library.lock().unwrap().shapes.world.unread.clone()
    }
}

impl Bodies for Fetched {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        self.library.lock().ok()?.find(name)
    }

    fn mark(&self) -> Option<u64> {
        // Whatever nobody can read now may be there the next time
        self.library.lock().ok().filter(|one| one.shapes.world.unread.len() == self.unread).map(|_| self.mark)
    }
}

/// What can be said in a few steps.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Known {
    Nothing,
    Count,
    Letter,
    /// The empty list of F#.
    Empty,
    /// `asks_for_null`: it goes by what null is for this type, see `Shapes::null_as`. The fast ones only get called for a type where that's no question.
    Unbox { asks_for_null: bool },
    IsA { asks_for_null: bool },
    Throws,
    /// `[| 1; 2; 3 |]` begins with bytes out of the file.
    Fills,
    Float(FloatMath),
    /// `lazy (..)`
    MakesLazy,
    WantsLazy,
    AsksLazy,
}

pub fn known(class: &str, method: &str) -> Option<Known> {
    Some(match (class, method) {
        ("System.Object", ".ctor") => Known::Nothing,
        ("System.String" | "System.Array", "get_Length") => Known::Count,
        ("System.String", "get_Chars") => Known::Letter,
        ("Microsoft.FSharp.Collections.FSharpList`1", "get_Empty") => Known::Empty,
        ("Microsoft.FSharp.Core.LanguagePrimitives+IntrinsicFunctions", "UnboxGeneric" | "UnboxFast") => Known::Unbox { asks_for_null: method.ends_with("Generic") },
        ("Microsoft.FSharp.Core.LanguagePrimitives+IntrinsicFunctions", "TypeTestGeneric" | "TypeTestFast") => Known::IsA { asks_for_null: method.ends_with("Generic") },
        ("Microsoft.FSharp.Core.Operators", "Raise") => Known::Throws,
        ("System.Runtime.CompilerServices.RuntimeHelpers", "InitializeArray") => Known::Fills,
        ("Microsoft.FSharp.Control.LazyExtensions", "Create") => Known::MakesLazy,
        ("Microsoft.FSharp.Control.LazyExtensions", "Force") | ("System.Lazy`1", "get_Value") => Known::WantsLazy,
        ("System.Lazy`1", "get_IsValueCreated") => Known::AsksLazy,
        ("System.Math", "Sqrt") => Known::Float(FloatMath::Sqrt),
        ("System.Math", "Floor") => Known::Float(FloatMath::Floor),
        ("System.Math", "Ceiling") => Known::Float(FloatMath::Ceil),
        ("System.Math", "Truncate") => Known::Float(FloatMath::Trunc),
        _ => return None,
    })
}

/// What's sure about an answer, whatever comes in.
pub enum Gives {
    /// From and to.
    Within(i32, i32),
    /// Below the last input and not below the first of two, or 0. If there's no room between them, it's the lower one.
    Below,
    /// A text or an array that's as long as the text that it's made of, not longer than that, or as long as an input says.
    AsLong,
    NotLonger,
    /// What's left from this place on.
    Rest,
    Long,
    /// As long as the text, but at least as long as the input says.
    AtLeast,
}

/// Only for what can't be done in another way by a class below. `has_types`: the function itself is generic, `is_list`: it's handed an array or a list of F# first.
pub fn gives(class: &str, method: &str, takes: &[Ty], has_types: bool, is_list: bool) -> Option<Gives> {
    let (int, text) = (Ty::Plain(plain::INT), Ty::Plain(plain::STRING));
    let is_date = matches!(class, "System.DateTime" | "System.DateTimeOffset" | "System.DateOnly" | "System.TimeOnly");
    Some(match (class, method) {
        ("System.String", "IndexOf" | "LastIndexOf" | "IndexOfAny" | "LastIndexOfAny") => Gives::Within(-1, i32::MAX),
        ("System.Array", "IndexOf" | "LastIndexOf" | "FindIndex" | "FindLastIndex") if has_types => Gives::Within(-1, i32::MAX),
        ("System.Collections.Generic.List`1", "IndexOf" | "LastIndexOf" | "FindIndex" | "FindLastIndex") => Gives::Within(-1, i32::MAX),
        ("System.String", "Trim" | "TrimStart" | "TrimEnd" | "Remove") => Gives::NotLonger,
        ("System.String", "ToUpper" | "ToLower" | "ToUpperInvariant" | "ToLowerInvariant" | "ToCharArray") if takes.is_empty() => Gives::AsLong,
        ("System.String", "Substring") => if takes.len() == 2 { Gives::Long } else { Gives::Rest },
        ("System.String", "PadLeft" | "PadRight") => Gives::AtLeast,
        ("System.Text.StringBuilder", "get_Length") => Gives::Within(0, i32::MAX),
        ("System.Text.RegularExpressions.Capture", "get_Index" | "get_Length") | ("System.Text.RegularExpressions.MatchCollection", "get_Count") => Gives::Within(0, i32::MAX),
        (
            "System.Collections.Generic.List`1" | "System.Collections.Generic.Dictionary`2" | "System.Collections.Generic.HashSet`1" | "System.Collections.Generic.Queue`1" | "System.Collections.Generic.Stack`1"
            | "System.Collections.Generic.SortedDictionary`2" | "System.Collections.Generic.SortedList`2" | "System.Collections.Generic.SortedSet`1" | "System.Collections.Generic.LinkedList`1"
            | "System.Collections.Generic.PriorityQueue`2" | "Microsoft.FSharp.Collections.FSharpMap`2" | "Microsoft.FSharp.Collections.FSharpSet`1",
            "get_Count",
        )
        | ("Microsoft.FSharp.Collections.FSharpList`1", "get_Length")
        | ("Microsoft.FSharp.Collections.ListModule", "Length")
        | ("Microsoft.FSharp.Collections.MapModule" | "Microsoft.FSharp.Collections.SetModule", "Count") => Gives::Within(0, i32::MAX),
        // Somebody's own collection can say any number
        ("Microsoft.FSharp.Collections.SeqModule", "Length") | ("System.Linq.Enumerable", "Count") if is_list => Gives::Within(0, i32::MAX),
        (_, "get_Year") if is_date => Gives::Within(1, 9999),
        (_, "get_Month") if is_date => Gives::Within(1, 12),
        (_, "get_Day") if is_date => Gives::Within(1, 31),
        (_, "get_DayOfYear") if is_date => Gives::Within(1, 366),
        (_, "get_Hour") if is_date => Gives::Within(0, 23),
        (_, "get_Minute" | "get_Second") if is_date => Gives::Within(0, 59),
        ("System.DateTime", "DaysInMonth") => Gives::Within(28, 31),
        ("System.Environment", "get_ProcessorCount") => Gives::Within(1, i32::MAX),
        ("System.Random", "Next") if takes.is_empty() => Gives::Within(0, i32::MAX - 1),
        ("System.Random", "Next") | ("System.Security.Cryptography.RandomNumberGenerator", "GetInt32") if takes.iter().all(|one| *one == int) => Gives::Below,
        _ => return None,
    }).filter(|one| !matches!(one, Gives::Long | Gives::Rest) || !takes.contains(&text))
}

/// Their objects don't lie in memory as their own code believes, or the code isn't what really runs, such as another system's own.
pub fn is_special(class: &str) -> bool {
    matches!(
        class,
        "System.String" | "System.Array" | "System.Buffer" | "System.SpanHelpers" | "System.Span`1" | "System.ReadOnlySpan`1" | "System.Memory`1" | "System.ReadOnlyMemory`1" | "System.MemoryExtensions"
            | "System.Runtime.CompilerServices.Unsafe" | "System.Runtime.CompilerServices.RuntimeHelpers" | "System.Runtime.InteropServices.MemoryMarshal" | "System.Runtime.InteropServices.Marshal"
            | "System.Activator" | "System.Type" | "System.RuntimeType" | "System.Delegate" | "System.MulticastDelegate" | "System.GC" | "System.TypedReference" | "System.ArgIterator" | "System.ValueType"
            | "System.Enum" | "System.Numerics.Vector" | "System.Numerics.Vector`1" | "System.Nullable"
            | "System.Environment" | "System.OperatingSystem" | "System.Runtime.InteropServices.RuntimeInformation" | "System.IO.Path" | "System.IO.PathInternal"
    )
}

/// Does this function need nothing, as far as the names here go?
pub fn is_plain(world: &mut World, one: &Method) -> bool {
    rule(world, one).is_none_or(|one| one.needs == Needs::NOTHING && one.open.is_none() && one.does != Does::Ends)
}

/// Does it give what somebody else has put somewhere, or what lies at a number? Nothing that comes in here leads there.
pub fn gives_others(shapes: &mut Shapes, called: &Method, sig: &Signature) -> bool {
    let Some(class) = shapes.world.class_of(&called.of).filter(|one| one.whose == Whose::System) else { return false };
    match (&*class.name, &*shapes.world.row(called.key).name) {
        ("System.AppContext" | "System.AppDomain" | "System.Threading.Thread", "GetData") | ("System.Threading.ThreadLocal`1" | "System.Threading.AsyncLocal`1", "get_Value") => true,
        ("System.Threading.SynchronizationContext", "get_Current") | ("System.Threading.Tasks.TaskScheduler", "get_Current" | "FromCurrentSynchronizationContext") => true,
        ("System.Buffers.ArrayPool`1" | "System.Buffers.SharedArrayPool`1", "Rent") => true,
        // All public types that hold an object by a number
        ("System.Runtime.InteropServices.GCHandle" | "System.Runtime.InteropServices.GCHandle`1" | "System.Runtime.InteropServices.PinnedGCHandle`1", "get_Target") => true,
        ("System.Runtime.DependentHandle", "get_Target" | "get_Dependent" | "get_TargetAndDependent") => true,
        ("FSharp.Compiler.Interactive.InteractiveSession", "get_EventLoop" | "get_FormatProvider") => true,
        ("System.WeakReference`1" | "System.Runtime.InteropServices.WeakGCHandle`1", "TryGetTarget") | ("System.WeakReference", "get_Target") => true,
        ("System.Runtime.CompilerServices.Unsafe", _) => !sig.takes.iter().any(|one| shapes.has_ways(one)),
        // What a culture says is `environment`, whoever has made it
        ("System.Globalization.CultureInfo", _) => false,
        // Everybody can set such a property
        (_, name) => !sig.has_this && name.strip_prefix("get_").is_some_and(|name| class.methods.clone().any(|at| shapes.world.row((called.key.0, at)).name.strip_prefix("set_") == Some(name))),
    }
}

/// Locks and signals only call what they've made themselves, and whoever waits for one goes on in a thread of .NET. `Dispose` is up to the class below.
/// And nobody but .NET puts anything into a time zone.
fn keeps_to_itself(class: &str, method: &str) -> bool {
    if matches!((class, method), ("Microsoft.FSharp.Control.FSharpMailboxProcessor`1", "Post") | ("Microsoft.FSharp.Control.FSharpAsyncReplyChannel`1", "Reply")) {
        return true;
    }
    // `locks_call_nothing` asks the real ones with an object that hears of everything
    matches!(class, "System.TimeZoneInfo" | "System.Threading.Monitor" | "System.Threading.Lock" | "System.Threading.Lock+Scope" | "System.Threading.SemaphoreSlim" | "System.Threading.ReaderWriterLockSlim" | "System.Threading.ManualResetEventSlim" | "System.Threading.CountdownEvent") && method != "Dispose"
}

/// What it gets handed lies there until somebody else wants it. `handover/dotnet/keeps_real.fs` asks the real ones.
fn only_keeps(class: &str, method: &str) -> bool {
    match class {
        "Microsoft.FSharp.Control.LazyExtensions" => method.starts_with("Create"),
        "System.Lazy`1" | "System.Threading.Tasks.Task" | "System.Threading.Tasks.Task`1" | "Microsoft.FSharp.Control.FSharpMailboxProcessor`1" => method == ".ctor",
        _ => false,
    }
}

/// Another thread may get a turn while one of these runs.
pub fn lets_others_run(class: &str) -> bool {
    let space = class.split('+').next().and_then(|one| one.rsplit_once('.')).map_or("", |one| one.0);
    matches!(space, "System.Threading" | "System.Threading.Tasks" | "System.Threading.Tasks.Sources" | "System.Threading.Channels" | "System.Collections.Concurrent" | "Microsoft.FSharp.Control")
        || matches!(
            class,
            "System.Runtime.CompilerServices.TaskAwaiter" | "System.Runtime.CompilerServices.TaskAwaiter`1" | "System.Runtime.CompilerServices.ValueTaskAwaiter" | "System.Runtime.CompilerServices.ValueTaskAwaiter`1"
                | "System.Runtime.CompilerServices.YieldAwaitable" | "System.Runtime.CompilerServices.YieldAwaitable+YieldAwaiter" | "System.Runtime.CompilerServices.ConfiguredTaskAwaitable"
                | "System.Runtime.CompilerServices.ConfiguredTaskAwaitable`1" | "System.Runtime.CompilerServices.ConfiguredTaskAwaitable+ConfiguredTaskAwaiter"
                | "System.Runtime.CompilerServices.ConfiguredTaskAwaitable`1+ConfiguredTaskAwaiter" | "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable"
                | "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable`1" | "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable+ConfiguredValueTaskAwaiter"
                | "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable`1+ConfiguredValueTaskAwaiter" | "System.Runtime.CompilerServices.AsyncTaskMethodBuilder"
                | "System.Runtime.CompilerServices.AsyncTaskMethodBuilder`1" | "System.Runtime.CompilerServices.AsyncVoidMethodBuilder" | "System.Lazy`1"
        )
}

/// Is this the `GetResult` that the compiler writes behind an `await` or a `let!`? What it asks has ended then. The one in
/// `task { return other.GetAwaiter().GetResult() }` looks nearly the same, but it may wait. Only the compiler's own awaiter gets handed to
/// `AwaitUnsafeOnCompleted`: in F#, that's a field that nobody else can name. C# may use the same local for both, so there it counts where
/// `if (!awaiter.IsCompleted)` jumps to. `at`: which of the steps calls it.
pub fn has_awaited(world: &mut World, method: Key, env: &Env, ops: &[Op], at: usize, called: &Method) -> bool {
    if at == 0 || *world.row(called.key).name != *"GetResult" || !world.class_of(&called.of).is_some_and(|one| one.whose == Whose::System && lets_others_run(&one.name)) {
        return false;
    }
    let class = world.row(method).class;
    let own = world.itself((method.0, class));
    if !world.faces(&own).iter().any(|one| world.is_system(one, &["System.Runtime.CompilerServices.IAsyncStateMachine"])) {
        return false;
    }
    let place = &ops[at - 1];
    let is_same = |one: &Op| one.code == place.code && one.arg == place.arg;
    let has_this = at > 1 && ops[at - 2].code == op::LDARG && ops[at - 2].arg == 0;
    let is_field = place.code == op::LDFLDA && has_this;
    if !is_field && place.code != op::LDLOCA {
        return false;
    }
    let mut calls = |at: usize, names: &[&str]| {
        ops[at].code == op::CALL && matches!(world.member(env, ops[at].arg as u32), Member::Method(one) if names.contains(&&*world.row(one.key).name) && world.class_of(&one.of).is_some_and(|one| one.whose == Whose::System))
    };
    let asked: Vec<usize> = (1..ops.len()).filter(|at| is_same(&ops[at - 1]) && calls(*at, &["get_IsCompleted"])).collect();
    let handed: Vec<usize> = (2..ops.len()).filter(|at| is_same(&ops[at - 2]) && calls(*at, &["AwaitUnsafeOnCompleted", "AwaitOnCompleted"])).collect();
    if is_field {
        return !asked.is_empty() && !handed.is_empty();
    }
    // `this.total = await ..` has its object there already
    let begins = [Some(place.at), has_this.then(|| ops[at - 2].at)];
    asked.iter().any(|&one| ops.get(one + 1).is_some_and(|jump| jump.code == 0x3A && begins.iter().flatten().any(|begin| i64::from(*begin) == jump.arg)) && handed.iter().any(|two| (one..at).contains(two)))
}

/// Does this function of the library never come back? Then what it throws, if that's clear.
pub fn throws(world: &mut World, one: &Method) -> Option<Option<Ty>> {
    let (class, row) = (world.class_of(&one.of)?, world.row(one.key));
    if class.whose != Whose::System || is_special(&class.name) || row.is(flag::VIRTUAL) {
        return None;
    }
    let code = world.code(one.key)?;
    if !code.clauses.is_empty() || code.ops.iter().any(|one| matches!(one.code, op::RET | 0x27)) || !code.ops.iter().any(|one| one.code == 0x7A) || is_made_up(world, one.key) {
        return None;
    }
    if does_more(world, one, 0) {
        return None;
    }
    let env = world.env(one);
    let makes = code.ops.windows(2).find(|two| two[1].code == 0x7A && two[0].code == op::NEWOBJ).map(|two| two[0].arg as u32);
    Some(makes.and_then(|one| if let Member::Method(one) = world.member(&env, one) { Some(one.of) } else { None }))
}

/// Which steps only put together what an error says? That's as little anybody's business as in a function that only throws (see `throws`): F#'s compiler has put
/// such a one right into `List.init` and `Seq.take`. But only as long as nothing of the project's can be asked there.
fn only_for_an_error(world: &mut World, here: &Here) -> Vec<bool> {
    fn is_dotnets(world: &mut World, ty: &Ty) -> bool {
        match ty {
            Ty::Plain(one) => *one != plain::OBJECT,
            _ => world.class_of(ty).is_some_and(|one| one.whose == Whose::System && (one.is_struct || one.is(flag::SEALED))) && args_of(ty).iter().all(|one| is_dotnets(world, one)),
        }
    }
    let (ops, sig, locals) = (&here.code.ops, world.signature(&here.method), world.locals(&here.env, here.code.locals));
    let only_throws: Vec<bool> = here.code.comes_back().into_iter().map(|one| !one).collect();
    // Two of them in one function can use the same place for what they put together
    let is_only_put_there = |local: i64| ops.iter().zip(&only_throws).all(|(one, only_throws)| *only_throws || !matches!(one.code, op::STLOC | op::LDLOCA) || one.arg != local);
    let is_harmless = (0..ops.len()).filter(|at| only_throws[*at]).all(|at| match ops[at].code {
        // Numbers and texts that stand there, new arrays and what gets put into them, and jumps
        op::NOP | 0x14..=op::DUP | 0x26 | 0x72 | op::NEWARR | 0x9B..=0xA4 | op::BR..=0x44 | 0x7A | op::STLOC => true,
        op::LDLOC => is_only_put_there(ops[at].arg) || locals.get(ops[at].arg as usize).is_some_and(|ty| is_dotnets(world, ty)),
        op::LDARG if ops[at].arg == 0 && sig.has_this => ops.get(at + 1).is_some_and(|next| next.code == op::LDFLD),
        op::LDARG => sig.takes.get(ops[at].arg as usize - sig.has_this as usize).is_some_and(|ty| is_dotnets(world, ty)),
        op::LDFLD => {
            let Member::Field(of, field) = world.member(&here.env, ops[at].arg as u32) else { return false };
            let ty = world.class_of(&of).and_then(|one| one.fields.get(field).map(|one| filled(&one.ty, args_of(&of), &[])));
            ty.is_some_and(|ty| is_dotnets(world, &ty))
        }
        op::BOX => {
            let ty = world.ty(&here.env, ops[at].arg as u32);
            is_dotnets(world, &ty)
        }
        op::CALL | op::CALLVIRT | op::NEWOBJ => {
            let Member::Method(one) = world.member(&here.env, ops[at].arg as u32) else { return false };
            let (class, row) = (world.class_of(&one.of), world.row(one.key));
            match class.filter(|one| one.whose == Whose::System).as_ref().map_or("", |one| &*one.name) {
                "System.String" => matches!(&*row.name, "Format" | "Concat" | "Join"),
                // Where the texts are, and in which language
                "System.SR" | "Microsoft.FSharp.Core.SR" | "Microsoft.FSharp.Core.LanguagePrimitives+ErrorStrings" | "System.Resources.ResourceManager" => true,
                "System.Globalization.CultureInfo" => row.name.starts_with("get_"),
                _ => ops[at].code == op::NEWOBJ && world.chain(&one.of).iter().any(|one| world.is_system(one, &["System.Exception"])),
            }
        }
        _ => false,
    });
    if is_harmless { only_throws } else { vec![false; ops.len()] }
}

/// `exit` ends in a `throw` that nobody ever gets to: something on the way there counts.
fn does_more(world: &mut World, one: &Method, deep: usize) -> bool {
    let Some(code) = world.code(one.key).filter(|_| deep < 4) else { return false };
    let env = world.env(one);
    code.ops.iter().filter(|one| matches!(one.code, op::CALL | op::CALLVIRT)).any(|step| {
        let Member::Method(called) = world.member(&env, step.arg as u32) else { return true };
        match rule(world, &called) {
            Some(rule) => rule.needs != Needs::NOTHING || rule.open.is_some() || rule.does == Does::Ends,
            None => does_more(world, &called, deep + 1),
        }
    })
}

/// The compiler has made it, and nobody has written it.
pub fn is_generated(world: &mut World, key: Key) -> bool {
    world.attribute(key.0, METHOD << 24 | key.1, "System.Runtime.CompilerServices.CompilerGeneratedAttribute").is_some()
}

/// .NET may run something else instead of its code.
pub fn is_made_up(world: &mut World, key: Key) -> bool {
    world.attribute(key.0, METHOD << 24 | key.1, "System.Runtime.CompilerServices.IntrinsicAttribute").is_some()
}

fn need(words: &str) -> Needs {
    words.split(' ').filter_map(Needs::word).fold(Needs::NOTHING, |all, one| all | one)
}

/// It needs these, and may change whatever it can reach. Whatever it's handed may get called.
fn does(words: &str) -> Outside {
    Outside { needs: need(words), calls: Calls::Now, ..Outside::quiet_with_functions() }.for_the_program()
}

/// It needs these, and changes nothing.
fn answers(words: &str) -> Outside {
    Outside { does: Does::Answers, ..does(words) }
}

/// It needs these, and does nothing else that anybody could see.
fn quiet(words: &str) -> Outside {
    Outside { calls: Calls::Nobody, ..answers(words) }
}

fn open_why(why: &str) -> Outside {
    Outside::open(why)
}

/// Makes a text out of texts, and only runs what belongs to the sequence that it gets.
pub fn asks_only_its_inputs(world: &mut World, one: &Method) -> bool {
    let (row, takes) = (world.row(one.key), world.signature(one).takes);
    let mut is_text = |one: &Ty| *one == Ty::Plain(plain::STRING) || world.is_system(one, &["System.Collections.Generic.IEnumerable`1"]) && *args_of(one) == [Ty::Plain(plain::STRING)];
    matches!(&*row.name, "Join" | "Concat") && takes.iter().all(&mut is_text) && one.args.is_empty() && world.is_system(&one.of, &["System.String"])
}

/// Whoever asks the collector to run makes all finalizers run that are waiting, and hears of no other way to do it. Also if that's far down in the library.
fn hooked(world: &World, class: &str, method: &str) -> Option<Outside> {
    const COLLECT: [&str; 9] = ["Collect", "WaitForPendingFinalizers", "WaitForFullGCApproach", "WaitForFullGCComplete", "GetTotalMemory", "AddMemoryPressure", "TryStartNoGCRegion", "EndNoGCRegion", "RegisterNoGCRegionCallback"];
    let whose = world.hooks.get(&Hook::Collects).filter(|_| class == "System.GC" && COLLECT.contains(&method))?;
    let why = "somebody has a `Finalize` or a handler of their own that runs when memory gets collected, and nobody here follows what that does";
    Some(open_why(&if whose.is_empty() { why.into() } else { format!("{whose}, and maybe {why}") }))
}

pub(super) fn has_rule(world: &mut World, one: &Method) -> bool {
    rule(world, one).is_some()
}

/// An object can be of a class below the one that has the method, and then there may be a rule for that.
fn rule(world: &mut World, one: &Method) -> Option<Outside> {
    let row = world.row(one.key);
    // A tuple in a tuple gets a `StringBuilder` for it
    if row.name.ends_with("ToString") && row.sig.takes.iter().all(|one| world.is_system(one, &["System.Text.StringBuilder"])) && !args_of(&one.of).is_empty() && is_plain_inside(world, &one.of) {
        return Some(if has_date(world, &one.of) { usual_date(world) } else { answers("") });
    }
    let (class, own) = (world.class((one.key.0, row.class)), world.class_of(&one.of)?);
    if class.whose != Whose::System {
        return None;
    }
    let takes: Vec<String> = world.signature(one).takes.iter().map(|one| world.shown(one)).collect();
    if world.chain(&one.of).iter().any(|one| world.is_system(one, &["System.Exception"])) {
        // It crashes only for some inputs, and `Does::Answers` may. An own class may have written what it says itself
        return Some(if row.name.starts_with("ThrowIf") || *row.name == *".ctor" { quiet("") } else if *class.name == *"System.ArgumentNullException" && *row.name == *"Throw" { crashes() } else { does("") });
    }
    let is_plain_arg = |world: &mut World, ty: &Ty| matches!(ty, Ty::Plain(one) if *one != plain::OBJECT) || world.class_of(ty).is_some_and(|one| one.is_enum);
    if matches!((&*class.name, &*row.name), ("System.Array", "IndexOf" | "LastIndexOf") | ("Microsoft.FSharp.Collections.ArrayModule", "Contains"))
        && !one.args.is_empty()
        && one.args.iter().all(|ty| is_plain_arg(world, ty))
    {
        return Some(answers(""));
    }
    if *class.name == *"System.String" && matches!(&*row.name, "Join" | "Concat") && takes.iter().all(|one| matches!(one.as_str(), "string" | "string[]" | "char" | "int")) {
        return Some(answers(""));
    }
    // Nobody can say there how each of them is written. What the project has written itself answers for its own text
    let is_ours = |world: &mut World, ty: &Ty| world.class_of(ty).is_some_and(|one| one.whose == Whose::Ours);
    if *class.name == *"System.String" && matches!(&*row.name, "Join" | "Concat") && one.args.iter().any(|one| has_date(world, one)) && one.args.iter().all(|one| is_plain_inside(world, one) || is_ours(world, one)) {
        return Some(usual_date(world));
    }
    // What a stream or a writer does that somebody hands over is anybody's guess. If the class is known, it says so itself
    let is_known = own.name != class.name;
    if *class.name == *"System.DateTime" && (*row.name == *"ToString" && takes.first().is_none_or(|one| one != "string") || matches!(&*row.name, "ToLongDateString" | "ToShortDateString" | "ToLongTimeString" | "ToShortTimeString")) {
        return Some(usual_date(world));
    }
    // Whether somebody gets a lock in time hangs on how long the others take
    const LOCKS: [&str; 5] = ["System.Threading.Lock", "System.Threading.Monitor", "System.Threading.ReaderWriterLock", "System.Threading.ReaderWriterLockSlim", "System.Threading.SpinLock"];
    if LOCKS.contains(&&*class.name) && ["Try", "Acquire", "Upgrade"].iter().any(|begin| row.name.starts_with(begin)) && takes.iter().any(|one| one == "int" || one.ends_with("TimeSpan")) {
        return Some(does("waits"));
    }
    named(&own.name, &row.name, &takes).or_else(|| named(&class.name, &row.name, &takes).filter(|one| !is_known || !one.needs.has(Needs::OPEN)))
}

/// A date in one of the ways that its culture has for it. No culture in the world shows a time zone there, but somebody can write such a pattern into one.
fn usual_date(world: &World) -> Outside {
    if world.hooks.contains_key(&Hook::Dates) { open_why("somebody changes how a culture writes its dates, and that may show the time zone of this machine") } else { answers("") }
}

/// Is there a time somewhere in it, as far as its type says so?
fn has_date(world: &mut World, ty: &Ty) -> bool {
    fn is_there(world: &mut World, ty: &Ty, deep: usize) -> bool {
        // `DateTimeOffset` has one in it, and that one never gets asked for its zone
        if deep > 5 || world.is_system(ty, &["System.DateTime", "System.DateTimeOffset"]) || args_of(ty).iter().any(|one| is_there(world, one, deep + 1)) {
            return true;
        }
        let Some(class) = world.class_of(ty).filter(|one| one.whose == Whose::Ours) else { return false };
        class.fields.iter().any(|one| is_there(world, &filled(&one.ty, args_of(ty), &[]), deep + 1))
    }
    is_there(world, ty, 0)
}

/// A value, a text, or a tuple, an option or a list of those. Its `ToString()` has no format to go by, so no time in there shows its zone.
fn is_plain_inside(world: &mut World, ty: &Ty) -> bool {
    const HOLDERS: [&str; 10] = ["Microsoft.FSharp.Core.FSharpResult`", "System.Tuple`", "System.ValueTuple`", "System.Nullable`", "System.Collections.Generic.KeyValuePair`", "Microsoft.FSharp.Core.FSharpOption`", "Microsoft.FSharp.Core.FSharpValueOption`",
        "Microsoft.FSharp.Collections.FSharpList`", "Microsoft.FSharp.Collections.FSharpSet`", "Microsoft.FSharp.Collections.FSharpMap`"];
    if let Ty::Plain(one) = ty {
        return *one != plain::OBJECT;
    }
    let Some(class) = world.class_of(ty) else { return false };
    if class.name.starts_with("System.Tuple`") && world.hooks.contains_key(&Hook::Tuples) {
        return false;
    }
    let args = args_of(ty).to_vec();
    matches!(&*class.name, "System.DateTime" | "System.DateTimeOffset" | "System.DateOnly" | "System.TimeOnly" | "System.TimeSpan" | "System.Guid" | "System.Decimal")
        || class.whose == Whose::System && HOLDERS.iter().any(|one| class.name.starts_with(one)) && args.iter().all(|one| is_plain_inside(world, one))
}

/// What only counts if the program itself asks for it. Whatever .NET wants to know for its own work is no need of the program: a number that gets written,
/// a path that gets opened, a table that several threads share.
fn only_here(class: &str, method: &str, is_static: bool) -> Option<Outside> {
    // Of a type, such as `Vector128<int>.IsSupported`, it's the same everywhere
    let is_of_type = class.starts_with("System.Numerics.Vector`1") || class.starts_with("System.Runtime.Intrinsics.Vector") && class.ends_with("`1");
    Some(match (class, method) {
        (_, "get_IsSupported") if is_of_type => return None,
        // What the processor can do, and what it makes of it. .NET asks for its own work, and then the same comes out of it everywhere
        (_, "get_IsSupported" | "get_IsHardwareAccelerated") | ("System.Numerics.Vector`1", "get_Count") => answers("computer"),
        ("System.Globalization.CultureInfo", "get_CurrentCulture" | "get_CurrentUICulture" | "get_InstalledUICulture")
        | ("System.Globalization.RegionInfo", "get_CurrentRegion")
        | ("System.Globalization.NumberFormatInfo" | "System.Globalization.DateTimeFormatInfo", "get_CurrentInfo") => answers("environment"),
        ("System.IO.Directory", "GetParent") => answers("folder"),
        ("System.IO.Path", "GetFullPath" | "GetRelativePath") => answers("folder"),
        ("System.Environment", "get_ProcessorCount") => answers("computer"),
        ("System.Threading.SpinWait", _) => does("waits"),
        // .NET itself gives up like this where something can't be
        ("System.Environment", "FailFast") => Outside { does: Does::Ends, ..does("exit") },
        ("System.OperatingSystem", one) if one.starts_with("Is") => answers("computer"),
        ("System.Runtime.InteropServices.RuntimeInformation", _) | ("System.Environment", "get_Version" | "get_WorkingSet" | "get_SystemDirectory" | "get_UserInteractive") => answers("computer"),
        ("System.Environment" | "System.IO.Directory", "GetLogicalDrives") => answers("computer"),
        ("System.AppContext", "get_BaseDirectory") | ("System.Threading.Thread", "GetCurrentProcessorId") => answers("computer"),
        ("System.GC", "GetTotalMemory" | "GetTotalAllocatedBytes" | "GetAllocatedBytesForCurrentThread" | "GetGCMemoryInfo" | "CollectionCount") => answers("computer"),
        ("System.Diagnostics.Debugger", "get_IsAttached") => answers("process"),
        // Others can see it on this thread
        ("System.Threading.Thread", "set_Name" | "set_IsBackground" | "set_Priority") => does("threads"),
        // What everybody gets to see from now on
        ("System.AppContext", "SetSwitch" | "SetData") | ("System.Text.Encoding", "RegisterProvider") | ("System.Threading.SynchronizationContext", "SetSynchronizationContext") => does("process"),
        ("System.Threading.Thread", "set_CurrentCulture" | "set_CurrentUICulture") | ("System.Threading.ThreadPool", "SetMinThreads" | "SetMaxThreads") => does("process"),
        ("System.Threading.ThreadPool", "GetMinThreads") => answers("computer"),
        ("System.Double" | "System.Single" | "System.Half", one) if one.ends_with("Native") => answers("computer"),
        ("System.TimeZoneInfo", "ClearCachedData") => does("process"),
        ("System.Console", _) | ("System.Environment", "set_CurrentDirectory") => return None, // these have rules of their own
        (_, one) if is_static && one.starts_with("set_") => does("process"),
        _ => return None,
    })
}

/// The words that somebody has written down here for this very function. They keep their meaning beside a list. Nothing, if only its code says what it needs.
pub(super) fn words_by_hand(world: &mut World, one: &Method) -> Needs {
    let Some(class) = world.class_of(&one.of) else { return Needs::NOTHING };
    let row = world.row(one.key);
    only_here(&class.name, &row.name, !row.sig.has_this).or_else(|| rule(world, one)).map_or(Needs::NOTHING, |one| one.needs)
}

/// Functions that need this word only with one value of their last input, and that value. The list doesn't say so. `None`: it's a time, and only one that isn't UTC does it.
pub fn only_with(class: &str, method: &str) -> Option<(&'static str, Option<bool>, &'static str)> {
    Some(match (class, method) {
        ("System.GC", "GetTotalMemory") => ("waits", Some(true), "nobody here knows whether `GetTotalMemory` shall wait until everything is collected, and that needs `waits`"),
        ("System.IO.File" | "System.IO.Directory" | "System.IO.FileSystemInfo", one) if (one.starts_with("Set") || one.starts_with("set_")) && one.ends_with("TimeUtc") => ("clock", None, "nobody here knows whether this time is UTC. A local one gets turned into it, and that needs `clock`"),
        _ => return None,
    })
}

/// The same as bits, and why nobody knows.
pub(super) fn only_with_of(world: &mut World, called: &Method) -> Option<(Needs, &'static str)> {
    let (class, row) = (world.class_of(&called.of)?, world.row(called.key));
    only_with(&class.name, &row.name).map(|one| (need(one.0), one.2))
}

/// Is a `Regex` asked with a limit of time? Then how fast this run is decides whether there's an answer or an exception. .NET hands a limit around for its own work as well, also if
/// nobody has said one, so this only counts where the program or a package asks.
fn has_limit(world: &mut World, called: &Method) -> bool {
    let is_asked = world.is_system(&called.of, &["System.Text.RegularExpressions.Regex"]) && *world.row(called.key).name != *".ctor";
    is_asked && world.signature(called).takes.iter().any(|one| world.is_system(one, &["System.TimeSpan"]))
}

/// Does this only tell .NET something that it asks for its own work? Its code can be followed step by step, as the program's is.
pub fn is_own_work(world: &mut World, called: &Method) -> bool {
    let Some(class) = world.class_of(&called.of).filter(|one| one.whose == Whose::System) else { return false };
    let row = world.row(called.key);
    only_here(&class.name, &row.name, !row.sig.has_this).is_some_and(|one| one.does == Does::Answers)
}

fn crashes() -> Outside {
    Outside { does: Does::Crashes, ..Outside::quiet_with_functions() }
}

/// It calls one that always crashes. What a crash does on its way isn't what the function does. But if nobody can say what that is, it's open all the same.
fn ends_with(found: &mut Outside, crash: &Outside) {
    found.open = found.open.take().or(crash.open.clone());
}

fn named(class: &str, method: &str, takes: &[String]) -> Option<Outside> {
    let space = class.split('+').next().and_then(|one| one.rsplit_once('.')).map_or("", |one| one.0);
    // These give another number on another processor, and whoever in .NET works with one hands that on. A whole number has such a method as well, and there it's exact
    const NEAR: [&str; 9] = ["System.Double", "System.Single", "System.Half", "System.Math", "System.MathF", "System.Numerics.Vector", "System.Numerics.Vector2", "System.Numerics.Vector3", "System.Numerics.Vector4"];
    let is_near = method.ends_with("Estimate") && (NEAR.contains(&class) || space.starts_with("System.Runtime.Intrinsics")) || method.starts_with("Reciprocal") && space.starts_with("System.Runtime.Intrinsics");
    if is_near && takes.len() < 4 {
        return Some(answers("computer"));
    }
    if space.starts_with("System.Runtime.Intrinsics") {
        // `CopyTo` and `Store` write into what they get
        let only_reads = ["Broadcast", "Create", "Gather", "Load", "MaskLoad", "Prefetch"].iter().any(|one| method.starts_with(one));
        let writes = !only_reads && takes.iter().any(|one| one.ends_with("[]") || one.ends_with(['*', '&']) || one.contains("Span"));
        return Some(if writes { does("") } else { quiet("") });
    }
    Some(match (class, method) {
        // --- what a program asks the system for
        ("System.DateTime" | "System.DateTimeOffset", "get_Now" | "get_UtcNow" | "get_Today") | ("System.Environment", "get_TickCount" | "get_TickCount64") => answers("clock"),
        ("System.Diagnostics.Stopwatch", "GetTimestamp" | "StartNew" | "get_Elapsed" | "get_ElapsedMilliseconds" | "get_ElapsedTicks") | ("System.TimeProvider", "GetUtcNow" | "GetLocalNow" | "GetTimestamp") => answers("clock"),
        ("System.Diagnostics.Stopwatch", "Start" | "Restart") => does("clock"),
        // Which numbers one gives is decided when it's made
        ("System.Random", "get_Shared") => answers("random"),
        ("System.Random", "Next" | "NextInt64" | "NextSingle" | "NextDouble" | "NextBytes" | "GetItems" | "Shuffle") => does(""),
        ("System.Security.Cryptography.RandomNumberGenerator", "GetInt32" | "GetBytes" | "Fill" | "GetNonZeroBytes" | "Create") => does("random"),
        ("System.Guid", "NewGuid") => answers("random"),
        ("System.Guid", "CreateVersion7") => answers("random clock"),
        ("System.Environment", "GetEnvironmentVariable" | "GetEnvironmentVariables" | "ExpandEnvironmentVariables") => answers("environment"),
        ("System.Environment", "SetEnvironmentVariable") => does("environment process"),
        ("System.Environment", "GetCommandLineArgs" | "get_CommandLine") => answers("arguments"),
        // It looks whether the folder is there, and with `Create` it makes one
        ("System.Environment", "GetFolderPath") => does("environment user files"),
        ("System.Environment", "get_CurrentDirectory") | ("System.IO.Directory", "GetCurrentDirectory") => answers("folder"),
        ("System.Environment", "set_CurrentDirectory") | ("System.IO.Directory", "SetCurrentDirectory") => does("process folder"),
        ("System.Environment", "get_UserName") => answers("user"),
        ("System.Environment", "get_UserDomainName") => answers("user computer"),
        ("System.Environment", "get_MachineName" | "get_OSVersion" | "get_Is64BitOperatingSystem" | "get_Is64BitProcess" | "get_SystemPageSize" | "get_ProcessId" | "get_ProcessPath") | ("System.Net.Dns", "GetHostName") => answers("computer"),
        ("FSharp.Compiler.Interactive.Settings", "get_fsi") => quiet(""),
        ("FSharp.Compiler.Interactive.InteractiveSession", "get_CommandLineArgs") => answers("arguments"),
        ("FSharp.Compiler.Interactive.InteractiveSession", one) if !one.starts_with("get_") => does("process"),
        ("System.Environment", "get_NewLine" | "get_CurrentManagedThreadId" | "get_IsSingleProcessor") => answers(""),
        ("System.Environment", "Exit") => Outside { does: Does::Ends, ..does("exit") },

        ("System.IO.FileInfo" | "System.IO.DirectoryInfo" | "System.IO.FileSystemInfo", ".ctor" | "get_Name" | "ToString") if (class, method) != ("System.IO.DirectoryInfo", "get_Name") => answers(""),
        // One that's found in a folder has a whole path already, and nobody here can tell. The name of `.` is the one of the current folder, and so is its extension
        ("System.IO.DirectoryInfo", "get_Name") | ("System.IO.FileInfo" | "System.IO.DirectoryInfo" | "System.IO.FileSystemInfo", "get_FullName" | "get_Extension" | "get_DirectoryName" | "get_Directory" | "get_Parent" | "get_Root") => {
            Outside { does: Does::Answers, does_no_more: true, ..open_why("asks for the whole path of something, and that may depend on the current folder") }
        }
        // When something has happened to a file is told in local time, and the zone decides that
        ("System.IO.File" | "System.IO.Directory" | "System.IO.FileInfo" | "System.IO.DirectoryInfo" | "System.IO.FileSystemInfo", one) if one.ends_with("Time") => does("files clock"),
        ("System.IO.File", _)
        | ("System.IO.Directory", "Exists" | "CreateDirectory" | "CreateSymbolicLink" | "ResolveLinkTarget" | "Delete" | "GetFiles" | "GetDirectories" | "GetFileSystemEntries" | "EnumerateFiles" | "EnumerateDirectories" | "EnumerateFileSystemEntries" | "Move")
        | ("System.IO.FileStream" | "System.IO.FileInfo" | "System.IO.DirectoryInfo", _) => does("files"),
        ("System.IO.StreamReader" | "System.IO.StreamWriter", ".ctor") if takes.first().is_some_and(|one| one == "string") => does("files"),
        // It has a thread of its own for this, and that's part of watching
        ("System.IO.FileSystemWatcher", "StartRaisingEvents" | "StopRaisingEvents") => does("files"),
        ("System.IO.FileSystemWatcher", "WaitForChanged") => does("files waits"),
        ("System.IO.Path", "GetTempPath") => answers("environment"),
        ("System.IO.Path", "GetTempFileName") | ("System.IO.Directory", "CreateTempSubdirectory") => answers("environment files random"),
        // These only have what's in them, and nobody else does
        ("System.IO.MemoryStream" | "System.IO.StringReader" | "System.IO.StringWriter", "Read" | "ReadLine" | "ReadToEnd" | "ReadBlock" | "ReadByte" | "Peek" | "Write" | "WriteLine" | "WriteByte" | "Flush" | "Seek" | "CopyTo" | "ReadAsync" | "WriteAsync" | "FlushAsync" | "Dispose" | "Close" | "ToString" | "get_Length" | "get_Position" | "set_Position" | "get_CanRead" | "get_CanWrite" | "get_CanSeek" | "SetLength" | "GetStringBuilder" | "ToArray" | "WriteTo" | "GetBuffer" | "TryGetBuffer") => does(""),
        ("System.IO.TextReader" | "System.IO.TextWriter" | "System.IO.Stream", "Dispose") if !takes.is_empty() => return None, // for the classes below
        ("System.IO.StreamReader" | "System.IO.StreamWriter" | "System.IO.TextReader" | "System.IO.TextWriter" | "System.IO.Stream", "Read" | "ReadLine" | "ReadToEnd" | "ReadBlock" | "ReadByte" | "Peek" | "Write" | "WriteLine" | "WriteByte" | "Flush" | "Seek" | "CopyTo" | "ReadAsync" | "WriteAsync" | "FlushAsync" | "Dispose" | "Close") => does("open"),

        ("System.Console", "Write" | "WriteLine" | "Beep" | "Clear" | "SetCursorPosition" | "ResetColor" | "set_ForegroundColor" | "set_BackgroundColor" | "get_Out" | "get_Error") => does("prints"),
        ("System.Console", "Read" | "ReadLine" | "ReadKey" | "get_In") => does("keyboard"),
        ("System.Console", "get_IsInputRedirected" | "get_IsOutputRedirected" | "get_IsErrorRedirected" | "get_WindowWidth" | "get_WindowHeight" | "get_KeyAvailable" | "get_Title") => answers("terminal"),
        // A few signs go out for these
        ("System.Console", "set_Title") => does("terminal prints"),
        ("System.Console", "set_CursorVisible") => does("prints"),
        ("System.Console", "SetIn" | "SetOut" | "SetError") => does("process"),
        ("Microsoft.FSharp.Core.ExtraTopLevelOperators" | "Microsoft.FSharp.Core.PrintfModule", "PrintFormat" | "PrintFormatLine" | "PrintFormatToError" | "PrintFormatLineToError") => does("prints"),
        ("Microsoft.FSharp.Core.ExtraTopLevelOperators" | "Microsoft.FSharp.Core.PrintfModule", "PrintFormatToTextWriter" | "PrintFormatLineToTextWriter" | "PrintFormatToTextWriterThen") => does("open"),

        ("System.Net.Sockets.Socket", "SendFile" | "SendFileAsync" | "BeginSendFile") => does("network files"),
        ("System.Net.Sockets.Socket", "Poll" | "Select") => does("network waits"),
        ("System.Net.Http.HttpClient", "GetStringAsync" | "GetAsync" | "SendAsync" | "PostAsync" | "PutAsync" | "DeleteAsync" | "GetByteArrayAsync" | "GetStreamAsync" | "Send")
        | ("System.Net.Sockets.Socket" | "System.Net.Sockets.TcpClient" | "System.Net.Sockets.TcpListener" | "System.Net.Sockets.UdpClient" | "System.Net.Sockets.NetworkStream", _)
        | ("System.Net.WebSockets.ClientWebSocket", "ConnectAsync" | "SendAsync" | "ReceiveAsync" | "CloseAsync" | "CloseOutputAsync" | "Abort")
        | ("System.Net.Dns", "GetHostEntry" | "GetHostAddresses" | "GetHostEntryAsync" | "GetHostAddressesAsync") => does("network"),
        ("System.Net.Http.HttpClient", ".ctor" | "Dispose") => does(""),
        ("System.Diagnostics.Process", "WaitForExit" | "WaitForInputIdle") => does("programs waits"),
        // The system is asked about it, and tells the time in the zone of this machine
        ("System.Diagnostics.Process", "get_StartTime" | "get_ExitTime") => does("programs clock"),
        ("System.Diagnostics.Process", "get_Id" | "get_HasExited" | "get_ExitCode" | "get_ProcessName" | "Start" | "Kill" | "GetProcesses" | "GetProcessesByName" | "GetProcessById" | "GetCurrentProcess") => does("programs"),

        ("System.Threading.Thread", "Sleep" | "SpinWait" | "Yield") | ("System.Threading.Tasks.Task", "Wait" | "WaitAll" | "WaitAny") => does("waits"),
        ("System.Threading.Tasks.Task" | "System.Threading.Tasks.Task`1", "get_Result") | ("System.Runtime.CompilerServices.TaskAwaiter" | "System.Runtime.CompilerServices.TaskAwaiter`1", "GetResult") => does("waits"),
        // A task, or something of its own that somebody has made for that
        ("System.Runtime.CompilerServices.ValueTaskAwaiter" | "System.Runtime.CompilerServices.ValueTaskAwaiter`1", "GetResult") => does("waits"),
        ("System.Runtime.CompilerServices.ConfiguredTaskAwaitable+ConfiguredTaskAwaiter" | "System.Runtime.CompilerServices.ConfiguredTaskAwaitable`1+ConfiguredTaskAwaiter", "GetResult") => does("waits"),
        ("System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable+ConfiguredValueTaskAwaiter" | "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable`1+ConfiguredValueTaskAwaiter", "GetResult") => does("waits"),
        ("System.Runtime.CompilerServices.ValueTaskAwaiter" | "System.Runtime.CompilerServices.ValueTaskAwaiter`1" | "System.Threading.Tasks.ValueTask" | "System.Threading.Tasks.ValueTask`1", one) if one.starts_with("get_Is") => does(""),
        ("System.Threading.Tasks.TaskScheduler", "get_Default" | "get_Current") => quiet(""),
        // It's done as soon as it comes back, since there's nothing to wait for
        ("System.IO.MemoryStream", "DisposeAsync") => does(""),
        // Two lists of functions become one, or one gets shorter, and none of them runs
        ("System.Delegate" | "System.MulticastDelegate", "Combine" | "CombineImpl" | "Remove" | "RemoveImpl") => does(""),
        ("System.Threading.Tasks.Task", "Delay") | ("Microsoft.FSharp.Control.FSharpAsync", "Sleep") => answers("waits"),
        ("System.Threading.Thread", "Join") => does("waits"),
        ("Microsoft.FSharp.Control.FSharpMailboxProcessor`1", ".ctor") => answers(""),
        ("Microsoft.FSharp.Control.FSharpMailboxProcessor`1", "Start" | "StartImmediate") => does("threads"),
        // Whoever reads there does it in a thread of the pool, never in the one that has written, and counts where it was started
        ("Microsoft.FSharp.Control.FSharpMailboxProcessor`1", "Post" | "Receive" | "TryReceive" | "Scan" | "TryScan" | "PostAndAsyncReply" | "PostAndTryAsyncReply") | ("Microsoft.FSharp.Control.FSharpAsyncReplyChannel`1", "Reply") => does(""),
        ("Microsoft.FSharp.Control.FSharpMailboxProcessor`1", "PostAndReply" | "TryPostAndReply") => does("waits"),
        ("System.Threading.Tasks.Task", "Yield") => answers("threads"),
        ("System.Threading.Thread", "Start" | "Interrupt" | ".ctor") | ("System.Threading.ThreadPool", "QueueUserWorkItem" | "UnsafeQueueUserWorkItem" | "RegisterWaitForSingleObject" | "UnsafeRegisterWaitForSingleObject") | ("System.Threading.Tasks.Task", "Run") | ("System.Threading.Tasks.Parallel", "For" | "ForEach" | "Invoke") => does("threads"),
        ("Microsoft.FSharp.Control.FSharpAsync", "RunSynchronously") => does("waits threads"),
        ("Microsoft.FSharp.Control.FSharpAsync", "Start" | "StartImmediate" | "StartAsTask" | "StartChild" | "Parallel" | "Choice" | "SwitchToNewThread" | "SwitchToThreadPool" | "StartImmediateAsTask" | "StartChildAsTask" | "StartWithContinuations") => does("threads"),

        ("System.Threading.SemaphoreSlim" | "System.Threading.ManualResetEventSlim" | "System.Threading.CountdownEvent", "Wait") | ("System.Threading.WaitHandle", "WaitOne" | "WaitAll" | "WaitAny") => does("waits"),
        // Whoever has waited until now goes on in another thread, and that's .NET's own work
        ("System.Threading.SemaphoreSlim", "Release") | ("System.Threading.Tasks.TaskCompletionSource" | "System.Threading.Tasks.TaskCompletionSource`1", _) => does(""),
        ("System.Threading.Tasks.Task", "WhenAll" | "WhenAny" | "FromException" | "FromCanceled" | "RunSynchronously") => does(""),
        ("System.Threading.Monitor", "Enter" | "Exit" | "TryEnter" | "IsEntered" | "Pulse" | "PulseAll") => does(""),
        ("System.Threading.Monitor", "Wait") => does("waits"),
        // How long they've already waited is their own business
        ("System.Threading.ReaderWriterLockSlim" | "System.Threading.Lock" | "System.Threading.Lock+Scope", _) => does(""),

        // --- what's asleep until somebody wants it
        ("System.Threading.Tasks.Task" | "System.Threading.Tasks.Task`1", ".ctor" | "GetAwaiter" | "ConfigureAwait" | "FromResult" | "get_CompletedTask") | ("System.Runtime.CompilerServices.TaskAwaiter" | "System.Runtime.CompilerServices.TaskAwaiter`1", "get_IsCompleted")
        // There's nothing in it, and none of this does anything
        | ("System.Runtime.CompilerServices.YieldAwaitable", "GetAwaiter") | ("System.Runtime.CompilerServices.YieldAwaitable+YieldAwaiter", "get_IsCompleted" | "GetResult") => quiet(""),
        ("System.Runtime.CompilerServices.AsyncTaskMethodBuilder" | "System.Runtime.CompilerServices.AsyncTaskMethodBuilder`1", "Create" | "get_Task" | "SetResult" | "SetException" | "SetStateMachine") => Outside { calls: Calls::Nobody, ..does("") },
        ("System.Runtime.CompilerServices.AsyncTaskMethodBuilder" | "System.Runtime.CompilerServices.AsyncTaskMethodBuilder`1", "Start" | "AwaitOnCompleted" | "AwaitUnsafeOnCompleted") => does(""),
        ("Microsoft.FSharp.Control.LazyExtensions", "Create" | "CreateFromValue") => answers(""),
        // Without a function, it calls the constructor of the type
        ("System.Lazy`1", ".ctor") if !takes.iter().any(|one| one.starts_with("System.Func`1<")) => open_why("makes something as soon as somebody wants it, and nobody here sees how"),
        ("System.Lazy`1", ".ctor" | "get_IsValueCreated") => quiet(""),
        ("System.Lazy`1", "get_Value") => does(""),
        ("Microsoft.FSharp.Core.ExtraTopLevelOperators", "get_DefaultAsyncBuilder") | ("Microsoft.FSharp.Control.AsyncPrimitives", "MakeAsync") | ("Microsoft.FSharp.Control.AsyncActivation`1", "Success") | ("Microsoft.FSharp.Control.FSharpAsync", "Sequential" | "Ignore" | "Catch" | "AwaitTask") => quiet(""),
        ("Microsoft.FSharp.Control.FSharpAsyncBuilder", "Delay" | "Return" | "Zero" | "Bind" | "Combine" | "ReturnFrom" | "Using" | "TryWith" | "TryFinally") => answers(""),
        // These ask at once whether there's something to do, and for the first one
        ("Microsoft.FSharp.Control.FSharpAsyncBuilder", "While" | "For") => does(""),
        (
            "Microsoft.FSharp.Control.AsyncPrimitives",
            "Bind" | "Invoke" | "CallThenInvoke" | "CallThenInvokeNoHijackCheck" | "CallThenContinue" | "TryFinally" | "TryWith" | "CreateBindAsync" | "CreateDelayAsync" | "CreateReturnAsync" | "CreateUsingAsync"
            | "CreateWhileAsync" | "CreateForLoopAsync" | "CreateSequentialAsync" | "CreateTryWithAsync" | "CreateTryFinallyAsync" | "CreateIgnoreAsync",
        ) | ("Microsoft.FSharp.Control.FSharpAsync", "FromContinuations") => does(""),

        // --- what ends the program if it isn't so, and what writes to all who want to read it
        ("System.Diagnostics.Debug" | "System.Diagnostics.Trace", "Assert") => quiet(""),
        ("System.Diagnostics.Debug" | "System.Diagnostics.Trace", "Fail") => crashes(),
        ("System.Diagnostics.Debug" | "System.Diagnostics.Trace", "Write" | "WriteLine" | "WriteIf" | "WriteLineIf" | "Print" | "TraceInformation" | "TraceWarning" | "TraceError" | "Flush") => open_why("writes to whoever listens, and that can be anybody"),
        // Everybody who writes there is heard by somebody else from now on. That the list gets made at its first use is .NET's own business
        ("System.Diagnostics.Trace", "get_Listeners") => answers(""),
        ("System.Diagnostics.TraceListenerCollection", "Add" | "AddRange" | "Insert" | "Remove" | "RemoveAt" | "Clear" | "set_Item") => does("process"),
        ("System.GC", "Collect") => does(""),
        ("System.GC", "WaitForPendingFinalizers" | "WaitForFullGCApproach" | "WaitForFullGCComplete") => does("waits"),

        // --- where nobody can follow, and nothing happens
        ("Microsoft.FSharp.Core.Operators", "Raise" | "FailWith" | "InvalidArg" | "InvalidOp" | "NullArg") | ("System.ThrowHelper", _) => crashes(),
        ("Microsoft.FSharp.Core.PrintfFormat`4" | "Microsoft.FSharp.Core.PrintfFormat`5", ".ctor") => quiet(""),
        // `failwithf` gives a function that fails when it has the last of its values
        ("Microsoft.FSharp.Core.ExtraTopLevelOperators" | "Microsoft.FSharp.Core.PrintfModule", "PrintFormatToStringThenFail" | "PrintFormatToString") => answers(""),
        ("Microsoft.FSharp.Core.ExtraTopLevelOperators" | "Microsoft.FSharp.Core.PrintfModule", "PrintFormatThen" | "PrintFormatToStringThen" | "PrintFormatToStringBuilder" | "PrintFormatToStringBuilderThen") => does(""),
        ("Microsoft.FSharp.Core.LanguagePrimitives+HashCompare", _) => does(""),
        ("System.Resources.ResourceManager", "CreateFileBasedResourceManager") => does("files"),
        ("System.Runtime.CompilerServices.Unsafe" | "System.Numerics.BitOperations" | "System.Buffer" | "System.SR" | "Microsoft.FSharp.Core.SR" | "System.Resources.ResourceManager", _) => quiet(""),
        ("System.SpanHelpers", _) => answers(""),
        // How a language writes its numbers and days, and what the letters of a file mean
        // Its own settings, such as how many threads it wants
        ("System.AppContextConfigHelper", _) => answers(""),
        // What .NET writes into its own diary, and the arrays that it keeps for the next one
        ("System.Diagnostics.Tracing.EventSource", _) | ("System.Buffers.ArrayPool`1" | "System.Buffers.SharedArrayPool`1", "get_Shared" | "Rent" | "Return") => does(""),
        ("System.Globalization.CultureData" | "System.Globalization.CalendarData" | "System.Globalization.GlobalizationMode", _) | ("System.Globalization.CultureInfo", "InitializeUserDefaultCulture" | "InitializeUserDefaultUICulture") => quiet(""),
        ("System.TimeZoneInfo+CachedData", "get_Local" | "CreateLocal") => answers("clock"),
        // Making one asks for the time as well, but only to throw away old rules. Where the files with the zones are belongs to reading them
        ("System.TimeZoneInfo", ".ctor" | "get_Utc" | "GetTimeZoneDirectory") => answers(""),
        ("System.DateTime", "ToLocalTime" | "ToUniversalTime" | "IsDaylightSavingTime" | "ToFileTime" | "ToFileTimeUtc" | "FromFileTime") => answers("clock"),
        // Only a time of the first day of all gets the zone of today
        ("System.DateTimeFormat", "FormatCustomizedTimeZone") => answers("clock"),
        // Between two zones that somebody names, or for a time that says itself how far it's from UTC, the one of this machine doesn't matter
        ("System.TimeZoneInfo", "ConvertTimeFromUtc") => answers(""),
        ("System.TimeZoneInfo", "ConvertTime" | "ConvertTimeToUtc") if takes.iter().filter(|one| one.ends_with("TimeZoneInfo")).count() + takes.iter().any(|one| one.ends_with("DateTimeOffset")) as usize + (method == "ConvertTimeToUtc") as usize == 2 => answers(""),
        ("System.TimeZoneInfo", "GetUtcOffset" | "IsDaylightSavingTime" | "IsAmbiguousTime") if takes.iter().any(|one| one.ends_with("DateTimeOffset")) => answers(""),
        ("System.TimeZoneInfo", "GetLocalUtcOffset" | "GetUtcOffset" | "GetUtcOffsetFromUtc" | "GetDateTimeNowUtcOffsetFromUtc" | "ConvertTime" | "ConvertTimeToUtc" | "IsDaylightSavingTime" | "IsAmbiguousTime" | "IsInvalidTime") => answers("clock"),
        // Without a format string DateTime.ToString uses "G", see `usual_date`; DateTimeOffset, DateOnly and TimeOnly formatting carry no local time zone
        ("System.DateTimeOffset", "ToString" | "TryFormat") => answers(""),
        ("System.DateOnly" | "System.TimeOnly", "ToString" | "TryFormat") => answers(""),
        ("System.Text.Encoding", "GetBytes" | "GetString" | "GetByteCount" | "GetChars" | "GetCharCount" | "GetMaxByteCount" | "GetMaxCharCount" | "GetPreamble" | "GetEncoder" | "GetDecoder" | "get_WebName" | "get_CodePage" | "get_EncodingName") => does(""),
        // Is it marked with that attribute? Nobody makes one for that
        ("System.Reflection.MemberInfo" | "System.RuntimeType" | "System.Reflection.CustomAttribute", "IsDefined") => answers(""),
        // An enum has no code of its own, only numbers and their names
        ("System.Enum", _) => does(""),
        ("System.Collections.Generic.EqualityComparer`1" | "System.Collections.Generic.Comparer`1", "get_Default" | "Equals" | "GetHashCode" | "Compare") | ("System.Object" | "System.ValueType", "Equals" | "GetHashCode" | "ToString") => does(""),
        // That their numbers are others in each run is said by `asks_for_seed`
        ("System.String", "GetHashCode") => answers(""),
        ("System.HashCode" | "System.Marvin" | "System.Collections.Generic.RandomizedStringEqualityComparer", _) => does(""),
        // It stops looking after some time, if somebody has said so
        // Whoever makes one with a limit of time doesn't need the clock for that, only whoever asks it (see `has_limit`), and nobody sees there which limit it has. So it counts as
        // something with functions that nobody knows
        ("System.Text.RegularExpressions.Regex", ".ctor") if takes.iter().any(|one| one.ends_with("TimeSpan")) => Outside { has: Has::Anything, ..quiet("") },
        ("System.Text.RegularExpressions.Regex", "Escape" | "Unescape" | ".ctor" | "IsMatch" | "Match" | "Matches" | "Split" | "Count" | "ToString" | "GetGroupNames" | "Replace") | ("System.Text.RegularExpressions.Match", "NextMatch" | "Result" | "get_Groups") => does(""),
        ("System.Runtime.InteropServices.Marshal", "GetLastPInvokeError" | "SetLastPInvokeError" | "GetLastSystemError" | "SetLastSystemError" | "GetLastWin32Error" | "SizeOf" | "AllocHGlobal" | "FreeHGlobal" | "PtrToStringUTF8" | "PtrToStringUni") | ("System.Runtime.InteropServices.SafeHandle", "get_IsInvalid") | ("System.WeakReference`1", "TryGetTarget") => does(""),
        ("System.IRuntimeFieldInfo" | "System.IRuntimeMethodInfo", "get_Value") | ("System.RuntimeType+IGenericCacheEntry" | "System.RuntimeType+IGenericCacheEntry`1", _) => answers(""),
        (
            "System.Type" | "System.Reflection.MemberInfo" | "System.Reflection.TypeInfo",
            "GetTypeFromHandle" | "get_Name" | "get_FullName" | "get_Namespace" | "get_AssemblyQualifiedName" | "get_UnderlyingSystemType" | "get_BaseType" | "get_DeclaringType" | "get_TypeHandle" | "get_IsValueType" | "get_IsClass"
            | "get_IsInterface" | "get_IsEnum" | "get_IsArray" | "get_IsPrimitive" | "get_IsAbstract" | "get_IsSealed" | "get_IsPublic" | "get_IsGenericType" | "get_IsGenericTypeDefinition" | "get_IsGenericParameter" | "get_IsPointer"
            | "get_IsByRef" | "get_IsByRefLike" | "get_HasElementType" | "get_MetadataToken" | "GetElementType" | "GetGenericTypeDefinition" | "GetGenericArguments" | "get_GenericTypeArguments" | "GetTypeCode" | "GetEnumUnderlyingType"
            | "GetEnumNames" | "op_Equality" | "op_Inequality" | "Equals" | "GetHashCode" | "ToString" | "get_MemberType" | "get_Assembly" | "get_Module" | "GetInterfaces" | "IsSubclassOf" | "IsAssignableFrom" | "IsAssignableTo"
            | "IsInstanceOfType" | "MakeGenericType" | "MakeArrayType" | "MakeByRefType" | "MakePointerType" | "get_IsConstructedGenericType" | "get_ContainsGenericParameters" | "get_Attributes" | "get_IsNested"
            | "get_IsSZArray" | "GetArrayRank" | "get_IsFunctionPointer" | "get_IsCOMObject" | "get_IsContextful" | "get_IsMarshalByRef" | "get_IsTypeDefinition" | "get_IsVariableBoundArray" | "get_GenericParameterPosition",
        ) => quiet(""),

        // --- whoever looks at the program itself can call anything
        ("System.Activator", "CreateInstance") if takes.is_empty() => answers(""), // `new T()`, see `types_handed_on`
        (
            "System.Activator" | "System.Reflection.Assembly" | "System.Reflection.MethodBase" | "System.Reflection.MethodInfo" | "System.Reflection.ConstructorInfo" | "System.Reflection.FieldInfo" | "System.Reflection.PropertyInfo"
            | "System.Runtime.InteropServices.Marshal" | "System.Runtime.InteropServices.NativeLibrary" | "Microsoft.FSharp.Reflection.FSharpValue" | "Microsoft.FSharp.Reflection.FSharpType" | "System.AppDomain" | "System.Runtime.Loader.AssemblyLoadContext",
            _,
        ) => open_why(&format!("uses reflection or interop ({class}.{method})")),
        ("System.Type", "InvokeMember" | "GetType" | "GetMethod" | "GetMethods" | "GetField" | "GetFields" | "GetProperty" | "GetProperties" | "GetConstructor" | "GetConstructors" | "GetMember" | "GetMembers" | "GetCustomAttributes" | "get_TypeInitializer") | ("System.Delegate", "DynamicInvoke" | "CreateDelegate") => open_why(&format!("uses reflection ({class}.{method})")),
        _ => return None,
    })
}

/// What runs before the first use of these does nothing worth following. Tasks and sources of tokens only get ready what they call later.
fn skips_start(class: &str) -> bool {
    matches!(
        class,
        "System.String" | "System.Object" | "System.Array" | "System.Math" | "System.Char" | "System.Text.Encoding" | "System.Globalization.GlobalizationMode" | "System.Globalization.GlobalizationMode+Settings"
            | "System.Threading.CancellationTokenSource" | "System.Threading.Tasks.Task" | "System.Threading.Tasks.Task`1" | "System.Diagnostics.Activity"
    )
}

/// Nothing but a shape that others fill in: the object itself decides what it does, and whoever has made it is asked for that.
pub fn is_only_a_shape(world: &mut World, one: &Method) -> bool {
    let (Some(class), row) = (world.class_of(&one.of), world.row(one.key)) else { return false };
    let is_delegate = class.base.as_ref().is_some_and(|base| world.is_system(base, &["System.MulticastDelegate"]));
    // `+` and `=` for all kinds of numbers
    let is_number = class.is(flag::INTERFACE) && class.name.rsplit_once('.').is_some_and(|one| one.0 == "System.Numerics");
    class.whose == Whose::System && (is_number || is_delegate && &*row.name == "Invoke" || is_open_virtual(&class.name, &row.name) || is_function_itself(&class.name))
}

/// The classes that all of F#'s functions are below. What the library writes as a function has a class of its own below them, and that one has something in it.
/// Is it a format like `"%d"`, which first gives a function for the values? `failwithf $"{x}"` can give a function as well, but there that's the result.
/// So its function has to lead to its result, and then the two can't be the same type, whatever the type parameters stand for.
fn waits_for_more(world: &mut World, format: &Ty) -> bool {
    let Ty::Named(_, args) = format else { return false };
    let [printer, _, _, result] = &**args else { return false };
    let mut at = printer;
    while world.is_system(format, &["Microsoft.FSharp.Core.PrintfFormat`4"]) && world.is_system(at, &["Microsoft.FSharp.Core.FSharpFunc`2"]) {
        let Ty::Named(_, one) = at else { return false };
        at = &one[1];
        if at == result {
            return true;
        }
    }
    false
}

fn is_function_itself(class: &str) -> bool {
    ["Microsoft.FSharp.Core.FSharpFunc`2", "Microsoft.FSharp.Core.FSharpTypeFunc"].contains(&class) || class.starts_with("Microsoft.FSharp.Core.OptimizedClosures+FSharpFunc`")
}

/// Whoever makes an object is asked for what it does. If that's the library, these are the functions that get called without anybody seeing which.
fn called_as_a_shape(world: &mut World, made: &Ty) -> Vec<Method> {
    let mut found = vec![];
    for one in world.chain(made) {
        let (Some(key), Some(class)) = (world.key(&one), world.class_of(&one)) else { continue };
        let is_async = class.methods.clone().any(|at| world.row((key.0, at)).name.ends_with("MoveNextAsync"));
        for at in class.methods.clone().filter(|_| &*class.name != "System.Object") {
            let (row, method) = (world.row((key.0, at)), Method { key: (key.0, at), of: one.clone(), args: [].into() });
            if class.whose != Whose::System {
                // Of a package, nobody knows who calls what
                let runs = if row.is(flag::VIRTUAL) { world.runs(made, &method) } else { None };
                found.extend(runs.filter(|one| world.row(one.key).address > 0));
                continue;
            }
            let name = row.name.rsplit('.').next().unwrap_or_default();
            // How it's written, compared and sorted needs nothing for anything of the library
            if row.is(flag::VIRTUAL) && row.address > 0 && (is_async && name == "DisposeAsync" || matches!(name, "Invoke" | "Specialize" | "GetEnumerator" | "GetFreshEnumerator" | "MoveNext" | "GenerateNext" | "get_Current" | "Close" | "Dispose" | "ReleaseHandle" | "GetAsyncEnumerator" | "MoveNextAsync")) {
                found.push(world.seen_from(method, made));
            }
        }
    }
    found
}

fn is_open_virtual(class: &str, method: &str) -> bool {
    matches!(
        (class, method),
        ("System.Object", "ToString" | "Equals" | "GetHashCode")
            | ("System.IDisposable", "Dispose")
            | ("System.Collections.IEnumerable" | "System.Collections.Generic.IEnumerable`1", "GetEnumerator")
            | ("System.Collections.IEnumerator" | "System.Collections.Generic.IEnumerator`1", "MoveNext" | "get_Current" | "Reset")
            | ("System.Collections.IComparer" | "System.Collections.Generic.IComparer`1", "Compare")
            | ("System.Collections.IEqualityComparer" | "System.Collections.Generic.IEqualityComparer`1", "Equals" | "GetHashCode")
            | ("System.IComparable" | "System.IComparable`1", "CompareTo")
            | ("System.IEquatable`1", "Equals")
            | ("System.IFormattable", "ToString")
            | ("System.IFormatProvider", "GetFormat")
            | ("System.ICustomFormatter", "Format")
            | ("System.Collections.Generic.IArraySortHelper`1" | "System.Collections.Generic.IArraySortHelper`2", "Sort" | "BinarySearch")
            | ("System.ISpanFormattable" | "System.IUtf8SpanFormattable", "TryFormat")
            | ("System.Runtime.CompilerServices.IAsyncStateMachine", "MoveNext" | "SetStateMachine")
            | ("System.Runtime.InteropServices.SafeHandle", "ReleaseHandle")
            | ("System.Threading.IAsyncLocal", "OnValueChanged")
            | ("System.Threading.IAsyncLocalValueMap", _)
            // What `seq { }` is made of
            | ("Microsoft.FSharp.Core.CompilerServices.GeneratedSequenceBase`1", "GetFreshEnumerator" | "GenerateNext" | "Close" | "get_CheckClose" | "get_LastGenerated")
    )
}

/// Exact classification of native P/Invoke (`ImplMap`) functions in .NET's `libSystem.Native` / `libc`.
fn classify_pinvoke(import: &str) -> Option<Needs> {
    if ["Err", "EvpMd", "EvpSha", "EvpDigest", "Hmac", "GetMaxMdSize", "EnsureOpenSslInitialized"].iter().any(|one| import.strip_prefix("CryptoNative_").is_some_and(|name| name.starts_with(one))) {
        return Some(Needs::NOTHING); // sums of bytes, and what goes wrong with them
    }
    if import.starts_with("NativeRuntimeEventSource_Log") {
        return Some(Needs::NOTHING); // for whoever watches .NET itself
    }
    let name = import.strip_prefix("SystemNative_").unwrap_or(import);
    Some(match name {
        // Objects and types themselves
        "RuntimeTypeHandle_GetRuntimeTypeFromHandleSlow" | "RuntimeTypeHandle_InternalAllocNoChecks" | "TypeHandle_CanCastTo_NoCacheLookup" | "IsInstanceOf_NoCacheLookup" | "ObjectNative_GetHashCodeSlow" | "GCInterface_AllocateNewArray" | "Buffer_MemMove" | "Monitor_Exit_Slowpath" | "Monitor_Enter_Slowpath" | "Monitor_TryEnter_Slowpath" | "Monitor_Pulse" | "Monitor_PulseAll" | "CreateEventExW" | "SetEvent" | "ResetEvent" | "CreateSemaphoreExW" | "ReleaseSemaphore" | "ReleaseMutex" | "CloseHandle" | "ThreadNative_InformThreadNameChange" | "ThreadNative_SetIsBackground" | "ThreadNative_GetIsBackground" | "DebugDebugger_CustomNotification" | "DebugDebugger_Break" | "DebugDebugger_IsManagedDebuggerAttached" | "ThreadNative_GetCurrentThread" | "RuntimeTypeHandle_CreateInstanceForAnotherGenericParameter" | "Buffer_Clear" | "RuntimeFieldHandle_GetRVAFieldInfo" | "ObjectNative_AllocateUninitializedClone" | "DependentHandle_InternalAllocWithGCTransition" | "CanGetHiddenFlag" | "LChflagsCanSetHiddenFlag" | "Delegate_InternalEqualMethodHandles" | "Enum_GetValuesAndNames" => Needs::NOTHING,
        // Clock
        "GetTimestamp" | "GetSystemTimeAsTicks" | "GetBootTimeTicks" | "ClockGetTime" | "clock_gettime" | "gettimeofday" | "time" => need("clock"),
        // Random
        "GetCryptographicallySecureRandomBytes" | "GetNonCryptographicallySecureRandomBytes" | "getrandom" | "getentropy" => need("random"),
        // Environment
        "GetEnv" | "GetEnviron" | "FreeEnviron" | "getenv" => need("environment"),
        "SetEnv" | "UnsetEnv" | "setenv" | "unsetenv" => need("environment") | need("process"),
        // Folder & User & Computer
        "GetCwd" | "getcwd" => need("folder"),
        "ChDir" | "chdir" => need("folder") | need("process"),
        "GetEUid" | "GetEGid" | "GetPwUidR" | "GetPwNamR" | "GetGrGidR" | "GetGrNamR" | "GetGroups" => need("user"),
        "GetHostName" | "GetUnixName" | "GetUnixRelease" | "GetUnixVersion" | "GetSystemCpuCount" | "GetPid" | "SysConf" => need("computer"),
        // Files
        "Open" | "Stat" | "LStat" | "FStat" | "Access" | "Unlink" | "Rename" | "MkDir" | "RmDir" | "OpenDir" | "ReadDir" | "CloseDir"
        | "ReadLink" | "RealPath" | "SymLink" | "Link" | "ChMod" | "FChMod" | "LChOwn" | "FChOwn" | "FTruncate" | "FSync" | "CopyFile"
        | "MMap" | "UTimensat" | "FUTimens" | "FLock" | "INotifyInit" | "INotifyAddWatch" | "INotifyRemoveWatch" | "MkFifo" | "open" | "stat" | "unlink" => need("files"),
        "MksTemps" | "MkdTemp" => need("files random"),
        "GetAllMountPoints" => need("computer"),
        // Network
        "InterfaceNameToIndex" | "Socket" | "Connect" | "Bind" | "Listen" | "Accept" | "Send" | "SendMessage" | "Receive" | "ReceiveMessage" | "Shutdown"
        | "GetSockOpt" | "SetSockOpt" | "GetPeerName" | "GetSockName" | "GetHostEntryForName" | "GetNameInfo" | "GetAddrInfo"
        | "EnumerateInterfaceAddresses" | "socket" | "connect" | "bind" | "listen" | "accept" => need("network"),
        // Programs
        "ForkAndExecProcess" | "WaitPidExitedNoHang" | "WaitIdAnyExitedNoHangNoWait" | "Kill" | "GetSid" | "SetSid" | "SetPGid" => need("programs"),
        // Terminal
        "IsATty" | "GetWindowSize" | "ConfigureTerminalForChildProcess" | "InitializeTerminalAndSignalHandling" | "InitializeConsoleBeforeRead"
        | "UninitializeConsoleAfterRead" | "StdinReady" | "ReadStdin" | "GetControlCharacters" => need("terminal"),
        // Open handles
        "Read" | "Write" | "PRead" | "PWrite" | "PReadV" | "PWriteV" | "LSeek" | "FcntlGetIsNonBlocking" | "FcntlSetIsNonBlocking"
        | "Poll" | "Close" | "Dup" | "Pipe" | "read" | "write" | "close" => need("open"),
        // Waits
        "Monitor_Wait" | "WaitHandle_WaitOneCore" | "WaitHandle_WaitOnePrioritized" | "WaitHandle_WaitMultipleIgnoringSyncContext" | "WaitHandle_SignalAndWait" | "LowLevelMonitor_TimedWait" | "LowLevelMonitor_Wait" | "nanosleep" | "usleep" | "sleep" => need("waits"),
        // Exit
        "Exit" | "Abort" | "exit" | "_exit" | "abort" => need("exit"),
        // Pure memory / math / string / error helpers
        "Malloc" | "Calloc" | "Realloc" | "Free" | "AlignedAlloc" | "AlignedFree" | "StrErrorR" | "FormatMessageW" | "ConvertErrorPlatformToPal"
        | "ConvertErrorPalToPlatform" | "GetErrNo" | "SetErrNo" | "MemSet" | "MemCpy" | "MemMove" | "MUnmap" | "MProtect"
        | "LowLevelMonitor_Create" | "LowLevelMonitor_Destroy" | "LowLevelMonitor_Acquire" | "LowLevelMonitor_Release" | "LowLevelMonitor_Signal_Release"
        | "GetReadOnlyData" | "GetTimestampResolution" | "GCHandle_InternalAllocWithGCTransition" | "CryptoNative_LookupFriendlyNameByOid" | "CryptoNative_OpenSslVersionNumber"
        // How busy it is, for the pool of threads to know how many it wants
        | "GetCpuUtilization" => Needs::NOTHING,
        _ => return None,
    })
}

/// Exact classification of known-pure CLR C++ `InternalCall` methods.
fn classify_internal_call(class: &str, method: &str) -> Option<(Needs, bool)> {
    Some(match (class, method) {
        ("System.Buffer", "Memmove" | "BulkMoveWithWriteBarrier" | "BulkMoveWithWriteBarrierInternal" | "BlockCopy")
        | ("System.Runtime.DependentHandle", _)
        | ("System.String", ".ctor" | "FastAllocateString" | "InternalIsInterned" | "InternalIntern")
        | ("System.Array", "GetCorElementTypeOfElementType" | "GetLowerBound" | "GetUpperBound" | "GetRank" | "InternalCreate")
        | ("System.Object", "MemberwiseClone")
        | ("System.Runtime.CompilerServices.RuntimeHelpers", "TryGetHashCode" | "IsReferenceOrContainsReferences" | "TryEnsureSufficientExecutionStack")
        | ("System.Math" | "System.MathF", _)
        | ("System.Threading.Interlocked", _)
        | ("System.Threading.Volatile", _)
        | ("System.Threading.Monitor", "Enter" | "Exit" | "Exit_FastPath" | "TryEnter_FastPath" | "TryEnter_FastPath_WithTimeout" | "ReliableEnter" | "TryEnter" | "IsEntered")
        | ("System.Runtime.CompilerServices.MethodTable" | "System.Runtime.CompilerServices.TypeHandle" | "System.RuntimeTypeHandle", _)
        | ("System.Runtime.InteropServices.GCHandle", "InternalAlloc" | "InternalFree" | "InternalGet" | "InternalSet" | "InternalCompareExchange")
        | ("System.Environment", "get_ExitCode")
        | ("System.GC", "SuppressFinalizeInternal" | "KeepAlive" | "SuppressFinalize" | "ReRegisterForFinalize") => (Needs::NOTHING, false),
        ("System.Threading.Monitor", "Wait" | "ObjWait") => (need("waits"), false),
        ("System.Threading.Thread", "get_OptimalMaxSpinWaitsPerSpinIteration") => (Needs::NOTHING, false),
        ("System.Threading.Thread", "SleepInternal") => (need("waits"), false),
        ("System.Threading.Thread", "StartInternal") => (need("threads"), true),
        ("System.Threading.Thread", "JoinInternal") => (need("waits"), true),
        _ => return None,
    })
}

/// As people read it: `System.Math.Max`.
pub fn shown_name(name: &str) -> String {
    let Some((class, rest)) = name.split_once("::") else { return name.into() };
    let class = class.split('<').next().unwrap_or(class);
    format!("{}.{}", class.split_once('!').map_or(class, |one| one.1), rest.split(['<', '(']).next().unwrap_or(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_that_nobody_knows_is_open() {
        let mut found = does("files");
        ends_with(&mut found, &crashes());
        assert!(found.open.is_none() && found.needs == need("files") && found.does != Does::Crashes);
        ends_with(&mut found, &Outside { does: Does::Crashes, ..open_why("nobody knows") });
        assert_eq!(found.open.as_deref(), Some("nobody knows"));
        // The first reason stays
        ends_with(&mut found, &Outside { does: Does::Crashes, ..open_why("another one") });
        assert_eq!(found.open.as_deref(), Some("nobody knows"));
    }
}
