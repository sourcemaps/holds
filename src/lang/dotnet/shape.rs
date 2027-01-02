//! Where everything lies in memory, and what the core gets to know about the types of inputs and answers.
//!
//! An object begins with the address of the table of its methods and the number of its class, and then come its fields. Arrays and texts have the
//! address of what's in them there, and how much it is. Structs have nothing but their fields.

use super::hooks::{Hook, Unknown, Words};
use super::code::op;
use super::meta::{ASSEMBLY, CONSTANT, FIELD, MEMBER_REF, METHOD, TYPE_DEF};
use super::world::*;
use crate::core::form::*;
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::hash::Hasher;
use std::sync::Arc;

pub const NUMBER: u64 = 8;
pub const FIELDS: u64 = 16;
/// In arrays and texts. A delegate has the object that it's for there, and its function.
pub const ADDRESS: u64 = 16;
pub const COUNT: u64 = 24;
pub const HEAD: u64 = 32;

pub struct Slot {
    /// The class that has it, and its place among the fields of that class.
    pub of: (Key, usize),
    pub at: u64,
    pub name: Text,
    pub ty: Ty,
    pub is_fixed: bool,
}

/// The fields of an object or a struct, with those of the classes below it.
#[derive(Default)]
pub struct Laid {
    pub size: u64,
    pub fields: Vec<Slot>,
}

pub struct Shapes {
    /// Inputs of these types show which methods they have.
    pub has_table: Vec<Ty>,
    pub world: World,
    pub laid: FxHashMap<Ty, Option<Arc<Laid>>>,
    /// Those that wait for what lies in them.
    laying: Vec<Ty>,
    /// The class behind each number. `true`: it's one that somebody else has written right below this one.
    numbers: FxHashMap<u32, (Ty, bool)>,
    /// Fields of the project that somebody writes into after their object was made.
    pub changed: FxHashSet<(Key, usize)>,
    /// The classes of the project.
    pub own: Vec<Key>,
    /// See `scan_closed_holders`.
    pub closed_holders: Vec<&'static str>,
    /// It's a program, so nobody else uses what's public in it.
    pub is_closed: bool,
    /// Something in the project works with addresses that .NET doesn't look after, so that anything can happen there.
    pub is_wild: bool,
    /// The project reads static fields by reflection, and gets to those that are `private` as well: whatever they lead to can be another one then.
    pub reads_fields: bool,
    /// It writes fields by reflection, those of any object, and also those that nothing else ever changes.
    pub writes_fields: bool,
    /// The project says `| null` behind the names of these types, so there it can be null. `*`: that could be any type.
    pub nullable: FxHashSet<String>,
    /// Which functions hand something from outside to which one of the library, and what of `CLOSED` that is. See `outsiders::finished_for`.
    pub finished_calls: Vec<(Key, Text, u8)>,
    finished: FxHashMap<Ty, u8>,
    /// See `made.rs`.
    pub(super) made: FxHashMap<Key, Arc<super::made::Made>>,
    pub(super) insides: FxHashMap<Key, super::made::Inside>,
    pub(super) finalized: Option<FxHashSet<Key>>,
    /// See `hash.rs`.
    pub(super) seeds: FxHashMap<(Ty, super::hash::Way, bool), super::hash::Seed>,
    pub(super) orders: FxHashMap<Ty, Option<Text>>,
    /// The same for `order_in_text`.
    pub(super) texts: FxHashMap<Ty, Option<Text>>,
}

pub fn zero(kind: &Kind) -> Val {
    match kind {
        Kind::Nothing => Val::Undefined(Kind::Nothing),
        Kind::Num(bits) => Val::Num(0, *bits),
        Kind::Float(bits) => Val::Float(0, *bits),
        Kind::Address => Val::Num(0, 64),
        Kind::Many(all, _) => Val::Many(all.iter().map(|one| zero(&one.1)).collect()),
    }
}

/// These bits of the number of a class are the same for all that can be taken out of a box as each other.
pub const ALIKE: u32 = 31;

/// The bits of a plain number, and whether it has a sign.
pub fn number_of(plain: u8) -> Option<(u8, bool)> {
    Some(match plain {
        0x02 => (1, false),
        0x03 => (16, false),
        0x04..=0x0B => (8 << ((plain - 4) / 2), plain % 2 == 0),
        0x18 | 0x19 => (64, plain == 0x18),
        _ => return None,
    })
}

pub const TUPLES: [&str; 2] = ["System.Tuple`", "System.ValueTuple`"];
/// Whatever is in one of these is one of its type parameters, or .NET has made it.
const HOLDERS: [&str; 12] = [
    "Microsoft.FSharp.Core.FSharpOption`1", "Microsoft.FSharp.Core.FSharpValueOption`1", "Microsoft.FSharp.Core.FSharpResult`2", "Microsoft.FSharp.Collections.FSharpList`1",
    "Microsoft.FSharp.Collections.FSharpSet`1", "Microsoft.FSharp.Collections.FSharpMap`2", "System.Nullable`1",
    "System.Text.RegularExpressions.Match", "System.Text.RegularExpressions.Group", "System.Text.RegularExpressions.Capture", "System.Text.RegularExpressions.GroupCollection",
    "System.Text.RegularExpressions.MatchCollection",
];

/// .NET's finished collections, which people use as they are, though a class below them is possible. `true`: there's something in them that compares, and that can
/// be somebody's own as well.
pub const CLOSED: [(&str, bool); 5] = [
    ("System.Collections.Generic.List`1", false),
    ("System.Collections.Generic.Dictionary`2", true),
    ("System.Collections.Generic.HashSet`1", true),
    ("System.Collections.Generic.Queue`1", false),
    ("System.Collections.Generic.Stack`1", false),
];

/// Whoever has a class below one of those can have a say in how .NET compares.
const COMPARES: [&str; 3] = ["System.Globalization.CultureInfo", "System.Globalization.CompareInfo", "System.Reflection.DispatchProxy"];

/// Can it bring a class that nobody here has seen, out of another file or out of nothing? See `scan_closed_holders`.
fn makes_classes(words: &Words) -> bool {
    ["Load", "LoadFrom", "LoadFile", "LoadWithPartialName", "UnsafeLoadFrom", "AssemblyLoadContext", "CreateInstance", "CreateInstanceFrom", "CreateInstanceAndUnwrap", "ExecuteAssembly", "Emit"].iter().any(|one| words.calls(one))
        || words.calls("GetType") && words.names("System.Type")
}

pub fn is_holder(name: &str) -> bool {
    TUPLES.iter().any(|one| name.strip_prefix(one).is_some_and(|one| one.bytes().all(|one| one.is_ascii_digit()))) || HOLDERS.contains(&name)
}

impl Shapes {
    pub fn new(world: World) -> Shapes {
        Shapes { world, has_table: vec![], laid: FxHashMap::default(), laying: vec![], numbers: FxHashMap::default(), changed: FxHashSet::default(), own: vec![], closed_holders: vec![], is_closed: false, is_wild: false, reads_fields: false, writes_fields: false, nullable: FxHashSet::default(), finished_calls: vec![], finished: FxHashMap::default(), made: FxHashMap::default(), insides: FxHashMap::default(), finalized: None, seeds: FxHashMap::default(), orders: FxHashMap::default(), texts: FxHashMap::default() }
    }

    /// Which of .NET's finished classes does nobody in the project or its packages derive from, or give a comparer of their own, or make one at runtime? Others can do
    /// that in a program of theirs, but hardly anybody does, and the answers say that they take that for granted.
    pub fn scan_closed_holders(&mut self, unknown: &[Unknown]) {
        let assemblies = self.world.not_from_dotnet();
        let (mut derived, mut random_ok, mut compare_ok) = (FxHashSet::default(), self.is_closed, true);
        for one in unknown {
            let Some(words) = one.words.as_ref().filter(|one| !makes_classes(one)) else { return };
            derived.extend(CLOSED.iter().map(|one| one.0).filter(|one| words.derives(one)));
            compare_ok &= !COMPARES.iter().any(|one| words.derives(one)) && !["IEqualityComparer", "EqualityComparer", "FromFunctions"].iter().any(|one| words.calls(one));
        }
        for at in assemblies {
            if self.world.attribute(at, ASSEMBLY << 24 | 1, "System.Runtime.CompilerServices.ReferenceAssemblyAttribute").is_some() {
                return;
            }
            let types = self.world.all[at as usize].image.rows(TYPE_DEF);
            for row in 1..=types {
                let ty = self.world.itself((at, row));
                for base in self.world.chain(&ty) {
                    derived.extend(CLOSED.iter().map(|one| one.0).filter(|one| self.world.is_system(&base, &[one])));
                    random_ok &= !self.world.is_system(&base, &["System.Random"]);
                    // A proxy takes the place of whatever interface somebody asks for, and that class is only made when the program runs
                    if self.world.is_system(&base, &COMPARES) {
                        compare_ok = false;
                    }
                }
                for face in self.world.faces(&ty) {
                    if self.world.is_system(&face, &["System.Collections.Generic.IEqualityComparer`1", "System.Collections.IEqualityComparer"]) {
                        compare_ok = false;
                    }
                }
            }
            compare_ok &= self.is_closed || self.world.all[at as usize].whose != Whose::Ours || self.names_comparers(at);
            // Whatever it calls of others has a row here
            let env = Env { at, of: [].into(), args: [].into() };
            for row in 1..=self.world.all[at as usize].image.rows(MEMBER_REF) {
                let Member::Method(called) = self.world.member(&env, MEMBER_REF << 24 | row) else { continue };
                let (Some(class), row) = (self.world.class_of(&called.of), self.world.row(called.key)) else { continue };
                if class.whose != Whose::System {
                    continue;
                }
                match (&*class.name, &*row.name) {
                    ("System.Reflection.Assembly" | "System.AppDomain", name) if name.contains("Load") => return,
                    ("System.Runtime.Loader.AssemblyLoadContext", _) | ("System.Activator", "CreateInstanceFrom") => return,
                    (class, _) if class.starts_with("System.Reflection.Emit.") => return,
                    // Something by its name, out of who knows which file
                    ("System.Type", "GetType") | ("System.Reflection.Assembly", "CreateInstance") | ("System.AppDomain", "CreateInstance" | "CreateInstanceAndUnwrap" | "CreateInstanceFrom" | "CreateInstanceFromAndUnwrap" | "ExecuteAssembly" | "ExecuteAssemblyByName") => return,
                    ("System.Activator", "CreateInstance") if row.sig.takes.first().is_some_and(|one| *one == Ty::Plain(plain::STRING)) => return,
                    ("Microsoft.FSharp.Collections.HashIdentity", "FromFunctions")
                    | ("System.Collections.Generic.EqualityComparer`1" | "System.Collections.Generic.Comparer`1", "Create") => {
                        compare_ok = false;
                    }
                    _ => {}
                }
            }
        }
        self.closed_holders.extend(CLOSED.iter().filter(|one| !derived.contains(one.0) && (compare_ok || !one.1)).map(|one| one.0));
        self.closed_holders.extend(Some("System.Random").filter(|_| random_ok));
    }

    /// Is each comparer that the library gets in there one of .NET's own, or none at all? One that comes in from outside can be anybody's.
    fn names_comparers(&mut self, at: u32) -> bool {
        const COMPARERS: [&str; 2] = ["System.Collections.Generic.IEqualityComparer`1", "System.Collections.IEqualityComparer"];
        let env = Env { at, of: [].into(), args: [].into() };
        for row in 1..=self.world.all[at as usize].image.rows(METHOD) {
            let Some(code) = self.world.code((at, row)) else { continue };
            for (before, step) in code.ops.iter().zip(code.ops.iter().skip(1)).filter(|one| matches!(one.1.code, op::NEWOBJ | op::CALL | op::CALLVIRT)) {
                let Member::Method(called) = self.world.member(&env, step.arg as u32) else { continue };
                // It's always the last one
                if self.world.class_of(&called.of).is_none_or(|one| one.whose != Whose::System) || !self.world.row(called.key).sig.takes.last().cloned().is_some_and(|one| self.world.is_system(&one, &COMPARERS)) {
                    continue;
                }
                let any = Ty::Plain(plain::OBJECT);
                let given = match before.code {
                    0x14 => None, // null: .NET takes its own
                    op::CALL | op::LDSFLD => match self.world.member(&env, before.arg as u32) {
                        Member::Method(one) => {
                            let (row, class) = (self.world.row(one.key), self.world.class_of(&one.of));
                            Some((row.sig.gives.clone(), row.sig.takes.is_empty() && class.is_some_and(|one| one.whose == Whose::System)))
                        }
                        Member::Field(of, at) => Some((self.world.class_of(&of).and_then(|one| Some(one.fields.get(at)?.ty.clone())).unwrap_or(any), false)),
                        _ => Some((any, false)),
                    },
                    op::LDLOC => Some((self.world.locals(&env, code.locals).get(before.arg as usize).cloned().unwrap_or(any), false)),
                    _ => Some((any, false)),
                };
                // Nobody has written a class below this one here, or everything that compares would be open anyway
                let is_known = given.is_none_or(|(ty, is_known)| is_known || self.world.is_system(&ty, &["System.StringComparer"]));
                // F#'s `=` hands one of these to whatever has an `Equals` for it
                if !is_known && !matches!(&*self.world.row(called.key).name, "Equals" | "GetHashCode") {
                    return false;
                }
            }
        }
        true
    }

    pub fn is_struct(&mut self, ty: &Ty) -> bool {
        matches!(ty, Ty::Named(..)) && self.world.class_of(ty).is_some_and(|one| one.is_struct)
    }

    /// What an enum is made of.
    pub fn plain(&mut self, ty: &Ty) -> Ty {
        if let Ty::Named(..) = ty
            && let Some(class) = self.world.class_of(ty).filter(|one| one.is_enum)
        {
            return class.fields.iter().find(|one| !one.is_static()).map_or(Ty::Plain(plain::INT), |one| one.ty.clone());
        }
        ty.clone()
    }

    /// Nobody can be of a class below this one.
    pub fn is_exact(&mut self, ty: &Ty) -> bool {
        match ty {
            Ty::Plain(one) => *one != plain::OBJECT,
            Ty::List(_) => true,
            _ => self.world.class_of(ty).is_some_and(|one| one.is_struct || one.is(flag::SEALED)),
        }
    }

    /// F# lets nobody say `null` where one of these should be. C# does, and so does whatever makes objects out of a file. See `outsiders`.
    pub fn is_never_null(&mut self, ty: &Ty) -> bool {
        let Some(class) = self.world.class_of(ty).filter(|one| !one.is_struct) else { return false };
        // `list`, `Map` and `Choice` are `FSharpList`, `FSharpMap` and `FSharpChoice` in there
        let name = class.short().split('`').next().unwrap_or("");
        let short = name.strip_prefix("FSharp").unwrap_or(name);
        if self.nullable.iter().any(|one| one == "*" || one == name || one.eq_ignore_ascii_case(short)) {
            return false;
        }
        let is_null_a_case = self.noted(ty, "CompilationRepresentation").is_some_and(|one| one & 8 != 0);
        class.name.starts_with(TUPLES[0]) || self.noted(ty, "CompilationMapping").is_some() && self.noted(ty, "AllowNullLiteral").is_none() && !is_null_a_case
    }

    /// What null is for F# where somebody asks for this type, by the rules of its own `TypeInfo`.
    pub fn null_as(&mut self, ty: &Ty) -> Null {
        let class = match ty {
            Ty::Named(..) => self.world.class_of(ty),
            Ty::OfClass(_) | Ty::OfMethod(_) | Ty::Lost(_) => None,
            _ => return Null::Fine,
        };
        let Some(class) = class else { return Null::Unknown };
        if class.is_struct || class.is_enum || self.noted(ty, "CompilationMapping").is_none() {
            return Null::Fine;
        }
        match self.noted(ty, "CompilationRepresentation") {
            _ if *class.name == *"Microsoft.FSharp.Core.Unit" => Null::IsOne,
            _ if self.is_delegate(ty) || self.noted(ty, "AllowNullLiteral").is_some() => Null::Fine,
            Some(one) if one & 8 != 0 => Null::IsOne,
            _ => Null::Refused,
        }
    }

    /// The number that F#'s compiler has written into one of the attributes that it gives to its types.
    fn noted(&mut self, ty: &Ty, name: &str) -> Option<u8> {
        let key = self.world.key(ty)?;
        self.world.attribute(key.0, TYPE_DEF << 24 | key.1, &format!("Microsoft.FSharp.Core.{name}Attribute")).map(|one| one.get(2).copied().unwrap_or(0))
    }

    /// Neither a record nor a union nor a tuple.
    fn is_plain_class(&mut self, ty: &Ty) -> bool {
        self.noted(ty, "CompilationMapping").is_none_or(|one| one & 31 == 3) && !self.world.class_of(ty).is_some_and(|one| one.name.starts_with(TUPLES[0]))
    }

    /// Is there a place for one of those in here?
    pub fn has_never_null(&mut self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        // What F# builds a `task { .. }` out of is nobody's to hand over
        let is_built = self.world.class_of(ty).is_some_and(|one| one.whose == Whose::System && one.name.starts_with("Microsoft.FSharp.Core.CompilerServices."));
        if is_built || seen.contains(ty) || seen.len() > 60 || depth(ty) > 8 {
            return false;
        }
        seen.push(ty.clone());
        match ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => self.has_never_null(one, seen),
            Ty::Named(_, args) => {
                let is_ours = self.world.class_of(ty).is_some_and(|one| one.whose == Whose::Ours);
                let laid = if is_ours { self.laid(ty) } else { None };
                self.is_never_null(ty) || args.iter().any(|one| self.has_never_null(one, seen)) || laid.is_some_and(|one| one.fields.iter().any(|one| self.has_never_null(&one.ty, seen)))
            }
            _ => false,
        }
    }

    /// One of .NET's or F#'s collections that nobody here has written a class below.
    pub fn is_collection(&mut self, ty: &Ty) -> bool {
        const OWN: [&str; 3] = ["Microsoft.FSharp.Collections.FSharpList`1", "Microsoft.FSharp.Collections.FSharpSet`1", "Microsoft.FSharp.Collections.FSharpMap`2"];
        self.finished_as(ty) > 1 || self.world.is_system(ty, &OWN)
    }

    /// The bit for this very type, if nobody here has written a class below it. See `finished_in`.
    pub fn finished_as(&mut self, ty: &Ty) -> u8 {
        let Some(class) = self.world.class_of(ty).filter(|one| one.whose == Whose::System) else { return 0 };
        if class.name.starts_with(TUPLES[0]) {
            return !self.world.hooks.contains_key(&Hook::Tuples) as u8;
        }
        if !self.closed_holders.contains(&&*class.name) {
            return 0;
        }
        CLOSED.iter().position(|one| *one.0 == *class.name).map_or(0, |one| 2 << one)
    }

    /// What of `CLOSED` is there in it that somebody can have put there? One bit for each, and the first one is for tuples.
    pub fn finished_in(&mut self, ty: &Ty) -> u8 {
        if let Some(known) = self.finished.get(ty) {
            return *known;
        }
        let found = self.look_for_finished(ty, &mut vec![]);
        self.finished.insert(ty.clone(), found);
        found
    }

    fn look_for_finished(&mut self, ty: &Ty, seen: &mut Vec<Ty>) -> u8 {
        if seen.contains(ty) || seen.len() > 60 || depth(ty) > 8 {
            return 0;
        }
        seen.push(ty.clone());
        match ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => self.look_for_finished(one, seen),
            Ty::Named(_, args) => {
                let Some(class) = self.world.class_of(ty) else { return 0 };
                let is_system = class.whose == Whose::System;
                let laid = if is_system { None } else { self.laid(ty) };
                let cases = if is_system { vec![] } else { self.cases(ty).into_iter().flatten().filter_map(|one| one.2).collect() };
                let own = if !is_system {
                    0
                } else if class.name.starts_with(TUPLES[0]) {
                    1
                } else {
                    CLOSED.iter().position(|one| *one.0 == *class.name).map_or(0, |one| 2 << one)
                };
                let inside: Vec<Ty> = args.iter().cloned().chain(cases).chain(laid.iter().flat_map(|one| one.fields.iter().map(|one| one.ty.clone()))).collect();
                inside.iter().fold(own, |all, one| all | self.look_for_finished(one, seen))
            }
            _ => 0,
        }
    }

    pub fn is_function(&mut self, ty: &Ty) -> bool {
        self.world.chain(ty).iter().any(|one| self.world.is_system(one, &["Microsoft.FSharp.Core.FSharpFunc`2"]))
    }

    pub fn is_delegate(&mut self, ty: &Ty) -> bool {
        let Some(base) = self.world.class_of(ty).and_then(|one| one.base.clone()) else { return false };
        self.world.is_system(&base, &["System.MulticastDelegate"])
    }

    /// `None`: it's laid out in a way of its own, and nobody here knows it.
    pub fn laid(&mut self, ty: &Ty) -> Option<Arc<Laid>> {
        if let Some(known) = self.laid.get(ty) {
            return known.clone();
        }
        if self.laying.len() > MOST_DEEP {
            return None;
        }
        self.laying.push(ty.clone());
        let found = self.lay(ty).map(Arc::new);
        self.laying.pop();
        self.laid.insert(ty.clone(), found.clone());
        found
    }

    fn lay(&mut self, ty: &Ty) -> Option<Laid> {
        let (key, class) = (self.world.key(ty)?, self.world.class_of(ty)?);
        let mut all = Laid { size: if class.is_struct { 0 } else { FIELDS }, fields: vec![] };
        if !class.is_struct && let Some(base) = &class.base {
            let base = self.laid(&filled(base, args_of(ty), &[]))?;
            all.size = base.size;
            all.fields.extend(base.fields.iter().map(|one| Slot { of: one.of, at: one.at, name: one.name.clone(), ty: one.ty.clone(), is_fixed: one.is_fixed }));
        }
        let is_repeated = class.is_struct && class.fields.len() == 1 && self.world.attribute(key.0, TYPE_DEF << 24 | key.1, "System.Runtime.CompilerServices.InlineArrayAttribute").is_some();
        if class.is(flag::EXPLICIT_LAYOUT) || is_repeated {
            return None;
        }
        let mut parts = 0;
        for (index, field) in class.fields.iter().enumerate().filter(|one| !one.1.is_static()) {
            let ty = filled(&field.ty, args_of(ty), &[]);
            // A struct can't lie in itself, whatever the library says, and .NET wouldn't run that either
            let plain = self.plain(&ty);
            if self.is_struct(&plain) && self.laying.contains(&plain) {
                return None;
            }
            let kind = self.kind(&ty);
            parts += if let Kind::Many(all, _) = &kind { all.len() } else { 1 };
            if class.is_struct && parts > MOST_PARTS {
                return None;
            }
            let size = kind.size().max(1);
            let align = if size.is_power_of_two() { size.min(8) } else { 8 };
            let at = all.size.next_multiple_of(align);
            let is_fixed = !self.writes_fields && (field.flags & flag::INIT_ONLY != 0 || class.whose == Whose::Ours && !self.changed.contains(&(key, index)));
            all.fields.push(Slot { of: (key, index), at, name: field.name.trim_end_matches('@').into(), ty, is_fixed });
            all.size = at + size;
        }
        if class.is_struct {
            all.size = all.size.next_multiple_of(8);
        }
        Some(all)
    }

    pub fn field(&mut self, of: &Ty, index: usize) -> Option<(u64, Ty)> {
        let key = self.world.key(of)?;
        let laid = self.laid(of)?;
        laid.fields.iter().find(|one| one.of == (key, index)).map(|one| (one.at, one.ty.clone()))
    }

    pub fn kind(&mut self, ty: &Ty) -> Kind {
        match self.plain(ty) {
            Ty::Plain(0x01) => Kind::Nothing,
            Ty::Plain(0x0C) => Kind::Float(32),
            Ty::Plain(0x0D) => Kind::Float(64),
            Ty::Plain(one) => number_of(one).map_or(Kind::Address, |one| Kind::Num(one.0)),
            ty if self.is_struct(&ty) => {
                let mut parts = vec![];
                // With no fields at all, it's one byte that nobody looks at
                if self.laid(&ty).is_some_and(|one| one.fields.is_empty()) {
                    return Kind::Num(8);
                }
                match self.laid(&ty).filter(|_| self.parts(&ty, 0, &mut parts) && !parts.is_empty() && parts.len() <= MOST_PARTS) {
                    Some(laid) => Kind::Many(parts.into(), laid.size),
                    None => Kind::Num(64), // it can be handed around, and nobody knows what's in it
                }
            }
            _ => Kind::Address,
        }
    }

    fn parts(&mut self, ty: &Ty, at: u64, into: &mut Vec<(u64, Kind)>) -> bool {
        let Some(laid) = self.laid(ty) else { return false };
        laid.fields.iter().all(|one| {
            match self.kind(&one.ty) {
                Kind::Many(all, _) => into.extend(all.iter().map(|two| (at + one.at + two.0, two.1.clone()))),
                kind => into.push((at + one.at, kind)),
            }
            into.len() <= MOST_PARTS
        })
    }

    /// Each class has a number. It comes from its name, so it's the same one the next time. The last bits say which plain number it's made of, if it
    /// is one: whoever takes something out of a box gets an enum for its number, and the other way round.
    pub fn number(&mut self, ty: &Ty) -> u32 {
        self.number_of(ty, false)
    }

    fn number_of(&mut self, ty: &Ty, is_below: bool) -> u32 {
        let mut name = FxHasher::default();
        name.write(self.world.shown(ty).as_bytes());
        name.write_u8(is_below as u8);
        let made_of = if let Ty::Plain(one) = self.plain(ty) { number_of(one).map_or(ALIKE, |_| one as u32) } else { ALIKE };
        let mut number = (name.finish() >> 32) as u32 & !ALIKE | made_of;
        let one = (ty.clone(), is_below);
        while self.numbers.get(&number).is_some_and(|two| *two != one) {
            number = number.wrapping_add(ALIKE + 1);
        }
        self.numbers.insert(number, one);
        number
    }

    /// All that have got a number so far, and whether they're one of these. `None`: nobody can tell.
    pub fn which_are(&mut self, ty: &Ty) -> Vec<(u32, Option<bool>)> {
        let mut all: Vec<_> = self.numbers.iter().map(|one| (*one.0, one.1.clone())).collect();
        all.sort_by_key(|one| one.0);
        let is_face = self.world.class_of(ty).is_none_or(|one| one.is(flag::INTERFACE));
        // Somebody else's class can have any interface, but only the class right above it and those above that one
        all.into_iter().map(|(number, (one, is_below))| (number, self.world.is_a(&one, ty).filter(|is| *is || !is_below || !is_face))).collect()
    }

    /// The classes of the project that are below this one, and itself if it's one of them.
    pub fn below(&mut self, ty: &Ty) -> Vec<Ty> {
        let own = self.own.clone();
        let own = own.into_iter().map(|one| self.world.itself(one));
        let own: Vec<Ty> = own.collect();
        own.into_iter().filter(|one| one == ty || self.world.key(one) == self.world.key(ty) || self.world.is_a(one, ty) != Some(false)).collect()
    }

    /// All classes that an object of this type can be of. `None`: somebody else can write one more, or nobody here can count them.
    pub fn all_of(&mut self, ty: &Ty) -> Option<Vec<Ty>> {
        if self.is_exact(ty) {
            return Some(vec![ty.clone()]);
        }
        let key = self.world.key(ty).filter(|one| self.own.contains(one))?;
        let mut all: Vec<Ty> = match self.cases(ty) {
            Some(cases) => cases.into_iter().map(|one| one.2.unwrap_or_else(|| ty.clone())).collect(),
            None => self.below(ty).into_iter().map(|one| if self.world.key(&one) == Some(key) { ty.clone() } else { one }).collect(),
        };
        if self.cases(ty).is_none() && all.iter().any(|one| has_open(one) || self.is_for_others(one)) {
            return None;
        }
        all.retain(|one| self.world.class_of(one).is_some_and(|one| !one.is(flag::ABSTRACT)));
        all.dedup();
        (1..=20).contains(&all.len()).then_some(all).filter(|all| !all.iter().any(|one| self.is_struct(one)))
    }

    /// Can somebody who has the finished library write a class below this one? Not without seeing it, or something there that makes one.
    fn is_for_others(&mut self, ty: &Ty) -> bool {
        let Some((key, class)) = self.world.key(ty).zip(self.world.class_of(ty)) else { return true };
        if class.is(flag::SEALED) || !self.is_seen(key) {
            return false;
        }
        class.is(flag::INTERFACE) || class.methods.clone().any(|at| {
            let row = self.world.row((key.0, at));
            *row.name == *".ctor" && self.is_member_seen(key.0, row.flags)
        })
    }

    /// Has somebody else been told that they may use what's internal?
    fn has_friends(&mut self, at: u32) -> bool {
        self.world.attribute(at, ASSEMBLY << 24 | 1, "System.Runtime.CompilerServices.InternalsVisibleToAttribute").is_some()
    }

    /// Can somebody who has the finished library name this class?
    fn is_seen(&mut self, key: Key) -> bool {
        let (image, has_friends) = (self.world.all[key.0 as usize].clone(), self.has_friends(key.0));
        std::iter::successors(Some(key.1), |row| image.outer(*row)).all(|row| matches!((image.image.cell(TYPE_DEF, row, 0) & 7, has_friends), (1 | 2 | 4 | 7, _) | (0 | 5 | 6, true)))
    }

    /// And a method or a field with these flags, if they see its class?
    fn is_member_seen(&mut self, at: u32, flags: u32) -> bool {
        matches!((flags & 7, self.has_friends(at)), (4..=6, _) | (2 | 3, true))
    }

    /// The fields of the project that somebody outside can name, each with its class. What F# makes itself has a name that nobody can write.
    pub fn fields_for_others(&mut self) -> Vec<(Key, usize)> {
        let mut found = vec![];
        for key in self.own.clone() {
            let class = self.world.class(key);
            for (index, field) in class.fields.iter().enumerate().filter(|one| one.1.flags & flag::LITERAL == 0 && !one.1.name.contains('@')) {
                if self.is_member_seen(key.0, field.flags) && self.is_seen(key) {
                    found.push((key, index));
                }
            }
        }
        found
    }

    /// Can somebody outside call this method by its name, and change something that it gives them?
    pub fn gives_to_others(&mut self, one: &Method) -> bool {
        let row = self.world.row(one.key);
        let gives = self.world.signature(one).gives;
        self.is_member_seen(one.key.0, row.flags) && self.is_seen((one.key.0, row.class)) && self.can_change(&gives, &mut vec![])
    }

    /// Can whoever has one of these change something in it, or in what it leads to? What a closure gives isn't asked here.
    pub fn can_change(&mut self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(ty) {
            return false;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Plain(one) => *one == plain::OBJECT,
            Ty::Named(key, args) => {
                let Some(class) = self.world.class_of(ty) else { return true };
                if class.is_enum || self.is_function(ty) {
                    return false;
                }
                if class.whose == Whose::System {
                    return !is_holder(&class.name) || args.iter().any(|one| self.can_change(one, seen));
                }
                if seen.len() > 60 || depth(ty) > 8 {
                    return true;
                }
                let cases: Vec<Ty> = self.cases(ty).into_iter().flatten().filter_map(|one| one.2).collect();
                // Whatever the project has put there is of one of its own classes
                let mut all = if cases.is_empty() && !class.is_struct { self.below(ty) } else { cases };
                all.retain(|one| self.world.key(one) != Some(*key));
                all.push(ty.clone());
                class.whose != Whose::Ours && !class.is_struct && !class.is(flag::SEALED) || all.iter().any(|one| has_open(one) || self.laid(one).is_none_or(|laid| laid.fields.iter().any(|one| !one.is_fixed || self.can_change(&one.ty, seen))))
            }
            _ => true,
        }
    }

    /// The names of the cases of a union, each with its number and the class that it has.
    pub fn cases(&mut self, ty: &Ty) -> Option<Vec<(Text, u32, Option<Ty>)>> {
        let ((at, _), class) = (self.world.key(ty)?, self.world.class_of(ty)?);
        let tags = self.world.find_in(at, &format!("{}+Tags", class.name))?;
        let tags = self.world.class(tags);
        let image = self.world.all[at as usize].clone();
        let mut all = vec![];
        for one in tags.fields.iter().filter(|one| one.flags & flag::LITERAL != 0) {
            let value = image.image.find(CONSTANT, 1, FIELD << 24 | one.row).next().map(|row| image.image.blob(CONSTANT, row, 2).iter().rev().fold(0, |sum, one| sum << 8 | *one as u32))?;
            let nested = ["", "_"].iter().find_map(|begin| self.world.find_in(at, &format!("{}+{begin}{}", class.name, one.name)));
            all.push((one.name.clone(), value, nested.map(|key| self.world.named(key, args_of(ty).into()))));
        }
        (!all.is_empty()).then_some(all)
    }

    /// Can somebody who has one of these get to an object that can change? A text never does.
    pub fn leads_on(&mut self, ty: &Ty) -> bool {
        match self.plain(ty) {
            Ty::Plain(one) => one == plain::OBJECT,
            ty if self.is_struct(&ty) => self.laid(&ty).is_none_or(|laid| laid.fields.iter().any(|one| self.leads_on(&one.ty))),
            _ => true,
        }
    }

    /// Can there be a function in it that somebody else has written?
    pub fn has_code(&mut self, ty: &Ty) -> bool {
        self.has_code_in(ty, false, &mut vec![])
    }

    /// The same, but classes of the project and of its packages that say themselves what .NET calls through an object count as well. Of those, everybody knows what
    /// they do, so what comes in from outside doesn't have to be anybody's guess. But whatever the library is handed can lead there.
    pub fn has_ways(&mut self, ty: &Ty) -> bool {
        self.has_code_in(ty, true, &mut vec![])
    }

    /// Has somebody written what .NET calls through an object of this class, such as its `ToString` or what an interface wants? That nobody can write a class below
    /// it says nothing about that. What F# itself writes for a record only leads to what's in it.
    fn has_own_ways(&mut self, ty: &Ty) -> bool {
        self.world.chain(ty).iter().any(|one| {
            let Some((key, class)) = self.world.key(one).zip(self.world.class_of(one)).filter(|one| one.1.whose != Whose::System) else { return false };
            self.world.attribute(key.0, TYPE_DEF << 24 | key.1, super::library::SHOWS).is_some()
                || class.methods.clone().any(|at| self.world.row((key.0, at)).is(flag::VIRTUAL) && !super::library::is_generated(&mut self.world, (key.0, at)))
        })
    }

    fn has_code_in(&mut self, ty: &Ty, with_own: bool, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(ty) {
            return false;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Plain(one) => *one == plain::OBJECT,
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => self.has_code_in(one, with_own, seen),
            Ty::Named(_, args) => {
                let Some(class) = self.world.class_of(ty) else { return true };
                if class.is_enum {
                    return false;
                }
                let is_derived = class.name.starts_with(TUPLES[0]) && self.world.hooks.contains_key(&Hook::Tuples);
                if class.whose == Whose::System && (is_holder(&class.name) && !is_derived || self.closed_holders.contains(&&*class.name)) {
                    return args.iter().any(|one| self.has_code_in(one, with_own, seen));
                }
                let cases: Vec<Ty> = self.cases(ty).into_iter().flatten().filter_map(|one| one.2).collect();
                if !class.is_struct && !class.is(flag::SEALED) && cases.is_empty() || seen.len() > 60 || depth(ty) > 8 || with_own && [ty].into_iter().chain(&cases).any(|one| self.has_own_ways(one)) {
                    return true;
                }
                cases.iter().chain([ty]).any(|one| self.laid(one).is_none_or(|laid| laid.fields.iter().any(|one| self.has_code_in(&one.ty, with_own, seen))))
            }
            _ => true,
        }
    }
}

/// See `Shapes::null_as`.
#[derive(Clone, Copy, PartialEq)]
pub enum Null {
    /// It's nobody's value, but nothing is wrong with it either: a text or an array can be null. Or it's a type that can't.
    Fine,
    /// It is one of them: `None` and `()` are null. So are the cases that a union of somebody's own stores like that.
    IsOne,
    /// There's none, and whoever takes null for one gets an error: a record, a list, a function.
    Refused,
    /// That depends on a type that isn't known here.
    Unknown,
}

/// How many numbers and addresses a struct may be made of.
const MOST_PARTS: usize = 256;
/// So many structs lie in each other, or so many classes are above each other.
const MOST_DEEP: usize = 100;
/// What a table of methods is called. Its fields are the methods that somebody calls, so they're only known in the end.
pub const TABLE: &str = "$methods";
pub const TABLE_SIZE: u64 = 1 << 43;

/// Makes the types that the core has for a unit.
pub struct Types<'a> {
    pub shapes: &'a mut Shapes,
    pub unit: &'a mut Unit,
    pub known: &'a mut FxHashMap<Ty, TypeId>,
}

impl Types<'_> {
    pub fn of(&mut self, ty: &Ty, deep: usize) -> TypeId {
        if let Some(known) = self.known.get(ty) {
            return *known;
        }
        let made = self.make(ty, deep);
        let id = self.unit.add_type(made);
        if deep < 3 {
            self.known.insert(ty.clone(), id);
        }
        id
    }

    fn unknown(&mut self, ty: &Ty, size: u64) -> Type {
        let why = format!("is a {}, and nobody looks into that", self.shapes.world.shown(ty)).into();
        Type::Unknown { size, why, has_code: self.shapes.has_code(ty) }
    }

    fn address(&mut self, to: Type, may_be_null: bool, access: Access) -> Type {
        Type::Address { to: self.unit.add_type(to), may_be_null, access }
    }

    fn number(&mut self, only: Option<u32>) -> Field {
        let only = only.map(|one| Arc::from([(one as i128, one as i128)]));
        Field { name: "".into(), at: NUMBER, ty: self.unit.add_type(Type::Num { bits: 32, signed: false, only, shown: Shown::Number }) }
    }

    /// The methods of an object. `of`: what it's of, if nobody can write a class below that. See `lower::harmless_tables`.
    fn table(&mut self, of: Option<&Ty>) -> Field {
        let name = match of.filter(|one| depth(one) <= 8) {
            Some(ty) => {
                self.shapes.has_table.push(ty.clone());
                format!("{TABLE} of {}", self.shapes.world.shown(ty)).into()
            }
            None => TABLE.into(),
        };
        let table = self.unit.add_type(Type::Struct { name, size: TABLE_SIZE, fields: vec![] });
        Field { name: "".into(), at: 0, ty: self.unit.add_type(Type::Address { to: table, may_be_null: false, access: Access::Fixed }) }
    }

    /// An object of a class that nobody here knows.
    fn any_object(&mut self, ty: &Ty) -> Type {
        let (table, number) = (self.table(None), self.number(None));
        let name = self.shapes.world.shown(ty).into();
        Type::Struct { name, size: 1 << 12, fields: vec![table, number] }
    }

    fn make(&mut self, ty: &Ty, deep: usize) -> Type {
        let list = |types: &mut Self, item: &Ty, is_text| {
            // Whoever makes an array has nothing in it at first, also if its type has no word for that
            let item = types.of(item, deep + 1);
            let item = types.or_unset(item);
            let access = if is_text { Access::Fixed } else { Access::Many };
            let list = Type::List { size: HEAD, address_at: ADDRESS, count_at: COUNT, room_at: None, item, is_text, access };
            types.address(list, true, Access::Fixed)
        };
        match self.shapes.plain(ty) {
            Ty::Plain(plain::VOID) => Type::Struct { name: "unit".into(), size: 0, fields: vec![] },
            Ty::Plain(0x0C) => Type::Float { bits: 32 },
            Ty::Plain(0x0D) => Type::Float { bits: 64 },
            Ty::Plain(plain::STRING) => list(self, &Ty::Plain(plain::CHAR), true),
            Ty::Plain(one) if one != plain::OBJECT => {
                let (bits, signed) = number_of(one).unwrap_or((64, false));
                Type::Num { bits, signed, only: None, shown: match one { plain::BOOL => Shown::Bool, plain::CHAR => Shown::Letter, _ => Shown::Number } }
            }
            Ty::List(item) => list(self, &item, false),
            Ty::Ref(to) => {
                let to = self.of(&to, deep + 1);
                Type::Address { to, may_be_null: false, access: Access::Many }
            }
            ty if deep > 6 || depth(&ty) > 6 => {
                let kind = self.shapes.kind(&ty);
                self.unknown(&ty, kind.size())
            }
            ty @ (Ty::Plain(_) | Ty::Named(..)) if !self.shapes.is_struct(&ty) => self.make_object(&ty, deep),
            ty @ Ty::Named(..) => self.make_struct(&ty, deep),
            ty => self.unknown(&ty, 8),
        }
    }

    /// The same type where nobody may have put anything yet, so that there are only zeros: null for each address in there, and the first case of a choice.
    fn or_unset(&mut self, id: TypeId) -> TypeId {
        let fields = |types: &mut Self, all: Vec<Field>| -> Vec<Field> { all.into_iter().map(|one| Field { ty: types.or_unset(one.ty), ..one }).collect() };
        let new = match self.unit.types[id as usize].clone() {
            Type::Address { to, may_be_null: false, access } => Type::Address { to, may_be_null: true, access },
            Type::Struct { name, size, fields: all } => Type::Struct { name, size, fields: fields(self, all) },
            Type::Choice { name, size, tag_at, tag_bits, cases } => {
                let cases = cases.into_iter().map(|one| if one.tag.is_none_or(|tag| tag == 0) { Case { fields: fields(self, one.fields), ..one } } else { one }).collect();
                Type::Choice { name, size, tag_at, tag_bits, cases }
            }
            _ => return id,
        };
        if new == self.unit.types[id as usize] { id } else { self.unit.add_type(new) }
    }

    fn fields(&mut self, ty: &Ty, deep: usize) -> Option<(u64, Vec<Field>)> {
        let laid = self.shapes.laid(ty)?;
        // In a class, a field that gets its value later has null until then
        let comes_later = self.shapes.kind(ty) == Kind::Address && self.shapes.is_plain_class(ty);
        let mut all = vec![];
        for one in laid.fields.iter() {
            let mut field = self.of(&one.ty, deep + 1);
            if comes_later {
                let made = (one.is_fixed && self.shapes.world.class(one.of.0).whose == Whose::Ours).then(|| self.shapes.made(one.of.0));
                let is_late = !one.is_fixed || made.as_ref().is_some_and(|made| made.late.contains(&one.of.1));
                match self.unit.types[field as usize].clone() {
                    _ if made.as_ref().is_some_and(|made| made.asked.contains(&one.of.1)) => {
                        let (size, has_code) = (self.shapes.kind(&one.ty).size(), self.shapes.has_code(&one.ty));
                        field = self.unit.add_type(Type::Unknown { size, why: "is in an object that others may see before it's finished".into(), has_code });
                    }
                    Type::Num { bits, signed, only: None, shown } => {
                        if let Some(numbers) = made.and_then(|made| made.numbers.get(&one.of.1).cloned()) {
                            let as_there = |one: i128| { let low = one & ((1i128 << bits) - 1); if signed && low >> (bits - 1) != 0 { low - (1i128 << bits) } else { low } };
                            let all: std::collections::BTreeSet<i128> = numbers.into_iter().chain(is_late.then_some(0)).map(as_there).collect();
                            field = self.unit.add_type(Type::Num { bits, signed, only: Some(all.into_iter().map(|one| (one, one)).collect()), shown });
                        }
                    }
                    _ if is_late => field = self.or_unset(field),
                    _ => {}
                }
            }
            all.push(Field { name: one.name.clone(), at: one.at, ty: field });
        }
        Some((laid.size, all))
    }

    /// `Circle(3)` and `(1, 2)`: what people write without names has the place as its name.
    fn by_place(fields: impl IntoIterator<Item = Field>) -> Vec<Field> {
        fields.into_iter().enumerate().map(|(at, one)| Field { name: at.to_string().into(), ..one }).collect()
    }

    fn make_struct(&mut self, ty: &Ty, deep: usize) -> Type {
        let (Some(class), size) = (self.shapes.world.class_of(ty), self.shapes.kind(ty).size()) else { return self.unknown(ty, 8) };
        let is_open = class.name.strip_prefix(TUPLES[1]).is_some() || ["Microsoft.FSharp.Core.FSharpResult`2", "Microsoft.FSharp.Core.FSharpValueOption`1", "System.Collections.Generic.KeyValuePair`2"].contains(&&*class.name);
        if class.whose == Whose::System && *class.name == *"System.Nullable`1" && let Some((size, fields)) = self.fields(ty, deep) {
            // `GetValueOrDefault` doesn't ask whether there's something. It gives what lies there, and that's a zero
            let nothing = match self.unit.types[fields[1].ty as usize].clone() {
                Type::Num { bits, signed, shown, .. } => Type::Num { bits, signed, only: Some([(0, 0)].into()), shown },
                _ => Type::Unknown { size: size - fields[1].at, why: "is what lies in a null".into(), has_code: false },
            };
            let nothing = Field { name: "".into(), at: fields[1].at, ty: self.unit.add_type(nothing) };
            let cases = vec![Case { name: "null".into(), tag: Some(0), fields: vec![nothing] }, Case { name: "Value".into(), tag: Some(1), fields: Self::by_place(fields[1..].to_vec()) }];
            return Type::Choice { name: "Nullable".into(), size, tag_at: 0, tag_bits: 8, cases };
        }
        let Some((_, fields)) = Some(()).filter(|_| class.whose == Whose::Ours || class.whose == Whose::System && is_open).and_then(|_| self.fields(ty, deep)) else { return self.unknown(ty, size) };
        let name: Text = class.short().split('`').next().unwrap_or("").trim_start_matches("FSharp").into();
        // Which fields belong to which case can be seen from what the case is made of
        if let (Some(tag), Some(cases)) = (fields.iter().find(|one| *one.name == *"_tag"), self.shapes.cases(ty)) {
            let key = self.shapes.world.key(ty).unwrap_or_default();
            let takes = |types: &mut Self, case: &str| {
                let row = class.methods.clone().find(|row| *types.shapes.world.row((key.0, *row)).name == *format!("New{case}"))?;
                let names = types.shapes.world.input_names((key.0, row));
                names.iter().map(|name| fields.iter().find(|one| one.name.trim_start_matches('_') == name.trim_start_matches('_')).cloned()).collect::<Option<Vec<Field>>>().map(Self::by_place)
            };
            let cases = cases.iter().map(|one| Case { name: one.0.clone(), tag: Some(one.1 as u128), fields: takes(self, &one.0).unwrap_or_default() }).collect();
            return Type::Choice { name, size, tag_at: tag.at, tag_bits: 32, cases };
        }
        let is_tuple = class.name.starts_with(TUPLES[1]);
        Type::Struct { name: if is_tuple { "(".into() } else { name }, size, fields: if is_tuple { Self::by_place(fields) } else { fields } }
    }

    fn make_object(&mut self, ty: &Ty, deep: usize) -> Type {
        let Some(class) = self.shapes.world.class_of(ty).filter(|_| *ty != Ty::Plain(plain::OBJECT)) else {
            let any = self.any_object(ty);
            return self.address(any, true, Access::Many);
        };
        let is_ours = class.whose == Whose::Ours;
        let is_tuple = !is_ours && class.name.starts_with(TUPLES[0]);
        match &*class.name {
            "Microsoft.FSharp.Core.Unit" if !is_ours => return Type::Num { bits: 64, signed: false, only: Some(Arc::from([(0, 0)])), shown: Shown::Number },
            "Microsoft.FSharp.Core.FSharpOption`1" if !is_ours => {
                let number = self.shapes.number(ty);
                let number = self.number(Some(number));
                let Some((size, fields)) = self.fields(ty, deep) else { return self.unknown(ty, 8) };
                let mut fields = Self::by_place(fields);
                fields.push(number);
                return self.address(Type::Struct { name: "Some".into(), size, fields }, true, Access::Fixed);
            }
            _ => {}
        }
        if self.shapes.is_delegate(ty) {
            let number = self.shapes.number(ty);
            let number = self.number(Some(number));
            let target = self.unit.add_type(Type::Unknown { size: 8, why: "is what a delegate is for".into(), has_code: true });
            let code = self.unit.add_type(Type::Code);
            let fields = vec![number, Field { name: "".into(), at: ADDRESS, ty: target }, Field { name: "".into(), at: COUNT, ty: code }];
            return self.address(Type::Struct { name: class.short().into(), size: HEAD, fields }, true, Access::Fixed);
        }
        let key = self.shapes.world.key(ty).unwrap_or_default();
        let kind = self.shapes.noted(ty, "CompilationMapping").map(|one| one & 31);
        let may_be_null = !self.shapes.is_never_null(ty);
        let known = self.shapes.all_of(ty);
        if class.is(flag::INTERFACE) && known.is_none() || !is_ours && !is_tuple && *class.name != *"Microsoft.FSharp.Core.FSharpRef`1" {
            let is_shape = class.is(flag::INTERFACE) || !self.shapes.below(ty).is_empty() || self.shapes.is_function(ty);
            let to = if is_shape { self.any_object(ty) } else { self.unknown(ty, 1 << 12) };
            return self.address(to, may_be_null, Access::Many);
        }
        let Some((size, fields)) = self.fields(ty, deep) else { return self.unknown(ty, 8) };
        // Whoever has a class above it can still know that it's this one, and see all that it has
        let access = |types: &mut Self, all: &[Ty]| if all.iter().all(|one| types.shapes.laid(one).is_some_and(|one| one.fields.iter().all(|one| one.is_fixed))) { Access::Fixed } else { Access::Many };
        let short: Text = class.short().split('`').next().unwrap_or("").into();
        let own = self.shapes.number(ty);
        if let Some(cases) = self.shapes.cases(ty) {
            let tag = fields.iter().find(|one| *one.name == *"_tag").map(|one| one.at);
            let (mut all, mut most, mut classes) = (vec![], size, vec![ty.clone()]);
            // With `UseNullAsTrueValue`, the case without values is null. If there's only one other case, the class itself has what's in that
            let has_null = self.shapes.noted(ty, "CompilationRepresentation").is_some_and(|one| one & 8 != 0);
            for (name, value, nested) in cases {
                if has_null && nested.is_none() && !class.methods.clone().any(|row| *self.shapes.world.row((key.0, row)).name == *format!("New{name}")) {
                    continue;
                }
                let number = nested.as_ref().map_or(own, |one| self.shapes.number(one));
                let mut fields = vec![];
                if let Some((size, all)) = self.fields(nested.as_ref().unwrap_or(ty), deep) {
                    most = most.max(size);
                    fields.extend(Self::by_place(all.into_iter().filter(|one| *one.name != *"_tag")));
                }
                if tag.is_some() {
                    fields.push(self.number(Some(number)));
                }
                fields.push(self.table(Some(nested.as_ref().unwrap_or(ty))));
                all.push(Case { name, tag: Some(if tag.is_some() { value } else { number } as u128), fields });
                classes.extend(nested);
            }
            let access = access(self, &classes);
            return self.address(Type::Choice { name: short, size: most, tag_at: tag.unwrap_or(NUMBER), tag_bits: 32, cases: all }, may_be_null, access);
        }
        let name = if is_tuple { "(".into() } else { short };
        if self.shapes.is_exact(ty) || is_tuple {
            // 1 is a union, and it has only one case, or its cases would have numbers
            let mut fields = if is_tuple || kind == Some(1) { Self::by_place(fields) } else { fields };
            fields.push(self.number(Some(own)));
            fields.push(self.table(Some(ty)));
            let access = access(self, &[ty.clone()]);
            return self.address(Type::Struct { name, size, fields }, may_be_null, access);
        }
        let (mut cases, mut most, has_others) = (vec![], size, known.is_none());
        let mut below = known.unwrap_or_else(|| self.shapes.below(ty));
        below.iter_mut().filter(|one| self.shapes.world.key(one) == Some(key)).for_each(|one| *one = ty.clone());
        let access = access(self, &below);
        if below.iter().any(|one| has_open(one) && one != ty) || below.len() > 20 {
            cases.push(Case { name: "of another class".into(), tag: None, fields: fields.into_iter().chain([self.table(None), self.number(None)]).collect() });
        }
        for one in below.iter().filter(|one| !has_open(one) || *one == ty).take(20) {
            let Some((class, (size, mut fields))) = self.shapes.world.class_of(one).zip(self.fields(one, deep)) else { continue };
            let name = class.short().split('`').next().unwrap_or("");
            // Whoever calls a method of it goes by the table, since it could also be of a class that nobody here knows
            fields.push(self.table((!has_others).then_some(one)));
            most = most.max(size);
            if !class.is(flag::ABSTRACT) {
                cases.push(Case { name: name.into(), tag: Some(self.shapes.number(one) as u128), fields: fields.clone() });
            }
            if self.shapes.is_for_others(one) {
                cases.push(Case { name: format!("a class below {name}").into(), tag: Some(self.shapes.number_of(one, true) as u128), fields });
            }
        }
        self.address(Type::Choice { name, size: most, tag_at: NUMBER, tag_bits: 32, cases }, may_be_null, access)
    }
}
