//! The solver Z3, for whatever can't be decided by counting. It's only loaded when it's needed.

use super::terms::{FloatOp, Node, Op, Term, Terms, mask};
use super::work;
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

type Ptr = *mut c_void;

unsafe extern "C" {
    fn dlopen(name: *const c_char, how: c_int) -> Ptr;
    fn dlsym(library: Ptr, name: *const c_char) -> Ptr;
    fn dlerror() -> *const c_char;
}

/// Where somebody says, or beside this program, or where packages and `holds get-prover` put it. Without the solver, less gets decided, and nothing wrong.
fn places() -> Vec<std::path::PathBuf> {
    if let Some(named) = std::env::var_os("HOLDS_Z3") {
        return vec![named.into()];
    }
    let beside = std::env::current_exe().ok().and_then(|one| Some(one.parent()?.join("libz3.so")));
    // Only for the tests: nobody else has the folder where this was built
    #[cfg(debug_assertions)]
    let beside = beside.into_iter().chain([concat!(env!("CARGO_MANIFEST_DIR"), "/toolchain/libz3.so").into()]);
    let packed = std::env::current_exe().ok().and_then(|one| Some(one.parent()?.parent()?.join("lib/holds/libz3.so")));
    beside.into_iter().chain(packed).chain(crate::prover::place()).collect()
}

static IS_MISSING: AtomicBool = AtomicBool::new(false);

/// Somebody needed the solver, and it couldn't be loaded.
pub fn is_missing() -> bool {
    IS_MISSING.load(Ordering::Relaxed)
}

fn load() -> Option<Library> {
    let mut why = String::new();
    for one in places() {
        match load_from(&one) {
            Ok(library) => return Some(library),
            Err(said) if why.is_empty() || one.is_file() => why = said,
            Err(_) => {}
        }
    }
    IS_MISSING.store(true, Ordering::Relaxed);
    eprintln!("holds: `libz3.so` can't be loaded ({why}), so less gets decided. `holds get-prover` fetches it");
    None
}

fn last_error() -> String {
    let said = unsafe { dlerror() };
    if said.is_null() { "nobody says why".into() } else { unsafe { CStr::from_ptr(said) }.to_string_lossy().into() }
}

macro_rules! functions { ($($name:ident($($arg:ty),*) $(-> $out:ty)?;)*) => {
    #[allow(non_snake_case)]
    struct Library { $($name: unsafe extern "C" fn($($arg),*) $(-> $out)?,)* }

    fn load_from(path: &std::path::Path) -> Result<Library, String> {
        let path = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|one| one.to_string())?;
        // Every name is in z3_api.h or z3_fpa.h of the same version, with these types
        unsafe {
            // Now, and with its own symbols first: another library in this process may bring its own C++ along
            let library = dlopen(path.as_ptr(), 2 | 8);
            if library.is_null() {
                return Err(last_error());
            }
            Ok(Library { $($name: {
                let found = dlsym(library, CString::new(stringify!($name)).unwrap().as_ptr());
                if found.is_null() {
                    return Err(last_error());
                }
                std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $out)?>(found)
            },)* })
        }
    }
}; }

functions! {
    Z3_mk_config() -> Ptr;
    Z3_mk_context(Ptr) -> Ptr;
    Z3_del_config(Ptr);
    Z3_del_context(Ptr);
    Z3_set_error_handler(Ptr, Option<unsafe extern "C" fn(Ptr, c_uint)>);
    Z3_mk_string_symbol(Ptr, *const c_char) -> Ptr;
    Z3_mk_int_symbol(Ptr, c_int) -> Ptr;
    Z3_mk_tactic(Ptr, *const c_char) -> Ptr;
    Z3_tactic_inc_ref(Ptr, Ptr);
    Z3_tactic_and_then(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_solver_from_tactic(Ptr, Ptr) -> Ptr;
    Z3_solver_inc_ref(Ptr, Ptr);
    Z3_solver_dec_ref(Ptr, Ptr);
    Z3_mk_params(Ptr) -> Ptr;
    Z3_params_inc_ref(Ptr, Ptr);
    Z3_params_dec_ref(Ptr, Ptr);
    Z3_params_set_uint(Ptr, Ptr, Ptr, c_uint);
    Z3_solver_set_params(Ptr, Ptr, Ptr);
    Z3_solver_assert(Ptr, Ptr, Ptr);
    Z3_solver_check(Ptr, Ptr) -> c_int;
    Z3_solver_get_statistics(Ptr, Ptr) -> Ptr;
    Z3_stats_inc_ref(Ptr, Ptr);
    Z3_stats_dec_ref(Ptr, Ptr);
    Z3_stats_size(Ptr, Ptr) -> c_uint;
    Z3_stats_get_key(Ptr, Ptr, c_uint) -> *const c_char;
    Z3_stats_is_uint(Ptr, Ptr, c_uint) -> bool;
    Z3_stats_get_uint_value(Ptr, Ptr, c_uint) -> c_uint;
    Z3_solver_get_model(Ptr, Ptr) -> Ptr;
    Z3_model_inc_ref(Ptr, Ptr);
    Z3_model_dec_ref(Ptr, Ptr);
    Z3_model_eval(Ptr, Ptr, Ptr, bool, *mut Ptr) -> bool;
    Z3_get_numeral_string(Ptr, Ptr) -> *const c_char;
    Z3_mk_bv_sort(Ptr, c_uint) -> Ptr;
    Z3_mk_const(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_numeral(Ptr, *const c_char, Ptr) -> Ptr;
    Z3_mk_eq(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_ite(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_not(Ptr, Ptr) -> Ptr;
    Z3_mk_bvnot(Ptr, Ptr) -> Ptr;
    Z3_mk_bvadd(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvsub(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvmul(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvudiv(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvsdiv(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvurem(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvsrem(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvand(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvor(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvxor(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvshl(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvlshr(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvashr(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvult(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_bvslt(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_zero_ext(Ptr, c_uint, Ptr) -> Ptr;
    Z3_mk_sign_ext(Ptr, c_uint, Ptr) -> Ptr;
    Z3_mk_extract(Ptr, c_uint, c_uint, Ptr) -> Ptr;
    Z3_mk_concat(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_sort(Ptr, c_uint, c_uint) -> Ptr;
    Z3_mk_fpa_to_fp_bv(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_to_ieee_bv(Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_round_nearest_ties_to_even(Ptr) -> Ptr;
    Z3_mk_fpa_round_nearest_ties_to_away(Ptr) -> Ptr;
    Z3_mk_fpa_round_toward_zero(Ptr) -> Ptr;
    Z3_mk_fpa_round_toward_positive(Ptr) -> Ptr;
    Z3_mk_fpa_round_toward_negative(Ptr) -> Ptr;
    Z3_mk_fpa_add(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_sub(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_mul(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_div(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_sqrt(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_round_to_integral(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_eq(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_lt(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_leq(Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_to_fp_unsigned(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_to_fp_signed(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_to_fp_float(Ptr, Ptr, Ptr, Ptr) -> Ptr;
    Z3_mk_fpa_to_ubv(Ptr, Ptr, Ptr, c_uint) -> Ptr;
    Z3_mk_fpa_to_sbv(Ptr, Ptr, Ptr, c_uint) -> Ptr;
}

/// How much of its own work the solver gets for one question. It counts that itself, and always in the same way.
pub const MOST: c_uint = 700_000;
/// What it does with a question, one after the other. Z3 has ways of its own for each kind of question, but the one for whole numbers looks at how much memory
/// this process has and goes on differently above 300 MB. Then the same question would have another answer whenever others are at work, too.
const STEPS: [&CStr; 11] =
    [c"simplify", c"propagate-values", c"solve-eqs", c"elim-uncnstr", c"fpa2bv", c"simplify", c"propagate-values", c"solve-eqs", c"elim-uncnstr", c"bit-blast", c"sat"];
/// What each question costs in `core::work` before the solver begins, and what each term in it costs. The solver doesn't count that.
const QUESTION: usize = 6000;
const TERM: usize = 70;

/// Which file it comes from.
pub fn file() -> Option<std::path::PathBuf> {
    places().into_iter().find(|one| one.is_file())
}

fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY.get_or_init(load).as_ref()
}

thread_local! {
    /// Something went wrong since this was last set to `false`. Z3 forgets each error at the next call, so asking for it at the end isn't enough: a part
    /// of the question would be missing, or be another one.
    static HAS_FAILED: Cell<bool> = const { Cell::new(false) };
}

/// Z3 calls this at once, on the same thread.
unsafe extern "C" fn fails(_: Ptr, _: c_uint) {
    HAS_FAILED.set(true);
}

#[derive(Clone)]
pub enum Said {
    No,
    Yes(Vec<(u32, u128)>),
    Unknown,
}

/// The solver, for the questions of one proof. To begin with it takes longer than most questions do.
#[derive(Default)]
pub struct Solver {
    /// Its library, the context, and all `STEPS` in one.
    context: Option<(&'static Library, Ptr, Ptr)>,
    /// What it was asked before, how much it could do then, and what it has said. Going through a function in another way brings many of them back.
    asked: FxHashMap<Vec<Term>, (c_uint, Said)>,
    /// Has the last question come as far as the solver itself?
    has_come: bool,
}

impl Drop for Solver {
    fn drop(&mut self) {
        if let Some((z3, context, _)) = self.context.take() {
            unsafe { (z3.Z3_del_context)(context) };
        }
    }
}

impl Solver {
    /// Can all of these be true at once, for variables in their ranges? It's always asked with the same `terms`.
    pub fn can_be(&mut self, terms: &Terms, all: &[Term], most: c_uint) -> Said {
        let mut key = all.to_vec();
        key.sort_unstable();
        // For the solver, a term that stands there twice is two terms
        let size = all.iter().fold(0u32, |all, one| all.saturating_add(terms.size(*one)));
        let before = QUESTION + TERM * size as usize;
        let most = c_uint::try_from(work::left().saturating_sub(before as u64) / 2).unwrap_or(most).min(most);
        match self.asked.get(&key) {
            Some((before, said)) if *before >= most || !matches!(said, Said::Unknown) => return said.clone(),
            _ if most == 0 => return Said::Unknown, // for the solver, 0 would be no limit at all
            _ => {}
        }
        let said = self.ask(terms, all, most);
        // If the work ran out before it came to the question, nobody has asked it
        if self.has_come || !matches!(said, Said::Unknown) {
            self.asked.insert(key, (most, said.clone()));
        }
        said
    }

    fn ask(&mut self, terms: &Terms, all: &[Term], most: c_uint) -> Said {
        self.has_come = false;
        if self.context.is_none() {
            let Some(z3) = library() else { return Said::Unknown };
            unsafe {
                let config = (z3.Z3_mk_config)();
                let context = (z3.Z3_mk_context)(config);
                (z3.Z3_del_config)(config);
                (z3.Z3_set_error_handler)(context, Some(fails)); // without this, an error would end the program
                let made = |one: Ptr| (!one.is_null()).then(|| {
                    (z3.Z3_tactic_inc_ref)(context, one);
                    one
                });
                let mut steps = STEPS.iter().rev().map(|name| made((z3.Z3_mk_tactic)(context, name.as_ptr())));
                let last = steps.next().unwrap();
                let Some(steps) = steps.fold(last, |after, step| made((z3.Z3_tactic_and_then)(context, step?, after?))) else {
                    (z3.Z3_del_context)(context); // another version, which doesn't know one of them
                    return Said::Unknown;
                };
                self.context = Some((z3, context, steps));
            }
        }
        let (z3, context, steps) = self.context.unwrap();
        let mut asker = Asker { z3, context, steps, terms, made: FxHashMap::default(), can: Cell::new(true), is_rough: true, is_exact: true, has_come: false };
        // First with any number at all in place of what's hard to calculate. If it can't be even then, it can't be
        let mut said = unsafe { asker.ask(all, most) };
        if !asker.is_exact && !matches!(said, Said::No) {
            (asker.made, asker.is_rough, asker.has_come) = (FxHashMap::default(), false, false);
            said = unsafe { asker.ask(all, most) };
        }
        self.has_come = asker.has_come;
        said
    }
}

/// Something of the solver that's given back when nobody needs it any more.
struct Held(Ptr, Ptr, unsafe extern "C" fn(Ptr, Ptr));

impl Drop for Held {
    fn drop(&mut self) {
        unsafe { (self.2)(self.0, self.1) }
    }
}

struct Asker<'a> {
    z3: &'a Library,
    context: Ptr,
    steps: Ptr,
    terms: &'a Terms,
    made: FxHashMap<Term, Ptr>,
    can: Cell<bool>,
    /// What's hard to calculate can be any number.
    is_rough: bool,
    is_exact: bool,
    has_come: bool,
}

/// Solvers go through all bits of these.
fn is_hard(terms: &Terms, node: &Node) -> bool {
    match node.op {
        Op::Mul | Op::DivU | Op::DivS | Op::RemU | Op::RemS => terms.value(node.args[1]).is_none(),
        // That's how hashes get mixed, and what comes out hardly ever matters
        Op::Xor if node.width > 8 => terms.value(node.args[1]).is_none(),
        Op::Float(op) => matches!(op, FloatOp::Mul | FloatOp::Div | FloatOp::Sqrt | FloatOp::Rem),
        _ => false,
    }
}

impl Asker<'_> {
    unsafe fn ask(&mut self, all: &[Term], most: c_uint) -> Said {
        let (z3, context) = (self.z3, self.context);
        HAS_FAILED.set(false);
        unsafe {
            let one = self.number(1, 1);
            let facts: Vec<Ptr> = all.iter().map(|&fact| (z3.Z3_mk_eq)(context, self.make(fact), one)).collect();
            if !self.can.get() || work::is_out() {
                return Said::Unknown;
            }
            // Only a part of it, if that isn't the whole question
            let most = if self.is_rough && !self.is_exact { most.div_ceil(8) } else { most };
            let solver = (z3.Z3_mk_solver_from_tactic)(context, self.steps);
            (z3.Z3_solver_inc_ref)(context, solver);
            let params = (z3.Z3_mk_params)(context);
            (z3.Z3_params_inc_ref)(context, params);
            (z3.Z3_params_set_uint)(context, params, (z3.Z3_mk_string_symbol)(context, c"rlimit".as_ptr()), most);
            (z3.Z3_solver_set_params)(context, solver, params);
            (z3.Z3_params_dec_ref)(context, params);
            // It takes far more memory than the question does, so it only stays as long as this
            let _solver = Held(context, solver, z3.Z3_solver_dec_ref);
            facts.iter().for_each(|&fact| (z3.Z3_solver_assert)(context, solver, fact));
            // The terms take the range of a variable for granted, so the solver has to know it
            let vars: Vec<(Ptr, u32, u8)> = self.made.iter().filter_map(|(&one, &made)| match self.terms.node(one).op {
                Op::Var(var) => Some((made, var, self.terms.width(one))),
                _ => None,
            }).collect();
            for &(made, var, width) in &vars {
                let range = self.terms.var_range(var);
                let less = [(z3.Z3_mk_bvult)(context, made, self.number(range.low, width)), (z3.Z3_mk_bvult)(context, self.number(range.high, width), made)];
                less.iter().for_each(|&one| (z3.Z3_solver_assert)(context, solver, (z3.Z3_mk_not)(context, one)));
            }
            if HAS_FAILED.get() {
                return Said::Unknown;
            }
            let size = all.iter().map(|one| self.terms.size(*one) as usize).sum::<usize>();
            work::spend(QUESTION + TERM * size);
            let before = self.worked(solver);
            self.has_come = true;
            let answer = (z3.Z3_solver_check)(context, solver);
            work::spend(self.worked(solver).wrapping_sub(before) as usize * 2);
            match answer {
                -1 if !HAS_FAILED.get() => return Said::No,
                1 => {}
                _ => return Said::Unknown,
            }
            let model = (z3.Z3_solver_get_model)(context, solver);
            (z3.Z3_model_inc_ref)(context, model);
            let _model = Held(context, model, z3.Z3_model_dec_ref);
            let mut found = vec![];
            for (made, var, _) in vars {
                let mut value = std::ptr::null_mut();
                if !(z3.Z3_model_eval)(context, model, made, true, &mut value) {
                    return Said::Unknown;
                }
                let text = CStr::from_ptr((z3.Z3_get_numeral_string)(context, value));
                let Some(value) = text.to_str().ok().and_then(|one| one.parse().ok()) else { return Said::Unknown };
                found.push((var, value));
            }
            Said::Yes(found)
        }
    }

    /// How much it has worked in all, since it began.
    unsafe fn worked(&self, solver: Ptr) -> c_uint {
        let (z3, context) = (self.z3, self.context);
        unsafe {
            let stats = (z3.Z3_solver_get_statistics)(context, solver);
            (z3.Z3_stats_inc_ref)(context, stats);
            let _stats = Held(context, stats, z3.Z3_stats_dec_ref);
            let is_it = |at: &c_uint| CStr::from_ptr((z3.Z3_stats_get_key)(context, stats, *at)) == c"rlimit count" && (z3.Z3_stats_is_uint)(context, stats, *at);
            (0..(z3.Z3_stats_size)(context, stats)).find(is_it).map_or(0, |at| (z3.Z3_stats_get_uint_value)(context, stats, at))
        }
    }

    unsafe fn number(&self, value: u128, width: u8) -> Ptr {
        let text = CString::new(value.to_string()).unwrap();
        unsafe { (self.z3.Z3_mk_numeral)(self.context, text.as_ptr(), (self.z3.Z3_mk_bv_sort)(self.context, width as c_uint)) }
    }

    unsafe fn make(&mut self, one: Term) -> Ptr {
        if let Some(&made) = self.made.get(&one) {
            return made;
        }
        let node = *self.terms.node(one);
        // It doesn't count how long it takes to take them apart into bits
        let price = match node.op {
            _ if is_hard(self.terms, &node) => if self.is_rough { 0 } else { 100 },
            Op::Mul | Op::DivU | Op::DivS | Op::RemU | Op::RemS | Op::Float(_) => 9,
            _ => 0,
        };
        work::spend(node.width as usize * node.width as usize * price);
        if matches!(node.op, Op::Shl | Op::ShrU | Op::ShrS) {
            // Each bit gets chosen once for each bit of how far it goes. That's also where the most memory went
            let far = self.terms.everywhere(node.args[1]);
            let stages = if far.low == far.high { 0 } else { (128 - far.high.min(node.width as u128).leading_zeros()) as usize };
            work::spend(node.width as usize * stages * 50);
        }
        let (z3, context) = (self.z3, self.context);
        if self.is_rough && is_hard(self.terms, &node) {
            self.is_exact = false;
            let made = unsafe {
                // Z3 only takes numbers from 0 up to 2^30 as names, and any other one makes no name at all. Variables have the lower half of them
                (z3.Z3_mk_const)(context, (z3.Z3_mk_int_symbol)(context, (1 << 29) + self.made.len() as c_int), (z3.Z3_mk_bv_sort)(context, node.width as c_uint))
            };
            return self.keep(one, made);
        }
        let mut args = [std::ptr::null_mut(); 3];
        for at in 0..node.op.count() {
            args[at] = unsafe { self.make(node.args[at]) };
        }
        let [a, b, c] = args;
        let from = self.terms.width(node.args[0]);
        let width = node.width;
        let made = unsafe {
            let bit = |one: Ptr| (z3.Z3_mk_ite)(context, one, self.number(1, 1), self.number(0, 1));
            let zero = |width: u8| self.number(0, width);
            match node.op {
                Op::Const(value) => self.number(value, width),
                Op::Var(var) => (z3.Z3_mk_const)(context, (z3.Z3_mk_int_symbol)(context, var as c_int), (z3.Z3_mk_bv_sort)(context, width as c_uint)),
                Op::Not => (z3.Z3_mk_bvnot)(context, a),
                Op::Add => (z3.Z3_mk_bvadd)(context, a, b),
                Op::Sub => (z3.Z3_mk_bvsub)(context, a, b),
                Op::Mul => (z3.Z3_mk_bvmul)(context, a, b),
                Op::DivU => (z3.Z3_mk_bvudiv)(context, a, b),
                Op::DivS => (z3.Z3_mk_bvsdiv)(context, a, b),
                Op::RemU => (z3.Z3_mk_bvurem)(context, a, b),
                Op::RemS => (z3.Z3_mk_bvsrem)(context, a, b),
                Op::And => (z3.Z3_mk_bvand)(context, a, b),
                Op::Or => (z3.Z3_mk_bvor)(context, a, b),
                Op::Xor => (z3.Z3_mk_bvxor)(context, a, b),
                Op::Shl => (z3.Z3_mk_bvshl)(context, a, b),
                Op::ShrU => (z3.Z3_mk_bvlshr)(context, a, b),
                Op::ShrS => (z3.Z3_mk_bvashr)(context, a, b),
                Op::Eq => bit((z3.Z3_mk_eq)(context, a, b)),
                Op::LessU => bit((z3.Z3_mk_bvult)(context, a, b)),
                Op::LessS => bit((z3.Z3_mk_bvslt)(context, a, b)),
                Op::If => (z3.Z3_mk_ite)(context, (z3.Z3_mk_eq)(context, a, self.number(1, 1)), b, c),
                Op::WiderU => (z3.Z3_mk_zero_ext)(context, (width - from) as c_uint, a),
                Op::WiderS => (z3.Z3_mk_sign_ext)(context, (width - from) as c_uint, a),
                Op::Cut(at) => (z3.Z3_mk_extract)(context, (at + width - 1) as c_uint, at as c_uint, a),
                Op::Join => (z3.Z3_mk_concat)(context, a, b),
                Op::Ones => {
                    let bits = (0..from as c_uint).map(|at| {
                        let bit = (z3.Z3_mk_extract)(context, at, at, a);
                        if width == 1 { bit } else { (z3.Z3_mk_zero_ext)(context, width as c_uint - 1, bit) }
                    });
                    bits.reduce(|all, one| (z3.Z3_mk_bvadd)(context, all, one)).unwrap()
                }
                // The lowest bit is asked first, so the highest one that's set has the last word
                Op::Leading => (0..from).fold(self.number(from as u128, width), |all, at| {
                    let bit = (z3.Z3_mk_extract)(context, at as c_uint, at as c_uint, a);
                    let is_set = (z3.Z3_mk_eq)(context, bit, self.number(1, 1));
                    (z3.Z3_mk_ite)(context, is_set, self.number((from - 1 - at) as u128, width), all)
                }),
                Op::Reversed => {
                    let bits = (0..from as c_uint).map(|at| (z3.Z3_mk_extract)(context, at, at, a));
                    bits.reduce(|all, one| (z3.Z3_mk_concat)(context, all, one)).unwrap()
                }
                Op::AnyNan => {
                    let a = (z3.Z3_mk_fpa_to_fp_bv)(context, a, if width == 32 { (z3.Z3_mk_fpa_sort)(context, 8, 24) } else { (z3.Z3_mk_fpa_sort)(context, 11, 53) });
                    (z3.Z3_mk_ite)(context, (z3.Z3_mk_fpa_eq)(context, a, a), args[0], b)
                }
                Op::Float(op) => {
                    let sort = |width: u8| if width == 32 { (z3.Z3_mk_fpa_sort)(context, 8, 24) } else { (z3.Z3_mk_fpa_sort)(context, 11, 53) };
                    let float = |bits: Ptr| (z3.Z3_mk_fpa_to_fp_bv)(context, bits, sort(from));
                    let nearest = (z3.Z3_mk_fpa_round_nearest_ties_to_even)(context);
                    let round = |how: Ptr| (z3.Z3_mk_fpa_round_to_integral)(context, how, float(a));
                    let float = match op {
                        FloatOp::Eq => return self.keep(one, bit((z3.Z3_mk_fpa_eq)(context, float(a), float(b)))),
                        FloatOp::Less => return self.keep(one, bit((z3.Z3_mk_fpa_lt)(context, float(a), float(b)))),
                        FloatOp::LessOrEq => return self.keep(one, bit((z3.Z3_mk_fpa_leq)(context, float(a), float(b)))),
                        // What doesn't fit ends at the nearest number that does, and what's no number is 0
                        FloatOp::ToU | FloatOp::ToS => {
                            let is_signed = op == FloatOp::ToS;
                            let bits = width - is_signed as u8;
                            let (most, least) = (mask(bits), if is_signed { mask(bits) + 1 } else { 0 });
                            // 2 to the power of `bits` is always one of these decimals, or more than all of them
                            let end = 2f64.powi(bits as i32);
                            let [high, low] = [end, if is_signed { -end } else { 0.0 }].map(|end| float(self.number(if from == 32 { (end as f32).to_bits() as u128 } else { end.to_bits() as u128 }, from)));
                            let cut = (z3.Z3_mk_fpa_round_toward_zero)(context);
                            let to = if is_signed { z3.Z3_mk_fpa_to_sbv } else { z3.Z3_mk_fpa_to_ubv };
                            let whole = to(context, cut, float(a), width as c_uint);
                            let (is_low, is_below) = ((z3.Z3_mk_fpa_leq)(context, float(a), low), (z3.Z3_mk_fpa_lt)(context, float(a), high));
                            let below = (z3.Z3_mk_ite)(context, is_low, self.number(least, width), whole);
                            let is_nan = (z3.Z3_mk_not)(context, (z3.Z3_mk_fpa_eq)(context, float(a), float(a)));
                            let above = (z3.Z3_mk_ite)(context, is_nan, zero(width), self.number(most, width));
                            return self.keep(one, (z3.Z3_mk_ite)(context, is_below, below, above));
                        }
                        // Z3 means another remainder
                        FloatOp::Rem => {
                            self.can.set(false);
                            return zero(width);
                        }
                        FloatOp::Add => (z3.Z3_mk_fpa_add)(context, nearest, float(a), float(b)),
                        FloatOp::Sub => (z3.Z3_mk_fpa_sub)(context, nearest, float(a), float(b)),
                        FloatOp::Mul => (z3.Z3_mk_fpa_mul)(context, nearest, float(a), float(b)),
                        FloatOp::Div => (z3.Z3_mk_fpa_div)(context, nearest, float(a), float(b)),
                        FloatOp::Sqrt => (z3.Z3_mk_fpa_sqrt)(context, nearest, float(a)),
                        FloatOp::Floor => round((z3.Z3_mk_fpa_round_toward_negative)(context)),
                        FloatOp::Ceil => round((z3.Z3_mk_fpa_round_toward_positive)(context)),
                        FloatOp::Trunc => round((z3.Z3_mk_fpa_round_toward_zero)(context)),
                        FloatOp::Round => round((z3.Z3_mk_fpa_round_nearest_ties_to_away)(context)),
                        FloatOp::RoundEven => round(nearest),
                        FloatOp::FromU => (z3.Z3_mk_fpa_to_fp_unsigned)(context, nearest, a, sort(width)),
                        FloatOp::FromS => (z3.Z3_mk_fpa_to_fp_signed)(context, nearest, a, sort(width)),
                        FloatOp::ToFloat => (z3.Z3_mk_fpa_to_fp_float)(context, nearest, float(a), sort(width)),
                    };
                    (z3.Z3_mk_fpa_to_ieee_bv)(context, float)
                }
            }
        };
        self.keep(one, made)
    }

    fn keep(&mut self, one: Term, made: Ptr) -> Ptr {
        self.made.insert(one, made);
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::terms::Range;

    /// Asked roughly, two things that are hard to calculate are two numbers, and not the same one.
    #[test]
    fn hard_ones_are_told_apart() {
        let mut terms = Terms::new();
        let (a, b) = (terms.var(32, Range::all(32)), terms.var(32, Range::all(32)));
        let (product, rest) = (terms.make(Op::Mul, 32, &[a, b]), terms.make(Op::DivS, 32, &[a, b]));
        let is_less = terms.make(Op::LessS, 1, &[rest, product]);
        let facts = [terms.is(a, 9), terms.is(b, 9), is_less];
        assert!(matches!(Solver::default().can_be(&terms, &facts, 4_000_000), Said::Yes(_)));
    }

    /// A question that nobody has come to is still open.
    #[test]
    fn what_was_never_asked_is_not_known() {
        let mut terms = Terms::new();
        let (a, b, mut solver) = (terms.var(64, Range::all(64)), terms.var(64, Range::all(64)), Solver::default());
        let product = terms.make(Op::Mul, 64, &[a, b]);
        let facts = [terms.is(product, 15), terms.is(a, 3)];
        assert!(matches!(work::apart(100_000, || solver.can_be(&terms, &facts, 4_000)).0, Said::Unknown));
        assert!(matches!(work::apart(50_000_000, || solver.can_be(&terms, &facts, 4_000_000)).0, Said::Yes(_)));
    }

    /// Some errors make nothing but a missing name, and everything behind them goes well again. They mustn't be forgotten.
    #[test]
    fn errors_are_not_forgotten() {
        let mut terms = Terms::new();
        let (one, mut solver) = (terms.var(8, Range::all(8)), Solver::default());
        let fact = [terms.is(one, 3)];
        assert!(matches!(solver.can_be(&terms, &fact, 4_000_000), Said::Yes(_)));
        assert!(!HAS_FAILED.get());
        let (z3, context, _) = solver.context.unwrap();
        unsafe {
            (z3.Z3_mk_int_symbol)(context, -1);
            (z3.Z3_mk_bv_sort)(context, 8);
        }
        assert!(HAS_FAILED.get());
        assert!(matches!(solver.can_be(&terms, &fact, 5_000_000), Said::Yes(_)));
    }

    /// The solver has to mean the same as `calculate` with every operation, or a proof would be about something else.
    #[test]
    fn means_the_same_1() {
        means_the_same(0);
    }

    #[test]
    fn means_the_same_2() {
        means_the_same(1);
    }

    #[test]
    fn means_the_same_3() {
        means_the_same(2);
    }

    #[test]
    fn means_the_same_4() {
        means_the_same(3);
    }

    /// Every fourth operation, from this one on.
    fn means_the_same(from_here: usize) {
        let floats = [1.5f32, -0.0, 0.0, 3.0e9, -2.5, f32::INFINITY, 1e-40, 16777217.0].map(|one| one.to_bits() as u128);
        let numbers = [0u128, 1, 7, 0x80000000, 0xffffffff, 12345, 0x7fffffff, 40];
        use FloatOp::*;
        let two = [Op::Add, Op::Sub, Op::Mul, Op::DivU, Op::DivS, Op::RemU, Op::RemS, Op::And, Op::Or, Op::Xor, Op::Shl, Op::ShrU, Op::ShrS, Op::Eq, Op::LessU, Op::LessS, Op::Join];
        let one = [Op::Not, Op::WiderU, Op::WiderS, Op::Cut(5), Op::Ones, Op::Leading, Op::Reversed];
        let two_f = [Add, Sub, Mul, Div, Eq, Less, LessOrEq].map(Op::Float);
        let one_f = [Sqrt, Floor, Ceil, Trunc, Round, RoundEven, ToFloat, ToU, ToS].map(Op::Float);
        let from = [FromU, FromS].map(Op::Float);
        let ops = two.iter().chain(&one).chain(&two_f).chain(&one_f).chain(&from);
        for &op in ops.skip(from_here).step_by(4) {
            let inputs = if matches!(op, Op::Float(_)) && !from.contains(&op) { floats } else { numbers };
            let mut terms = Terms::new();
            let (a, b) = (terms.var(32, Range::all(32)), terms.var(32, Range::all(32)));
            let width = match op {
                Op::Eq | Op::LessU | Op::LessS | Op::Float(Eq | Less | LessOrEq) => 1,
                Op::WiderU | Op::WiderS | Op::Join | Op::Float(ToFloat) => 64,
                Op::Cut(_) => 20,
                _ => 32,
            };
            let made = terms.make(op, width, &[a, b][..op.count()]);
            let mut is_wrong = terms.no();
            for (x, y) in inputs.into_iter().flat_map(|x| inputs.into_iter().map(move |y| (x, y))) {
                let value = super::super::terms::calculate(op, width, 32, 32, [x, y, 0]);
                if width == 32 && matches!(op, Op::Float(_)) && f32::from_bits(value as u32).is_nan() {
                    continue; // whichever NaN it is
                }
                let (is_x, is_y, same) = (terms.is(a, x), terms.is(b, y), terms.is(made, value));
                let (here, other) = (terms.and(is_x, is_y), terms.not(same));
                let wrong = terms.and(here, other);
                is_wrong = terms.or(is_wrong, wrong);
            }
            let mut solver = Solver::default();
            assert!(matches!(solver.can_be(&terms, &[is_wrong], 4_000_000), Said::No), "{op:?}");
            let seven = terms.is(a, 7);
            assert!(matches!(solver.can_be(&terms, &[seven], 4_000_000), Said::Yes(values) if values == [(0, 7)]));
        }
    }
}
