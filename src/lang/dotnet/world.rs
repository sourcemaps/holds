//! All assemblies together: which type, field or method does something in one of them mean? Nothing here is decided by how a name begins.

use super::code::{Body, Lines, op, read as read_code};
use super::meta::*;
use crate::core::form::Text;
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::hash::Hasher;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

/// An assembly, and a row in one of its tables.
pub type Key = (u32, u32);
pub type Types = Arc<[Ty]>;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Ty {
    /// `int`, `bool`, `string`, `obj` and so on, under the number that signatures have for it.
    Plain(u8),
    /// A class or struct, and what its type parameters are.
    Named(Key, Types),
    /// An array with one dimension, and one with more.
    List(Arc<Ty>),
    Grid(Arc<Ty>, u32),
    /// The address of a place that has a value of this type.
    Ref(Arc<Ty>),
    Pointer(Arc<Ty>),
    /// A type parameter of the class or of the method that this is in.
    OfClass(u32),
    OfMethod(u32),
    Code,
    /// Nobody has a file with this type.
    Lost(Text),
}

pub mod plain {
    pub const VOID: u8 = 0x01;
    pub const BOOL: u8 = 0x02;
    pub const CHAR: u8 = 0x03;
    pub const INT: u8 = 0x08;
    pub const STRING: u8 = 0x0E;
    pub const NATIVE: u8 = 0x18;
    pub const UNSIGNED_NATIVE: u8 = 0x19;
    pub const OBJECT: u8 = 0x1C;
}

const PLAIN: [(u8, &str, &str); 17] = [
    (0x01, "System.Void", "unit"), (0x02, "System.Boolean", "bool"), (0x03, "System.Char", "char"), (0x04, "System.SByte", "sbyte"), (0x05, "System.Byte", "byte"),
    (0x06, "System.Int16", "int16"), (0x07, "System.UInt16", "uint16"), (0x08, "System.Int32", "int"), (0x09, "System.UInt32", "uint32"), (0x0A, "System.Int64", "int64"),
    (0x0B, "System.UInt64", "uint64"), (0x0C, "System.Single", "float32"), (0x0D, "System.Double", "float"), (0x0E, "System.String", "string"), (0x18, "System.IntPtr", "nativeint"),
    (0x19, "System.UIntPtr", "unativeint"), (0x1C, "System.Object", "obj"),
];

/// Nobody in F# can say it, and nobody here follows what's in one.
pub const TYPED_REFERENCE: &str = "System.TypedReference";

/// Bits in the flags of classes, methods and fields.
pub mod flag {
    pub const INTERFACE: u32 = 0x20;
    pub const ABSTRACT: u32 = 0x80;
    pub const SEALED: u32 = 0x100;
    pub const EXPLICIT_LAYOUT: u32 = 0x10;
    /// Only whoever reads or writes a static field makes the class start, and nobody else.
    pub const STARTS_FOR_FIELDS: u32 = 0x10_0000;
    pub const STATIC: u32 = 0x10;
    pub const FINAL: u32 = 0x20;
    pub const VIRTUAL: u32 = 0x40;
    pub const NEW_SLOT: u32 = 0x100;
    pub const METHOD_ABSTRACT: u32 = 0x400;
    pub const INIT_ONLY: u32 = 0x20;
    pub const LITERAL: u32 = 0x40;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    /// It's compiled from the project's own source.
    Ours,
    /// It comes with .NET or with F#.
    System,
    Other,
}

pub struct Assembly {
    pub name: String,
    pub whose: Whose,
    pub image: Image,
    /// By the whole name: `Space.Outer+Inner`
    types: FxHashMap<String, u32>,
    /// Types that have moved to another assembly.
    moved: FxHashMap<String, String>,
    /// How the others are called here that it knows by another name.
    pub others: FxHashMap<String, String>,
}

impl Assembly {
    pub fn new(image: Image, whose: Whose) -> Assembly {
        let name = image.name(ASSEMBLY, 1, 4).to_string();
        let mut one = Assembly { name, whose, image, types: FxHashMap::default(), moved: FxHashMap::default(), others: FxHashMap::default() };
        one.types = (1..=one.image.rows(TYPE_DEF)).map(|row| (one.type_name(row), row)).collect();
        for row in 1..=one.image.rows(EXPORTED_TYPE) {
            let to = one.image.cell(EXPORTED_TYPE, row, 4);
            if to >> 24 == ASSEMBLY_REF {
                one.moved.insert(whole(one.image.name(EXPORTED_TYPE, row, 3), one.image.name(EXPORTED_TYPE, row, 2)), one.image.name(ASSEMBLY_REF, to & 0xFF_FFFF, 3).into());
            }
        }
        one
    }

    pub fn outer(&self, row: u32) -> Option<u32> {
        let found = self.image.find(NESTED, 0, row);
        (!found.is_empty()).then(|| self.image.cell(NESTED, found.start, 1))
    }

    fn type_name(&self, row: u32) -> String {
        match self.outer(row) {
            Some(outer) => format!("{}+{}", self.type_name(outer), self.image.name(TYPE_DEF, row, 1)),
            None => whole(self.image.name(TYPE_DEF, row, 2), self.image.name(TYPE_DEF, row, 1)),
        }
    }
}

fn whole(space: &str, name: &str) -> String {
    if space.is_empty() { name.into() } else { format!("{space}.{name}") }
}

#[derive(Debug)]
pub struct Holds {
    pub row: u32,
    pub name: Text,
    pub ty: Ty,
    pub flags: u32,
}

impl Holds {
    pub fn is_static(&self) -> bool {
        self.flags & flag::STATIC != 0
    }
}

#[derive(Debug)]
pub struct Class {
    pub name: Text,
    pub flags: u32,
    pub whose: Whose,
    pub base: Option<Ty>,
    pub faces: Vec<Ty>,
    pub fields: Vec<Holds>,
    pub methods: Range<u32>,
    /// How many type parameters it has.
    pub generic: u32,
    pub is_struct: bool,
    pub is_enum: bool,
    /// Methods here that stand for one of a base class or an interface with another name.
    stands_for: Vec<(u32, u32)>,
}

impl Class {
    pub fn is(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }

    /// `Shape+Circle` is `Circle` in short.
    pub fn short(&self) -> &str {
        self.name.rsplit(['.', '+']).next().unwrap_or_default()
    }
}

#[derive(Debug, PartialEq)]
pub struct Signature {
    pub has_this: bool,
    pub generic: u32,
    pub gives: Ty,
    pub takes: Vec<Ty>,
}

#[derive(Debug)]
pub struct Row {
    pub name: Text,
    pub flags: u32,
    /// How it's made: 0x1000 means that .NET itself has it.
    pub address: u32,
    pub sig: Signature,
    pub class: u32,
}

impl Row {
    pub fn is(&self, bit: u32) -> bool {
        self.flags & bit != 0
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Method {
    pub key: Key,
    /// The class that it's in, with its types.
    pub of: Ty,
    pub args: Types,
}

/// The types that the code of a method works with.
#[derive(Clone, Debug)]
pub struct Env {
    pub at: u32,
    pub of: Types,
    pub args: Types,
}

pub enum Member {
    Method(Method),
    /// The class with its types, and the place among the fields of it.
    Field(Ty, usize),
    /// Something of an array with several dimensions, or what nobody has a file for.
    Lost,
}

#[derive(Default)]
pub struct World {
    pub all: Vec<Arc<Assembly>>,
    places: FxHashMap<String, Option<u32>>,
    /// By their names here, and with the set of libraries that they belong to.
    files: FxHashMap<String, (PathBuf, Whose, usize)>,
    /// What each set of libraries calls its own ones here. The first one has no names of its own.
    sets: Vec<FxHashMap<String, String>>,
    /// .NET's own files, by their names. A library can name any other one as if it were there as well, also with a path that leads somewhere else.
    own: FxHashMap<String, PathBuf>,
    /// Those that nobody here can read, and why.
    pub unread: Vec<(PathBuf, String)>,
    /// Files that were read before, by their paths. They're there for the next look, too.
    pub read: FxHashMap<PathBuf, Arc<Assembly>>,
    plain: FxHashMap<Key, u8>,
    classes: FxHashMap<Key, Arc<Class>>,
    /// The methods of a class by what their names make as a number, since some have thousands, and everybody asks for one of them.
    by_name: FxHashMap<Key, Arc<[(u64, u32)]>>,
    /// Of a library: which classes are right below which one.
    children: FxHashMap<u32, FxHashMap<u32, Vec<u32>>>,
    rows: FxHashMap<Key, Arc<Row>>,
    codes: FxHashMap<Key, Option<Arc<Body>>>,
    symbols: FxHashMap<Method, Text>,
    names: FxHashMap<Text, Method>,
    /// Where the code of the project's own assemblies stands, and how many files come before those of each.
    pdbs: FxHashMap<u32, (Arc<Image>, u32)>,
    documents: Vec<String>,
    /// What somebody has put into .NET's own places.
    pub hooks: super::hooks::Hooks,
    /// The list for exactly this .NET, if there's one.
    pub list: Option<super::listed::Found>,
    /// What a name says about the inputs of a call, see `listed::BY_INPUT`.
    pub given: FxHashMap<String, super::inputs::Given>,
}

impl World {
    /// `folder`: where the files lie that programs run with. `files`: others, with their paths. Of two with the same name, the last one counts.
    /// `sets`: libraries that run together, by their names. Each set can have another one of the same name. `read`: what an earlier look has read.
    pub fn new(folder: PathBuf, files: Vec<(PathBuf, Whose)>, sets: Vec<Vec<(String, PathBuf)>>, read: FxHashMap<PathBuf, Arc<Assembly>>) -> Result<World, String> {
        let named = |one: &PathBuf| one.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let own = super::project::dlls(&folder).into_iter().map(|one| (named(&one), one)).collect();
        let mut world = World { own, read, ..World::default() };
        for (at, set) in sets.into_iter().enumerate() {
            let names: FxHashMap<String, String> = set.iter().filter(|_| at > 0).map(|one| (one.0.clone(), format!("{}{}", one.0, "'".repeat(at)))).collect();
            world.files.extend(set.into_iter().map(|(name, path)| (names.get(&name).unwrap_or(&name).clone(), (path, Whose::Other, at))));
            world.sets.push(names);
        }
        world.files.extend(files.into_iter().map(|one| (named(&one.0), (one.0, one.1, 0))));
        world.assembly("System.Private.CoreLib").ok_or_else(|| format!("{}: there's no System.Private.CoreLib.dll", folder.display()))?;
        world.plain = PLAIN.iter().filter_map(|one| Some(((0, *world.all[0].types.get(one.1)?), one.0))).collect();
        Ok(world)
    }

    pub fn add(&mut self, assembly: Assembly, pdb: Option<Image>) -> u32 {
        self.places.insert(assembly.name.clone(), Some(self.all.len() as u32));
        let at = self.all.len() as u32;
        self.all.push(Arc::new(assembly));
        if let Some(pdb) = pdb {
            let before = self.documents.len() as u32;
            self.documents.extend(super::code::documents(&pdb));
            self.pdbs.insert(at, (Arc::new(pdb), before));
        }
        at
    }

    /// All that's not from .NET, also what nobody has asked for yet. After this, `unread` has all that nobody can read.
    pub fn not_from_dotnet(&mut self) -> Vec<u32> {
        let mut names: Vec<String> = self.files.keys().cloned().collect();
        names.sort();
        names.iter().for_each(|one| _ = self.assembly(one));
        (0..self.all.len() as u32).filter(|at| self.all[*at as usize].whose != Whose::System).collect()
    }

    /// What the libraries of this set are called here.
    pub fn names_in(&self, set: usize) -> FxHashMap<String, String> {
        self.sets.get(set).cloned().unwrap_or_default()
    }

    fn assembly(&mut self, name: &str) -> Option<u32> {
        if let Some(known) = self.places.get(name) {
            return *known;
        }
        let known = self.files.get(name).cloned().or_else(|| Some((self.own.get(name)?.clone(), Whose::System, 0)));
        let Some((path, whose, set)) = known else {
            self.places.insert(name.into(), None);
            return None;
        };
        let found = self.read.get(&path).filter(|_| set == 0).cloned().or_else(|| match super::project::library(&path) {
            Ok(image) => {
                let mut one = Assembly::new(image, whose);
                if set > 0 {
                    (one.name, one.others) = (name.into(), self.names_in(set));
                }
                Some(Arc::new(one))
            }
            Err(why) => {
                self.unread.push((path.clone(), why));
                None
            }
        });
        let at = found.map(|one| {
            if set == 0 {
                self.read.insert(path, one.clone());
            }
            self.all.push(one);
            self.all.len() as u32 - 1
        });
        self.places.insert(name.into(), at);
        at
    }

    /// Does this one lie in the folder of .NET itself, and not somewhere else under the same name?
    pub fn is_dotnets(&self, at: u32) -> bool {
        let one = &self.all[at as usize];
        one.whose == Whose::System && self.own.contains_key(&one.name) && !self.files.contains_key(&one.name)
    }

    pub fn find(&mut self, assembly: &str, name: &str) -> Option<Key> {
        let mut at = self.assembly(assembly)?;
        for _ in 0..8 {
            let here = self.all[at as usize].clone();
            if let Some(row) = here.types.get(name) {
                return Some((at, *row));
            }
            // What's inside of a class moves with it
            let moved = here.moved.get(name.split('+').next()?)?;
            at = self.assembly(here.others.get(moved).unwrap_or(moved))?;
        }
        None
    }

    /// A class of this assembly.
    pub fn find_in(&self, at: u32, name: &str) -> Option<Key> {
        self.all[at as usize].types.get(name).map(|row| (at, *row))
    }

    // --- types

    pub fn named(&self, key: Key, args: Types) -> Ty {
        self.plain.get(&key).map_or_else(|| Ty::Named(key, args), |one| Ty::Plain(*one))
    }

    /// The class of a value, also for `int` or `string`.
    pub fn key(&self, ty: &Ty) -> Option<Key> {
        match ty {
            Ty::Named(key, _) => Some(*key),
            Ty::Plain(one) => self.plain.iter().find(|two| two.1 == one).map(|one| *one.0),
            _ => None,
        }
    }

    pub fn class_of(&mut self, ty: &Ty) -> Option<Arc<Class>> {
        self.key(ty).map(|key| self.class(key))
    }

    /// Is it exactly this type, with one of these names, out of .NET's own files?
    pub fn is_system(&mut self, ty: &Ty, names: &[&str]) -> bool {
        self.class_of(ty).is_some_and(|one| one.whose == Whose::System && names.contains(&&*one.name))
    }

    fn type_of_row(&mut self, at: u32, token: u32) -> Result<Key, Text> {
        let (table, row) = (token >> 24, token & 0xFF_FFFF);
        if table == TYPE_DEF {
            return Ok((at, row));
        }
        let here = self.all[at as usize].clone();
        let mut name = whole(here.image.name(TYPE_REF, row, 2), here.image.name(TYPE_REF, row, 1));
        let mut scope = here.image.cell(TYPE_REF, row, 0);
        while scope >> 24 == TYPE_REF {
            let outer = scope & 0xFF_FFFF;
            name = format!("{}+{name}", whole(here.image.name(TYPE_REF, outer, 2), here.image.name(TYPE_REF, outer, 1)));
            scope = here.image.cell(TYPE_REF, outer, 0);
        }
        let assembly = if scope >> 24 == ASSEMBLY_REF { here.image.name(ASSEMBLY_REF, scope & 0xFF_FFFF, 3) } else { &here.name };
        self.find(here.others.get(assembly).map_or(assembly, |one| one), &name).ok_or_else(|| name.into())
    }

    /// As it stands there: type parameters stay what they are.
    fn read_type(&mut self, at: u32, from: &mut Bytes) -> Ty {
        match from.byte() {
            one @ (0x01..=0x0E | 0x18 | 0x19 | 0x1C) => Ty::Plain(one),
            0x0F => Ty::Pointer(self.read_type(at, from).into()),
            0x10 => Ty::Ref(self.read_type(at, from).into()),
            0x11 | 0x12 => match self.type_of_row(at, from.token()) {
                Ok(key) => self.named(key, [].into()),
                Err(name) => Ty::Lost(name),
            },
            0x13 => Ty::OfClass(from.number()),
            0x14 => {
                let item = self.read_type(at, from);
                let many = from.number();
                for _ in 0..2 {
                    (0..from.number()).for_each(|_| _ = from.number()); // how long each is, and where it begins
                }
                Ty::Grid(item.into(), many)
            }
            0x15 => {
                from.byte();
                let key = self.type_of_row(at, from.token());
                let args: Types = (0..from.number()).map(|_| self.read_type(at, from)).collect();
                key.map_or_else(Ty::Lost, |key| Ty::Named(key, args))
            }
            0x1B => {
                self.read_signature(at, from);
                Ty::Code
            }
            0x1D => Ty::List(self.read_type(at, from).into()),
            0x1E => Ty::OfMethod(from.number()),
            0x1F | 0x20 => {
                from.token();
                self.read_type(at, from)
            }
            0x41 | 0x45 => self.read_type(at, from),
            0x16 => Ty::Lost(TYPED_REFERENCE.into()),
            _ => Ty::Lost("a type that nobody can read".into()),
        }
    }

    fn read_signature(&mut self, at: u32, from: &mut Bytes) -> Signature {
        let how = from.byte();
        let generic = if how & 0x10 != 0 { from.number() } else { 0 };
        let many = from.number();
        let gives = self.read_type(at, from);
        Signature { has_this: how & 0x20 != 0, generic, gives, takes: (0..many).map(|_| self.read_type(at, from)).collect() }
    }

    pub fn ty(&mut self, env: &Env, token: u32) -> Ty {
        let as_written = self.type_as_written(env.at, token);
        filled(&as_written, &env.of, &env.args)
    }

    fn type_as_written(&mut self, at: u32, token: u32) -> Ty {
        if token >> 24 == TYPE_SPEC {
            let here = self.all[at as usize].clone();
            return self.read_type(at, &mut Bytes(here.image.blob(TYPE_SPEC, token & 0xFF_FFFF, 0)));
        }
        match self.type_of_row(at, token) {
            Ok(key) => self.named(key, [].into()),
            Err(name) => Ty::Lost(name),
        }
    }

    pub fn locals(&mut self, env: &Env, token: u32) -> Vec<Ty> {
        let here = self.all[env.at as usize].clone();
        let mut from = Bytes(here.image.blob(LOCALS, token & 0xFF_FFFF, 0));
        from.byte();
        (0..from.number()).map(|_| filled(&self.read_type(env.at, &mut from), &env.of, &env.args)).collect()
    }

    // --- classes and what's in them

    pub fn class(&mut self, key: Key) -> Arc<Class> {
        if let Some(known) = self.classes.get(&key) {
            return known.clone();
        }
        let (at, row) = key;
        let here = self.all[at as usize].clone();
        let image = &here.image;
        let base = Some(image.cell(TYPE_DEF, row, 3)).filter(|one| *one > 0).map(|one| self.type_as_written(at, one));
        let faces = image.find(INTERFACE_IMPL, 0, row).map(|one| self.type_as_written(at, image.cell(INTERFACE_IMPL, one, 1))).collect();
        let fields = image.list(TYPE_DEF, row, 4).map(|one| {
            let mut from = Bytes(image.blob(FIELD, one, 2));
            from.byte();
            Holds { row: one, name: image.name(FIELD, one, 1).into(), ty: self.read_type(at, &mut from), flags: image.cell(FIELD, one, 0) }
        }).collect();
        let name: Text = here.type_name(row).into();
        let base_is = |world: &World, name: &str| matches!(&base, Some(Ty::Named((0, row), _)) if world.all[0].types.get(name) == Some(row));
        let is_enum = base_is(self, "System.Enum");
        let is_struct = is_enum || base_is(self, "System.ValueType") && !(at == 0 && &*name == "System.Enum");
        let stands_for = image.find(METHOD_IMPL, 0, row).map(|one| (image.cell(METHOD_IMPL, one, 1), image.cell(METHOD_IMPL, one, 2))).collect();
        let class = Class { name, flags: image.cell(TYPE_DEF, row, 0), whose: here.whose, base, faces, fields, methods: image.list(TYPE_DEF, row, 5), generic: image.find(GENERIC_PARAM, 2, TYPE_DEF << 24 | row).len() as u32, is_struct, is_enum, stands_for };
        let class = Arc::new(class);
        self.classes.insert(key, class.clone());
        class
    }

    /// What runs once, before anybody uses the class. In F#, that's often only a step to the start of the whole file, and then it's that one.
    pub fn start_of(&mut self, ty: &Ty) -> Option<Method> {
        self.start_within(ty, DEEPEST)
    }

    fn start_within(&mut self, ty: &Ty, left: usize) -> Option<Method> {
        let key = self.key(ty)?;
        let at = self.named_methods(key, ".cctor").first().copied()?;
        let start = Method { key: (key.0, at), of: ty.clone(), args: [].into() };
        if let Some(code) = self.code(start.key).filter(|one| one.ops.len() == 5 && one.ops[1].code == op::STSFLD)
            && let Member::Field(of, at) = self.member(&self.env(&start), code.ops[1].arg as u32)
            && of != *ty
            && left > 0
            && self.class_of(&of).is_some_and(|one| &*one.fields[at].name == "init@")
        {
            return self.start_within(&of, left - 1);
        }
        if self.only_makes_cases(&start) { None } else { Some(start) }
    }

    /// The object of a union's case without values, if this field holds it and nothing else is ever there: its class, and which case it is.
    pub fn case_without_values(&mut self, of: &Ty, field: usize) -> Option<(Ty, Option<u32>)> {
        let key = self.key(of)?;
        let at = self.named_methods(key, ".cctor").first().copied()?;
        let start = Method { key: (key.0, at), of: of.clone(), args: [].into() };
        if !self.class(key).fields[field].name.starts_with("_unique_") || !self.only_makes_cases(&start) {
            return None;
        }
        let (code, env) = (self.code(start.key)?, self.env(&start));
        let at = code.ops.iter().position(|one| one.code == op::STSFLD && matches!(self.member(&env, one.arg as u32), Member::Field(_, at) if at == field))?;
        let Member::Method(made) = self.member(&env, code.ops[at - 1].arg as u32) else { return None };
        let has_tag = !self.row(made.key).sig.takes.is_empty();
        Some((made.of, has_tag.then(|| code.ops[at - 2].arg as u32)))
    }

    /// Does this start only make what stands for the cases without values? Then nobody can tell when it runs.
    fn only_makes_cases(&mut self, start: &Method) -> bool {
        let Some(code) = self.code(start.key) else { return false };
        let env = self.env(start);
        code.ops.len() > 2
            && code.ops.iter().enumerate().all(|(at, one)| match one.code {
                op::RET => at + 1 == code.ops.len(),
                op::NEWOBJ => code.ops[at + 1].code == op::STSFLD && matches!(self.member(&env, one.arg as u32), Member::Method(made) if {
                    let takes = &self.row(made.key).sig.takes;
                    takes.is_empty() || takes[..] == [Ty::Plain(plain::INT)] && at > 0 && code.ops[at - 1].code == op::LDC_I4
                }),
                op::STSFLD => at > 0 && code.ops[at - 1].code == op::NEWOBJ && matches!(self.member(&env, one.arg as u32), Member::Field(of, field) if of == start.of && self.class_of(&of).is_some_and(|one| one.fields[field].name.starts_with("_unique_"))),
                _ => one.code == op::LDC_I4 && code.ops[at + 1].code == op::NEWOBJ,
            })
    }

    /// The class as its own code sees it: its type parameters stay what they are.
    pub fn itself(&mut self, key: Key) -> Ty {
        let many = self.class(key).generic;
        self.named(key, (0..many).map(Ty::OfClass).collect())
    }

    pub fn row(&mut self, key: Key) -> Arc<Row> {
        if let Some(known) = self.rows.get(&key) {
            return known.clone();
        }
        let here = self.all[key.0 as usize].clone();
        let image = &here.image;
        let cell = |column| image.cell(METHOD, key.1, column);
        // the last class whose methods begin here or before
        let (mut low, mut high) = (1, image.rows(TYPE_DEF) + 1);
        while high - low > 1 {
            let middle = (low + high) / 2;
            if image.cell(TYPE_DEF, middle, 5) <= key.1 { low = middle } else { high = middle }
        }
        let sig = self.read_signature(key.0, &mut Bytes(image.blob(METHOD, key.1, 4)));
        let row = Arc::new(Row { name: image.name(METHOD, key.1, 3).into(), flags: cell(2), address: cell(0), sig, class: low });
        self.rows.insert(key, row.clone());
        row
    }

    /// The methods of this class with this name, in their order.
    pub fn named_methods(&mut self, class: Key, name: &str) -> Vec<u32> {
        let number = |name: &str| {
            let mut one = FxHasher::default();
            one.write(name.as_bytes());
            one.finish()
        };
        let here = self.all[class.0 as usize].clone();
        let all = match self.by_name.get(&class) {
            Some(known) => known.clone(),
            None => {
                let mut all: Vec<(u64, u32)> = self.class(class).methods.clone().map(|row| (number(here.image.name(METHOD, row, 3)), row)).collect();
                all.sort();
                self.by_name.entry(class).or_insert(all.into()).clone()
            }
        };
        let wanted = number(name);
        all[all.partition_point(|one| one.0 < wanted)..].iter().take_while(|one| one.0 == wanted).map(|one| one.1).filter(|row| here.image.name(METHOD, *row, 3) == name).collect()
    }

    /// The names of its inputs, without `this`.
    pub fn input_names(&mut self, key: Key) -> Vec<Text> {
        let many = self.row(key).sig.takes.len();
        let image = &self.all[key.0 as usize].image;
        let mut names: Vec<Text> = vec!["".into(); many];
        for row in image.list(METHOD, key.1, 5) {
            let at = image.cell(PARAM, row, 1) as usize;
            if at > 0 && at <= many {
                names[at - 1] = image.name(PARAM, row, 2).into();
            }
        }
        names
    }

    /// For which of its inputs the compiler has found out that they can be null. It only looks with `<Nullable>`.
    pub fn nullable_inputs(&mut self, key: Key) -> Vec<usize> {
        let of_one = "System.Runtime.CompilerServices.NullableAttribute";
        let rows: Vec<(u32, usize)> = { let image = &self.all[key.0 as usize].image; image.list(METHOD, key.1, 5).map(|row| (row, image.cell(PARAM, row, 1) as usize)).collect() };
        // One number for the whole type, or how many there are and then each
        let says = |blob: Vec<u8>| blob.get(if blob.len() > 5 { 6 } else { 2 }) == Some(&2);
        let of_all = self.attribute(key.0, METHOD << 24 | key.1, "System.Runtime.CompilerServices.NullableContextAttribute").is_some_and(says);
        rows.into_iter().filter(|one| one.1 > 0 && self.attribute(key.0, PARAM << 24 | one.0, of_one).map_or(of_all, says)).map(|one| one.1 - 1).collect()
    }

    pub fn code(&mut self, key: Key) -> Option<Arc<Body>> {
        if let Some(known) = self.codes.get(&key) {
            return known.clone();
        }
        let row = self.row(key);
        let image = &self.all[key.0 as usize].image;
        // The lowest bits of these flags say whether it's a code for .NET at all
        let found = Some(row.address).filter(|one| *one > 0 && image.cell(METHOD, key.1, 1) & 3 == 0).and_then(|one| read_code(image.from(one)?));
        let locals = |one: &Body| if one.locals == 0 { Some(0) } else { Some(Bytes(image.blob(LOCALS, one.locals & 0xFF_FFFF, 0))).filter(|from| image.has(one.locals) && from.0.first() == Some(&0x07)).map(|mut from| (from.byte(), from.number()).1) };
        let found = found.filter(|one| locals(one).is_some_and(|many| one.fits(image, row.sig.takes.len() + row.sig.has_this as usize, many as usize))).map(Arc::new);
        self.codes.insert(key, found.clone());
        found
    }

    /// Only the project's own assemblies have them. A function that does nothing but make a closure, such as `let add n = Wrapped(fun x -> x + n)`, has no
    /// line of its own there, so it gets the first one of that closure.
    pub fn lines(&mut self, key: Key) -> Lines {
        let own = |world: &World, key: Key| {
            let Some((pdb, before)) = world.pdbs.get(&key.0) else { return Lines::default() };
            let mut lines = Lines::read(pdb, key.1);
            lines.0.iter_mut().for_each(|one| one.1 += before);
            lines
        };
        let lines = own(self, key);
        let is_short = |world: &mut World, key: Key| world.class(key).name.contains('@');
        let class = (key.0, self.row(key).class);
        if lines.first().is_some() || !self.pdbs.contains_key(&key.0) || self.row(key).name.starts_with('.') || is_short(self, class) {
            return lines;
        }
        let Some(code) = self.code(key) else { return lines };
        let whole = self.whole(key);
        let env = self.env(&whole);
        for step in code.ops.iter().filter(|one| matches!(one.code, op::NEWOBJ | op::LDSFLD)) {
            let class = match self.member(&env, step.arg as u32) {
                Member::Method(one) => self.key(&one.of),
                Member::Field(of, _) => self.key(&of),
                _ => None,
            };
            let Some(class) = class.filter(|one| one.0 == key.0 && is_short(self, *one)) else { continue };
            let mut inside = self.class(class).methods.clone();
            let first = inside.find_map(|at| if self.row((key.0, at)).name.starts_with('.') { None } else { own(self, (key.0, at)).first() });
            if let Some((document, line)) = first {
                return Lines(vec![(0, document, line)]);
            }
        }
        lines
    }

    /// The files that the lines speak of. The first one is number 1.
    pub fn documents(&self) -> Vec<String> {
        self.documents.clone()
    }

    /// What stands in the attribute with this name, if a row has one.
    pub fn attribute(&mut self, at: u32, token: u32, name: &str) -> Option<Vec<u8>> {
        let here = self.all[at as usize].clone();
        let one = here.image.find(ATTRIBUTE, 0, token).find(|&one| {
            let made_by = here.image.cell(ATTRIBUTE, one, 1);
            let class = if made_by >> 24 == METHOD {
                Ok((at, self.row((at, made_by & 0xFF_FFFF)).class))
            } else {
                self.type_of_row(at, here.image.cell(MEMBER_REF, made_by & 0xFF_FFFF, 0))
            };
            class.is_ok_and(|key| &*self.class(key).name == name)
        })?;
        Some(here.image.blob(ATTRIBUTE, one, 2).to_vec())
    }

    pub fn member(&mut self, env: &Env, token: u32) -> Member {
        let here = self.all[env.at as usize].clone();
        let (table, row) = (token >> 24, token & 0xFF_FFFF);
        match table {
            METHOD => {
                let class = self.row((env.at, row)).class;
                Member::Method(Method { key: (env.at, row), of: filled(&self.itself((env.at, class)), &env.of, &[]), args: [].into() })
            }
            FIELD => {
                let image = &here.image;
                let (mut low, mut high) = (1, image.rows(TYPE_DEF) + 1);
                while high - low > 1 {
                    let middle = (low + high) / 2;
                    if image.cell(TYPE_DEF, middle, 4) <= row { low = middle } else { high = middle }
                }
                Member::Field(filled(&self.itself((env.at, low)), &env.of, &[]), (row - image.cell(TYPE_DEF, low, 4)) as usize)
            }
            METHOD_SPEC => {
                let mut from = Bytes(here.image.blob(METHOD_SPEC, row, 1));
                from.byte();
                let args: Types = (0..from.number()).map(|_| filled(&self.read_type(env.at, &mut from), &env.of, &env.args)).collect();
                match self.member(env, here.image.cell(METHOD_SPEC, row, 0)) {
                    Member::Method(one) => Member::Method(Method { args, ..one }),
                    other => other,
                }
            }
            _ => self.member_elsewhere(env, &here, row),
        }
    }

    fn member_elsewhere(&mut self, env: &Env, here: &Assembly, row: u32) -> Member {
        let name = here.image.name(MEMBER_REF, row, 1);
        let class = here.image.cell(MEMBER_REF, row, 0);
        let of = match class >> 24 {
            METHOD => return self.member(env, class),
            TYPE_DEF | TYPE_REF | TYPE_SPEC => self.ty(env, class),
            _ => return Member::Lost,
        };
        if self.key(&of).is_none() {
            return Member::Lost;
        }
        let mut from = Bytes(here.image.blob(MEMBER_REF, row, 2));
        if from.0.first() == Some(&0x06) {
            from.byte();
            let wanted = self.read_type(env.at, &mut from);
            let found = self.chain(&of).into_iter().find_map(|of| Some((self.class_of(&of)?.fields.iter().position(|one| &*one.name == name && one.ty == wanted)?, of)));
            return found.map_or(Member::Lost, |(at, of)| Member::Field(of, at));
        }
        let wanted = self.read_signature(env.at, &mut from);
        for (deep, of) in self.chain(&of).into_iter().enumerate() {
            let Some(key) = self.key(&of) else { break };
            for row in self.named_methods(key, name) {
                let one = self.row((key.0, row));
                if one.sig == wanted || deep > 0 && one.sig.takes.len() == wanted.takes.len() && one.sig.takes == wanted.takes {
                    return Member::Method(Method { key: (key.0, row), of, args: [].into() });
                }
            }
        }
        Member::Lost
    }

    /// This class and those below it, down to `obj`. Two libraries can each say that their class is below the other one's, and then the end is lost.
    pub fn chain(&mut self, ty: &Ty) -> Vec<Ty> {
        let mut all = vec![];
        let mut next = Some(ty.clone());
        while let Some(one) = next {
            next = self.class_of(&one).and_then(|class| class.base.as_ref().map(|base| filled(base, args_of(&one), &[])));
            all.push(one);
            if all.len() > DEEPEST && next.is_some() {
                all.push(endless());
                break;
            }
        }
        all
    }

    /// The classes of the same library that are below this one.
    pub fn under(&mut self, key: Key) -> Vec<Key> {
        if !self.children.contains_key(&key.0) {
            let image = self.all[key.0 as usize].clone();
            let mut all: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
            for row in 1..=image.image.rows(TYPE_DEF) {
                let base = image.image.cell(TYPE_DEF, row, 3);
                let base = if base == 0 || base >> 24 == TYPE_REF { None } else { Some(self.type_as_written(key.0, base)) };
                if let Some(base) = base.and_then(|one| self.key(&one)).filter(|one| one.0 == key.0) {
                    all.entry(base.1).or_default().push(row);
                }
            }
            self.children.insert(key.0, all);
        }
        let (all, mut found, mut todo) = (&self.children[&key.0], FxHashSet::default(), vec![key.1]);
        while let Some(row) = todo.pop() {
            todo.extend(all.get(&row).into_iter().flatten().filter(|one| found.insert(**one)));
        }
        let mut found: Vec<u32> = found.into_iter().collect();
        found.sort_unstable();
        found.into_iter().map(|row| (key.0, row)).collect()
    }

    /// All interfaces that it has, also through others.
    pub fn faces(&mut self, ty: &Ty) -> Vec<Ty> {
        let mut found: Vec<Ty> = vec![];
        let mut todo = self.chain(ty);
        while let Some(one) = todo.pop() {
            if found.len() > MOST_FACES {
                found.push(endless());
                break;
            }
            let Some(class) = self.class_of(&one) else { continue };
            for face in class.faces.iter().map(|face| filled(face, args_of(&one), &[])) {
                if !found.contains(&face) {
                    found.push(face.clone());
                    todo.push(face);
                }
            }
        }
        found
    }

    /// Can a value of the first type always be used as the second one? None: that's not clear from here.
    pub fn is_a(&mut self, one: &Ty, other: &Ty) -> Option<bool> {
        if one == other || *other == Ty::Plain(plain::OBJECT) {
            return Some(true);
        }
        if let Ty::List(_) | Ty::Grid(..) = one {
            // arrays have interfaces that no table shows
            return if matches!(other, Ty::List(_) | Ty::Grid(..)) || self.is_system(other, &["System.Array"]) { None } else { self.class_of(other).filter(|one| !one.is(flag::INTERFACE)).map(|_| false) };
        }
        let (Some(_), Some(wanted)) = (self.key(one), self.key(other)) else { return if matches!(other, Ty::List(_)) && self.key(one).is_some() { Some(false) } else { None } };
        let mut all = self.chain(one);
        all.extend(self.faces(one));
        if all.contains(other) {
            return Some(true);
        }
        // the same interface for other types: a list of texts is one of objects as well
        if all.iter().any(|one| self.key(one) == Some(wanted) || matches!(one, Ty::Lost(_))) { None } else { Some(false) }
    }

    /// Can an object of the first type be of the second one as well, if somebody looks?
    pub fn can_be(&mut self, one: &Ty, other: &Ty) -> bool {
        let (Some(a), Some(b)) = (self.class_of(one), self.class_of(other)) else { return true };
        // Somebody can write a class that's both, but not with an interface that nobody outside of .NET sees
        let is_free = |one: &Class, two: &Class| one.is(flag::INTERFACE) && (one.whose != Whose::System || matches!(one.flags & 7, 1 | 2)) && !two.is(flag::SEALED) && !two.is_struct;
        self.is_a(one, other) != Some(false) || self.is_a(other, one) != Some(false) || is_free(&a, &b) || is_free(&b, &a)
    }

    // --- methods

    /// The method as its own code sees it: type parameters stay what they are.
    pub fn whole(&mut self, key: Key) -> Method {
        let row = self.row(key);
        Method { key, of: self.itself((key.0, row.class)), args: (0..row.sig.generic).map(Ty::OfMethod).collect() }
    }

    /// The same method, for an object that's of this class. It's a different one if the class is below the one that has it, since that may be special there.
    pub fn seen_from(&mut self, one: Method, ty: &Ty) -> Method {
        let (mut below, row) = (self.chain(ty), self.row(one.key));
        let Some(at) = below.iter().position(|two| *two == one.of).filter(|at| *at > 0 && one.of != Ty::Plain(plain::OBJECT) && args_of(&one.of).is_empty()) else { return one };
        below.truncate(at + 1);
        let is_system = below.iter().all(|one| self.class_of(one).is_some_and(|one| one.whose == Whose::System && !one.is_struct));
        // A class in between can have one of the same name and with the same inputs
        let between: Vec<Key> = below[..at].iter().filter_map(|one| self.key(one)).collect();
        let is_hidden = between.into_iter().any(|key| {
            self.named_methods(key, &row.name).into_iter().any(|at| self.row((key.0, at)).sig.takes == row.sig.takes)
        });
        if is_system && !is_hidden { Method { of: ty.clone(), ..one } } else { one }
    }

    /// Does the object decide what this does?
    pub fn is_open(&mut self, one: &Method) -> bool {
        let row = self.row(one.key);
        row.is(flag::VIRTUAL) && !row.is(flag::FINAL) && self.class_of(&one.of).is_none_or(|one| !one.is(flag::SEALED))
    }

    pub fn env(&self, one: &Method) -> Env {
        Env { at: one.key.0, of: args_of(&one.of).into(), args: one.args.clone() }
    }

    /// What it takes and gives, with the types filled in.
    pub fn signature(&mut self, one: &Method) -> Signature {
        let row = self.row(one.key);
        let fill = |ty: &Ty| filled(ty, args_of(&one.of), &one.args);
        Signature { has_this: row.sig.has_this, generic: row.sig.generic, gives: fill(&row.sig.gives), takes: row.sig.takes.iter().map(fill).collect() }
    }

    /// What runs if somebody calls this method of an object that's exactly of this type.
    pub fn runs(&mut self, ty: &Ty, wanted: &Method) -> Option<Method> {
        let row = self.row(wanted.key);
        if !row.is(flag::VIRTUAL) {
            return Some(wanted.clone());
        }
        let as_wanted = Signature { ..self.signature(&Method { args: [].into(), ..wanted.clone() }) };
        let is_face = self.class_of(&wanted.of)?.is(flag::INTERFACE);
        let mut chain = self.chain(ty);
        if is_face && !self.faces(ty).contains(&wanted.of) {
            return None;
        }
        for one in std::mem::take(&mut chain) {
            let (key, class) = (self.key(&one)?, self.class_of(&one)?);
            let env = Env { at: key.0, of: args_of(&one).into(), args: [].into() };
            for (runs, stands_for) in &class.stands_for {
                if let Member::Method(two) = self.member(&env, *stands_for)
                    && (two.key, &two.of) == (wanted.key, &wanted.of)
                    && let Member::Method(runs) = self.member(&env, *runs)
                {
                    return Some(self.seen_from(Method { of: one, args: wanted.args.clone(), ..runs }, ty));
                }
            }
            for at in self.named_methods(key, &row.name) {
                let here = self.row((key.0, at));
                let is_it = (key.0, at) == wanted.key;
                let may_be = here.is(flag::VIRTUAL) && here.sig.takes.len() == row.sig.takes.len() && (is_face || is_it || !here.is(flag::NEW_SLOT));
                if is_it || may_be {
                    let method = Method { key: (key.0, at), of: one.clone(), args: [].into() };
                    if is_it || self.signature(&method) == as_wanted {
                        return Some(self.seen_from(Method { args: wanted.args.clone(), ..method }, ty));
                    }
                }
            }
        }
        // an interface can bring its own way along
        (is_face && row.address > 0).then(|| wanted.clone())
    }

    /// The whole name of a method, which no other one has.
    pub fn symbol(&mut self, one: &Method) -> Text {
        if let Some(known) = self.symbols.get(one) {
            return known.clone();
        }
        let row = self.row(one.key);
        let list = |world: &World, all: &[Ty]| all.iter().map(|one| world.shown(one)).collect::<Vec<_>>().join(",");
        let args = if one.args.is_empty() { String::new() } else { format!("<{}>", list(self, &one.args)) };
        let sig = self.signature(one);
        let from = &self.all[one.key.0 as usize];
        let from = if from.whose == Whose::System { format!("{}!", from.name) } else { String::new() };
        let name = format!("{from}{}::{}{args}({}){}", self.shown(&one.of), row.name, list(self, &sig.takes), self.shown(&sig.gives));
        let name: Text = name.into();
        self.symbols.insert(one.clone(), name.clone());
        self.names.insert(name.clone(), one.clone());
        name
    }

    pub fn method(&self, name: &str) -> Option<Method> {
        self.names.get(name).cloned()
    }

    /// Where a method stands in the tables. The project and each function that's fetched from the library find the same place, without asking each other.
    pub fn slot(&mut self, one: &Method) -> u64 {
        let mut name = FxHasher::default();
        name.write(self.symbol(one).as_bytes());
        name.finish() >> 24 << 3
    }

    pub fn shown(&self, ty: &Ty) -> String {
        let list = |all: &[Ty]| all.iter().map(|one| self.shown(one)).collect::<Vec<_>>().join(",");
        match ty {
            Ty::Plain(one) => PLAIN.iter().find(|two| two.0 == *one).map_or("?", |one| one.2).into(),
            Ty::Named((at, row), args) => {
                let here = &self.all[*at as usize];
                let name = here.type_name(*row);
                let from = if here.whose == Whose::System { String::new() } else { format!("{}!", here.name) };
                if args.is_empty() { format!("{from}{name}") } else { format!("{from}{name}<{}>", list(args)) }
            }
            Ty::List(one) => format!("{}[]", self.shown(one)),
            Ty::Grid(one, many) => format!("{}[{many}]", self.shown(one)),
            Ty::Ref(one) => format!("{}&", self.shown(one)),
            Ty::Pointer(one) => format!("{}*", self.shown(one)),
            Ty::OfClass(at) => format!("!{at}"),
            Ty::OfMethod(at) => format!("!!{at}"),
            Ty::Code => "code".into(),
            Ty::Lost(name) => format!("?{name}"),
        }
    }
}

pub fn args_of(ty: &Ty) -> &[Ty] {
    if let Ty::Named(_, args) = ty { args } else { &[] }
}

/// So many types can be in one, and so deep. Nobody writes that much, but a library can have a class below itself with ever bigger types in it.
const MOST_TYPES: usize = 20_000;
const DEEPEST: usize = 100;
/// No class has so many interfaces.
const MOST_FACES: usize = 1000;

/// What's there instead of something that never ends.
fn endless() -> Ty {
    Ty::Lost("a type that never ends".into())
}

/// With these types in the place of the parameters. What has none keeps them.
pub fn filled(ty: &Ty, of: &[Ty], args: &[Ty]) -> Ty {
    if of.is_empty() && args.is_empty() {
        return ty.clone();
    }
    let new = fill(ty, of, args);
    if has_end(&new, DEEPEST, &mut MOST_TYPES.clone()) { new } else { endless() }
}

fn fill(ty: &Ty, of: &[Ty], args: &[Ty]) -> Ty {
    let one = |one: &Arc<Ty>| Arc::new(fill(one, of, args));
    match ty {
        Ty::OfClass(at) => of.get(*at as usize).unwrap_or(ty).clone(),
        Ty::OfMethod(at) => args.get(*at as usize).unwrap_or(ty).clone(),
        Ty::Named(key, all) if !all.is_empty() => Ty::Named(*key, all.iter().map(|one| fill(one, of, args)).collect()),
        Ty::List(item) => Ty::List(one(item)),
        Ty::Grid(item, many) => Ty::Grid(one(item), *many),
        Ty::Ref(item) => Ty::Ref(one(item)),
        Ty::Pointer(item) => Ty::Pointer(one(item)),
        _ => ty.clone(),
    }
}

/// Is it no deeper than this, with no more than `left` types in it? The same one can be in it a thousand times without taking any room.
fn has_end(ty: &Ty, deep: usize, left: &mut usize) -> bool {
    if deep == 0 || *left == 0 {
        return false;
    }
    *left -= 1;
    match ty {
        Ty::Named(_, all) => all.iter().all(|one| has_end(one, deep - 1, left)),
        Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => has_end(one, deep - 1, left),
        _ => true,
    }
}

/// How deep types stand in each other, and whether one of them is a parameter.
pub fn depth(ty: &Ty) -> usize {
    match ty {
        Ty::Named(_, all) => 1 + all.iter().map(depth).max().unwrap_or(0),
        Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => 1 + depth(one),
        _ => 0,
    }
}

pub fn has_open(ty: &Ty) -> bool {
    match ty {
        Ty::OfClass(_) | Ty::OfMethod(_) => true,
        Ty::Named(_, all) => all.iter().any(has_open),
        Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => has_open(one),
        _ => false,
    }
}
