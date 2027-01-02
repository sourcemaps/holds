//! The reader for LLVM IR, as text: what `rustc`, `clang` and others write with `--emit=llvm-ir`. It wants code that hasn't been optimized, and
//! full debug information, because names, types and places in the source come from there.

pub mod by_itself;
pub mod debug;
pub mod function;
pub mod text;

use crate::core::form::{Access, Text, Type, TypeId, Unit, Unread};

/// What the reader has to ask the language about.
pub trait Dialect: Sync {
    /// The name of this file as it stands in `Listed::file`, if it belongs to the project.
    fn ours(&self, file: &str) -> Option<Text>;

    /// A type of the language that's more than its parts show: a list, a text, or something that hides what's in it.
    /// `path`: its name with everything that it stands in. None: it's what it looks like.
    fn special(&self, of: &debug::Composite, types: &mut debug::Types) -> Option<Type>;

    /// The address of something. `name`: how the language writes this type, or "".
    fn address(&self, name: &str) -> Address;

    /// If the functions that lie in a global of this type at the start are never exchanged for others, such as the one that a `LazyLock` calls:
    /// the type of what else can change in there. `None`: everything can. `file` and `line`: where it's declared.
    fn changes(&self, _of: &debug::Composite, _types: &mut debug::Types, _file: &str, _line: u32) -> Option<TypeId> {
        None
    }
}

/// What the language promises about an address.
pub struct Address {
    pub may_be_null: bool,
    pub access: Access,
    /// There's really something of that type.
    pub is_sure: bool,
}

/// Reads one file that the compiler has written.
pub fn read(source: &str, dialect: &dyn Dialect) -> Unit {
    read_and_declared(source, dialect).0
}

/// And the names of the functions without a body that the project declares by itself. Such a one can be something else than the system's function
/// with the same name. clang only says where something is declared if it's told to optimize (`-O1 -Xclang -disable-llvm-passes`).
pub fn read_and_declared(source: &str, dialect: &dyn Dialect) -> (Unit, Vec<Text>) {
    let read = std::panic::AssertUnwindSafe(|| text::Module::new(source).read(dialect));
    std::panic::catch_unwind(read).unwrap_or_else(|_| {
        let why = "this program made a mistake while it read what the compiler says about this file, and that's its own fault".into();
        (Unit { unread: Some(Unread { file: Text::default(), why }), ..Unit::default() }, vec![])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plain;

    /// Here, others may have the address of whatever a function gets by `&mut`.
    struct Held;

    impl Dialect for Held {
        fn ours(&self, file: &str) -> Option<Text> {
            Plain.ours(file)
        }

        fn special(&self, _: &debug::Composite, _: &mut debug::Types) -> Option<Type> {
            None
        }

        fn address(&self, name: &str) -> Address {
            Address { may_be_null: false, access: if name.starts_with("&mut") { Access::Many } else { Access::Fixed }, is_sure: true }
        }
    }

    fn compile(source: &str) -> String {
        let made = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
        let folder = &made.0;
        std::fs::write(folder.join("a.rs"), source).unwrap();
        let mut rustc = std::process::Command::new("rustc");
        rustc.current_dir(folder).args(["--crate-type=lib", "--edition=2021", "--emit=llvm-ir", "-Copt-level=0", "-Cdebuginfo=2", "-Ccodegen-units=1", "a.rs", "-oa.ll"]);
        assert!(rustc.status().unwrap().success());
        std::fs::read_to_string(folder.join("a.ll")).unwrap()
    }

    fn compiled(source: &str, dialect: &dyn Dialect) -> Unit {
        let unit = read(&compile(source), dialect);
        assert_eq!(crate::core::faults::faults(&unit), [""; 0]);
        unit
    }

    #[test]
    fn what_others_hold_in_a_loop() {
        let all = [
            ("calm", 0..=1, "Ok", "(a: &mut u32, n: u32) -> u32 { *a = 1; let mut i = 0; while i < n { i += 1; } *a }"),
            ("other", 0..=1, "Mistake", "(a: &mut u32, b: &mut u32, n: u32) -> u32 { *a = 1; let mut i = 0; while i < n { *b = 7; i += 1; } *a }"),
            ("late", 0..=3, "Mistake", "(a: &mut u32, b: &mut u32, n: u32) -> u32 { if *b > 3 { return 0; } let mut i = 0; while i < n { *a = 7; i += 1; } *b }"),
            ("later", 0..=3, "Ok", "(a: &mut u32, b: &mut u32, n: u32) -> u32 { let mut i = 0; while i < n { *a = 7; i += 1; } if *b > 3 { 0 } else { *b } }"),
            ("own", 0..=1, "Ok", "(b: &mut u32, n: u32) -> u32 { let a = 1; let mut i = 0; while i < n { *b = 7; i += a; } a }"),
            ("counts", 0..=9, "Ok", "(a: &mut u32, n: u32) -> u32 { *a = 0; let mut i = 0; while i < n { if *a < 9 { *a += 1; } i += 1; } *a }"),
            ("counts_far", 0..=9, "Mistake", "(a: &mut u32, n: u32) -> u32 { *a = 0; let mut i = 0; while i < n { if *a < 10 { *a += 1; } i += 1; } *a }"),
            // The address changes from one to the other, and both get written
            ("swaps", 0..=1, "no Ok", "(n: u32) -> u32 { let (mut a, mut b) = (1, 1); { let (mut p, mut q) = (&mut a, &mut b); let mut i = 0; while i < n { *p = if i > 2000 { 2 } else { 1 }; (p, q) = (q, p); i += 1; } } a.max(b) }"),
        ];
        check("held", &all, &Held);
    }

    /// Two addresses from outside can be the same one, as long as nobody rules that out.
    #[test]
    fn two_addresses_can_be_the_same() {
        check("same", &[
            ("same", 0..=0, "Mistake", "(a: &u32, b: &u32) -> u32 { std::ptr::eq(a, b) as u32 }"),
            ("other", 1..=1, "Mistake", "(a: &u32, b: &u32) -> u32 { std::ptr::eq(a, b) as u32 }"),
            ("itself", 1..=1, "Ok", "(a: &u32) -> u32 { std::ptr::eq(a, a) as u32 }"),
            ("apart", 0..=0, "Ok", "(a: &u32) -> u32 { let b = 5; std::ptr::eq(a, &b) as u32 }"),
        ], &Plain);
        check("written", &[
            ("written", 0..=1, "Mistake", "(a: &mut u32, b: &mut u32) -> u32 { *a = 1; *b = 7; *a }"),
            ("read", 0..=1, "Ok", "(a: &mut u32, b: &mut u32) -> u32 { *b = 7; *a = 1; *a }"),
        ], &Held);
    }

    /// Two facts together are a fact as well. Without that, the same question came up again and again, and the path split for ever.
    #[test]
    fn a_path_only_splits_once() {
        check("splits", &[
            ("divides", 0..=100, "Ok", "(a: i32, b: i32) -> i32 { let c = a / b; if c < 0 { 0 } else if c > 100 { 100 } else { c } }"),
            ("rest", 0..=6, "Ok", "(a: i32, b: i32) -> i32 { let c = a % b; if c < 0 { 0 } else { c % 7 } }"),
            ("cases", 1..=4, "Ok", "(a: i32) -> i32 { match a { 1 => 4, 5 => 3, -7 => 2, _ => 1 } }"),
            ("wrong", 1..=3, "Mistake", "(a: i32) -> i32 { match a { 1 => 4, 5 => 3, -7 => 2, _ => 1 } }"),
            ("both", 0..=1, "Ok", "(a: i32, b: i32) -> i32 { ((a > 300) & (b < 9) & (a != b)) as i32 }"),
        ], &Plain);
    }

    /// Outside of something, a place isn't what tells which address comes first. And what has no size can lie at 1.
    #[test]
    fn addresses_are_numbers_too() {
        check("numbers", &[
            ("before", 1..=1, "Ok", "(a: &u32) -> u32 { let at = a as *const u32 as usize; (at.wrapping_sub(1) < at) as u32 }"),
            ("not_before", 0..=0, "no Ok", "(a: &u32) -> u32 { let at = a as *const u32 as usize; (at.wrapping_sub(1) < at) as u32 }"),
            ("far", 0..=0, "Mistake", "(a: &u32, by: usize) -> u32 { (a as *const u32 as usize).checked_add(by).is_none() as u32 }"),
            ("near", 0..=0, "Ok", "(a: &u32) -> u32 { (a as *const u32 as usize).checked_add(8).is_none() as u32 }"),
            ("itself", 0..=0, "no Ok", "(a: &u32) -> u32 { let at = a as *const u32 as usize; (at.wrapping_add(0usize.wrapping_sub(at)) == 0) as u32 }"),
            ("low", 0..=0, "Ok", "(a: &u32) -> u32 { ((a as *const u32 as usize) < 4096) as u32 }"),
            ("low_and_empty", 0..=0, "no Ok", "(a: &()) -> u32 { ((a as *const () as usize) < 4096) as u32 }"),
            ("null_and_empty", 0..=0, "Ok", "(a: &()) -> u32 { (a as *const () as usize == 0) as u32 }"),
        ], &Plain);
    }

    /// Nothing may go on for ever, whatever stands in the text.
    fn in_time(all: &[String]) -> Vec<Unit> {
        let (tell, told) = std::sync::mpsc::channel();
        let texts = all.to_vec();
        crate::threads::let_run(move || texts.iter().for_each(|one| _ = tell.send(read(one, &Plain))));
        all.iter().map(|one| told.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or_else(|_| panic!("it goes on for ever: {one}"))).collect()
    }

    /// clang 14 writes what an address leads to, as in `%struct.list*`. Here that went round for ever and took all memory.
    #[test]
    fn text_that_nobody_here_knows() {
        let head = "source_filename = \"a.c\"\n%struct.list = type { i32, %struct.list*, %struct.list* }\n%struct.other = type { %struct.list*, [4 x i8] }\n";
        let all = [
            "define dso_local i32 @first(%struct.list* noundef %0, i32 noundef %1) #0 !dbg !9 {\n  %3 = alloca %struct.list*, align 8\n  ret i32 0\n}\n",
            "define dso_local void @loads() {\n  %1 = load i32, i32* @all, align 4\n  ret void\n}\n",
            "define dso_local void @calls() {\n  call void @f(i32* noundef null)\n  ret void\n}\n",
            "@table = internal constant [2 x i32 (i32)*] [i32 (i32)* @a, i32 (i32)* @b], align 16\n",
            "%twice = type { %twice, %twice }\n",
            "!99999999999999 = !{}\n",
        ];
        for one in in_time(&all.map(|one| format!("{head}{one}"))) {
            assert!(one.unread.is_some() && one.functions.is_empty(), "{one:?}");
        }
        // In the middle of a function, it's only about that one: whoever calls it is open and hears why, and the others keep their answers
        let odd = "@held = global i32 5, align 4\ndefine void @odd() {\n  store i32 7, ptr @held, align 4\n  switch i32 0, label %1 [\n    & i32\n  ]\n}\ndefine i32 @plain() {\n  ret i32 7\n}\n".to_string();
        for one in in_time(&[odd]) {
            use crate::core::form::{End, Val, What, Who};
            let body = |name: &str| one.functions.iter().find(|each| &**one.name(each.symbol) == name).unwrap();
            assert!(one.unread.is_none() && matches!(body("plain").blocks[0].end, End::Give(Some(Val::Num(7, 32)))), "{one:?}");
            let steps = &body("odd").blocks[0].steps;
            let is_handed = |args: &[(Val, _)]| args.iter().any(|arg| matches!(arg.0, Val::Sym(name, 0) if &**one.name(name) == "held"));
            assert!(matches!(&steps[0].what, What::Unknown { is_harmless: false, why, .. } if why.contains("from `& i32` on")), "{steps:?}");
            assert!(matches!(&steps[1].what, What::Call { who: Who::Value(Val::Unknown(..)), args, .. } if is_handed(args)), "{steps:?}");
        }
    }

    /// A text with something missing, or with something else in its place, ends as well, and nobody breaks down over it.
    #[test]
    fn damaged_text() {
        let source = "pub struct S { a: [u16; 3], b: Option<Box<S>> } pub fn f(s: &S, n: usize) -> u32 { match n { 1 => 4, 7 => s.b.as_ref().map_or(3, |one| f(one, n / 2)), _ => s.a.iter().map(|one| *one as u32).sum() } } pub static T: [fn(&S, usize) -> u32; 2] = [f, f];";
        let other = "struct s { short a[3]; struct s *b; double c; }; static int t[2][3] = {{1, 2}, {3}}; int f(struct s *s, int n) { switch (n) { case 1: return 4; case 7: return s->b ? f(s->b, n / 2) : t[1][0]; default: return s->a[n & 1] + (int)s->c; } }";
        let made = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
        std::fs::write(made.0.join("a.c"), other).unwrap();
        let clang = std::process::Command::new("clang").current_dir(&made.0).args(["-g", "-S", "-emit-llvm", "a.c", "-o", "a.ll"]).status().unwrap();
        assert!(clang.success());
        // Longer than usual, see `terms.rs`
        let more: u64 = std::env::var("HOLDS_TIMES_MORE").ok().and_then(|one| one.parse().ok()).unwrap_or(1);
        for (text, seed) in [compile(source), std::fs::read_to_string(made.0.join("a.ll")).unwrap()].iter().flat_map(|one| (0..more).map(move |seed| (one, seed))) {
            assert!(read(text, &Plain).unread.is_none());
            let all = damage(text, seed);
            let units = in_time(&all);
            let broken = std::iter::zip(&all, &units).find(|one| one.1.unread.as_ref().is_some_and(|one| one.why.contains("its own fault")));
            assert!(broken.is_none(), "{}", broken.unwrap().0);
        }
    }

    /// 2000 times the same text, with a few words of it missing or exchanged.
    fn damage(text: &str, seed: u64) -> Vec<String> {
        let words: Vec<&str> = text.split_inclusive(|one: char| !one.is_ascii_alphanumeric()).collect();
        let mut dice = seed + 7;
        let mut roll = |most: usize| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (dice >> 33) as usize % most
        };
        let signs = ["", "*", "(", ")", "{", "}", "[", "]", "<", ">", "%", "@", "!", "\"", ",", "\n", "i32 ", "ptr ", "99999999999 ", "type ", "metadata "];
        let one = |_| {
            let mut words = words.clone();
            for _ in 0..1 + roll(3) {
                let at = roll(words.len());
                match roll(4) {
                    0 => words.truncate(at + 1),
                    1 => words[at] = words[roll(words.len())],
                    _ => words[at] = signs[roll(signs.len())],
                }
            }
            words.concat()
        };
        (0..2000).map(one).collect()
    }

    /// What's written somewhere stays, also if the places that it may be overlap.
    #[test]
    fn places_that_overlap() {
        let write = |rest: &'static str| format!("(at: usize) -> u8 {{ let mut a = [1u8; 3]; unsafe {{ a.as_mut_ptr().add(at % 2).cast::<[u8; 2]>().cast::<u16>().write_unaligned(0x0202) }}; {rest} }}").leak() as &str;
        check("overlap", &[
            ("middle", 2..=2, "Ok", write("a[1]")),
            ("not_as_before", 1..=1, "no Ok", write("a[1]")),
            ("all", 5..=5, "Ok", write("a[0] + a[1] + a[2]")),
        ], &Plain);
    }

    /// What a table has far behind its beginning is there as well.
    #[test]
    fn long_tables() {
        check("tables", &[
            ("last", 42..=42, "Ok", "() -> u8 { static A: [u8; 5000] = { let mut a = [0; 5000]; a[4999] = 42; a }; A[4999] }"),
            ("word", 0..=0, "Mistake", "() -> u32 { static A: [[u32; 5000]; 2] = { let mut a = [[0; 5000]; 2]; a[1][4096] = 42; a }; A[1][4096] }"),
            ("called", 0..=0, "Mistake", "() -> u8 { fn no() -> u8 { 0 } fn yes() -> u8 { 1 } static A: [fn() -> u8; 5000] = { let mut a = [no as fn() -> u8; 5000]; a[4200] = yes; a }; A[4200]() }"),
        ], &Plain);
    }

    /// If something can't be read, it still has as many bytes, and nobody takes them for zeros.
    #[test]
    fn what_is_too_wide() {
        use crate::core::form::{Kind, Val};
        let layers: String = (0..20).rev().map(|at| format!("%s{} = type {{ i32, %s{at}, i32 }}\n", at + 1)).collect();
        let unit = read(&format!("{layers}%s0 = type {{ i32 }}\n@a = constant {{ i256, i32, x86_fp80, <3 x i32>, i8 }} {{ i256 3328, i32 5, x86_fp80 0xK4000E000000000000000, <3 x i32> <i32 0, i32 0, i32 6>, i8 7 }}, align 16\n@b = constant %s20 zeroinitializer, align 4\n"), &Plain);
        assert_eq!(crate::core::faults::faults(&unit), [""; 0]);
        let parts: Vec<(u64, u64, bool)> = unit.globals[0].parts.iter().map(|(at, val, kind)| (*at, kind.size(), matches!(val, Val::Unknown(..)))).collect();
        assert_eq!(parts, [(0, 32, true), (32, 4, false), (48, 16, true), (72, 4, false), (80, 1, false)]);
        assert!(matches!(unit.globals[0].parts[0].2, Kind::Many(..)) && unit.globals[1].size == 41 * 4);
    }

    /// `extern "sysv64"` is the usual way on most machines, and yet LLVM writes a word for it. One call like that took away all answers of a project that uses `psm`.
    #[test]
    fn calls_in_the_way_of_some_system() {
        check("ways", &[
            ("sysv", 3..=3, "Ok", "(x: u8) -> u8 { extern \"sysv64\" fn less(a: u8, b: u32) -> u8 { a - b as u8 } if x > 0 { less(5, 2) } else { 3 } }"),
            ("windows", 3..=3, "Ok", "(x: u8) -> u8 { extern \"win64\" fn less(a: u8, b: u32) -> u8 { a - b as u8 } if x > 0 { less(5, 2) } else { 3 } }"),
            ("other", 3..=3, "Mistake", "(x: u8) -> u8 { extern \"sysv64\" fn less(a: u8, b: u32) -> u8 { a - b as u8 } if x > 0 { less(2, 5u32.min(1)) } else { 3 } }"),
        ], &Plain);
    }

    /// What's kept for later comes back as it was, and whatever has happened to it on the disk, nobody breaks down over it.
    #[test]
    fn packed_units_come_back() {
        use crate::core::packed::{pack, unpack};
        let source = "use std::collections::HashMap; pub struct S { a: [u16; 3], b: Option<Box<S>>, c: f32 } pub enum E { A(i8), B { x: u128, y: &'static str }, C } pub static T: [fn(&S, usize) -> u32; 2] = [f, f]; pub static N: [i64; 3] = [-1, i64::MIN, 7];
            pub fn f(s: &S, n: usize) -> u32 { match n { 1 => 4, 7 => s.b.as_ref().map_or(3, |one| f(one, n / 2)), _ => s.a.iter().map(|one| *one as u32).sum() } } pub fn g(e: E) -> i128 { match e { E::A(x) => x as i128 - 300, E::B { x, y } => x as i128 + y.len() as i128, E::C => -1 } }
            pub fn h(all: &mut HashMap<String, Vec<E>>, by: &dyn Fn(f64) -> bool) -> bool { all.insert(format!(\"{}\", 1.5), vec![]); std::panic::catch_unwind(|| 1).is_ok() && by(-0.0) }";
        let units = [compiled(source, &Plain), compiled("pub fn one() -> u8 { 1 }", &Held)];
        let bytes = pack(&units.iter().collect::<Vec<_>>());
        let again: Vec<Unit> = unpack(bytes.clone(), false).unwrap();
        // The places of the names get worked out again when somebody needs them
        let shown = |one: &Unit| format!("{:?}", Unit { index: Default::default(), ..one.clone() });
        assert_eq!(again.iter().map(shown).collect::<Vec<_>>(), units.iter().map(shown).collect::<Vec<_>>());
        assert!(bytes.len() * 10 < compile(source).len(), "{}", bytes.len());
        // The same if it's only opened later on, and until then nobody can look at it by mistake
        let mut later: Vec<Unit> = unpack(bytes.clone(), true).unwrap();
        assert!(later.iter().flat_map(|one| &one.functions).all(|one| one.blocks.is_packed()));
        assert!(std::panic::catch_unwind(|| later[1].functions[0].blocks.len()).is_err());
        assert_eq!(later.iter().map(shown).collect::<Vec<_>>(), units.iter().map(shown).collect::<Vec<_>>());
        assert_eq!(pack(&later.iter().collect::<Vec<_>>()), bytes);
        later.iter_mut().flat_map(|one| &mut one.functions).for_each(|one| _ = one.blocks.open());
        assert_eq!(later.iter().map(shown).collect::<Vec<_>>(), units.iter().map(shown).collect::<Vec<_>>());
        for at in 0..3000 {
            let mut bytes = bytes.clone();
            let place = at * 7919 % bytes.len();
            if at % 3 == 0 { bytes.truncate(place) } else { bytes[place] ^= 1 << (at % 8) }
            drop(unpack::<Vec<Unit>>(bytes, false));
        }
    }

    /// LLVM 23 has words of its own for decimals that are no numbers, and the reader stopped at the bracket in one of them. So nobody got an answer about a whole project that uses `glam`.
    #[test]
    fn decimals_that_are_no_numbers() {
        use crate::core::form::Val;
        // These pairs are what rustc 1.101 writes for `f32::from_bits(..)` and `f64::from_bits(..)`
        let all = [
            ("float +nan(0x3FFFFF)", 0x7fff_ffff), ("float -nan(0x3FFFFF)", 0xffff_ffff), ("float +qnan", 0x7fc0_0000), ("float -qnan", 0xffc0_0000), ("float +snan(0x1)", 0x7f80_0001),
            ("float +inf", 0x7f80_0000), ("float -inf", 0xff80_0000), ("float f0x4B000000", 0x4b00_0000), ("float 1.000000e-01", 0x3dcc_cccd), ("float 1.401300e-45", 1),
            ("double +nan(0x1)", 0x7ff8_0000_0000_0001), ("double -snan(0x1)", 0xfff0_0000_0000_0001), ("double +nan(0x7FFFFFFFFFFFF)", 0x7fff_ffff_ffff_ffff), ("double -inf", 0xfff0_0000_0000_0000),
            ("double 1.000000e-01", 0x3fb9_9999_9999_999a), ("double -1.5e+00", 0xbff8_0000_0000_0000),
        ];
        for (text, bits) in all {
            let (ty, value) = text.split_once(' ').unwrap();
            let unit = read(&format!("@a = constant {{ {ty}, i32 }} {{ {text}, i32 7 }}, align 8\n@b = constant <2 x {ty}> splat ({text}), align 8\n"), &Plain);
            let parts = |at: usize| unit.globals[at].parts.iter().map(|one| one.1.clone()).collect::<Vec<_>>();
            let wide = if ty == "float" { 32 } else { 64 };
            assert!(unit.unread.is_none() && parts(0) == [Val::Float(bits, wide), Val::Num(7, 32)] && parts(1) == [Val::Float(bits, wide), Val::Float(bits, wide)], "{value}: {unit:?}");
        }
        // What nobody has ever seen there is still nothing that anybody can read
        for text in ["+nan(0x0)", "+nan(0x400000)", "+nan(7)", "+nan(0x1", "+snan", "+nan"] {
            let unit = read(&format!("@a = constant {{ float, i32 }} {{ float {text}, i32 7 }}, align 8\n"), &Plain);
            assert!(unit.unread.is_some() || unit.globals.iter().all(|one| !one.parts.iter().any(|one| matches!(one.1, Val::Float(..)))), "{text}: {unit:?}");
        }
        check("no_numbers", &[
            ("whole", 0x7fff_ffff..=0x7fff_ffff, "Ok", "() -> u32 { const A: f32 = f32::from_bits(0x7fff_ffff); A.to_bits() }"),
            ("not_quiet", 0x7fc0_0000..=0x7fc0_0000, "Mistake", "() -> u32 { const A: f32 = f32::from_bits(0x7fff_ffff); A.to_bits() }"),
        ], &Plain);
    }

    /// Each function has its name, what it may give, what comes out, and the rest of its text.
    type Tried = (&'static str, std::ops::RangeInclusive<i128>, &'static str, &'static str);

    fn check(name: &str, all: &[Tried], dialect: &dyn Dialect) {
        use crate::lang::{Fits, Limit, Listed, Look, On};
        let source: String = all.iter().map(|one| format!("pub fn {}{}\n", one.0, one.3)).collect();
        let unit = compiled(&source, dialect);
        let mut look = Look::default();
        for (line, one) in std::iter::zip(1.., all) {
            let name = unit.functions.iter().map(|one| unit.name(one.symbol)).find(|name| name.ends_with(&format!("{}{}", one.0.len(), one.0)) || name.contains(&format!("{}{}17h", one.0.len(), one.0))).unwrap().clone();
            let limit = Limit { line, on: On::Answer, what: "gives".into(), fits: Fits::Ranges(vec![(*one.1.start(), *one.1.end())]) };
            look.functions.push(Listed { file: "a.rs".into(), name: one.0.into(), first: line, last: line, bodies: vec![name], limits: vec![limit], ..Listed::default() });
        }
        look.units.push(std::sync::Arc::new(unit));
        for (said, one) in std::iter::zip(crate::core::check::answers(&look), all) {
            let verdict = format!("{:?}", said.types[0].verdict);
            assert!(verdict.starts_with(one.2) || one.2 == "no Ok" && verdict != "Ok", "{name}, {}: {verdict}", one.0);
        }
    }

    impl Dialect for Plain {
        fn ours(&self, file: &str) -> Option<Text> {
            file.ends_with("a.rs").then(|| "a.rs".into())
        }

        fn special(&self, _: &debug::Composite, _: &mut debug::Types) -> Option<Type> {
            None
        }

        fn address(&self, _: &str) -> Address {
            Address { may_be_null: false, access: Access::Fixed, is_sure: true }
        }

        fn changes(&self, of: &debug::Composite, types: &mut debug::Types, _: &str, _: u32) -> Option<TypeId> {
            let what = of.name.starts_with("Lazy<").then(|| types.params(of.id))?.first()?.1;
            Some(types.of(what))
        }
    }

    /// Who may put another function where one gets called from? What begins with `o` is open, and what begins with `c` isn't.
    #[test]
    fn functions_that_come_from_elsewhere() {
        use crate::lang::{Does, Listed, Look, Outside};
        let source = "use std::cell::Cell;
            pub struct Lazy<T> { value: Cell<Option<T>>, by: fn() -> T }
            unsafe impl<T> Sync for Lazy<T> {}
            static LAZY: Lazy<u8> = Lazy { value: Cell::new(None), by: one };
            static CODE: Lazy<fn() -> u8> = Lazy { value: Cell::new(None), by: other };
            static NUMBER: Lazy<usize> = Lazy { value: Cell::new(None), by: two };
            fn one() -> u8 { 1 }  fn other() -> fn() -> u8 { one }  fn two() -> usize { 2 }
            mod library {
                pub fn get<T: Copy>(at: &super::Lazy<T>) -> T { match at.value.get() { Some(one) => one, None => { let one = (at.by)(); at.value.set(Some(one)); one } } }
                pub fn runs<T>(by: impl FnOnce() -> T) -> T { by() }
            }
            fn to_code(one: usize) -> fn() -> u8 { unsafe { std::mem::transmute(one) } }
            fn many() -> [usize; 3] { [library::get(&NUMBER); 3] }
            pub fn c_lazy() -> u8 { library::get(&LAZY) }
            pub fn o_code() -> u8 { library::get(&CODE)() }
            pub fn c_number() -> usize { library::get(&NUMBER) }
            pub fn o_number() -> u8 { to_code(library::get(&NUMBER))() }
            pub fn o_numbers() -> u8 { let all: [fn() -> u8; 3] = unsafe { std::mem::transmute(many()) }; all[1]() }
            pub fn o_inside() -> u8 { let all: [fn() -> u8; 3] = unsafe { std::mem::transmute(many()) }; library::runs(|| all[1]()) }
            extern \"Rust\" { fn bang() -> !; fn throw() -> !; }
            fn plain() { unsafe { bang() } }  fn odd() { unsafe { throw() } }
            pub fn c_plain() { let _ = std::panic::catch_unwind(plain); }
            pub fn o_thrown() { let _ = std::panic::catch_unwind(odd); }
            pub fn o_far() { let caught: fn(fn()) -> _ = std::panic::catch_unwind::<fn(), ()>; drop(caught(odd)); }";
        let mut unit = compiled(source, &Plain);
        let names: Vec<Text> = unit.functions.iter().map(|one| unit.name(one.symbol).clone()).collect();
        std::iter::zip(&mut unit.functions, &names).for_each(|(one, name)| one.is_ours &= !name.contains("7library"));
        let outside = unit.symbols.iter().filter(|one| one.is == crate::core::form::Is::Elsewhere).map(|one| {
            let does = if ["bang", "throw", "panic_"].iter().any(|what| one.name.contains(what)) { Does::Crashes } else { Does::Answers };
            (one.name.clone(), Outside { does, ..Outside::quiet() })
        });
        let mut look = Look { outside: std::sync::Arc::new(outside.collect()), crashes_plainly: Some(|name| !name.contains("throw")), ..Look::default() };
        for name in source.split("pub fn ").skip(1).filter_map(|one| one.split('(').next()).filter(|one| one.starts_with(['c', 'o']) && one.contains('_')) {
            let body = names.iter().find(|one| one.contains(&format!("{}{name}", name.len())) && !one.contains("7library")).unwrap();
            look.functions.push(Listed { file: "a.rs".into(), name: name.into(), bodies: vec![body.clone()], ..Listed::default() });
        }
        look.units.push(unit.into());
        let answers = crate::core::check::answers(&look);
        // These were known once. A `static` with a `Cell` in it counts as a place that others may change, also where its type says that nobody does, and so does what somebody has caught. Whoever
        // wins one of them back takes it out of here
        const LOST: [&str; 3] = ["c_lazy", "c_number", "c_plain"];
        let wrong: Vec<_> = answers.iter().filter(|one| one.open.is_some() != (one.function.starts_with('o') || LOST.contains(&&*one.function))).map(|one| (&one.function, &one.open)).collect();
        assert!(wrong.is_empty() && answers.len() == 9, "{wrong:?} {}", answers.len());
    }

    /// What it says about a function that gives a whole number between these, written as LLVM IR without its first and last line.
    fn of_text(inputs: &str, body: &str, fits: (i128, i128), change: impl FnOnce(&mut Unit)) -> String {
        use crate::core::form::{Input, Part, Shown, Type};
        use crate::lang::{Fits, Limit, Listed, Look, On};
        let mut unit = read(&format!("define i32 @f({inputs}) {{\n{body}\n}}\n"), &Plain);
        unit.types.push(Type::Num { bits: 32, signed: true, shown: Shown::Number, only: None });
        let number = TypeId::new(unit.types.len() - 1);
        let input = |(at, name): (usize, &str)| Input { name: name.into(), ty: number, parts: vec![Part::Loaded(at as u32, 0)] };
        let inputs = inputs.split(", ").filter_map(|one| one.strip_prefix("i32 %")).enumerate().map(input).collect();
        (unit.functions[0].answer, unit.functions[0].is_ours, unit.functions[0].inputs) = (Some(number), true, Ok(inputs));
        change(&mut unit);
        let limits = vec![Limit { line: 1, on: On::Answer, what: "gives".into(), fits: Fits::Ranges(vec![fits]) }];
        let listed = Listed { file: "a.c".into(), name: "f".into(), first: 1, last: 1, bodies: vec!["f".into()], limits, ..Listed::default() };
        format!("{:?}", crate::core::check::answers(&Look { units: vec![unit.into()], functions: vec![listed], ..Look::default() })[0].types[0].verdict)
    }

    /// A loop fills a room from its beginning. Whoever looks at it afterwards may only look at that part.
    #[test]
    fn a_loop_that_sets_a_room() {
        const UNSET: &str = "Unsure(\"depends on something that was never set\")";
        let filled = |shows_unset: bool, first: u32, value: &str, step: &str, read: u32| {
            let body = format!("start:\n  %a = alloca [1000 x i32], align 4\n  %last = alloca i32, align 4\n  store i32 0, ptr %last, align 4\n  br label %head
head:\n  %i = phi i32 [ {first}, %start ], [ %next, %on ]\n  %goes = icmp slt i32 %i, 1000\n  br i1 %goes, label %body, label %done
body:\n  %wide = sext i32 %i to i64\n  %at = getelementptr inbounds i32, ptr %a, i64 %wide\n  {step}
sets:\n  store i32 {value}, ptr %at, align 4\n  store i32 {value}, ptr %last, align 4\n  br label %on
on:\n  %next = add nsw i32 %i, 1\n  br label %head
done:\n  %far = getelementptr inbounds i32, ptr %a, i64 {read}\n  %x = load i32, ptr %far, align 4\n  %y = load i32, ptr %last, align 4\n  %both = xor i32 %x, %y\n  ret i32 %both");
            of_text("i32 %n", &body, (i32::MIN as i128, i32::MAX as i128), |unit| unit.shows_unset = shows_unset)
        };
        let always = "br label %sets";
        let skips = "%is = icmp eq i32 %i, %n\n  br i1 %is, label %on, label %sets";
        assert_eq!(filled(true, 0, "%i", always, 5), "Ok");
        assert_eq!(filled(true, 0, "%i", always, 999), "Ok");
        assert_eq!(filled(true, 1, "%i", always, 0), UNSET);
        assert_eq!(filled(true, 0, "%i", skips, 5), UNSET);
        assert_eq!(filled(true, 0, "undef", always, 5), UNSET);
        // The language makes sure that nobody ever looks at that
        for (first, value, step) in [(1, "%i", always), (0, "%i", skips)] {
            assert_eq!(filled(false, first, value, step, 0), "Ok");
        }
    }

    /// `memcpy` of C mustn't copy something over a part of itself. A struct, or whatever Rust copies, can be the same one on both sides.
    #[test]
    fn what_mustnt_overlap() {
        use crate::core::form::What;
        let copies = |language: &str| {
            let text = format!("define void @f(ptr %a, ptr %b) {{\n  call void @llvm.memcpy.p0.p0.i64(ptr %a, ptr %b, i64 8, i1 false), !dbg !9\n  \
                call void @llvm.memmove.p0.p0.i64(ptr %a, ptr %b, i64 8, i1 false), !dbg !9\n  \
                call void @llvm.memcpy.p0.p0.i64(ptr align 4 %a, ptr align 4 %b, i64 8, i1 false), !dbg !9, !tbaa.struct !5\n  ret void\n}}\n\
                !0 = distinct !DICompileUnit(language: {language}, file: !1, producer: \"some\")\n");
            let unit = read(&text, &Plain);
            unit.functions[0].blocks[0].steps.iter().filter_map(|one| if let What::Copy { is_apart, .. } = one.what { Some(is_apart) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(copies("DW_LANG_C11"), [true, false, false]);
        assert_eq!(copies("DW_LANG_Rust"), [false, false, false]);
    }

    #[test]
    fn an_address_inside_of_a_global_is_read() {
        use crate::core::form::{Val, What};
        let text = "@a = private unnamed_addr constant [8 x i8] zeroinitializer, align 4\ndefine i32 @f() {\nstart:\n  %0 = load i32, ptr getelementptr inbounds (i8, ptr @a, i64 4), align 4\n  \
            %1 = load i32, ptr getelementptr inbounds nuw inrange(-8, 0) (i8, ptr @a, i64 2), align 4\n  ret i32 %1\n}\n";
        let unit = read(text, &Plain);
        let far: Vec<_> = unit.functions[0].blocks[0].steps.iter().map(|one| if let What::Load { at: Val::Sym(_, far), .. } = one.what { far } else { -1 }).collect();
        assert_eq!(far, [4, 2]);
    }

    /// Whoever cuts a function out of a file leaves out the lines that say what the others are. And a big file is read by several threads, with the same result.
    /// A `\` stands there twice, and everything else that's no letter as two digits.
    /// Variables only have a value as long as they live, nobody follows what's handed over behind a `...`, and some calls say that all is over.
    #[test]
    fn what_c_compilers_write() {
        let f = |body: &str| of_text("i32 %a", body, (5, 5), |_| {});
        let room = |then: &str| f(&format!("start:\n  %x = alloca i32, align 4\n  store i32 5, ptr %x, align 4\n  {then}\n  %0 = load i32, ptr %x, align 4\n  ret i32 %0"));
        assert_eq!(room(""), "Ok");
        for over in ["ptr %x", "i64 4, ptr %x", "i64 -1, ptr %x"] {
            assert_ne!(room(&format!("call void @llvm.lifetime.end.p0({over})")), "Ok", "{over}");
        }
        assert_eq!(room("%y = call i32 (i32, ...) @outside(i32 %a, i32 7)"), "Ok");
        assert_eq!(room("%y = call i32 (ptr, ...) @outside(ptr null, i32 7)"), "Ok");
        assert!(room("%y = call i32 (i32, ...) @outside(i32 %a, i32 7, ptr %x)").starts_with("Unsure"));
        assert!(room("%y = call i32 @outside(ptr %x) #3").starts_with("Unsure"));
        assert!(f("start:\n  %y = call i32 @setjmp(i32 1) #3\n  ret i32 5\n}\nattributes #3 = { nounwind returns_twice }\ndefine void @g() {\n  ret void").starts_with("Unsure"));
        let sum = |a: &str| f(&format!("start:\n  %s = call {{ i32, i1 }} @llvm.sadd.with.overflow.i32(i32 {a}, i32 1), !nosanitize !2\n  %r = extractvalue {{ i32, i1 }} %s, 0\n  ret i32 %r"));
        assert_eq!(sum("4"), "Ok");
        assert_ne!(f("start:\n  %s = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %a, i32 1), !nosanitize !2\n  ret i32 5"), "Ok");
        let ends = |name: &str| f(&format!("start:\n  %b = icmp eq i32 %a, 7\n  br i1 %b, label %x, label %y\nx:\n  call void @llvm.{name}\n  unreachable\ny:\n  ret i32 5"));
        assert_eq!(ends("trap()"), "Ok");
        assert_ne!(ends("ubsantrap(i8 0)"), "Ok");
    }

    /// Whatever is `volatile` is another one each time, and nobody knows what lies at a fixed place.
    #[test]
    fn what_somebody_else_can_change() {
        let copies = |is_volatile: bool| {
            let copy = |to: &str| format!("call void @llvm.memcpy.p0.p0.i64(ptr {to}, ptr @g, i64 4, i1 {is_volatile})");
            let body = format!("start:\n  %x = alloca i32, align 4\n  %y = alloca i32, align 4\n  {}\n  {}\n  %0 = load i32, ptr %x, align 4\n  %1 = load i32, ptr %y, align 4\n  %2 = sub i32 %0, %1\n  ret i32 %2\n}}\n@g = global i32 0, align 4\ndefine void @h() {{\n  ret void", copy("%x"), copy("%y"));
            of_text("i32 %a", &body, (0, 0), |unit| unit.globals_stay = true)
        };
        assert_eq!(copies(false), "Ok");
        assert_ne!(copies(true), "Ok");
        let at = |place: u32| of_text("i32 %a", &format!("start:\n  %0 = load i32, ptr inttoptr (i64 {place} to ptr), align 4\n  %1 = and i32 %0, 1\n  ret i32 %1"), (0, 1), |_| {});
        assert!(at(0x4002_1000).starts_with("Unsure") && !at(0).starts_with("Ok"), "{} {}", at(0x4002_1000), at(0));
    }

    /// A variable that somebody else has: as big as its type says, and nobody knows what's in it. If that has an open end, nobody knows its size either.
    #[test]
    fn what_somebody_else_has() {
        let f = |body: &str, fits: (i128, i128)| of_text("i32 %a", &format!("start:\n  {body}\n}}\n@x = external global [4 x i32], align 4\n@y = external global {{ i32, [0 x i32] }}, align 4\n@z = extern_weak global i32, align 4\ndefine void @h() {{\n  ret void"), fits, |unit| unit.globals_stay = true);
        let all = (i32::MIN as i128, i32::MAX as i128);
        let at = |far: u32| f(&format!("%0 = load i32, ptr getelementptr inbounds ([4 x i32], ptr @x, i64 0, i64 {far}), align 4\n  ret i32 %0"), all);
        assert_eq!(at(3), "Ok");
        assert!(at(4).starts_with("Mistake"), "{}", at(4));
        assert!(f("%0 = load i32, ptr @x, align 4\n  ret i32 %0", (0, 9)).starts_with("Unsure"));
        assert_eq!(f("store i32 7, ptr @x, align 4\n  %0 = load i32, ptr @x, align 4\n  ret i32 %0", (7, 7)), "Ok");
        assert!(f("store i32 7, ptr @x, align 4\n  call void @outside()\n  %0 = load i32, ptr @x, align 4\n  ret i32 %0", (7, 7)).starts_with("Unsure"));
        assert!(f("%0 = load i32, ptr @y, align 4\n  ret i32 %0", all).starts_with("Unsure"));
        // What clang wants to know before it looks at `x[3]`, and what stands behind it is still there
        let asks = |of: &str| f(&format!("br i1 icmp ne (i64 add (i64 ptrtoint (ptr {of} to i64), i64 sub (i64 ptrtoint (ptr getelementptr inbounds ([4 x i32], ptr {of}, i64 0, i64 3) to i64), i64 ptrtoint (ptr {of} to i64))), i64 0), label %a, label %b\na:\n  ret i32 1\nb:\n  ret i32 2"), (1, 1));
        assert_eq!(asks("@x"), "Ok");
        assert!(asks("@z").starts_with("Unsure"), "{}", asks("@z"));
    }

    #[test]
    fn a_backslash_in_a_text() {
        let unit = read(r#"@a = private unnamed_addr constant [5 x i8] c"\\\08\5C\221", align 1"#, &Plain);
        assert_eq!(crate::core::faults::faults(&unit), [""; 0]);
        let bytes: Vec<u128> = unit.globals[0].parts.iter().filter_map(|one| if let crate::core::form::Val::Num(value, _) = one.1 { Some(value) } else { None }).collect();
        assert_eq!(bytes, [92, 8, 92, 34, 49]);
    }

    /// Until 1.86, Rust wrote it as the place so many bytes behind nothing. Then nobody noticed that a function can come out of a number.
    #[test]
    fn a_number_that_becomes_an_address() {
        use crate::core::form::{Kind, Step, Turn, What, Who};
        let text = "define i8 @f(i64 %at) {\nstart:\n  %f = getelementptr i8, ptr null, i64 %at\n  %_0 = call i8 %f(i8 3)\n  ret i8 %_0\n}\n";
        let unit = read(text, &Plain);
        assert!(matches!(unit.functions[0].blocks[0].steps[0].what, What::Turn { how: Turn::Same, from: Kind::Num(64), into: Kind::Address, .. }));
        // The same with a number that everybody knows, and what comes behind it is still there
        let text = "define i8 @g(i8 %x) {\nstart:\n  %_0 = call i8 getelementptr (i8, ptr null, i64 ptrtoint (ptr @g to i64))(i8 %x)\n  %_1 = call i8 @g(ptr getelementptr (i8, ptr @g, i64 ptrtoint (ptr @g to i64)), i8 5)\n  ret i8 %_0\n}\n";
        let unit = read(text, &Plain);
        let steps: Vec<String> = unit.functions[0].blocks[0].steps.iter().map(|one| format!("{:?}", one.what)).collect();
        assert!(matches!(&unit.functions[0].blocks[0].steps[..], [Step { what: What::Call { who: Who::Known(_), args: one, .. }, .. }, Step { what: What::Call { args: two, .. }, .. }] if one.len() == 1 && two.len() == 2), "{steps:#?}");
    }

    #[test]
    fn names_without_a_line_of_their_own() {
        use crate::core::form::{Val, What, Who};
        let one = |at: usize| format!("define internal i32 @f{at}() personality ptr @a_personality {{\nstart:\n  %0 = call i32 @g{}(ptr @t)\n  ret i32 %0\n}}\n", at % 7);
        for many in [3, 9000] {
            let text = (0..many).map(one).collect::<String>() + "@t = constant ptr @h\ndeclare i32 @a_personality(...)\ndeclare i32 @g1(ptr)\n";
            let (unit, again) = (read(&text, &Plain), read(&text, &Plain));
            assert_eq!(crate::core::faults::faults(&unit), [""; 0]);
            for (at, one) in unit.functions.iter().enumerate() {
                let What::Call { who: Who::Known(who), args, .. } = &one.blocks[0].steps[0].what else { panic!("no call") };
                assert_eq!((&*unit.name(one.symbol).clone(), &**unit.name(*who)), (&*format!("f{at}"), &*format!("g{}", at % 7)));
                assert!(unit.symbols[one.symbol.at()].is_private && matches!(args[0].0, Val::Sym(t, 0) if **unit.name(t) == *"t"));
            }
            assert!(matches!(&unit.globals[0].parts[0].1, Val::Sym(h, 0) if **unit.name(*h) == *"h"));
            assert!(unit.functions.len() == many && !unit.symbols.iter().any(|one| one.name.ends_with("personality")));
            assert_eq!(format!("{:?}", unit.symbols), format!("{:?}", again.symbols));
        }
    }

    const SOURCE: &str = "use std::collections::HashMap;
        pub enum Shape { Dot, Circle(f64), Text(String) }
        pub fn sizes(all: &[Shape]) -> f64 { all.iter().map(|one| match one { Shape::Dot => 0.5, Shape::Circle(r) => r * r, Shape::Text(t) => t.len() as f64 }).sum() }
        pub fn count(text: &str) -> HashMap<&str, usize> { let mut all = HashMap::new(); for one in text.split(' ') { *all.entry(one).or_default() += 1; } all }
        pub fn digits(mut n: u128) -> Vec<u8> { let mut all = vec![]; while n > 0 { all.push((n % 10) as u8); n /= 10; } all.sort_by(|a, b| b.cmp(a)); all }
        pub fn asks(by: &dyn Fn(u32) -> Option<u32>) -> Result<u32, String> { by(3).ok_or_else(|| format!(\"{:?}\", by(4))) }
        pub fn atomic(at: &std::sync::atomic::AtomicU32) -> u32 { at.fetch_add(1, std::sync::atomic::Ordering::SeqCst) }";

    /// What `rustc` writes for all kinds of code has to be a unit without faults.
    #[test]
    fn everything_in_a_real_file_fits_the_form() {
        let unit = compiled(SOURCE, &Plain);
        let ours: Vec<_> = unit.functions.iter().filter(|one| one.is_ours).collect();
        // five functions and their closures, and all of them say what comes in
        assert!(ours.len() == 8 && ours.iter().all(|one| one.inputs.is_ok() && unit.files[one.place.file as usize] == "a.rs".into()), "{}", ours.len());
        assert!(ours.iter().flat_map(|one| &one.blocks).flat_map(|one| &one.steps).all(|one| !matches!(&one.what, crate::core::form::What::Unknown { is_harmless: false, .. })));
    }
}
