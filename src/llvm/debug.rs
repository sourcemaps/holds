//! What the debug information says: where something stands in the source, and which types people gave it. It's DWARF, written as LLVM's metadata.

use super::Dialect;
use crate::core::form::{Case, Field, Place, Shown, Text, Type, TypeId};
use rustc_hash::FxHashMap;

/// All lines such as `!12 = !DILocation(line: 3, column: 5, scope: !7)`, by their numbers.
#[derive(Clone)]
pub struct Metadata<'a> {
    pub lines: std::rc::Rc<Vec<&'a str>>,
}

/// `line: 3` and the other parts of such a line.
pub struct Parts<'a>(&'a str);

impl<'a> Metadata<'a> {
    pub fn get(&self, id: u32) -> Parts<'a> {
        Parts(self.lines.get(id as usize).copied().unwrap_or(""))
    }

    /// From there to what it stands in (`scope`), and on. In a right text that comes to an end long before the limit.
    fn chain(&self, from: Option<u32>, up: &str) -> impl Iterator<Item = Parts<'a>> {
        std::iter::successors(from.map(|one| self.get(one)), move |one| one.id(up).map(|one| self.get(one))).take(10_000)
    }

    /// The numbers in `!{!1, !2, null}`
    pub fn list(&self, id: Option<u32>) -> Vec<Option<u32>> {
        let Some(id) = id else { return vec![] };
        let line = self.get(id).0;
        let Some(inside) = line.split_once('{').and_then(|one| one.1.rsplit_once('}')) else { return vec![] };
        inside.0.split(',').map(str::trim).filter(|one| !one.is_empty()).map(|one| one.strip_prefix('!').and_then(|one| one.parse().ok())).collect()
    }
}

impl<'a> Parts<'a> {
    pub fn is(&self, kind: &str) -> bool {
        self.kind() == kind
    }

    /// `DILocation`
    pub fn kind(&self) -> &'a str {
        let line = self.0.strip_prefix("distinct ").unwrap_or(self.0);
        line.strip_prefix('!').and_then(|one| one.split_once('(')).map_or("", |one| one.0)
    }

    pub fn raw(&self, name: &str) -> Option<&'a str> {
        let text = self.0;
        let bytes = text.as_bytes();
        let mut at = text.find('(')? + 1;
        // from one `name: value` to the next, and over the commas in texts and brackets
        while at < bytes.len() {
            let colon = at + text[at..].find(": ")?;
            let is_it = &text[at..colon] == name;
            let from = colon + 2;
            let (mut end, mut depth, mut in_text) = (from, 0, false);
            while end < bytes.len() {
                match bytes[end] {
                    b'"' => in_text = !in_text,
                    b'(' if !in_text => depth += 1,
                    b')' if !in_text && depth == 0 => break,
                    b')' if !in_text => depth -= 1,
                    b',' if !in_text && depth == 0 => break,
                    _ => {}
                }
                end += 1;
            }
            if is_it {
                return Some(&text[from..end]);
            }
            at = end + 2;
        }
        None
    }

    pub fn id(&self, name: &str) -> Option<u32> {
        self.raw(name)?.strip_prefix('!')?.parse().ok()
    }

    pub fn number(&self, name: &str) -> u64 {
        self.raw(name).and_then(|one| one.parse().ok()).unwrap_or(0)
    }

    pub fn text(&self, name: &str) -> &'a str {
        self.raw(name).and_then(|one| one.strip_prefix('"')?.strip_suffix('"')).unwrap_or("")
    }
}

/// A struct or something like it, before it's a `Type`.
pub struct Composite<'a> {
    pub id: u32,
    /// `Vec<u8, alloc::alloc::Global>`
    pub name: &'a str,
    /// `alloc::vec`, or what else it stands in
    pub scope: String,
    pub size: u64,
}

/// The types of one file, made when somebody asks for them.
pub struct Types<'a, 'd> {
    pub metadata: Metadata<'a>,
    pub dialect: &'d dyn Dialect,
    pub all: Vec<Type>,
    known: FxHashMap<u32, TypeId>,
}

impl<'a, 'd> Types<'a, 'd> {
    pub fn new(metadata: Metadata<'a>, dialect: &'d dyn Dialect) -> Self {
        Types { metadata, dialect, all: vec![], known: FxHashMap::default() }
    }

    pub fn add(&mut self, one: Type) -> TypeId {
        self.all.push(one);
        self.all.len() as TypeId - 1
    }

    pub fn unknown(&mut self, size: u64, why: &str) -> TypeId {
        self.add(Type::Unknown { size, why: why.into(), has_code: true })
    }

    /// `core::option` for something in there.
    pub fn scope(&self, id: Option<u32>) -> String {
        let within = self.metadata.chain(id, "scope").take_while(|one| !one.is("DIFile") && !one.is("DICompileUnit"));
        let mut names: Vec<&str> = within.take(40).map(|one| one.text("name")).collect();
        names.reverse();
        names.join("::")
    }

    pub fn of(&mut self, id: Option<u32>) -> TypeId {
        let Some(id) = id else { return self.add(Type::Struct { name: "".into(), size: 0, fields: vec![] }) };
        if let Some(&known) = self.known.get(&id) {
            return known;
        }
        // It may have itself inside, so it gets its number first
        let number = self.unknown(0, "");
        self.known.insert(id, number);
        let mut one = self.make(id);
        // Nobody can look into this, but its name says which closures are in there, and nothing else does: `MaybeUninit<main::{closure_env#0}>`
        let name = self.metadata.get(id).text("name");
        if let Type::Unknown { size, .. } = one
            && ["{closure", "{async_", "{gen_", "{coroutine"].iter().any(|one| name.contains(one))
        {
            let ty = self.add(one);
            one = Type::Struct { name: name.into(), size, fields: vec![Field { name: "".into(), at: 0, ty }] };
        }
        self.all[number as usize] = one;
        number
    }

    pub fn size(&self, id: Option<u32>) -> u64 {
        let Some(id) = id else { return 0 };
        let one = self.metadata.get(id);
        match one.raw("size").and_then(|one| one.parse::<u64>().ok()) {
            Some(bits) => bits / 8,
            None => self.size(one.id("baseType")),
        }
    }

    fn make(&mut self, id: u32) -> Type {
        let one = self.metadata.get(id);
        let size = one.number("size");
        let name = one.text("name");
        match one.kind() {
            "DIBasicType" => {
                let encoding = one.raw("encoding").unwrap_or("");
                let num = |signed, only: Option<&[(i128, i128)]>, shown| Type::Num { bits: size as u8, signed, only: only.map(Into::into), shown };
                match encoding {
                    _ if size == 0 => Type::Struct { name: name.into(), size: 0, fields: vec![] },
                    _ if size > 128 => Type::Unknown { size: size / 8, why: format!("is a `{name}`").into(), has_code: false },
                    "DW_ATE_boolean" => num(false, Some(&[(0, 1)]), Shown::Bool),
                    "DW_ATE_UTF" if size == 32 => num(false, Some(&[(0, 0xd7ff), (0xe000, 0x10ffff)]), Shown::Letter),
                    "DW_ATE_unsigned" | "DW_ATE_unsigned_char" | "DW_ATE_UTF" => num(false, None, Shown::Number),
                    "DW_ATE_signed" | "DW_ATE_signed_char" => num(true, None, Shown::Number),
                    "DW_ATE_float" if size == 32 || size == 64 => Type::Float { bits: size as u8 },
                    _ => Type::Unknown { size: size / 8, why: format!("is a `{name}`").into(), has_code: false },
                }
            }
            "DISubroutineType" => Type::Code,
            "DIDerivedType" => self.derived(id, &one, name),
            "DICompositeType" => self.composite(id, &one, name, size / 8),
            other => Type::Unknown { size: size / 8, why: format!("is a {other}").into(), has_code: true },
        }
    }

    fn derived(&mut self, id: u32, one: &Parts, name: &str) -> Type {
        let base = one.id("baseType");
        match one.raw("tag").unwrap_or("") {
            "DW_TAG_pointer_type" | "DW_TAG_reference_type" | "DW_TAG_rvalue_reference_type" => {
                let says = self.dialect.address(name);
                let Some(base) = base else { return Type::Unknown { size: 8, why: "is an address of something that has no type".into(), has_code: true } };
                if self.metadata.get(base).is("DISubroutineType") {
                    // Rust knows by its type which function it is, and then there's nothing to keep
                    if one.raw("size").is_none() {
                        return Type::Struct { name: name.into(), size: 0, fields: vec![] };
                    }
                    return Type::Code;
                }
                let composite = Composite { id, name, scope: String::new(), size: 8 };
                if let Some(special) = self.dialect.special(&composite, self) {
                    return special;
                }
                let to = self.of(Some(base));
                if !says.is_sure {
                    let has_code = self.hides_code(to);
                    return Type::Unknown { size: 8, why: "is an address that nobody promises anything about".into(), has_code };
                }
                Type::Address { to, may_be_null: says.may_be_null, access: says.access }
            }
            // another name for the same type
            _ => {
                let same = self.of(base);
                self.all[same as usize].clone()
            }
        }
    }

    /// Is there a function somewhere inside, or something that nobody knows? A type that isn't finished yet has itself inside, and says nothing new.
    pub fn hides_code(&self, one: TypeId) -> bool {
        fn look(types: &[Type], one: TypeId, seen: &mut Vec<TypeId>) -> bool {
            if seen.contains(&one) {
                return false;
            }
            seen.push(one);
            match &types[one as usize] {
                Type::Num { .. } | Type::Float { .. } => false,
                Type::Address { to: item, .. } | Type::List { item, .. } | Type::Array { item, .. } => look(types, *item, seen),
                Type::Struct { size: 0, fields, .. } if fields.is_empty() => false,
                Type::Struct { fields, .. } => fields.iter().any(|field| look(types, field.ty, seen)),
                Type::Choice { cases, .. } => cases.iter().flat_map(|one| &one.fields).any(|field| look(types, field.ty, seen)),
                Type::Code => true,
                Type::Unknown { size: 0, why, .. } if why.is_empty() => false,
                Type::Unknown { has_code, .. } => *has_code,
            }
        }
        look(&self.all, one, &mut vec![])
    }

    /// The closures in something of this type, and whether there are functions in there of which only the type says which ones they are.
    pub fn hidden_in(&self, holder: u32) -> (Vec<u32>, bool) {
        let (mut closures, mut has_function) = (vec![], false);
        let (mut seen, mut todo) = (vec![holder], vec![holder]);
        while let Some(id) = todo.pop() {
            let one = self.metadata.get(id);
            if one.is("DICompositeType") && one.text("name").starts_with('{') {
                closures.push(id);
            }
            let base = one.id("baseType").or(one.id("type")).filter(|_| !one.is("DISubprogram"));
            if base.is_some_and(|base| self.metadata.get(base).is("DISubroutineType")) {
                has_function |= one.raw("size").is_none();
                continue;
            }
            let lists = [one.id("elements"), one.id("templateParams")].into_iter().flat_map(|one| self.metadata.list(one)).flatten();
            for next in lists.chain(base) {
                if !seen.contains(&next) {
                    seen.push(next);
                    todo.push(next);
                }
            }
        }
        (closures, has_function)
    }

    /// Only this can change in a global of this type, as far as functions go. See `Dialect::changes`.
    pub fn what_changes(&mut self, id: Option<u32>, file: &str, line: u32) -> Option<TypeId> {
        let one = self.metadata.get(id?);
        let composite = Composite { id: id?, name: one.text("name"), scope: self.scope(one.id("scope")), size: one.number("size") / 8 };
        self.dialect.changes(&composite, self, file, line)
    }

    fn composite(&mut self, id: u32, one: &Parts, name: &str, size: u64) -> Type {
        let tag = one.raw("tag").unwrap_or("");
        let elements = self.metadata.list(one.id("elements"));
        if tag == "DW_TAG_array_type" {
            let item = self.of(one.id("baseType"));
            let ranges: Vec<u32> = elements.into_iter().flatten().collect();
            let Some((first, others)) = ranges.split_first() else { return Type::Unknown { size, why: "is a list without a length".into(), has_code: true } };
            // `int all[3][4]` is a list of three, and each of them is one of four
            let item = others.iter().rev().fold(item, |item, one| match self.count(*one) {
                Some(count) => self.add(Type::Array { item, count }),
                None => self.unknown(0, "is a list without a length"),
            });
            return match self.count(*first) {
                Some(count) => Type::Array { item, count },
                None => Type::Unknown { size, why: "is a list without a length".into(), has_code: self.hides_code(item) },
            };
        }
        if tag == "DW_TAG_enumeration_type" {
            // A number, and only those that have a name
            let base = self.of(one.id("baseType"));
            let Type::Num { bits, signed, .. } = self.all[base as usize] else { return Type::Unknown { size, why: "is an odd enum".into(), has_code: false } };
            let mut only: Vec<(i128, i128)> = elements.into_iter().flatten().filter_map(|id| self.metadata.get(id).raw("value")?.parse().ok()).map(|one| (one, one)).collect();
            only.sort_unstable();
            return Type::Num { bits, signed, only: Some(only.into()), shown: Shown::Number };
        }
        let composite = Composite { id, name, scope: self.scope(one.id("scope")), size };
        if let Some(special) = self.dialect.special(&composite, self) {
            return special;
        }
        if tag == "DW_TAG_union_type" {
            let fields = self.fields(id);
            let has_code = fields.iter().any(|one| self.hides_code(one.ty));
            return Type::Unknown { size, why: "is a union".into(), has_code };
        }
        // An enum with something inside has a part that says so
        for part in elements.iter().flatten() {
            let part = self.metadata.get(*part);
            if part.raw("tag") == Some("DW_TAG_variant_part") {
                return self.choice(name, size, &part);
            }
        }
        // `struct text { int length; char letters[]; }`, or a type of Rust that ends in a `[T]`: there's more behind it than its size says
        let is_endless = elements.iter().flatten().map(|id| self.metadata.get(*id)).any(|part| {
            let base = part.id("baseType").map(|id| self.metadata.get(id));
            let has_no_end = base.is_some_and(|one| one.raw("tag") == Some("DW_TAG_array_type") && self.metadata.list(one.id("elements")).into_iter().flatten().all(|id| self.count(id).is_none()));
            part.raw("tag") == Some("DW_TAG_member") && part.raw("flags").is_none_or(|one| !one.contains("Static")) && (has_no_end || part.number("offset") / 8 + self.size(part.id("baseType")) > size)
        });
        let fields = self.fields(id);
        if is_endless {
            let has_code = fields.iter().any(|one| self.hides_code(one.ty));
            return Type::Unknown { size, why: "has a part at its end that can have any length".into(), has_code };
        }
        Type::Struct { name: name.into(), size, fields }
    }

    /// How long is this list?
    fn count(&self, range: u32) -> Option<u64> {
        self.metadata.get(range).raw("count").and_then(|one| one.parse().ok())
    }

    pub fn fields(&mut self, id: u32) -> Vec<Field> {
        let elements = self.metadata.list(self.metadata.get(id).id("elements"));
        let mut fields = vec![];
        let mut shared = 0;
        for id in elements.into_iter().flatten() {
            let one = self.metadata.get(id);
            if one.raw("tag") == Some("DW_TAG_member") && one.raw("flags").is_none_or(|flags| !flags.contains("Static")) {
                let ty = self.of(one.id("baseType"));
                if one.raw("flags").is_some_and(|flags| flags.contains("BitField")) {
                    // Several can share a byte. The field itself is nothing here, but it says how all of it is laid out
                    let (from, to) = (one.number("offset") / 8, (one.number("offset") + one.number("size")).div_ceil(8));
                    // Only one that's as wide as an address can have a function in it, as a number
                    let has_code = one.number("size") > 32;
                    let byte = self.add(Type::Unknown { size: 1, why: "has fields that are smaller than a byte".into(), has_code });
                    fields.extend((from.max(shared)..to).map(|at| Field { name: "".into(), at, ty: byte }));
                    shared = shared.max(to);
                    let ty = self.add(Type::Array { item: ty, count: 0 });
                    fields.push(Field { name: one.text("name").into(), at: from, ty });
                    continue;
                }
                // the fields of a tuple are called `__0`, and people write `0`
                let name = one.text("name");
                let name = name.strip_prefix("__").filter(|rest| rest.bytes().all(|one| one.is_ascii_digit())).unwrap_or(name);
                fields.push(Field { name: name.into(), at: one.number("offset") / 8, ty });
            }
        }
        fields
    }

    /// The types that were put in: `u8` for a `Vec<u8>`.
    pub fn params(&self, id: u32) -> Vec<(&'a str, Option<u32>)> {
        let all = self.metadata.list(self.metadata.get(id).id("templateParams"));
        all.into_iter().flatten().map(|one| self.metadata.get(one)).map(|one| (one.text("name"), one.id("type"))).collect()
    }

    fn choice(&mut self, name: &str, size: u64, part: &Parts) -> Type {
        let variants = self.metadata.list(part.id("elements"));
        let Some(tag) = part.id("discriminator").map(|id| self.metadata.get(id)) else {
            // only one choice is left, so nothing says which
            let inside: Vec<u32> = variants.into_iter().flatten().filter_map(|id| self.metadata.get(id).id("baseType")).collect();
            let fields = inside.into_iter().flat_map(|id| self.fields(id)).collect();
            return Type::Struct { name: name.into(), size, fields };
        };
        let mut cases = vec![];
        for id in variants.into_iter().flatten() {
            let one = self.metadata.get(id);
            let value = one.raw("extraData").and_then(|one| one.rsplit(' ').next()?.parse::<i128>().ok());
            let fields = one.id("baseType").map(|id| self.fields(id)).unwrap_or_default();
            let bits = self.size(tag.id("baseType")) * 8;
            let cut = |value: i128| if bits >= 128 { value as u128 } else { value as u128 & ((1 << bits) - 1) };
            cases.push(Case { name: one.text("name").into(), tag: value.map(cut), fields });
        }
        Type::Choice { name: name.into(), size, tag_at: tag.number("offset") / 8, tag_bits: self.size(tag.id("baseType")) as u8 * 8, cases }
    }
}

/// Where things stand, by the numbers of the lines that say it.
pub struct Places<'a, 'd> {
    metadata: Metadata<'a>,
    dialect: &'d dyn Dialect,
    known: FxHashMap<u32, Place>,
    /// Their names, and whether they belong to the project.
    pub files: Vec<(Text, bool)>,
    file_ids: FxHashMap<u32, u32>,
}

impl<'a, 'd> Places<'a, 'd> {
    pub fn new(metadata: Metadata<'a>, dialect: &'d dyn Dialect) -> Self {
        Places { metadata, dialect, known: FxHashMap::default(), files: vec![("".into(), false)], file_ids: FxHashMap::default() }
    }

    pub fn file(&mut self, id: Option<u32>) -> u32 {
        let Some(id) = id else { return 0 };
        if let Some(&known) = self.file_ids.get(&id) {
            return known;
        }
        let one = self.metadata.get(id);
        let (name, folder) = (one.text("filename"), one.text("directory"));
        let path = if name.starts_with('/') || folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") };
        let one: (Text, bool) = self.dialect.ours(&path).map_or((path.into(), false), |name| (name, true));
        let at = self.files.iter().position(|known| *known == one).unwrap_or_else(|| {
            self.files.push(one);
            self.files.len() - 1
        });
        self.file_ids.insert(id, at as u32);
        at as u32
    }

    /// Does Rust's own library make a number of an address here (`addr()`, a `transmute`, `offset_from`)? By Rust's rules, nobody may get back to the address by that. Only `expose_provenance` says that one may, and
    /// so does every `as usize` in the project. Whoever asks for `addr()` in the project's own text has the number as well. Rust's documentation says that he can't get back by it, but without optimizing he does, as with two
    /// addresses that get compared (core-found 95), so that counts. Whoever hashes an address hands its number to a hasher, and that may be anybody's: nothing in Rust's documentation says that he can't get back by it, so that counts too.
    /// For the number behind `!dbg`.
    pub fn only_looks(&self, id: u32) -> bool {
        let Some((file, name)) = self.in_library(self.metadata.get(id).id("scope")) else { return false };
        // Who has asked for the number: the first one that doesn't just hand it on. `None` at the end: `addr` stands there by itself, and anybody may call that
        let mut hands_on = self.metadata.chain(Some(id), "inlinedAt").map(|one| self.in_library(one.id("scope"))).skip_while(|one| one.is_some_and(|one| ["addr", "map_addr"].contains(&one.1.split('<').next().unwrap_or(""))));
        if hands_on.next().flatten().is_none() {
            return false;
        }
        // It was put into a function that was put into another one
        let hashes = self.metadata.chain(Some(id), "inlinedAt").any(|one| self.in_library(one.id("scope")).is_some_and(|one| one.0.starts_with("library/core/src/hash/")));
        file.starts_with("library/") && !name.is_empty() && !name.starts_with("expose_") && !hashes
    }

    /// The file and the name of the function that this stands in, if it's one of Rust's own library. Until 1.86, the whole path stands in the name of the file, `/rustc/HASH/library/core/src/ptr/mod.rs`.
    fn in_library(&self, scope: Option<u32>) -> Option<(&'a str, &'a str)> {
        let function = self.metadata.chain(scope, "scope").find(|one| one.is("DISubprogram"))?;
        let file = self.metadata.get(function.id("file")?);
        let (folder, name) = (file.text("directory"), file.text("filename"));
        let (compiler, name) = match name.strip_prefix("/rustc/") {
            Some(rest) => rest.split_once('/')?,
            None => (folder.strip_prefix("/rustc/")?, name),
        };
        (compiler.len() == 40 && compiler.bytes().all(|one| one.is_ascii_hexdigit())).then(|| (name, function.text("name")))
    }

    /// The file that a block or a function stands in.
    fn file_of_scope(&mut self, id: Option<u32>) -> u32 {
        let file = self.metadata.chain(id, "scope").find_map(|one| one.id("file"));
        self.file(file)
    }

    /// For the number behind `!dbg`: of a place, or of a function.
    pub fn of(&mut self, id: u32) -> Place {
        if let Some(&known) = self.known.get(&id) {
            return known;
        }
        // Something that was put into this function stands where it was put in
        let one = self.metadata.chain(Some(id), "inlinedAt").last().unwrap_or(Parts(""));
        let file = if one.is("DILocation") { self.file_of_scope(one.id("scope")) } else { self.file(one.id("file")) };
        let place = Place { file, line: one.number("line") as u32 };
        self.known.insert(id, place);
        place
    }
}
