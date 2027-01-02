//! .NET makes up a number when a program starts, and the hash of every text begins with it. It lies in two places (`SEEDS`), and from there it gets into the hash
//! of whatever takes a text along: a record with a name in it, a pair, a struct without a hash of its own. So nobody keeps a list of types with such a hash here:
//! the code of .NET, of a package and of the project says it, from the function that runs down to those two places.
//!
//! The other way out is the order in which a collection gives its items if it keeps them by their hashes (`BY_HASH`). `who_asks_for_hashes` in the tests goes
//! through all of .NET's code for both, and `hashes_of_all_types` compares this with what .NET says itself in several runs.

use super::code::op;
use super::here::Here;
use super::meta::{GENERIC_PARAM, METHOD};
use super::shape::Shapes;
use super::world::*;
use crate::core::form::Text;
use rustc_hash::FxHashSet;

const OBJECT: Ty = Ty::Plain(plain::OBJECT);

/// Is it another number in each run?
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Seed {
    No,
    /// Nobody here knows what gets hashed, and there could be a text in it.
    Maybe,
    /// It's the number that an object or a type gets for itself, as soon as somebody asks.
    Itself,
    Yes,
}

/// Where the number lies that .NET makes up.
const SEEDS: [(&str, &str); 2] = [("System.Marvin", "<DefaultSeed>k__BackingField"), ("System.HashCode", "s_seed")];

/// These ask for a hash and keep it to themselves, unless somebody goes through one that's in `BY_HASH`.
const LOOKS_UP: [&str; 6] = [
    "System.Collections.Concurrent.ConcurrentDictionary`2", "System.Collections.Generic.Dictionary`2", "System.Collections.Generic.HashSet`1", "System.Collections.Generic.OrderedDictionary`2", "System.Collections.Hashtable",
    "System.Runtime.CompilerServices.ConditionalWeakTable`2",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Way {
    /// The object's own `GetHashCode()`.
    Own,
    /// By the items: whoever asks gives something along that hashes them, `IStructuralEquatable.GetHashCode(IEqualityComparer)`. That's what F#'s `hash` does.
    Items(By),
}

/// Who hashes the items.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum By {
    FSharp,
    /// `StructuralComparisons`. It asks an array as well, and that one puts everything together with `HashCode`.
    Dotnet,
}

/// What a call wants the hash of.
enum Asks {
    /// The object that it's called on.
    This(Way),
    /// The last thing that it gets.
    Input(Way),
    Types(Vec<Ty>, Way),
    /// The same, but nobody knows whom it asks. In F# that's mostly `HashIdentity.Structural`, but it can also be one that only looks at which object it is.
    Anybody(Vec<Ty>),
}

fn asks(world: &mut World, called: &Method) -> Option<Asks> {
    let (class, row) = (world.class_of(&called.of)?, world.row(called.key));
    let is_system = class.whose == Whose::System;
    if is_system && class.name.starts_with("Microsoft.FSharp.Core.") && row.name.contains("Hash") && !row.name.starts_with("Physical") && !called.args.is_empty() {
        return Some(Asks::Types(called.args.to_vec(), Way::Items(By::FSharp)));
    }
    if row.name.rsplit('.').next() != Some("GetHashCode") || !row.sig.has_this {
        return None;
    }
    let takes = &row.sig.takes;
    match &*class.name {
        "System.Collections.Generic.IEqualityComparer`1" if is_system => Some(Asks::Anybody(args_of(&called.of).to_vec())),
        "System.Collections.Generic.EqualityComparer`1" if is_system => Some(Asks::Types(args_of(&called.of).to_vec(), Way::Own)),
        "System.Collections.IEqualityComparer" if is_system => Some(Asks::Input(Way::Items(By::Dotnet))),
        _ if takes.is_empty() => Some(Asks::This(Way::Own)),
        _ if takes.len() == 1 && world.is_system(&takes[0], &["System.Collections.IEqualityComparer"]) => Some(Asks::This(Way::Items(By::Dotnet))),
        _ => None,
    }
}

/// Is this a function that somebody calls for a number out of a hash, and nothing else?
pub fn is_about_hashes(world: &mut World, called: &Method) -> bool {
    let Some(class) = world.class_of(&called.of) else { return false };
    let name = &world.row(called.key).name;
    name.rsplit('.').next() == Some("GetHashCode") || class.whose == Whose::System && (*class.name == *"System.HashCode" || class.name.starts_with("Microsoft.FSharp.Core.") && name.contains("Hash"))
}

/// Does this call get a hash that's another number in each run? `through`: the type of an object that decides itself what it does. Otherwise it's this very
/// function that runs. `last`: the type of the last thing that it gets, and whether that's of this very class.
pub fn seed_in(shapes: &mut Shapes, called: &Method, through: Option<&Ty>, last: Option<(&Ty, bool)>) -> Seed {
    match (asks(&mut shapes.world, called), through) {
        (Some(Asks::This(way)), Some(ty)) => seed_of(shapes, ty, way, false),
        (Some(Asks::Input(way)), _) => last.map_or(Seed::Maybe, |(ty, is_exact)| seed_of(shapes, ty, way, is_exact)),
        (Some(Asks::Types(all, way)), _) => match last.filter(|one| one.1 && all.len() == 1 && shapes.world.is_a(one.0, &all[0]) == Some(true)) {
            Some((ty, _)) => seed_of(shapes, ty, way, true),
            None => all.iter().map(|one| seed_of(shapes, one, way, false)).max().unwrap_or(Seed::No),
        },
        (Some(Asks::Anybody(all)), _) => all.iter().map(|one| seed_of(shapes, one, Way::Items(By::FSharp), false)).max().unwrap_or(Seed::No).min(Seed::Maybe),
        _ if is_about_hashes(&mut shapes.world, called) => {
            let mut search = Search::new(shapes);
            search.follow(called.clone(), last.map(|one| one.0), Way::Own);
            search.run()
        }
        _ => Seed::No,
    }
}

/// Of an object of this type. `is_exact`: it's one of this very class, and none below it.
pub fn seed_of(shapes: &mut Shapes, ty: &Ty, way: Way, is_exact: bool) -> Seed {
    let asked = (ty.clone(), way, is_exact);
    if let Some(known) = shapes.seeds.get(&asked) {
        return *known;
    }
    let mut search = Search::new(shapes);
    search.objects.push(asked.clone());
    let found = search.run();
    shapes.seeds.insert(asked, found);
    found
}

/// The same for somebody who goes through the code of a package, and of .NET itself: why nobody knows what comes out of this call in the next run. Who has written a
/// package can do anything with a hash, and nobody here follows a number. .NET keeps those to itself, but not every order.
pub fn why_it_varies(shapes: &mut Shapes, here: &Here, at: usize, called: &Method, constrained: Option<&Ty>) -> Option<Text> {
    let world = &mut shapes.world;
    let (own, class) = (world.class_of(&here.method.of)?, world.class_of(&called.of)?);
    let (row, is_called) = (world.row(called.key), matches!(here.code.ops[at].code, op::CALL | op::CALLVIRT | op::NEWOBJ));
    let is_known = |one: &str| BY_HASH.iter().any(|known| one.strip_prefix(known.0).is_some_and(|more| more.is_empty() || more.starts_with('+')));
    // What a call gets, the last thing first
    let this = |world: &mut World| if is_called && row.sig.has_this && *row.name != *".ctor" { here.gets(world, at, row.sig.takes.len()).unwrap_or_default() } else { vec![] };
    if own.whose == Whose::System {
        if class.whose != Whose::System || is_known(&own.name) || KEEPS_ORDER.contains(&&*own.name) || shows_no_order(shapes, called) {
            return None;
        }
        if is_known(&class.name) {
            return order_of(shapes, &called.of);
        }
        // `Seq.concat` goes through something of a type that its caller has chosen
        let chosen: Vec<Ty> = args_of(&here.method.of).iter().chain(&*here.method.args).cloned().collect();
        if !class.is(flag::INTERFACE) || !chosen.iter().any(|one| order_of(shapes, one).is_some()) {
            return None;
        }
        return this(&mut shapes.world).iter().find_map(|one| order_of(shapes, &one.0));
    }
    if is_about_hashes(world, called) && !is_about_hashes(world, &here.method) {
        let mut search = Search::new(shapes);
        search.asked(here, at, called.clone(), constrained.cloned(), None);
        return (search.run() != Seed::No).then(|| "a package asks for a hash there, and that can be another number in each run".into());
    }
    let (is_system, is_code, this) = (class.whose == Whose::System, shapes.is_delegate(&called.of), this(&mut shapes.world));
    if let Some(why) = written_down(shapes, here, at, called).or_else(|| this.iter().find_map(|one| asked_for_text(shapes, called, &one.0))) {
        return Some(why);
    }
    if is_called && let Some(why) = comparer_shows(shapes, here, at, called) {
        return Some(why);
    }
    if is_system && shows_no_order(shapes, called) || is_code && *row.name == *".ctor" {
        let again = is_system && gives_it_again(&mut shapes.world, called);
        return if again { this.iter().find_map(|one| order_of(shapes, &one.0)) } else { None };
    }
    if is_system && let Some(why) = this.iter().map(|one| &one.0).chain([&called.of]).find_map(|one| order_of(shapes, one)).or_else(|| hidden(shapes, &this, Some(&called.of))) {
        return Some(why);
    }
    // What a function of the package does with it, its own code says, as long as that still sees what it is
    let takes = shapes.world.signature(called).takes;
    (0..takes.len()).filter(|_| is_called).find_map(|one| {
        let (on_top, declared) = (takes.len() - 1 - one, &row.sig.takes[one]);
        let what = here.gets(&mut shapes.world, at, on_top)?;
        if is_system && *declared == OBJECT && ASKS_FOR_TEXT.contains(&&*class.name) {
            return what.iter().find_map(|one| order_in_text(shapes, &one.0));
        }
        hidden(shapes, &what, Some(&takes[one]))
    })
}

/// Of an object that they get, these only want the text. Of a collection that's the name of its class.
const ASKS_FOR_TEXT: [&str; 6] = ["System.Console", "System.Convert", "System.IO.TextWriter", "System.Runtime.CompilerServices.DefaultInterpolatedStringHandler", "System.String", "System.Text.StringBuilder"];

/// Whoever gets a `'T` still gets what it is.
pub fn is_chosen(declared: &Ty) -> bool {
    match declared {
        Ty::OfClass(_) | Ty::OfMethod(_) => true,
        Ty::Ref(one) => is_chosen(one),
        _ => false,
    }
}

/// Somebody who writes a package can let such a collection go on as something that doesn't say what it is: `IEnumerable<string> Names() => names;`. Whoever goes
/// through it then can't know, so it's here that its order shows.
pub fn goes_on_as_another(shapes: &mut Shapes, here: &Here, at: usize) -> Option<Text> {
    let place = here.place(&mut shapes.world, at)?;
    let what = here.gets(&mut shapes.world, at, 0)?;
    hidden(shapes, &what, place.as_ref())
}

/// Can nobody see any more that there's an order like this, if he gets one of these as something else?
fn hidden(shapes: &mut Shapes, what: &[(Ty, bool)], as_what: Option<&Ty>) -> Option<Text> {
    let still = as_what.map(parts).unwrap_or_default();
    // `List<ImmutableHashSet<string>>` can also go on as `IEnumerable<IEnumerable<string>>`
    let world = &mut shapes.world;
    let hides_parts = as_what.is_none() || still.iter().skip(1).any(|one| *one == OBJECT || world.class_of(one).is_some_and(|one| one.is(flag::INTERFACE)));
    let found = what.iter().flat_map(|one| parts(&one.0).into_iter().enumerate()).filter(|(deep, one)| (*deep == 0 || hides_parts) && !still.contains(one)).find_map(|(_, one)| order_of(shapes, &one));
    // As an object, anybody may ask it for its text
    found.or_else(|| what.iter().filter(|_| as_what == Some(&OBJECT)).find_map(|one| order_in_text(shapes, &one.0)))
}

/// A type, and then everything that stands in its angle brackets.
fn parts(ty: &Ty) -> Vec<Ty> {
    let (mut all, mut at) = (vec![ty.clone()], 0);
    while at < all.len() && all.len() < 200 {
        let more: Vec<Ty> = match &all[at] {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) => vec![(**one).clone()],
            one => args_of(one).to_vec(),
        };
        all.extend(more);
        at += 1;
    }
    all
}

/// `%A` writes down everything that's in there. Is there something with such an order?
pub fn written_down(shapes: &mut Shapes, here: &Here, at: usize, called: &Method) -> Option<Text> {
    let world = &mut shapes.world;
    if !world.is_system(&called.of, &["Microsoft.FSharp.Core.PrintfFormat`5"]) || is_made_up(world, here.method.key) {
        return None;
    }
    // The text comes first
    let inputs = world.row(called.key).sig.takes.len();
    let texts = inputs.checked_sub(1).and_then(|on_top| here.texts(world, at, on_top));
    let has_all = |one: &String| one.split('%').skip(1).any(|one| one.trim_start_matches(|one: char| !one.is_alphabetic() && one != '%').starts_with('A'));
    let writes_all = texts.is_none_or(|all| all.iter().any(has_all));
    // Everything else only asks for texts
    args_of(&called.of).first().and_then(|one| if writes_all { order_inside(shapes, one) } else { order_in_text(shapes, one) })
}

/// Has the compiler made this up for a record or a union? Whoever asks one of those for its hash or its text finds out there what comes of it, and nobody else does.
pub fn is_made_up(world: &mut World, key: Key) -> bool {
    const FOR_A_TYPE: [&str; 5] = ["CompareTo", "Equals", "GetHashCode", "ToString", "__DebugDisplay"];
    world.row(key).name.rsplit('.').next().is_some_and(|one| FOR_A_TYPE.contains(&one)) && super::library::is_generated(world, key)
}

/// Does this function of .NET ask for a hash that can be another one in each run, and isn't one itself?
#[cfg(test)]
pub fn asks_for_itself(shapes: &mut Shapes, method: &Method) -> bool {
    let world = &mut shapes.world;
    let keeps = |one: &str| LOOKS_UP.iter().any(|known| one.strip_prefix(known).is_some_and(|more| more.is_empty() || more.starts_with('+')));
    if is_about_hashes(world, method) || world.class_of(&method.of).is_none_or(|one| keeps(&one.name)) {
        return false;
    }
    let Some(here) = Here::new(world, method) else { return false };
    let calls = here.calls(world);
    calls.into_iter().any(|(at, called, constrained)| {
        let Some(called) = called.filter(|one| is_about_hashes(&mut shapes.world, one)) else { return false };
        let mut search = Search::new(shapes);
        search.asked(&here, at, called, constrained, None);
        search.run() != Seed::No
    })
}

/// Does this function of .NET only say something to the outside? It gets numbers and texts and gives nothing back, as `Debug.Assert`, `Console.WriteLine` and `printfn`.
fn only_says(world: &mut World, called: &Method) -> bool {
    let sig = world.signature(called);
    let is_nothing = sig.gives == Ty::Plain(plain::VOID) || world.is_system(&sig.gives, &["Microsoft.FSharp.Core.Unit"]);
    let mut is_plain = |one: &Ty| match one {
        Ty::Plain(one) => ![plain::OBJECT, plain::NATIVE, plain::UNSIGNED_NATIVE].contains(one),
        _ => world.is_system(one, &["Microsoft.FSharp.Core.PrintfFormat`4"]),
    };
    is_nothing && !sig.has_this && sig.takes.iter().all(&mut is_plain) && world.class_of(&called.of).is_some_and(|one| one.whose == Whose::System)
}

/// So many functions can one hash lead to. Those of .NET need fewer than a hundred.
const MOST: usize = 2000;

/// What somebody does, or whom he asks for a hash, only if an object is of some class that nobody here knows.
enum Later {
    Runs(Method, Way),
    Asks(Ty, Way),
}

/// Follows one or more hashes through the code, until there's nothing left or one of `SEEDS` comes up.
struct Search<'a> {
    shapes: &'a mut Shapes,
    objects: Vec<(Ty, Way, bool)>,
    /// With the way in which it hashes what it has in it.
    methods: Vec<(Method, Way)>,
    seen: FxHashSet<(Ty, Way, bool)>,
    followed: FxHashSet<(Method, Way)>,
    /// What only runs if it's an object of one class and not of another one. What's found there is never more than a `Maybe`.
    later: Vec<Later>,
    is_sure: bool,
    found: Seed,
    /// What it has looked at, for whoever wants to know why.
    #[cfg(test)]
    trail: Vec<String>,
}

impl Search<'_> {
    fn new(shapes: &mut Shapes) -> Search<'_> {
        Search { shapes, objects: vec![], methods: vec![], seen: FxHashSet::default(), followed: FxHashSet::default(), later: vec![], is_sure: true, found: Seed::No, #[cfg(test)] trail: vec![] }
    }

    fn is(&mut self, one: Seed) {
        #[cfg(test)]
        if std::env::var("WHY").is_ok() {
            let last: Vec<String> = self.trail.iter().rev().take(6).cloned().collect();
            eprintln!("{one:?}: {}", last.join(" <- "));
        }
        self.found = self.found.max(if self.is_sure { one } else { one.min(Seed::Maybe) });
    }

    fn run(mut self) -> Seed {
        while self.found != if self.is_sure { Seed::Yes } else { Seed::Maybe } {
            if self.followed.len() > MOST {
                self.is(Seed::Maybe);
                break;
            }
            if let Some(one) = self.objects.pop() {
                if self.seen.insert(one.clone()) {
                    self.object(&one.0, one.1, one.2);
                }
            } else if let Some(one) = self.methods.pop() {
                if self.followed.insert(one.clone()) {
                    self.method(&one.0, one.1);
                }
            } else if !self.later.is_empty() && self.found < Seed::Itself {
                self.is_sure = false;
                for one in std::mem::take(&mut self.later) {
                    match one {
                        Later::Runs(one, way) => self.follow(one, None, way),
                        Later::Asks(ty, way) => self.objects.push((ty, way, false)),
                    }
                }
            } else {
                break;
            }
        }
        self.found
    }

    fn object(&mut self, ty: &Ty, way: Way, is_exact: bool) {
        #[cfg(test)]
        {
            let name = self.shapes.world.shown(ty);
            self.trail.push(format!("{name} ({way:?}, {is_exact})"));
        }
        match ty {
            _ if depth(ty) > 8 || has_open(ty) => self.is(Seed::Maybe),
            Ty::Plain(plain::STRING) => self.is(Seed::Yes),
            Ty::Plain(plain::OBJECT) if !is_exact => self.is(Seed::Maybe),
            Ty::List(one) | Ty::Grid(one, _) if way == Way::Items(By::FSharp) => self.objects.push(((**one).clone(), way, false)),
            Ty::List(_) | Ty::Grid(..) if way != Way::Own => self.is(Seed::Yes),
            Ty::Plain(plain::OBJECT) | Ty::List(_) | Ty::Grid(..) => self.is(Seed::Itself),
            Ty::Plain(_) => {}
            Ty::Ref(one) => self.objects.push(((**one).clone(), way, is_exact)),
            // As an object, it's only what lies in there
            Ty::Named(..) if self.shapes.world.is_system(ty, &["System.Nullable`1"]) => self.objects.extend(args_of(ty).iter().map(|one| (one.clone(), way, is_exact))),
            Ty::Named(..) => {
                let all = self.classes(ty, is_exact);
                let all: Option<FxHashSet<Method>> = all.iter().map(|one| self.way_of(one, way)).collect();
                match all {
                    Some(all) if all.len() > 1 => self.later.extend(all.into_iter().map(|one| Later::Runs(one, way))),
                    Some(all) => all.into_iter().for_each(|one| self.follow(one, None, way)),
                    None => self.is(Seed::Maybe),
                }
            }
            _ => self.is(Seed::Maybe),
        }
    }

    /// What an object of this type can be. Nobody knows who has such an interface, unless nobody else can write one.
    fn classes(&mut self, ty: &Ty, is_exact: bool) -> Vec<Ty> {
        // Every type that somebody gets is one of these, unless he makes some himself
        if self.shapes.world.is_system(ty, &["System.Type"]) && let Some(key) = self.shapes.world.find("System.Private.CoreLib", "System.RuntimeType") {
            return vec![self.shapes.world.itself(key)];
        }
        let class = self.shapes.world.class_of(ty);
        if is_exact || class.as_ref().is_some_and(|one| one.is_struct || one.is(flag::SEALED)) {
            return vec![ty.clone()];
        }
        if let Some(all) = self.shapes.all_of(ty) {
            return all;
        }
        if class.as_ref().is_none_or(|one| one.is(flag::INTERFACE)) {
            self.is(Seed::Maybe);
            return vec![];
        }
        let mut all = self.shapes.below(ty);
        all.retain(|one| one != ty);
        let world = &mut self.shapes.world;
        if let Some(key) = world.key(ty) && class.is_some_and(|one| one.whose == Whose::System) {
            let under: Vec<Ty> = world.under(key).into_iter().map(|one| world.itself(one)).collect();
            all.extend(under.into_iter().filter(|one| world.is_a(one, ty) != Some(false)));
        }
        all.push(ty.clone());
        all.retain(|one| !world.class_of(one).is_some_and(|one| one.is(flag::ABSTRACT)));
        all
    }

    /// The function that runs if somebody asks an object of this class for its hash.
    fn way_of(&mut self, ty: &Ty, way: Way) -> Option<Method> {
        let world = &mut self.shapes.world;
        let mut named = |class: &str| {
            let key = world.find("System.Private.CoreLib", class)?;
            let at = *world.named_methods(key, "GetHashCode").first()?;
            Some(Method { key: (key.0, at), of: world.itself(key), args: [].into() })
        };
        let (own, items) = (named("System.Object")?, named("System.Collections.IStructuralEquatable")?);
        let wanted = if way != Way::Own && world.faces(ty).contains(&items.of) { items } else { own };
        world.runs(ty, &wanted)
    }

    /// Goes on into a function. Of one that stands for several, only its inputs are known. `last`: the type of the last thing that it gets.
    fn follow(&mut self, one: Method, last: Option<&Ty>, way: Way) {
        let world = &mut self.shapes.world;
        let (Some(class), row) = (world.class_of(&one.of), world.row(one.key)) else { return };
        if class.whose == Whose::System && LOOKS_UP.iter().any(|known| class.name.strip_prefix(known).is_some_and(|more| more.is_empty() || more.starts_with('+'))) {
            return;
        }
        // Which type it is, and which object it's bound to. Only the address of a function from outside goes through `HashCode`
        if world.is_system(&one.of, &["System.MulticastDelegate"]) {
            return if is_about_hashes(world, &one) { self.is(Seed::Itself) };
        }
        if world.is_system(&one.of, &["System.Runtime.CompilerServices.RuntimeHelpers"]) && matches!(&*row.name, "GetHashCode" | "TryGetHashCode") {
            return self.is(Seed::Itself);
        }
        if !row.is(flag::METHOD_ABSTRACT) {
            return self.methods.push((one, way));
        }
        let sig = world.signature(&one);
        if is_about_hashes(world, &one) {
            let ty = last.cloned().or_else(|| sig.takes.last().cloned()).unwrap_or(OBJECT);
            self.objects.push((ty, Way::Own, false));
        } else if class.whose != Whose::System && matches!(sig.gives, Ty::Plain(one) if one != plain::VOID && one != plain::BOOL) {
            self.is(Seed::Maybe);
        }
    }

    fn method(&mut self, one: &Method, way: Way) {
        #[cfg(test)]
        {
            let name = self.shapes.world.symbol(one);
            self.trail.push(format!("{name} ({way:?})"));
        }
        let world = &mut self.shapes.world;
        let Some(here) = Here::new(world, one) else {
            // What .NET has inside doesn't know that number
            let is_system = world.class_of(&one.of).is_some_and(|one| one.whose == Whose::System);
            return if !is_system { self.is(Seed::Maybe) };
        };
        let is_hash = is_about_hashes(world, one);
        for step in &here.code.ops {
            let world = &mut self.shapes.world;
            if !matches!(step.code, op::LDSFLD | op::LDSFLDA | op::LDFLD) {
                continue;
            }
            let Member::Field(of, at) = world.member(&here.env, step.arg as u32) else { continue };
            let Some(class) = world.class_of(&of) else { continue };
            let Some(field) = class.fields.get(at) else { continue };
            if class.whose == Whose::System && SEEDS.iter().any(|one| (one.0, one.1) == (&*class.name, &*field.name)) {
                return self.is(Seed::Yes);
            }
            // The number may have been put there when the object was made
            if is_hash && step.code == op::LDFLD && matches!(field.ty, Ty::Plain(one) if one != plain::STRING && one != plain::OBJECT) {
                self.put_there(&of, at, way);
            }
        }
        for (at, called, constrained) in here.calls(&mut self.shapes.world) {
            match called {
                Some(called) => self.asked(&here, at, called, constrained, Some(way)),
                None => self.is(Seed::Maybe),
            }
        }
    }

    /// One call, somewhere in the code. `goes_on`: also into whoever gets called there for something else. Whoever hashes the items there does it in this way.
    fn asked(&mut self, here: &Here, at: usize, called: Method, constrained: Option<Ty>, goes_on: Option<Way>) {
        let world = &mut self.shapes.world;
        // `base.GetHashCode()`: the function that stands there, and not the object's own
        let is_this_very = here.code.ops[at].code != op::CALLVIRT && constrained.is_none();
        let way = goes_on.unwrap_or(Way::Own);
        match asks(world, &called) {
            Some(Asks::This(asked)) => {
                let inputs = world.row(called.key).sig.takes.len();
                // `((IStructuralEquatable)this).GetHashCode(EqualityComparer<object>.Default)`: each item in its own way
                let by = if inputs == 0 { asked } else {
                    match here.gets(world, at, 0) {
                        Some(all) if all.iter().all(|one| world.is_system(&one.0, &["System.Collections.Generic.EqualityComparer`1"])) => Way::Own,
                        _ if way != Way::Own => way,
                        _ => asked,
                    }
                };
                if is_this_very {
                    return self.follow(called, None, by);
                }
                let found = constrained.map(|one| vec![(one, false)]).or_else(|| here.gets(world, at, inputs)).unwrap_or_else(|| vec![(OBJECT, false)]);
                self.objects.extend(found.into_iter().map(|(ty, is_exact)| if ty != OBJECT || is_exact { (ty, by, is_exact) } else { (called.of.clone(), by, false) }));
            }
            Some(Asks::Input(asked)) => {
                let found = here.gets(world, at, 0).unwrap_or_else(|| vec![(OBJECT, false)]);
                self.objects.extend(found.into_iter().map(|(ty, is_exact)| (ty, if goes_on.is_some() { way } else { asked }, is_exact)));
            }
            Some(Asks::Types(all, way)) => self.objects.extend(all.into_iter().map(|one| (one, way, false))),
            Some(Asks::Anybody(all)) => self.later.extend(all.into_iter().map(|one| Later::Asks(one, Way::Items(By::FSharp)))),
            _ if goes_on.is_none() && !is_about_hashes(world, &called) || only_says(world, &called) => {}
            _ if is_this_very || !world.row(called.key).is(flag::VIRTUAL) => self.follow(called, None, way),
            _ => {
                let of = constrained.unwrap_or_else(|| called.of.clone());
                let is_system = world.class_of(&of).is_none_or(|one| one.whose == Whose::System);
                let mut all = if is_system { vec![] } else { self.shapes.below(&of) };
                all.push(of);
                let mut runs: Vec<Method> = all.iter().filter_map(|one| self.shapes.world.runs(one, &called)).collect();
                if runs.is_empty() {
                    runs.push(called);
                }
                runs.into_iter().for_each(|one| self.follow(one, None, way));
            }
        }
    }

    /// The hashes that somebody puts into this field.
    fn put_there(&mut self, of: &Ty, field: usize, way: Way) {
        let world = &mut self.shapes.world;
        let Some((key, class)) = world.key(of).zip(world.class_of(of)) else { return };
        for at in class.methods.clone() {
            let world = &mut self.shapes.world;
            let one = Method { of: of.clone(), ..world.whole((key.0, at)) };
            let Some(here) = Here::new(world, &one) else { continue };
            let puts = here.code.ops.iter().any(|step| step.code == op::STFLD && matches!(world.member(&here.env, step.arg as u32), Member::Field(two, other) if other == field && world.key(&two) == Some(key)));
            if !puts || !self.followed.insert((one, way)) {
                continue;
            }
            for (at, called, constrained) in here.calls(&mut self.shapes.world) {
                let Some(called) = called else { continue };
                // A function that only gives a number may have made that one
                let is_number = matches!(self.shapes.world.signature(&called).gives, Ty::Plain(one) if ![plain::VOID, plain::BOOL, plain::STRING, plain::OBJECT].contains(&one));
                self.asked(&here, at, called, constrained, is_number.then_some(way));
            }
        }
    }
}

/// How a collection that keeps its items by their hashes finds the place for one.
#[derive(Clone, Copy, PartialEq)]
enum Kept {
    /// By the hash of its first type.
    First,
    /// The same, but for texts it has a hash of its own, and that's the same in each run.
    FirstButTexts,
    /// By the hash of any object that somebody puts in there.
    Objects,
    /// How many places there are depends on the processors of the machine.
    Processors,
}

/// The collections of .NET whose order comes from the hashes. All others have an order of their own, whatever they ask for.
const BY_HASH: [(&str, Kept); 11] = [
    ("System.Collections.Concurrent.ConcurrentDictionary`2", Kept::Processors), ("System.Collections.DictionaryBase", Kept::Objects), ("System.Collections.Frozen.FrozenDictionary`2", Kept::FirstButTexts),
    ("System.Collections.Frozen.FrozenSet`1", Kept::FirstButTexts), ("System.Collections.Hashtable", Kept::Objects), ("System.Collections.Immutable.ImmutableDictionary`2", Kept::First),
    ("System.Collections.Immutable.ImmutableDictionary`2+Builder", Kept::First), ("System.Collections.Immutable.ImmutableHashSet`1", Kept::First), ("System.Collections.Immutable.ImmutableHashSet`1+Builder", Kept::First),
    ("System.Collections.Specialized.HybridDictionary", Kept::Objects), ("System.Collections.Specialized.StringDictionary", Kept::Objects),
];

/// Classes of .NET that go through one of them, and nobody gets to see in which order: a copy is a hashtable again, and each group of a regex goes where its number
/// says.
const KEEPS_ORDER: [&str; 2] = ["System.Data.PropertyCollection", "System.Text.RegularExpressions.Regex"];

/// What somebody can do with one of them and not find out its order. Everything else shows it.
const SHOWS_NO_ORDER: [&str; 64] = [
    ".ctor", "Add", "AddOrUpdate", "AddRange", "Clear", "Clone", "Contains", "ContainsKey", "ContainsValue", "Equals", "Except", "ExceptWith", "Finalize", "GetAlternateLookup", "GetHashCode", "GetOrAdd", "GetType",
    "GetValueOrDefault", "GetValueRefOrNullRef", "Intersect", "IntersectWith", "IsProperSubsetOf", "IsProperSupersetOf", "IsSubsetOf", "IsSupersetOf", "MemberwiseClone", "Overlaps", "ReferenceEquals", "Remove", "RemoveRange",
    "SetEquals", "SetItem", "SetItems", "SymmetricExcept", "SymmetricExceptWith", "Synchronized", "ToBuilder", "ToImmutable", "ToString", "TryAdd", "TryGetAlternateLookup", "TryGetKey", "TryGetValue", "TryRemove", "TryUpdate",
    "Union", "UnionWith", "WithComparer", "WithComparers", "get_Comparer", "get_Count", "get_Empty", "get_IsEmpty", "get_IsFixedSize", "get_IsReadOnly", "get_IsSynchronized", "get_Item", "get_KeyComparer", "get_SyncRoot",
    "get_ValueComparer", "set_Item", "set_KeyComparer", "set_ValueComparer", "Create",
];

/// Why nobody knows in which order somebody gets to see what's in there. Nothing, if it's always the same.
pub fn order_of(shapes: &mut Shapes, ty: &Ty) -> Option<Text> {
    if !matches!(ty, Ty::Named(..)) {
        return None;
    }
    if let Some(known) = shapes.orders.get(ty) {
        return known.clone();
    }
    let mut found = None;
    for one in shapes.world.chain(ty) {
        let Some(class) = shapes.world.class_of(&one).filter(|one| one.whose == Whose::System) else { continue };
        let Some((_, kept)) = BY_HASH.iter().find(|known| *known.0 == *class.name) else { continue };
        let name = short(&class.name);
        let first = args_of(&one).first().cloned().unwrap_or(OBJECT);
        found = match kept {
            Kept::Processors => Some(format!("goes through a `{name}`, and how many processors a machine has decides what comes first there").into()),
            Kept::FirstButTexts if first == Ty::Plain(plain::STRING) => None,
            Kept::First | Kept::FirstButTexts if seed_of(shapes, &first, Way::Own, false) == Seed::No => None,
            _ => Some(format!("goes through a `{name}`, and in there it can be another one in each run that comes first").into()),
        };
        break;
    }
    shapes.orders.insert(ty.clone(), found.clone());
    found
}

/// Does nobody who calls this find out in which order the items lie that it's handed, or that it's called on? If it sorts them, it's always the same one.
pub fn shows_no_order(shapes: &mut Shapes, called: &Method) -> bool {
    let world = &mut shapes.world;
    let Some(class) = world.class_of(&called.of).filter(|one| one.whose == Whose::System) else { return false };
    let (row, class_name) = (world.row(called.key), &*class.name);
    let (name, takes) = (row.name.rsplit('.').next().unwrap_or_default(), row.sig.takes.len());
    // Of two that count as the same when somebody sorts them, the one that comes first stays first, or it's the only one that stays
    let mut sorts = |by| called.args.first().is_some_and(|one| is_told_apart(shapes, one, by));
    let is_by_hash = BY_HASH.iter().any(|known| *known.0 == *class_name);
    match class_name {
        // What they make has an order of that kind again, and whoever goes through it gets told then
        "System.Collections.Immutable.ImmutableDictionary" | "System.Collections.Immutable.ImmutableHashSet" | "System.Collections.Frozen.FrozenDictionary" | "System.Collections.Frozen.FrozenSet" => true,
        "System.Object" | "System.Threading.Monitor" | "System.GC" | "System.ArgumentNullException" => true,
        "System.Collections.Immutable.ImmutableSortedSet" => sorts(By::Dotnet),
        "Microsoft.FSharp.Collections.SetModule" => sorts(By::FSharp),
        "System.Linq.Enumerable" => matches!((name, takes), ("Any" | "Count" | "LongCount", 1) | ("Contains" | "TryGetNonEnumeratedCount", 2)) || matches!((name, takes), ("Order" | "OrderDescending", 1)) && sorts(By::Dotnet),
        "Microsoft.FSharp.Collections.SeqModule" => matches!(name, "Length" | "IsEmpty" | "Contains") || matches!(name, "Sort" | "SortDescending") && sorts(By::FSharp),
        _ => is_by_hash && *row.name == *".ctor" || (is_by_hash || class.is(flag::INTERFACE)) && SHOWS_NO_ORDER.contains(&name),
    }
}

/// Does whoever sorts by these never take two different ones for the same? .NET compares texts as a language does, and there `é` can be one sign or two. And whoever writes a comparison
/// himself may only look at a key.
fn is_told_apart(shapes: &mut Shapes, ty: &Ty, by: By) -> bool {
    const PLAIN: [&str; 7] = ["System.Guid", "System.TimeSpan", "System.DateOnly", "System.TimeOnly", "System.Int128", "System.UInt128", "System.Numerics.BigInteger"];
    const OF_PARTS: [&str; 5] = ["Microsoft.FSharp.Core.FSharpOption`1", "Microsoft.FSharp.Core.FSharpValueOption`1", "Microsoft.FSharp.Collections.FSharpList`1", "Microsoft.FSharp.Collections.FSharpSet`1", "Microsoft.FSharp.Collections.FSharpMap`2"];
    let (mut todo, mut seen) = (vec![ty.clone()], FxHashSet::default());
    while let Some(ty) = todo.pop() {
        if seen.len() > 200 {
            return false;
        }
        if !seen.insert(ty.clone()) {
            continue;
        }
        match &ty {
            Ty::Plain(plain::STRING) if by == By::Dotnet => return false,
            // `0.0` and `-0.0` are the same there, and so are `1.0m` and `1.00m`, or two dates of which only one is in UTC
            Ty::Plain(0x0C | 0x0D) => return false,
            Ty::Plain(one) if *one != plain::OBJECT => {}
            Ty::Named(_, args) => {
                let Some(class) = shapes.world.class_of(&ty) else { return false };
                if class.is_enum || PLAIN.contains(&&*class.name) {
                    continue;
                }
                if class.whose == Whose::System {
                    let is_pair = class.name.starts_with("System.Tuple`") || class.name.starts_with("System.ValueTuple`");
                    if !(is_pair || by == By::FSharp && OF_PARTS.contains(&&*class.name)) {
                        return false;
                    }
                    todo.extend(args.iter().cloned());
                    continue;
                }
                // What the compiler has made up for a record or a union goes through all that's in there, with the comparer that it gets
                let Some(key) = shapes.world.key(&ty) else { return false };
                let all = shapes.world.named_methods(key, "CompareTo");
                if by == By::Dotnet || all.is_empty() || !all.iter().all(|one| super::library::is_generated(&mut shapes.world, (key.0, *one))) {
                    return false;
                }
                todo.extend(shapes.cases(&ty).into_iter().flatten().filter_map(|one| one.2));
                let Some(laid) = shapes.laid(&ty) else { return false };
                // Whoever changes one of two that are the same finds out which one it was. That goes for arrays as well
                if laid.fields.iter().any(|one| !one.is_fixed) {
                    return false;
                }
                todo.extend(laid.fields.iter().map(|one| one.ty.clone()));
            }
            _ => return false,
        }
    }
    true
}

/// What somebody knows about a comparer.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Comparer {
    /// None at all, or one that takes nothing for the same that isn't.
    Finest,
    /// It gives the same number for a text in each run, or doesn't make one of its own.
    Steady,
    Any,
}

fn comparer(world: &mut World, here: &Here, at: usize, on_top: usize) -> Comparer {
    let Some(all) = here.made_by(world, at, on_top) else { return Comparer::Any };
    let of = |world: &mut World, one: usize| match here.code.ops[one].code {
        NULL => Comparer::Finest,
        op::CALL => {
            let Member::Method(one) = world.member(&here.env, here.code.ops[one].arg as u32) else { return Comparer::Any };
            let (row, class) = (world.row(one.key), world.class_of(&one.of).filter(|one| one.whose == Whose::System));
            match (class.as_ref().map_or("", |one| &*one.name), &*row.name) {
                ("System.StringComparer", "get_Ordinal") | ("System.Collections.Generic.EqualityComparer`1" | "System.Collections.Generic.Comparer`1", "get_Default") => Comparer::Finest,
                ("System.StringComparer", "get_OrdinalIgnoreCase") => Comparer::Steady,
                _ => Comparer::Any,
            }
        }
        _ => Comparer::Any,
    };
    all.into_iter().map(|one| of(world, one)).max().unwrap_or(Comparer::Any)
}
/// `ldnull`.
const NULL: u16 = 0x14;

/// Somebody hands a comparer along. Where two things count as the same for it, it's the order in which they come that says which one stays. And what it says about a hash can be another number
/// in each run, which the type of a collection doesn't show.
pub fn comparer_shows(shapes: &mut Shapes, here: &Here, at: usize, called: &Method) -> Option<Text> {
    const COMPARERS: [&str; 5] = ["System.Collections.Generic.IEqualityComparer`1", "System.Collections.IEqualityComparer", "System.Collections.Generic.IComparer`1", "System.Collections.IComparer", "System.StringComparer"];
    let world = &mut shapes.world;
    world.class_of(&called.of).filter(|one| one.whose == Whose::System)?;
    // What F# writes for each record hands its comparer along to compare the whole collection, and nobody sees an order by that
    if world.class_of(&called.of)?.name.starts_with("Microsoft.FSharp.Core.LanguagePrimitives") {
        return None;
    }
    let (sig, is_new) = (world.signature(called), here.code.ops[at].code == op::NEWOBJ);
    let many = sig.takes.len();
    let places: Vec<usize> = (0..many).filter(|one| world.is_system(&sig.takes[*one], &COMPARERS)).map(|one| many - 1 - one).collect();
    if places.is_empty() {
        return None;
    }
    let how = places.iter().map(|one| comparer(world, here, at, *one)).max()?;
    let given: Vec<Ty> = (0..many + (sig.has_this && !is_new) as usize).filter(|one| !places.contains(one)).flat_map(|one| here.gets(world, at, one).unwrap_or_default()).map(|one| one.0).collect();
    if how > Comparer::Finest && let Some(why) = given.iter().find_map(|one| order_of(shapes, one)) {
        return Some(why);
    }
    let made = if is_new { called.of.clone() } else { sig.gives };
    let name = shapes.world.chain(&made).iter().find_map(|one| Some(shapes.world.class_of(one)?.name.to_string()).filter(|one| BY_HASH.iter().any(|known| known.0 == one)))?;
    (how == Comparer::Any).then(|| format!("makes a `{}` with a comparer of its own, and that can find another order in each run", short(&name)).into())
}

/// `FrozenSet` of `System.Collections.Frozen.FrozenSet`1`.
fn short(name: &str) -> &str {
    name.split('+').next().and_then(|one| one.rsplit('.').next()).and_then(|one| one.split('`').next()).unwrap_or_default()
}

/// Does this give the same collection again, or a copy, as something that doesn't say what it is? `Hashtable.Clone` does.
pub fn gives_it_again(world: &mut World, called: &Method) -> bool {
    let row = world.row(called.key);
    row.sig.has_this && row.sig.gives == OBJECT && matches!(row.name.rsplit('.').next(), Some("Clone" | "MemberwiseClone" | "get_SyncRoot"))
}

/// What somebody gets who takes one thing for another, if that can have such a collection in it and doesn't say so any more: `[ set ] :> obj` and `sets :> seq<seq<string>>`.
pub fn hides_inside(shapes: &mut Shapes, from: &Ty, to: &Ty) -> Option<Text> {
    // Nobody goes through one of these, and whoever takes it back for what it was says so
    const QUIET: [&str; 9] = ["System.IDisposable", "System.IAsyncDisposable", "System.Threading.Tasks.Task", "System.IAsyncResult", "System.Delegate", "System.MulticastDelegate", "System.IComparable", "System.IFormattable", "System.ValueType"];
    if from == to || is_chosen(to) || matches!(to, Ty::Ref(_) | Ty::Pointer(_)) || shapes.world.is_system(to, &QUIET) {
        return None;
    }
    let inside: Vec<Ty> = parts(from).into_iter().skip(1).collect();
    if inside.is_empty() {
        return None;
    }
    let still = parts(to);
    let world = &mut shapes.world;
    let hides = still.len() == 1 || still.iter().skip(1).any(|one| *one == OBJECT || world.class_of(one).is_some_and(|one| one.is(flag::INTERFACE)));
    inside.iter().filter(|one| hides && !still.contains(one)).find_map(|one| order_of(shapes, one))
}

/// Can this function go through what a list has in it, because it says so about one of its types? `Seq.collect (fun one -> one.Names) all` never gets handed the
/// names themselves, but it asks for something that somebody can go through.
pub fn goes_through(world: &mut World, called: &Method, at: usize) -> bool {
    let image = world.all[called.key.0 as usize].clone();
    let env = world.env(called);
    let own = image.image.find(GENERIC_PARAM, 2, METHOD << 24 | called.key.1).find(|row| image.image.cell(GENERIC_PARAM, *row, 0) as usize == at);
    let all: Vec<u32> = own.into_iter().flat_map(|own| image.image.find(0x2C, 0, own)).map(|row| image.image.cell(0x2C, row, 1)).collect();
    all.into_iter().any(|one| {
        let ty = world.ty(&env, one);
        world.faces(&ty).iter().chain([&ty]).any(|one| world.is_system(one, &["System.Collections.IEnumerable"]))
    })
}

/// Does its text say what's in it, and nobody has written that? The compiler makes such a `ToString` for records and unions, with a `%A`.
fn tells_all(shapes: &mut Shapes, ty: &Ty) -> bool {
    let world = &mut shapes.world;
    let Some(key) = world.find("System.Private.CoreLib", "System.Object") else { return false };
    let Some(at) = world.named_methods(key, "ToString").first().copied() else { return false };
    let asked = Method { key: (key.0, at), of: world.itself(key), args: [].into() };
    let Some(here) = world.runs(ty, &asked).and_then(|one| Here::new(world, &one)) else { return false };
    here.code.ops.iter().any(|one| one.code == op::NEWOBJ && matches!(world.member(&here.env, one.arg as u32), Member::Method(made) if world.is_system(&made.of, &["Microsoft.FSharp.Core.PrintfFormat`5"])))
}

/// Is there an order like that in the text of one of these? A pair or a list asks what's in it for its text, and a text that somebody has written says so itself.
pub fn order_in_text(shapes: &mut Shapes, ty: &Ty) -> Option<Text> {
    if let Some(known) = shapes.texts.get(ty) {
        return known.clone();
    }
    shapes.texts.insert(ty.clone(), None);
    let found = match ty {
        Ty::Ref(one) => order_in_text(shapes, one),
        Ty::Named(..) if tells_all(shapes, ty) => order_inside(shapes, ty),
        Ty::Named(_, args) if shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System) => args.iter().find_map(|one| order_in_text(shapes, one)),
        _ => None,
    };
    shapes.texts.insert(ty.clone(), found.clone());
    found
}

/// Does this call want the text of something of this type, and that shows an order?
pub fn asked_for_text(shapes: &mut Shapes, called: &Method, given: &Ty) -> Option<Text> {
    let world = &mut shapes.world;
    let asks = *world.row(called.key).name == *"ToString" || world.is_system(&called.of, &ASKS_FOR_TEXT);
    if asks { order_in_text(shapes, given) } else { None }
}

/// The same for somebody who writes down all that's in an object, as `%A` does: is there one of them anywhere in it?
pub fn order_inside(shapes: &mut Shapes, ty: &Ty) -> Option<Text> {
    let (mut todo, mut seen) = (vec![ty.clone()], FxHashSet::default());
    while let Some(ty) = todo.pop() {
        if depth(&ty) > 8 || seen.len() > 200 || !seen.insert(ty.clone()) {
            continue;
        }
        if let Some(why) = order_of(shapes, &ty) {
            return Some(why);
        }
        match &ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) => todo.push((**one).clone()),
            Ty::Named(_, args) => {
                todo.extend(args.iter().cloned());
                if shapes.world.class_of(&ty).is_some_and(|one| one.whose != Whose::System) {
                    todo.extend(shapes.cases(&ty).into_iter().flatten().filter_map(|one| one.2));
                    todo.extend(shapes.laid(&ty).iter().flat_map(|one| one.fields.iter().map(|one| one.ty.clone())));
                }
            }
            _ => {}
        }
    }
    None
}
