//! What C says about types and files, for `crate::llvm`.

use super::build::clean;
use super::source::HELPERS;
use crate::core::form::{Access, Field, Shown, Text, Type, Unit};
use crate::lang::walk;
use crate::llvm::debug::{Composite, Types};
use crate::llvm::{Address, Dialect};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// Which files belong to the project: nothing else ever gets reported on.
pub struct Files {
    pub base: PathBuf,
    /// What lies somewhere else, and the project compiles it all the same: `cc -c ../shared/a.c`.
    beside: FxHashSet<PathBuf>,
    /// For a lone file: another `.c` beside it stands alone, too, also if this one takes it in.
    lone: Option<PathBuf>,
    /// Does this one really lie in there, after all links? Every file asks that for each of its headers.
    known: Mutex<FxHashMap<PathBuf, bool>>,
}

impl Files {
    /// `root`: the folder of a project, or a lone file.
    pub fn of(root: &Path) -> Files {
        let (base, lone) = if root.is_dir() { (root, None) } else { (root.parent().unwrap_or(root), Some(root.to_path_buf())) };
        Files { base: base.into(), beside: FxHashSet::default(), lone, known: Mutex::default() }
    }

    /// Links may lead somewhere else now.
    pub fn forget(&self) {
        self.known.lock().unwrap_or_else(|one| one.into_inner()).clear();
    }

    /// What gets compiled. Gives whether there's anything new that lies somewhere else. The system's own files stay out, and a lone file has no project that could say so.
    pub fn compiles<'a>(&mut self, all: impl Iterator<Item = &'a Path>) -> bool {
        let is_beside = |one: &&Path| self.lone.is_none() && !one.starts_with(&self.base) && !super::is_system(one);
        let new = all.filter(is_beside).map(PathBuf::from).collect();
        std::mem::replace(&mut self.beside, new) != self.beside
    }

    /// Such a file, or a header right beside one. Its name says how to get there from the project: `../shared/a.c`.
    fn name_beside(&self, path: &Path) -> Option<Text> {
        let goes_with_one = || path.extension().is_none_or(|one| one != "c") && self.beside.iter().any(|one| one.parent() == path.parent());
        if !self.beside.contains(path) && !goes_with_one() {
            return None;
        }
        let same = std::iter::zip(self.base.components(), path.components()).take_while(|one| one.0 == one.1).count();
        let up = self.base.components().skip(same).map(|_| Component::ParentDir);
        Some(up.chain(path.components().skip(same)).collect::<PathBuf>().to_str()?.into())
    }

    /// The same for any other one.
    pub fn shown(&self, path: &Path) -> String {
        self.name(path).map_or_else(|| super::build::relative(path, &self.base), |one| one.to_string())
    }

    /// The name of a file as people see it, if it's one of the project's.
    pub fn name(&self, path: &Path) -> Option<Text> {
        let Ok(name) = path.strip_prefix(&self.base) else { return self.name_beside(path) };
        let name = name.to_str()?;
        if let Some(lone) = &self.lone {
            // Somebody has asked about exactly this one, wherever it lies
            if path == lone {
                return Some(name.into());
            } else if path.extension().is_some_and(|one| one == "c") {
                return None;
            }
        }
        let known = || self.known.lock().unwrap_or_else(|one| one.into_inner());
        let old = known().get(path).copied();
        let is_inside = old.unwrap_or_else(|| {
            // `#line 5 "src/link/gone.c"`: that one isn't there, but the folder may be, and a link can lead out to it
            let there = path.ancestors().take_while(|one| one.starts_with(&self.base)).find(|one| one.exists()).unwrap_or(path);
            let is_inside = walk::is_inside(&self.base, there);
            known().insert(path.into(), is_inside);
            is_inside
        });
        is_inside.then(|| name.into())
    }
}

impl Dialect for Files {
    fn ours(&self, file: &str) -> Option<Text> {
        if file.contains(HELPERS) { None } else { self.name(&clean(Path::new(&walk::name_in(file)))) }
    }

    /// What a function gets handed counts as the address of such a thing, and everybody else may have it, too. See `Unit::raw_addresses`.
    fn address(&self, _: &str) -> Address {
        Address { may_be_null: false, access: Access::Many, is_sure: true }
    }

    fn special(&self, of: &Composite, types: &mut Types) -> Option<Type> {
        let entry = types.metadata.get(of.id);
        if entry.raw("flags").is_some_and(|flags| flags.contains("FwdDecl")) {
            return Some(Type::Unknown { size: of.size, why: "is a type whose fields aren't shown here".into(), has_code: true });
        }
        match entry.raw("tag") {
            Some("DW_TAG_pointer_type") => {}
            // Also with a list at its end that has no length: that's behind it
            Some("DW_TAG_structure_type") => return Some(Type::Struct { name: of.name.into(), size: of.size, fields: types.fields(of.id) }),
            // Its bytes can be any of its parts. Empty lists of those still say how it's laid out
            Some("DW_TAG_union_type") => {
                let mut fields = types.fields(of.id);
                let has_code = fields.iter().any(|one| types.hides_code(one.ty));
                fields.iter_mut().for_each(|one| one.ty = types.add(Type::Array { item: one.ty, count: 0 }));
                let ty = types.add(Type::Unknown { size: of.size, why: "is a union".into(), has_code });
                fields.push(Field { name: "".into(), at: 0, ty });
                return Some(Type::Struct { name: of.name.into(), size: of.size, fields });
            }
            _ => return None,
        }
        // `void *`, also as `const void *`, and functions behind a name of their own
        let mut item = entry.id("baseType");
        for _ in 0..32 {
            let Some(at) = item else {
                return Some(Type::Unknown { size: 8, why: "is an address of something that has no type".into(), has_code: true });
            };
            let one = types.metadata.get(at);
            if one.is("DISubroutineType") {
                return Some(Type::Code);
            }
            let Some("DW_TAG_const_type" | "DW_TAG_volatile_type" | "DW_TAG_restrict_type" | "DW_TAG_atomic_type" | "DW_TAG_typedef") = one.raw("tag") else { return None };
            item = one.id("baseType");
        }
        None
    }
}

/// In C, an `enum` can be any number of its size, and not only those that have a name.
pub fn open_enums(unit: &mut Unit) {
    for ty in &mut unit.types {
        if let Type::Num { only, shown, .. } = ty
            && *shown != Shown::Bool
        {
            *only = None;
        }
    }
}

#[test]
fn files_that_lie_somewhere_else() {
    let mut files = Files::of(Path::new("/"));
    files.base = "/home/p/app".into();
    let name = |files: &Files, path: &str| files.name(Path::new(path)).map(|one| one.to_string());
    assert_eq!(name(&files, "/home/p/shared/a.c"), None);
    assert!(files.compiles(["/home/p/shared/a.c", "/home/p/app/main.c", "/usr/src/b.c", "/b.c"].map(Path::new).into_iter()));
    assert!(!files.compiles(["/home/p/app/main.c", "/b.c", "/home/p/shared/a.c"].map(Path::new).into_iter()));
    let names = ["/home/p/shared/a.c", "/home/p/shared/a.h", "/b.c", "/home/p/app2/a.c", "/home/p/shared/b.c", "/home/p/shared/in/a.h", "/usr/src/b.c", "/usr/src/b.h"].map(|one| name(&files, one));
    assert_eq!(names.each_ref().map(|one| one.as_deref()), [Some("../shared/a.c"), Some("../shared/a.h"), Some("../../../b.c"), None, None, None, None, None]);
}
