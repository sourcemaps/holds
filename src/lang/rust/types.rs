//! What the types of Rust's library mean: which of them are lists, and which hide something.

use crate::core::form::{Access, Field, Shown, Text, Type, TypeId};
use crate::lang::walk;
use crate::llvm::debug::{Composite, Types};
use crate::llvm::{Address, Dialect};
use super::build::{Copy, direct, text_of};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub struct Rusts<'a> {
    pub base: &'a Path,
    /// What the files of the project are called. For somebody else's crate, there are none.
    pub names: &'a FxHashMap<PathBuf, Text>,
    pub copy: Option<&'a Copy>,
    /// The files of the project's other crates, and their copies.
    pub others: &'a FxHashMap<PathBuf, Text>,
}

/// Nobody can see what's in there, and it can be a function.
const HIDES_CODE: [&str; 6] = ["core::fmt::Formatter", "core::fmt::Arguments", "std::io::error::Error", "core::io::error::Error", "std::process::Command", "std::thread::local::LocalKey"];

/// `NonZeroU128`: `Type::Num` can't say where that ends.
const TOO_HIGH: &str = "is a number of 128 bits that's never 0, and that isn't read here";

impl Dialect for Rusts<'_> {
    fn ours(&self, file: &str) -> Option<Text> {
        let path = direct(Path::new(&walk::name_in(file)));
        self.names.get(&self.copy.map_or(path.clone(), |one| one.real(&path))).or_else(|| self.others.get(&path)).cloned()
    }

    fn address(&self, name: &str) -> Address {
        let is_alone = name.starts_with("&mut ") || name.starts_with("alloc::boxed::Box<");
        Address { may_be_null: false, access: if is_alone { Access::Alone } else { Access::Fixed }, is_sure: is_alone || name.starts_with('&') }
    }

    /// The function in a `static X: LazyLock<..>` is the one that stands there. In a `static mut`, somebody can put another `LazyLock`.
    fn changes(&self, of: &Composite, types: &mut Types, file: &str, line: u32) -> Option<TypeId> {
        let path = format!("{}::{}", of.scope, of.name.split('<').next()?);
        // `memchr` finds out once which of its own functions this machine can run, and keeps it in a static that nobody else can name
        if ["core::sync::atomic::AtomicPtr", "core::sync::atomic::Atomic"].contains(&&*path) && file.contains("memchr") && file.ends_with("/src/arch/x86_64/memchr.rs") {
            return Some(types.of(None));
        }
        if !["std::sync::lazy_lock::LazyLock", "core::cell::lazy::LazyCell"].contains(&&*path) {
            return None;
        }
        let text = text_of(&self.base.join(file))?;
        if !super::read::read(file, &text).is_fixed_static(line) {
            return None;
        }
        let what = types.params(of.id).first()?.1;
        Some(types.of(what))
    }

    fn special(&self, of: &Composite, types: &mut Types) -> Option<Type> {
        let name = of.name;
        let hidden = |why: &str, has_code| Some(Type::Unknown { size: of.size, why: why.into(), has_code });
        // `Rc<dyn Any>`, `&RefCell<dyn Debug>`, or a struct with one at its end: wherever it lies, it can be a stranger's
        if name.starts_with("dyn ") || name.starts_with("(dyn ") {
            return hidden("is a `dyn`, and that can be anything", true);
        }
        let base = types.metadata.get(of.id).id("baseType");
        if types.metadata.get(of.id).raw("tag") == Some("DW_TAG_pointer_type") {
            // `&Cell<u8>`: whoever has it may change what's in there. For `Box<Cell<u8>>` and `&mut Cell<u8>` that's only one, but there can be a `&` around it
            let access = access_to(types, base).filter(|_| name.starts_with('&') || name.starts_with("alloc::boxed::Box<"))?;
            let to = types.of(base);
            return Some(Type::Address { to, may_be_null: false, access });
        }
        let owner = ["&mut ", "&", "alloc::boxed::Box<", "*const ", "*mut "].into_iter().find(|one| name.starts_with(one));
        if let Some(owner) = owner.filter(|_| of.scope.is_empty() || name.starts_with("alloc::boxed::")) {
            let inside = &name[owner.len()..];
            if inside.starts_with("dyn ") || inside.starts_with("(dyn ") {
                return hidden("is a `dyn`, and that can be anything", true);
            }
            let data = member(types, of.id, "data_ptr", 0).and_then(|one| types.metadata.get(one.1).id("baseType"));
            let item = data.map(|one| types.of(types.metadata.get(one).id("baseType")))?;
            if owner.starts_with('*') || has_cell(types, types.metadata.get(data?).id("baseType")) {
                return hidden("is an address that nobody promises anything about", types.hides_code(item));
            }
            let item = if inside.starts_with('[') || inside == "str" || inside.starts_with("str,") {
                item
            } else {
                match things_at_end(types, types.metadata.get(data?).id("baseType")?, inside) {
                    Some(one) => types.of(Some(one)),
                    None => return hidden("has a list at its end, and nobody here can say what stands in front of it", types.hides_code(item)),
                }
            };
            let access = if owner == "&" { Access::Fixed } else { Access::Alone };
            return Some(Type::List { size: 16, address_at: 0, count_at: 8, room_at: None, item, is_text: inside.starts_with("str"), access });
        }
        let path = format!("{}::{}", of.scope, name.split('<').next().unwrap_or(name));
        if HIDES_CODE.contains(&&*path) {
            return hidden("has something inside that nobody can see", true);
        }
        let params = types.params(of.id);
        let param = |at: usize| params.get(at).and_then(|one| one.1);
        // Numbers of the library of which some never come up: the compiler relies on that
        if of.scope == "core::num::niche_types" || path == "core::time::Nanoseconds" {
            let Type::Num { bits, signed, shown, .. } = types.fields(of.id).first().map(|one| types.all[one.ty.at()].clone())? else { return None };
            if bits > 127 && !signed {
                return hidden(TOO_HIGH, false);
            }
            let highest = |bits: u8| i128::MAX >> (127 - bits.min(127));
            let only = match name {
                "Nanoseconds" => vec![(0, 999_999_999)],
                _ if name.ends_with("NoHighBit") => vec![(0, highest(bits - 1))],
                _ if name.starts_with("NonZero") && !signed => vec![(1, highest(bits))],
                _ if name.starts_with("NonZero") => vec![(-highest(bits - 1) - 1, -1), (1, highest(bits - 1))],
                _ if name.ends_with("NotAllOnes") && signed => vec![(-highest(bits - 1) - 1, -2), (0, highest(bits - 1))],
                _ if name.ends_with("NotAllOnes") => vec![(0, highest(bits) - 1)],
                _ => return hidden("is a number that can't have every value, and nobody here knows which", false),
            };
            return Some(Type::Num { bits, signed, only: Some(only.into()), shown });
        }
        match &*path {
            "alloc::vec::Vec" | "alloc::string::String" => {
                let is_text = name == "String";
                let list = if is_text { types.metadata.get(member(types, of.id, "vec", 0)?.1).id("baseType")? } else { of.id };
                let item = types.params(list).first()?.1;
                let place = |what: &str| member(types, list, what, 0).map(|one| one.0);
                let (address_at, count_at, room_at) = (place("pointer")?, place("len")?, place("cap"));
                let access = access_to(types, item).unwrap_or(Access::Alone);
                let item = types.of(item);
                return Some(Type::List { size: of.size, address_at, count_at, room_at, item, is_text, access });
            }
            "core::num::nonzero::NonZero" => {
                let number = types.of(param(0));
                if let Type::Num { bits, signed, .. } = types.all[number.at()] {
                    let (low, high) = if signed { (-1 << (bits - 1), i128::MAX >> (128 - bits)) } else if bits < 128 { (0, (1 << bits) - 1) } else { return hidden(TOO_HIGH, false) };
                    return Some(Type::Num { bits, signed, only: Some([(low, -1), (1, high)].into_iter().filter(|one| one.0 <= one.1).collect()), shown: Shown::Number });
                }
            }
            // Whoever has one of these counts itself, so neither number is ever 0
            "alloc::rc::Rc" | "alloc::sync::Arc" | "alloc::rcs::rc::Rc" | "alloc::rcs::arc::Arc" if of.size == 8 => {
                let inner = types.metadata.get(member(types, of.id, "pointer", 0)?.1).id("baseType");
                let inner = types.metadata.get(inner?).id("baseType")?;
                let (scope, size) = (types.metadata.get(inner).text("name").to_string(), types.size(Some(inner)));
                let mut fields = types.fields(inner);
                // What lies in an `Arc` stays as it is as long as somebody has it. Others only change the counts, and each look at one of these is atomic: then
                // everything counts as new anyway
                let stays = name.starts_with("Rc") || member(types, inner, "data", 0).is_some_and(|one| !may_change_at_any_time(types, types.metadata.get(one.1).id("baseType")));
                let count = Type::Num { bits: 64, signed: false, only: Some([(1, i64::MAX as i128)].into()), shown: Shown::Number };
                let count = types.add(count);
                fields.iter_mut().filter(|one| matches!(&*one.name, "strong" | "weak")).for_each(|one| one.ty = count);
                let to = types.add(Type::Struct { name: scope.into(), size, fields });
                return Some(Type::Address { to, may_be_null: false, access: if stays { Access::Many } else { Access::Shared } });
            }
            // Only one thread ever has these, so nothing in there changes by itself: whoever gets to it through an address has it as `Many`
            "core::cell::Cell" => {
                let inside = types.of(param(0));
                return Some(types.all[inside.at()].clone());
            }
            "core::cell::RefCell" => {
                let fields = types.fields(of.id);
                let place = |what: &str| fields.iter().find(|one| &*one.name == what).map(|one| one.at);
                let (borrow, value) = (place("borrow")?, place("value")?);
                let count = types.add(Type::Num { bits: 64, signed: true, only: None, shown: Shown::Number });
                let inside = types.of(param(0));
                let fields = vec![Field { name: "borrow".into(), at: borrow, ty: count }, Field { name: "value".into(), at: value, ty: inside }];
                return Some(Type::Struct { name: name.into(), size: of.size, fields });
            }
            "core::cell::UnsafeCell" => {
                let inside = types.of(param(0));
                return hidden("may change at any time", types.hides_code(inside));
            }
            _ => {}
        }
        // A table such as `HashMap<K, V>` doesn't show in its fields what it has inside
        if ["std", "alloc", "core", "hashbrown"].contains(&of.scope.split("::").next().unwrap_or("")) && of.scope != "core::option" && of.scope != "core::result" {
            for (_, one) in params {
                let one = types.of(one);
                if types.hides_code(one) {
                    return hidden("has functions inside", true);
                }
            }
        }
        None
    }
}

/// Where the field with this name lies, however deep, and its line in the metadata.
fn member(types: &Types, id: u32, name: &str, depth: u32) -> Option<(u64, u32)> {
    let elements = types.metadata.list(types.metadata.get(id).id("elements"));
    for id in elements.into_iter().flatten().filter(|_| depth < 8) {
        let one = types.metadata.get(id);
        if one.raw("tag") != Some("DW_TAG_member") {
            continue;
        }
        let at = one.number("offset") / 8;
        if one.text("name") == name {
            return Some((at, id));
        }
        if let Some(found) = one.id("baseType").and_then(|base| member(types, base, name, depth + 1)) {
            return Some((at + found.0, found.1));
        }
    }
    None
}

/// Is there such a thing in the value itself? `look` says nothing if this is one, and otherwise where to go on. Each type counts once: one can have the next one
/// in it twice, and that one the one after it, and with 40 of them nobody would ever come to an end.
fn is_inside(id: Option<u32>, look: impl Fn(u32) -> Option<Vec<u32>>) -> bool {
    let (mut seen, mut todo) = (FxHashSet::default(), Vec::from_iter(id));
    while let Some(one) = todo.pop() {
        if seen.insert(one) {
            let Some(more) = look(one) else { return true };
            todo.extend(more);
        }
    }
    false
}

/// What lies in such a value. Nothing if it's an address.
fn parts(types: &Types, id: u32) -> Vec<u32> {
    let one = types.metadata.get(id);
    if one.raw("tag") == Some("DW_TAG_pointer_type") {
        return vec![];
    }
    one.id("baseType").into_iter().chain(types.metadata.list(one.id("elements")).into_iter().flatten()).collect()
}

fn is_cell(types: &Types, id: u32) -> bool {
    types.metadata.get(id).text("name").starts_with("UnsafeCell<")
}

/// Is there something in the value itself that another thread can change?
fn may_change_at_any_time(types: &Types, id: Option<u32>) -> bool {
    is_inside(id, |id| {
        let (one, name) = (types.metadata.get(id), types.metadata.get(id).text("name"));
        if (name.starts_with("Cell<") || name.starts_with("RefCell<")) && types.scope(one.id("scope")) == "core::cell" {
            return types.params(id).first().map(|one| Vec::from_iter(one.1));
        }
        (!is_cell(types, id)).then(|| parts(types, id))
    })
}

/// Who can change such a value where many have its address? Nothing if there's no cell in it.
/// `&Path` and `&Name` with `struct Name([u16])` are lists: this gives the type of one thing in there. None if something stands in front of the list, or if
/// nobody can say whether it's a `[u8]` or a `str`, or which bytes may be in there.
///
/// The library's own types can have rules that they don't say, also somewhere inside of another one: a `CStr` ends with a 0. These only hold something.
fn things_at_end(types: &Types, mut id: u32, path: &str) -> Option<u32> {
    const HOLDS: [&str; 8] = ["core::cell::", "core::mem::", "alloc::sync::ArcInner", "alloc::rc::RcInner", "alloc::rc::RcBox", "std::path::Path", "std::ffi::os_str::OsStr", "std::sys::os_str::"];
    if types.metadata.get(id).number("size") != 0 {
        return None;
    }
    for _ in 0..100 {
        let one = types.metadata.get(id);
        let own = format!("{}::{}", types.scope(one.id("scope")), one.text("name"));
        if one.number("size") == 0 && ["core::", "alloc::", "std::"].iter().any(|of| own.starts_with(of)) && !HOLDS.iter().any(|holds| own.starts_with(holds)) {
            return None;
        }
        let last = types.metadata.list(one.id("elements")).into_iter().flatten().filter(|one| types.metadata.get(*one).raw("tag") == Some("DW_TAG_member")).last();
        // Whatever has a list at its end shows the size of what's in front of it
        match last {
            Some(last) if one.raw("tag") == Some("DW_TAG_structure_type") && one.number("size") == 0 => id = types.metadata.get(last).id("baseType")?,
            // Since 1.100 that's an array that doesn't say how long it is, and before it was one of the things
            _ if one.raw("tag") == Some("DW_TAG_array_type") && types.metadata.list(one.id("elements")).into_iter().flatten().any(|one| types.metadata.get(one).raw("count") == Some("-1")) => id = one.id("baseType")?,
            _ => {
                let is_known = path.starts_with("std::path::Path") || path.starts_with("std::ffi::os_str::OsStr");
                return (one.text("name") != "u8" || is_known).then_some(id);
            }
        }
    }
    None
}

fn access_to(types: &Types, id: Option<u32>) -> Option<Access> {
    has_cell(types, id).then(|| if may_change_at_any_time(types, id) { Access::Shared } else { Access::Many })
}

fn has_cell(types: &Types, id: Option<u32>) -> bool {
    is_inside(id, |one| (!is_cell(types, one)).then(|| parts(types, one)))
}

/// What `memchr` has chosen once stays, and the same text in the project doesn't get believed that. Nothing in the answers shows this at the moment (`via_dep` in
/// `tests/lost/rust.tsv`), so this looks at the word itself. Another dependency with a file of this name does get believed, and that's a fault.
#[test]
fn memchr_keeps_what_it_has_chosen_and_the_project_doesnt() {
    use crate::lang::{Language, Passing};
    let made = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let write = |file: &str, text: &str| {
        let file = made.0.join("p").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let body = |name: &str| format!("use std::sync::atomic::{{AtomicPtr, Ordering}};\nfn real(x: u8) -> u8 {{ x }}\nstatic {name}: AtomicPtr<()> = AtomicPtr::new(real as *mut ());\n\
        #[inline]\npub fn run(x: u8) -> u8 {{ let f: fn(u8) -> u8 = unsafe {{ std::mem::transmute({name}.load(Ordering::Relaxed)) }}; f(x) }}\n");
    write("memchr/Cargo.toml", "[package]\nname = \"memchr\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write("memchr/src/lib.rs", "pub mod arch { pub mod x86_64 { pub mod memchr; } }\n");
    write("memchr/src/arch/x86_64/memchr.rs", &body("IN_MEMCHR"));
    write("Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nmemchr = { path = \"memchr\" }\n[workspace]\n");
    write("src/arch/x86_64/memchr.rs", &body("IN_PROJECT"));
    write("src/lib.rs", "mod arch { pub mod x86_64 { pub mod memchr; } }\n// holds: uses nothing\npub fn all(x: u8) -> u8 { memchr::arch::x86_64::memchr::run(x) ^ arch::x86_64::memchr::run(x) }\n");
    let look = super::Rust.open(&made.0.join("p"), &made.0.join("kept")).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let has = |what: &str, all: &[&Text]| all.iter().any(|one| one.contains(what));
    let there: Vec<&Text> = look.units.iter().flat_map(|unit| unit.globals.iter().map(|one| unit.name(one.symbol))).collect();
    let steady: Vec<&Text> = look.units.iter().flat_map(|unit| unit.steady.iter().map(|one| unit.name(*one))).collect();
    let names = ["IN_MEMCHR", "IN_PROJECT"];
    assert_eq!(names.map(|one| (has(one, &there), has(one, &steady))), [(true, true), (true, false)], "{there:?} {steady:?}");
}
