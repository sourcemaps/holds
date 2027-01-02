//! Loads bodies of Rust's own library on demand from the `.llvmbc` bitcode embedded in its `.rlib` files,
//! using the toolchain's own `libLLVM` via `dlopen`. Works across Rust 1.85 through 1.101 without rebuilding.

use super::build::stamp;
use super::plan::hash;
use super::types::Rusts;
use crate::core::form::{Text, Unit};
use crate::lang::{Bodies, Does};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_LAZY: c_int = 1;

/// Where a `.llvmbc` section lies inside one `.rlib` file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BitcodeLoc {
    pub file: usize,
    pub offset: u64,
    pub size: u64,
}

/// Index from mangled symbol name to its `.llvmbc` bitcode location.
#[derive(Default)]
pub struct BitcodeIndex {
    pub files: Vec<PathBuf>,
    pub symbols: FxHashMap<Text, BitcodeLoc>,
}

struct LlvmApi {
    context_create: unsafe extern "C" fn() -> *mut c_void,
    context_dispose: unsafe extern "C" fn(*mut c_void),
    create_mem_buf: unsafe extern "C" fn(*const c_char, usize, *const c_char) -> *mut c_void,
    dispose_mem_buf: unsafe extern "C" fn(*mut c_void),
    get_bitcode_module: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> c_int,
    dispose_module: unsafe extern "C" fn(*mut c_void),
    get_named_fn: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_named_global: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_named_alias: unsafe extern "C" fn(*mut c_void, *const c_char, usize) -> *mut c_void,
    aliasee: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    get_value_name: unsafe extern "C" fn(*mut c_void, *mut usize) -> *const c_char,
    get_type_by_name: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    is_declaration: unsafe extern "C" fn(*mut c_void) -> c_int,
    print_value: unsafe extern "C" fn(*mut c_void) -> *mut c_char,
    print_type: unsafe extern "C" fn(*mut c_void) -> *mut c_char,
    dispose_msg: unsafe extern "C" fn(*mut c_char),
    /// `llvm::Error llvm::GlobalValue::materialize()` (hidden sret pointer first on x86-64 SysV).
    materialize: unsafe extern "C" fn(*mut [u64; 4], *mut c_void),
}

// Raw function pointers into a permanently loaded shared library are safe to share across threads.
unsafe impl Send for LlvmApi {}
unsafe impl Sync for LlvmApi {}

impl LlvmApi {
    fn open(sysroot: &Path) -> Option<Self> {
        let lib_dir = sysroot.join("lib");
        let mut candidates: Vec<PathBuf> = std::fs::read_dir(&lib_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|one| one.path())
            .filter(|one| {
                let name = one.file_name().and_then(|n| n.to_str()).unwrap_or("");
                name.starts_with("libLLVM.so.") || (name.starts_with("libLLVM-") && name.ends_with(".so"))
            })
            .collect();
        candidates.sort();
        let path = candidates.iter().find(|one| one.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("libLLVM.so."))).or_else(|| candidates.first())?;
        let c_path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
        let handle = unsafe { dlopen(c_path.as_ptr(), RTLD_LAZY) };
        if handle.is_null() {
            return None;
        }
        unsafe fn sym<T>(handle: *mut c_void, name: &[u8]) -> Option<T> {
            let ptr = unsafe { dlsym(handle, name.as_ptr() as *const c_char) };
            if ptr.is_null() { None } else { Some(unsafe { std::mem::transmute_copy(&ptr) }) }
        }
        unsafe {
            Some(LlvmApi {
                context_create: sym(handle, b"LLVMContextCreate\0")?,
                context_dispose: sym(handle, b"LLVMContextDispose\0")?,
                create_mem_buf: sym(handle, b"LLVMCreateMemoryBufferWithMemoryRangeCopy\0")?,
                dispose_mem_buf: sym(handle, b"LLVMDisposeMemoryBuffer\0")?,
                get_bitcode_module: sym(handle, b"LLVMGetBitcodeModuleInContext2\0")?,
                dispose_module: sym(handle, b"LLVMDisposeModule\0")?,
                get_named_fn: sym(handle, b"LLVMGetNamedFunction\0")?,
                get_named_global: sym(handle, b"LLVMGetNamedGlobal\0")?,
                get_named_alias: sym(handle, b"LLVMGetNamedGlobalAlias\0")?,
                aliasee: sym(handle, b"LLVMAliasGetAliasee\0")?,
                get_value_name: sym(handle, b"LLVMGetValueName2\0")?,
                get_type_by_name: sym(handle, b"LLVMGetTypeByName2\0")?,
                is_declaration: sym(handle, b"LLVMIsDeclaration\0")?,
                print_value: sym(handle, b"LLVMPrintValueToString\0")?,
                print_type: sym(handle, b"LLVMPrintTypeToString\0")?,
                dispose_msg: sym(handle, b"LLVMDisposeMessage\0")?,
                materialize: sym(handle, b"_ZN4llvm11GlobalValue11materializeEv\0")?,
            })
        }
    }
}

struct LazyModule {
    context: *mut c_void,
    module: *mut c_void,
}

unsafe impl Send for LazyModule {}

struct State {
    modules: FxHashMap<BitcodeLoc, Option<LazyModule>>,
    units: FxHashMap<Text, Option<Arc<Unit>>>,
}

pub struct StdBodies {
    sysroot: PathBuf,
    index: BitcodeIndex,
    api: OnceLock<Option<LlvmApi>>,
    state: Mutex<State>,
    /// See `Bodies::mark`.
    mark: u64,
}

impl Drop for StdBodies {
    fn drop(&mut self) {
        let Some(api) = self.api.get().and_then(Option::as_ref) else { return };
        if let Ok(mut state) = self.state.lock() {
            for (_, one) in state.modules.drain() {
                if let Some(m) = one {
                    unsafe {
                        (api.dispose_module)(m.module);
                        (api.context_dispose)(m.context);
                    }
                }
            }
        }
    }
}

impl StdBodies {
    pub fn new(sysroot: PathBuf, index: BitcodeIndex) -> Self {
        // Everything that a body can come from: the files with the library, and the libLLVM that prints them
        let mut from: Vec<PathBuf> = std::fs::read_dir(sysroot.join("lib")).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.is_file()).collect();
        from.extend(index.files.iter().cloned());
        from.sort();
        let mark = hash(from.iter().map(|one| format!("{} {}\n", stamp(one), one.display())).collect::<String>().as_bytes());
        StdBodies { sysroot, index, api: OnceLock::new(), state: Mutex::new(State { modules: FxHashMap::default(), units: FxHashMap::default() }), mark }
    }

    /// FOR MEASURING ONLY
    pub fn measure(&self, to: &Path, outside: &FxHashMap<Text, crate::lang::Outside>) {
        use crate::core::form::{What, Who};
        use std::io::Write;
        let mut out = std::io::BufWriter::new(File::create(to).unwrap());
        let mut names: Vec<&Text> = outside.keys().collect();
        names.sort();
        let (mut todo, mut seen): (Vec<Text>, FxHashSet<Text>) = (names.iter().map(|one| (*one).clone()).collect(), FxHashSet::default());
        while let Some(name) = todo.pop() {
            if !seen.insert(name.clone()) { continue }
            let claim = outside.get(&name).map_or("none".into(), |one| format!("{:?} {:?} {:?} {:?} {}", one.calls, one.has, one.writes, one.does, one.is_alone));
            let Some(unit) = self.find(&name) else { writeln!(out, "{name}\t{}\t{claim}\tNOBODY\t\t", super::library::shown(&name)).unwrap(); continue };
            let (mut indirect, mut direct) = (0, std::collections::BTreeSet::new());
            for fun in &unit.functions {
                for step in fun.blocks.iter().flat_map(|one| &one.steps) {
                    match &step.what {
                        What::Call { who: Who::Value(_), .. } => indirect += 1,
                        What::Call { who: Who::Known(one), .. } => _ = direct.insert(unit.name(*one).clone()),
                        _ => {}
                    }
                }
            }
            let inner: FxHashSet<&Text> = unit.functions.iter().map(|one| unit.name(one.symbol)).collect();
            let line = self.index.symbols.get(&name).and_then(|loc| { let state = self.state.lock().ok()?; let api = self.api()?; let m = state.modules.get(loc)?.as_ref()?; extract_ir(api, m, &name) });
            let head = line.as_deref().and_then(|text| text.lines().rev().find(|one| one.starts_with("define "))).unwrap_or("").to_string();
            let direct: Vec<&str> = direct.iter().filter(|one| !inner.contains(one)).map(|one| &**one).collect();
            writeln!(out, "{name}\t{}\t{claim}\t{indirect}\t{}\t{head}", super::library::shown(&name), direct.join("|")).unwrap();
            todo.extend(direct.iter().filter(|one| self.index.symbols.contains_key(**one)).map(|one| (*one).into()));
        }
    }

    fn api(&self) -> Option<&LlvmApi> {
        self.api.get_or_init(|| LlvmApi::open(&self.sysroot)).as_ref()
    }
}

impl Bodies for StdBodies {
    fn mark(&self) -> Option<u64> {
        Some(self.mark)
    }

    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        let read = |text: &str| Arc::new(crate::llvm::read(text, &Rusts { base: Path::new(""), names: &FxHashMap::default(), others: &FxHashMap::default(), copy: None }));
        if super::library::does(name) == Some(Does::Nothing) {
            // Until 1.86, everything that gets memory looks at this byte. The compiler only makes it when it links a program
            return Some(read(&format!("@{name} = global i8 0\n")));
        }
        let loc = *self.index.symbols.get(name)?;
        let api = self.api()?;
        let mut state = self.state.lock().ok()?;
        if let Some(cached) = state.units.get(name) {
            return cached.clone();
        }
        if !state.modules.contains_key(&loc) {
            let loaded = load_lazy(api, &self.index.files[loc.file], loc.offset, loc.size);
            state.modules.insert(loc, loaded);
        }
        let ir = state.modules.get(&loc).and_then(Option::as_ref).and_then(|m| extract_ir(api, m, name));
        let unit = ir.map(|text| read(&text));
        state.units.insert(name.into(), unit.clone());
        unit
    }
}

fn load_lazy(api: &LlvmApi, path: &Path, offset: u64, size: u64) -> Option<LazyModule> {
    let mut file = File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut bytes = vec![0u8; size as usize];
    file.read_exact(&mut bytes).ok()?;
    unsafe {
        let context = (api.context_create)();
        if context.is_null() {
            return None;
        }
        let buf = (api.create_mem_buf)(bytes.as_ptr() as *const c_char, bytes.len(), c"std".as_ptr());
        if buf.is_null() {
            (api.context_dispose)(context);
            return None;
        }
        let mut module: *mut c_void = std::ptr::null_mut();
        // `LLVMGetBitcodeModuleInContext2` takes ownership of `buf` on success only.
        if (api.get_bitcode_module)(context, buf, &mut module) != 0 || module.is_null() {
            (api.dispose_mem_buf)(buf);
            (api.context_dispose)(context);
            return None;
        }
        Some(LazyModule { context, module })
    }
}

fn materialize(api: &LlvmApi, val: *mut c_void) -> bool {
    let mut err = [0u64; 4];
    unsafe { (api.materialize)(&mut err, val) };
    err[0] == 0
}

fn print_value(api: &LlvmApi, val: *mut c_void) -> Option<String> {
    unsafe {
        let raw = (api.print_value)(val);
        if raw.is_null() {
            return None;
        }
        let text = CStr::from_ptr(raw).to_string_lossy().into_owned();
        (api.dispose_msg)(raw);
        Some(text)
    }
}

/// LLVM keeps only one of several functions with the same code, and the others are a second name for it. The function that this name leads to.
fn behind_alias(api: &LlvmApi, m: &LazyModule, name: &CStr) -> Option<String> {
    unsafe {
        let alias = (api.get_named_alias)(m.module, name.as_ptr(), name.count_bytes());
        let to = (!alias.is_null()).then(|| (api.aliasee)(alias)).filter(|one| !one.is_null())?;
        let mut size = 0;
        let text = (api.get_value_name)(to, &mut size);
        // An address in the middle of something has no name
        (size > 0).then(|| String::from_utf8_lossy(std::slice::from_raw_parts(text.cast(), size)).into_owned())
    }
}

fn extract_ir(api: &LlvmApi, m: &LazyModule, name: &str) -> Option<String> {
    let c_name = CString::new(name).ok()?;
    if let Some(other) = behind_alias(api, m, &c_name) {
        let text = extract_ir(api, m, &other)?;
        // The function itself comes last
        let head = text.rfind("\ndefine ").map_or(0, |at| at + 1);
        let end = head + text[head..].find('\n')?;
        let is_quoted = text[head..end].contains(&format!("@\"{other}\"("));
        let old = if is_quoted { format!("@\"{other}\"(") } else { format!("@{other}(") };
        return text[head..end].contains(&old).then(|| format!("{}{}{}", &text[..head], text[head..end].replacen(&old, &format!("@\"{name}\"("), 1), &text[end..]));
    }
    let mut func = unsafe { (api.get_named_fn)(m.module, c_name.as_ptr()) };
    let is_data = func.is_null();
    if is_data {
        func = unsafe { (api.get_named_global)(m.module, c_name.as_ptr()) };
    }
    if func.is_null() || unsafe { (api.is_declaration)(func) } != 0 {
        return None;
    }
    if !materialize(api, func) {
        return None;
    }
    let text = print_value(api, func)?;
    let body = if is_data { text } else { fix_entry_label(&text) };
    let never_returns = |name: &str| {
        let Ok(name) = CString::new(name) else { return false };
        let one = unsafe { (api.get_named_fn)(m.module, name.as_ptr()) };
        let text = (!one.is_null()).then(|| print_value(api, one)).flatten();
        text.is_some_and(|one| one.lines().next().is_some_and(|one| one.contains(" noreturn")))
    };
    // Collect referenced globals (such as lookup tables or panic strings), named struct types, and noreturn attributes.
    let mut out = String::new();
    let mut seen_globals: FxHashSet<String> = is_data.then(|| name.to_string()).into_iter().collect();
    let mut seen_types: FxHashSet<String> = FxHashSet::default();
    let mut texts = vec![body.clone()];
    let mut at = 0;
    while at < texts.len() && seen_globals.len() < 48 {
        let current = texts[at].clone();
        at += 1;
        collect_types(api, m.context, &current, &mut seen_types, &mut out);
        for sym in names_behind('@', &current) {
            if !seen_globals.insert(sym.to_string()) {
                continue;
            }
            let Ok(csym) = CString::new(sym) else { continue };
            let g = unsafe { (api.get_named_global)(m.module, csym.as_ptr()) };
            if !g.is_null() && materialize(api, g) && let Some(gtext) = print_value(api, g) {
                out.push_str(&gtext);
                out.push('\n');
                texts.push(gtext);
            }
            // Functions that only this module can see: nobody else would find them
            let inner = unsafe { (api.get_named_fn)(m.module, csym.as_ptr()) };
            if sym != name && !inner.is_null() && unsafe { (api.is_declaration)(inner) } == 0 && materialize(api, inner) && let Some(text) = print_value(api, inner) {
                let is_private = text.lines().find(|one| one.starts_with("define ")).is_some_and(|one| one.starts_with("define internal ") || one.starts_with("define private "));
                if is_private {
                    let text = fix_entry_label(&text);
                    out.push_str(&with_noreturn(&text, never_returns));
                    out.push('\n');
                    texts.push(text);
                }
            }
        }
    }
    out.push_str(&with_noreturn(&body, never_returns));
    Some(out)
}

/// Gives a first block without a name its number, which `crate::llvm` wants to have: the first one that no input has.
fn fix_entry_label(ir: &str) -> String {
    let Some(at) = ir.find("define ").and_then(|from| Some(from + ir[from..].find("{\n")? + 2)).filter(|at| ir[*at..].starts_with(' ')) else { return ir.to_string() };
    let is_number = |one: &&str| one.trim_start_matches(|one: char| one.is_ascii_digit()).starts_with([',', ' ', ')']) && one.starts_with(|one: char| one.is_ascii_digit());
    let inputs = ir[..at].split('%').skip(1).filter(is_number).count();
    format!("{}{inputs}:\n{}", &ir[..at], &ir[at..])
}

/// All names with this sign in front: `@name` and `@"name"`.
fn names_behind(sign: char, text: &str) -> impl Iterator<Item = &str> {
    let name = |one: &'_ str| match one.strip_prefix('"') {
        Some(rest) => rest.find('"').map_or(0..0, |end| 1..end + 1),
        None => 0..one.bytes().position(|one| !crate::llvm::text::is_word(one)).unwrap_or(one.len()),
    };
    text.split(sign).skip(1).map(move |one| &one[name(one)]).filter(|one| !one.is_empty())
}

/// What the named types in this text look like.
fn collect_types(api: &LlvmApi, context: *mut c_void, text: &str, seen: &mut FxHashSet<String>, out: &mut String) {
    for name in names_behind('%', text).filter(|one| !one.bytes().all(|one| one.is_ascii_digit())) {
        if !seen.insert(name.to_string()) {
            continue;
        }
        let Ok(cname) = CString::new(name) else { continue };
        let ty = unsafe { (api.get_type_by_name)(context, cname.as_ptr()) };
        let raw = if ty.is_null() { ty as *mut c_char } else { unsafe { (api.print_type)(ty) } };
        if raw.is_null() {
            continue;
        }
        let def = unsafe { CStr::from_ptr(raw).to_string_lossy().into_owned() };
        unsafe { (api.dispose_msg)(raw) };
        if def.contains(" = type ") {
            *out += &format!("{def}\n");
        }
    }
}

/// Writes `noreturn` behind each call of a function that never comes back. Only there: other calls can share its group of attributes.
fn with_noreturn(body: &str, never_returns: impl Fn(&str) -> bool) -> String {
    let place = |line: &str| {
        let is_call = line.contains("call ") || line.contains("invoke ");
        // What gets called has a bracket behind it, and not what gets handed over
        let callee = names_behind('@', line).next().filter(|one| is_call && (line.contains(&format!("@{one}(")) || line.contains(&format!("@\"{one}\"("))))?;
        line.rfind(") #").filter(|_| never_returns(callee)).map(|at| at + 1)
    };
    let mut out = String::with_capacity(body.len());
    for line in body.lines() {
        match place(line) {
            Some(at) => out.extend([&line[..at], " noreturn", &line[at..]]),
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `#5` belongs to several, and only one of them never comes back. Whatever stands behind a call that does would count as never reached.
    #[test]
    fn only_what_never_returns_is_marked() {
        let marked = |line: &str| with_noreturn(line, |one| one == "panic").contains("noreturn");
        assert!(marked("  call void @panic(ptr %x) #5"));
        assert!(marked("  call void @\"panic\"(ptr align 8 dereferenceable(24) @text) #5"));
        assert!(marked("  invoke void @panic(ptr %x) #5"));
        for line in ["  %a = call ptr @__rust_alloc(i64 1, i64 1) #5", "  call void %by(ptr @panic) #5", "  call void @runs(ptr @panic) #5", "  call void %by(ptr dereferenceable(8) %a, ptr @panic, i8 3) #5", "  store ptr @panic, ptr %a"] {
            assert!(!marked(line), "{line}");
        }
    }

    #[test]
    fn a_block_without_a_name_gets_its_number() {
        let body = "{\n  ret void\n\n3:\n  ret void\n}\n";
        assert_eq!(fix_entry_label(&format!("; a\ndefine void @f(ptr %0, i8 %one, i64 noundef %1) #3 {body}")).lines().nth(2), Some("2:"));
        let named = "define void @f(ptr %0) {\nstart:\n  ret void\n}\n";
        assert_eq!(fix_entry_label(named), named);
    }

    #[test]
    fn alloc_shim_byte_is_provided_for_older_rust() {
        let bodies = StdBodies::new(PathBuf::new(), BitcodeIndex::default());
        assert!(bodies.mark().is_some());
        for name in ["__rust_no_alloc_shim_is_unstable", "__rust_no_alloc_shim_is_unstable_v2"] {
            let unit = bodies.find(name).unwrap_or_else(|| panic!("missing global for {name}"));
            assert!(unit.globals.iter().any(|one| &**unit.name(one.symbol) == name), "{name}: {:?}", unit.globals);
        }
    }
}
