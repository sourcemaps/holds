//! The one door to Z3. Nothing outside of this file can call it: its functions are in `Library`, and that's only known here.
//!
//! Whoever asks something gets a `Result`. Z3 makes nothing but a missing name or a missing part out of some errors, goes on with that, and forgets the error at the next call. What it
//! proves then is about another question (core-found, 30 December: two products were the same number for it). So each call looks whether it went wrong, and nobody gets hold
//! of anything behind an error. Giving something back can go wrong as well, and nobody waits for a `Result` there. Such an error stays until somebody gets an `Err` for it: that's the
//! only way to clear one, and a question looks once more when all that it's made of has been given back. All names are given in here, so that no two things get the same one by mistake.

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
pub fn places() -> Vec<std::path::PathBuf> {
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

fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY.get_or_init(load).as_ref()
}

thread_local! {
    /// Z3 has said that something went wrong, and nobody has got an `Err` for that yet.
    static IS_WRONG: Cell<bool> = const { Cell::new(false) };
}

/// Z3 calls this at once, on the same thread.
unsafe extern "C" fn hear(_: Ptr, _: c_uint) {
    IS_WRONG.set(true);
}

/// An `Err` if any error is left at the end that nobody has got one for, whatever came out otherwise. What's left from outside belongs to somebody else: it doesn't count in here, and it's
/// there again behind it, also if this breaks down.
fn to_the_end<R>(work: impl FnOnce() -> Done<R>) -> Done<R> {
    struct Outside(bool);
    impl Drop for Outside {
        fn drop(&mut self) {
            IS_WRONG.set(self.0);
        }
    }
    let _outside = Outside(IS_WRONG.replace(false));
    let said = work();
    if IS_WRONG.get() { Err(Failed) } else { said }
}

/// Something went wrong, so there's no answer to this question. It doesn't matter what it was: nobody can do anything else about it.
#[derive(Clone, Copy, Debug)]
pub struct Failed;

pub type Done<T> = Result<T, Failed>;

/// Some bits, in the question that has made them.
#[derive(Clone, Copy)]
pub struct Bits(Ptr);
/// Yes or no. For Z3 that's something else than one bit.
#[derive(Clone, Copy)]
pub struct Truth(Ptr);
/// A number with a point in it.
#[derive(Clone, Copy)]
pub struct Float(Ptr);
/// How large such a number is.
#[derive(Clone, Copy)]
pub struct Size(Ptr);
/// Where it goes if it doesn't fit.
#[derive(Clone, Copy)]
pub struct Rounding(Ptr);

/// What can go over to Z3, and come back.
trait Crosses { type Raw; fn raw(self) -> Self::Raw; }
trait Comes: Sized { fn made(one: Ptr) -> Self; }
macro_rules! crosses { ($($one:ident)*) => { $(
    impl Crosses for $one { type Raw = Ptr; fn raw(self) -> Ptr { self.0 } }
    impl Comes for $one { fn made(one: Ptr) -> Self { $one(one) } }
)* }; }
crosses! { Bits Truth Float Size Rounding }
impl Crosses for c_uint { type Raw = c_uint; fn raw(self) -> c_uint { self } }

/// Z3 with all that it needs before anybody can ask it something: its library, a context, and the steps that it takes with each question. To make it takes longer than most questions do.
pub struct Door {
    z3: &'static Library,
    context: Ptr,
    steps: Ptr,
}

impl Drop for Door {
    fn drop(&mut self) {
        unsafe { (self.z3.Z3_del_context)(self.context) };
    }
}

impl Door {
    /// None: there's no Z3 here, or another version, which doesn't know one of these steps.
    pub fn open(steps: &[&CStr]) -> Option<Door> {
        Door::with(library()?, steps)
    }

    fn with(z3: &'static Library, steps: &[&CStr]) -> Option<Door> {
        let context = unsafe {
            let config = (z3.Z3_mk_config)().and_there().ok()?;
            let context = (z3.Z3_mk_context)(config);
            (z3.Z3_del_config)(config);
            let context = context.and_there().ok()?;
            (z3.Z3_set_error_handler)(context, Some(hear)); // without this, an error would end the program
            context
        };
        let mut door = Door { z3, context, steps: std::ptr::null_mut() };
        let made = |one: Done<Ptr>| one.and_then(|one| door.call(|z3, context| unsafe { (z3.Z3_tactic_inc_ref)(context, one) }).map(|()| one));
        let all = to_the_end(|| {
            let mut steps = steps.iter().rev().map(|name| made(door.make(|z3, context| unsafe { (z3.Z3_mk_tactic)(context, name.as_ptr()) })));
            let last = steps.next().ok_or(Failed)?;
            steps.fold(last, |after, step| {
                let (step, after) = (step?, after?);
                made(door.make(|z3, context| unsafe { (z3.Z3_tactic_and_then)(context, step, after) }))
            })
        });
        door.steps = all.ok()?;
        Some(door)
    }

    /// The only place where anything of Z3 gets called, but for what begins and ends it, and it always looks whether that went well.
    /// With an error that nobody has got an `Err` for yet, it isn't even called, and that `Err` comes in its place. Whoever uses a pointer of Z3's does that behind this, and not in `what`.
    fn call<R>(&self, what: impl FnOnce(&Library, Ptr) -> R) -> Done<R> {
        let said = (!IS_WRONG.get()).then(|| what(self.z3, self.context));
        // Handing out an `Err` is what clears an error, and nothing else does
        if IS_WRONG.replace(false) { Err(Failed) } else { said.ok_or(Failed) }
    }

    /// The same for something that gets made, and then it has to be there.
    fn make(&self, what: impl FnOnce(&Library, Ptr) -> Ptr) -> Done<Ptr> {
        self.call(what)?.and_there()
    }

    /// What one of Z3's own texts says. It's only there until the next call.
    fn text<R>(&self, what: impl FnOnce(&Library, Ptr) -> *const c_char, read: impl FnOnce(&CStr) -> R) -> Done<R> {
        let text = self.make(|z3, context| what(z3, context).cast_mut().cast())?;
        Ok(read(unsafe { CStr::from_ptr(text.cast()) }))
    }

    /// Everything about one question, and nothing of it can get out of here. So all of it has been given back when this looks for the last time whether anything went wrong.
    pub fn question<R>(&self, about: impl FnOnce(Question<'_>) -> Done<R>) -> Done<R> {
        to_the_end(|| about(Question { door: self, names: Cell::new(FIRST) }))
    }
}

trait AndThere: Sized { fn and_there(self) -> Done<Self>; }
impl AndThere for Ptr {
    fn and_there(self) -> Done<Ptr> {
        if self.is_null() { Err(Failed) } else { Ok(self) }
    }
}

/// Z3 promises that it takes the numbers from 0 up to 2^30 as names, and one below 0 makes no name at all. The variables of a question have the lower half of them, and what it makes up itself the upper one.
const FIRST: c_int = 1 << 29;

/// Everything that one question is made of.
pub struct Question<'a> {
    door: &'a Door,
    /// The next name for something that has none of its own.
    names: Cell<c_int>,
}

/// What Z3 makes out of other things, in its own words.
macro_rules! makes { ($($name:ident = $z3:ident($($one:ident: $kind:ty),*) -> $out:ty;)*) => {
    impl Question<'_> { $(
        pub fn $name(&self, $($one: $kind),*) -> Done<$out> {
            self.door.make(|z3, context| unsafe { (z3.$z3)(context, $($one.raw()),*) }).map(<$out>::made)
        }
    )* }
}; }

makes! {
    size = Z3_mk_fpa_sort(exponent: c_uint, digits: c_uint) -> Size;
    is = Z3_mk_eq(a: Bits, b: Bits) -> Truth;
    isnt = Z3_mk_not(a: Truth) -> Truth;
    choose = Z3_mk_ite(is: Truth, a: Bits, b: Bits) -> Bits;
    not = Z3_mk_bvnot(a: Bits) -> Bits;
    add = Z3_mk_bvadd(a: Bits, b: Bits) -> Bits;
    sub = Z3_mk_bvsub(a: Bits, b: Bits) -> Bits;
    mul = Z3_mk_bvmul(a: Bits, b: Bits) -> Bits;
    div_u = Z3_mk_bvudiv(a: Bits, b: Bits) -> Bits;
    div_s = Z3_mk_bvsdiv(a: Bits, b: Bits) -> Bits;
    rem_u = Z3_mk_bvurem(a: Bits, b: Bits) -> Bits;
    rem_s = Z3_mk_bvsrem(a: Bits, b: Bits) -> Bits;
    and = Z3_mk_bvand(a: Bits, b: Bits) -> Bits;
    or = Z3_mk_bvor(a: Bits, b: Bits) -> Bits;
    xor = Z3_mk_bvxor(a: Bits, b: Bits) -> Bits;
    shl = Z3_mk_bvshl(a: Bits, b: Bits) -> Bits;
    shr_u = Z3_mk_bvlshr(a: Bits, b: Bits) -> Bits;
    shr_s = Z3_mk_bvashr(a: Bits, b: Bits) -> Bits;
    less_u = Z3_mk_bvult(a: Bits, b: Bits) -> Truth;
    less_s = Z3_mk_bvslt(a: Bits, b: Bits) -> Truth;
    wider_u = Z3_mk_zero_ext(more: c_uint, a: Bits) -> Bits;
    wider_s = Z3_mk_sign_ext(more: c_uint, a: Bits) -> Bits;
    cut = Z3_mk_extract(high: c_uint, low: c_uint, a: Bits) -> Bits;
    join = Z3_mk_concat(a: Bits, b: Bits) -> Bits;
    float = Z3_mk_fpa_to_fp_bv(a: Bits, size: Size) -> Float;
    bits = Z3_mk_fpa_to_ieee_bv(a: Float) -> Bits;
    to_even = Z3_mk_fpa_round_nearest_ties_to_even() -> Rounding;
    to_away = Z3_mk_fpa_round_nearest_ties_to_away() -> Rounding;
    to_zero = Z3_mk_fpa_round_toward_zero() -> Rounding;
    to_above = Z3_mk_fpa_round_toward_positive() -> Rounding;
    to_below = Z3_mk_fpa_round_toward_negative() -> Rounding;
    float_add = Z3_mk_fpa_add(how: Rounding, a: Float, b: Float) -> Float;
    float_sub = Z3_mk_fpa_sub(how: Rounding, a: Float, b: Float) -> Float;
    float_mul = Z3_mk_fpa_mul(how: Rounding, a: Float, b: Float) -> Float;
    float_div = Z3_mk_fpa_div(how: Rounding, a: Float, b: Float) -> Float;
    float_sqrt = Z3_mk_fpa_sqrt(how: Rounding, a: Float) -> Float;
    float_whole = Z3_mk_fpa_round_to_integral(how: Rounding, a: Float) -> Float;
    float_is = Z3_mk_fpa_eq(a: Float, b: Float) -> Truth;
    float_less = Z3_mk_fpa_lt(a: Float, b: Float) -> Truth;
    float_less_or_is = Z3_mk_fpa_leq(a: Float, b: Float) -> Truth;
    float_from_u = Z3_mk_fpa_to_fp_unsigned(how: Rounding, a: Bits, size: Size) -> Float;
    float_from_s = Z3_mk_fpa_to_fp_signed(how: Rounding, a: Bits, size: Size) -> Float;
    float_from_float = Z3_mk_fpa_to_fp_float(how: Rounding, a: Float, size: Size) -> Float;
    float_to_u = Z3_mk_fpa_to_ubv(how: Rounding, a: Float, width: c_uint) -> Bits;
    float_to_s = Z3_mk_fpa_to_sbv(how: Rounding, a: Float, width: c_uint) -> Bits;
}

impl<'a> Question<'a> {
    pub fn number(&self, value: u128, width: u8) -> Done<Bits> {
        let text = CString::new(value.to_string()).map_err(|_| Failed)?;
        let sort = self.sort(width)?;
        self.door.make(|z3, context| unsafe { (z3.Z3_mk_numeral)(context, text.as_ptr(), sort) }).map(Bits)
    }

    /// The variable with this number. Two with the same number are one and the same.
    pub fn variable(&self, number: u32, width: u8) -> Done<Bits> {
        let name = c_int::try_from(number).ok().filter(|one| *one < FIRST).ok_or(Failed)?;
        self.named(name, width)
    }

    /// Any bits at all, and each time other ones. `at`: how many things whoever asks has made already. It goes into the name, since Z3 goes through a question in another way if the names in
    /// it are others, and then it takes more or less work. Whatever that number is, no name is given twice.
    pub fn anything(&self, at: usize, width: u8) -> Done<Bits> {
        let name = c_int::try_from(at).ok().and_then(|at| FIRST.checked_add(at)).ok_or(Failed)?.max(self.names.get());
        self.names.set(name.checked_add(1).ok_or(Failed)?);
        self.named(name, width)
    }

    fn named(&self, name: c_int, width: u8) -> Done<Bits> {
        let name = self.door.make(|z3, context| unsafe { (z3.Z3_mk_int_symbol)(context, name) })?;
        let sort = self.sort(width)?;
        self.door.make(|z3, context| unsafe { (z3.Z3_mk_const)(context, name, sort) }).map(Bits)
    }

    fn sort(&self, width: u8) -> Done<Ptr> {
        self.door.make(|z3, context| unsafe { (z3.Z3_mk_bv_sort)(context, width as c_uint) })
    }

    /// Who answers it, with so much work of its own at most. It takes far more memory than the question does, so nobody should keep it for long.
    pub fn solver(&'a self, most: c_uint) -> Done<Asked<'a>> {
        let door = self.door;
        let solver = door.make(|z3, context| unsafe { (z3.Z3_mk_solver_from_tactic)(context, door.steps) })?;
        let solver = Held::new(door, solver, |z3| (z3.Z3_solver_inc_ref, z3.Z3_solver_dec_ref))?;
        let limits = door.make(|z3, context| unsafe { (z3.Z3_mk_params)(context) })?;
        let limits = Held::new(door, limits, |z3| (z3.Z3_params_inc_ref, z3.Z3_params_dec_ref))?;
        let name = door.make(|z3, context| unsafe { (z3.Z3_mk_string_symbol)(context, c"rlimit".as_ptr()) })?;
        door.call(|z3, context| unsafe { (z3.Z3_params_set_uint)(context, limits.one, name, most) })?;
        door.call(|z3, context| unsafe { (z3.Z3_solver_set_params)(context, solver.one, limits.one) })?;
        Ok(Asked { solver })
    }
}

/// Something of Z3's that's given back when nobody needs it any more.
struct Held<'a> {
    door: &'a Door,
    one: Ptr,
    back: Counts,
}

type Counts = unsafe extern "C" fn(Ptr, Ptr);

impl<'a> Held<'a> {
    fn new(door: &'a Door, one: Ptr, how: impl FnOnce(&Library) -> (Counts, Counts)) -> Done<Self> {
        let (take, back) = how(door.z3);
        door.call(|_, context| unsafe { take(context, one) })?;
        Ok(Held { door, one, back })
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        unsafe { (self.back)(self.door.context, self.one) }
    }
}

/// A solver, and what it has been told so far. Each thing that it's told takes it away and gives it back only if that went well. So nobody can pass over an error and ask all the same, and
/// no lint has to see to that.
pub struct Asked<'a> {
    solver: Held<'a>,
}

pub enum Answer<'a> {
    No,
    Yes(Example<'a>),
    /// That took more than it may.
    Unknown,
}

impl<'a> Asked<'a> {
    pub fn holds(self, one: Truth) -> Done<Self> {
        self.solver.door.call(|z3, context| unsafe { (z3.Z3_solver_assert)(context, self.solver.one, one.0) })?;
        Ok(self)
    }

    /// Can all of it be true at once? And how much it has worked for that, also if it went wrong then. An error in place of both: nobody has come as far as to ask.
    pub fn can_be(self) -> Done<(c_uint, Done<Answer<'a>>)> {
        let before = self.worked()?;
        let said = self.solver.door.call(|z3, context| unsafe { (z3.Z3_solver_check)(context, self.solver.one) });
        let Ok(after) = self.worked() else { return Ok((0, Err(Failed))) };
        Ok((after.wrapping_sub(before), said.and_then(|said| match said {
            1 => self.example().map(Answer::Yes),
            -1 => Ok(Answer::No),
            _ => Ok(Answer::Unknown),
        })))
    }

    /// How much it has worked in all, since it began.
    fn worked(&self) -> Done<c_uint> {
        let door = self.solver.door;
        let all = door.make(|z3, context| unsafe { (z3.Z3_solver_get_statistics)(context, self.solver.one) })?;
        let all = Held::new(door, all, |z3| (z3.Z3_stats_inc_ref, z3.Z3_stats_dec_ref))?;
        for at in 0..door.call(|z3, context| unsafe { (z3.Z3_stats_size)(context, all.one) })? {
            let is_it = door.text(|z3, context| unsafe { (z3.Z3_stats_get_key)(context, all.one, at) }, |name| name == c"rlimit count")?;
            if is_it && door.call(|z3, context| unsafe { (z3.Z3_stats_is_uint)(context, all.one, at) })? {
                return door.call(|z3, context| unsafe { (z3.Z3_stats_get_uint_value)(context, all.one, at) });
            }
        }
        Ok(0)
    }

    fn example(self) -> Done<Example<'a>> {
        let door = self.solver.door;
        let model = door.make(|z3, context| unsafe { (z3.Z3_solver_get_model)(context, self.solver.one) })?;
        Ok(Example { model: Held::new(door, model, |z3| (z3.Z3_model_inc_ref, z3.Z3_model_dec_ref))?, _solver: self })
    }
}

/// With which values it can be.
pub struct Example<'a> {
    model: Held<'a>,
    _solver: Asked<'a>,
}

impl Example<'_> {
    pub fn value(&self, one: Bits) -> Done<u128> {
        let (door, mut value) = (self.model.door, std::ptr::null_mut());
        if !door.call(|z3, context| unsafe { (z3.Z3_model_eval)(context, self.model.one, one.0, true, &mut value) })? {
            return Err(Failed);
        }
        let value = value.and_there()?;
        door.text(|z3, context| unsafe { (z3.Z3_get_numeral_string)(context, value) }, |text| text.to_str().ok()?.parse().ok())?.ok_or(Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: [&CStr; 3] = [c"simplify", c"bit-blast", c"sat"];

    /// Can the variable 0 be 9 and, if not `is_possible`, 8 as well? With its value.
    fn nine(question: &Question, is_possible: bool) -> Done<Option<u128>> {
        let (a, other) = (question.variable(0, 8)?, if is_possible { 9 } else { 8 });
        let solver = question.solver(100_000)?.holds(question.is(a, question.number(9, 8)?)?)?.holds(question.is(a, question.number(other, 8)?)?)?;
        match solver.can_be()?.1? {
            Answer::Yes(example) => example.value(a).map(Some),
            Answer::No => Ok(None),
            Answer::Unknown => Err(Failed),
        }
    }
    fn is_healthy(door: &Door) -> bool {
        matches!((door.question(|one| nine(&one, true)), door.question(|one| nine(&one, false))), (Ok(Some(9)), Ok(None)))
    }

    /// Some errors make nothing but a missing name, and everything behind them goes well again. They mustn't be forgotten, and not be held against the next one either.
    #[test]
    fn each_call_says_whether_it_went_wrong() {
        let door = Door::open(&STEPS).unwrap();
        // Z3 itself makes a name out of it that isn't one, and goes on with that
        assert!(door.call(|z3, context| unsafe { (z3.Z3_mk_int_symbol)(context, -1) }).is_err());
        assert!(door.call(|z3, context| unsafe { (z3.Z3_mk_int_symbol)(context, 1); (z3.Z3_mk_int_symbol)(context, -1); (z3.Z3_mk_bv_sort)(context, 8) }).is_err());
        assert!(is_healthy(&door));
        door.question(|question| {
            assert!(question.named(-1, 8).is_err() && question.variable(u32::MAX, 8).is_err() && question.variable(FIRST as u32, 8).is_err());
            assert!(question.variable(3, 8).is_ok() && question.anything(0, 8).is_ok());
            // Bits of two sizes can't be added
            assert!(question.number(1, 8).is_ok_and(|a| question.number(1, 16).is_ok_and(|b| question.add(a, b).is_err() && question.add(a, a).is_ok())));
            // Whoever has got an `Err` can go on and ask the solver
            assert!(matches!((nine(&question, true), nine(&question, false)), (Ok(Some(9)), Ok(None))));
            Ok(())
        }).unwrap();
        assert!(is_healthy(&door));
        assert!(Door::open(&[c"simplify", c"nobody knows this"]).is_none() && Door::open(&[]).is_none());
    }

    /// An error that nobody has got an `Err` for, as giving something back leaves it behind.
    fn leave_one(context: Ptr) {
        unsafe { (library().unwrap().Z3_mk_int_symbol)(context, -1) };
    }

    #[test]
    fn an_error_stays_until_somebody_gets_it() {
        let door = Door::open(&STEPS).unwrap();
        for is_possible in [true, false] {
            // Before the question, and as the very last thing in it
            assert!(door.question(|one| { leave_one(door.context); nine(&one, is_possible) }).is_err());
            assert!(door.question(|one| { let said = nine(&one, is_possible); leave_one(door.context); said }).is_err());
            assert!(is_healthy(&door));
        }
        // The next call doesn't clear it but brings it, and it doesn't do anything else
        assert!(door.question(|_| { leave_one(door.context); Ok(door.call(|_, _| unreachable!()).is_err() && door.call(|_, _| ()).is_ok()) }).unwrap());
        // One question within another, and one that breaks down, clear nothing of anybody else's
        assert!(door.question(|_| { leave_one(door.context); assert!(is_healthy(&door)); Ok(()) }).is_err());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| door.question(|_| -> Done<()> { leave_one(door.context); panic!("on purpose") }))).is_err());
        assert!(!IS_WRONG.get() && is_healthy(&door));
    }

    thread_local! {
        /// How many more things get given back before it goes wrong once.
        static GOOD: Cell<usize> = const { Cell::new(usize::MAX) };
    }

    /// Whatever goes wrong while something is given back: there's no answer then, and the next question is a healthy one.
    #[test]
    fn nothing_is_given_back_wrong_without_a_word() {
        macro_rules! sometimes_wrong { ($z3:ident: $($name:ident)*) => { $({
            unsafe extern "C" fn back(context: Ptr, one: Ptr) {
                unsafe { (library().unwrap().$name)(context, one) };
                let good = GOOD.get();
                GOOD.set(good.wrapping_sub(1));
                if good == 0 {
                    leave_one(context);
                }
            }
            $z3.$name = back;
        })* }; }
        let mut z3 = load().unwrap();
        sometimes_wrong!(z3: Z3_params_dec_ref Z3_stats_dec_ref Z3_model_dec_ref Z3_solver_dec_ref);
        let door = Door::with(Box::leak(Box::new(z3)), &STEPS).unwrap();
        // The limits, how much it had worked before and after, perhaps the example, and the solver
        for (is_possible, many) in [(true, 5), (false, 4)] {
            for at in 0..=many {
                GOOD.set(at);
                assert_eq!(door.question(|one| nine(&one, is_possible)).is_err(), at < many, "{is_possible} {at}");
                GOOD.set(usize::MAX);
                assert!(is_healthy(&door), "{is_possible} {at}");
            }
        }
    }

    /// Nobody uses a pointer before it's clear that it is one: an error comes with null.
    #[test]
    fn no_pointer_is_used_behind_an_error() {
        unsafe extern "C" fn no_name(context: Ptr, _: Ptr, _: c_uint) -> *const c_char { leave_one(context); std::ptr::null() }
        unsafe extern "C" fn no_text(context: Ptr, _: Ptr) -> *const c_char { leave_one(context); std::ptr::null() }
        unsafe extern "C" fn nothing(_: Ptr, _: Ptr) -> *const c_char { std::ptr::null() }
        unsafe extern "C" fn no_config() -> Ptr { std::ptr::null_mut() }
        unsafe extern "C" fn no_context(_: Ptr) -> Ptr { std::ptr::null_mut() }
        let with = |change: fn(&mut Library)| { let mut z3 = load().unwrap(); change(&mut z3); Door::with(Box::leak(Box::new(z3)), &STEPS) };
        for change in [|z3: &mut Library| z3.Z3_stats_get_key = no_name, |z3: &mut Library| z3.Z3_get_numeral_string = no_text, |z3: &mut Library| z3.Z3_get_numeral_string = nothing] {
            assert!(with(change).unwrap().question(|one| nine(&one, true)).is_err());
        }
        assert!(with(|z3| z3.Z3_mk_config = no_config).is_none() && with(|z3| z3.Z3_mk_context = no_context).is_none());
    }

    /// Everything that gets a name of its own is another thing than whatever has one already, also than a variable.
    #[test]
    fn no_name_is_given_twice() {
        let door = Door::open(&STEPS).unwrap();
        let can_differ = |question: &Question, a: Bits, b: Bits| -> Done<bool> {
            let solver = question.solver(100_000)?.holds(question.isnt(question.is(a, b)?)?)?;
            match solver.can_be()?.1? {
                Answer::Yes(_) => Ok(true),
                Answer::No => Ok(false),
                Answer::Unknown => Err(Failed),
            }
        };
        door.question(|question| {
            let mut all: Vec<Bits> = (0..40).map(|one| question.anything(one / 3, 8).unwrap()).collect();
            all.extend([0, 1, 2, FIRST as u32 - 1].map(|one| question.variable(one, 8).unwrap()));
            for (at, a) in all.iter().enumerate() {
                assert!(all[..at].iter().all(|b| can_differ(&question, *a, *b).unwrap()), "{at}");
            }
            assert!(!can_differ(&question, all[40], question.variable(0, 8).unwrap()).unwrap());
            Ok(())
        }).unwrap();
    }
}
