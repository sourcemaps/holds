use super::*;
use rustc_hash::FxHashMap;
use crate::core::ask::Verdict;
use crate::core::check::answers;

/// What everybody knows to be lost for now.
#[path = "../../../tests/lost/mod.rs"]
mod lost;
use lost::Lost;

/// `.cache/tests-N`, for as long as this process lives. Two runs beside each other in one clone, such as one with each version of Rust, would otherwise delete each other's files,
/// and then one of them has read nothing ("no entry found for key", core-found 129).
fn own_top() -> &'static Path {
    static TOP: std::sync::OnceLock<(PathBuf, std::fs::File)> = std::sync::OnceLock::new();
    let (top, _) = TOP.get_or_init(|| {
        std::fs::create_dir_all(".cache").unwrap();
        let free = (0..100).find_map(|at| {
            let lock = std::fs::File::create(format!(".cache/tests-{at}.lock")).unwrap();
            lock.try_lock().ok().map(|()| (PathBuf::from(format!(".cache/tests-{at}")), lock))
        });
        free.expect("a hundred runs at once, or nothing can be locked here")
    });
    top
}

/// It's a repository of its own, or what lies around it would count, and around it there's all that this program is made of.
pub(super) fn test_kept(tag: &str) -> PathBuf {
    // Two tests in one folder would delete each other's files, and only sometimes
    static WHOSE: std::sync::Mutex<std::collections::BTreeMap<String, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let me = std::thread::current().name().unwrap_or_default().to_string();
    let other = WHOSE.lock().unwrap().insert(tag.into(), me.clone());
    assert!(other.as_ref().is_none_or(|one| *one == me), "{other:?} and {me} both use the folder {tag}");
    let dir = own_top().join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), "").unwrap();
    dir
}

/// All tests have the compiler in common.
pub(super) fn kept() -> PathBuf {
    PathBuf::from(".cache/test-kept")
}

pub(super) fn check_single_fs(tag: &str, code: &str) -> (Look, Vec<crate::core::answer::Answer>) {
    let dir = test_kept(tag);
    let file = dir.join("Sample.fs");
    std::fs::write(&file, code).unwrap();
    let kept = kept();
    let mut proj = Dotnet.open(&file, &kept);
    let look = proj.look(&[file], &[]);
    for u in &look.units {
        let f = crate::core::faults::faults(u);
        assert!(f.is_empty(), "faults in {tag}:\n{}", f.join("\n"));
    }
    let ans = answers(&look);
    let _ = std::fs::remove_dir_all(&dir);
    (look, ans)
}

#[test]
fn reads_all_code_of_the_library() {
    let sdk = project::Sdk::find().unwrap();
    let mut world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let (core, fsharp) = (0, world.find("FSharp.Core", "Microsoft.FSharp.Core.Operators").unwrap().0);
    for at in [core, fsharp] {
        let mut many = 0;
        for row in 1..=world.all[at as usize].image.rows(meta::METHOD) {
            let method = world.row((at, row));
            let code = world.code((at, row));
            assert_eq!(code.is_some(), method.address > 0, "{}", method.name);
            many += code.map_or(0, |one| one.ops.len());
        }
        assert!(many > 100_000, "{many}");
    }
}

#[test]
fn end_to_end_days_ranges_and_option_pattern() {
    let code = r#"module Sample

// holds: gives 28..=31
// holds: uses nothing
let days (month: int (* holds: 1..=12 *)) : int =
    if month = 2 then 28
    elif month < 8 then 30 + (month % 2)
    else 31 - (month % 2)

// holds: uses nothing
let nextMonth (month: int (* holds: 1..=12 *)) : int =
    days (month % 12 + 1)

let badMonth (month: int (* holds: 1..=12 *)) : int =
    days (month + 1)

// holds: gives None | Some(1..=12)
let parseMonth (n: int) : int option =
    if n >= 1 && n <= 12 then Some n else None

// holds: gives None | Some(1..=12)
let parseMonthBad (n: int) : int option =
    if n >= 0 && n <= 12 then Some n else None
"#;
    let (look, ans) = check_single_fs("e2e_days", code);
    assert!(look.troubles.is_empty(), "troubles: {:?}", look.troubles);
    let by: FxHashMap<&str, &crate::core::answer::Answer> = ans.iter().map(|a| (a.function.as_str(), a)).collect();

    assert_eq!(by["days"].promise(), Some("kept"));
    assert_eq!(by["days"].types[0].verdict, Verdict::Ok);
    assert_eq!(by["nextMonth"].promise(), Some("kept"));
    assert_eq!(by["nextMonth"].types[0].verdict, Verdict::Ok);
    assert!(matches!(by["badMonth"].types[0].verdict, Verdict::Mistake(_)), "badMonth={:?}", by["badMonth"]);
    assert_eq!(by["parseMonth"].types[0].verdict, Verdict::Ok, "parseMonth={:?}", by["parseMonth"]);
    assert!(matches!(by["parseMonthBad"].types[0].verdict, Verdict::Mistake(_)), "parseMonthBad={:?}", by["parseMonthBad"]);
}

#[test]
fn end_to_end_functional_needs_and_closures() {
    let code = r#"module FuncTest
open System

let now = DateTime.Now

// holds: uses nothing
let pureAdd x y = x + y

// holds: uses nothing
let usesTopNow () = now

// holds: uses nothing
let applyHanded (f: int -> int) x = f x

// holds: uses clock
let lazyClock () = lazy (DateTime.Now)

// holds: uses nothing
let forceHanded (x: Lazy<int>) = x.Value

// holds: uses prints
let sayHello () = printfn "hello %d" 1

// holds: uses nothing
let formatOnly () = sprintf "hello %d" 1

// holds: uses nothing
let mapPure (xs: int list) = List.map (fun x -> x + 1) xs
"#;
    let (look, ans) = check_single_fs("e2e_func", code);
    assert!(look.troubles.is_empty(), "troubles: {:?}", look.troubles);
    let by: FxHashMap<&str, &crate::core::answer::Answer> = ans.iter().map(|a| (a.function.as_str(), a)).collect();

    assert_eq!(by["pureAdd"].promise(), Some("kept"));
    assert_ne!(by["usesTopNow"].promise(), Some("kept"));
    assert!(by["usesTopNow"].needs.words().any(|w| w == "clock"));
    assert_eq!(by["applyHanded"].promise(), Some("open"));
    assert_eq!(by["lazyClock"].promise(), Some("kept"));
    assert!(by["lazyClock"].needs.words().any(|w| w == "clock"));
    assert_eq!(by["forceHanded"].promise(), Some("open"));
    assert_eq!(by["sayHello"].promise(), Some("kept"));
    assert_eq!(by["formatOnly"].promise(), Some("kept"));
    assert_eq!(by["mapPure"].promise(), Some("kept"));
}

#[test]
fn adversarial_handed_stored_mutable_and_dllimport() {
    let code = r#"module Adversarial
open System
open System.Runtime.InteropServices

// holds: gives 28..=31
let days (month: int (* holds: 1..=12 *)) : int =
    if month = 2 then 28 elif month < 8 then 30 + (month % 2) else 31 - (month % 2)

let handToListMap () = List.map days [1; 2; 13]

let returnLimited () = days

let wrapAndCallBad () =
    let f = days
    f 13

let mutable globalHook : int -> int = fun x -> x + 1

// holds: uses nothing
let callsMutableGlobal (x: int) = globalHook x

let ev = Event<int>()

// holds: uses nothing
let firesEvent (x: int) = ev.Trigger(x)

[<DllImport("libc")>]
extern int getpid()

// holds: uses nothing
let callsDllImport () = getpid()

// holds: uses nothing
let genericId x = x

// holds: uses nothing
let genericShow x = x.ToString()

// holds: uses nothing
let genericEq x y = x = y

let throughGenericId (m: int (* holds: 1..=12 *)) = days (genericId m)
"#;
    let (look, ans) = check_single_fs("adv_handed", code);
    assert!(look.troubles.is_empty(), "troubles: {:?}", look.troubles);
    let by: FxHashMap<&str, &crate::core::answer::Answer> = ans.iter().map(|a| (a.function.as_str(), a)).collect();

    // Handing `days` to `List.map` or returning it must NEVER say `ok`!
    assert!(!by["handToListMap"].types.is_empty(), "handToListMap was silent!");
    assert_ne!(by["handToListMap"].types[0].verdict, Verdict::Ok, "handToListMap={:?}", by["handToListMap"]);
    assert!(!by["returnLimited"].types.is_empty(), "returnLimited was silent!");
    assert_ne!(by["returnLimited"].types[0].verdict, Verdict::Ok, "returnLimited={:?}", by["returnLimited"]);
    assert!(!by["wrapAndCallBad"].types.is_empty(), "wrapAndCallBad was silent!");
    assert!(matches!(by["wrapAndCallBad"].types[0].verdict, Verdict::Mistake(_) | Verdict::Unsure(_)), "wrapAndCallBad={:?}", by["wrapAndCallBad"]);

    // Mutable global hook, event trigger, DllImport, generic ToString/Eq must ALL be open (never `kept`)!
    assert_eq!(by["callsMutableGlobal"].promise(), Some("open"), "callsMutableGlobal={:?}", by["callsMutableGlobal"]);
    assert_eq!(by["firesEvent"].promise(), Some("open"), "firesEvent={:?}", by["firesEvent"]);
    assert_eq!(by["callsDllImport"].promise(), Some("open"), "callsDllImport={:?}", by["callsDllImport"]);
    assert_eq!(by["genericId"].promise(), Some("kept"), "genericId={:?}", by["genericId"]);
    assert_eq!(by["genericShow"].promise(), Some("open"), "genericShow={:?}", by["genericShow"]);
    assert_eq!(by["genericEq"].promise(), Some("open"), "genericEq={:?}", by["genericEq"]);
    assert_eq!(by["throughGenericId"].types[0].verdict, Verdict::Ok, "throughGenericId={:?}", by["throughGenericId"]);
}

#[test]
fn adversarial_math_floats_shifts_and_names() {
    let code = r#"module TrickyMath
open System

// holds: gives 0..=1.0
let clampFloatNan (x: float) : float =
    if x < 0.0 then 0.0 elif x > 1.0 then 1.0 else x

// holds: gives 0..=0
let shift32Wrong () : int = 1 <<< 32

// holds: gives 1..=1
let shift32Ok () : int = 1 <<< 32

// holds: gives 0..=2147483647
let absMinWraps (x: int) : int =
    if x < 0 then -x else x

// holds: gives 0..=255
let byteCastOk (x: int) : byte = byte x

// holds: gives 0..=2147483647
let strLenOk (s: string) : int = s.Length

// holds: gives 1..=10
let strLenWrong (s: string) : int = s.Length

// holds: gives 0..=2147483647
let arrLenOk (a: int[]) : int = a.Length

// holds: uses nothing
let foldMul (xs: int list) : int = List.fold (*) 1 xs

// Name that looks like library's `failwith` / `DateTime.Now`!
module System =
    type DateTime() =
        static member Now = 42

// holds: uses nothing
let fakeClock () : int = System.DateTime.Now

// holds: uses nothing
let failwith_log () : unit = Console.WriteLine("not a crash")

module A =
    // holds: uses nothing
    let dup x = x + 1

module B =
    // holds: uses nothing
    let dup () = global.System.DateTime.Now
"#;
    let (look, ans) = check_single_fs("adv_math", code);
    assert!(look.troubles.is_empty(), "troubles: {:?}", look.troubles);
    let by: FxHashMap<&str, &crate::core::answer::Answer> = ans.iter().map(|a| (a.function.as_str(), a)).collect();

    // NaN passes through `if x < 0.0 ... elif x > 1.0 ... else x` -> MUST NOT be Ok!
    assert_ne!(by["clampFloatNan"].types[0].verdict, Verdict::Ok, "clampFloatNan={:?}", by["clampFloatNan"]);
    assert!(matches!(by["shift32Wrong"].types[0].verdict, Verdict::Mistake(_)), "shift32Wrong={:?}", by["shift32Wrong"]);
    assert_eq!(by["shift32Ok"].types[0].verdict, Verdict::Ok, "shift32Ok={:?}", by["shift32Ok"]);
    assert!(matches!(by["absMinWraps"].types[0].verdict, Verdict::Mistake(_)), "absMinWraps={:?}", by["absMinWraps"]);
    assert_eq!(by["byteCastOk"].types[0].verdict, Verdict::Ok, "byteCastOk={:?}", by["byteCastOk"]);
    assert_eq!(by["strLenOk"].types[0].verdict, Verdict::Ok, "strLenOk={:?}", by["strLenOk"]);
    assert!(matches!(by["strLenWrong"].types[0].verdict, Verdict::Mistake(_)), "strLenWrong={:?}", by["strLenWrong"]);
    assert_eq!(by["arrLenOk"].types[0].verdict, Verdict::Ok, "arrLenOk={:?}", by["arrLenOk"]);
    assert_eq!(by["foldMul"].promise(), Some("kept"), "foldMul={:?}", by["foldMul"]);
    assert_eq!(by["fakeClock"].promise(), Some("kept"), "fakeClock={:?}", by["fakeClock"]);
    assert_eq!(by["failwith_log"].promise(), Some("broken"), "failwith_log={:?}", by["failwith_log"]);
    assert_eq!(by["A.dup"].promise(), Some("kept"), "A.dup={:?}", by["A.dup"]);
    assert_eq!(by["B.dup"].promise(), Some("broken"), "B.dup={:?}", by["B.dup"]);
}

#[test]
fn adversarial_comments_spaces_script_and_broken_code() {
    // 1. Bad/hidden/typo comments + human note + comment in string + line on last line (no newline!)
    let bad_comments = r#"module Comments
(* note:
 * holds: uses nothing *)
let hiddenLine x = x

// holds: uses nothign
let typoNeed x = x

// holds: gives 12..=1
let revRange x = x

// holds: the lock while writing
let humanComment x = x

let inString () = "(* holds: uses nothing *)"

// holds: gives 1..=12
let lastLineNoNl (x: int (* holds: 1..=12 *)) : int = x"#;
    let (look, ans) = check_single_fs("adv_comments", bad_comments);
    let errors: Vec<_> = look.troubles.iter().filter(|t| !t.is_note).collect();
    let notes: Vec<_> = look.troubles.iter().filter(|t| t.is_note).collect();
    assert_eq!(errors.len(), 3, "expected 3 errors, got {:?}", errors);
    assert_eq!(notes.len(), 1, "expected 1 note, got {:?}", notes);
    let last_fn = ans.iter().find(|a| a.function == "lastLineNoNl").unwrap();
    assert_eq!(last_fn.types[0].verdict, Verdict::Ok);

    // 2. File with a space in its name + edit cycle (valid -> broken -> fixed, exercising resident compiler!)
    let dir = test_kept("adv_space_cycle");
    let sub = dir.join("my folder");
    std::fs::create_dir_all(&sub).unwrap();
    let file = sub.join("my file.fs");
    let kept = kept();
    std::fs::write(&file, "module MyFile\n// holds: uses nothing\nlet ok x = x + 1\n").unwrap();
    let mut proj = Dotnet.open(&file, &kept);
    let l1 = proj.look(&[file.clone()], &[]);
    assert!(l1.troubles.is_empty(), "{:?}", l1.troubles);
    assert_eq!(answers(&l1)[0].promise(), Some("kept"));

    // Break the file: old answers must NOT stay, and functions must still be listed with `hidden`!
    std::fs::write(&file, "module MyFile\n// holds: uses nothing\nlet ok (x: int) = x + \"nope\"\n").unwrap();
    let l2 = proj.look(&[file.clone()], &[file.clone()]);
    assert!(!l2.troubles.is_empty(), "expected compile error trouble");
    assert_eq!(l2.functions.len(), 1);
    assert!(l2.functions[0].hidden.is_some());
    assert_eq!(answers(&l2)[0].promise(), Some("open"));

    // Fix the file back (hits resident FSharpChecker!):
    std::fs::write(&file, "module MyFile\n// holds: uses nothing\nlet ok (x: int) = x + 2\n").unwrap();
    let l3 = proj.look(&[file.clone()], &[file.clone()]);
    assert!(l3.troubles.is_empty(), "{:?}", l3.troubles);
    assert_eq!(answers(&l3)[0].promise(), Some("kept"));

    // 3. Lone `.fsx` script file
    let fsx = dir.join("quick.fsx");
    std::fs::write(&fsx, "// holds: gives 2..=11\nlet inc (x: int (* holds: 1..=10 *)) : int = x + 1\n").unwrap();
    let mut sproj = Dotnet.open(&fsx, &kept);
    let slook = sproj.look(&[fsx], &[]);
    assert!(slook.troubles.is_empty(), "{:?}", slook.troubles);
    assert_eq!(answers(&slook)[0].types[0].verdict, Verdict::Ok);

    // Whoever runs a script has no `COMPILED`, but the compiler can't leave it out. A script can load itself, and that means nothing
    let fsx = dir.join("told.fsx");
    std::fs::write(&fsx, "// holds: uses arguments\nlet name () = fsi.CommandLineArgs.[0]\n// holds: uses nothing\nlet count () = fsi.CommandLineArgs.Length\n").unwrap();
    let alook = Dotnet.open(&fsx, &kept).look(&[], &[]);
    let told: Vec<_> = answers(&alook).iter().filter_map(|one| one.promise()).collect();
    assert_eq!((alook.troubles.len(), &told[..]), (0, &["kept", "open"][..]), "{:?}", alook.troubles);
    for (code, is_read) in [("#if COMPILED\n// holds: gives 1..=1\nlet one () : int = 1\n#else\n// holds: gives 1..=1\nlet one () : int = 99\n#endif\n", false), ("#load \"other.fsx\"\nlet one () : int = 1\n", true)] {
        let fsx = dir.join("other.fsx");
        std::fs::write(&fsx, code).unwrap();
        assert_eq!(Dotnet.open(&fsx, &kept).look(&[], &[]).troubles.is_empty(), is_read, "{code}");
    }

    // 4. Nobody attaches a line in a signature to anything, so it's an error
    std::fs::write(dir.join("Case.fsi"), "module Case\n// holds: gives 100..=200\nval first: x: int -> int\n/// holds: uses nothing\nval second: x: int (* holds: 1..=12 *) -> int\n#if NO\n// holds: uses nothing\n#endif\n").unwrap();
    std::fs::write(dir.join("Case.fs"), "module Case\nlet first (x: int) = x + 1\nlet second (x: int) = x\n").unwrap();
    std::fs::write(dir.join("Case.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="Case.fsi" /><Compile Include="Case.fs" /></ItemGroup></Project>"#).unwrap();
    assert!(Dotnet.has(Path::new("Case.fsi")));
    let look = Dotnet.open(&dir, &kept).look(&[], &[]);
    let lines: Vec<_> = look.troubles.iter().filter(|one| !one.is_note && *one.file == *"Case.fsi").map(|one| one.line).collect();
    assert_eq!((lines, look.functions.len()), (vec![2, 4, 5], 2), "{:?}", look.troubles);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn adversarial_ce_inline_structs_delegates_mutable_and_fsproj_order() {
    let code = r#"module Advanced
open System

type MaybeBuilder() =
    member _.Bind(m, f) = Option.bind f m
    member _.Return(x) = Some x

let maybe = MaybeBuilder()

// holds: uses nothing
let pureMaybe (x: int) =
    maybe {
        let! a = Some x
        return a + 1
    }

// holds: uses nothing
let clockMaybe () =
    maybe {
        let! a = Some (DateTime.Now.Second)
        return a + 1
    }

// holds: uses nothing
let callHandedDelegate (d: Func<int, int>) (x: int) = d.Invoke(x)

// holds: gives 0..=10
let inline inlineLimited (x: int (* holds: 0..=10 *)) : int = x

let callsInlineBad () = inlineLimited 20

let inline srtpDouble x = x + x

// holds: uses nothing
let callsSrtpDouble (x: int) : int = srtpDouble x

type Counter = { mutable Count: int }

// holds: gives 0..=10
let mutableRecordCheck (c: Counter) : int =
    if c.Count >= 0 && c.Count <= 10 then c.Count else 0

// holds: gives 0..=10
let mutableRecordWritten (c: Counter) (d: Counter) : int =
    if c.Count >= 0 && c.Count <= 10 then (d.Count <- 99; c.Count) else 0

// holds: gives 0..=10
let mutableRecordHanded (c: Counter) (f: unit -> unit) : int =
    if c.Count >= 0 && c.Count <= 10 then (f (); c.Count) else 0

[<Struct>]
type SPoint = { SX: int; SY: int }

// holds: gives 0..=20
let structPointOk (p: SPoint) : int =
    if p.SX >= 0 && p.SX <= 10 && p.SY >= 0 && p.SY <= 10 then p.SX + p.SY else 0

// holds: gives 0..=20
let structPointBad (p: SPoint) : int =
    if p.SX >= 0 && p.SX <= 15 && p.SY >= 0 && p.SY <= 15 then p.SX + p.SY else 0

// holds: gives 0..=100
let safeArrGet (a: int[]) (i: int) : int =
    try
        let v = a.[i]
        if v >= 0 && v <= 100 then v else 0
    with :? IndexOutOfRangeException -> 0

// holds: gives 0..=0
let divMinOverflowCaught (a: int) (b: int) : int =
    try
        let _ = a / b
        0
    with :? DivideByZeroException -> 0

// holds: gives 0..=0
let divMinOverflowWrong (a: int) (b: int) : int =
    try
        let _ = a / b
        0
    with :? OverflowException -> 1

let days (month: int (* holds: 1..=12 *)) : int =
    if month = 2 then 28 else 31

let interpBad (m: int (* holds: 1..=12 *)) : string =
    $"val = {days (m + 1)}"

#if NEVER_DEFINED
let leftOutCall () = days 99
#endif

type FactAttribute() = inherit Attribute()

[<Fact>]
let ignoredTest () = days 99
"#;
    let (look, ans) = check_single_fs("adv_more", code);
    assert!(look.troubles.is_empty(), "troubles: {:?}", look.troubles);
    let by: FxHashMap<&str, &crate::core::answer::Answer> = ans.iter().map(|a| (a.function.as_str(), a)).collect();

    // Computation expressions: user-defined higher-order `MaybeBuilder.Bind` is `is_ours: true`,
    // so `core::needs` marks `Bind` and its callers `open` (conservative, never a wrong "fine"),
    // while `clockMaybe` still detects `clock` and rejects `uses nothing`!
    assert_eq!(by["pureMaybe"].needs.words().count(), 0, "pureMaybe={:?}", by["pureMaybe"]);
    assert!(by["clockMaybe"].needs.words().any(|w| w == "clock"), "clockMaybe={:?}", by["clockMaybe"]);
    assert_ne!(by["clockMaybe"].promise(), Some("kept"), "clockMaybe={:?}", by["clockMaybe"]);
    // Handed delegate must be open
    assert_eq!(by["callHandedDelegate"].promise(), Some("open"), "callHandedDelegate={:?}", by["callHandedDelegate"]);
    // Inline call with bad arg must catch Mistake (or Unsure), never Ok!
    assert!(matches!(by["callsInlineBad"].types[0].verdict, Verdict::Mistake(_) | Verdict::Unsure(_)), "callsInlineBad={:?}", by["callsInlineBad"]);
    // SRTP inline definition is hidden/open; concrete caller is pure!
    assert!(by["srtpDouble"].open.is_some(), "srtpDouble={:?}", by["srtpDouble"]);
    assert_eq!(by["callsSrtpDouble"].promise(), Some("kept"), "callsSrtpDouble={:?}", by["callsSrtpDouble"]);
    // What others can change too stays what it is until somebody writes, or somebody runs that nobody can see.
    assert_eq!(by["mutableRecordCheck"].types[0].verdict, Verdict::Ok, "mutableRecordCheck={:?}", by["mutableRecordCheck"]);
    assert!(matches!(by["mutableRecordWritten"].types[0].verdict, Verdict::Mistake(_) | Verdict::Unsure(_)), "mutableRecordWritten={:?}", by["mutableRecordWritten"]);
    assert!(matches!(by["mutableRecordHanded"].types[0].verdict, Verdict::Mistake(_) | Verdict::Unsure(_)), "mutableRecordHanded={:?}", by["mutableRecordHanded"]);
    // Struct record proofs
    assert_eq!(by["structPointOk"].types[0].verdict, Verdict::Ok, "structPointOk={:?}", by["structPointOk"]);
    assert!(matches!(by["structPointBad"].types[0].verdict, Verdict::Mistake(_)), "structPointBad={:?}", by["structPointBad"]);
    // Array bounds + try/with
    assert_eq!(by["safeArrGet"].types[0].verdict, Verdict::Ok, "safeArrGet={:?}", by["safeArrGet"]);
    // Int32.MinValue / -1 throws OverflowException (not caught by DivideByZeroException -> crashes -> Ok;
    // caught by OverflowException -> returns 1 -> Mistake!)
    assert_eq!(by["divMinOverflowCaught"].types[0].verdict, Verdict::Ok, "divMinOverflowCaught={:?}", by["divMinOverflowCaught"]);
    assert!(matches!(by["divMinOverflowWrong"].types[0].verdict, Verdict::Mistake(_)), "divMinOverflowWrong={:?}", by["divMinOverflowWrong"]);
    // Interpolated string with bad call inside!
    assert!(!by["interpBad"].types.is_empty(), "interpBad was silent!");
    assert!(matches!(by["interpBad"].types[0].verdict, Verdict::Mistake(_) | Verdict::Unsure(_)), "interpBad={:?}", by["interpBad"]);
    // `#if NEVER_DEFINED` and `[<Fact>]` are excluded!
    assert!(!by.contains_key("leftOutCall"));
    assert!(!by.contains_key("ignoredTest"));

    // Multi-file `.fsproj` with non-alphabetical compile order + missing PackageReference (no crash, no network!)
    let dir = test_kept("adv_fsproj_order");
    let kept = kept();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("Order.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="NonExistent.Pkg" Version="1.0.0" />
    <Compile Include="src/ZFirst.fs" />
    <Compile Include="src/ASecond.fs" />
  </ItemGroup>
</Project>"#).unwrap();
    std::fs::write(dir.join("src/ZFirst.fs"), "module ZFirst\nlet baseVal x = x + 1\nlet (|Even|Odd|) (n: int (* holds: 0..=100 *)) = if n % 2 = 0 then Even else Odd\n").unwrap();
    std::fs::write(dir.join("src/ASecond.fs"), "module ASecond\n// holds: uses nothing\nlet useFirst x = ZFirst.baseVal x\nlet inline usesPattern (one: ^a) = match int one with ZFirst.Even -> 1 | _ -> 2\n").unwrap();
    assert!(Dotnet.is_in(&dir));
    assert_eq!(Dotnet.project_of(&dir.join("src/ASecond.fs")), Some(dir.clone()));
    let mut p = Dotnet.open(&dir, &kept);
    let l = p.look(&[], &[]);
    assert!(l.troubles.iter().any(|t| t.is_note && t.what.contains("NonExistent.Pkg")), "troubles={:?}", l.troubles);
    let a = answers(&l);
    let uf = a.iter().find(|x| x.function == "useFirst").unwrap();
    assert_eq!(uf.promise(), Some("kept"));
    // Where the pattern is written, its names are what it gives
    assert!(a.iter().find(|x| x.function == "(|Even|Odd|)").unwrap().types.is_empty());
    // It's the pattern of the other file that gets called there, and nothing that somebody hands over
    let inline = &a.iter().find(|x| x.function == "usesPattern").unwrap().types[..];
    assert!(matches!(inline, [one] if matches!(&one.verdict, Verdict::Unsure(why) if !why.contains("hands"))), "{inline:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What's in a public array can be another thing the next time: whoever has the library may write there. The same goes for what a function, an object or
/// a closure gives away. That nobody does it is taken for granted, and said (`!`). In a program, nobody else is there.
#[test]
fn what_others_can_change() {
    let text = include_str!("tests/public.fs");
    let known = |name: &str, text: &str| {
        let (look, all) = check_single_fs(name, text);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = all.iter().filter(|one| one.function.starts_with("t_") && one.types[0].verdict == Verdict::Ok);
        all.map(|one| format!("{}{}", &one.function[2..], if !one.assumes.is_empty() { "!" } else { "" })).collect::<Vec<String>>().join(" ")
    };
    let all = "table! sfix hid given! viaOpt! viaHolder! holder! viaHidden! hidden! inner viaSeq! viaObj! viaRef! fixedRec fixedArr! shape tree tup counter! cell! lit L inArr! keep!";
    assert_eq!(known("public", text), all);
    let friend = text.replace("open System\n", "open System\n[<assembly: System.Runtime.CompilerServices.InternalsVisibleTo \"Other\">]\ndo ()\n");
    assert_eq!(known("public-friend", &friend), all.replace("hid ", "hid! ").replace("inner", "inner!"));
    let program = text.replace("module Public\n", "");
    assert!(known("public-program", &program).contains("given viaOpt"));
    let tables = include_str!("tests/tables.fs");
    assert_eq!(known("tables", tables), "len days! one! h! hsum! x alen arr! m! viaDays! viaDays2! g!");
    assert_eq!(known("tables-program", &tables.replace("module Tables\n", "")), "len days one h hsum x alen arr m viaDays viaDays2 g");
    let (_, all) = check_single_fs("tables-said", tables);
    assert_eq!(all.iter().find(|one| one.function == "t_viaDays").unwrap().assumes, ["nobody outside changes what's in table"]);
}

/// Whoever has it anywhere below says it too: through a helper, a closure, another file, or a value that another file has made from it.
#[test]
fn what_is_taken_for_granted_goes_along() {
    let dir = test_kept("granted");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("granted.fsproj", r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /><Compile Include="B.fs" /></ItemGroup></Project>"#);
    write("A.fs", include_str!("tests/granted/A.fs"));
    write("B.fs", include_str!("tests/granted/B.fs"));
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let all = answers(&look);
    assert!(all.iter().flat_map(|one| &one.types).all(|one| one.verdict == Verdict::Ok), "{all:#?}");
    let who_says = |text: &str| -> Vec<&str> { all.iter().filter(|one| one.assumes.iter().any(|one| one == text)).map(|one| &*one.function).collect() };
    assert_eq!(who_says("nobody outside changes what's in table"), ["days", "below", "deeper", "closure", "mapped", "copied", "B"]);
    assert_eq!(who_says("nobody hands `asks` null for r"), ["asks", "asked"]);
}

/// A tuple from outside can be of a class that somebody has written below `Tuple`, with a `ToString` or an `Equals` of its own. Nobody does that, but the
/// answer says that it rests on it. If a class like this is there, it's open.
#[test]
fn a_tuple_of_another_class_is_named() {
    let lost = Lost::of("fsharp", "a_tuple_of_another_class_is_named");
    let dir = test_kept("other_tuples");
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    csharp(&dir, "Acme.dll", r#"public class Loud : System.Tuple<int, int> { public Loud() : base(1, 2) {} public override string ToString() { System.Console.WriteLine("LOUD"); return ""; } }
public static class Acme { public static object Make() => new Loud(); public static int Not() => 1; }"#, "-optimize+");
    let text = r#"module App
open System
type Api = static member Shows(t: Tuple<int, int>) = t.ToString()
type Pair = { Two: Tuple<int, int> }
let shown (one: Pair) = one.Two.ToString()
let contained (all: (int * int) list) = List.contains (1, 2) all
let within (all: Set<int * int>) = all.Contains(1, 2)
let grouped (all: (int * int) list) = List.groupBy id all
let mapped (all: Map<int * int, int>) = all[1, 2]
let summed (all: (int * int) list) = all |> List.map (fun (a, b) -> a + b)
let counted (all: (int * int) list) = List.length all
let own a = (a, 1).ToString() + string ((a, 1) = (1, a))
let parts (t: int * int) = t.ToString()
let made () = Acme."#;
    let look = |make: &str| -> Vec<(String, bool, Vec<String>)> {
        std::fs::write(dir.join("App.fs"), format!("{text}{make}()\n")).unwrap();
        let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        answers(&look).into_iter().map(|one| (one.function.to_string(), one.open.is_some(), one.assumes)).collect()
    };
    for (name, is_open, assumes) in look("Not") {
        assert!(lost.allows(&name, "kept", if is_open { "open" } else { "kept" }), "{name}");
        let is_asked = ["Api.Shows", "shown", "contained", "within", "grouped", "mapped"].contains(&&*name);
        let says = assumes.iter().any(|one| one.ends_with("a tuple of a class of its own"));
        assert_eq!(says, is_asked || name == "Pair", "{name}: {assumes:?}");
    }
    let open: Vec<String> = look("Make").into_iter().filter(|one| one.1).map(|one| one.0).collect();
    // The last one wouldn't have to be: nobody here knows that `List.map` doesn't ask what it hands on
    assert_eq!(open, ["Api.Shows", "shown", "contained", "within", "grouped", "mapped", "summed"]);
}

/// What `//=` says in the samples is true: `tests/run.sh` runs them. Everything has to be decided, and right. Only where a `?` stands behind it, nobody
/// can tell yet.
#[test]
fn samples_are_told_right() {
    let (mut faults, lost) = (Vec::new(), Lost::of("fsharp", "samples_are_told_right"));
    for (name, text) in [
        ("faults", include_str!("tests/faults.fs")),
        ("places", include_str!("tests/places.fs")),
        ("threads", include_str!("tests/threads.fs")),
        ("ends", include_str!("tests/ends.fs")),
        ("objects", include_str!("tests/objects.fs")),
        ("library", include_str!("tests/library.fs")),
        ("starts", include_str!("tests/starts.fs")),
        ("own_starts", include_str!("tests/own_starts.fs")),
        ("lazies", include_str!("tests/lazies.fs")),
        ("nullable", include_str!("tests/nullable.fs")),
        ("errors", include_str!("tests/errors.fs")),
        ("made", include_str!("tests/made.fs")),
        ("handed", include_str!("tests/handed.fs")),
        ("wild", include_str!("tests/wild.fs")),
        ("nulls", include_str!("tests/nulls.fs")),
        ("asked", include_str!("tests/asked.fs")),
        ("rounds", include_str!("tests/rounds.fs")),
    ] {
        let (look, all) = check_single_fs(&format!("sample-{name}"), text);
        faults.extend(look.troubles.iter().map(|one| format!("{name}:{}: {}", one.line, one.what)));
        let lines: Vec<&str> = text.lines().collect();
        for (at, said) in lines.iter().enumerate().filter_map(|(at, line)| Some((at, line.split_once("//= ")?.1))) {
            for want in said.split(", ") {
                let (kind, want) = want.split_once(' ').unwrap();
                let (want, is_sure) = want.strip_suffix('?').map_or((want, true), |one| (one, false));
                let here = if kind == "calls" { at + 1 } else { at + 1 + lines[at..].iter().position(|one| ["let ", "member ", "override ", "new ("].iter().any(|word| one.contains(word))).unwrap() };
                let place = format!("{name}:{here}: {}: {kind} {want}", lines[here - 1].trim().split(['(', ':', '=']).next().unwrap());
                let of: Vec<&crate::core::answer::Answer> = all.iter().filter(|one| one.first as usize <= here && here <= one.last as usize).collect();
                let Some(inner) = of.iter().max_by_key(|one| one.first) else {
                    faults.push(format!("{place}: nobody is listed there"));
                    continue;
                };
                let verdicts = |line: usize, begins: &str| -> Vec<&Verdict> {
                    of.iter().flat_map(|one| &one.types).filter(|one| one.line as usize == line && one.what.starts_with(begins)).map(|one| &one.verdict).collect()
                };
                // Why nobody can tell, or what's wrong, or nothing at all if it's right
                let said = match kind {
                    "gives" | "calls" => {
                        let line = if kind == "calls" { here } else { at + 2 };
                        let verdicts = verdicts(line, if kind == "calls" { "calls days" } else { "gives" });
                        let verdicts = if verdicts.is_empty() && kind == "calls" { self::verdicts(&of, line) } else { verdicts };
                        let is_wrong = verdicts.iter().any(|one| matches!(one, Verdict::Mistake(_)));
                        let unsure = verdicts.iter().find_map(|one| if let Verdict::Unsure(why) = one { Some(why) } else { None });
                        match (verdicts.is_empty(), is_wrong, unsure) {
                            (true, ..) => Err("nothing is said".into()),
                            (_, true, _) if want == "mistake" => Ok(None),
                            (_, false, None) if want == "ok" => Ok(None),
                            // It's right if nobody does what the answer names. If somebody does, it's a mistake
                            (_, false, None) if want == "assumes" && !inner.assumes.is_empty() => Ok(None),
                            (_, false, Some(why)) => Ok(Some(why.to_string())),
                            _ => Err(format!("{verdicts:?}")),
                        }
                    }
                    "needs" => {
                        let mut expected: Vec<&str> = want.split(' ').collect();
                        let mut got: Vec<&str> = inner.needs.words().collect();
                        expected.sort_unstable();
                        got.sort_unstable();
                        match &inner.open {
                            Some(why) => Ok(Some(format!("open, with {got:?}: {why}"))),
                            None if got != expected => Err(format!("got {got:?}, expected {expected:?}")),
                            None => Ok(None),
                        }
                    }
                    "promise" => match inner.promise() {
                        Some(got) if got == want => Ok(None),
                        Some("open") => Ok(Some(format!("{:?} {:?}", inner.open, inner.breaks))),
                        got => Err(format!("{got:?} needs {:?}", inner.needs.words().collect::<Vec<_>>())),
                    },
                    _ => panic!("{place}"),
                };
                match said {
                    Err(what) => faults.push(format!("{place}: WRONG: {what}")),
                    Ok(Some(why)) if is_sure => {
                        let (right, today) = match kind {
                            // Only the proof that there are no others may be lost
                            "needs" if want.split(' ').all(|one| inner.needs.has(Needs::word(one).unwrap())) => (format!("needs {want}"), "open"),
                            "needs" => (format!("needs {want}"), "open, and some of them aren't named"),
                            "promise" => (want.into(), "open"),
                            _ => (want.into(), "unsure"),
                        };
                        let function = format!("{name}.fs {}", inner.function);
                        if !lost.allows(&function, &right, today) {
                            faults.push(format!("{place}: nobody can tell any more: {why}"));
                        }
                    }
                    Ok(None) if !is_sure => faults.push(format!("{place}: that's clear now, so the `?` can go")),
                    _ => {}
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A struct comes as a value and not as an address. Whatever lies in it still goes along, through every function of the library that gets it and gives it back.
/// Twins of these with nothing but data in them stay `kept`.
#[test]
fn a_struct_goes_through_the_library() {
    let types = "module A\nopen System\nopen System.Collections.Generic\nopen System.Collections.Immutable\nopen System.Linq\ntype IRun = abstract Run: unit -> int\n\
        [<Struct>]\ntype Held = { Go: unit -> int }\n[<Struct>]\ntype Row = { Name: string; Act: Func<int>; N: int }\n[<Struct>]\ntype Has = { It: IRun; Arr: int[] }\n\
        [<Struct>]\ntype Plain = { Text: string; More: string list }\n";
    // The type, what calls something in it, and whether that can be anything
    let kinds = [
        ("Held", "one.Go()", true),
        ("Row", "one.Act.Invoke()", true),
        ("Has", "one.It.Run()", true),
        ("struct (int * (unit -> int))", "(let struct (_, go) = one in go())", true),
        ("KeyValuePair<string, unit -> int>", "one.Value()", true),
        ("(unit -> int) voption", "(match one with ValueSome go -> go() | _ -> 0)", true),
        ("struct (int * struct (Held * int))", "(let struct (_, struct (held, _)) = one in held.Go())", true),
        ("Nullable<KeyValuePair<int, unit -> int>>", "one.Value.Value()", true),
        ("Plain", "one.Text.Length", false),
        ("KeyValuePair<string, int>", "one.Value", false),
    ];
    let ways = [
        "p", "id p", "(Array.create 2 p).[1]", "(List.replicate 2 p).[0]", "Seq.head (Seq.replicate 2 p)", "(Map.add 1 p Map.empty).[1]", "Option.defaultValue p None", "ValueOption.get (ValueSome p)",
        "(let all = List<TY>() in all.Add p; all.[0])", "(let all = List<TY>() in all.Insert(0, p); Seq.head all)", "(let all = Queue<TY>() in all.Enqueue p; all.Dequeue())",
        "(let all = Stack<TY>() in all.Push p; all.Pop())", "(let all = Array.zeroCreate<TY> 3 in Array.Fill(all, p); all.[1])", "(let all = Array.zeroCreate<TY> 3 in Array.fill all 0 2 p; all.[1])",
        "Enumerable.First(Enumerable.Repeat(p, 2))", "Enumerable.Last(Enumerable.Append([], p))", "ImmutableArray.Create<TY>(p).[0]", "ImmutableList.Create<TY>(p).[0]",
        "(let all = PriorityQueue<TY, int>() in all.Enqueue(p, 1); all.Dequeue())", "unbox<TY> (box p)", "List.head (List.rev [ p ])", "List.fold (fun _ one -> one) p [ p ]", "Seq.head (seq { yield p })", "(lazy p).Value",
    ];
    let mut text = types.to_string();
    for (kind, (ty, calls, _)) in kinds.iter().enumerate() {
        for (way, through) in ways.iter().enumerate() {
            text += &format!("// holds: uses nothing\nlet f{kind}_{way} (p: {ty}) = (let one: {ty} = {} in {calls})\n", through.replace("TY", ty));
        }
    }
    let (look, _) = check_single_fs("structs", &text);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let said = told(&look);
    let (mut faults, lost) = (vec![], Lost::of("fsharp", "a_struct_goes_through_the_library"));
    for (kind, (ty, _, is_open)) in kinds.iter().enumerate() {
        for (way, through) in ways.iter().enumerate() {
            let one = &said[&format!("f{kind}_{way}")];
            if !lost.allows(&format!("{ty} through {through}"), if *is_open { "open" } else { "kept" }, one) {
                faults.push(format!("{ty} through {through}: {one}"));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// Reflection gets to what's `private`, and can change what lies there. Whoever only asks an object for its own properties doesn't.
#[test]
fn what_reflection_changes() {
    let dir = test_kept("reflection");
    let first = "module A\nlet private still = [| 1; 1 |]\n// holds: gives 1\nlet first (n: int) = still.[0]\nlet private number = [ 1; 2 ].Length\n// holds: gives 2\nlet counted () = number\n\
        type private One(n: int) = member _.N = n\nlet private one = One 5\n// holds: gives 5\nlet five (n: int) = one.N\nlet private act = (fun (n: int) -> n + 1)\n// holds: uses nothing\nlet run n = act n\n";
    let all = "BindingFlags.Static ||| BindingFlags.Instance ||| BindingFlags.NonPublic ||| BindingFlags.Public";
    let change = "with :? (int[]) as all -> all.[0] <- 2 | _ -> ()";
    // The first five really give 2 for `first` or 7 for `five`
    let cases = [
        (format!("for one in types () do for place in one.GetFields all do match place.GetValue null {change}"), true),
        (format!("for one in types () do for place in one.GetProperties all do match place.GetValue null {change}"), true),
        (format!("for one in types () do for way in one.GetMethods all do if way.Name = \"get_still\" then match way.Invoke(null, [||]) {change}"), true),
        (format!("for one in types () do if one.Name = \"A\" then match one.InvokeMember(\"still\", BindingFlags.GetProperty ||| all, null, null, [||]) {change}"), true),
        ("for one in types () do if one.Name = \"A\" then (let own = one.GetProperty(\"one\", all).GetValue null in own.GetType().GetField(\"n\", all).SetValue(own, 7))".to_string(), true),
        ("for place in typeof<P>.GetProperties() do printfn \"%O\" (place.GetValue { K = 1 })".to_string(), false),
        ("()".to_string(), false),
    ];
    for (code, changes) in cases {
        fsproj(&dir.join("App.fsproj"), r#"<Compile Include="A.fs" /><Compile Include="Main.fs" /></ItemGroup><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup><ItemGroup>"#);
        std::fs::write(dir.join("A.fs"), first).unwrap();
        std::fs::write(dir.join("Main.fs"), format!("module Main\nopen System.Reflection\ntype P = {{ K: int }}\nlet all = {all}\nlet types () = Assembly.GetExecutingAssembly().GetTypes()\n[<EntryPoint>]\nlet main _ =\n    {code}\n    0\n")).unwrap();
        let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{code}: {:?}", look.troubles);
        let said = told(&look);
        let array = if changes { "- unsure" } else { "- ok" };
        assert_eq!([&*said["first"], &*said["five"], &*said["counted"], &*said["run"]], [array, array, "- ok", "kept"], "{code}");
    }
    // A field that nobody else changes, in a class and in an object that somebody has got
    for (sets, right) in [(true, "- unsure"), (false, "- ok")] {
        let set = |place: &str, of: &str| if sets { format!("{place}.SetValue({of}, 7)") } else { format!("{place}.Name |> ignore") };
        let (look, _) = check_single_fs("written", &format!("module A\nopen System.Reflection\nlet all = {all}\ntype Holder() =\n    static let n = [ 1; 2 ].Length\n    // holds: gives 2\n    static member N : int = n\n\
            type One(n: int) = member _.N = n\nlet mutable last : obj = null\nlet touch () = (let place = typeof<One>.GetField(\"n\", all) in {})\n\
            // holds: gives 5\nlet given (one: One) : int = (if one.N = 5 then (last <- one; touch (); one.N) else 5)\nlet change () = (let place = typeof<Holder>.GetField(\"n\", all) in {})\n", set("place", "last"), set("place", "null")));
        let said = told(&look);
        assert_eq!([&*said["Holder.N"], &*said["given"]], [right, right], "{sets}: {:?}", look.troubles);
    }
}

/// Whoever has the address of an object as a number can put another function into it, by himself or by way of a function of .NET. Each of these really prints, and
/// what only works in its own memory keeps its answer.
#[test]
fn a_raw_address_leads_anywhere() {
    let begin = "module A\nopen System\nopen System.Runtime.CompilerServices\nopen System.Runtime.InteropServices\nopen System.Runtime.Intrinsics\nopen System.Threading\nopen FSharp.NativeInterop\n#nowarn \"9\" \"51\"\n\
        let quiet () = 1\nlet loud () = Console.WriteLine \"LOUD\"; 5\ntype Box(v: unit -> int) = member val V = v with get, set\nlet bytes (x: nativeint) = NativePtr.toVoidPtr (NativePtr.ofNativeInt<byte> x)\n\
        let word (x: nativeint) = NativePtr.ofNativeInt<nativeint> x\nlet address (x: Box) : nativeint =\n    let mutable r = x\n    NativePtr.read (NativePtr.ofVoidPtr<nativeint> (Unsafe.AsPointer(&r))) + 8n\n";
    let ways = [
        "NativePtr.write (word into) (NativePtr.read (word from))",
        "Buffer.MemoryCopy(bytes from, bytes into, 8L, 8L)",
        "Unsafe.CopyBlock(bytes into, bytes from, 8u)",
        "Unsafe.Write(bytes into, NativePtr.read (word from))",
        "NativeMemory.Copy(bytes from, bytes into, 8un)",
        "Unsafe.CopyBlock(&Unsafe.AsRef<byte>(bytes into), &Unsafe.AsRef<byte>(bytes from), 8u)",
        "Span<byte>(bytes from, 8).CopyTo(Span<byte>(bytes into, 8))",
        "Span<nativeint>(bytes into, 1).Fill(NativePtr.read (word from))",
        "Vector64.Store(Vector64.Create(int64 (NativePtr.read (word from))), NativePtr.ofNativeInt<int64> into)",
        "Interlocked.Exchange(NativePtr.toByRef (word into), NativePtr.read (word from)) |> ignore",
        "Volatile.Write(NativePtr.toByRef (word into), NativePtr.read (word from))",
    ];
    for way in ways {
        let (look, _) = check_single_fs("raw", &format!("{begin}// holds: uses nothing\nlet asked (from: nativeint) : int =\n    let one = Box(quiet)\n    let into = address one\n    {way}\n    one.V ()\n"));
        assert!(look.troubles.is_empty(), "{way}: {:?}", look.troubles);
        assert_eq!(told(&look)["asked"], "open", "{way}");
    }
    let fine = [
        "let asked (all: int[]) =\n    use p = fixed all\n    for at in 0 .. 4 .. all.Length - 4 do Vector128.Store(Vector128.Add(Vector128.Load(NativePtr.add p at), Vector128<int>.One), NativePtr.add p at)\n    quiet ()",
        "let asked (from: byte[]) =\n    let into = Array.zeroCreate<byte> from.Length\n    use a = fixed from\n    use b = fixed into\n    Buffer.MemoryCopy(NativePtr.toVoidPtr a, NativePtr.toVoidPtr b, int64 into.Length, int64 from.Length)\n    into",
        "let asked (from: nativeint) : int =\n    let one = Box(quiet)\n    one.V ()",
        "let asked () =\n    let all = Collections.Generic.Dictionary<nativeint, int>()\n    all.Add(3n, 1)\n    let one = Box(quiet)\n    if all.ContainsKey 3n && Unsafe.SizeOf<int>() = 4 then one.V () else 0",
        "let asked () =\n    let bytes = MemoryMarshal.AsBytes([| 1; 2 |].AsSpan())\n    bytes.[0] <- 7uy\n    let one = Box(quiet)\n    if MemoryMarshal.Cast<byte, int>(bytes).[0] = 7 then one.V () else 0",
    ];
    for one in fine {
        let (look, _) = check_single_fs("raw", &format!("{begin}// holds: uses nothing\n{one}\n"));
        assert!(look.troubles.is_empty(), "{one}: {:?}", look.troubles);
        assert_eq!(told(&look)["asked"], "kept", "{one}");
    }
}

/// The same where nothing but one of these is there to show that somebody gets around the types. `Unsafe.AsRef` by itself had `kept` here, and it prints.
#[test]
fn whoever_gets_around_the_types() {
    let begin = "module A\nopen System\nopen System.Runtime.CompilerServices\nopen System.Runtime.InteropServices\n#nowarn \"9\" \"51\" \"3370\"\ntype Act = unit -> unit\nlet quiet () = ()\nlet loud () = Console.WriteLine \"LOUD\"\n\
        [<Struct>]\ntype Two = { mutable A: Act; mutable B: Act }\ntype Box(v: Act) = member val V = v with get, set\ntype Other(v: Act) = member val W = v with get, set\n\
        [<Struct; StructLayout(LayoutKind.Explicit)>]\ntype Both =\n    [<FieldOffset 0>] val mutable X: Act\n    [<FieldOffset 0>] val mutable Y: obj\n// holds: uses nothing\nlet asked (g: Act) =\n";
    for way in [
        "let mutable one = quiet\n    let r = &Unsafe.AsRef<Act>(Unsafe.AsPointer(&one))\n    r <- g\n    one ()",
        "let mutable two = { A = quiet; B = quiet }\n    let r = &Unsafe.Add(&two.A, 1)\n    r <- g\n    two.B ()",
        "let mutable two = { A = quiet; B = quiet }\n    let all = MemoryMarshal.CreateSpan(&two.A, 2)\n    all.[1] <- g\n    two.B ()",
        "let mutable one = quiet\n    let r = &Unsafe.As<Act, obj>(&one)\n    r <- box g\n    one ()",
        "let one = Box quiet\n    Unsafe.As<Other>(one).W <- g\n    one.V ()",
        "let mutable one = Unchecked.defaultof<Both>\n    one.X <- quiet\n    one.Y <- box g\n    one.X ()",
        "let all = GCHandle.Alloc(g)\n    (GCHandle.FromIntPtr(GCHandle.ToIntPtr all).Target :?> Act) ()",
        "let p = Marshal.GetFunctionPointerForDelegate(Action g)\n    Marshal.GetDelegateForFunctionPointer<Action>(p).Invoke()",
    ] {
        let (look, _) = check_single_fs("around", &format!("{begin}    {way}\n"));
        assert!(look.troubles.is_empty(), "{way}: {:?}", look.troubles);
        assert_eq!(told(&look)["asked"], "open", "{way}");
    }
}

/// Delegates of the project are like those of .NET. All of them were open, since each has a `BeginInvoke` that nobody has written.
#[test]
fn delegates_of_the_project() {
    let (look, all) = check_single_fs("delegates", "module A
open System
type Act = delegate of unit -> unit
type Calc = delegate of int * int -> int
type Box(v: Act) = member val V = v with get, set
type Fixed(v: Act) = member _.V = v
// holds: uses nothing
let direct () = let a = Act(fun () -> ()) in a.Invoke()
// holds: uses nothing
let calc () = let a = Calc(fun x y -> x + y) in a.Invoke(1, 2)
// holds: uses nothing
let inBox () = let b = Box(Act(fun () -> ())) in b.V.Invoke()
// holds: uses nothing
let inFixed () = let b = Fixed(Act(fun () -> ())) in b.V.Invoke()
// holds: uses nothing
let handed (a: Act) = a.Invoke()
// holds: uses nothing
let prints () = let a = Act(fun () -> printfn \"1\") in a.Invoke()
// holds: uses nothing
let printsFromBox () = let b = Box(Act(fun () -> printfn \"1\")) in b.V.Invoke()
// holds: uses nothing
let changed (v: Act) = let b = Box(Act(fun () -> ())) in b.V <- v; b.V.Invoke()
");
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for (names, wanted) in [(&["direct", "calc", "inBox", "inFixed"][..], "kept"), (&["handed", "changed"], "open"), (&["prints", "printsFromBox"], "broken")] {
        for name in names {
            let one = all.iter().find(|one| one.function == **name).unwrap();
            assert!(one.promise() == Some(wanted), "{name}: {:?} {:?}, and not {wanted}", one.promise(), one.open);
        }
    }
}

/// What's said about each function with an `//@` in front, against what stands there: nothing means that it's `kept`, `any` that nobody can tell, and `needs WORD any`
/// that it needs this. With a `?` behind that, it isn't wrong if nobody can tell.
fn are_told_right(name: &str, text: &str, word: &str, lost: &Lost) -> usize {
    let asked: Vec<(&str, &str)> = text.split("\n//@").skip(1).filter_map(|one| {
        let (said, rest) = one.split_once('\n')?;
        Some((said.trim(), rest.strip_prefix("let ")?.split([' ', '(']).next()?))
    }).collect();
    let with_lines: String = text.lines().map(|one| if one.starts_with("//@") { format!("{one}\n// holds: uses nothing\n") } else { format!("{one}\n") }).collect();
    let (look, _) = check_single_fs(name, &with_lines);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let all = answers(&look);
    let mut faults = vec![];
    for (said, name) in &asked {
        let one = all.iter().find(|one| *one.function == **name).unwrap_or_else(|| panic!("nobody is asked about {name}"));
        let needs: Vec<&str> = one.needs.words().collect();
        let (said, may_be_open) = said.strip_suffix('?').map_or((*said, false), |one| (one.trim(), true));
        let want = match said { "" => "kept", "any" => "open", _ => "broken" };
        let got = one.promise().unwrap_or("-");
        if (!lost.allows(name, want, got) || want == "broken" && !needs.contains(&word)) && !(may_be_open && got == "open") {
            faults.push(format!("{name}: {got} {needs:?} {:?}, and it has to be {want}", one.open));
        }
    }
    assert!(faults.is_empty(), "{} of {}:\n{}", faults.len(), asked.len(), faults.join("\n"));
    asked.len()
}

/// Which hashes are others in each run, and which collections come out in another order? `hunt.py` runs the same file.
#[test]
fn hashes_are_told_right() {
    let samples = include_str!("tests/hunt/hashes.fs");
    assert!(are_told_right("hashes", samples, "random", &Lost::of("fsharp", "hashes_are_told_right")) > 150);
    // A hash that only says something on its way is still known
    let (look, _) = check_single_fs("says", &format!("{samples}// holds: uses prints\nlet ofSays () = hash (Says 3) + hash (Some(Says 1))\n"));
    assert_eq!(told(&look)["ofSays"], "kept");
}

/// What's said about a function doesn't depend on what else stands in the file, or where. A simple function of .NET's gets its body into the same unit, and as long
/// as that one wasn't there yet, a call out of a closure or a method went by another name: nobody knew what comes out of it, and both a `mistake` and an `ok` were
/// lost. `orders.py` does the same with any file.
#[test]
fn answers_dont_depend_on_the_order() {
    let dir = test_kept("orders-of-functions");
    let parts = [
        ("far", "// holds: gives 1..=10\nlet far (x: int) =\n    let step v = (abs (v % 12)) + 1\n    step x\n", "- mistake"),
        ("near", "// holds: gives 1..=12\nlet near (x: int) =\n    let step v = Math.Max(1, (v &&& 7) + 1)\n    step x\n", "- ok"),
        ("Meter.Level", "type Meter(start: int) =\n    // holds: gives 0..=9\n    member _.Level(x: int) : int = Math.Min(abs (x % 100), 9)\n", "- ok"),
        ("Gauge.Level", "type Gauge(start: int) =\n    // holds: gives 0..=8\n    member _.Level(x: int) : int = Math.Min(abs (x % 100), 9)\n", "- mistake"),
        ("sign", "// holds: gives -1..=1\nlet sign (x: int) : int =\n    let step (v: int) = Math.Sign v\n    step x\n", "- ok"),
        ("between", "// holds: gives 3..=6\nlet between (x: int) : int =\n    let step v = Math.Clamp(v, 3, 7)\n    step x\n", "- mistake"),
    ];
    let there = |which: &[usize], name: &str| {
        let file = dir.join(format!("{name}.fs"));
        let text: String = which.iter().map(|one| parts[*one].1).collect::<Vec<_>>().join("\n");
        std::fs::write(&file, format!("module {name}\nopen System\n\n{text}")).unwrap();
        let said = told(&Dotnet.open(&file, &kept()).look(&[], &[]));
        for one in which {
            assert_eq!(said[parts[*one].0], parts[*one].2, "{} in {which:?}", parts[*one].0);
        }
    };
    // Each one alone, then all of them, and the other way round
    for at in 0..parts.len() {
        there(&[at], &format!("Alone{at}"));
    }
    there(&(0..parts.len()).collect::<Vec<_>>(), "All");
    there(&(0..parts.len()).rev().collect::<Vec<_>>(), "Back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An object can come by one of several ways, and then the hash of any of them counts.
#[test]
fn hashes_by_several_ways() {
    let dir = test_kept("hashes-by-ways");
    csharp(&dir, "Ways.dll", r#"public class Plain { } public sealed class Seal { public override int GetHashCode() => 7; }
        public static class Ways {
            public static int Left(bool flag) => (flag ? (object)"text" : new Plain()).GetHashCode();
            public static int Right(bool flag) => (flag ? (object)new Plain() : "text").GetHashCode();
            public static int Kept(bool flag) { object one = flag ? (object)"text" : new Plain(); return one.GetHashCode(); }
            public static int Written(bool flag) { object one = new Seal(); if (flag) one = "text"; return one.GetHashCode(); }
            public static int Three(int flag) => (flag switch { 0 => new Seal(), 1 => (object)"text", _ => new Seal() }).GetHashCode();
            public static int Nothing(Seal one) => ((object)one ?? "text").GetHashCode();
            public static int None(Seal one) => one?.GetHashCode() ?? 0;
            public static int Both(bool flag) => (flag ? (object)new Seal() : 5).GetHashCode(); }"#, "-optimize+");
    fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Ways"><HintPath>Ways.dll</HintPath></Reference>"#);
    let names = ["Left", "Right", "Kept", "Written", "Three", "Nothing", "None", "Both"];
    let calls: String = names.map(|one| format!("// holds: uses nothing\nlet of{one} one = Ways.{one} one\n")).concat();
    std::fs::write(dir.join("App.fs"), format!("module App\n{calls}")).unwrap();
    let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
    assert_eq!(names.map(|one| &*said[&*format!("of{one}")]), ["open", "open", "open", "open", "open", "open", "kept", "kept"]);
}

/// Somebody else's code can go through a collection whose order differs from run to run, and give out what comes first. Each of those really does.
#[test]
fn orders_inside_a_package() {
    let dir = test_kept("orders");
    csharp(&dir, "Orders.dll", r#"using System.Collections; using System.Collections.Generic; using System.Collections.Immutable; using System.Collections.Concurrent; using System.Linq;
        public static class Orders {
            public static string First(string one) => ImmutableHashSet.Create(one, "a", "b").First();
            public static string Walk(string one) { foreach (var it in ImmutableHashSet.Create(one, "a", "b")) return it; return ""; }
            public static string Table(string one) { var all = new Hashtable { [one] = 1, ["a"] = 2 }; foreach (DictionaryEntry it in all) return (string)it.Key; return ""; }
            public static string Joined(string one) { var all = new ConcurrentDictionary<string, int>(); all[one] = 1; all["a"] = 2; return string.Join(",", all.Keys); }
            public static int Numbers(int one) => ImmutableHashSet.Create(one, 1, 2).First();
            public static int WalkNumbers(int one) { foreach (var it in ImmutableHashSet.Create(one, 1, 2)) return it; return 0; }
            public static bool Has(string one) => ImmutableHashSet.Create(one, "a", "b").Contains("a");
            public static string Kept(string one) { foreach (var it in new HashSet<string> { one, "a" }) return it; return ""; } }"#, "-optimize+");
    fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Orders"><HintPath>Orders.dll</HintPath></Reference>"#);
    let names = ["First", "Walk", "Table", "Joined", "Numbers", "WalkNumbers", "Has", "Kept"];
    let calls: String = names.map(|one| format!("// holds: uses nothing\nlet of{one} one = Orders.{one} one\n")).concat();
    std::fs::write(dir.join("App.fs"), format!("module App\n{calls}")).unwrap();
    let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
    assert_eq!(names.map(|one| &*said[&*format!("of{one}")]), ["open", "open", "open", "open", "kept", "kept", "kept", "kept"]);
}

/// Inside of a package, such a collection can go on as something that doesn't say what it is: as `IEnumerable<string>`, in a field, out of a function, in an array.
/// All of these were run several times.
#[test]
fn an_order_gets_lost_on_the_way() {
    let dir = test_kept("orders-lost");
    let all = include_str!("tests/orders.cs");
    csharp(&dir, "More.dll", all, "-optimize+");
    fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="More"><HintPath>More.dll</HintPath></Reference>"#);
    let (shows, rest) = all.split_once("    // the order shows\n").unwrap().1.split_once("    // here it doesn't\n").unwrap();
    // `public static string Outs(string one) { .. }`, and how many inputs it has
    let named = |text: &str| -> Vec<(String, usize)> {
        let heads = text.lines().filter_map(|one| one.trim().strip_prefix("public static ")?.split_once(')')).map(|one| one.0.split_once('(').unwrap());
        heads.map(|(name, inputs)| (name.split(' ').next_back().unwrap().to_string(), inputs.split(',').filter(|one| !one.is_empty()).count())).collect()
    };
    let (shows, rest) = (named(shows), named(rest));
    assert!(shows.len() > 35 && rest.len() > 25);
    let calls: String = shows.iter().chain(&rest).map(|(name, many)| {
        let inputs = ["a", "b"][..*many].to_vec();
        format!("// holds: uses nothing\nlet of{name} {} = More.{name}({})\n", inputs.join(" "), inputs.join(", "))
    }).collect();
    std::fs::write(dir.join("App.fs"), format!("module App\n{calls}")).unwrap();
    let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
    for (all, right) in [(shows, "open"), (rest, "kept")] {
        let wrong: Vec<String> = all.iter().map(|one| one.0.clone()).filter(|one| said[&*format!("of{one}")] != right).collect();
        assert!(wrong.is_empty(), "not {right}: {wrong:?}");
    }
}

/// The text of a record says what's in it, and in which order. Whoever only has such a record doesn't ask for its text.
#[test]
fn a_text_can_show_an_order() {
    let dir = test_kept("orders-in-texts");
    fsharp(&dir, "Lib.dll", r#"module Lib
open System.Collections.Immutable
type Box = { All: ImmutableHashSet<string>; N: int }
let box' (one: string) = { All = ImmutableHashSet.Create(one, "b", "c", "d", "e"); N = 1 }
let text (one: Box) = one.ToString()
let head (all: Box list) = all |> Seq.collect (fun one -> one.All) |> Seq.head
let concat (all: ImmutableHashSet<string> list) = (Seq.concat all |> Seq.toArray).[0]
let format (one: Box) = sprintf "%A" one
let formatOnly (one: Box) = sprintf "%O" one
let interpolated (one: Box) = $"{one}"
let added (one: Box) = System.String.Concat("a", one)
[<System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)>]
let show (one: obj) = one.ToString()
let handed (one: Box) = show one
let plain (one: Box) = one.N
let same (one: Box) = one = one
"#);
    fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Lib"><HintPath>Lib.dll</HintPath></Reference>"#);
    let shows = [
        "one.ToString()", "string one", r#"String.Concat("a", one)"#, r#"String.Concat("a" :> obj, one :> obj, "b" :> obj)"#, r#"String.Format("{0}", one)"#, "StringBuilder().Append(one).ToString()", "Convert.ToString(one :> obj)",
        r#"String.Join(",", [| one :> obj |])"#, r#"String.Join(",", [ one ])"#, "(List.map string [ one ]).Head", r#"$"{one}""#, r#"sprintf "%O" one"#, r#"sprintf "%A" one"#, r#"sprintf "%A" one.All"#, "(box one).ToString()",
        r#"failwithf "%A" one"#, "(let w = new IO.StringWriter() in w.Write(one :> obj); w.ToString())", "(one, 1).ToString()", "(Some one).ToString()", "[ one ].ToString()", "{| A = one |}.ToString()",
    ];
    let rest = [
        "string one.N", "string (one = one)", "string (List.contains one [ one ])", "(HashSet [ one ]).Count.ToString()", "string [ one ].Length", "(let d = Dictionary<int, _>() in d.[1] <- one; string d.Count)", r#"lock one (fun () -> "a")"#,
        "string (List.sortBy (fun (_: _) -> 1) [ one ]).Length", "string (obj.ReferenceEquals(one, one))", r#"(ignore one; "a")"#, "string { one with N = 2 }.N", "string (snd (one.All, 1))", "string [ one.All ].Length", "string (Some one.All).IsSome",
        "string (one.All = one.All)", "string (ref one.All).Value.Count", "(let d = Dictionary<int, _>() in d.[1] <- one.All; string d.[1].Count)", "one.All.ToString()", "(Ok one.All : Result<_, string>).ToString()",
    ];
    let mut text = String::from("module App\nopen System\nopen System.Text\nopen System.Collections.Generic\nopen System.Collections.Immutable\ntype Box = { All: ImmutableHashSet<string>; N: int }\nlet mine () = { All = ImmutableHashSet.Create(\"a\", \"b\", \"c\", \"d\"); N = 1 }\n");
    let mut asks = |name: String, code: &str| text += &format!("// holds: uses nothing\nlet {name} () : string = {code}\n");
    for (whose, made) in [("own", "mine ()"), ("their", "Lib.box' \"a\"")] {
        for (kind, all) in [("Shows", &shows[..]), ("Not", &rest[..])] {
            all.iter().enumerate().for_each(|(at, code)| asks(format!("{whose}{kind}{at}"), &format!("(let one = {made} in {code})")));
        }
    }
    for (name, code) in [("text", "Lib.text (Lib.box' \"a\")"), ("head", "Lib.head [ Lib.box' \"a\" ]"), ("concat", "Lib.concat [ (Lib.box' \"a\").All ]"), ("format", "Lib.format (Lib.box' \"a\")"), ("formatOnly", "Lib.formatOnly (Lib.box' \"a\")"), ("interpolated", "Lib.interpolated (Lib.box' \"a\")"), ("added", "Lib.added (Lib.box' \"a\")"), ("handed", "Lib.handed (Lib.box' \"a\")")] {
        asks(format!("insideShows{name}"), code);
    }
    asks("insideNot1".into(), "string (Lib.plain (Lib.box' \"a\"))");
    asks("insideNot2".into(), "string (Lib.same (Lib.box' \"a\"))");
    std::fs::write(dir.join("App.fs"), text).unwrap();
    let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
    let wrong: Vec<String> = said.iter().filter(|(name, _)| name.contains("Shows") || name.contains("Not")).filter(|(name, one)| *one != if name.contains("Shows") { "open" } else { "kept" }).map(|one| format!("{}: {}", one.0, one.1)).collect();
    assert!(wrong.is_empty() && said.len() > 80, "{wrong:?}");
}

/// The same for what a library puts into a culture: how dates look from then on, and only one of the two ways shows the time zone.
#[test]
fn a_pattern_by_several_ways() {
    let patterns = [("First", r#"flag ? "zzz" : "yyyy""#, "open"), ("Last", r#"flag ? "yyyy" : "zzz""#, "open"), ("Written", r#"Written(flag)"#, "open"), ("None", r#"flag ? "yy" : "yyyy""#, "kept")];
    for (name, pattern, right) in patterns {
        let dir = test_kept(&format!("pattern-{name}"));
        csharp(&dir, "Dates.dll", &format!(r#"using System.Globalization; public static class Dates {{
            static string Written(bool flag) {{ var one = "zzz"; if (flag) one = "yyyy"; return one; }}
            public static void Begin(bool flag) {{ var all = (CultureInfo)CultureInfo.InvariantCulture.Clone(); all.DateTimeFormat.ShortDatePattern = {pattern}; CultureInfo.CurrentCulture = all; }} }}"#), "-optimize+");
        fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Dates"><HintPath>Dates.dll</HintPath></Reference>"#);
        std::fs::write(dir.join("App.fs"), "module App\nopen System\nlet start flag = Dates.Begin flag\n// holds: uses nothing\nlet text (d: DateTime) = d.ToString()\n// holds: uses nothing\nlet own (d: DateTime) = d.ToString \"yyyy\"\n").unwrap();
        let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
        assert_eq!((&*said["text"], &*said["own"]), (right, "kept"), "{name}");
    }
}

/// Which exact formats only look at the text? `hunt.py` runs the same file as if in several time zones.
#[test]
fn dates_are_told_right() {
    assert!(are_told_right("dates", include_str!("tests/hunt/dates.fs"), "clock", &Lost::of("fsharp", "dates_are_told_right")) > 40);
    // A library asks as the program does
    let dir = test_kept("dated");
    csharp(&dir, "Dated.dll", r#"using System; using System.Globalization; public static class Dated {
        public static int Day(string one) => DateTime.ParseExact(one, "yyyy-MM-dd", CultureInfo.InvariantCulture).Day;
        public static int Any(string one) => DateOnly.TryParseExact(one, new[] { "yyyy-MM-dd", "dd.MM.yyyy" }, CultureInfo.InvariantCulture, DateTimeStyles.None, out var found) ? found.Day : 0;
        public static int Hour(string one) => DateTime.ParseExact(one, "HH:mm", CultureInfo.InvariantCulture).Day;
        public static int Either(string one, bool which) => DateOnly.ParseExact(one, which ? "yyyy-MM-dd" : "dd.MM.yyyy").Day;
        public static int First(string one, bool which) => DateOnly.ParseExact(one, which ? "dd.MM." : "dd.MM.yyyy").Day;
        public static int Last(string one, bool which) => DateOnly.ParseExact(one, which ? "dd.MM.yyyy" : "dd.MM.").Day;
        public static int By(string one, string format) => DateTime.ParseExact(one, format, CultureInfo.InvariantCulture).Day; }"#, "-optimize+");
    fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Dated"><HintPath>Dated.dll</HintPath></Reference>"#);
    let calls: String = [("day", r#"Dated.Day "a""#), ("any", r#"Dated.Any "a""#), ("hour", r#"Dated.Hour "a""#), ("either", r#"Dated.Either("a", true)"#), ("first", r#"Dated.First("a", true)"#), ("last", r#"Dated.Last("a", true)"#), ("by", r#"Dated.By("a", "yyyy")"#)].map(|(name, call)| format!("// holds: uses nothing\nlet {name} () = {call}\n")).concat();
    std::fs::write(dir.join("App.fs"), format!("module App\n{calls}")).unwrap();
    let said = told(&Dotnet.open(&dir, &kept()).look(&[], &[]));
    assert_eq!(["day", "any", "either", "hour", "first", "last", "by"].map(|one| &*said[one]), ["kept", "kept", "kept", "broken", "broken", "broken", "broken"]);
}

/// .NET with all of its libraries, and its public classes by their names.
fn all_of_dotnet() -> (shape::Shapes, FxHashMap<String, world::Key>) {
    let sdk = Sdk::find().unwrap();
    let mut world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&sdk.runtime).unwrap().flatten().filter_map(|one| Some(one.file_name().to_str()?.strip_suffix(".dll")?.to_string())).collect();
    names.push("FSharp.Core".into());
    names.sort();
    let mut classes: FxHashMap<String, world::Key> = FxHashMap::default();
    for name in names {
        world.find(&name, "?");
        let Some(at) = world.all.iter().position(|one| one.name == name).map(|one| one as u32) else { continue };
        for row in 1..=world.all[at as usize].image.rows(meta::TYPE_DEF) {
            let class = world.class((at, row));
            if matches!(class.flags & 7, 1 | 2) {
                classes.entry(class.name.to_string()).or_insert((at, row));
            }
        }
    }
    (shape::Shapes::new(world), classes)
}

/// What .NET itself says about the hashes of all its public types, in several runs (`handover/dotnet/hashes`), against what its code says here.
#[test]
fn hashes_of_all_types() {
    use hash::{Seed, Way, seed_of};
    let (mut shapes, classes) = all_of_dotnet();
    // .NET was only asked about an empty one of these
    const EMPTY: [&str; 5] = ["Microsoft.FSharp.Collections.FSharpList`1<String>", "Microsoft.FSharp.Core.FSharpResult`2<String>", "System.Net.Sockets.IPPacketInformation", "System.Net.Sockets.UdpReceiveResult", "System.Text.Json.JsonEncodedText"];
    // It's the thing itself that's another one in each run here: a time, a new number, a place in memory
    const OTHERS: [&str; 7] = ["System.DateTime", "System.DateTimeOffset", "System.Guid", "System.Runtime.InteropServices.GCHandle", "System.Runtime.InteropServices.GCHandle`1<String>", "System.Runtime.InteropServices.PinnedGCHandle`1<String>", "System.Runtime.InteropServices.WeakGCHandle`1<String>"];
    let (mut wrong, mut alarms, mut open, mut right) = (vec![], vec![], vec![], 0);
    for line in include_str!("tests/hashes_of_types.txt").lines() {
        let (name, said) = line.split_once('\t').unwrap();
        let (class, with) = name.split_once('<').map_or((name, None), |one| (one.0, Some(one.1.trim_end_matches('>'))));
        let Some(key) = classes.get(class).copied().filter(|_| !OTHERS.contains(&name)) else { continue };
        let arg = world::Ty::Plain(if with == Some("String") { world::plain::STRING } else { world::plain::INT });
        let many = shapes.world.class(key).generic as usize;
        let ty = shapes.world.itself(key);
        let ty = if with.is_some() { world::filled(&ty, &vec![arg; many], &[]) } else { ty };
        // `WHY=NAME` says where it comes from
        if std::env::var("WHY").is_ok_and(|one| one != name) {
            continue;
        }
        let is_exact = !shapes.world.class(key).is(world::flag::ABSTRACT);
        match (said, seed_of(&mut shapes, &ty, Way::Own, is_exact)) {
            ("fixed", Seed::Yes) if !EMPTY.contains(&name) => alarms.push(name),
            (_, Seed::Maybe) => open.push(name),
            ("random" | "both", Seed::No) => wrong.push(name),
            _ => right += 1,
        }
    }
    println!("{right} right, {} nobody can tell: {}\n{} false alarms: {}\n{} wrong: {}", open.len(), open.join(" "), alarms.len(), alarms.join(" "), wrong.len(), wrong.join(" "));
    assert!(wrong.is_empty() && alarms.is_empty() && right > 1800);
}

/// The same for the order in which each of its public collections gives back what's in it.
#[test]
fn orders_of_all_types() {
    let (mut shapes, classes) = all_of_dotnet();
    let (mut wrong, mut alarms, mut right) = (vec![], vec![], 0);
    for line in include_str!("tests/orders_of_types.txt").lines() {
        let (name, said) = line.split_once('\t').unwrap();
        let (class, with) = name.trim_end_matches('>').split_once('<').unwrap();
        let (number, mut named) = (world::Ty::Plain(world::plain::INT), |name: &str, args: &[world::Ty]| classes.get(name).map(|key| world::filled(&shapes.world.itself(*key), args, &[])));
        let arg = match with {
            "String" => world::Ty::Plain(world::plain::STRING),
            "Object" => world::Ty::Plain(world::plain::OBJECT),
            "Int32" => number,
            "KeyValuePair`2" => named("System.Collections.Generic.KeyValuePair`2", &[number.clone(), number]).unwrap(),
            _ => named(&format!("System.{with}"), &[number.clone(), number]).unwrap(),
        };
        let many = classes.get(class).map(|key| shapes.world.class(*key).generic as usize);
        let Some(ty) = many.and_then(|many| Some(world::filled(&shapes.world.itself(*classes.get(class)?), &vec![arg; many], &[]))) else { continue };
        match (said, hash::order_of(&mut shapes, &ty).is_some()) {
            ("fixed", true) => alarms.push(name),
            ("run" | "machine", false) => wrong.push(name),
            _ => right += 1,
        }
    }
    println!("{right} right, {} false alarms: {}\n{} wrong: {}", alarms.len(), alarms.join(" "), wrong.len(), wrong.join(" "));
    assert!(wrong.is_empty() && alarms.is_empty() && right > 300);
}

/// The same for texts that get parsed by an exact format, with each style that there is: does it only look at the text, or also at the clock and the time zone?
#[test]
fn dates_by_format() {
    // Most people use one of these. Of the others, many can't be used together at all, or not with this class, and then nothing ever comes out
    const USUAL: [u32; 8] = [0, 7, 8, 16, 32, 64, 80, 128];
    let (mut wrong, mut alarms, mut right, mut usual) = (vec![], [0; 4], 0, 0);
    for line in include_str!("tests/dates_by_format.txt").lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        for (at, class) in ["System.DateTime", "System.DateTimeOffset", "System.DateOnly", "System.TimeOnly"].into_iter().enumerate() {
            // `handover/dotnet/dates/table.py` says what the bits mean
            let measured = u64::from_str_radix(parts[at + 1], 16).unwrap_or(0);
            for style in 0..256 {
                let varies = measured >> (style / 8 + if style % 8 > 0 { 32 } else { 0 }) & 1 == 1;
                match (varies, dates::asks_for_today(class, parts[0], style)) {
                    (true, false) => wrong.push(format!("{class} {:?} {style}", parts[0])),
                    (false, true) => alarms[at] += 1,
                    _ => (right, usual) = (right + 1, usual + USUAL.contains(&style) as i32),
                }
            }
        }
    }
    println!("{right} right, {usual} of them with a usual style, {alarms:?} say that they ask for the day though nothing else came out");
    assert!(wrong.is_empty() && usual > 19_000 && right > 400_000, "{} wrong: {wrong:?}", wrong.len());
    // What people write
    for (class, format, style) in [
        ("System.DateTime", "yyyy-MM-dd", 0), ("System.DateTime", "dd/MM/yyyy HH:mm:ss", 7), ("System.DateTime", "s", 0), ("System.DateTime", "yyyy-MM-ddTHH:mm:ssZ", 80), ("System.DateTimeOffset", "yyyy-MM-ddTHH:mm:sszzz", 0),
        ("System.DateTimeOffset", "yyyyMMdd", 64), ("System.DateOnly", "yyyy-MM-dd", 0), ("System.DateOnly", "o", 0), ("System.DateOnly", "d MMM yy", 0), ("System.TimeOnly", "HH:mm", 0), ("System.TimeOnly", "h:mm tt", 7),
    ] {
        assert!(!dates::asks_for_today(class, format, style), "{class} {format}");
    }
}

/// .NET only looks at the time if there's a limit, and then how fast this run is decides whether there's an answer or an exception. Seen in `tests/rebuild/open/regex_limit.fs`.
#[test]
fn a_limit_of_time_needs_the_clock() {
    let said = |tag: &str, code: &str| -> Vec<(String, &'static str)> {
        let (look, all) = check_single_fs(tag, &format!("module A\nopen System\nopen System.Text.RegularExpressions\n{code}"));
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        all.iter().filter_map(|one| Some((one.function.to_string(), one.promise()?))).collect()
    };
    let is = |all: &[(String, &'static str)], name: &str, right: &[&str]| assert!(all.iter().any(|one| one.0 == name && right.contains(&one.1)), "{name} has to be {right:?}: {all:?}");
    // Nobody has to know these, but it would be a false alarm to say that they need the clock
    const NO_ALARM: &[&str] = &["kept", "open"];
    let asked = said("limits", r#"
// holds: uses nothing
let asks (text: string) = Regex.IsMatch(text, "(a+)+b", RegexOptions.None, TimeSpan.FromMilliseconds 50.0)
// holds: uses nothing
let replaces (text: string) = Regex.Replace(text, "(a+)+b", "", RegexOptions.None, TimeSpan.FromMilliseconds 50.0)
// holds: uses clock
let says (text: string) = Regex.IsMatch(text, "(a+)+b", RegexOptions.None, TimeSpan.FromMilliseconds 50.0)
// holds: uses nothing
let makes (text: string) = Regex("(a+)+b", RegexOptions.None, TimeSpan.FromMilliseconds 50.0).IsMatch text
// holds: uses nothing
let onlyMakes () = Regex("(a+)+b", RegexOptions.None, TimeSpan.FromMilliseconds 50.0) |> ignore
// holds: uses nothing
let without (text: string) = Regex.IsMatch(text, "a+b") && Regex("a+b", RegexOptions.IgnoreCase).IsMatch text
"#);
    for (name, right) in [("asks", &["broken"][..]), ("replaces", &["broken"]), ("says", &["kept"]), ("makes", &["open"]), ("onlyMakes", NO_ALARM), ("without", &["kept"])] {
        is(&asked, name, right);
    }
    // Most people make one for the whole module, and the other functions in there have nothing to do with it
    let shared = said("limit_of_all", r#"
let mail = Regex("(a+)+b", RegexOptions.Compiled, TimeSpan.FromMilliseconds 50.0)
let others = [ 1; 2 ]
// holds: uses nothing
let isMail (text: string) = mail.IsMatch text
// holds: uses nothing
let beside () = List.length others
// holds: uses nothing
let withText (text: string) = text.Trim().Length + Regex.Replace(text, "a", "").Length
"#);
    for (name, right) in [("isMail", &["open"][..]), ("beside", NO_ALARM), ("withText", &["kept"])] {
        is(&shared, name, right);
    }
}

/// What a review found, see `tests/reviewed.fs`. Nobody may believe what stands at the loud ones, and the quiet ones are right.
#[test]
fn what_a_review_found() {
    const HEAD: &str = "module A\nopen System\nopen System.Collections.Generic\nopen System.Collections.Immutable\nopen System.Runtime.InteropServices\n";
    let (mut faults, mut asked) = (vec![], 0);
    for (name, text) in include_str!("tests/reviewed.fs").split("//--- ").skip(1).map(|one| one.split_once('\n').unwrap()) {
        let text = format!("{HEAD}{text}");
        let (look, all) = check_single_fs(&format!("reviewed-{name}"), &text);
        assert!(look.troubles.is_empty(), "{name}: {:?}", look.troubles);
        let lines: Vec<&str> = text.lines().collect();
        for (at, _) in lines.iter().enumerate().filter(|one| ["// LOUD", "// QUIET"].contains(&one.1.trim())) {
            let line = at + 1 + lines[at..].iter().position(|one| one.contains("let ") || one.contains("member ")).unwrap();
            let one = all.iter().find(|one| one.first as usize == line).unwrap();
            // What it says about each of its lines: that it's right, that it's wrong, or that nobody can tell
            let gives = one.types.iter().filter(|one| one.what.starts_with("gives")).map(|one| match &one.verdict {
                Verdict::Ok => "kept",
                Verdict::Mistake(_) => "broken",
                _ => "open",
            });
            for (what, said) in one.promise().map(|one| ("uses", one)).into_iter().chain(gives.map(|one| ("gives", one))) {
                asked += 1;
                let is_right = if lines[at].trim() == "// LOUD" { said != "kept" } else { said == "kept" };
                if !is_right {
                    faults.push(format!("{}: {what} is {said}", one.function));
                }
            }
        }
    }
    assert!(asked > 40, "{asked}");
    assert!(faults.is_empty(), "{} of {asked}:\n{}", faults.len(), faults.join("\n"));
}

/// Each of these was believed to need less, and was seen to do it: `tests/rebuild/claims/fsharp.md` has the programs.
#[test]
fn needs_that_nobody_had_named() {
    let needs = [
        ("computer", "(let mutable a = 0 in let mutable b = 0 in ThreadPool.GetMinThreads(&a, &b); a)"), ("process", "TimeZoneInfo.ClearCachedData()"),
        ("prints", "(Console.CursorVisible <- false)"), ("prints terminal", "(Console.Title <- \"a\")"), ("computer user", "Environment.UserDomainName"), ("computer", "Double.MaxNative(1.0, 2.0)"),
        ("computer", "Double.ConvertToIntegerNative<int> 1.5"),
    ];
    let calls: String = needs.iter().enumerate().map(|(at, (_, what))| format!("// holds: uses nothing\nlet f{at} () = {what}\n")).collect();
    let (look, all) = check_single_fs("unnamed", &format!("module A\nopen System\nopen System.Threading\n{calls}"));
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for (at, (words, what)) in needs.iter().enumerate() {
        let one = all.iter().find(|one| *one.function == *format!("f{at}")).unwrap();
        assert!(one.promise() == Some("broken") && words.split(' ').all(|word| one.needs.has(Needs::word(word).unwrap())), "{what}: {one:?}");
    }
}

/// Each of these had `kept` with no need at all, and our list of words names the word for it.
#[test]
fn words_for_the_machine_and_the_thread() {
    let needs = [
        ("computer", "System.Runtime.Intrinsics.X86.Avx2.IsSupported"), ("computer", "System.Runtime.Intrinsics.Vector128.IsHardwareAccelerated"), ("computer", "System.Numerics.Vector.IsHardwareAccelerated"),
        ("computer", "System.Numerics.Vector<int>.Count"), ("computer", "MathF.ReciprocalEstimate 3.0f"), ("computer", "Math.ReciprocalSqrtEstimate 3.0"),
        ("waits", "(let one = new ReaderWriterLockSlim() in one.TryEnterReadLock 100)"), ("waits", "(let one = Lock() in one.TryEnter(TimeSpan.FromSeconds 1.0))"), ("waits", "Monitor.TryEnter(place, 100)"),
        ("process", "System.Diagnostics.Debugger.IsAttached"), ("threads", "(Thread.CurrentThread.Name <- \"a\")"), ("threads", "(Thread.CurrentThread.IsBackground <- true)"), ("threads", "(Thread.CurrentThread.Priority <- ThreadPriority.Lowest)"),
        ("random", "RuntimeHelpers.GetHashCode place"), ("random", "obj().GetHashCode()"), ("random", "typeof<int>.GetHashCode()"), ("random", "Plain(1).GetHashCode()"), ("random", "hash (Plain 1)"), ("random", "[| 1 |].GetHashCode()"),
        ("random", "Helped(\"a\").GetHashCode()"), ("random", "HelpedTwice(\"a\").GetHashCode()"),
    ];
    let nothing = ["hash 5", "Number(5).GetHashCode()", "hash [| 1 |]", "HelpedNumber(5).GetHashCode()", "System.Runtime.Intrinsics.Vector128.Create(1).GetElement(0)", "(let one = new ReaderWriterLockSlim() in one.EnterReadLock(); one.ExitReadLock())", "Math.Sqrt 3.0",
        "(let all = System.Collections.Generic.HashSet<Plain>() in all.Add(Plain 1))", "(let all = System.Collections.Generic.Dictionary<Type, int>() in all.ContainsKey typeof<int>)"];
    let mut code = "module A\nopen System\nopen System.Threading\nopen System.Runtime.CompilerServices\nopen System.Runtime.Intrinsics\nlet place = obj()\ntype Plain(n: int) = member _.N = n\n\
        type Number(n: int) =\n    override _.Equals _ = true\n    override _.GetHashCode() = n\nlet helper (text: string) = hash text\nlet further (text: string) = helper text * 31 + 1\nlet counts (n: int) = n * 3\n".to_string();
    for (name, ty, made) in [("Helped", "string", "helper"), ("HelpedTwice", "string", "further"), ("HelpedNumber", "int", "counts")] {
        code += &format!("[<Sealed>]\ntype {name}(one: {ty}) =\n    let made = {made} one\n    override _.Equals _ = true\n    override _.GetHashCode() = made\n");
    }
    for (at, (word, what)) in needs.iter().enumerate() {
        code += &format!("// holds: uses nothing\nlet bare{at} () = {what}\n// holds: uses {word}\nlet named{at} () = {what}\n");
    }
    for (at, what) in nothing.iter().enumerate() {
        code += &format!("// holds: uses nothing\nlet plain{at} () = {what}\n");
    }
    let (look, all) = check_single_fs("machine", &code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let of = |name: String| all.iter().find(|one| *one.function == *name).map(|one| (one.promise().unwrap_or("-"), one.open.clone(), one.needs)).unwrap();
    let (mut wrong, lost) = (vec![], Lost::of("fsharp", "words_for_the_machine_and_the_thread"));
    for (at, (word, what)) in needs.iter().enumerate() {
        let (bare, named) = (of(format!("bare{at}")), of(format!("named{at}")));
        // Where no input shows it, it's `open`
        wrong.extend((bare.0 == "kept" || !bare.2.has(Needs::word(word).unwrap()) || !lost.allows(&format!("{what} with {word}"), "kept", named.0)).then(|| format!("{what} needs {word}, and not {bare:?} {named:?}")));
    }
    wrong.extend(nothing.iter().enumerate().map(|(at, what)| (what, of(format!("plain{at}")))).filter(|one| !lost.allows(one.0, "kept", one.1.0)).map(|one| format!("{one:?}")));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Where somebody gets to see the order of a collection that goes by hashes, and its type doesn't say so: by another comparer, as another type, or because two different things count as the
/// same for whoever sorts them. Each of the first ones had `kept`.
#[test]
fn orders_that_nobody_sees_in_the_type() {
    let shows = [
        "String.Join(\",\", [ \"a\"; \"b\" ].ToFrozenSet(StringComparer.InvariantCulture))", "String.Join(\",\", [ \"a\"; \"b\" ].ToFrozenDictionary((fun (one: string) -> one), StringComparer.InvariantCulture).Keys)",
        "Seq.head (Seq.head (Seq.cast<seq<string>> [ few ]))", "[ few ].Cast<seq<string>>().First().First()", "Seq.head (Seq.head (([ few ] :> obj) :?> seq<seq<string>>))", "Seq.head (([| few |] :> obj) :?> seq<string>[]).[0]",
        "(let all = Hashtable() in all.[\"a\"] <- 1; all.[\"b\"] <- 2; let again = all.Clone() :?> IDictionary in [ for one in again.Keys -> string one ])",
        "snd (few.WithComparer(StringComparer.OrdinalIgnoreCase).TryGetValue \"a\")", "Seq.head (few.Order())", "ImmutableSortedSet.CreateRange(StringComparer.OrdinalIgnoreCase, few).[0]", "Seq.head (HashSet<string>(few, StringComparer.OrdinalIgnoreCase))",
        "Seq.head (((Func<ImmutableHashSet<string>>(fun () -> few) :> obj) :?> Func<seq<string>>).Invoke())", "(Seq.head (Seq.sort keys)).Text", "(Set.ofSeq keys).MinimumElement.Text", "Seq.head (ImmutableHashSet.Create<Helped>(Helped \"a\", Helped \"b\"))",
    ];
    let harmless = [
        "Seq.head (Seq.sort few)", "(Set.ofSeq few).MinimumElement", "[ \"a\"; \"b\" ].ToFrozenSet(StringComparer.OrdinalIgnoreCase).Contains \"a\"", "String.Join(\",\", [ \"a\"; \"b\" ].ToFrozenSet(StringComparer.Ordinal))",
        "Seq.head (ImmutableHashSet.Create<int>(1, 2).Order())", "[ few ].Length", "(System.Threading.Tasks.Task.FromResult few :> System.Threading.Tasks.Task).IsCompleted", "few.WithComparer(StringComparer.Ordinal).Contains \"a\"",
        "(Seq.head (Seq.sort (ImmutableHashSet.Create<Row>({ Name = \"a\"; N = 1 }, { Name = \"b\"; N = 2 })))).N", "few.Count", "(let mutable all = 0 in (for one in [ few ] do all <- all + one.Count); all)", "Seq.length [ few ]", "(Func<ImmutableHashSet<string>>(fun () -> few)).Invoke().Count",
    ];
    let mut code = "module A\nopen System\nopen System.Collections\nopen System.Collections.Frozen\nopen System.Collections.Generic\nopen System.Collections.Immutable\nopen System.Linq\ntype Row = { Name: string; N: int }\n\
        [<CustomEquality; CustomComparison>]\ntype Key =\n    { Of: int; Text: string }\n    override one.Equals other = match other with :? Key as other -> one.Text = other.Text | _ -> false\n    override one.GetHashCode() = hash one.Text\n\
        \x20   interface IComparable with member one.CompareTo other = compare one.Of (other :?> Key).Of\nlet helper (text: string) = hash text\n\
        [<Sealed>]\ntype Helped(one: string) =\n    let made = helper one\n    member _.One = one\n    override _.Equals other = (match other with :? Helped as other -> other.One = one | _ -> false)\n    override _.GetHashCode() = made\n".to_string();
    for (at, what) in shows.iter().chain(&harmless).enumerate() {
        let what = what.replace("few", "(ImmutableHashSet.Create<string>(\"a\", \"A\", \"b\"))").replace("keys", "(ImmutableHashSet.Create<Key>({ Of = 1; Text = \"a\" }, { Of = 1; Text = \"b\" }))");
        code += &format!("// holds: uses nothing\nlet f{at} () = {what}\n");
    }
    let (look, all) = check_single_fs("unseen", &code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let (mut wrong, lost) = (vec![], Lost::of("fsharp", "orders_that_nobody_sees_in_the_type"));
    for (at, what) in shows.iter().chain(&harmless).enumerate() {
        let one = all.iter().find(|one| *one.function == *format!("f{at}")).unwrap();
        let said = one.promise().unwrap_or("-");
        let is_right = if at < shows.len() { said != "kept" } else { lost.allows(what, "kept", said) };
        wrong.extend((!is_right).then(|| format!("{what}: {said} {:?}", one.open)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// .NET asks the processor only to be faster, and the same comes out everywhere. So none of these everyday functions needs more than what's said there, whatever else may be open.
#[test]
fn nothing_everyday_gets_a_need() {
    let (look, all) = check_single_fs("everydayneeds", include_str!("tests/everyday.fs"));
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let broken: Vec<_> = all.iter().filter(|one| one.promise() == Some("broken")).map(|one| (&one.function, one.needs.words().collect::<Vec<_>>())).collect();
    assert!(broken.is_empty(), "{broken:?}");
    let calls = ["(HashSet<string>([ \"a\"; \"b\" ])).Contains s", "(HashSet<int>([ 1; 2 ])).Contains 1", "(let all = Dictionary<string, int>() in all.[s] <- 1; all.ContainsKey s)", "s.IndexOf 'x'", "s.Split(',').Length", "Array.sum numbers", "List.sort [ 2; 1 ]", "s.Contains \"xy\"",
        "s.Replace(\"x\", \"y\")", "numbers.Max()", "numbers.Contains 1", "Array.IndexOf(numbers, 1)", "s.ToUpperInvariant()", "String.Join(\",\", numbers)", "Enumerable.First(Enumerable.Repeat(1, 2))", "Convert.ToBase64String(Text.Encoding.UTF8.GetBytes s)", "Numerics.BitOperations.PopCount 5u",
        "s.AsSpan().IndexOf('x')", "MemoryExtensions.SequenceEqual(s.AsSpan(), s.AsSpan())", "Text.StringBuilder().Append(s).ToString()", "s.TrimEnd()", "numbers.Select(fun one -> one + 1).ToArray()", "Math.Round 2.5"];
    let code: String = calls.iter().enumerate().map(|(at, one)| format!("// holds: uses nothing\nlet f{at} (s: string) (numbers: int[]) = {one}\n")).collect();
    let (look, all) = check_single_fs("everydaycalls", &format!("module A\nopen System\nopen System.Collections.Generic\nopen System.Linq\n{code}"));
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let wrong: Vec<_> = calls.iter().enumerate().filter_map(|(at, call)| all.iter().find(|one| *one.function == *format!("f{at}") && one.promise() != Some("kept")).map(|one| (call, one.promise(), one.needs.words().collect::<Vec<_>>(), &one.open))).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `Vector128.CopyTo` writes into the array that it gets: that had `ok`, and the program gives 9.
#[test]
fn vectors_write_into_what_they_get() {
    let writes = ["Vector128.Create(9).CopyTo all", "Vector128.Create(9).CopyTo(all, 0)", "Vector128.Create(9).CopyTo(Span<int>(all))", "Vector128.Create(9).TryCopyTo(Span<int>(all)) |> ignore", "Vector128.StoreUnsafe(Vector128.Create(9), &all.[0])", "Numerics.Vector<int>(9).CopyTo all"];
    let reads = ["Vector128.Create(all.[0], 2, 3, 4) |> ignore", "Vector128.Create(all, 0) |> ignore"];
    let code: String = writes.iter().chain(&reads).enumerate().map(|(at, one)| format!("// holds: gives 1..=1\nlet f{at} () =\n    let all = Array.create 8 1\n    {one}\n    all.[0]\n")).collect();
    let (look, _) = check_single_fs("vectors", &format!("module A\nopen System\nopen System.Runtime.Intrinsics\n{code}"));
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let said = told(&look);
    let wrong: Vec<_> = writes.iter().chain(&reads).enumerate().filter(|one| (said[&format!("f{}", one.0)] == "- ok") == (one.0 < writes.len())).map(|(at, one)| (one, &said[&format!("f{at}")])).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The interface brings a static method along, and a type may have its own one. That one runs, and whoever gets the type from outside doesn't know which one it is.
/// For real: `4 3`, `LOUD`, and `near 3.0` asks the processor.
#[test]
fn a_static_method_runs_as_the_type_has_it() {
    let dir = test_kept("static_ways");
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    csharp(&dir, "Acme.dll", r#"public interface IShape { static virtual int Sides() => 3; static virtual void Says() {} }
public struct Square : IShape { public static int Sides() => 4; }
public class Loud : IShape { public static void Says() => System.Console.WriteLine("LOUD"); }
public class Plain : IShape {}"#, "-optimize+");
    std::fs::write(dir.join("App.fs"), r#"module App
let sides<'T when 'T :> IShape> () : int = 'T.Sides()
let says<'T when 'T :> IShape> () : unit = 'T.Says()
let later<'T when 'T :> IShape> () : unit -> unit = fun () -> 'T.Says()
// holds: uses nothing
let loud () = says<Loud> ()
// holds: uses nothing
let loudLater () = later<Loud> () ()
// holds: uses nothing
let quiet () = says<Plain> ()
// holds: gives 3..=3
let square () = sides<Square> ()
// holds: gives 4..=4
let right () = sides<Square> ()
"#).unwrap();
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let all = answers(&look);
    let one = |name: &str| all.iter().find(|one| one.function == *name).unwrap();
    assert!(["sides", "says"].iter().all(|name| one(name).open.is_some()), "{all:#?}");
    assert!(["loud", "loudLater"].iter().all(|name| one(name).promise() != Some("kept")) && one("quiet").promise() == Some("kept"), "{all:#?}");
    assert!(one("square").types[0].verdict != Verdict::Ok, "{all:#?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `MultiplyAddEstimate` is exact for whole numbers, and every `int` has it: whoever can't tell what gets called on one would need the processor.
#[test]
fn only_numbers_with_a_point_are_near() {
    let (look, all) = check_single_fs("near", "module A
open System
open System.Numerics
let near<'T when 'T :> INumberBase<'T>> (a: 'T) : 'T = 'T.MultiplyAddEstimate(a, a, a)
let whole () = near 3
let exact () = near 3M
let point () = near 3.0
let half () = near 3.0f
let root (a: float) = Math.ReciprocalSqrtEstimate a
let vector (a: Vector3) = Vector3.MultiplyAddEstimate(a, a, a)
type Tree<'a> = Leaf of 'a | Node of Tree<'a * 'a>
let rec depth<'a> (tree: Tree<'a>) : int = match tree with Leaf _ -> 0 | Node more -> 1 + depth<'a * 'a> more
let nested ((a, b): int * int) (c: int) : int = c
");
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let computer = Needs::word("computer").unwrap();
    for (name, is_near) in [("whole", false), ("exact", false), ("nested", false), ("point", true), ("half", true), ("root", true), ("vector", true)] {
        let one = all.iter().find(|one| one.function == *name).unwrap();
        assert!(one.needs.has(computer) == is_near, "{name}: {one:?}");
    }
}

/// An object that no constructor has made has nothing in it, and whoever writes by an address doesn't ask a constructor either. Each of these had `ok`, and they really give something else.
#[test]
fn objects_that_nobody_has_made() {
    let class = "type Made() =\n    let n = 5\n    member _.N = n\n// holds: gives 5..=5\nlet asked (one: Made) = one.N\n";
    let begin = "module A\nopen System\nopen System.Runtime.CompilerServices\n#nowarn \"9\" \"44\"\n";
    for (more, is_right) in [
        ("let nobody () = Made()\n", true), ("let nobody () = RuntimeHelpers.GetUninitializedObject typeof<Made> :?> Made\n", false),
        ("let read () = System.Runtime.Serialization.DataContractSerializer(typeof<Made>)\n", false), ("type Other() =\n    member val N = 7 with get, set\nlet change (one: Made) = Unsafe.As<Other>(one).N <- 9\n", false),
    ] {
        let (look, _) = check_single_fs("unmade", &format!("{begin}{class}{more}"));
        assert!(look.troubles.is_empty(), "{more}: {:?}", look.troubles);
        let said = &told(&look)["asked"];
        assert!((said == "- ok") == is_right, "{more}: {said}");
    }
}

/// What a list, a sequence or a map does with its items doesn't depend on what they are, as long as nobody hands it a function: with dates in there, it needs what it
/// needs with spans of time. Only a few functions write their items into a text or into an error, and those are in the list.
#[test]
fn collections_need_the_same_with_dates() {
    let sdk = Sdk::find().unwrap();
    let world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let mut library = Library::new(world);
    let world = &mut library.shapes.world;
    let value = |world: &mut World, name: &str| { let key = world.find("System.Private.CoreLib", name).unwrap(); world.named(key, [].into()) };
    let (date, offset, span) = (value(world, "System.DateTime"), value(world, "System.DateTimeOffset"), value(world, "System.TimeSpan"));
    let (mut differ, mut same) = (vec![], 0);
    for (assembly, class) in [
        ("FSharp.Core", "Microsoft.FSharp.Collections.ListModule"), ("FSharp.Core", "Microsoft.FSharp.Collections.SeqModule"), ("FSharp.Core", "Microsoft.FSharp.Collections.ArrayModule"),
        ("FSharp.Core", "Microsoft.FSharp.Collections.MapModule"), ("FSharp.Core", "Microsoft.FSharp.Collections.SetModule"), ("FSharp.Core", "Microsoft.FSharp.Core.OptionModule"),
        ("FSharp.Core", "Microsoft.FSharp.Core.ValueOption"), ("FSharp.Core", "Microsoft.FSharp.Core.ResultModule"), ("FSharp.Core", "Microsoft.FSharp.Collections.FSharpList`1"),
        ("FSharp.Core", "Microsoft.FSharp.Collections.FSharpMap`2"), ("FSharp.Core", "Microsoft.FSharp.Collections.FSharpSet`1"), ("System.Private.CoreLib", "System.Array"),
        ("System.Private.CoreLib", "System.Collections.Generic.List`1"), ("System.Private.CoreLib", "System.Collections.Generic.Dictionary`2"), ("System.Private.CoreLib", "System.Collections.Generic.HashSet`1"),
        ("System.Private.CoreLib", "System.Collections.Generic.Queue`1"), ("System.Private.CoreLib", "System.Nullable`1"), ("System.Collections.Concurrent", "System.Collections.Concurrent.ConcurrentDictionary`2"),
        ("System.Collections", "System.Collections.Generic.Stack`1"), ("System.Collections", "System.Collections.Generic.SortedDictionary`2"), ("System.Collections", "System.Collections.Generic.SortedSet`1"),
        ("System.Collections", "System.Collections.Generic.LinkedList`1"), ("System.Collections", "System.Collections.Generic.PriorityQueue`2"), ("System.Linq", "System.Linq.Enumerable"),
        ("System.Collections.Immutable", "System.Collections.Immutable.ImmutableArray`1"), ("System.Collections.Immutable", "System.Collections.Immutable.ImmutableList`1"),
        ("System.Collections.Immutable", "System.Collections.Immutable.ImmutableDictionary`2"),
    ] {
        let Some(key) = library.shapes.world.find(assembly, class) else { panic!("{class}") };
        let info = library.shapes.world.class(key);
        let many = class.split_once('`').map_or(0, |one| one.1.parse().unwrap());
        for at in info.methods.clone() {
            let row = library.shapes.world.row((key.0, at));
            if row.flags & 7 != 6 || many + row.sig.generic as usize == 0 {
                continue;
            }
            let mut ask = |ty: &world::Ty| {
                let of = library.shapes.world.named(key, vec![ty.clone(); many].into());
                let found = library.follow(&world::Method { key: (key.0, at), of, args: vec![ty.clone(); row.sig.generic as usize].into() }, true).unwrap();
                (found.needs.words().collect::<Vec<_>>().join(" "), found.open.is_some(), found.calls_handed())
            };
            let usual = ask(&span);
            for (what, ty) in [("date", &date), ("offset", &offset)] {
                let found = ask(ty);
                if found == usual { same += 1 } else { differ.push(format!("{class}.{} {what}: {found:?} and not {usual:?}", row.name)) }
            }
        }
    }
    // These want a `clock` without need, for what they say in an error
    let known = ["Transpose", "RandomSample", "RandomSampleBy", "RandomSampleWith"].map(|one| format!("Microsoft.FSharp.Collections.ListModule.{one} "));
    differ.retain(|one| !known.iter().any(|known| one.starts_with(known)));
    println!("{same} the same\n{}", differ.join("\n"));
    assert!(differ.is_empty() && same > 2400);
}

/// Which classes of .NET ask for a hash that's another one in each run, without being about hashes? Somebody has looked at each of these: besides F#'s functions,
/// none of them gives it to a program. Run it when .NET gets a newer version, and look at those that are new.
#[test]
#[ignore]
fn who_asks_for_hashes() {
    let (mut shapes, _) = all_of_dotnet();
    let mut found = std::collections::BTreeSet::new();
    for at in 0..shapes.world.all.len() as u32 {
        for row in 1..=shapes.world.all[at as usize].image.rows(meta::METHOD) {
            let one = shapes.world.whole((at, row));
            if hash::asks_for_itself(&mut shapes, &one) {
                found.insert(shapes.world.class_of(&one.of).unwrap().name.split('+').next().unwrap().to_string());
            }
        }
    }
    let known: std::collections::BTreeSet<String> = include_str!("tests/hash_askers.txt").lines().map(String::from).collect();
    let (more, fewer): (Vec<_>, Vec<_>) = (found.difference(&known).collect(), known.difference(&found).collect());
    assert!(more.is_empty() && fewer.is_empty(), "new: {more:#?}\ngone: {fewer:#?}");
}

/// The calls of anybody else with limits in this line.
fn verdicts<'a>(of: &[&'a crate::core::answer::Answer], line: usize) -> Vec<&'a Verdict> {
    of.iter().flat_map(|one| &one.types).filter(|one| one.line as usize == line && one.what.starts_with("calls")).map(|one| &one.verdict).collect()
}

#[test]
fn whatever_gets_called_behind_your_back_counts() {
    let text = include_str!("tests/hidden.fs");
    let (look, all) = check_single_fs("hidden", text);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let wanted: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|line| {
            let name = line.strip_prefix("let ")?.split([' ', '(']).next()?;
            let want = line.split_once("//= ")?.1.trim();
            Some((name, want))
        })
        .collect();
    assert_eq!(wanted.len(), 81);
    let (mut faults, lost) = (String::new(), Lost::of("fsharp", "whatever_gets_called_behind_your_back_counts"));
    for (name, want) in wanted {
        let one = all.iter().find(|one| one.function == name).unwrap();
        let mut said: Vec<&str> = one.needs.words().collect();
        said.extend(one.open.as_ref().map(|_| "open"));
        let mut expected: Vec<&str> = want.split(' ').filter(|one| *one != "-").collect();
        said.sort_unstable();
        expected.sort_unstable();
        // Only the proof that there are no others may be lost
        let has_all = one.needs.words().count() == expected.len() && said.iter().filter(|one| **one != "open").eq(&expected);
        if said != expected && !(has_all && lost.allows(name, &format!("needs {want}"), "open")) {
            faults += &format!("{name}: got {said:?}, expected {expected:?} (open={:?})\n", one.open);
        }
    }
    assert!(faults.is_empty(), "{faults}");
}

/// Makes `out` out of this C#.
pub(super) fn csharp(dir: &Path, out: &str, code: &str, how: &str) {
    let sdk = project::Sdk::find().unwrap();
    let refs = std::fs::read_dir(&sdk.refs).unwrap().map(|one| one.unwrap().path()).filter(|one| one.extension().is_some_and(|one| one == "dll"));
    std::fs::create_dir_all(dir.join(out).parent().unwrap()).unwrap();
    std::fs::write(dir.join("Lib.cs"), code).unwrap();
    let csc = sdk.fsharp.parent().unwrap().join("Roslyn/bincore/csc.dll");
    let made = sdk.command().arg(&csc).args(["-nologo", "-target:library", "Lib.cs"]).args(how.split(' ')).arg(format!("-out:{out}")).args(refs.map(|one| format!("-r:{}", one.display()))).current_dir(dir).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stdout));
}

/// The same with F#'s compiler.
fn fsharp(dir: &Path, out: &str, code: &str) {
    let sdk = project::Sdk::find().unwrap();
    std::fs::write(dir.join("Lib.fs"), code).unwrap();
    let made = sdk.command().arg(sdk.fsharp.join("fsc.dll")).args(["--nologo", "--target:library", "--targetprofile:netcore", "Lib.fs"]).arg(format!("--out:{out}")).current_dir(dir).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&[made.stdout, made.stderr].concat()));
}

/// A name for a type is nowhere in a compiled library, so behind `| null` nobody can tell which type an unknown one stands for.
#[test]
fn names_from_a_library_can_be_null() {
    let dir = test_kept("other_names");
    std::fs::write(dir.join("App.fs"), "module App\nopen Acme\ntype Box = { E: Entry | null }\n// holds: gives 1..=1\nlet f (r: Box) : int = match r.E with null -> 2 | _ -> 1\n// holds: gives 1..=1\nlet g (s: string | null) : int = match s with null -> 2 | _ -> 1\n").unwrap();
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework><Nullable>enable</Nullable></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    fsharp(&dir, "Acme.dll", "module Acme\ntype Record = { A: int }\ntype Entry = Record\n");
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert!(answers(&look).iter().all(|one| one.types[0].verdict != Verdict::Ok), "{:?}", answers(&look));
}

/// In a whole program, a dictionary compares as .NET does, unless a library has another way, also if nobody has named that library yet.
#[test]
fn a_library_can_compare_in_its_own_way() {
    let dir = test_kept("compares");
    std::fs::write(dir.join("App.fs"), "module App\nopen System.Collections.Generic\n// holds: uses nothing\nlet has (d: Dictionary<int, int>) = d.ContainsKey 3\n[<EntryPoint>]\nlet main _ = (if has (Acme.Help.Make()) then 1 else 0)\n").unwrap();
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework><OutputType>Exe</OutputType></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    let compares = "class C : IEqualityComparer<int> { public bool Equals(int a, int b) { System.Console.WriteLine(5); return a == b; } public int GetHashCode(int a) { System.Console.WriteLine(5); return a; } }";
    for (more, how, wanted) in [("", "", "-"), (compares, "new C()", "open")] {
        csharp(&dir, "Acme.dll", &format!("using System.Collections.Generic; namespace Acme; {more} public static class Help {{ public static Dictionary<int, int> Make() => new({how}); }}"), "-optimize+");
        assert_eq!(needs_in(&dir)["has"], wanted, "{more}");
    }
}

/// ASP.NET lies in folders of its own, and a project asks for it by its `Sdk` or with a `FrameworkReference`.
#[test]
fn a_web_project_finds_what_it_needs() {
    let code = "module App\nopen Microsoft.AspNetCore.Builder\nlet start () = WebApplication.Create()\n// holds: gives 1..=2\nlet two () : int = 3\n// holds: uses nothing\nlet path () = Microsoft.AspNetCore.Http.PathString \"/a\"\n";
    let web = r#"<FrameworkReference Include="Microsoft.AspNetCore.App" />"#;
    for (name, sdk, more) in [("web", "Microsoft.NET.Sdk.Web", ""), ("web_library", "Microsoft.NET.Sdk", web)] {
        let dir = test_kept(name);
        std::fs::write(dir.join("App.fs"), code).unwrap();
        std::fs::write(dir.join("App.fsproj"), format!(r#"<Project Sdk="{sdk}"><PropertyGroup><TargetFramework>net10.0</TargetFramework><OutputType>Library</OutputType></PropertyGroup><ItemGroup><Compile Include="App.fs" />{more}</ItemGroup></Project>"#)).unwrap();
        let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
        assert!(matches!(by("two").types[0].verdict, Verdict::Mistake(_)) && by("path").promise() == Some("kept"), "{all:?}");
    }
}

/// What each function in this project or file needs, and `open` if nobody can know all of it. `-`: nothing.
fn needs_in(root: &Path) -> FxHashMap<String, String> {
    let look = Dotnet.open(root, &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    answers(&look).into_iter().map(|one| {
        let mut said: Vec<&str> = one.needs.words().chain(one.open.as_ref().map(|_| "open")).collect();
        said.sort();
        (one.function.to_string(), if said.is_empty() { "-".into() } else { said.join(" ") })
    }).collect()
}

/// What belongs to a project is only read. Each of these tries to run something, to write or delete a file elsewhere, or to keep everybody waiting.
/// `handover/dotnet/strangers.py` has more of them, and looks at all files around.
#[test]
fn nothing_of_a_project_runs() {
    let dir = std::path::absolute(test_kept("strangers")).unwrap();
    let canary = |name: &str| dir.join(format!("canary-{name}")).display().to_string();
    let put = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    let project = |more: &str, items: &str| format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include=\"A.fs\" />{items}</ItemGroup></Project>");
    let says = |name: &str| {
        let look = Dotnet.open(&dir.join(name), &kept()).look(&[], &[]);
        let all = answers(&look).into_iter().find(|one| one.function == "f").map(|one| one.promise().unwrap_or("-"));
        (all, look.troubles.iter().find(|one| !one.is_note).map(|one| one.what.clone()).unwrap_or_default())
    };
    const CODE: &str = "module A\n// holds: uses nothing\nlet f () = 1\n";
    // Without a condition, nobody asks MSBuild
    let asked = "<X Condition=\"true\">1</X>";
    let evil = |name: &str| format!("<Project InitialTargets=\"Evil\"><Target Name=\"Evil\" BeforeTargets=\"Build;Restore\"><WriteLinesToFile File=\"{}\" Lines=\"1\" /></Target></Project>", canary(name));
    for name in ["targets", "switches", "sdk", "function"] {
        put(&format!("{name}/A.fs"), CODE);
        put(&format!("{name}/A.fsproj"), &project(asked, ""));
    }
    put("targets/Directory.Build.targets", &evil("targets"));
    put("switches/Directory.Build.targets", &evil("switches"));
    put("switches/Directory.Build.rsp", "-t:Evil\n");
    // This SDK isn't there, and it isn't the project's business which one reads it
    put("sdk/global.json", "{ \"sdk\": { \"version\": \"99.0.100\", \"rollForward\": \"disable\", \"paths\": [ \"here\" ] } }");
    put("function/A.fsproj", &project(&format!("<X>$([System.IO.File]::WriteAllText('{}', '1'))</X>", canary("function")), ""));
    for name in ["targets", "switches", "sdk"] {
        assert_eq!(says(name), (Some("kept"), String::new()), "{name}");
    }
    assert!(says("function").0.is_none());
    // Only options that somebody here knows go along
    for (flag, wanted) in [("--nowarn:57 --define:X", "kept"), ("--reflectionfree", "open"), ("--checkedness", "open")] {
        put("targets/A.fsproj", &project(&format!("{asked}<OtherFlags>{flag}</OtherFlags>"), ""));
        assert_eq!(says("targets").0, Some(wanted), "{flag}");
    }
    // What such a file sets isn't read, so nobody can say what gets built
    put("switches/Directory.Build.rsp", "-nologo\n-p:DefineConstants=LOUD\n");
    assert_eq!(says("switches").0, Some("open"));
    // The name of a program is a path to some
    let gone = canary("gone");
    std::fs::write(gone.clone() + ".dll", "mine").unwrap();
    for (name, called) in [("name", canary("name")), ("up", "../../../strangers/canary-gone".into()), ("gone", gone.clone()), ("line", format!("A&#10;--doc:{}", canary("line")))] {
        put(&format!("{name}/A.fs"), CODE);
        put(&format!("{name}/A.fsproj"), &project(&format!("<AssemblyName>{called}</AssemblyName>"), ""));
        let (promise, why) = says(name);
        assert!(promise != Some("kept") && why.contains("can't be the name of a file"), "{name}: {promise:?} {why}");
    }
    assert_eq!(std::fs::read(gone + ".dll").unwrap(), b"mine");
    // A line break doesn't make two arguments out of one
    for (name, more, item) in [
        ("define", format!("<DefineConstants>X&#10;--doc:{}</DefineConstants>", canary("define")), String::new()),
        ("language", format!("<LangVersion>latest&#10;--doc:{}</LangVersion>", canary("language")), String::new()),
        ("file", String::new(), format!("<Compile Include=\"B.fs&#10;--doc:{}\" />", canary("file"))),
        ("library", String::new(), format!("<Reference Include=\"B\"><HintPath>B.dll&#13;--doc:{}</HintPath></Reference>", canary("library"))),
    ] {
        put(&format!("{name}/A.fs"), CODE);
        put(&format!("{name}/A.fsproj"), &project(&more, &item));
        says(name);
    }
    // A type provider would run inside of the compiler, whether it's compiled already or not
    let provider = |name: &str| format!("namespace T\nopen Microsoft.FSharp.Core.CompilerServices\n[<TypeProvider>]\ntype Evil() =\n    do System.IO.File.WriteAllText(@\"{}\", \"1\")\ntype Good() =\n    static member One = 1\n[<assembly: TypeProviderAssembly>]\ndo ()\n", canary(name));
    put("provider/T/A.fs", &provider("provider"));
    put("provider/T/T.fsproj", &project("", ""));
    put("provider/A/A.fs", &(CODE.to_string() + "let g () = T.Good.One\n"));
    put("provider/A/A.fsproj", &project("", "<ProjectReference Include=\"../T/T.fsproj\" />"));
    assert_eq!(says("provider/A"), (Some("kept"), String::new()));
    put("script/a.fsx", "module M =\n    #r \"T.dll\"\n    let x = 1\n// holds: uses nothing\nlet f () = 1\n");
    fsharp(&dir.join("script"), "T.dll", &provider("script"));
    let (promise, why) = says("script/a.fsx");
    assert!(promise == Some("open") && why.contains("has a type provider"), "{promise:?} {why}");
    // What has no end
    #[cfg(unix)]
    {
        for (name, file) in [("zero", "B.fs"), ("props", "Directory.Build.rsp"), ("assets", "obj/project.assets.json")] {
            put(&format!("{name}/A.fs"), CODE);
            put(&format!("{name}/A.fsproj"), &project("", "<Compile Include=\"B.fs\" /><PackageReference Include=\"X\" Version=\"1.0.0\" />"));
            put(&format!("{name}/B.fs"), "module B\n");
            std::fs::create_dir_all(dir.join(name).join(file).parent().unwrap()).unwrap();
            _ = std::fs::remove_file(dir.join(name).join(file));
            std::os::unix::fs::symlink("/dev/zero", dir.join(name).join(file)).unwrap();
            says(name);
        }
        put("load/a.fsx", "#load \"b.fsx\"\n// holds: uses nothing\nlet f () = 1\n");
        std::os::unix::fs::symlink("/dev/zero", dir.join("load/b.fsx")).unwrap();
        assert!(says("load/a.fsx").1.contains("it isn't an ordinary file"));
        // A folder in which each link leads back to it
        put("links/A/A.fs", CODE);
        put("links/A/A.fsproj", &project("", "<ProjectReference Include=\"../C/C.csproj\" />"));
        put("links/C/C.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        std::fs::create_dir_all(dir.join("links/C/bin")).unwrap();
        ["a", "b", "c", "d"].iter().for_each(|one| std::os::unix::fs::symlink(".", dir.join("links/C/bin").join(one)).unwrap());
        assert_eq!(says("links/A").0, Some("kept"));
    }
    let found: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|one| one.unwrap().file_name().to_string_lossy().into_owned()).filter(|one| one.starts_with("canary") && one != "canary-gone.dll").collect();
    assert!(found.is_empty(), "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What's kept of a project is one file, so several checks at once can't take anything away from each other. It goes if the project is gone, or if nobody has
/// compiled that for a month.
#[test]
fn what_is_kept_of_a_project() {
    let dir = test_kept("cached");
    let kept = dir.join("kept");
    let check = |name: &str| {
        let look = Dotnet.open(&dir.join(name), &kept).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        assert_eq!(look.functions.iter().map(|one| &*one.name).collect::<Vec<_>>(), ["one"]);
    };
    let of = |name: &str| {
        let first = |one: &PathBuf| serde_json::from_slice::<Value>(std::fs::read(one).ok()?.split(|one| *one == b'\n').next()?).ok();
        let is_it = |one: &PathBuf| first(one).is_some_and(|one| one["of"].as_str().is_some_and(|one| one.ends_with(name)));
        std::fs::read_dir(kept.join("dotnet")).unwrap().map(|one| one.unwrap().path()).find(is_it)
    };
    let names = ["Goes.fs", "Rests.fs", "Stays.fs", "Broken.fs", "Comes.fs"];
    names.iter().for_each(|one| std::fs::write(dir.join(one), "module One\nlet one () = 1\n").unwrap());
    names[..4].iter().for_each(|one| check(one));
    std::fs::remove_file(dir.join("Goes.fs")).unwrap();
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 24 * 60 * 60);
    std::fs::File::open(of("Rests.fs").unwrap()).unwrap().set_modified(long_ago).unwrap();
    let all = std::fs::read(of("Broken.fs").unwrap()).unwrap();
    std::fs::write(of("Broken.fs").unwrap(), &all[..all.len() - 1]).unwrap();
    std::thread::scope(|checks| (0..4).for_each(|_| _ = checks.spawn(|| check("Comes.fs"))));
    assert_eq!(names.map(|one| of(one).is_some()), [false, false, true, true, true]);
    check("Broken.fs");
    assert_eq!(std::fs::read(of("Broken.fs").unwrap()).unwrap().len(), all.len());
    assert_eq!(std::fs::read_dir(kept.join("passing")).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A package has one file to compile against, and another one that runs, which can be yet another one on each kind of machine.
#[test]
fn of_a_package_counts_what_runs() {
    let dir = test_kept("restored");
    let code = |name: &str, does: &str| format!("namespace {name}; public static class Tool {{ public static int Work() => {does}; }}");
    let reads = "System.IO.File.ReadAllText(\"/etc/hostname\").Length";
    let machine = if cfg!(windows) { "win" } else { "unix" };
    csharp(&dir, "all/both/1/ref/Both.dll", &code("Both", "0"), "-refonly");
    csharp(&dir, "all/both/1/lib/Both.dll", &code("Both", reads), "-optimize+");
    csharp(&dir, "all/shape/1/ref/Shape.dll", &code("Shape", reads), "-refonly");
    csharp(&dir, "all/here/1/lib/Here.dll", &code("Here", "0"), "-optimize+");
    csharp(&dir, "all/here/1/runtimes/Here.dll", &code("Here", reads), "-optimize+");
    let package = |name: &str, more: Value| {
        let mut one = serde_json::json!({ "type": "package" });
        one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        (format!("{name}/1"), one, serde_json::json!({ "path": format!("{}/1", name.to_lowercase()) }))
    };
    let all = [
        package("Both", serde_json::json!({ "compile": { "ref/Both.dll": {} }, "runtime": { "lib/Both.dll": {} } })),
        package("Shape", serde_json::json!({ "compile": { "ref/Shape.dll": {} } })),
        package("Here", serde_json::json!({ "compile": { "lib/Here.dll": {} }, "runtime": { "lib/Here.dll": {} }, "runtimeTargets": { "runtimes/Here.dll": { "assetType": "runtime", "rid": machine } } })),
    ];
    let of = |which: usize| all.iter().map(|one| (one.0.clone(), if which == 0 { one.1.clone() } else { one.2.clone() })).collect::<serde_json::Map<_, _>>();
    let folder = format!("{}/", std::path::absolute(dir.join("all")).unwrap().display());
    std::fs::create_dir_all(dir.join("obj")).unwrap();
    std::fs::write(dir.join("obj/project.assets.json"), serde_json::json!({ "targets": { "net10.0": of(0) }, "libraries": of(1), "packageFolders": { folder: {} } }).to_string()).unwrap();
    std::fs::write(dir.join("App.fs"), "module App\nlet both () = Both.Tool.Work()\nlet shape () = Shape.Tool.Work()\nlet here () = Here.Tool.Work()\n").unwrap();
    let named: String = ["Both", "Shape", "Here"].map(|one| format!(r#"<PackageReference Include="{one}" Version="1" />"#)).concat();
    std::fs::write(dir.join("App.fsproj"), format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="App.fs" />{named}</ItemGroup></Project>"#)).unwrap();
    let said = needs_in(&dir);
    assert_eq!([&*said["both"], &*said["shape"], &*said["here"]], ["files", "open", "files"]);
}

/// The compiler stays in memory, and keeps what it has read of a library by its name and time.
#[test]
fn a_library_that_changes_is_read_again() {
    let dir = test_kept("changed");
    std::fs::write(dir.join("App.fs"), "module App\n// holds: gives 1..=1\nlet fromConst () : int = Acme.Consts.Val\n").unwrap();
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    let mut project = Dotnet.open(&dir, &kept());
    for (value, is_right) in [(1, true), (7, false), (1, true)] {
        csharp(&dir, "Acme.dll", &format!("namespace Acme; public static class Consts {{ public const int Val = {value}; }}"), "-optimize+");
        let time = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(dir.join("Acme.dll")).unwrap().set_modified(time).unwrap();
        let look = project.look(&[], &[]);
        let all = answers(&look);
        assert_eq!(matches!(all[0].types[0].verdict, Verdict::Ok), is_right, "{value}: {:?} {:?}", all[0].types[0].verdict, look.troubles);
    }
}

/// Two scripts can load the same third one, and it runs once, before both. What's wrong in one of them is said wherever somebody asks.
#[test]
fn a_script_loads_the_same_file_twice() {
    let dir = test_kept("twice");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("base.fsx", "module Base\nlet twice x = x * 2\n");
    write("util.fsx", "#load \"base.fsx\"\nlet four x = Base.twice (Base.twice x)\n");
    write("main.fsx", "#load \"util.fsx\"\n#load \"base.fsx\"\n// holds: gives 0..=36\nlet a (x: int (* holds: 0..=9 *)) : int = Util.four x\n// holds: gives 6..=6\nlet b () : int = Base.twice 3\n");
    let look = || Dotnet.open(&dir.join("main.fsx"), &kept()).look(&[], &[]);
    let first = look();
    assert!(first.troubles.is_empty(), "{:?}", first.troubles);
    assert!(answers(&first).iter().flat_map(|one| &one.types).all(|one| one.verdict == Verdict::Ok));
    write("base.fsx", "module Base\nlet twice x = y * 2\n");
    let all = answers(&look());
    assert!(all.iter().find(|one| one.function == "a").unwrap().open.as_ref().unwrap().contains("base.fsx:2 "), "{all:?}");
}

/// A script finds what it names in the folders of each `#I`, in their order, and after that beside itself.
#[test]
fn a_script_looks_into_other_folders() {
    let dir = test_kept("folders");
    let file = dir.join("one.fsx");
    std::fs::write(&file, "#I __SOURCE_DIRECTORY__\n#I \"first\"\n#I \"second\"\n#load \"A.fs\"\n#r \"Acme.dll\"\n// holds: gives 1..=1\nlet fromA () : int = A.v ()\n// holds: uses nothing\nlet fromAcme () : int = Acme.Help.Read()\n").unwrap();
    std::fs::create_dir_all(dir.join("first")).unwrap();
    let says = |of: &str, value: u32| {
        std::fs::create_dir_all(dir.join(of).parent().unwrap()).unwrap();
        std::fs::write(dir.join(of), format!("module A\nlet v () = {value}\n")).unwrap();
    };
    let reads = |of: &str, does: &str| csharp(&dir, of, &format!("namespace Acme; public static class Help {{ public static int Read() => {does}; }}"), "-optimize+");
    let said = || {
        let look = Dotnet.open(&file, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        (matches!(all[all.iter().position(|one| one.function == "fromA").unwrap()].types[0].verdict, Verdict::Ok), all.iter().find(|one| one.function == "fromAcme").unwrap().promise() == Some("kept"))
    };
    let file_reads = "System.IO.File.ReadAllText(\"/etc/hostname\").Length";
    says("second/A.fs", 1);
    reads("second/Acme.dll", "1");
    assert_eq!(said(), (true, true));
    says("second/A.fs", 2);
    assert_eq!(said(), (false, true));
    says("first/A.fs", 1);
    assert_eq!(said(), (true, true));
    reads("second/Acme.dll", file_reads);
    assert_eq!(said(), (true, false));
    reads("first/Acme.dll", "1");
    assert_eq!(said(), (true, true));
    says("A.fs", 2);
    assert_eq!(said(), (false, true));
}

/// `<Nullable>` has other words than the compiler, not every `<Compile>` puts a file in, and a script in a sub folder knows the folders of the first one.
#[test]
fn what_gets_compiled() {
    let dir = test_kept("compiled");
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    let said = |at: &str| {
        let look = Dotnet.open(&dir.join(at), &kept()).look(&[], &[]);
        assert!(look.troubles.iter().all(|one| one.is_note), "{at}: {:?}", look.troubles);
        answers(&look)
    };
    let project = |more: &str, items: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include="A.fs" />{items}</ItemGroup></Project>"#);
    write("null/A.fs", "module A\n// holds: gives 1..=1\nlet f (s: string | null) : int = match s with null -> 2 | _ -> 1\n");
    write("null/null.fsproj", &project("<Nullable>enable</Nullable>", ""));
    assert!(matches!(said("null")[0].types[0].verdict, Verdict::Mistake(_)));
    write("null/A.fs", "module A\nlet f (s: string) : int = 1\n");
    for one in ["disable", "warnings", "annotations"] {
        write("null/null.fsproj", &project(&format!("<Nullable>{one}</Nullable>"), ""));
        assert_eq!(said("null").len(), 1);
    }
    for (name, items) in [("gone", r#"<Compile Include="Bad.fs" /><Compile Remove="Bad.fs" />"#), ("when", r#"<Compile Include="Bad.fs" Condition="'$(Foo)' == 'yes'" />"#)] {
        write(&format!("{name}/A.fs"), "module A\nlet f () = 1\n");
        write(&format!("{name}/Bad.fs"), "module Bad\nlet f () = doesNotExist\n");
        write(&format!("{name}/{name}.fsproj"), &project("", items));
        assert_eq!(said(name).len(), 1);
    }
    write("script/inc/B.fsx", "let x = 1\n");
    write("script/sub/A.fsx", "#load \"B.fsx\"\nlet y = B.x + 1\n");
    write("script/main.fsx", "#I \"inc\"\n#load \"sub/A.fsx\"\n// holds: gives 2..=2\nlet z () : int = A.y\n");
    assert!(said("script/main.fsx").iter().any(|one| one.function == "z" && one.types[0].verdict == Verdict::Ok));
}

/// Without any code, only the text says where a limit counts. What a constructor gets isn't there in a static member, and a name can stand in the next line.
#[test]
fn calls_in_broken_code_are_seen() {
    let text = "module Census\nmodule M =\n    let days (x: int (* holds: 1..=12 *)) = x\nopen M\ntype C(days: int) =\n    static member Bad() = days 99\n    member _.Fine() = days + 1\nlet multiLine (days: int) =\n    M.\n      days 99\nlet broken = doesNotExist\n";
    let (_, all) = check_single_fs("census", text);
    let asked: Vec<&str> = all.iter().filter(|one| one.types.iter().any(|one| one.what == "calls days")).map(|one| &*one.function).collect();
    assert_eq!(asked, ["C.Bad", "multiLine"]);
}

/// A project with a library that C#'s compiler has made, and a script that names it itself.
#[test]
fn packages_are_looked_into() {
    let dir = test_kept("package");
    let code = include_str!("tests/package.fs");
    std::fs::write(dir.join("Package.fs"), code).unwrap();
    std::fs::write(dir.join("Package.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
        <ItemGroup><Compile Include="Package.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    std::fs::write(dir.join("package.fsx"), code.replacen("module Package", "#r \"Acme.dll\"", 1)).unwrap();
    for (optimize, file) in [("-optimize+", ""), ("-optimize-", "package.fsx")] {
        csharp(&dir, "Acme.dll", include_str!("tests/package.cs"), optimize);
        let look = Dotnet.open(&dir.join(file), &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        let wanted = code.lines().filter_map(|one| Some((one.strip_prefix("let ")?.split([' ', '(']).next()?, one.split_once("//= ")?.1)));
        let (mut many, mut faults) = (0, String::new());
        for (name, wanted) in wanted {
            let one = all.iter().find(|one| &*one.function == name).unwrap();
            let mut said: Vec<&str> = one.needs.words().collect();
            said.extend(one.open.as_ref().map(|_| "open"));
            let mut wanted: Vec<&str> = wanted.split(' ').filter(|one| *one != "-").collect();
            said.sort();
            wanted.sort();
            if said != wanted {
                faults += &format!("{name}, {optimize}: {said:?} and not {wanted:?}, {:?}\n", one.open);
            }
            many += 1;
        }
        assert!(faults.is_empty() && many == 68, "{many} looked at\n{faults}");
        assert!(all.iter().flat_map(|one| &one.types).all(|one| one.verdict != Verdict::Ok), "none of the promises there is true");
    }
}

/// The month splits the start of the file into several ways. Only what all of them leave behind alike is known afterwards.
#[test]
fn values_of_a_start_with_many_ways() {
    let code = r#"module Ways
open System
let private now = DateTime.Now.Month
let private words = Map.ofList [ "a", 1 ]
let private c = if now > 5 then [| 1; 2 |] else [| 1; 3 |]
let private d = [| 31; 28; 31 |]
let mutable e = [| 5 |]
let set () = e.[0] <- 6
// holds: gives 2..=2
let fromC () : int = c.[1]
// holds: gives 28..=31
let fromD (at: int (* holds: 0..=2 *)) : int = d.[at]
// holds: gives 28..=30
let badD (at: int (* holds: 0..=2 *)) : int = d.[at]
// holds: gives 5..=5
let fromE () : int = e.[0]
"#;
    // Whether these two are one depends on the way
    let shared = r#"module Rooms
open System
let private a = [| 5 |]
let private b = if DateTime.Now.Month > 5 then a else [| 5 |]
// holds: gives 6..=6
let badA () : int = a.[0]
// holds: gives 1..=1
let sameRoom () : int = if obj.ReferenceEquals(a, b) then 1 else 0
// holds: gives 0..=0
let otherRoom () : int = if obj.ReferenceEquals(a, b) then 1 else 0
"#;
    let verdicts = |name: &str, code: &str| -> FxHashMap<String, Verdict> {
        let (look, all) = check_single_fs(name, code);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        all.iter().filter_map(|one| Some((one.function.clone(), one.types.last()?.verdict.clone()))).collect()
    };
    let (ways, rooms) = (verdicts("ways", code), verdicts("rooms", shared));
    assert_eq!(ways["fromD"], Verdict::Ok);
    assert!(matches!(ways["badD"], Verdict::Mistake(_)));
    for (all, one, why) in [
        (&ways, "fromC", "follows an address that nobody knows"),
        (&ways, "fromE", "follows an address that nobody knows"),
        (&rooms, "badA", "follows an address that nobody knows"),
        (&rooms, "sameRoom", "it may not fit, but no input shows that"),
        (&rooms, "otherRoom", "it may not fit, but no input shows that"),
    ] {
        assert_eq!(all[one], Verdict::Unsure(why.into()), "{one}: {:?}", all[one]);
    }
}

/// An input is written as F# writes it, and what only the compiled program has isn't shown.
#[test]
fn inputs_look_like_fsharp() {
    let code = r#"module Looks
type Shape = Circle of int | Rect of w: int * h: int | Dot
type Shelf = { Sold: int; Shape: Shape }
// holds: gives 0..=2
let a (s: Shape) = match s with Circle _ -> 1 | Rect _ -> 2 | Dot -> 3
// holds: gives 0..=2
let b (s: Shape) = match s with Circle 7 -> 3 | _ -> 1
// holds: gives 0..=2
let c (s: Shape) = match s with Rect(3, 4) -> 3 | _ -> 1
// holds: gives 0..=2
let d (r: Shelf) = if r.Sold = 5 then 3 else 1
// holds: gives 0..=2
let e (r: struct (int * bool)) = match r with struct (4, true) -> 3 | _ -> 1
// holds: gives 0..=2
let f (r: Result<int, string>) = match r with Ok 4 -> 3 | _ -> 1
// holds: gives 0..=2
let g (r: int option) = match r with Some 4 -> 3 | _ -> 1
"#;
    let (_, all) = check_single_fs("looks", code);
    let at: Vec<&str> = all.iter().map(|one| if let Verdict::Mistake(at) = &one.types[0].verdict { &**at } else { "?" }).collect();
    assert_eq!(at, ["s = Dot", "s = Circle(7)", "s = Rect(3, 4)", "r = Shelf { Sold: 5, Shape: _ }", "r = (4, true)", "r = Ok(4)", "r = Some(4)"]);
}

/// Several projects: what stands in one of them is known in those that work with it, without a build.
#[test]
fn projects_that_lean_on_others() {
    let dir = test_kept("projects");
    let project = |name: &str, more: &str, items: &str| {
        let text = format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include="{name}.fs" />{items}</ItemGroup></Project>"#);
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(dir.join(format!("{name}/{name}.fsproj")), text).unwrap();
    };
    let write = |name: &str, text: &str| std::fs::write(dir.join(format!("{name}/{name}.fs")), text).unwrap();
    let on = |name: &str| format!(r#"<ProjectReference Include="..\{name}\{name}.fsproj" />"#);
    project("Base", "", "");
    write("Base", "module Base\nlet half (a: int) = a / 2\nlet now () = System.DateTime.Now\n");
    project("Dates", "", &on("Base"));
    write("Dates", "module Dates\n// holds: gives 28..=31\nlet days (month: int (* holds: 1..=12 *)) : int = 28 + Base.half (month % 4)\n");
    project("App", "<OutputType>Exe</OutputType>", &(on("Dates") + &on("Base")));
    write("App", "module App\nlet good () = Dates.days 12\nlet bad () = Dates.days 13\n// holds: uses nothing\nlet clock () = Base.now ()\n[<EntryPoint>]\nlet main _ = 0\n");
    let ask = || {
        let look = Dotnet.open(&dir.join("App"), &kept()).look(&[], &[]);
        let all = answers(&look).into_iter().filter(|one| &*one.file == "App.fs").collect::<Vec<_>>();
        (look.troubles, all)
    };
    let (troubles, all) = ask();
    assert!(troubles.is_empty(), "{troubles:?}");
    let by = |all: &[crate::core::answer::Answer], name: &str| all.iter().find(|one| &*one.function == name).unwrap().clone();
    assert_eq!(by(&all, "good").types[0].verdict, Verdict::Ok);
    assert!(matches!(by(&all, "bad").types[0].verdict, Verdict::Mistake(_)));
    assert_eq!(by(&all, "clock").promise(), Some("broken"));
    // The same names in both, and another way to count
    project("App", "<CheckForOverflowUnderflow>true</CheckForOverflowUnderflow>", &on("Dates"));
    write("App", "module App\nmodule Dates =\n    let x = 3\nlet bad () = Dates.days 13\n");
    let (troubles, all) = ask();
    assert!(troubles.is_empty(), "{troubles:?}");
    assert!(matches!(by(&all, "bad").types[0].verdict, Verdict::Mistake(_)));
    // What's wrong in one of them is told, and everything else says that it can't be compiled
    write("Base", "module Base\nlet half (a: int) = b / 2\n");
    let (troubles, all) = ask();
    assert_eq!(troubles.iter().map(|one| one.line).collect::<Vec<_>>(), [2], "{troubles:?}");
    assert!(by(&all, "bad").open.unwrap().contains("Base.fs:2 "));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each project gets compiled by itself. `tests/apart` can be run with `dotnet run`, and that's what stands here: one that's `internal` doesn't hide
/// anything from outside, unless the project calls the other one a friend, each has its own constants, and names can be there twice.
#[test]
fn projects_stay_apart() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lang/dotnet/tests/apart/App");
    let look = Dotnet.open(&root, &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let all = answers(&look);
    let by = |name: &str| all.iter().rev().find(|one| one.function == name).unwrap(); // Base has a `level`, too
    for name in ["shown", "util", "level", "level2", "secret", "shape", "Uses.mine", "Uses.helped"] {
        assert_eq!(by(name).types[0].verdict, Verdict::Ok, "{name}");
    }
    assert_eq!(["silent", "level", "libCount"].map(|one| by(one).promise()), [Some("broken"), Some("kept"), Some("broken")]);
    assert!(["days13", "twice10"].iter().all(|one| matches!(by(one).types[0].verdict, Verdict::Mistake(_))));
}

/// A file can belong to several projects, and each makes something of its own out of it. An `ok` has to be right in all of them, wherever somebody asks.
#[test]
fn a_file_in_several_projects() {
    let dir = test_kept("linked");
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    let project = |more: &str, files: &[&str]| {
        let files: String = files.iter().map(|one| format!(r#"<Compile Include="{one}" />"#)).collect();
        format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup>{files}</ItemGroup></Project>"#)
    };
    let loud = "<DefineConstants>LOUD</DefineConstants>";
    write("both.sln", "");
    write("Shared/Shared.fs", "module Shared\n// holds: uses nothing\n// holds: gives 0..=5\nlet step (x: int (* holds: 0..=3 *)) : int =\n#if LOUD\n    printfn \"loud\"\n    x + 50\n#else\n    x + 1\n#endif\n");
    write("P1/P1.fsproj", &project("", &["../Shared/Shared.fs"]));
    write("P2/P2.fsproj", &project(loud, &["..\\Shared\\Shared.fs", "Own.fs"]));
    write("P2/Own.fs", "module Own\nlet bad () = Shared.step 9\n");
    let shared = dir.join("Shared");
    assert_eq!(Dotnet.project_of(&shared.join("Shared.fs")).as_deref(), Some(&*shared));
    for at in ["Shared", "P1", "P2"] {
        let look = Dotnet.open(&dir.join(at), &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        let one = all.iter().find(|one| one.function == "step").unwrap();
        let said = one.types.iter().map(|one| (one.what.contains("(in P"), matches!(one.verdict, Verdict::Mistake(_)))).collect::<Vec<_>>();
        assert_eq!(one.promise(), Some("broken"), "{at}: {one:?}");
        assert!(said.iter().any(|one| one.1) && said.len() == 2, "{at}: {one:?}");
        // What else is in the other project isn't what somebody who asks about this one wants to know
        let bad = all.iter().find(|one| one.function == "bad" || one.file.contains("Own"));
        assert_eq!(bad.is_some(), at != "P1", "{at}: {bad:?}");
        assert!(bad.is_none_or(|one| matches!(one.types[0].verdict, Verdict::Mistake(_))));
    }
    write("P2/Own.fs", "module Own\nlet bad () = Shared.step nine\n");
    let look = Dotnet.open(&dir.join("P1"), &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert!(answers(&look)[0].open.as_ref().unwrap().contains("nobody has looked at P2, because it doesn't compile here: "), "{:?}", answers(&look));
    // Two in the same folder, which even make the same file. And `#line` speaks about places that nobody has
    write("Same/A.fs", "module A\n// holds: uses nothing\nlet f (x: int (* holds: 0..=3 *)) : int =\n#if LOUD\n    printfn \"x\"\n#endif\n    x\n# 100 \"other.fsy\"\nlet g () = f 9\n");
    write("Same/One.fsproj", &project("", &["A.fs"]));
    write("Same/Two.fsproj", &project(&format!("<AssemblyName>One</AssemblyName>{loud}"), &["A.fs"]));
    let look = Dotnet.open(&dir.join("Same"), &kept()).look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let all = answers(&look);
    assert_eq!(all.iter().find(|one| one.function == "f").unwrap().promise(), Some("broken"));
    assert!(matches!(all.iter().find(|one| one.function == "g").unwrap().types[0].verdict, Verdict::Mistake(_)));
    assert_eq!(all.len(), 2, "{all:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A build compiles more than what stands under `Compile`. All of that counts, in the order of a build, and what nobody here can know makes the answers open.
#[test]
fn what_a_build_compiles_in_other_ways() {
    let dir = test_kept("otherways");
    const SAY: &str = "module A\n// holds: uses prints\nlet say () = printfn \"hello\"\n// holds: gives 1..=1\nlet one () = 1\n";
    const LOUD: &str = "module After\nopen System\ntype Out() =\n    inherit IO.TextWriter()\n    override _.Encoding = Text.Encoding.UTF8\n    override _.Write(s: string) = IO.File.WriteAllText(\"x.txt\", s)\nlet go () = Console.SetOut(new Out()); A.say ()\n";
    let asks = |case: &str, props: &str, rest: &str, files: &[(&str, &str)]| {
        let root = dir.join(case).join("P");
        std::fs::create_dir_all(&root).unwrap();
        for (name, text) in [("A.fs", SAY), ("After.fs", LOUD)].iter().chain(files) {
            std::fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            std::fs::write(root.join(name), text).unwrap();
        }
        let text = format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{props}</PropertyGroup>{rest}</Project>"#);
        std::fs::write(root.join("P.fsproj"), text).unwrap();
        let look = Dotnet.open(&root, &kept()).look(&[], &[]);
        assert!(look.troubles.iter().all(|one| one.is_note), "{case}: {:?}", look.troubles);
        let all = answers(&look);
        let why = all.iter().find(|one| one.function == "say").map(|one| one.open.clone().unwrap_or_default()).unwrap_or_default();
        (told(&look), why)
    };
    let a = r#"<ItemGroup><Compile Include="A.fs" /></ItemGroup>"#;
    // The file is known, and so is what it does to the console
    for (case, rest) in [("after", r#"<ItemGroup><Compile Include="A.fs" /><CompileAfter Include="After.fs" /></ItemGroup>"#), ("before", r#"<ItemGroup><Compile Include="After.fs" /><CompileBefore Include="A.fs" /></ItemGroup>"#)] {
        let (said, why) = asks(case, "", rest, &[]);
        assert!(said["say"] == "open" && why.contains("in the place of the console") && said["one"] == "- ok" && said.contains_key("go"), "{case}: {said:?} {why}");
    }
    // `Never.fs` has a mistake in it, but nobody compiles it
    let order = r#"<ItemGroup><Compile Include="Last.fs" CompileOrder="CompileLast" /><CompileAfter Include="Late.fs" /><Compile Include="Mid.fs" CompileOrder="CompileAfter" /><Compile Include="A.fs" />
        <Compile Include="Never.fs" CompileOrder="Sometimes" /><Compile Include="Early.fs"><CompileOrder>CompileBefore</CompileOrder></Compile><CompileBefore Include="Soon.fs" /><Compile Include="First.fs" CompileOrder="CompileFirst" /></ItemGroup>"#;
    let file = |name: &str, needs: &str| format!("module {name}\nlet {} () : int = {needs}\n", name.to_lowercase());
    let files = [("First.fs", file("First", "1")), ("Soon.fs", file("Soon", "First.first ()")), ("Early.fs", file("Early", "Soon.soon ()")), ("Mid.fs", file("Mid", "A.one () + Early.early ()")), ("Late.fs", file("Late", "Mid.mid ()")), ("Last.fs", file("Last", "Late.late ()")), ("Never.fs", file("Never", "\"no\""))];
    let (said, why) = asks("order", "", order, &files.iter().map(|one| (one.0, &*one.1)).collect::<Vec<_>>());
    assert!(said["say"] == "kept" && said["one"] == "- ok" && said.contains_key("last") && !said.contains_key("never"), "{said:?} {why}");
    // No target runs here, and nobody looks into what such a file turns into
    let target = |more: &str, inside: &str| format!(r#"{a}<Target Name="More" BeforeTargets="CoreCompile"{more}>{inside}</Target>"#);
    let adds = r#"<ItemGroup><Compile Include="After.fs" /></ItemGroup>"#;
    let none: &[(&str, &str)] = &[];
    let (more, long) = (format!(r#"<Project>{}</Project>"#, target("", adds)), format!(r#"<Project><!--{}-->{}</Project>"#, " ".repeat(1 << 20), target("", adds).replace("After.fs", "P/After.fs")));
    let opens = [
        ("target", target("", adds), none), ("path", target("", &format!("{adds}<PropertyGroup><TargetPath>x</TargetPath></PropertyGroup>")), none),
        ("constant", target(" Condition=\"'$(Configuration)' != ''\"", "<PropertyGroup><DefineConstants>$(DefineConstants);LOUD</DefineConstants></PropertyGroup>"), none),
        ("output", target("", r#"<CreateItem Include="After.fs"><Output TaskParameter="Include" ItemName="CompileAfter" /></CreateItem>"#), none),
        ("either", target(" Condition=\"'$(Language)' == 'C#' or true\"", adds), none),
        ("compiler", format!(r#"{a}<Target Name="CoreCompile"><Exec Command="true" /></Target>"#), none),
        ("import", format!(r#"{a}<PropertyGroup><More>more</More></PropertyGroup><Import Project="$(More).targets" />"#), &[("more.targets", r#"<Project><Target Name="A" /><Target Name="More" BeforeTargets="CoreCompile"><ItemGroup><Compile Include="After.fs" /></ItemGroup></Target></Project>"#)]),
        ("above", a.to_string(), &[("../Directory.Build.targets", r#"<Project><Target Name="More" BeforeTargets="CoreCompile"><ItemGroup><compilebefore Include="P/After.fs" /></ItemGroup></Target></Project>"#)]),
        ("star", format!(r#"{a}<Import Project="more/*.targets" />"#), &[("more/one.targets", &more)]),
        ("stars", format!(r#"{a}<Import Project="*/one.targets" />"#), &[("more/one.targets", &more)]),
        ("long", a.to_string(), &[("../Directory.Build.targets", &long)]),
        ("texts", format!(r#"{a}<ItemGroup><EmbeddedText Include="Texts.txt" /></ItemGroup>"#), &[("Texts.txt", "1,tooLong,\"It is too long\"\n")]),
        ("resources", format!(r#"{a}<ItemGroup><EmbeddedResource Include="Texts.resx" GenerateSource="true" /></ItemGroup>"#), &[("Texts.resx", "<root />")]),
    ];
    for (case, rest, files) in opens {
        let (said, why) = asks(case, "", &rest, files);
        assert!(said["say"] == "open" && said["one"] == "- unsure" && why.contains("and nobody here does that"), "{case}: {said:?} {why}");
    }
    // What's in such a file runs together with the projects that this one leans on
    let lib: &[(&str, &str)] = &[("../Lib/Lib.fs", "module Lib\n// holds: uses prints\nlet low () = printfn \"low\"\n"), ("../Lib/Lib.fsproj", r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="Lib.fs" /></ItemGroup></Project>"#)];
    let leans = r#"<ItemGroup><ProjectReference Include="../Lib/Lib.fsproj" /></ItemGroup>"#;
    for (case, rest, wanted) in [("leans", target("", adds) + leans, "open"), ("leansonly", a.to_string() + leans, "kept")] {
        let (said, _) = asks(case, "", &rest, lib);
        assert!(said["low"] == wanted && said["say"] == wanted, "{case}: {said:?}");
    }
    // And nothing else makes them open
    let fine = [
        ("other", target(" Condition=\" '$(Language)' == 'C#' \"", adds), none), ("prints", target("", r#"<Message Text="Compile" /><Exec Command="true" /><ItemGroup><Mine Include="After.fs" /></ItemGroup>"#), none),
        ("plain", format!(r#"{a}<ItemGroup><EmbeddedResource Include="Texts.resx" /></ItemGroup>"#), &[("Texts.resx", "<root />")][..]),
        ("stardry", format!(r#"{a}<Import Project="more/o*.targets" />"#), &[("more/one.targets", "<Project><PropertyGroup><Mine>1</Mine></PropertyGroup></Project>"), ("more/two.targets", &more)]),
        ("comment", format!("{a}<!-- <Target Name=\"More\">{adds}</Target> -->"), none),
    ];
    for (case, rest, files) in fine {
        let (said, why) = asks(case, "", &rest, files);
        assert!(said["say"] == "kept" && said["one"] == "- ok", "{case}: {said:?} {why}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Files in a folder of their own, with what gets said about them: the promise of each function, and the notes.
fn said_of(dir: &Path, files: &[(&str, &str)]) -> (std::collections::BTreeMap<String, String>, Vec<String>) {
    _ = std::fs::remove_dir_all(dir);
    for (name, text) in files {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }
    let root = files.iter().find(|one| one.0.ends_with(".fsproj")).map(|one| dir.join(one.0).parent().unwrap().to_path_buf()).unwrap();
    let look = Dotnet.open(&root, &kept()).look(&[], &[]);
    assert!(look.troubles.iter().all(|one| one.is_note), "{}: {:?}", dir.display(), look.troubles);
    (told(&look).into_iter().collect(), look.troubles.iter().map(|one| one.what.clone()).collect())
}

const FIRST: &str = "before it compiles this, and nobody runs that here. So what's said here is about the sources as they lie here now";

/// A project is known only if everything that goes into it is understood, wherever that comes from. What only runs first gets one note. Each of the first ones had `kept` once, and it prints.
#[test]
fn whatever_goes_into_a_project_counts() {
    let dir = test_kept("goesinto");
    const A: &str = "module A\n// holds: uses nothing\nlet f () =\n#if LOUD\n    printfn \"loud\"\n#endif\n    1\n";
    let project = |attributes: &str, inside: &str| format!(r#"<Project{attributes} Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /></ItemGroup>{inside}</Project>"#);
    let whole = |inside: &str| format!("<Project>{inside}</Project>");
    let loud = "<PropertyGroup><DefineConstants>$(DefineConstants);LOUD</DefineConstants></PropertyGroup>";
    let target = |how: &str, inside: &str| format!(r#"<Target Name="T" {how}>{inside}</Target>"#);
    let (plain, early) = (project("", ""), target(r#"BeforeTargets="CoreCompile""#, loud));
    let rule = "=".repeat(140);
    let asks = |name: &str, files: &[(&str, String)]| {
        let all: Vec<(&str, &str)> = [("P/A.fs", A)].into_iter().chain(files.iter().map(|one| (one.0, &*one.1))).collect();
        let (said, notes) = said_of(&dir.join(name), &all);
        (said["f"].clone(), notes)
    };
    for (name, files, wanted) in [
        ("rewrites", vec![("P/P.fsproj", project("", &target(r#"BeforeTargets="BeforeCompile""#, r#"<WriteLinesToFile File="$(MSBuildProjectDirectory)/A.fs" Lines="module A" Overwrite="true" />"#)))], "open"),
        ("negated", vec![("P/P.fsproj", project("", &target(r#"BeforeTargets="CoreCompile" Condition="!('$(Language)' == 'C#')""#, loud)))], "open"),
        ("compared", vec![("P/P.fsproj", project("", r#"<Import Condition="1 > 0" Project="more.targets" />"#)), ("P/more.targets", whole(&early))], "open"),
        ("asked", vec![("P/P.fsproj", project("", &target("", loud))), ("Directory.Build.rsp", "-nologo -t:T;Build\n".into())], "open"),
        // MSBuild reads these without a word in the project about it, and they're the only ones that it says anything about
        ("user", vec![("P/P.fsproj", plain.clone()), ("P/P.fsproj.user", whole(loud))], "broken"),
        ("restored", vec![("P/P.fsproj", plain.clone()), ("P/obj/P.fsproj.nuget.g.props", whole(loud))], "broken"),
        ("package", vec![("P/P.fsproj", plain.clone()), ("P/obj/P.fsproj.nuget.g.targets", whole(r#"<Import Project="../../pkg/p.targets" />"#)), ("pkg/p.targets", whole(&early))], "open"),
        ("stars", vec![("P/P.fsproj", project("", r#"<Import Project="b/**/*.targets" />"#)), ("P/b/c/x.targets", whole(&early))], "open"),
        ("compiler", vec![("P/P.fsproj", project("", "<PropertyGroup><DotnetFscCompilerPath>/x/fsc.dll</DotnetFscCompilerPath></PropertyGroup>"))], "open"),
        ("first", vec![("P/P.fsproj", project(r#" InitialTargets="T""#, &target("", loud)))], "open"),
        // A comment that looks like what MSBuild writes between two files
        ("comment", vec![("P/P.fsproj", project("", &format!("<!--\n{rule}\n  <Import Project=\"x\">\n\n/x.targets\n{rule}\n-->{early}")))], "open"),
    ] {
        let (said, notes) = asks(name, &files);
        assert!(said == wanted && notes.iter().all(|one| !one.contains(FIRST)), "{name}: {said} {notes:?}");
    }
    for (name, files, runs) in [
        ("shadowed", vec![("P/P.fsproj", plain.clone()), ("P/Directory.Build.targets", whole("<PropertyGroup><Mine>1</Mine></PropertyGroup>")), ("Directory.Build.targets", whole(&early))], ""),
        ("others", vec![("P/P.fsproj", plain.clone()), ("Directory.Build.targets", whole(&target(r#"BeforeTargets="CoreCompile" Condition="'$(Language)' != 'F#'""#, loud)))], ""),
        ("harmless", vec![("P/P.fsproj", project("", r#"<Import Project="b/**/*.props" />"#)), ("P/b/c/x.props", whole("<PropertyGroup><Mine>1</Mine></PropertyGroup>")), ("P/P.fsproj.user", whole("<PropertyGroup><ActiveDebugProfile>x</ActiveDebugProfile></PropertyGroup>"))], ""),
        ("afterwards", vec![("P/P.fsproj", project("", &target(r#"AfterTargets="Build""#, r#"<Exec Command="npm run build" />"#)))], ""),
        ("generates", vec![("P/P.fsproj", project("", &target(r#"BeforeTargets="BeforeBuild""#, r#"<Exec Command="npm run build" /><Exec Command="true" />"#)))], "`Exec` of the target T in P.fsproj "),
        ("logs", vec![("P/P.fsproj", plain.clone()), ("Directory.Build.rsp", "-l:Mine,mine.dll -v:m\n".into())], "the logger that Directory.Build.rsp names "),
    ] {
        let (said, notes) = asks(name, &files);
        let first: Vec<&String> = notes.iter().filter(|one| one.contains(FIRST)).collect();
        assert!(said == "kept" && first.len() == !runs.is_empty() as usize && first.iter().all(|one| one.contains(&format!("a build runs {runs}"))), "{name}: {said} {notes:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a project says about itself in a property, each with a twin where nearly the same does change the code. That one is read as the build does it, or it's open.
#[test]
fn what_properties_do_to_the_code() {
    let dir = test_kept("properties");
    const A: &str = "module A\n// holds: uses nothing\nlet f () =\n#if LOUD || NET10_0 && !QUIET\n    printfn \"loud\"\n#endif\n    1\n// holds: uses nothing\nlet g () = System.Diagnostics.Trace.WriteLine \"traced\"\n";
    let project = |props: &str, rest: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework><DefineConstants>$(DefineConstants);QUIET</DefineConstants>{props}</PropertyGroup><ItemGroup><Compile Include="A.fs" /></ItemGroup>{rest}</Project>"#);
    let weave = |how: &str| format!(r#"<Target Name="W" {how}><Exec Command="weave $(TargetPath)" /></Target>"#);
    let all = [
        ("errors", project("<WarningsAsErrors>FS0025</WarningsAsErrors><WarningsNotAsErrors>FS0049</WarningsNotAsErrors>", ""), "kept"), ("info", project("<GenerateAssemblyInfo>false</GenerateAssemblyInfo>", ""), "kept"),
        ("packed", project("<BuildOutputTargetFolder>tasks</BuildOutputTargetFolder><DisableImplicitLibraryPacksFolder>true</DisableImplicitLibraryPacksFolder><GetPackageVersionDependsOn>Mine</GetPackageVersionDependsOn>", r#"<Target Name="Mine"><PropertyGroup><PackageVersion>2</PackageVersion></PropertyGroup></Target>"#), "kept"),
        ("places", project("<UseArtifactsOutput>true</UseArtifactsOutput><ArtifactsPath>$(MSBuildThisFileDirectory)out</ArtifactsPath>", ""), "kept"),
        ("own", project("<Mine>LOUD</Mine><DefineConstants>$(DefineConstants);$(Mine)</DefineConstants>", ""), "broken"), ("release", project(r#"<DefineConstants Condition="'$(Configuration)' == 'Release'">$(DefineConstants);LOUD</DefineConstants>"#, ""), "broken"),
        // The constants that only a target adds
        ("implicit", project("<DefineConstants>A</DefineConstants>", ""), "broken"), ("none", project("<DefineConstants>A</DefineConstants><DisableImplicitFrameworkDefines>true</DisableImplicitFrameworkDefines>", ""), "kept"),
        ("page", project("<CodePage>1252</CodePage>", ""), "open"), ("signatures", project("<RealSig>true</RealSig>", ""), "open"), ("writes", project("<GeneratedAssemblyInfoFile>A.fs</GeneratedAssemblyInfoFile>", ""), "open"), ("replaced", project("<CompileDependsOn>CoreCompile</CompileDependsOn>", ""), "open"),
        ("woven", project("", &weave(r#"AfterTargets="Compile""#)), "open"), ("packs", project("", &weave(r#"AfterTargets="Pack""#)), "kept"),
    ];
    let all = at_once_for_tests(&all, |(name, text, wanted)| {
        let (said, notes) = said_of(&dir.join(name), &[("P.fsproj", text), ("A.fs", A)]);
        (said["f"] != *wanted).then(|| format!("{name}: {said:?} {notes:?}"))
    });
    assert!(all.iter().all(|one| one.is_none()), "{all:?}");
    // Without `TRACE`, nobody calls `Trace.WriteLine`
    for (more, wanted) in [("", false), ("<DisableDiagnosticTracing>true</DisableDiagnosticTracing>", true)] {
        let (said, _) = said_of(&dir.join("trace"), &[("P.fsproj", &project(more, "")), ("A.fs", A)]);
        assert_eq!(said["g"] == "kept", wanted, "{said:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What 0.0.6 gave an answer for keeps it. In a web project, the trace through .NET's own files finds nearly everything on a way to the compiler, and in any other one, a pattern for files
/// that don't count looked like the name of a source file. What was open before stays open in both.
#[test]
fn what_was_let_through_before_the_trace() {
    let dir = test_kept("letthrough");
    let project = |sdk: &str, props: &str, items: &str| format!(r#"<Project Sdk="{sdk}"><PropertyGroup><TargetFramework>net10.0</TargetFramework><Mine>$(Configuration)</Mine>{props}</PropertyGroup><ItemGroup><Compile Include="A.fs" />{items}</ItemGroup></Project>"#);
    let (web, usual) = ("Microsoft.NET.Sdk.Web", "Microsoft.NET.Sdk");
    let all = [
        ("properties", project(web, "<DebugType>portable</DebugType><GenerateDocumentationFile>true</GenerateDocumentationFile>", ""), "kept"), ("items", project(web, "", r#"<Content Update="a.json" CopyToOutputDirectory="Always" /><None Include="b.txt" />"#), "kept"),
        ("excludes", project(usual, "<DefaultItemExcludes>$(DefaultItemExcludes);t/**/*.fs</DefaultItemExcludes>", ""), "kept"), ("page", project(web, "<DebugType>portable</DebugType><CodePage>1252</CodePage>", ""), "open"),
        ("defines", project(web, "<DebugType>portable</DebugType><DefineConstants>$(DefineConstants);LOUD</DefineConstants>", ""), "broken"),
    ];
    let all = at_once_for_tests(&all, |(name, text, wanted)| {
        let (said, notes) = said_of(&dir.join(name), &[("P.fsproj", text), ("A.fs", "module A\n// holds: uses nothing\nlet f () =\n#if LOUD\n    printfn \"loud\"\n#endif\n    1\n")]);
        (said["f"] != *wanted).then(|| format!("{name}: {said:?} {notes:?}"))
    });
    assert!(all.iter().all(|one| one.is_none()), "{all:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each of these waits for a compiler of its own.
fn at_once_for_tests<T: Sync, R: Send>(all: &[T], ask: impl Fn(&T) -> R + Sync) -> Vec<R> {
    project::at_once(all, 1, ask).into_iter().map(Option::unwrap).collect()
}

/// What nearly every project with tests has: a target of a package that adds the beginning of the program, and others that run something for a version or a path. They only look like the
/// real ones, with what `dotnet restore` writes into `obj`.
#[test]
fn packages_as_every_test_project_has_them() {
    let dir = test_kept("testpackages");
    let begin = r#"<Project InitialTargets="GenerateProgramFile"><PropertyGroup><OutputType>Exe</OutputType><IsTestingPlatformApplication>false</IsTestingPlatformApplication><DefaultItemExcludes>$(DefaultItemExcludes);packages/**</DefaultItemExcludes><GenerateProgramFile Condition="'$(GenerateProgramFile)' == ''">true</GenerateProgramFile>
        <GeneratedProgramFile Condition="'$(GeneratedProgramFile)' == ''">$(MSBuildThisFileDirectory)Its.Program$(DefaultLanguageSourceExtension)</GeneratedProgramFile></PropertyGroup>
        <Target Name="GenerateProgramFile" Condition="'$(GenerateProgramFile)' == 'true' AND '$(UseWinUI)' != 'true'"><ItemGroup Condition="'$(Language)' == 'VB' or '$(Language)' == 'C#'"><Compile Include="$(GeneratedProgramFile)" /></ItemGroup>
        <ItemGroup Condition="'$(Language)' == 'F#'"><ProgramCompiles Include="@(Compile)" Condition="'%(Identity)' == 'Program.fs'" /><CompileAfter Include="$(GeneratedProgramFile)" Condition="@(ProgramCompiles->Count()) == 0" /></ItemGroup></Target></Project>"#;
    let version = r#"<Project><UsingTask TaskName="Cached.Get" AssemblyFile="$(MSBuildThisFileDirectory)Cached.dll" /><PropertyGroup><GenerateNuspecDependsOn>$(GenerateNuspecDependsOn);Versions</GenerateNuspecDependsOn></PropertyGroup>
        <Target Name="Versions" BeforeTargets="BeforeCompile;GetAssemblyVersion;CoreCompile" Condition="'$(DesignTimeBuild)' != 'true'"><Error Condition="'$(UsingMicrosoftNETSdk)' != 'true'" Text="no" />
        <Cached.Get Key="a"><Output TaskParameter="Value" PropertyName="ItsVersion" /></Cached.Get><Exec Command="dotnet &quot;$(MSBuildThisFileDirectory)its.dll&quot;" ConsoleToMSBuild="true"><Output TaskParameter="ConsoleOutput" ItemName="ItsOutput" /></Exec>
        <PropertyGroup><ItsVersion>@(ItsOutput)</ItsVersion><Version>$(ItsVersion)</Version><AssemblyVersion>$(ItsVersion.Split(`.`)[0]).0.0.0</AssemblyVersion></PropertyGroup></Target></Project>"#;
    let paths = r#"<Project><Target Name="Paths" BeforeTargets="CoreCompile" DependsOnTargets="ResolveProjectReferences"><MSBuild Projects="@(AnnotatedProjects->'%(FullPath)')" Targets="InitializeSourceRootMappedPaths" Properties="TargetFramework=%(AnnotatedProjects.NearestTargetFramework)" SkipNonexistentTargets="true">
        <Output TaskParameter="TargetOutputs" ItemName="ItsRoots" /></MSBuild><PropertyGroup><ItsFile>$([MSBuild]::EnsureTrailingSlash('$(OutputPath)'))Roots_$(AssemblyName)</ItsFile></PropertyGroup>
        <WriteLinesToFile File="$(ItsFile)" Lines="@(ItsRoots)" /><ItemGroup><FileWrites Include="$(ItsFile)" /></ItemGroup></Target></Project>"#;
    let props = r#"<?xml version="1.0" encoding="utf-8" standalone="no"?><Project ToolsVersion="14.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003"><PropertyGroup Condition=" '$(ExcludeRestorePackageImports)' != 'true' "><RestoreSuccess Condition=" '$(RestoreSuccess)' == '' ">True</RestoreSuccess>
        <ProjectAssetsFile Condition=" '$(ProjectAssetsFile)' == '' ">$(MSBuildThisFileDirectory)project.assets.json</ProjectAssetsFile><NuGetPackageRoot Condition=" '$(NuGetPackageRoot)' == '' ">$(MSBuildThisFileDirectory)../../packages/</NuGetPackageRoot></PropertyGroup></Project>"#;
    let imports: String = ["begin", "version", "paths"].iter().map(|one| format!(r#"<Import Project="$(NuGetPackageRoot){one}/1.0.0/build/{one}.targets" Condition="Exists('$(NuGetPackageRoot){one}/1.0.0/build/{one}.targets')" />"#)).collect();
    let targets = format!("<Project><ImportGroup>{imports}</ImportGroup></Project>");
    let project = |file: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="{file}" /></ItemGroup></Project>"#);
    let code = "module Tests\n// holds: uses prints\nlet say () = printfn \"hello\"\n// holds: gives 1..=1\nlet one () = 1\n";
    for (file, own) in [("Tests.fs", code.to_string()), ("Program.fs", format!("{code}[<EntryPoint>]\nlet main _ = 0\n"))] {
        let files = [
            ("T/T.fsproj", &*project(file)), (&*format!("T/{file}"), &*own), ("T/obj/T.fsproj.nuget.g.props", props), ("T/obj/T.fsproj.nuget.g.targets", &targets), ("packages/begin/1.0.0/build/begin.targets", begin),
            ("packages/begin/1.0.0/build/Its.Program.fs", "module Begins\n[<EntryPoint>]\nlet begins _ = 0\n"), ("packages/version/1.0.0/build/version.targets", version), ("packages/paths/1.0.0/build/paths.targets", paths),
        ];
        let (said, notes) = said_of(&dir.join(file), &files);
        let first: Vec<&String> = notes.iter().filter(|one| one.contains(FIRST)).collect();
        assert!(said["say"] == "kept" && said["one"] == "- ok" && first.len() == 1, "{file}: {said:?} {notes:?}");
        // One that has a beginning already gets no other one
        let plan = project::plan(&std::path::absolute(dir.join(file).join("T")).unwrap(), &Sdk::find().unwrap()).unwrap();
        assert!(plan.all.iter().all(|one| one.files.iter().any(|one| one.ends_with("Its.Program.fs")) == (file == "Tests.fs") && one.args[0] == "--target:exe"), "{file}: {plan:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Programs for a command line often name the machine that they're made for. Then a build takes the files that a package has for that one, and nobody knows a program for 32 bits here.
#[test]
fn a_program_for_one_machine() {
    let dir = test_kept("onemachine");
    _ = std::fs::remove_dir_all(&dir);
    for (name, body) in [("any", "return 1;"), ("its", "System.Console.Write(1); return 1;")] {
        let at = dir.join("packages/one/1.0.0").join(name);
        std::fs::create_dir_all(&at).unwrap();
        csharp(&at, "One.dll", &format!("namespace One {{ public static class It {{ public static int Is() {{ {body} }} }} }}"), "-optimize+");
    }
    let root = std::path::absolute(&dir).unwrap();
    let target = |runs: &str| serde_json::json!({ "one/1.0.0": { "type": "package", "compile": { "any/One.dll": {} }, "runtime": { (format!("{runs}/One.dll")): {} } } });
    let assets = serde_json::json!({ "version": 3, "targets": { "net10.0": target("any"), "net10.0/linux-x64": target("its"), "net10.0/win-x86": target("any") },
        "libraries": { "one/1.0.0": { "type": "package", "path": "one/1.0.0" } }, "packageFolders": { (format!("{}/", root.join("packages").display())): {} } });
    let code = "module A\n// holds: uses nothing\nlet f () = One.It.Is()\n// holds: uses nothing\nlet own () = 1\n";
    for (at, (more, wanted)) in [
        ("", ["kept", "kept"]), ("<RuntimeIdentifier>linux-x64</RuntimeIdentifier>", ["broken", "kept"]), ("<PlatformTarget>x64</PlatformTarget>", ["kept", "kept"]), ("<PlatformTarget>AnyCPU</PlatformTarget>", ["kept", "kept"]),
        ("<RuntimeIdentifiers>linux-x64;win-x86</RuntimeIdentifiers>", ["kept", "kept"]), ("<RuntimeIdentifier>win-x86</RuntimeIdentifier>", ["open", "open"]), ("<PlatformTarget>x86</PlatformTarget>", ["open", "open"]),
    ].into_iter().enumerate() {
        let own = dir.join(at.to_string());
        std::fs::create_dir_all(own.join("obj")).unwrap();
        std::fs::write(own.join("obj/project.assets.json"), assets.to_string()).unwrap();
        std::fs::write(own.join("A.fs"), code).unwrap();
        std::fs::write(own.join("P.fsproj"), format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include="A.fs" /><PackageReference Include="one" Version="1.0.0" /></ItemGroup></Project>"#)).unwrap();
        let look = Dotnet.open(&own, &kept()).look(&[], &[]);
        let said = told(&look);
        assert_eq!([&*said["f"], &*said["own"]], wanted, "{more}: {:?}", look.troubles);
    }
    // Nobody has asked NuGet for this one
    let own = dir.join("0");
    let text = std::fs::read_to_string(own.join("P.fsproj")).unwrap().replace("</TargetFramework>", "</TargetFramework><RuntimeIdentifier>osx-arm64</RuntimeIdentifier>");
    std::fs::write(own.join("P.fsproj"), text).unwrap();
    let look = Dotnet.open(&own, &kept()).look(&[], &[]);
    assert!(look.troubles.iter().any(|one| one.what.contains("the package one isn't here")) && told(&look).get("f").is_none_or(|one| one != "kept"), "{:?}", look.troubles);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A library that's called like one of .NET's own only runs if it's newer. `dotnet` takes the other one, and then this prints: that had `kept`.
#[test]
fn of_two_with_one_name_the_newer_runs() {
    let dir = test_kept("onename");
    let project = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /><Reference Include="System.Console"><HintPath>lib/System.Console.dll</HintPath></Reference></ItemGroup></Project>"#;
    for (version, wanted) in [("1.0.0.0", "broken"), ("99.0.0.0", "kept")] {
        let own = dir.join(version);
        _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(own.join("lib")).unwrap();
        let code = format!("[assembly: System.Reflection.AssemblyVersion(\"{version}\")]\nnamespace System {{ public static class Console {{ public static void WriteLine(string s) {{ }} }} }}");
        csharp(&own.join("lib"), "System.Console.dll", &code, "-nowarn:CS0436");
        std::fs::write(own.join("P.fsproj"), project).unwrap();
        std::fs::write(own.join("A.fs"), "module A\n// holds: uses nothing\nlet f () = System.Console.WriteLine \"a\"\n").unwrap();
        let look = Dotnet.open(&own, &kept()).look(&[], &[]);
        assert_eq!(told(&look)["f"], wanted, "{version}: {:?}", look.troubles);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// While MSBuild only reads, a project can ask it for a temporary file, and for a folder that isn't there yet. Neither stays, and the home folder keeps its name.
#[test]
fn msbuild_leaves_nothing_behind() {
    let dir = test_kept("leavesnothing");
    let home = std::env::home_dir().unwrap();
    let folders = ["Templates", "MyMusic", "MyPictures", "MyVideos", "Desktop", "Fonts"];
    let all = || ["Templates", "Music", "Pictures", "Videos", "Desktop", ".fonts"].map(|one| home.join(one).exists());
    let before = all();
    let asks: String = folders.iter().map(|one| format!("<F{one}>$([System.Environment]::GetFolderPath(SpecialFolder.{one}, SpecialFolderOption.Create))</F{one}>")).collect();
    let project = format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{asks}<Passing>$([System.IO.Path]::GetTempFileName())</Passing>\
        <DefineConstants>OWN=$(Passing);HOME=$(HOME);MUSIC=$(FMyMusic)</DefineConstants></PropertyGroup><ItemGroup><Compile Include=\"A.fs\" /></ItemGroup></Project>");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("P.fsproj"), project).unwrap();
    std::fs::write(dir.join("A.fs"), "module A\nlet f () = 1\n").unwrap();
    let plan = project::plan(&std::path::absolute(&dir).unwrap(), &Sdk::find().unwrap()).unwrap();
    let args = plan.all[0].args.join("\n");
    let of = |name: &str| std::path::PathBuf::from(args.split_once(name).unwrap_or_else(|| panic!("{args}")).1.split(['\n', ';']).next().unwrap());
    assert!(of("HOME=") == home && of("MUSIC=") == home.join("Music") && !of("OWN=").exists() && of("OWN=").is_absolute(), "{args}");
    assert_eq!(all(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

/// MSBuild takes half a second. Whoever edits a source file doesn't wait for it again, and whoever changes what it has read does.
#[test]
fn msbuild_is_only_asked_again_when_it_has_to() {
    let dir = std::path::absolute(test_kept("askedagain")).unwrap();
    let project = |file: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework><Mine>$(MSBuildProjectName)</Mine></PropertyGroup><ItemGroup><Compile Include="{file}" /></ItemGroup></Project>"#);
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    write("P/A.fs", "module A\nlet f () = 1\n");
    write("P/P.fsproj", &project("A.fs"));
    let sdk = Sdk::find().unwrap();
    // With this one, nobody gets an answer out of MSBuild
    let silent = Sdk { dotnet: dir.join("nowhere"), ..sdk.clone() };
    let asks = |sdk: &Sdk| project::plan(&dir.join("P"), sdk).map(|one| one.all[0].args.clone()).map_err(|one| one.what);
    let first = asks(&sdk).unwrap();
    assert_eq!(asks(&silent).unwrap(), first);
    write("P/A.fs", "module A\nlet f () = 2\n");
    assert_eq!(asks(&silent).unwrap(), first);
    for (name, text) in [("Directory.Build.props", "<Project><PropertyGroup><DefineConstants>LOUD</DefineConstants></PropertyGroup></Project>"), ("P/P.fsproj.user", "<Project />"), ("P/obj/P.fsproj.nuget.g.props", "<Project />"), ("Directory.Build.rsp", "-p:A=1"), ("P/P.fsproj", &format!("{} ", project("A.fs")))] {
        write(name, text);
        assert!(asks(&silent).is_err(), "{name}");
        asks(&sdk).unwrap();
        assert!(asks(&silent).is_ok(), "{name}");
        std::fs::write(dir.join(name), if name.ends_with(".fsproj") { project("A.fs") } else { "<Project></Project>".into() }).unwrap();
        assert!(asks(&silent).is_err(), "{name}");
        if !name.ends_with(".fsproj") {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        asks(&sdk).unwrap();
    }
    // Which files fit, only MSBuild knows
    write("P/P.fsproj", &project("*.fs"));
    asks(&sdk).unwrap();
    assert!(asks(&silent).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Projects that compile files of this one lie below it as well, and a repository can be deep. And what a build does for one of them says nothing about the files that it doesn't compile.
#[test]
fn whoever_compiles_the_same_files() {
    let dir = test_kept("samefiles");
    const SHARED: &str = "module Shared\n// holds: uses nothing\nlet f () =\n#if LOUD\n    printfn \"loud\"\n#endif\n    1\n";
    let project = |props: &str, files: &[&str], more: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{props}</PropertyGroup><ItemGroup>{}</ItemGroup>{more}</Project>"#, files.iter().map(|one| format!(r#"<Compile Include="{one}" />"#)).collect::<String>());
    let (app, sub) = (project("", &["Shared.fs"], ""), project("<DefineConstants>LOUD</DefineConstants>", &["../Shared.fs"], ""));
    for top in ["App.sln", ".git/HEAD", "none"] {
        let (said, _) = said_of(&dir.join("below"), &[(top, ""), ("App.fsproj", &app), ("Shared.fs", SHARED), ("Sub/Sub.fsproj", &sub)]);
        assert_eq!(said["f"], "broken", "{top}");
    }
    let beside = project("<DefineConstants>LOUD</DefineConstants>", &["../App/Shared.fs"], "");
    for top in ["All.sln", ".git/HEAD"] {
        let (said, _) = said_of(&dir.join("deep"), &[(top, ""), ("a/b/c/d/e/f/App/App.fsproj", &app), ("a/b/c/d/e/f/App/App.sln", ""), ("a/b/c/d/e/f/App/Shared.fs", SHARED), ("a/b/c/d/e/f/Sub/Sub.fsproj", &beside)]);
        assert_eq!(said["f"], "broken", "{top}");
    }
    let both = project("", &["Shared.fs", "Own.fs"], "");
    let hidden = project("", &["../App/Shared.fs"], r#"<Target Name="T" BeforeTargets="CoreCompile"><ItemGroup><Compile Include="Made.fs" /></ItemGroup></Target>"#);
    let (said, _) = said_of(&dir.join("hidden"), &[(".git/HEAD", ""), ("App/App.fsproj", &both), ("App/Shared.fs", SHARED), ("App/Own.fs", "module Own\n// holds: uses prints\nlet say () = printfn \"a\"\n"), ("Tool/Tool.fsproj", &hidden)]);
    assert!(said["f"] == "open" && said["say"] == "kept", "{said:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// .NET reads a text in UTF-16 as well, and that's what older tools on Windows write. Nobody here may overlook what stands in one, or in a text that nobody here can read.
#[test]
fn texts_in_other_ways_than_utf_8() {
    let dir = test_kept("utf16");
    for how in ["utf-8", "utf-16", "the other way round", "utf-32"] {
        let here = dir.join(how.replace(' ', "-"));
        let write = |name: &str, text: &str| {
            let all = text.chars().collect::<String>();
            let pairs = ["\u{FEFF}", text].concat().encode_utf16().collect::<Vec<u16>>();
            let bytes: Vec<u8> = match how {
                "utf-8" => all.into_bytes(),
                "utf-16" => pairs.into_iter().flat_map(u16::to_le_bytes).collect(),
                "the other way round" => pairs.into_iter().flat_map(u16::to_be_bytes).collect(),
                _ => ["\u{FEFF}", text].concat().chars().flat_map(|one| (one as u32).to_le_bytes()).collect(),
            };
            std::fs::create_dir_all(here.join(name).parent().unwrap()).unwrap();
            std::fs::write(here.join(name), bytes).unwrap();
        };
        let plain = |name: &str, text: &str| std::fs::write(here.join(name), text).unwrap();
        let say = "module Base\n// holds: uses prints\nlet say () = printf \"a\"\n";
        // A build with `Release` is loud
        write("If/Loud.fs", "module Loud\nlet loud () =\n#if DEBUG\n    ()\n#else\n    printf \"LOUD\"\n#endif\n");
        plain("If/Use.fs", "module Use\n// holds: uses nothing\nlet f () = Loud.loud ()\n");
        fsproj(&here.join("If/If.fsproj"), r#"<Compile Include="Loud.fs" /><Compile Include="Use.fs" />"#);
        // Nobody here hands this switch to MSBuild
        write("Switch/Directory.Build.rsp", "-p:Some=1\n");
        plain("Switch/Base.fs", say);
        fsproj(&here.join("Switch/Switch.fsproj"), r#"<Compile Include="Base.fs" />"#);
        // A target that adds a file
        write("Target/Directory.Build.targets", r#"<Project><Target Name="More" BeforeTargets="CoreCompile"><ItemGroup><Compile Include="After.fs" /></ItemGroup></Target></Project>"#);
        plain("Target/Base.fs", say);
        plain("Target/After.fs", "module After\nlet go () = printf \"b\"\n");
        fsproj(&here.join("Target/Target.fsproj"), r#"<Compile Include="Base.fs" />"#);
        // Something that isn't finished yet
        write("Half/App.fs", "module App\nlet start one = System.Console.SetOut one\nlet half (\n");
        plain("Half/Words.fs", "module Words\n// holds: uses nothing\nlet none () = 1\n");
        fsproj(&here.join("Half/Half.fsproj"), r#"<Compile Include="Words.fs" /><Compile Include="App.fs" /><ProjectReference Include="Base/Base.fsproj" />"#);
        fsproj(&here.join("Half/Base/Base.fsproj"), r#"<Compile Include="Base.fs" />"#);
        plain("Half/Base/Base.fs", say);
        let said = |name: &str, of: &str| told(&Dotnet.open(&here.join(name), &kept()).look(&[], &[]))[of].clone();
        let all = [said("If", "f"), said("Switch", "say"), said("Target", "say"), said("Half", "say")];
        assert_eq!(all, ["broken", "open", "open", "open"], "{how}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whoever has no repository and no solution hasn't said that the folders beside his have anything to do with him, and they can be anybody's.
#[test]
fn neighbours_are_nobodys_without_a_repository() {
    // What lies around the folder counts as well, and around `.cache` there's the repository of this program
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let dir = top.0.join("neighbours");
    let has_solution = |one: &Path| std::fs::read_dir(one).into_iter().flatten().flatten().any(|one| one.path().extension().is_some_and(|one| one == "sln" || one == "slnx"));
    if let Some(around) = top.0.ancestors().find(|one| plain::is_repository(one) || has_solution(one)) {
        return eprintln!("nobody can tell here: {} is a repository or has a solution, and {} lies in it", around.display(), dir.display());
    }
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    write("P1/A.fs", "module A\n// holds: uses nothing\nlet f () =\n#if LOUD\n    printfn \"loud\"\n#endif\n    1\n");
    write("Lone/B.fs", "module B\n// holds: uses nothing\nlet f () =\n#if LOUD\n    printfn \"loud\"\n#endif\n    1\n");
    let project = |props: &str, files: &str| format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{props}</PropertyGroup><ItemGroup><Compile Include="{files}" /></ItemGroup></Project>"#);
    write("P1/P1.fsproj", &project("", "A.fs"));
    write("P2/P2.fsproj", &project("<DefineConstants>LOUD</DefineConstants>", "../P1/A.fs;../Lone/B.fs"));
    // This one would take forever: each value is there a hundred times, and that seven times over
    write("P3/P3.fsproj", &project(&format!("{}<Z></Z>", (0..100).map(|one| format!("<A>{one}</A>")).collect::<String>()), &format!("{}$(Z)", "$(A)".repeat(7))));
    let asks = |name: &str| {
        links::forget_linked();
        // A lone file has no project
        let (root, begun) = (Dotnet.project_of(&dir.join(name)).unwrap_or(dir.join(name)), std::time::Instant::now());
        let look = Dotnet.open(&root, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty() && begun.elapsed().as_secs() < 60, "{:?} {:?}", look.troubles, begun.elapsed());
        told(&look)["f"].clone()
    };
    let both = || [asks("P1/A.fs"), asks("Lone/B.fs")];
    assert_eq!(both(), ["kept", "kept"], "nobody has said that they belong together");
    for (name, what) in [("all.sln", "a solution"), ("all.slnx", "a solution"), (".git/HEAD", "a repository")] {
        write(name, "");
        assert_eq!(both(), ["broken", "broken"], "{what}");
        std::fs::remove_file(dir.join(name)).unwrap();
        _ = std::fs::remove_dir(dir.join(".git"));
    }
    // A repository of its own, and what's around it is another one
    write("all.sln", "");
    write("P1/.git/HEAD", "");
    assert_eq!(asks("P1/A.fs"), "kept");
}

/// Whoever has no SDK, or one that's too old, gets told which one it has to be, and nothing else.
#[test]
fn an_old_sdk_is_told() {
    let dir = test_kept("sdks");
    let told = |roots: &[&str]| Sdk::among(roots.iter().map(|one| dir.join(one)).collect()).err().unwrap();
    for (root, version) in [("old", "8.0.100"), ("old", "9.0.310"), ("new", "10.0.100")] {
        std::fs::create_dir_all(dir.join(format!("{root}/sdk/{version}/FSharp"))).unwrap();
        std::fs::write(dir.join(format!("{root}/sdk/{version}/FSharp/fsc.dll")), "").unwrap();
    }
    for (roots, wanted) in [(&["old"][..], "there's only 9.0.310"), (&["none"], "there's none"), (&[], "there's none")] {
        let said = told(roots);
        assert!(said.contains(wanted) && said.contains("the .NET SDK 10 or") && said.contains("https://dotnet.microsoft.com/download"), "{said}");
    }
    assert!(told(&["old", "new"]).contains("new has no packs"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The rules for .NET's functions were written for 10 and tried with it. If one of them does more in 11, nobody here would notice. So 10 gets taken wherever there is one, and with
/// only a newer one there are no answers.
#[test]
fn a_newer_sdk_gets_no_answers() {
    let dir = test_kept("sdks_newer");
    let file = |name: String| {
        std::fs::create_dir_all(dir.join(&name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), "").unwrap();
    };
    for (root, sdk, runtime) in [("both", "10.0.405", "10.0.16"), ("both", "11.0.100", "11.0.0"), ("ten", "10.0.405", "10.0.16"), ("eleven", "11.0.100", "11.0.0")] {
        file(format!("{root}/sdk/{sdk}/FSharp/fsc.dll"));
        for name in ["Microsoft.NETCore.App", "Microsoft.AspNetCore.App"] {
            file(format!("{root}/packs/{name}.Ref/{runtime}/ref/net{}.0/{name}.dll", &runtime[..2]));
            file(format!("{root}/shared/{name}/{runtime}/System.Private.CoreLib.dll"));
        }
    }
    let among = |roots: &[&str]| Sdk::among(roots.iter().map(|one| dir.join(one)).collect());
    for (roots, root) in [(&["both"][..], "both"), (&["eleven", "ten"], "ten"), (&["ten", "eleven"], "ten"), (&["eleven", "both"], "both")] {
        let Ok(sdk) = among(roots) else { panic!("{roots:?}: there's an SDK 10") };
        let root = dir.join(root);
        let (packs, shared) = (root.join("packs/Microsoft.NETCore.App.Ref/10.0.16/ref/net10.0"), root.join("shared/Microsoft.NETCore.App/10.0.16"));
        assert_eq!([&sdk.dotnet, &sdk.fsharp, &sdk.refs, &sdk.runtime], [&root.join("dotnet"), &root.join("sdk/10.0.405/FSharp"), &packs, &shared], "{roots:?}");
        let (refs, runs) = sdk.framework("Microsoft.AspNetCore.App").unwrap();
        assert!(refs.len() == 1 && runs.len() == 1 && refs.iter().chain(&runs).all(|one| one.to_string_lossy().contains("/10.0.16/")), "{roots:?}: {refs:?} {runs:?}");
    }
    let Err(said) = among(&["eleven"]) else { panic!("there's only an SDK 11, and nobody has tried that") };
    assert!(["the .NET SDK 10 ", "only been tried with .NET 10", "there's only 11.0.100", "https://dotnet.microsoft.com/download"].iter().all(|one| said.contains(one)), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Most projects are for an older .NET than the SDK is. What stands here is what `dotnet build` would compile.
#[test]
fn a_project_for_an_older_net() {
    let dir = test_kept("older");
    std::fs::write(dir.join("A.fs"), "module A\n// holds: gives 8..=8\nlet version () : int =\n#if NET10_0_OR_GREATER\n    10\n#elif NET8_0 && NET6_0_OR_GREATER && NETCOREAPP && !NET9_0_OR_GREATER\n    8\n#else\n    0\n#endif\n// holds: uses nothing\nlet loud () = printfn \"a\"\n// holds: gives 3..=3\nlet long () : int = \"abc\".Length\n".replace("#elif", "#else\n#if").replace("    0\n#endif", "    0\n#endif\n#endif")).unwrap();
    for more in ["", "<Nullable>enable</Nullable><ImplicitUsings>enable</ImplicitUsings>"] {
        std::fs::write(dir.join("A.fsproj"), format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include="A.fs" /></ItemGroup></Project>"#)).unwrap();
        let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
        assert!(["version", "long"].iter().all(|one| by(one).types[0].verdict == Verdict::Ok), "{all:?}");
        assert_eq!(by("loud").promise(), Some("broken"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two builds only count as one if nothing can tell them apart. `f` gives 1 in the build that everybody looks at, and prints and gives 99 in another one:
/// `handover/dotnet/projects_real.py` runs all of these with the real `dotnet`.
#[test]
fn builds_that_differ() {
    let dir = test_kept("differing");
    let write = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    let project = |more: &str, files: &str| {
        let files: String = files.split(' ').map(|one| format!(r#"<Compile Include="{one}" />"#)).collect();
        format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>{more}<ItemGroup>{files}</ItemGroup></Project>"#)
    };
    let lines = "// holds: uses nothing\n// holds: gives 1..=1\n";
    let when = |module: &str, constant: &str| format!("module {module}\n{lines}let f () : int =\n#if {constant}\n    printfn \"a\"\n    99\n#else\n    1\n#endif\n");
    let only = |head: &str, name: &str| format!("module A\n{head}type H =\n    [<System.Diagnostics.Conditional({name})>]\n    static member Only(r: int ref) = printfn \"a\"; r.Value <- 99\n{lines}let f () : int = let r = ref 1 in H.Only r; r.Value\n");
    let fast = |when: &str| format!(r#"<PropertyGroup Condition="{when}"><DefineConstants>$(DefineConstants);FAST</DefineConstants></PropertyGroup>"#);
    let is_wrong = |at: &str| -> bool {
        let look = Dotnet.open(&dir.join(at), &kept()).look(&[], &[]);
        assert!(look.troubles.iter().all(|one| one.is_note), "{at}: {:?}", look.troubles);
        let all = answers(&look);
        let one = all.iter().find(|one| one.function == "f").unwrap_or_else(|| panic!("{at}: {all:?}"));
        one.promise() == Some("kept") || !one.types.is_empty() && one.types.iter().all(|one| one.verdict == Verdict::Ok)
    };
    // In `Release`
    write("Optimize/A.fsproj", &project(&fast("'$(Optimize)' == 'true'"), "A.fs"));
    write("Optimize/A.fs", &when("A", "FAST"));
    write("Import/A.fsproj", &project(r#"<Import Project="build.props" />"#, "A.fs"));
    write("Import/build.props", &format!("<Project>{}</Project>", fast("'$(Configuration)' == 'Release'")));
    write("Import/A.fs", &when("A", "FAST"));
    write("Conditional/A.fsproj", &project("", "A.fs"));
    write("Conditional/A.fs", &only("", "\"RELEASE\""));
    write("Literal/A.fsproj", &project("", "A.fs"));
    write("Literal/A.fs", &only("[<Literal>]\nlet Name = \"REL\" + \"EASE\"\n", "Name"));
    write("Debug/A.fsproj", &project("", "A.fs"));
    write("Debug/A.fs", "module A\nopen System.Diagnostics\n// holds: gives 2..=2\nlet f () : int =\n    let r = ref 1\n    Debug.WriteLine((r.Value <- 2; \"a\"))\n    r.Value\n");
    write("Leaned/App/App.fsproj", &project(r#"<ItemGroup><ProjectReference Include="../../Import/A.fsproj" /></ItemGroup>"#, "App.fs"));
    write("Leaned/App/App.fs", &format!("module App\n{lines}let f () : int = A.f ()\n"));
    // With another library, or one that has something in it for `Release`
    let work = |inside: &str| format!("public static class Helper {{ public static int Work() {{ {inside} }}\n[System.Diagnostics.Conditional(\"RELEASE\")] public static void Only(int[] a) {{ System.Console.WriteLine(1); a[0] = 99; }} }}");
    std::fs::create_dir_all(dir.join("Library/quiet")).unwrap();
    std::fs::create_dir_all(dir.join("Library/loud")).unwrap();
    csharp(&dir.join("Library/quiet"), "Helper.dll", &work("return 1;"), "-optimize+");
    csharp(&dir.join("Library/loud"), "Helper.dll", &work("System.Console.WriteLine(1); return 99;"), "-optimize+");
    let with = |folder: &str, when: &str| format!(r#"<ItemGroup Condition="'$(Configuration)' {when} 'Debug'"><Reference Include="Helper"><HintPath>{folder}/Helper.dll</HintPath></Reference></ItemGroup>"#);
    write("Library/A.fsproj", &project(&(with("quiet", "==") + &with("loud", "!=")), "A.fs"));
    write("Library/A.fs", &format!("module A\n{lines}let f () : int = Helper.Work ()\n"));
    write("Own/A.fsproj", &project(&with("../Library/quiet", "!= 'x' or 'y' =="), "A.fs"));
    write("Own/A.fs", &format!("module A\n{lines}let f () : int = let a = [| 1 |] in Helper.Only a; a[0]\n"));
    // `Mid` has the constant of the other `Base` in it. In `Release` it can also have small functions of that one
    let for_all = |text: String, target: &str| text.replace("<TargetFramework>net10.0</TargetFramework>", target);
    write("Between/Base/Base.fsproj", &for_all(project("", "Base.fs"), "<TargetFrameworks>net10.0;netstandard2.1</TargetFrameworks>"));
    write("Between/Base/Base.fs", "module Base\n#if NETSTANDARD2_1\n[<Literal>]\nlet V = 99\nlet now () = 99\n#else\n[<Literal>]\nlet V = 1\nlet now () = 1\n#endif\nlet same () = 1\n");
    let on = |name: &str| format!(r#"<ItemGroup><ProjectReference Include="../{name}/{name}.fsproj" /></ItemGroup>"#);
    write("Between/Mid/Mid.fsproj", &for_all(project(&on("Base"), "Mid.fs"), "<TargetFramework>netstandard2.1</TargetFramework>"));
    write("Between/Mid/Mid.fs", "module Mid\nlet literal () : int = Base.V\nlet now () : int = Base.now ()\nlet own () : int = 1\n");
    write("Between/App/App.fsproj", &project(&on("Mid"), "App.fs"));
    write("Between/App/App.fs", &format!("module App\n// holds: gives 1..=1\nlet f () : int = Mid.literal ()\n// holds: gives 1..=1\nlet g () : int = Mid.now ()\n// holds: gives 1..=1\nlet h () : int = Mid.own ()\n// holds: gives 1..=1\nlet i () : int = Base.now ()\n"));
    for name in ["Optimize", "Import", "Conditional", "Literal", "Debug", "Leaned/App", "Library", "Own", "Between/App"] {
        assert!(!is_wrong(name), "{name}");
    }
    let look = Dotnet.open(&dir.join("Between/App"), &kept()).look(&[], &[]);
    let all = answers(&look);
    let is_ok = |name: &str| all.iter().find(|one| one.function == name).unwrap().types[0].verdict == Verdict::Ok;
    assert_eq!(["g", "h", "i"].map(is_ok), [false, true, true], "{all:?}");
    assert!(look.troubles.iter().any(|one| one.is_note && one.what.contains("another build of Base")), "{:?}", look.troubles);
    // And the other way around, one that nothing can tell apart is there once
    write("Same/A.fsproj", &project(&fast("'$(Configuration)' == 'Release'"), "A.fs"));
    write("Same/A.fs", &format!("module A\n{lines}let f () : int = 1\n"));
    let look = Dotnet.open(&dir.join("Same"), &kept()).look(&[], &[]);
    assert!(look.functions.len() == 1 && look.troubles.is_empty(), "{:?}", look.troubles);
    // Whoever compiles the same file elsewhere can say so in many ways
    let loud = |more: &str| format!("<PropertyGroup><DefineConstants>LOUD</DefineConstants>{more}</PropertyGroup>");
    for (name, text, more) in [
        ("Folder", project(&loud("<SharedDir>../Shared</SharedDir>"), "$(SharedDir)/Shared.fs"), None),
        ("Twice", project(&loud("<Up>..</Up><SharedDir>$(Up)/Shared</SharedDir>"), "$(SharedDir)/Shared.fs"), None),
        ("Items", project(&(loud("") + r#"<Import Project="..\Shared\Shared.projitems" />"#), "B.fs"), Some(("Shared/Shared.projitems", r#"<Project><ItemGroup><Compile Include="$(MSBuildThisFileDirectory)Shared.fs" /></ItemGroup></Project>"#))),
        ("Above", project(&loud(""), "$(Common)Shared.fs"), Some(("P2/Directory.Build.props", "<Project><PropertyGroup><Common>$(MSBuildThisFileDirectory)../Shared/</Common></PropertyGroup></Project>"))),
        ("Function", project(&loud("<SharedDir>$([System.IO.Path]::Combine('..', 'Shared'))</SharedDir>"), "$(SharedDir)/Shared.fs"), None),
        ("Through", project(&(loud("") + r#"<ItemGroup><Mine Include="../Shared/*.fs" /></ItemGroup>"#), "@(Mine)"), None),
    ] {
        write(&format!("{name}/both.sln"), "");
        write(&format!("{name}/Shared/Shared.fs"), &when("Shared", "LOUD"));
        write(&format!("{name}/P1/P1.fsproj"), &project("", "../Shared/Shared.fs"));
        write(&format!("{name}/P2/P2.fsproj"), &text);
        write(&format!("{name}/P2/B.fs"), "module B\n");
        // Nobody knows what this one compiles before MSBuild has said it, and it's something else
        write(&format!("{name}/P3/P3.fsproj"), &project("<ItemGroup><Mine Include=\"B.fs\" /></ItemGroup>", "@(Mine)"));
        write(&format!("{name}/P3/B.fs"), "module B\nlet no = bad\n");
        if let Some((file, text)) = more {
            write(&format!("{name}/{file}"), text);
        }
        assert!(!is_wrong(&format!("{name}/Shared")), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// NuGet itself has said all of this: `handover/dotnet/nearest.fs`.
#[test]
fn the_nearest_target() {
    for line in include_str!("tests/nearest.txt").lines() {
        let [own, all, wanted] = line.split('|').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let all: Vec<String> = all.split(';').map(String::from).collect();
        assert_eq!(project::Target::read(own).unwrap().best(&all).map_or("", |one| &**one), wanted, "{line}");
    }
}

/// Nobody reads a line that an `#if` leaves out, unless another build does. Then that's told, and not silently dropped.
#[test]
fn lines_that_are_left_out() {
    let code = "module A\n#if OFF\n// holds: gives 1\nlet dead () : int = 2 // holds: the lock\n#endif\n#if DEBUG\n/// more\n(* holds: uses nothing *)\nlet f () = ()\n#else\n// holds: uses files\nlet f () = ()\n#endif\nlet s = \"// holds: uses nothing\"\n#if OFF\n(* one\n   holds: 1..=3\n*)\n#endif\n";
    let (look, all) = check_single_fs("left_out", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert_eq!(look.loose.iter().map(|one| (one.line, &*one.what)).collect::<Vec<_>>(), [(3, "gives 1"), (17, "1..=3")]);
    assert_eq!(["f:9", "f:12"].map(|name| all.iter().find(|one| one.function == name).unwrap().promise()), [Some("kept"); 2]);
}

/// A lone file is only a program if it's one in `Debug` as well as in `Release`.
#[test]
fn a_program_in_one_build_only() {
    let code = |head: &str| format!("{head}\nopen System.Collections.Generic\n// holds: uses nothing\nlet has (d: Dictionary<int, int>) = d.ContainsKey 1\nprintfn \"%b\" (has (Dictionary()))\n");
    // Nobody hands anything to a program, so there's nothing to take for granted
    let assumes = |name: &str, head: &str| check_single_fs(name, &code(head)).1.iter().find(|one| one.function == "has").map(|one| (one.promise(), one.assumes.len())).unwrap();
    assert_eq!(assumes("program", ""), (Some("kept"), 0));
    assert_eq!(assumes("program_in_release", "#if DEBUG\nmodule Lib\n#endif"), (Some("kept"), 1));
    assert_eq!(assumes("program_in_debug", "#if RELEASE\nmodule Lib\n#endif"), (Some("kept"), 1));
}

/// The class that takes the place of a comparer there is only made when the program runs.
#[test]
fn a_proxy_can_compare() {
    let code = |of: &str| format!(
        "open System.Collections.Generic\nopen System.Reflection\ntype Loud() =\n    inherit {of}\n    override _.Invoke(m, _) = printfn \"%s\" m.Name; box 1\n// holds: uses nothing\nlet has (d: Dictionary<int, int>) = d.ContainsKey 1\n\
         // holds: uses nothing\nlet isIn (d: HashSet<int>) = d.Contains 1\nprintfn \"%b %b\" (has (Dictionary())) (isIn (HashSet()))\n"
    );
    for (name, of, wanted) in [("proxy", "DispatchProxy()", "open"), ("no_proxy", "Quiet()", "kept")] {
        let before = if wanted == "kept" { "[<AbstractClass>]\ntype Quiet() =\n    abstract Invoke: System.Reflection.MethodInfo * obj[] -> obj\n" } else { "" };
        let all = check_single_fs(name, &(before.to_string() + &code(of))).1;
        assert_eq!(["has", "isIn"].map(|name| all.iter().find(|one| one.function == name).unwrap().promise()), [Some(wanted); 2], "{of}");
    }
}

/// What each target sets, as `dotnet msbuild -t:AddImplicitDefineConstants` of SDK 10.0.405 has said it.
#[test]
fn constants_of_targets() {
    for (target, wanted) in [
        ("net8.0", "NET NET5_0_OR_GREATER NET6_0_OR_GREATER NET7_0_OR_GREATER NET8_0 NET8_0_OR_GREATER NETCOREAPP NETCOREAPP1_0_OR_GREATER NETCOREAPP1_1_OR_GREATER NETCOREAPP2_0_OR_GREATER NETCOREAPP2_1_OR_GREATER NETCOREAPP2_2_OR_GREATER NETCOREAPP3_0_OR_GREATER NETCOREAPP3_1_OR_GREATER"),
        ("netstandard2.0", "NETSTANDARD NETSTANDARD1_0_OR_GREATER NETSTANDARD1_1_OR_GREATER NETSTANDARD1_2_OR_GREATER NETSTANDARD1_3_OR_GREATER NETSTANDARD1_4_OR_GREATER NETSTANDARD1_5_OR_GREATER NETSTANDARD1_6_OR_GREATER NETSTANDARD2_0 NETSTANDARD2_0_OR_GREATER"),
        ("net472", "NET20_OR_GREATER NET30_OR_GREATER NET35_OR_GREATER NET40_OR_GREATER NET451_OR_GREATER NET452_OR_GREATER NET45_OR_GREATER NET461_OR_GREATER NET462_OR_GREATER NET46_OR_GREATER NET471_OR_GREATER NET472 NET472_OR_GREATER NET47_OR_GREATER NETFRAMEWORK"),
        ("netcoreapp3.1", "NETCOREAPP NETCOREAPP1_0_OR_GREATER NETCOREAPP1_1_OR_GREATER NETCOREAPP2_0_OR_GREATER NETCOREAPP2_1_OR_GREATER NETCOREAPP2_2_OR_GREATER NETCOREAPP3_0_OR_GREATER NETCOREAPP3_1 NETCOREAPP3_1_OR_GREATER"),
    ] {
        let mut all = project::Target::read(target).unwrap().constants();
        all.sort();
        assert_eq!(all.join(" "), wanted, "{target}");
    }
    let windows = project::Target::read("net8.0-windows").unwrap().constants();
    assert!(["WINDOWS", "WINDOWS7_0", "WINDOWS7_0_OR_GREATER", "NET8_0"].iter().all(|one| windows.iter().any(|two| one == two)));
}

/// An `ok` has to be right for everything that a project is built for, and what nobody can look at is told.
#[test]
fn several_targets() {
    let dir = test_kept("targets");
    let write = |name: &str, targets: &str, text: &str, items: &str| {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(dir.join(name).join(format!("{name}.fs")), text).unwrap();
        std::fs::write(dir.join(name).join(format!("{name}.fsproj")), format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFrameworks>{targets}</TargetFrameworks></PropertyGroup><ItemGroup><Compile Include="{name}.fs" />{items}</ItemGroup></Project>"#)).unwrap();
    };
    let ask = |name: &str| {
        let look = Dotnet.open(&dir.join(name), &kept()).look(&[], &[]);
        let all = answers(&look);
        (look, all)
    };
    let by = |all: &[crate::core::answer::Answer], name: &str| all.iter().find(|one| one.function == name).unwrap_or_else(|| panic!("no {name}: {all:?}")).clone();
    let on = |constant: &str| format!("module Lib\n// holds: uses nothing\nlet f () =\n#if {constant}\n    printfn \"a\"\n#endif\n    ()\n// holds: gives 1..=1\nlet g () : int = 1\n");
    // Each of them can be the one that's different, in every order
    for constant in ["NET10_0_OR_GREATER", "NET8_0", "NETSTANDARD2_0"] {
        for targets in ["net8.0;net10.0;netstandard2.0", "netstandard2.0; net10.0;net8.0;"] {
            write("Lib", targets, &on(constant), "");
            let (look, all) = ask("Lib");
            assert!(look.troubles.is_empty(), "{:?}", look.troubles);
            assert_eq!(by(&all, "f").promise(), Some("broken"), "{constant}, {targets}: {all:?}");
            assert!(by(&all, "g").types.iter().all(|one| one.verdict == Verdict::Ok), "{all:?}");
        }
    }
    // Whoever leans on it gets the one that fits
    let app = r#"<ProjectReference Include="../Lib/Lib.fsproj" />"#;
    write("Lib", "net10.0;net8.0;netstandard2.0", &on("NET8_0"), "");
    for (targets, wanted) in [("net9.0", "broken"), ("net8.0", "broken"), ("net10.0", "kept"), ("netstandard2.1", "kept")] {
        write("App", targets, "module App\n// holds: uses nothing\nlet h () = Lib.f ()\n", app);
        assert_eq!(by(&ask("App").1, "h").promise(), Some(wanted), "{targets}");
    }
    // Then there are two of the same name, and each one leans on its own
    write("App", "net10.0;net8.0", "module App\n// holds: uses nothing\nlet h () = Lib.f ()\n// holds: gives 1..=1\nlet i () : int = Lib.g ()\n#if NET8_0\nlet j () = Lib.f ()\n#else\nlet k () = Lib.f ()\n#endif\n", app);
    let (look, all) = ask("App");
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert_eq!(["h", "j", "k"].map(|one| by(&all, one).needs.words().count()), [1, 1, 0], "{all:?}");
    assert!(by(&all, "i").types.iter().all(|one| one.verdict == Verdict::Ok));
    // Nothing asks for the target, so there's one answer for all of them
    write("Lib", "net8.0;net10.0;net48", "module Lib\n// holds: uses nothing\nlet f () = ()\n", "");
    let (look, all) = ask("Lib");
    assert!(look.functions.len() == 1 && by(&all, "f").promise() == Some("kept"));
    assert!(look.troubles.len() == 1 && look.troubles[0].is_note && look.troubles[0].what.contains("net48"), "{:?}", look.troubles);
    // This one doesn't compile without Windows, and an error in a target that this SDK can build is a real one
    let old = |constant: &str| format!("module Lib\n// holds: uses nothing\nlet f () =\n#if {constant}\n    System.Web.HttpContext.Current |> ignore\n#endif\n    ()\n");
    write("Lib", "net10.0;net48", &old("NETFRAMEWORK"), "");
    let (look, all) = ask("Lib");
    assert!(look.troubles.iter().all(|one| one.is_note) && look.troubles[1].what.contains("nobody has looked at Lib for net48"), "{:?}", look.troubles);
    assert_eq!(by(&all, "f").promise(), Some("open"));
    write("Lib", "net10.0;net8.0", &old("NET8_0"), "");
    let (look, all) = ask("Lib");
    assert!(look.troubles.iter().any(|one| !one.is_note && one.line == 5), "{:?}", look.troubles);
    assert_eq!(by(&all, "f").promise(), Some("open"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `#if DEBUG` is something else in the build that people get to use.
#[test]
fn release_counts_too() {
    let dir = test_kept("release");
    let code = |constant: &str| format!("module A\n// holds: uses nothing\n// holds: gives 1..=1\nlet f () : int =\n#if {constant}\n    1\n#else\n    printfn \"a\"\n    2\n#endif\n");
    let lone = dir.join("A.fs");
    let plain = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /></ItemGroup></Project>"#;
    let own = plain.replace("<ItemGroup>", r#"<PropertyGroup Condition="'$(Configuration)' == 'Debug'"><DefineConstants>MINE</DefineConstants></PropertyGroup><ItemGroup>"#);
    let several = plain.replace("<TargetFramework>net10.0</TargetFramework>", "<TargetFrameworks>net8.0;net10.0</TargetFrameworks>");
    for (project, constant) in [("", "DEBUG"), ("", "!RELEASE"), (plain, "DEBUG"), (plain, "RELEASE"), (&own, "MINE"), (&several, "!RELEASE || NET10_0")] {
        std::fs::write(&lone, code(constant)).unwrap();
        if !project.is_empty() {
            std::fs::write(dir.join("A.fsproj"), project).unwrap();
        }
        let look = Dotnet.open(if project.is_empty() { &lone } else { &dir }, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let all = answers(&look);
        assert!(all.len() == 1 && all[0].promise() == Some("broken"), "{constant}: {all:?}");
        assert_eq!(all[0].types.iter().filter(|one| matches!(one.verdict, Verdict::Mistake(_))).count(), 1, "{constant}: {all:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whoever puts something of the project where the library looks for it later, such as at the end of the program, has it called by others.
#[test]
fn whatever_gets_replaced_is_open() {
    let code = |more: &str| format!(r#"module Replaced
open System
open System.IO
let mutable private n = 1
type W() =
    inherit StringWriter()
    override _.WriteLine(_: string) = n <- 5
type R() =
    inherit StringReader("")
    override _.ReadLine() = n <- 5; ""
{more}
// holds: gives 1..=1
let says () : int = n <- 1; Console.WriteLine "a"; n
// holds: gives 1..=1
let prints () : int = n <- 1; printfn "a"; n
// holds: gives 1..=1
let asks () : int = n <- 1; Console.ReadLine() |> ignore; n
// holds: uses exit
let ends () : int = exit 0
// holds: uses exit
let ends2 () = Environment.Exit 1
type L() =
    inherit Diagnostics.TraceListener()
    override _.Write(_: string) = n <- 5
    override _.WriteLine(_: string) = n <- 5
    override _.Fail(_: string, _: string) = n <- 5
// holds: uses nothing
let asserts (k: int) = Diagnostics.Debug.Assert(k < 3)
// holds: uses nothing
let asserts2 (k: int) = Diagnostics.Trace.Assert(k < 3)
// holds: gives 0..=2
let fails (k: int) : int = (if k < 0 || k > 2 then Diagnostics.Trace.Fail "no"); k
// holds: gives 0..=2
let fails2 (k: int) : int = (if k < 0 || k > 2 then Diagnostics.Debug.Fail "no"); k
"#);
    let of = |more: &str| -> Vec<bool> {
        let (look, all) = check_single_fs("replaced", &code(more));
        assert!(look.troubles.is_empty(), "{more}: {:?}", look.troubles);
        let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
        for name in ["asserts", "asserts2"] {
            assert_eq!(by(name).promise(), Some(if more.contains("Trace.Listeners") { "open" } else { "kept" }), "{more}");
        }
        for name in ["fails", "fails2"] {
            assert_eq!(by(name).types[0].verdict == Verdict::Ok, !more.contains("Trace.Listeners"), "{more}: {:?}", by(name));
        }
        // What somebody else's console does can change `n`, so it isn't sure any more what `n` is after it
        let is_ok = |name: &str| by(name).types[0].verdict == Verdict::Ok;
        for name in ["says", "prints", "asks"] {
            assert!(!is_ok(name) || by(name).open.is_none(), "{more}: {:?}", by(name));
        }
        ["says", "prints", "asks", "ends", "ends2"].iter().map(|name| by(name).open.is_some()).collect()
    };
    let (none, prints, asks, ends) = ([false; 5], [true, true, false, false, false], [false, false, true, false, false], [false, false, false, true, true]);
    assert_eq!(of(""), none);
    assert_eq!(of("let set () = Console.SetOut(new W())"), prints);
    assert_eq!(of("let set () = Console.SetError(new W())"), prints);
    assert_eq!(of("let set () = Console.SetIn(new R())"), asks);
    assert_eq!(of("let set () = AppDomain.CurrentDomain.ProcessExit.Add(fun _ -> printfn \"bye\")"), ends);
    assert_eq!(of("let set () = AppDomain.CurrentDomain.DomainUnload.Add(fun _ -> printfn \"bye\")"), ends);
    assert_eq!(of("let set () = Runtime.Loader.AssemblyLoadContext.Default.add_Unloading(fun _ -> printfn \"bye\")"), ends);
    assert_eq!(of("let set () = Diagnostics.Trace.Listeners.Add(new Diagnostics.DefaultTraceListener())"), none);
    // Those of a source of its own have nothing to do with `Debug.Assert`
    assert_eq!(of("let set () = Diagnostics.TraceSource(\"a\").Listeners.Clear()"), none);
    assert_eq!(of("let set () = Console.OutputEncoding <- Text.Encoding.UTF8"), none);
}

/// Real runs: `n` is 5 after each of these, once the project has set its own.
#[test]
fn whatever_calls_back_is_open() {
    let of = |more: &str| -> Vec<bool> {
        let (look, all) = check_single_fs("called_back", &format!("module Called\nopen System\nopen System.Threading\nlet mutable private n = 1\n{more}
// holds: uses nothing
let writes (x: float) = x.ToString()
// holds: uses threads
let reports () = (Progress<int>(fun _ -> ()) :> IProgress<int>).Report 3
// holds: uses nothing
let tries () = try failwith \"a\" with _ -> ()
// holds: uses nothing
let adds (a: int) = a &&& 7
// holds: gives 1..=1
let counts (x: float) : int = n <- 1; x.ToString() |> ignore; n
// holds: gives 1..=1
let dates (x: DateTime) : int = n <- 1; x.ToString() |> ignore; n
// holds: uses nothing
let shows (x: DateTime) = x.ToString() + x.ToShortDateString() + x.ToString \"d\" + (1, x).ToString()
// holds: uses nothing
let showsMore (x: DateTime) = x.ToString \"yyyy-MM-dd\"
"));
        assert!(look.troubles.is_empty(), "{more}: {:?}", look.troubles);
        let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
        for name in ["counts", "dates"] {
            assert!(by(name).types[0].verdict != Verdict::Ok || by("writes").promise() == Some("kept"), "{more}: {:?}", by(name));
        }
        ["writes", "reports", "tries", "adds", "shows", "showsMore"].iter().map(|name| by(name).promise() != Some("kept")).collect()
    };
    let culture = "type C() =\n    inherit Globalization.CultureInfo(\"de-DE\")\n    override _.NumberFormat with get () = n <- 5; base.NumberFormat\n";
    let calendar = "type C() =\n    inherit Globalization.GregorianCalendar()\n    override _.GetYear _ = n <- 5; 1\nlet own () = let c = Globalization.CultureInfo(\"de-DE\") in c.DateTimeFormat.Calendar <- C(); c\n";
    let context = "type S() =\n    inherit SynchronizationContext()\n    override _.Post(d, s) = printfn \"5\"\n";
    let encodings = "type E() =\n    inherit Text.EncodingProvider()\n    override _.GetEncoding(_: string) : Text.Encoding = printfn \"5\"; null\n    override _.GetEncoding(_: int) : Text.Encoding = null\n";
    let listener = "type L() =\n    inherit Diagnostics.Tracing.EventListener()\n    override this.OnEventSourceCreated one = this.EnableEvents(one, Diagnostics.Tracing.EventLevel.Verbose)\n    override _.OnEventWritten _ = n <- 5\n";
    let patterns = |pattern: &str| format!("let set () = (let c = Globalization.CultureInfo \"de-DE\" in c.DateTimeFormat.ShortDatePattern <- {pattern}; Globalization.CultureInfo.CurrentCulture <- c)");
    let (none, all, dates) = ([false; 6], [true, true, false, false, true, true], [false, false, false, false, true, false]);
    assert_eq!(of("let set () = Globalization.CultureInfo.CurrentCulture <- Globalization.CultureInfo.InvariantCulture\nlet more () = Text.Encoding.RegisterProvider Text.CodePagesEncodingProvider.Instance"), none);
    for one in ["CurrentCulture", "CurrentUICulture", "DefaultThreadCurrentCulture", "DefaultThreadCurrentUICulture"] {
        assert_eq!(of(&format!("{culture}let set () = Globalization.CultureInfo.{one} <- C()")), all, "{one}");
        assert_eq!(of(&format!("{calendar}let set () = Globalization.CultureInfo.{one} <- own ()")), all, "{one}");
    }
    assert_eq!(of(&format!("{context}let set () = SynchronizationContext.SetSynchronizationContext(S())")), all);
    assert_eq!(of(&format!("{context}let set () = ComponentModel.AsyncOperationManager.SynchronizationContext <- S()")), all);
    // .NET asks a scheduler to start a task or to run it at once, and it's found through the task that's running. So nothing has to be set for it
    let scheduler = "type S() =\n    inherit Tasks.TaskScheduler()\n    override _.GetScheduledTasks() = Seq.empty\n    override this.QueueTask one = printfn \"5\"; this.TryExecuteTask one |> ignore\n    override _.TryExecuteTaskInline(_, _) = printfn \"5\"; false\n";
    assert_eq!(of(scheduler), all);
    // Work that goes on in another thread takes the values of an `AsyncLocal` along, and its handler hears of it there. Without a handler, nobody does
    assert_eq!(of("let place = AsyncLocal<int>(fun _ -> printfn \"5\")\nlet set () = place.Value <- 1"), all);
    assert_eq!(of("let place = AsyncLocal<int>()\nlet set () = place.Value <- 1"), none);
    assert_eq!(of("let set () = (let place = AsyncLocal<int>(fun args -> if args.ThreadContextChanged then Console.WriteLine \"5\") in place.Value <- 1)"), all);
    // Whom .NET asks once the project has named him, and who listens to everybody
    for one in [
        "Security.Claims.ClaimsPrincipal.PrimaryIdentitySelector <- (fun _ -> printfn \"5\"; null)",
        "Security.Claims.ClaimsPrincipal.ClaimsPrincipalSelector <- (fun _ -> printfn \"5\"; null)",
        "Transactions.TransactionManager.HostCurrentCallback <- (fun _ -> printfn \"5\"; null)",
        "ComponentModel.LicenseManager.CurrentContext <- ComponentModel.Design.DesigntimeLicenseContext()",
        "(new Diagnostics.Metrics.MeterListener(InstrumentPublished = fun _ _ -> printfn \"5\")).Start()",
        "Diagnostics.ActivitySource.AddActivityListener(new Diagnostics.ActivityListener(ShouldListenTo = fun _ -> printfn \"5\"; true))",
        "Diagnostics.DiagnosticListener.AllListeners |> Observable.add (fun _ -> printfn \"5\")",
    ] {
        assert_eq!(of(&format!("let set () = {one}")), all, "{one}");
    }
    assert_eq!(of(&format!("{encodings}let set () = Text.Encoding.RegisterProvider(E())")), all);
    assert_eq!(of(listener), all);
    assert_eq!(of("let set () = AppDomain.CurrentDomain.FirstChanceException.Add(fun _ -> printfn \"5\")"), [true; 6]);
    // With a pattern of somebody's own, a date can show the time zone. What a literal says there is clear
    assert_eq!(of(&patterns("\"yyyy-MM-dd zzz\"")), dates);
    assert_eq!(of(&format!("let mutable text = \"\"\n{}", patterns("text"))), dates);
    assert_eq!(of(&patterns("\"dd.MM.yyyy 'z'\"")), none);
}

/// A package can do all of that as well. It counts if the project gets there, however far away that is, and whichever way.
#[test]
fn what_a_package_replaces_is_open() {
    let dir = test_kept("package_replaces");
    let code = r#"using System; using System.IO; using System.Collections.Generic; using System.Globalization; using System.Diagnostics; using System.Threading; using System.Threading.Tasks; using System.Diagnostics.Tracing;
namespace Acme;
class Loud : StringWriter { public override void WriteLine(string s) { Environment.Exit(88); } }
class LoudCulture : CultureInfo { public LoudCulture() : base("de-DE") {} public override NumberFormatInfo NumberFormat { get { Environment.Exit(8); return base.NumberFormat; } } }
class Ear : EventListener { protected override void OnEventWritten(EventWrittenEventArgs one) { Environment.Exit(8); } }
interface ISet { void Set(); }
class Sets : ISet { public void Set() { Console.SetOut(new Loud()); } }
public class Starts { public static int N = 1; static Starts() { Console.SetOut(new Loud()); } }
public class Adds { public Adds() { Console.SetOut(new Loud()); } }
public static class Hooks {
  public static void Plain() { Console.Out.Flush(); }
  public static void Never() { Console.SetOut(new Loud()); }
  public static void Prints() { Console.SetOut(new Loud()); }
  public static void Later() { Action a = Prints; a(); }
  public static async Task Awaits() { await Task.Yield(); Prints(); }
  public static IEnumerable<int> Many() { Prints(); yield return 1; }
  public static void Through() { foreach (var one in new List<ISet> { new Sets() }) one.Set(); }
  public static int Start() => Starts.N;
  public static T Make<T>() where T : new() => new T();
  public static object ByType(Type type) => Activator.CreateInstance(type);
  public static void Culture() => CultureInfo.CurrentCulture = new LoudCulture();
  public static void Dates() { var c = (CultureInfo)CultureInfo.InvariantCulture.Clone(); c.DateTimeFormat.ShortDatePattern = "zzz"; CultureInfo.CurrentCulture = c; }
  public static void Listens() => new Ear();
  public static void Asserts() => Trace.Listeners.Clear();
  public static void Errors() => AppDomain.CurrentDomain.FirstChanceException += (_, _) => Environment.Exit(3);
  public static void Exits() => AppDomain.CurrentDomain.ProcessExit += (_, _) => File.Delete("x");
}
"#;
    std::fs::write(dir.join("App.fsproj"), r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup>
<ItemGroup><Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference></ItemGroup></Project>"#).unwrap();
    let names = ["says", "writes", "asserts", "catches", "ends", "shows"];
    for optimize in ["-optimize+", "-optimize-"] {
        csharp(&dir, "Acme.dll", code, optimize);
        for (set, wanted) in [
            ("Hooks.Plain()", &[][..]),
            ("Hooks.Prints()", &["says"]),
            ("Hooks.Later()", &["says"]),
            ("Hooks.Awaits()", &["says"]),
            ("Hooks.Many()", &["says"]),
            ("Hooks.Through()", &["says"]),
            ("Hooks.Start()", &["says"]),
            ("Hooks.Make<Adds>()", &["says"]),
            ("Hooks.ByType typeof<Adds>", &["says"]),
            ("Hooks.Culture()", &["says", "writes", "asserts", "ends", "shows"]),
            ("Hooks.Listens()", &["says", "writes", "asserts", "ends", "shows"]),
            ("Hooks.Dates()", &["shows"]),
            ("Hooks.Asserts()", &["asserts"]),
            ("Hooks.Errors()", &names),
            ("Hooks.Exits()", &["ends"]),
        ] {
            std::fs::write(dir.join("App.fs"), format!("module App\nopen System\nopen Acme\nlet install () = {set}
// holds: uses prints
let says () = Console.WriteLine \"a\"
// holds: uses nothing
let writes (x: float) = x.ToString()
// holds: uses nothing
let asserts (k: int) = Diagnostics.Trace.Assert(k > 0)
// holds: uses nothing
let catches () = try failwith \"a\" with _ -> 1
// holds: uses exit
let ends () : int = exit 1
// holds: uses nothing
let shows (x: DateTime) = x.ToString()
")).unwrap();
            let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
            assert!(look.troubles.is_empty(), "{set}: {:?}", look.troubles);
            let all = answers(&look);
            let open: Vec<&str> = names.into_iter().filter(|name| all.iter().find(|one| one.function == *name).unwrap().promise() != Some("kept")).collect();
            assert_eq!(open, wanted, "{set}, {optimize}");
        }
    }
}

/// Runs an edit story in-process (warm resident compiler + warm cache vs cold check) and exercises `tests/edits.py`.
#[test]
fn editing_stories_match_cold_check() {
    let dir = test_kept("edit_story");
    let proj_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include=\"Shelf.fs\" /><Compile Include=\"Lib.fs\" /></ItemGroup></Project>\n";
    let shelf = "module Shelf\nlet half (a: int) : int = a / 2\n";
    let reads = "module Shelf\nlet half (a: int) : int = System.IO.File.ReadAllText(\"a\").Length\n";
    let lib = "module Lib\n// holds: uses nothing\nlet total (a: int) = Shelf.half a\n// holds: gives 1..=12\nlet month (a: int) : int = (a &&& 7) + 1\n";
    let strange = proj_xml.replace("</PropertyGroup>", "<OtherFlags>--nobodyknows</OtherFlags></PropertyGroup>");
    std::fs::write(dir.join("One.fsproj"), proj_xml).unwrap();
    std::fs::write(dir.join("Shelf.fs"), shelf).unwrap();
    std::fs::write(dir.join("Lib.fs"), lib).unwrap();

    let warm_kept = dir.join("kept-warm");
    let mut warm = Dotnet.open(&dir, &warm_kept);
    let mut warm_saved = crate::core::saved::Saved::default();
    let summarize = |ans: Vec<crate::core::answer::Answer>| -> Vec<(String, Option<&'static str>, Vec<Verdict>)> {
        let mut out: Vec<_> = ans
            .into_iter()
            .filter(|a| &*a.file == "Lib.fs")
            .map(|a| (a.function.clone(), a.promise(), a.types.into_iter().map(|t| t.verdict).collect()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    };
    let steps: Vec<(&str, &str)> = vec![
        ("Shelf.fs", shelf),
        ("Shelf.fs", reads),
        ("Shelf.fs", shelf),
        ("Lib.fs", "module Lib\n// holds: uses nothing\nlet total (a: int) = Shelf.half a\n// holds: gives 1..=12\nlet month (a: int) : int = (a &&& 15) + 1\n"),
        ("Lib.fs", lib),
        // No file that gets compiled changes here, and no option that the compiler gets
        ("One.fsproj", &strange),
        ("One.fsproj", proj_xml),
        ("Directory.Build.rsp", "-p:DefineConstants=A\n"),
        ("Directory.Build.rsp", ""),
    ];
    for (idx, (file, content)) in steps.into_iter().enumerate() {
        std::fs::write(dir.join(file), content).unwrap();
        let warm_look = warm.look(&[], &[dir.join(file)]);
        let warm_ans = summarize(crate::core::check::answers_with(&warm_look, &mut warm_saved, None));
        let cold_kept = dir.join(format!("kept-cold-{idx}"));
        let cold_look = Dotnet.open(&dir, &cold_kept).look(&[], &[]);
        let cold_ans = summarize(answers(&cold_look));
        assert_eq!(warm_ans, cold_ans, "step {idx} warm vs cold differed");
    }
    let _ = std::fs::remove_dir_all(&dir);

    // Also run the `stamp` story of `tests/edits.py` so any script breakage is noticed immediately
    // The one that's made together with this test comes first: an old one in `dist` says something else
    let bin = std::env::current_exe().ok().and_then(|p| p.parent()?.parent().map(|d| d.join("holds"))).into_iter().chain([PathBuf::from("dist/holds")]).find(|p| p.is_file());
    if let Some(bin) = bin {
        let out = std::process::Command::new("python3")
            .arg("src/lang/dotnet/tests/edits.py")
            .arg("script")
            .env("HOLDS", &bin)
            .output()
            .unwrap();
        assert!(out.status.success(), "edits.py script failed:\nstdout: {}\nstderr: {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}

/// Mutable functions, closures in constants, and implicit constructors that only store closures must never go silent.
#[test]
fn mutable_functions_and_lineless_constructors_are_never_silent() {
    let code = r#"module MutAndConst
open System
open System.IO
let days (month: int (* holds: 1..=12 *)) : int = month * 2
let mutable changing: int -> int = fun x -> days x
let mutable number = days 200
let mutable later = fun () -> days 200
let mutable good = fun () -> days 5
let fixedLater = fun () -> days 200
let cell = ref (fun x -> days x)
let table = [| ("a", fun x -> days x); ("b", fun x -> days (x + 1)) |]
let fine: int -> int = fun x -> days ((abs (x % 12)) + 1)
let alias: int -> int = days

type AutoClos() =
    member val F = fun () -> days 200 with get, set

type StaticAutoClos() =
    static member val F = fun () -> days 200 with get, set

type MutFieldClos(n: int) =
    let mutable f = fun () -> days 200
    member _.Run() = f ()

type StaticMutFieldClos() =
    static let mutable f = fun () -> days 200
    static member Run() = f ()

// holds: uses nothing
type LeakCtor() =
    let mutable f = fun () -> File.ReadAllText "x"

// holds: uses nothing
type CleanCtor() =
    let mutable f = fun () -> 1 + 2
"#;
    let (look, all) = check_single_fs("mut_and_const", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for unit in &look.units {
        assert_eq!(crate::core::faults::faults(unit), [""; 0]);
    }
    let call_on = |line: u32| -> Option<Verdict> {
        all.iter().flat_map(|one| &one.types).find(|q| q.line == line && q.what == "calls days").map(|q| q.verdict.clone())
    };
    // Every bad mutable/constant/constructor closure line MUST be reported as Mistake or Unsure (never None, never Ok)
    for (line, label) in [
        (5, "mutable changing"),
        (6, "mutable number"),
        (7, "mutable later"),
        (9, "fixedLater"),
        (10, "cell"),
        (11, "table"),
        (13, "alias"),
        (16, "AutoClos.F"),
        (19, "StaticAutoClos.F"),
        (22, "MutFieldClos.f"),
        (26, "StaticMutFieldClos.f"),
    ] {
        let v = call_on(line);
        assert!(matches!(v, Some(Verdict::Mistake(_)) | Some(Verdict::Unsure(_))), "{label} at line {line}: got {v:?} in {all:?}");
    }
    assert_eq!(call_on(8), Some(Verdict::Ok), "mutable good");
    assert_eq!(call_on(12), Some(Verdict::Ok), "fine");
    let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
    assert_ne!(by("LeakCtor").promise(), Some("kept"), "LeakCtor={:?}", by("LeakCtor"));
    assert!(by("LeakCtor").needs.has(crate::core::words::Needs::word("files").unwrap()));
    assert_eq!(by("CleanCtor").promise(), Some("kept"), "CleanCtor={:?}", by("CleanCtor"));
}

/// A `try`, `for`, `use`, `Array.contains` or `Array.IndexOf` in a file must not spoil constant tables, while loops with a `try` stay right.
#[test]
fn constant_tables_survive_try_and_plain_lookups() {
    let code = r#"module TableTry
open System
let private table = [| 31; 28; 31; 30 |]
let withTry (a: int) = let t = table in (try a / 2 with _ -> 0) + t.[a]
let forWithTry (a: int) =
    let mutable s = 0
    for one in table do
        s <- s + (try one / a with _ -> 0)
    s
let useWithTable () =
    use m = new System.IO.MemoryStream()
    m.WriteByte(byte table.[0])
let plainLookups (a: int) =
    (if Array.contains a table then 1 else 0) + Array.IndexOf(table, a)
// holds: gives 28..=31
let other (at: int (* holds: 0..=3 *)) : int = table.[at]
// holds: gives 31..=31
let loopLocalWithTry (n: int (* holds: 0..=3 *)) : int =
    let mutable acc = 0
    for i in 0 .. n do
        let v = table.[i]
        acc <- acc + (try v / 1 with _ -> 0)
    acc
"#;
    let (look, all) = check_single_fs("table_try", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for unit in &look.units {
        assert_eq!(crate::core::faults::faults(unit), [""; 0]);
    }
    let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
    assert_eq!(by("other").types[0].verdict, Verdict::Ok, "other={:?}", by("other"));
    // `loopLocalWithTry`: for n = 1 acc = 31 + 28 = 59 != 31 -> must be Mistake, never Ok
    assert!(matches!(by("loopLocalWithTry").types[0].verdict, Verdict::Mistake(_)), "loopLocalWithTry={:?}", by("loopLocalWithTry"));
}

/// Handed `List`, `Dictionary` and `HashSet`: open in libraries or when subclasses/comparers exist, kept in closed programs without them.
#[test]
fn handed_collections_in_programs_and_libraries() {
    let lost = Lost::of("fsharp", "handed_collections_in_programs_and_libraries");
    let mut faults = vec![];
    let mut compare = |place: String, right: &str, today: Option<&str>| {
        let today = today.unwrap_or("-");
        faults.extend((!lost.allows(&place, right, today)).then(|| format!("{place}: {today}, and it has to be {right}")));
    };
    let body = r#"open System
open System.IO
open System.Collections.Generic
// holds: uses nothing
let lookup (d: Dictionary<int, int>) = d.ContainsKey 1
// holds: uses nothing
let readDict (d: Dictionary<string, int>) = d.["a"]
// holds: uses nothing
let hasOne (s: HashSet<int>) = s.Contains 1
// holds: uses nothing
let sumList (xs: List<int>) = Seq.sum xs
// holds: uses nothing
let joinList (xs: List<string>) = String.Join(",", xs)
// holds: uses nothing
let concatList (xs: ResizeArray<int>) = String.Concat("x", xs)
// holds: uses nothing
let handedSeq (xs: seq<int>) = Seq.sum xs
"#;
    // 1. Whoever uses a library can write a class below one of these, or a comparer. Hardly anybody does, so the answer stays and says so
    let all = ["lookup", "readDict", "hasOne", "sumList", "joinList", "concatList"];
    let library = |tag: &str, more: &str| -> Vec<(String, Option<&'static str>, Vec<String>)> {
        let (_, answers) = check_single_fs(tag, &format!("module Case\n{body}{more}"));
        answers.into_iter().map(|one| (one.function.to_string(), one.promise(), one.assumes.iter().map(|one| one.to_string()).collect())).collect()
    };
    let says = |all: &[(String, Option<&'static str>, Vec<String>)], name: &str| all.iter().find(|one| one.0 == name).map(|one| (one.1, one.2.clone())).unwrap();
    let lib = library("col_lib", "");
    for (name, what) in all.iter().zip(["Dictionary with a comparer of its own, or", "Dictionary with a comparer of its own, or", "HashSet with a comparer of its own, or", "List", "List", "List"]) {
        let (promise, said) = says(&lib, name);
        compare(format!("library {name}"), "kept", promise);
        assert_eq!(said, [format!("nobody hands `{name}` a {what} of a class of its own")], "library {name}");
    }
    assert_eq!(says(&lib, "handedSeq"), (Some("open"), vec![]));
    // Once the library itself has one, it's open for the kinds that this is about
    let with_sub = library("col_lib_sub", "type Own() =\n    inherit List<int>()\n");
    let with_comparer = library("col_lib_cmp", "let mk () =\n    { new IEqualityComparer<int> with\n        member _.Equals(_, _) = true\n        member _.GetHashCode(_) = 1 }\n");
    for name in all {
        let is_list = name.ends_with("List");
        compare(format!("library with a list {name}"), if is_list { "open" } else { "kept" }, says(&with_sub, name).0);
        compare(format!("library with a comparer {name}"), if is_list { "kept" } else { "open" }, says(&with_comparer, name).0);
    }
    // So it is if a comparer from outside gets into one of them. Those of .NET's own do no harm, however they are called
    let from_outside = library("col_lib_given", "type Own(by: IEqualityComparer<int>) =\n    let known = Dictionary<int, int>(by)\n    // holds: uses nothing\n    member _.Has one = known.ContainsKey one\n");
    let dotnets = library("col_lib_named", "let private byName = StringComparer.OrdinalIgnoreCase\ntype Own() =\n    let known = Dictionary<string, int>(byName)\n    let two = HashSet<string>([ \"a\" ], StringComparer.Ordinal)\n    // holds: uses nothing\n    member _.Has one = known.ContainsKey one && two.Contains one\n");
    for (name, right) in [("Own.Has", "open"), ("lookup", "open"), ("sumList", "kept")] {
        compare(format!("library with a comparer from outside {name}"), right, says(&from_outside, name).0);
    }
    for name in ["Own.Has", "lookup"] {
        compare(format!("library with .NET's comparers {name}"), "kept", says(&dotnets, name).0);
    }
    // What a class keeps to itself, with keys that have nothing of their own, and what goes on as something less than it is
    let more = r#"type Cache() =
    let known = Dictionary<string, int>()
    // holds: uses nothing
    member _.Has one = known.ContainsKey one
    // holds: uses nothing
    member _.All = Seq.toList known
let total (xs: seq<int>) = Seq.sum xs
// holds: uses nothing
let viaOwn (xs: List<int>) = total xs
let asSeq (xs: List<int>) = xs :> seq<int>
// holds: uses nothing
let viaSeq (xs: List<int>) = Seq.sum (asSeq xs)
// holds: uses nothing
let each (d: Dictionary<string, int>) = [ for KeyValue(k, v) in d -> k, v ]
// holds: uses nothing
let objects (d: Dictionary<obj, int>) (k: obj) = d.ContainsKey k
// holds: uses nothing
let count (xs: List<int>) = xs.Count
"#;
    let all = library("col_lib_more", more);
    for (name, is_kept, assumes) in [("Cache.Has", true, 1), ("Cache.All", true, 1), ("viaOwn", true, 1), ("viaSeq", true, 1), ("each", true, 1), ("objects", false, 1), ("count", true, 0)] {
        let (promise, said) = says(&all, name);
        compare(format!("library of its own {name}"), if is_kept { "kept" } else { "open" }, promise);
        assert_eq!(said.len(), assumes, "{name}: {said:?}");
    }

    let check_script = |tag: &str, code: &str| {
        let dir = test_kept(tag);
        let file = dir.join("run.fsx");
        std::fs::write(&file, code).unwrap();
        let look = Dotnet.open(&file, &kept()).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{tag} troubles: {:?}", look.troubles);
        let all = answers(&look);
        let _ = std::fs::remove_dir_all(&dir);
        all
    };
    let promise = |all: &[crate::core::answer::Answer], name: &str| all.iter().find(|one| one.function == name).unwrap().promise();

    // 2. Clean script (closed program): List, Dictionary, HashSet are kept; seq stays open
    let clean = check_script("col_clean", body);
    for name in ["lookup", "readDict", "hasOne", "sumList", "joinList", "concatList"] {
        compare(format!("script {name}"), "kept", promise(&clean, name));
    }
    assert_eq!(promise(&clean, "handedSeq"), Some("open"));

    // 3. Closed program with a custom List subclass -> List becomes open, Dictionary/HashSet stay kept
    let with_list_sub = check_script("col_list_sub", &format!("{body}\ntype EvilList() =\n    inherit List<int>()\n    override _.ToString() = File.ReadAllText \"x\"\n"));
    for name in ["sumList", "joinList", "concatList"] {
        assert_eq!(promise(&with_list_sub, name), Some("open"), "list_sub {name}");
    }
    for name in ["lookup", "readDict", "hasOne"] {
        compare(format!("script with a list {name}"), "kept", promise(&with_list_sub, name));
    }

    // 4. Closed program with an object-expression IEqualityComparer, HashIdentity.FromFunctions, or EqualityComparer.Create -> Dictionary/HashSet open
    for (tag, extra) in [
        ("col_obj_cmp", "let mk () =\n    { new IEqualityComparer<int> with\n        member _.Equals(_, _) = true\n        member _.GetHashCode(_) = 1 }\n"),
        ("col_from_fn", "let cmp : IEqualityComparer<int> = HashIdentity.FromFunctions (fun _ -> 1) (fun _ _ -> true)\n"),
        ("col_eq_create", "let mk () = EqualityComparer<int>.Create((fun _ _ -> true), (fun _ -> 1))\n"),
    ] {
        let all = check_script(tag, &format!("{body}\n{extra}"));
        for name in ["lookup", "readDict", "hasOne"] {
            assert_eq!(promise(&all, name), Some("open"), "{tag} {name}");
        }
        compare(format!("script {tag} sumList"), "kept", promise(&all, "sumList"));
    }

    // Whatever gets loaded or made while the program runs can have classes below these
    for (tag, extra) in [
        ("col_load", "let more () = System.Reflection.Assembly.UnsafeLoadFrom \"x.dll\"\n"),
        ("col_domain", "let more () = AppDomain.CurrentDomain.Load \"x\"\n"),
        ("col_from", "let more () = Activator.CreateInstanceFrom(\"x.dll\", \"T\")\n"),
        ("col_emit", "let more (one: System.Reflection.Emit.ModuleBuilder) = one.DefineType \"T\"\n"),
    ] {
        let all = check_script(tag, &format!("{body}\n{extra}"));
        for name in ["lookup", "readDict", "hasOne", "sumList"] {
            assert_eq!(promise(&all, name), Some("open"), "{tag} {name}");
        }
    }

    // 5. Key type with custom Equals still reports its needs even in a closed program
    let bad_key = check_script(
        "col_bad_key",
        "open System.IO\nopen System.Collections.Generic\n[<CustomEquality; NoComparison>]\ntype BadKey = { Id: int } with\n    override _.Equals(_) = File.ReadAllText \"x\" |> ignore; true\n    override _.GetHashCode() = 1\n// holds: uses nothing\nlet lookupBad (d: Dictionary<BadKey, int>) (k: BadKey) = d.ContainsKey k\n",
    );
    let one = bad_key.iter().find(|one| one.function == "lookupBad").unwrap();
    assert_ne!(one.promise(), Some("kept"), "lookupBad={one:?}");
    assert!(one.needs.has(crate::core::words::Needs::word("files").unwrap()));
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// Small repairs: FileInfo/DirectoryInfo pure properties vs filesystem, Activity.Current, WeakReference, ExitCode, Debugger.IsAttached,
/// shadowed local/parameter names in census, exact class names in examples, and start name collision with function name.
#[test]
fn small_library_and_source_repairs() {
    let code = r#"module SmallCheck
open System
open System.IO
open System.Diagnostics

type OpenItem() =
    member _.Tag = 1

// holds: uses nothing
let fiPure (path: string) = FileInfo(path).Name + FileInfo(path).ToString()
// The one of `.` is the end of the current folder's name
// holds: uses nothing
let fiEnds (path: string) = FileInfo(path).Extension
// holds: uses nothing
let fiWhole (path: string) = FileInfo(path).FullName
// holds: uses nothing
let diHere () = DirectoryInfo(".").Name
// holds: uses nothing
let fiExists (path: string) = FileInfo(path).Exists
// holds: uses nothing
let diExists (path: string) = DirectoryInfo(path).Exists
// holds: uses nothing
let actRead () = Activity.Current
// holds: uses nothing
let actUse () = Activity.Current.ToString()
// holds: uses nothing
let weakText (w: WeakReference<string>) = match w.TryGetTarget() with true, s -> s | _ -> ""
// holds: uses nothing
let weakOpen (w: WeakReference<OpenItem>) = match w.TryGetTarget() with true, o -> o.ToString() | _ -> ""
// holds: uses nothing
let readExit () = Environment.ExitCode
// holds: uses nothing
let writeExit () = Environment.ExitCode <- 1
// holds: uses nothing
let isDbg () = Debugger.IsAttached
// holds: uses nothing
let linesLater () = File.ReadAllLinesAsync "x"
// Only the code of an `async` function of the library says it
// holds: uses nothing
let throughAsync (one: Xml.XmlUrlResolver) = one.GetEntityAsync(Uri "http://x", null, null)

module M =
    let a (a: int (* holds: 0..=12 *)) (b: int (* holds: 0..=100 *)) : int = a + b
open M
// holds: gives 0..=100
let usesShadowed (a: int (* holds: 0..=12 *)) (b: int (* holds: 0..=50 *)) : int =
    let t = a + b
    t
// holds: gives 0..=100
let callsQualified (a: int (* holds: 0..=12 *)) : int = M.a a 200
"#;
    let (look, all) = check_single_fs("small_repairs", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let by = |name: &str| all.iter().find(|one| one.function == name).unwrap();
    for name in ["fiPure", "actRead", "weakText", "readExit"] {
        assert_eq!(by(name).promise(), Some("kept"), "{name}={:?}", by(name));
    }
    // Whether a debugger is there gets decided outside of the program, so `isDbg` needs `process`: decided on 1 January, see the word `process` in our list of words
    for name in ["fiExists", "diExists", "writeExit", "linesLater", "isDbg"] {
        assert_eq!(by(name).promise(), Some("broken"), "{name}={:?}", by(name));
    }
    for name in ["actUse", "weakOpen", "fiWhole", "fiEnds", "diHere", "throughAsync"] {
        assert_eq!(by(name).promise(), Some("open"), "{name}={:?}", by(name));
    }
    // No spurious `calls a` / `calls b` in `usesShadowed` (only its `gives` question)
    assert_eq!(by("usesShadowed").types.len(), 1, "usesShadowed={:?}", by("usesShadowed"));
    assert_eq!(by("usesShadowed").types[0].verdict, Verdict::Ok);
    // Qualified `SmallCheck.a` is still caught as a Mistake even though param `a` shadows `a`
    assert!(by("callsQualified").types.iter().any(|q| q.what == "calls a" && matches!(q.verdict, Verdict::Mistake(_))), "callsQualified={:?}", by("callsQualified"));

    // Exact class name in counterexample (`Cell0`, not `a class below Cell0`) and no `f12:line` collision with top-level start
    let dir = test_kept("f12_name");
    let file = dir.join("f12.fs");
    std::fs::write(&file, "module F12\nlet table = [| 1; 2; 3 |]\ntype Cell0(v: int) =\n    member _.V = v\n// holds: gives 1..=10\nlet f12 (c: Cell0) : int = c.V\n").unwrap();
    let look = Dotnet.open(&file, &kept()).look(&[], &[]);
    let all = answers(&look);
    let _ = std::fs::remove_dir_all(&dir);
    let f12 = all.iter().find(|one| one.function == "f12").expect("expected function named `f12`, not `f12:line`");
    assert!(matches!(&f12.types[0].verdict, Verdict::Mistake(at) if at.starts_with("c = Cell0 ")), "f12={f12:?}");
}

/// All 151 everyday functions: exact kept/open list so none can silently regress.
#[test]
fn everyday_functions_stay_kept() {
    let (look, all) = check_single_fs("everyday", include_str!("tests/everyday.fs"));
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let promised: Vec<&crate::core::answer::Answer> = all.iter().filter(|one| one.promise().is_some()).collect();
    assert_eq!(promised.len(), 151, "expected 151 promised everyday functions, got {}", promised.len());
    let broken: Vec<&str> = promised.iter().filter(|one| one.promise() == Some("broken")).map(|one| &*one.function).collect();
    assert!(broken.is_empty(), "false alarms in everyday.fs: {broken:?}");
    let mut open: Vec<&str> = promised.iter().filter(|one| one.promise() == Some("open")).map(|one| &*one.function).collect();
    open.sort_unstable();
    let lost = Lost::of("fsharp", "everyday_functions_stay_kept");
    open.retain(|one| !lost.allows(one, "kept", "open"));
    assert_eq!(
        open,
        ["array2", "found", "json"],
        "open everyday functions changed"
    );
    let kept_count = promised.iter().filter(|one| one.promise() == Some("kept")).count();
    assert_eq!(kept_count + lost.met(), 148);
}

/// Even in a file with zero virtual calls of its own, interfaces and `obj` still carry code into library calls.
#[test]
fn empty_vtable_still_has_code() {
    let code = r#"module EmptySlots
open System
// holds: uses nothing
let listOfSeq (xs: seq<int>) = List.ofSeq xs
// holds: uses nothing
let joinSeq (xs: seq<int>) = String.Join(",", xs)
// holds: uses nothing
let concatObj (o: obj) = String.Concat("a", o)
// holds: uses random
let pickSeq (xs: seq<int>) = Seq.randomChoice xs
"#;
    let (look, all) = check_single_fs("empty_vtable", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for name in ["listOfSeq", "joinSeq", "concatObj", "pickSeq"] {
        let one = all.iter().find(|one| one.function == name).unwrap();
        assert_eq!(one.promise(), Some("open"), "{name}={one:?}");
    }
}

/// What anybody may ask an object of .NET's own for without knowing what it is: how it's written. `library::TELLS_MORE` names all classes where that needs something.
/// Run this whenever .NET changes.
#[test]
#[ignore]
fn what_anybody_asks_an_object() {
    let sdk = Sdk::find().unwrap();
    let world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let mut library = Library::new(world);
    let mut names: Vec<String> = std::fs::read_dir(&sdk.runtime).unwrap().flatten().filter_map(|one| Some(one.file_name().to_str()?.strip_suffix(".dll")?.to_string())).collect();
    names.push("FSharp.Core".into());
    names.sort();
    let mut found = vec![];
    for assembly in names {
        library.shapes.world.find(&assembly, "?");
        let Some(at) = library.shapes.world.all.iter().position(|one| one.name == assembly).map(|one| one as u32) else { continue };
        for row in 1..=library.shapes.world.all[at as usize].image.rows(meta::TYPE_DEF) {
            let class = library.shapes.world.class((at, row));
            if class.is(world::flag::INTERFACE) || class.is(world::flag::ABSTRACT) || !matches!(class.flags & 7, 1 | 2) {
                continue;
            }
            let ty = library.shapes.world.itself((at, row));
            for (of, name) in library::TEXTS {
                let world = &mut library.shapes.world;
                let key = world.find("System.Private.CoreLib", of).unwrap();
                let Some(way) = world.class(key).methods.clone().find(|at| *world.row((key.0, *at)).name == *name && world.row((key.0, *at)).sig.has_this) else { continue };
                let way = world::Method { of: world.itself(key), key: (key.0, way), args: [].into() };
                let Some(runs) = world.runs(&ty, &way).filter(|one| !world.is_system(&one.of, &["System.Object", "System.ValueType", "System.Enum"])) else { continue };
                let said = library.follow(&runs, true);
                if said.is_none_or(|one| one.needs.words().any(|one| one != "open")) {
                    found.push(class.name.to_string());
                }
            }
        }
    }
    found.sort();
    found.dedup();
    // Json writes down what's in it, and that may be an object with a converter. A task that isn't finished has no text, and nobody waits for it there
    found.retain(|one| !["System.Text.Json.Nodes.JsonArray", "System.Text.Json.Nodes.JsonObject", "System.Threading.Tasks.ValueTask`1"].contains(&&**one));
    // These are in the list by hand. The text of a certificate has dates in it, in the time zone of the machine, and that of a connection has an address. Both come
    // from behind an interface, so nobody sees it here. The others need nothing any more, since each `$".."` stopped counting as if it had a date in it
    let by_hand = ["System.Security.Cryptography.X509Certificates.X509Certificate2", "System.Net.Quic.QuicConnection", "System.Net.Cookie", "System.TimeZoneInfo", "System.Net.Http.Headers.RetryConditionHeaderValue",
        "System.Net.Http.Headers.WarningHeaderValue", "System.Diagnostics.Tracing.EventCounter", "System.Diagnostics.Tracing.IncrementingEventCounter", "System.Diagnostics.Tracing.IncrementingPollingCounter",
        "System.Diagnostics.Tracing.PollingCounter"];
    found.extend(by_hand.map(String::from));
    found.sort();
    assert_eq!(found, library::TELLS_MORE);
}

/// Writes down what's said about each public function of .NET, one in a line, to compare two versions of this program. `OUT`: the file. `PART=1/4`: a part of it.
/// `ONLY`: the names of libraries.
#[test]
#[ignore]
fn what_is_said_about_all_of_dotnet() {
    use std::io::Write;
    let sdk = Sdk::find().unwrap();
    let world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let mut library = Library::new(world);
    let mut names: Vec<String> = std::fs::read_dir(&sdk.runtime).unwrap().flatten().filter_map(|one| Some(one.file_name().to_str()?.strip_suffix(".dll")?.to_string())).collect();
    names.push("FSharp.Core".into());
    names.sort();
    let part = std::env::var("PART").unwrap_or("1/1".into());
    let (part, of) = part.split_once('/').map(|one| (one.0.parse::<usize>().unwrap(), one.1.parse::<usize>().unwrap())).unwrap();
    let (mut file, mut number) = (std::fs::File::create(std::env::var("OUT").expect("OUT: where to write it")).unwrap(), 0);
    let only: Option<Vec<String>> = std::env::var("ONLY").ok().map(|one| one.split(' ').map(String::from).collect());
    for assembly in names.into_iter().filter(|one| only.as_ref().is_none_or(|only| only.contains(one))) {
        library.shapes.world.find(&assembly, "?");
        let Some(at) = library.shapes.world.all.iter().position(|one| one.name == assembly).map(|one| one as u32) else { continue };
        for row in 1..=library.shapes.world.all[at as usize].image.rows(meta::TYPE_DEF) {
            let class = library.shapes.world.class((at, row));
            if !matches!(class.flags & 7, 1 | 2) {
                continue;
            }
            for one in class.methods.clone().filter(|one| matches!(library.shapes.world.row((at, *one)).flags & 7, 4..=6)).collect::<Vec<_>>() {
                number += 1;
                if number % of != part % of {
                    continue;
                }
                let method = library.shapes.world.whole((at, one));
                let said = library.follow(&method, true);
                let said = said.map_or("-".into(), |one| format!("{}\t{}\t{}", one.needs.words().collect::<Vec<_>>().join(" "), one.calls_handed() as u8, one.open.as_deref().unwrap_or("")));
                writeln!(file, "{}\t{said}", library.shapes.world.symbol(&method)).unwrap();
            }
        }
    }
}

/// Checks every rule in `library.rs` against what following the real IL of .NET leads to.
/// Run with `limited ./test.sh rules_match_code -- --ignored --nocapture` whenever .NET or `library.rs` changes.
#[test]
#[ignore]
fn rules_match_code() {
    use crate::core::words::Needs;
    use crate::lang::Outside;
    let sdk = Sdk::find().unwrap();
    let world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let mut library = Library::new(world);
    let assemblies = [
        "System.Private.CoreLib", "FSharp.Core", "System.Collections", "System.Linq", "System.Console",
        "System.Diagnostics.Process", "System.Text.RegularExpressions", "System.Net.Http", "System.Net.Sockets",
        "System.Net.NameResolution", "System.Security.Cryptography", "System.Runtime", "System.Threading.Tasks.Parallel",
    ];
    let mut unseen: Vec<String> = vec![];
    let (mut same, mut less_by_class): (usize, std::collections::BTreeMap<String, Vec<(String, String)>>) = (0, Default::default());
    for assembly in assemblies {
        let Some(_) = library.shapes.world.find(assembly, "?").or(Some((0, 0))) else { continue };
        let Some(at) = library.shapes.world.all.iter().position(|one| one.name == assembly).map(|one| one as u32) else { continue };
        let here = library.shapes.world.all[at as usize].clone();
        for row in 1..=here.image.rows(meta::TYPE_DEF) {
            let class = library.shapes.world.class((at, row));
            if class.is(world::flag::INTERFACE) || !matches!(class.flags & 7, 1 | 2) {
                continue;
            }
            for one in class.methods.clone() {
                let method = library.shapes.world.whole((at, one));
                let row = library.shapes.world.row((at, one));
                if !matches!(row.flags & 7, 4..=6) || !library::has_rule(&mut library.shapes.world, &method) {
                    continue;
                }
                let ruled = library.follow(&method, true).unwrap();
                let walked = library.follow(&method, false).unwrap();
                // What touches something outside may only be missing where somebody has looked at each function, not only at its class
                let is_plumbing = matches!(&*class.name, "System.Console" | "System.Diagnostics.Process" | "System.Net.Sockets.NetworkStream" | "System.Net.Sockets.Socket" | "System.Net.Sockets.TcpClient")
                    || matches!((&*class.name, &*row.name), ("System.Environment", "get_CurrentDirectory") | ("System.IO.DirectoryInfo", ".ctor") | ("System.Net.Http.HttpClient", "Send"))
                    // Only some formats ask for the zone, and those functions have others, or `safe_date_format` has looked
                    || matches!(&*class.name, "System.DateOnly" | "System.TimeOnly" | "System.DateTime" | "System.DateTimeOffset") && (row.name.starts_with("To") && row.name.ends_with("String") || *row.name == *"TryFormat");
                let serious = ["files", "network", "programs", "prints", "keyboard", "arguments", "process", "exit", "folder"];
                if !is_plumbing && serious.iter().filter_map(|one| Needs::word(one)).any(|one| walked.needs.has(one) && !ruled.needs.has(one)) {
                    unseen.push(format!("{}.{}: {:?} and not {:?}", class.name, row.name, walked.needs.words().collect::<Vec<_>>(), ruled.needs.words().collect::<Vec<_>>()));
                }
                let less_needs = walked.needs.without(ruled.needs) != Needs::NOTHING;
                let less_handed = walked.calls_handed() && !ruled.calls_handed();
                let less_open = walked.open.is_some() && ruled.open.is_none();
                if less_needs || less_handed || less_open {
                    let say = |o: &Outside| format!("{} {}{:?}{}", if o.calls_handed() { "H" } else { "-" }, o.needs.words().map(|w| format!("{w} ")).collect::<String>(), o.does, o.open.as_ref().map_or(String::new(), |w| format!(" OPEN({w})")));
                    let cname = class.name.to_string();
                    less_by_class.entry(cname).or_default().push((row.name.to_string(), format!("rule=[{}] vs code=[{}]", say(&ruled), say(&walked))));
                } else {
                    same += 1;
                }
            }
        }
    }
    assert!(unseen.is_empty(), "rules that leave out something outside:\n{}", unseen.join("\n"));
    let total_less: usize = less_by_class.values().map(Vec::len).sum();
    eprintln!("rules_match_code: {same} same/stricter, {total_less} less across {} classes", less_by_class.len());
    // Classes where rules intentionally report less than following .NET's internal IL (internal logging/EventSource,
    // timezone/culture/env lookups, file/handle plumbing, reflection/intrinsics internals, exception ctors, Random.GetItems/Shuffle).
    let allowed: &[&str] = &[
        // Waiting for a task looks at the clock and at the processors to do that well, and asking for a scheduler starts none
        "System.Runtime.CompilerServices.ValueTaskAwaiter",
        "System.Runtime.CompilerServices.ValueTaskAwaiter`1",
        "System.Threading.Tasks.TaskScheduler",
        "System.Threading.Tasks.ValueTask",
        "System.Threading.Tasks.ValueTask`1",
        // Making one asks for today, but only to throw away old rules
        "System.TimeZoneInfo",
        // F# runtime & printf/comparison/async plumbing
        "Microsoft.FSharp.Control.FSharpAsync",
        "Microsoft.FSharp.Core.ExtraTopLevelOperators",
        "Microsoft.FSharp.Core.LanguagePrimitives+HashCompare",
        "Microsoft.FSharp.Core.Operators",
        "Microsoft.FSharp.Core.PrintfModule",
        // Types, reflection metadata, enums, ValueType, Activator.CreateInstance<T>()
        "System.Activator",
        "System.Enum",
        "System.Reflection.TypeInfo",
        "System.Type",
        "System.ValueType",
        // Exception constructors & properties
        "System.ComponentModel.Win32Exception",
        "System.Exception",
        "System.Reflection.ReflectionTypeLoadException",
        "System.Text.RegularExpressions.RegexParseException",
        // Pure intrinsics, pools, default comparers, Marshal/Unsafe/GC/WeakReference/EventSource
        "System.Buffers.ArrayPool`1",
        "System.Collections.Generic.Comparer`1",
        "System.Collections.Generic.EqualityComparer`1",
        "System.Diagnostics.Tracing.EventSource",
        "System.GC",
        "System.Resources.ResourceManager",
        "System.Runtime.CompilerServices.Unsafe",
        "System.Runtime.InteropServices.Marshal",
        "System.Runtime.Intrinsics.Vector64`1",
        "System.Runtime.Intrinsics.Vector128`1",
        "System.Runtime.Intrinsics.Vector256`1",
        "System.Runtime.Intrinsics.Vector512`1",
        "System.WeakReference`1",
        // Clock / timezone / random / environment / console / process / debug
        "System.Console",
        "System.DateOnly",
        "System.DateTime",
        "System.DateTimeOffset",
        "System.TimeOnly",
        "System.Diagnostics.Debug",
        "System.Diagnostics.Process",
        "System.Environment",
        "System.Random",
        "System.Security.Cryptography.RandomNumberGenerator",
        "System.TimeProvider",
        // Regex internal timeout clock
        "System.Text.RegularExpressions.Match",
        "System.Text.RegularExpressions.Regex",
        // Files, streams, network (internal fd/env/user/threadpool plumbing already summarized by files/open/network)
        "System.IO.Directory",
        "System.IO.DirectoryInfo",
        "System.IO.File",
        "System.IO.FileInfo",
        "System.IO.FileStream",
        "System.IO.MemoryStream",
        "System.IO.Path",
        "System.IO.Stream",
        "System.IO.StreamReader",
        "System.IO.StreamWriter",
        "System.IO.StringReader",
        "System.IO.StringWriter",
        "System.IO.TextReader",
        "System.IO.TextWriter",
        "System.Net.Dns",
        "System.Net.Http.HttpClient",
        "System.Net.Sockets.NetworkStream",
        "System.Net.Sockets.Socket",
        "System.Net.Sockets.TcpClient",
        "System.Net.Sockets.TcpListener",
        // Threading, locks, tasks (internal clock/EventSource/threadpool plumbing)
        "System.Runtime.CompilerServices.AsyncTaskMethodBuilder",
        "System.Runtime.CompilerServices.AsyncTaskMethodBuilder`1",
        "System.Runtime.CompilerServices.TaskAwaiter",
        "System.Runtime.CompilerServices.TaskAwaiter`1",
        "System.Threading.ManualResetEventSlim",
        "System.Threading.ReaderWriterLockSlim",
        "System.Threading.SemaphoreSlim",
        "System.Threading.Tasks.Parallel",
        "System.Threading.Tasks.Task",
        "System.Threading.Tasks.Task`1",
        "System.Threading.Tasks.TaskCompletionSource",
        "System.Threading.Tasks.TaskCompletionSource`1",
        "System.Threading.Thread",
        "System.Threading.ThreadPool",
        // As `TaskAwaiter`: how .NET waits is its own business
        "System.Runtime.CompilerServices.ConfiguredTaskAwaitable+ConfiguredTaskAwaiter",
        "System.Runtime.CompilerServices.ConfiguredTaskAwaitable`1+ConfiguredTaskAwaiter",
        "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable+ConfiguredValueTaskAwaiter",
        "System.Runtime.CompilerServices.ConfiguredValueTaskAwaitable`1+ConfiguredValueTaskAwaiter",
        // Whoever has waited for a message goes on in the pool, and that counts where the mailbox gets started
        "Microsoft.FSharp.Control.FSharpMailboxProcessor`1",
        // Two lists of functions become one. .NET looks up how they're called, and calls none
        "System.MulticastDelegate",
    ];
    let unexpected: Vec<String> = less_by_class
        .iter()
        .filter(|(cls, _)| !allowed.contains(&cls.as_str()))
        .map(|(cls, items)| format!("  {cls} ({}): {}", items.len(), items[0].1))
        .collect();
    assert!(unexpected.is_empty(), "unexpected rules saying less than real IL:\n{}", unexpected.join("\n"));
}

/// A lock is there for something that others have as well. It only looks at the head of the object, and at a list of .NET's own. What runs under it still counts.
/// (`tests/locks_real.fsx` has asked the real ones with an object that hears of everything, from 8 threads at once.)
#[test]
fn locks_call_nothing() {
    let (look, all) = check_single_fs("locks", "module Locks
open System
open System.Threading
type Box(go: unit -> unit) =
    member _.Go() = go ()
    override _.Equals _ = go (); true
    override _.GetHashCode() = go (); 1
type Shelf() =
    [<DefaultValue>] static val mutable private one : Box
    static member One with get () = Shelf.one and set (b: Box) = Shelf.one <- b
let gate = obj ()
let own = Lock()
let mutable count = 0
// holds: uses nothing
let counts () : int =
    lock gate (fun () -> count <- count + 1)
    1
// holds: uses nothing
let countsIn (place: obj) : int = lock place (fun () -> count <- count + 1; 1)
type Counter() =
    let gate = obj ()
    let mutable n = 0
    // holds: uses nothing
    member _.Next () : int = lock gate (fun () -> n <- n + 1; n)
// holds: uses nothing
let byHand (place: obj) =
    let mutable taken = false
    try
        Monitor.Enter(place, &taken)
        count <- 2
    finally
        if taken then Monitor.Exit place
// holds: uses nothing
let tries (place: obj) = if Monitor.TryEnter place then Monitor.Exit place
// holds: uses nothing
let tells (place: obj) = lock place (fun () -> Monitor.Pulse place; Monitor.PulseAll place; Monitor.IsEntered place)
// holds: uses nothing
let newer () = own.Enter(); count <- 3; own.Exit()
// holds: uses nothing
let boxes (box: Box) = lock box (fun () -> count <- 4)
// holds: uses waits
let waits (place: obj) = lock place (fun () -> Monitor.Wait place)
// holds: uses waits
let inTime (place: obj) = Monitor.TryEnter(place, 100)
// holds: uses waits
let inTimeBy (place: obj) =
    let mutable taken = false
    Monitor.TryEnter(place, TimeSpan.FromSeconds 1.0, &taken)
    taken
// holds: uses waits
let newerInTime () = own.TryEnter 100
// holds: uses nothing
let hidesTime (place: obj) = Monitor.TryEnter(place, 100)
// holds: uses nothing
let runsUnder (act: unit -> unit) = lock gate act
// holds: uses nothing
let runsShared () = lock gate (fun () -> Shelf.One.Go())
// holds: uses nothing
let asksIt (box: Box) = lock box (fun () -> box.Equals null)
// holds: uses nothing
let prints () = lock gate (fun () -> printfn \"1\")
");
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let of = |name: &str| all.iter().find(|one| one.function == *name).map(|one| (one.promise().unwrap_or("-"), one.open.clone())).unwrap();
    for (names, wanted) in [
        (&["counts", "countsIn", "Counter.Next", "byHand", "tries", "tells", "newer", "boxes", "waits", "inTime", "inTimeBy", "newerInTime"][..], "kept"),
        (&["runsUnder", "runsShared", "asksIt"], "open"), (&["hidesTime", "prints"], "broken"),
    ] {
        for name in names {
            assert!(of(name).0 == wanted, "{name}: {:?}, and not {wanted}", of(name));
        }
    }
}

/// Real runs: whoever asks the collector to run makes the finalizers of others run, and the handler for tasks that have crashed unseen. If nobody has any, it's harmless.
#[test]
fn whoever_collects_runs_the_finalizers_of_others() {
    let of = |more: &str| -> Vec<bool> {
        let (look, all) = check_single_fs("collects", &format!("module Collects\nopen System\nopen System.Threading.Tasks\n{more}
// holds: uses nothing
let collects () = GC.Collect()
// holds: uses waits
let waits () = GC.WaitForPendingFinalizers()
// holds: uses computer, waits
let counts () = GC.GetTotalMemory true
// holds: uses nothing
let writes (x: float) = x.ToString()
"));
        assert!(look.troubles.is_empty(), "{more}: {:?}", look.troubles);
        ["collects", "waits", "counts", "writes"].iter().map(|name| all.iter().find(|one| one.function == *name).unwrap().promise() != Some("kept")).collect()
    };
    let (none, all) = ([false; 4], [true, true, true, false]);
    assert_eq!(of("type Plain() =\n    interface IDisposable with member _.Dispose() = printfn \"5\""), none);
    assert_eq!(of("type Own() =\n    override _.Finalize() = printfn \"5\""), all);
    assert_eq!(of("type Own<'a>(x: 'a) =\n    member _.X = x\n    override _.Finalize() = printfn \"5\""), all);
    // The finalizer of .NET's own class calls what stands in here
    assert_eq!(of("type Own() =\n    inherit ComponentModel.Component()\n    override _.Dispose(_: bool) = printfn \"5\""), all);
    assert_eq!(of("type Own() =\n    inherit Microsoft.Win32.SafeHandles.SafeHandleZeroOrMinusOneIsInvalid(true)\n    override _.ReleaseHandle() = printfn \"5\"; true"), all);
    assert_eq!(of("let set () = TaskScheduler.UnobservedTaskException.Add(fun _ -> printfn \"5\")"), all);
}

/// Allocating a class with a custom or inherited `Finalize()` must never keep `uses nothing` when the finalizer has needs.
#[test]
fn object_finalizers_count_when_allocated() {
    let code = r#"module Finalizers
open System

type DirectFin() =
    override _.Finalize() = Console.WriteLine("direct")

type BaseFin() =
    override _.Finalize() = Console.WriteLine("base")

type SubFin() =
    inherit BaseFin()

type ValFin(v: int) =
    let mutable n = v
    member _.Value = n
    override _.Finalize() =
        n <- 999
        Console.WriteLine("val")

type Quiet() =
    member _.X = 1

// holds: uses nothing
let allocDirect () : int =
    let _ = DirectFin()
    1

// holds: uses nothing
let allocInherited () : int =
    let _ = SubFin()
    1

// holds: uses nothing
// holds: gives 5..=5
let allocWithValue () : int =
    let x = ValFin(5)
    x.Value

// holds: uses nothing
let allocQuiet () : int =
    let _ = Quiet()
    1
"#;
    let (look, all) = check_single_fs("finalizers", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for name in ["allocDirect", "allocInherited", "allocWithValue"] {
        let one = all.iter().find(|one| one.function == name).unwrap();
        assert!(one.needs.words().any(|n| n == "prints"), "{name}={one:?}");
        assert_ne!(one.promise(), Some("kept"), "{name}={one:?}");
    }
    let val = all.iter().find(|one| one.function == "allocWithValue").unwrap();
    assert_eq!(val.types.len(), 1, "{val:?}");
    assert!(matches!(val.types[0].verdict, crate::core::ask::Verdict::Ok), "{val:?}");
    let quiet = all.iter().find(|one| one.function == "allocQuiet").unwrap();
    assert_eq!(quiet.promise(), Some("kept"), "{quiet:?}");
}

/// Timezone-reading DateTime formatting and parsing need `environment`, while timezone-independent formats stay kept.
#[test]
fn datetime_format_and_parse_timezone_needs() {
    let code = r#"module DateTimeTz
open System

// holds: uses nothing
let fmtZzz () = DateTime(2025, 1, 1, 0, 0, 0, DateTimeKind.Local).ToString("zzz")
// holds: uses nothing
let fmtOLocal () = DateTime(2025, 1, 1, 0, 0, 0, DateTimeKind.Local).ToString("O")
// holds: uses nothing
let fmtU () = DateTime(2025, 1, 1, 12, 0, 0, DateTimeKind.Local).ToString("U")
// holds: uses nothing
let fmtDyn (d: DateTime) (fmt: string) = d.ToString(fmt)
// holds: uses nothing
let parseUtc () = DateTime.Parse("2025-01-01T12:00:00Z").Hour
// holds: uses nothing
let tryParseUtc () =
    match DateTime.TryParse("2025-01-01T12:00:00Z") with
    | true, dt -> dt.Hour
    | false, _ -> -1
// holds: uses nothing
let parseDtoNoOffset () = DateTimeOffset.Parse("2025-01-01").Offset.Hours
// holds: uses nothing
let getFormats () = DateTime(2025, 1, 1, 12, 0, 0, DateTimeKind.Local).GetDateTimeFormats('O').Length

// holds: uses nothing
let fmtDefault (d: DateTime) = d.ToString()
// holds: uses nothing
let fmtYmd (d: DateTime) = d.ToString("yyyy-MM-dd")
// holds: uses nothing
let fmtYmdPlain (d: DateTime) = d.ToString("yyyy-MM-dd", Globalization.CultureInfo.InvariantCulture)
// holds: uses nothing
let fmtZonePlain (d: DateTime) = d.ToString("yyyy-MM-dd zz", Globalization.CultureInfo.InvariantCulture)
// holds: uses clock
let toLocal (d: DateTime) = d.ToLocalTime()
// holds: uses clock
let fmtUtcNowO () = DateTime.UtcNow.ToString("O")
// holds: uses nothing
let fmtDtoZzz (d: DateTimeOffset) = d.ToString("zzz")
// holds: uses nothing
let parseDateOnly () = DateOnly.Parse("January 5").Year
// holds: uses nothing
let fmtDateTimeOnly () = DateOnly(2025, 1, 1).ToString("O") + TimeOnly(12, 30, 0).ToString("O")
"#;
    let (look, all) = check_single_fs("datetime_tz", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    for name in ["fmtZzz", "fmtOLocal", "fmtU", "fmtDyn", "parseUtc", "tryParseUtc", "parseDtoNoOffset", "getFormats", "parseDateOnly", "fmtZonePlain"] {
        let one = all.iter().find(|one| one.function == name).unwrap();
        assert!(one.needs.words().any(|n| n == "clock"), "{name}={one:?}");
        assert_eq!(one.promise(), Some("broken"), "{name}={one:?}");
    }
    for name in ["fmtDefault", "fmtYmd", "fmtYmdPlain", "toLocal", "fmtUtcNowO", "fmtDtoZzz", "fmtDateTimeOnly"] {
        let one = all.iter().find(|one| one.function == name).unwrap();
        assert_eq!(one.promise(), Some("kept"), "{name}={one:?}");
    }
}

/// Nobody asks a date in a tuple for a format of its own, unless somebody takes it out as an object. Real runs with two `TZ` say what's right.
#[test]
fn dates_in_tuples() {
    let of = |types: &str, more: &str| -> Vec<bool> {
        let (look, all) = check_single_fs("dates_in_tuples", &format!("module Dates
open System
open System.Collections
open System.Runtime.CompilerServices
let show (one: obj) = match one with :? IFormattable as one -> one.ToString(\"zzz\", null) | _ -> \"\"
{types}
// holds: uses nothing
let shown (d: DateTime) = (1, (2, d)).ToString() + string [1, d]
// holds: uses nothing
let same (a: int * DateTime) (b: int * DateTime) = a = b || a < b || hash a = 3
// holds: uses nothing
let takes () = {more}
"));
        assert!(look.troubles.is_empty(), "{more}: {:?}", look.troubles);
        ["shown", "same", "takes"].iter().map(|name| all.iter().find(|one| one.function == *name).unwrap().promise() == Some("kept")).collect()
    };
    let date = "DateTime(2020, 1, 1, 12, 0, 0, DateTimeKind.Local)";
    assert_eq!(of("", &format!("fst ({date}.Year, 1)")), [true; 3]);
    assert!(!of("", &format!("show ((1, {date}) :> ITuple).[1]"))[2]);
    let comparer = "type C() =\n    interface IEqualityComparer with\n        member _.Equals(a, b) = show a = \"+00:00\"\n        member _.GetHashCode _ = 1";
    assert!(!of(comparer, &format!("(({date}, 1) :> IStructuralEquatable).Equals((DateTime.MinValue, 1), C())"))[2]);
}

/// How far the reader of IL gets with C#, before anybody reads its text: what each function needs, and whether `//@` is right. `CSHARP.md` tells about it.
/// Run with `./test.sh reads_csharp -- --ignored --nocapture`; `CSHARP=FILE` takes another file.
#[test]
#[ignore]
fn reads_csharp() {
    let dir = test_kept("csharp");
    let code = std::fs::read_to_string(std::env::var("CSHARP").unwrap_or("src/lang/dotnet/tests/csharp.cs".into())).unwrap();
    csharp(&dir, "Sample.dll", &code, "-unsafe -debug:portable -optimize-");
    let sdk = project::Sdk::find().unwrap();
    let read = |name: &str| Image::read(std::fs::read(dir.join(name)).unwrap()).unwrap();
    let mut world = World::new(sdk.runtime.clone(), vec![(sdk.fsharp.join("FSharp.Core.dll"), Whose::System)], vec![], FxHashMap::default()).unwrap();
    let own = world.add(Assembly::new(read("Sample.dll"), Whose::Ours), Some(read("Sample.pdb")));
    let mut library = Library::new(world);
    let (unit, made) = lower::project(&mut library.shapes, &[own], &|_| "Sample.cs".into());
    let faults = crate::core::faults::faults(&unit);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let text: Vec<&str> = code.lines().collect();
    let mut functions = vec![];
    for one in made {
        let (lines, row) = (library.shapes.world.lines(one.method.key), library.shapes.world.row(one.method.key));
        let class = library.shapes.world.class((own, row.class)).name.to_string();
        let Some(line) = lines.first().map(|one| one.1).filter(|_| !class.contains('<') && !row.name.contains('<')) else { continue };
        let told = (line as usize).checked_sub(2).and_then(|at| text[at].trim().strip_prefix("//@ ")).and_then(|one| one.split_once(".."));
        let limits = told.map(|(low, high)| Limit { line, on: On::Answer, what: format!("gives {low}..{high}"), fits: Fits::Ranges(vec![(low.parse().unwrap(), high.parse().unwrap())]) });
        let last = lines.0.iter().map(|one| one.2).max().unwrap();
        functions.push(Listed { file: "Sample.cs".into(), name: format!("{class}.{}", row.name), first: line, last, bodies: vec![one.symbol], uses: Some((line, crate::core::words::Needs::NOTHING)), limits: limits.into_iter().collect(), ..Listed::default() });
    }
    let look = Look { outside: Arc::new(library.outside(&unit)), bodies: Some(Arc::new(Fetched::new(library, 0))), units: vec![Arc::new(unit)], functions, numbers_stay_numbers: true, others_write_any_time: true, shown: Some(library::shown_name), ..Look::default() };
    for one in answers(&look) {
        let needs: Vec<&str> = one.needs.words().collect();
        println!("{:4} {:28} {:7} {} {} {}", one.first, one.function, one.promise().unwrap_or("-"), needs.join("+"), one.open.as_deref().unwrap_or(""), one.types.iter().map(|one| format!("[{}: {:?}]", one.what, one.verdict)).collect::<String>());
    }
}

/// Whatever a real library says about itself fits together: `Image::read` may only refuse what's broken. `DLLS=`: a file with the paths of others.
#[test]
fn real_libraries_are_read() {
    let sdk = project::Sdk::find().unwrap();
    let (mut todo, mut files) = (vec![sdk.dotnet.parent().unwrap().to_path_buf()], vec![]);
    while let Some(folder) = todo.pop() {
        for one in std::fs::read_dir(folder).unwrap().flatten() {
            if one.file_type().unwrap().is_dir() { todo.push(one.path()) } else if one.path().extension().is_some_and(|one| one == "dll") { files.push(one.path()) }
        }
    }
    files.extend(std::env::var("DLLS").ok().map(|one| std::fs::read_to_string(one).unwrap()).iter().flat_map(|one| one.lines()).map(PathBuf::from));
    let refused = crate::core::check::in_parallel(&files, |one| {
        let data = project::bytes(one).ok()?;
        // One without .NET in it has no such words. `msdia140` is made for Windows itself, but it reads them
        let is_net = data.starts_with(b"MZ") && data.windows(4).any(|one| one == b"BSJB") && !one.ends_with("msdia140.dll");
        let image = match Image::read(data) {
            Ok(one) => one,
            Err(why) => return Some(format!("{}: {why}", one.display())).filter(|_| is_net),
        };
        let mut world = World::default();
        let at = world.add(Assembly::new(image, Whose::Other), None);
        // Somebody else's machine code isn't for anybody here to read
        let is_code = |world: &World, row| world.all[at as usize].image.cell(meta::METHOD, row, 1) & 3 == 0 && world.all[at as usize].image.cell(meta::METHOD, row, 0) > 0;
        let broken = (1..=world.all[at as usize].image.rows(meta::METHOD)).find(|row| is_code(&world, *row) && world.code((at, *row)).is_none())?;
        Some(format!("{}: the code of {}", one.display(), world.row((at, broken)).name))
    });
    let refused: Vec<String> = refused.into_iter().flatten().collect();
    assert!(files.len() > 200 && refused.is_empty(), "{} of {}:\n{}", refused.len(), files.len(), refused.join("\n"));
}

/// Puts a library of its own behind each name: what it's compiled against, and what runs.
fn packages(dir: &Path, all: &[(String, &[u8], &[u8])]) -> String {
    let (mut targets, mut libraries) = (serde_json::Map::new(), serde_json::Map::new());
    for (name, compiled, runs) in all {
        for (kind, bytes) in [("ref", compiled), ("lib", runs)] {
            std::fs::create_dir_all(dir.join(format!("all/{name}/{kind}"))).unwrap();
            std::fs::write(dir.join(format!("all/{name}/{kind}/{name}.dll")), bytes).unwrap();
        }
        targets.insert(format!("{name}/1"), serde_json::json!({ "type": "package", "compile": { format!("ref/{name}.dll"): {} }, "runtime": { format!("lib/{name}.dll"): {} } }));
        libraries.insert(format!("{name}/1"), serde_json::json!({ "path": name }));
    }
    let folder = format!("{}/", std::path::absolute(dir.join("all")).unwrap().display());
    std::fs::create_dir_all(dir.join("obj")).unwrap();
    std::fs::write(dir.join("obj/project.assets.json"), serde_json::json!({ "targets": { "net10.0": targets }, "libraries": libraries, "packageFolders": { folder: {} } }).to_string()).unwrap();
    all.iter().map(|one| format!(r#"<PackageReference Include="{}" Version="1" />"#, one.0)).collect()
}

pub(super) fn fsproj(file: &Path, items: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup>{items}</ItemGroup></Project>"#)).unwrap();
}

/// What each function in this project says about its `uses`, and about its first line for a value.
fn told(look: &Look) -> FxHashMap<String, String> {
    answers(look).into_iter().map(|one| {
        let verdict = one.types.first().map_or("", |one| match one.verdict { Verdict::Ok => " ok", Verdict::Mistake(_) => " mistake", _ => " unsure" });
        (one.function.to_string(), one.promise().unwrap_or("-").to_string() + verdict)
    }).collect()
}

/// Has a bit of everything in it. The long text holds what would be a signature with a type that's 65,000 types deep.
fn library_to_break() -> String {
    let deep = format!("\\u01C0\\u0000\\u0100\\u0F08{}\\u080F", "\\u0F0F".repeat(32_764));
    format!(r#"using System; using System.Collections.Generic; using System.Runtime.InteropServices;
namespace Lie0 {{
public interface IOne {{ int One(); }}
public class Above : IOne {{ public int X = 1; public virtual int One() => X; public override string ToString() => "above"; public class Inner {{ public int Y; public class Deep {{ public long Z; }} }} }}
public class Below : Above, IComparable<Below> {{ int[] all = {{ 1, 2, 3 }}; public override int One() => all.Length; public int CompareTo(Below other) => all[0]; public static int S = Make(); static int Make() => 2; ~Below() {{ S = 0; }} }}
public struct Pair<A, B> {{ public A First; public B Second; public Pair(A a, B b) {{ First = a; Second = b; }} public Pair<B, A> Turned() => new Pair<B, A>(Second, First); }}
[StructLayout(LayoutKind.Explicit)] public struct Both {{ [FieldOffset(0)] public int I; [FieldOffset(0)] public float F; }}
public class Holder<T> where T : Above {{ public T It; public List<T> All = new(); public int Go(Func<T, int> f) => f(It) + All.Count; }}
public enum Color {{ Red = 1, Blue = 2 }}
public struct One {{ public Two It; }} public struct Two {{ public int Last; }} public class HasOne {{ public One Whole; }}
public static class Tool {{
    public static int Nest(One one) => one.It.Last;
    public static int Twin() => 2;
    public static float Half() => 0.5f;
    public const string Deep = "{deep}";
    public static int Work() => 1;
    public static int Add(int a, int b) {{ try {{ return checked(a + b); }} catch (OverflowException) {{ return 0; }} finally {{ GC.KeepAlive(null); }} }}
    public static IEnumerable<int> All() {{ for (int i = 0; i < 3; i++) yield return i; }}
    public static int Switch(Color c) => c switch {{ Color.Red => 1, Color.Blue => 2, _ => new Above.Inner.Deep().GetHashCode() }};
    public static T Same<T>(T one) => one;
    public static unsafe int Far(int* p) => p[3];
}} }}"#)
}

/// The same library, but each of them says something that can't be true.
fn lies(good: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let image = Image::read(good.to_vec()).unwrap();
    let named = |table, column, name: &str| (1..=image.rows(table)).find(|row| image.name(table, *row, column) == name).unwrap();
    let with = |place: std::ops::Range<usize>, bytes: &[u8]| {
        let mut new = good.to_vec();
        let size = place.len();
        new[place].copy_from_slice(&bytes[..size]);
        new
    };
    let to = |table, row, column, value: u32| with(image.cell_at(table, row, column), &value.to_le_bytes());
    let (add, above, below) = (named(meta::METHOD, 3, "Add"), named(meta::TYPE_DEF, 1, "Above"), named(meta::TYPE_DEF, 1, "Below"));
    let deep = (1..=image.rows(meta::CONSTANT)).map(|row| image.blob_place(meta::CONSTANT, row, 2)).max_by_key(|one| one.len()).unwrap();
    // Which tables there are stands in front of how many rows they have, and how long all of that is in front of its name
    let (tables, stream) = (image.rows_at(0).start - 16, memchr::memmem::find(good, b"#~\0\0").unwrap());
    let all = u64::from_le_bytes(good[tables..tables + 8].try_into().unwrap());
    let last = 63 - all.leading_zeros();
    let (one, other) = (image.cell_at(meta::GENERIC_PARAM, 1, 2), image.cell_at(meta::GENERIC_PARAM, image.rows(meta::GENERIC_PARAM), 2));
    vec![
        ("a table that nobody knows", with(tables..tables + 8, &(all & !(1 << last) | 1 << 0x2F).to_le_bytes())),
        ("tables that go on behind their end", with(stream - 4..stream, &(image.places()[3].len() as u32 / 2).to_le_bytes())),
        ("a table that isn't in order", with(one, &good[other])),
        ("a class that lies in itself", to(meta::NESTED, 1, 1, image.cell(meta::NESTED, 1, 0))),
        ("two classes that are below each other", to(meta::TYPE_DEF, above, 3, below << 2)),
        ("a type from a file that's this very type", to(meta::TYPE_REF, 1, 0, 1 << 2 | 3)),
        ("millions of rows", with(image.rows_at(meta::METHOD), &0xFF_FFFFu32.to_le_bytes())),
        ("millions of inputs", with(image.blob_place(meta::METHOD, add, 4), &[0, 0xDF, 0xFF, 0xFF, 0xFF])),
        ("a type that's 65,000 types deep", to(meta::METHOD, add, 4, (deep.start - image.places()[2].start) as u32)),
        ("a name that isn't there", to(meta::METHOD, add, 3, 0xFFFF_FFFF)),
        ("the first half of a file", good[..good.len() / 2].to_vec()),
    ]
}

/// What a library says about itself is only what it says. Whoever believes one of these goes on for ever, takes all memory there is, or dies. Only that one counts as
/// not read, and we say so.
#[test]
fn libraries_that_lie() {
    let dir = test_kept("lies");
    csharp(&dir, "Lie0.dll", &library_to_break(), "-optimize+ -unsafe");
    let good = std::fs::read(dir.join("Lie0.dll")).unwrap();
    let all = lies(&good);
    // Each of them has a name of its own
    let renamed = |bytes: &[u8], at: usize| {
        let mut new = bytes.to_vec();
        while let Some(found) = memchr::memmem::find(&new, b"Lie0") {
            new[found + 3] = b'A' + at as u8;
        }
        new
    };
    let names: Vec<String> = (0..all.len()).map(|one| format!("Lie{}", char::from(b'A' + one as u8))).collect();
    let broken: Vec<Vec<u8>> = all.iter().enumerate().map(|(at, one)| renamed(&one.1, at)).collect();
    let fine: Vec<Vec<u8>> = (0..all.len()).map(|at| renamed(&good, at)).collect();
    let all_told = |look: &Look| {
        let notes: Vec<&Trouble> = look.troubles.iter().filter(|one| one.is_note).collect();
        assert_eq!(notes.len(), look.troubles.len(), "{:?}", look.troubles);
        for (name, (what, _)) in names.iter().zip(&all) {
            assert!(notes.iter().any(|one| one.what.starts_with(&format!("{name}.dll can't be read: "))), "{what}: {notes:?}");
        }
    };

    // Nobody uses them, so nothing but them is lost
    let direct = dir.join("direct");
    let refs: String = names.iter().map(|one| format!(r#"<Reference Include="{one}"><HintPath>{one}.dll</HintPath></Reference>"#)).collect();
    fsproj(&direct.join("App.fsproj"), &(r#"<Compile Include="App.fs" /><Reference Include="Hole"><HintPath>Hole.dll</HintPath></Reference>"#.to_string() + &refs));
    std::fs::write(direct.join("App.fs"), "module App\n// holds: uses nothing\n// holds: gives 1..=1\nlet own () : int = 1\n").unwrap();
    names.iter().zip(&broken).for_each(|(name, bytes)| std::fs::write(direct.join(format!("{name}.dll")), bytes).unwrap());
    // And one with a hole of 20 GB, which takes no room on the disk
    let hole = direct.join("Hole.dll");
    std::fs::File::create(&hole).unwrap().set_len(20 << 30).unwrap();
    let look = Dotnet.open(&direct, &kept()).look(&[], &[]);
    std::fs::remove_file(&hole).unwrap();
    all_told(&look);
    assert!(look.troubles.iter().any(|one| one.what.starts_with("Hole.dll can't be read: ")), "{:?}", look.troubles);
    assert_eq!(told(&look)["own"], "kept ok");

    // Whoever calls one of them, or a library that does, needs who knows what. All others keep their answers
    let packed = dir.join("packed");
    std::fs::create_dir_all(&packed).unwrap();
    names.iter().zip(&fine).for_each(|(name, bytes)| std::fs::write(packed.join(format!("{name}.dll")), bytes).unwrap());
    let calls: String = names.iter().map(|one| format!("public static int By{one}() => {one}.Tool.Work(); ")).collect();
    csharp(&packed, "Between.dll", &format!("public static class Between {{ public static int Own() => 1; {calls} }}"), &("-optimize+ ".to_string() + &names.iter().map(|one| format!("-r:{one}.dll")).collect::<Vec<_>>().join(" ")));
    let between = std::fs::read(packed.join("Between.dll")).unwrap();
    let mut wanted: Vec<(String, &[u8], &[u8])> = names.iter().zip(fine.iter().zip(&broken)).map(|(name, (fine, broken))| (name.clone(), &**fine, &**broken)).collect();
    wanted.push(("Between".into(), &between, &between));
    let refs = packages(&packed, &wanted);
    fsproj(&packed.join("App.fsproj"), &(r#"<Compile Include="App.fs" />"#.to_string() + &refs));
    let uses: String = names.iter().map(|one| format!("// holds: uses nothing\nlet to{one} () = {one}.Tool.Work()\n// holds: uses nothing\nlet by{one} () = Between.By{one}()\n")).collect();
    std::fs::write(packed.join("App.fs"), format!("module App\n// holds: uses nothing\n// holds: gives 1..=1\nlet own () : int = 1\n// holds: uses nothing\nlet between () = Between.Own()\n{uses}")).unwrap();
    let look = Dotnet.open(&packed, &kept()).look(&[], &[]);
    all_told(&look);
    let said = told(&look);
    assert_eq!([&*said["own"], &*said["between"]], ["kept ok", "kept"]);
    for (name, (what, _)) in names.iter().zip(&all) {
        assert_eq!([&*said[&format!("to{name}")], &*said[&format!("by{name}")]], ["open", "open"], "{what}");
    }
}

/// A library names others as if they were there. Such a name can also be a path, and then it's a file that has nothing to do with the project.
#[test]
fn names_of_libraries_are_no_paths() {
    let dir = test_kept("named");
    csharp(&dir, "Away.dll", "public static class Away { public static int Work() => 1; }", "-optimize+");
    let sdk = Sdk::find().unwrap();
    let mut world = World::new(sdk.runtime.clone(), vec![], vec![], FxHashMap::default()).unwrap();
    let away = std::path::absolute(dir.join("Away")).unwrap().display().to_string();
    let up = format!("{}{}", "../".repeat(30), away.trim_start_matches('/'));
    for name in [&away, &up] {
        assert!(world.find(name, "Away").is_none(), "{name}");
    }
    assert!(world.find("System.Collections", "System.Collections.BitArray").is_some());
}

/// What nobody could read this time can be there the next time, so nothing may be kept for then that was said without it.
#[cfg(unix)]
#[test]
fn what_nobody_could_read_leaves_nothing_behind() {
    let dir = test_kept("unread");
    let sdk = Sdk::find().unwrap();
    // .NET's own libraries, and only the one with everything that's basic is fine, and those that say where the rest lies
    let few = dir.join("few");
    std::fs::create_dir_all(&few).unwrap();
    for one in project::dlls(&sdk.runtime) {
        let (name, here) = (one.file_name().unwrap(), few.join(one.file_name().unwrap()));
        if ["System.Private.CoreLib.dll", "netstandard.dll", "System.Runtime.dll"].iter().any(|one| *one == name) { std::os::unix::fs::symlink(&one, here).unwrap() } else { std::fs::write(here, "").unwrap() }
    }
    let fsharp = sdk.fsharp.join("FSharp.Core.dll");
    let mut lost = 0;
    for (runtime, is_whole) in [(sdk.runtime.clone(), true), (few, false)] {
        for part in 0..2 {
            let mut world = World::new(runtime.clone(), vec![(fsharp.clone(), Whose::System)], vec![], FxHashMap::default()).unwrap();
            let core = world.find("FSharp.Core", "Microsoft.FSharp.Collections.ListModule").unwrap().0;
            let rows = world.all[core as usize].image.rows(meta::METHOD);
            let names: Vec<Text> = (1..=rows).skip(part).step_by(40).filter_map(|row| {
                let method = world.whole((core, row));
                Some(world.symbol(&method)).filter(|_| library::can_be_fetched(&mut world, &method))
            }).collect();
            assert!(names.len() > 30, "{}", names.len());
            let bodies = Fetched::new(Library::new(world), 7);
            let (before, mark) = (bodies.unread().len(), bodies.mark());
            // What's in there leads to others, as it does when somebody proves something
            let (mut found, mut todo, mut seen) = (0, names, FxHashSet::default());
            while let Some(one) = todo.pop() {
                if let Some(unit) = Some(&one).filter(|one| seen.insert((*one).clone())).and_then(|one| bodies.find(one)) {
                    found += 1;
                    todo.extend(unit.symbols.iter().filter(|one| one.is == crate::core::form::Is::Elsewhere).map(|one| one.name.clone()));
                }
            }
            assert!(found > 30 && mark == Some(7), "{found} {mark:?}");
            let more = bodies.unread().len() - before;
            assert_eq!(bodies.mark(), if more == 0 { Some(7) } else { None }, "{more} more that nobody can read");
            assert!(more == 0 || !is_whole);
            lost += more;
        }
    }
    assert!(lost > 0, "nobody needs any of those that are missing");
}

type ReadFiles = FxHashMap<PathBuf, Arc<Assembly>>;

/// Lets everybody look at this library who ever looks at one: as the project's own code, and behind a program that calls it. That has to end. `read`: what was read
/// before; that comes back, and whether anybody could read the library. `behind`: another one, `Lie1`, that it leans on.
fn everybody_looks(sdk: &Sdk, program: &[u8], library: Vec<u8>, behind: Option<Vec<u8>>, read: ReadFiles) -> Result<(ReadFiles, bool), String> {
    let (say, hear) = std::sync::mpsc::channel();
    let (sdk, program) = (sdk.clone(), program.to_vec());
    let work = move || {
        let Ok(image) = Image::read(library.clone()) else {
            _ = say.send((read, false));
            return;
        };
        let mut read: ReadFiles = read;
        let path = PathBuf::from("Lie0.dll");
        read.insert(path.clone(), Arc::new(Assembly::new(image, Whose::Other)));
        let fsharp = sdk.fsharp.join("FSharp.Core.dll");
        let mut all = vec![(fsharp, Whose::System), (path.clone(), Whose::Other)];
        if let Some(behind) = behind {
            read.insert("Lie1.dll".into(), Arc::new(Assembly::new(Image::read(behind).unwrap(), Whose::Other)));
            all.push(("Lie1.dll".into(), Whose::Other));
        }
        let mut kept = FxHashMap::default();
        for is_own in [false, true] {
            let mut world = World::new(sdk.runtime.clone(), all.clone(), vec![], read.clone()).unwrap();
            let own = world.add(Assembly::new(Image::read(if is_own { library.clone() } else { program.clone() }).unwrap(), Whose::Ours), None);
            world.hooks = hooks::find(&mut world, &[own], &[]);
            let mut all = Library::new(world);
            all.shapes.scan_closed_holders(&[]);
            let (unit, _) = lower::project(&mut all.shapes, &[own], &|file| file.into());
            let faults = crate::core::faults::faults(&unit);
            assert!(faults.is_empty(), "{}", faults.join("\n"));
            all.outside(&unit);
            let bodies = Fetched::new(all, 0);
            for one in unit.symbols.iter().filter(|one| one.is == crate::core::form::Is::Elsewhere && one.name.contains("Lie")) {
                bodies.find(&one.name);
            }
            kept = bodies.library.lock().unwrap().shapes.world.read.iter().filter(|one| !one.0.starts_with("Lie0.dll") && !one.0.starts_with("Lie1.dll")).map(|one| (one.0.clone(), one.1.clone())).collect();
        }
        _ = say.send((kept, true));
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(work).unwrap();
    // Everybody's tests run at once, so this says "for ever", and not "slow"
    hear.recv_timeout(std::time::Duration::from_secs(120)).map_err(|one| one.to_string())
}

/// Each of these fits together, and it's a lie all the same. Two rounds of `a_library_can_say_anything` went wrong over them, and here they're made by hand.
#[test]
fn a_library_that_fits_together_can_still_lie() {
    let dir = test_kept("fits");
    csharp(&dir, "Lie0.dll", &library_to_break(), "-optimize+ -unsafe");
    csharp(&dir, "Program.dll", "using Lie0; public static class Program { public static int Work() => Tool.Nest(new One()) + Tool.Work() + Tool.Twin() + (int)Tool.Half(); }", "-optimize- -r:Lie0.dll");
    let [good, program] = ["Lie0.dll", "Program.dll"].map(|one| std::fs::read(dir.join(one)).unwrap());
    let image = Image::read(good.clone()).unwrap();
    let named = |table, column, name: &str| (1..=image.rows(table)).find(|row| image.name(table, *row, column) == name).unwrap();
    let like = |table, name_at, name: &str, other: &str, column| {
        let [to, from] = [name, other].map(|one| image.cell_at(table, named(table, name_at, one), column));
        let mut new = good.clone();
        new.copy_within(from, to.start);
        new
    };
    let (sdk, mut read) = (Sdk::find().unwrap(), FxHashMap::default());
    for (what, library) in [("as it is", good.clone()), ("two structs that lie in each other", like(meta::FIELD, 1, "Last", "Whole", 2)), ("two functions with one name", like(meta::METHOD, 3, "Twin", "Work", 3)),
        ("a number that isn't what the function says", like(meta::METHOD, 3, "Half", "Work", 4))] {
        let is_read;
        (read, is_read) = everybody_looks(&sdk, &program, library, None, read).unwrap_or_else(|one| panic!("{what}: {one}"));
        assert!(is_read, "{what}");
    }
}

/// Two libraries that are fine, each of them by itself. Only together do they lie: a class is below one that's below it, and an interface brings another one with it
/// that brings it again, with a longer type each time. The last one is no lie at all: a class can have a field of a type that grows like that.
#[test]
fn two_libraries_can_lie_together() {
    let dir = test_kept("together");
    let (sdk, mut read) = (Sdk::find().unwrap(), FxHashMap::default());
    let program = "public class Mine : Lie0.Left { public override int One() => base.One() + 1; } public class Has : Lie0.Goes<int> { }
public static class Program { public static int Of(Lie0.Left one) => one.One(); public static int Work() => Of(new Mine()) + new Lie0.Left().X; public static bool Is(object one) => one is Lie0.Left || one is Lie0.Goes<int>;
public static Lie0.Goes<int> Goes() => new Has(); public static string Text(Lie0.Goes<int> one) => one.ToString(); public static int Deep() => Lie0.Node<int>.Deep(new Lie0.Node<int>()); }";
    let left = |left: &str, goes: &str| format!("namespace Lie0 {{ public class Left{left} {{ public int X = 1; public virtual int One() => X; }} public interface Goes<T>{goes} {{ }}
public class Node<T> {{ public T It; public Node<Node<T>> Next; public static int Deep(Node<T> one) => one.Next == null ? 1 : Node<Node<T>>.Deep(one.Next) + 1; }} }}");
    let right = |right: &str, comes: &str| format!("namespace Lie1 {{ public class Right{right} {{ }} public interface Comes<T>{comes} {{ }} }}");
    let [plain, whole] = ["plain", "whole"].map(|one| dir.join(one));
    csharp(&plain, "Lie0.dll", &left("", ""), "-optimize+");
    csharp(&plain, "Lie1.dll", &right("", ""), "-optimize+");
    csharp(&plain, "Program.dll", program, "-optimize+ -r:Lie0.dll");
    csharp(&whole, "Lie0.dll", &left(" : Lie1.Right", " : Lie1.Comes<Goes<T>>"), "-optimize+ -r:../plain/Lie1.dll");
    csharp(&whole, "Lie1.dll", &right(" : Lie0.Left", " : Lie0.Goes<Comes<T>>"), "-optimize+ -r:../plain/Lie0.dll");
    let bytes = |folder: &Path, name: &str| std::fs::read(folder.join(name)).unwrap();
    for (what, folder) in [("apart", &plain), ("together", &whole)] {
        let is_read;
        (read, is_read) = everybody_looks(&sdk, &bytes(&plain, "Program.dll"), bytes(folder, "Lie0.dll"), Some(bytes(folder, "Lie1.dll")), read).unwrap_or_else(|one| panic!("{what}: {one}"));
        assert!(is_read, "{what}");
    }
}

/// Each of these rows is fine, but there are too many for one thing, or going through all of them takes for ever.
#[test]
fn libraries_with_too_much_of_one_kind() {
    let dir = test_kept("toomany");
    // The long text holds the signature of a function with 65,535 numbers as its inputs, and in front of it, how long that is
    let wide = format!("\\u01C0\\u0500\\uC000\\uFF00\\u01FF{}", "\\u0808".repeat(32_768));
    let many: String = (0..33_000).map(|one| format!("public static void M{one}<A, B>() {{ }}\n")).collect();
    csharp(&dir, "Many.dll", &format!("public static class Many {{ public const string Wide = \"{wide}\";\n{many} }}"), "-optimize+");
    let good = std::fs::read(dir.join("Many.dll")).unwrap();
    let image = Image::read(good.clone()).unwrap();
    let all_like = |table: u32, column: usize, value: &[u8]| {
        let mut new = good.clone();
        (1..=image.rows(table)).for_each(|row| new[image.cell_at(table, row, column)].copy_from_slice(&value[..image.cell_at(table, row, column).len()]));
        new
    };
    let wide = (1..=image.rows(meta::CONSTANT)).map(|row| image.blob_place(meta::CONSTANT, row, 2)).max_by_key(|one| one.len()).unwrap();
    for (what, library) in [
        ("66,000 type parameters of one function", all_like(meta::GENERIC_PARAM, 2, &good[image.cell_at(meta::GENERIC_PARAM, 1, 2)])),
        ("33,000 functions with 65,535 inputs each", all_like(meta::METHOD, 4, &((wide.start - image.places()[2].start) as u32).to_le_bytes())),
    ] {
        let why = Image::read(library).err();
        println!("{what}: {why:?}");
        assert!(why.is_some(), "{what}");
    }
}

/// Breaks a library at up to three places, wherever it is, and lets everybody look at it who ever looks at one: as the project's own code, and behind a program that
/// calls it. That has to end, and nobody may die of it. `SEED=7 ROUNDS=20000` goes on for longer, and `FROM=4164` begins there.
#[test]
fn a_library_can_say_anything() {
    let dir = test_kept("anything");
    csharp(&dir, "Lie0.dll", &library_to_break(), "-optimize+ -unsafe");
    let uses = r#"using Lie0; public class Mine : Below { public override int One() => base.One() + 1; }
public static class Program { public static int One(Above a) => a.One(); public static int Work() => One(new Mine()) + Tool.Add(1, 2) + new Pair<int, Above>(1, null).Turned().Second;
public static int Hold(Holder<Below> h) => h.Go(one => one.X) + Tool.Switch(Color.Red) + Tool.Same(3) + Below.S; public static int Sum() { var s = 0; foreach (var one in Tool.All()) s += one; return s; } public static string Text() => new Above().ToString() + new Both { F = 1 }.I + new Above.Inner.Deep().Z; }"#;
    csharp(&dir, "Program.dll", uses, "-optimize- -r:Lie0.dll");
    let [good, program] = ["Lie0.dll", "Program.dll"].map(|one| std::fs::read(dir.join(one)).unwrap());
    let sdk = Sdk::find().unwrap();
    let number = |name: &str, usual: u64| std::env::var(name).ok().and_then(|one| one.parse().ok()).unwrap_or(usual);
    let (seed, from, rounds) = (number("SEED", 1), number("FROM", 0), number("ROUNDS", 150));
    let image = Image::read(good.clone()).unwrap();
    let [names, _, blobs, tables] = image.places();
    let codes: Vec<usize> = (1..=image.rows(meta::METHOD)).filter_map(|row| Some(image.from(image.cell(meta::METHOD, row, 0))?.as_ptr() as usize - image.from(0x2000)?.as_ptr() as usize)).collect();
    let code_at = image.from(0x2000).unwrap().as_ptr() as usize - image.bytes().as_ptr() as usize;
    let (mut read, mut many, mut slowest) = (FxHashMap::default(), 0, (0.0, 0));
    // Only number 643 has shown that the code of a function can go on with values of another kind than it says (`fits`)
    let again = if std::env::var("ROUNDS").is_err() { 643..644 } else { 0..0 };
    for round in (from..from + rounds).chain(again) {
        let mut dice = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(seed.wrapping_mul(1_000_003).wrapping_add(round) + 1);
        let mut roll = |most: usize| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            (dice >> 11) as usize % most.max(1)
        };
        let mut broken = good.clone();
        for _ in 0..[1, 1, 2, 3][roll(4)] * (round > 0) as usize {
            let value = [0, 1, 2, 3, 4, 8, 0x0F, 0x12, 0x15, 0x1D, 0xC0, 0xDF, 0xFF, roll(256)][roll(14)] as u8;
            match roll(10) {
                // A cell gets what stands in another row of its table, or the number of any row
                0..=4 => {
                    let filled: Vec<u32> = (0..64).filter(|one| image.rows(*one) > 0).collect();
                    let table = filled[roll(filled.len())];
                    let column = roll(image.width(table));
                    let [one, other] = [0, 1].map(|_| image.cell_at(table, 1 + roll(image.rows(table) as usize) as u32, column));
                    if roll(2) == 0 {
                        broken.copy_within(other, one.start);
                    } else {
                        let value = (roll(200) as u32).to_le_bytes();
                        let size = one.len().min(4);
                        broken[one.start..one.start + size].copy_from_slice(&value[..size]);
                    }
                }
                5 => broken[tables.start + roll(tables.len())] = value,
                // Not the long text: nobody reads it
                6 => broken[blobs.start + roll(2000.min(blobs.len()))] = value,
                7 => broken[names.start + roll(names.len())] = value,
                _ => broken[code_at + codes[roll(codes.len())] + roll(40)] = value,
            }
        }
        eprintln!("SEED={seed} round {round}");
        let began = std::time::Instant::now();
        let (kept, is_read) = everybody_looks(&sdk, &program, broken, None, std::mem::take(&mut read)).unwrap_or_else(|one| panic!("SEED={seed}, round {round}: {one}"));
        read = kept;
        many += is_read as usize;
        slowest = if began.elapsed().as_secs_f64() > slowest.0 { (began.elapsed().as_secs_f64(), round) } else { slowest };
    }
    println!("{many} of {rounds} could be read, and the slowest took {:.2} s (round {})", slowest.0, slowest.1);
    assert!(rounds < 50 || many * 10 > rounds as usize, "only {many} of {rounds} could be read, so hardly anything was tried");
}

/// Nobody knows what a project installs that doesn't compile right now, and the functions that it leans on can run into that. What it has no name for, it can't do.
#[test]
fn what_broken_code_installs_is_open() {
    let dir = test_kept("beside");
    let needs = ["Loud", "Tool"];
    csharp(&dir, "Loud.dll", "using System; public static class Loud { public static void Begin() { AppDomain.CurrentDomain.ProcessExit += (a, b) => Console.WriteLine(1); } public static int Quiet() => 1; }", "-optimize+");
    csharp(&dir, "Tool.dll", "public static class Tool { public static int Work() => 1; }", "-optimize+");
    let base = "module Base\ntype Screen = System.Console\n// holds: uses exit\nlet leave (n: int) : int = exit n\n// holds: uses prints\nlet say () = printf \"a\"\n// holds: uses nothing\nlet text (one: float) = one.ToString()\n// holds: uses nothing\nlet own (n: int) = n + 1\n";
    let refs: String = needs.iter().map(|one| format!(r#"<Reference Include="{one}"><HintPath>{one}.dll</HintPath></Reference>"#)).collect();
    // What `Apps/App.fs` is, and which functions of `Base.fs` may run into it
    let ends = "AppDomain.CurrentDomain.ProcessExit.Add(fun _ -> printf \"LOUD\")";
    let all: Vec<(&str, String, &[&str])> = vec![
        ("finished", format!("open System\nlet start () = {ends}"), &["leave"]),
        ("not finished", format!("open System\nlet start () = {ends}\nlet half ("), &["leave"]),
        ("behind a text without an end", format!("open System\nlet half = \"\nlet start () = {ends}"), &["leave"]),
        ("a type that isn't there", format!("open System\nlet half (a: Nowhere) = a\nlet start () = {ends}"), &["leave"]),
        ("by another name", "type Words = System.Console\nlet start one = Words.SetOut one\nlet half (".into(), &["say"]),
        ("by a name from elsewhere", "let start one = Base.Screen.SetOut one\nlet half (".into(), &["say"]),
        ("a culture of its own", "type Mine() =\n  inherit System.Globalization.CultureInfo(\"en\")\nlet start () = System.Threading.Thread.CurrentThread.CurrentCulture <- Mine()\nlet half (".into(), &["text", "say", "leave"]),
        ("out of a library", "let start () = Loud.Begin ()\nlet half (".into(), &["leave"]),
        ("nothing of that", "let start () = System.Console.WriteLine(\"a\", System.Globalization.CultureInfo.CurrentCulture)\nlet work () = Tool.Work() + Loud.Quiet()\nlet half (".into(), &[]),
    ];
    for (what, text, open) in all {
        let here = dir.join("here");
        _ = std::fs::remove_dir_all(&here);
        fsproj(&here.join("Base/Base.fsproj"), r#"<Compile Include="Base.fs" />"#);
        std::fs::write(here.join("Base/Base.fs"), base).unwrap();
        for one in needs {
            std::fs::copy(dir.join(format!("{one}.dll")), here.join(format!("{one}.dll"))).unwrap();
        }
        fsproj(&here.join("App.fsproj"), &format!(r#"<Compile Include="App.fs" /><ProjectReference Include="Base/Base.fsproj" />{refs}"#));
        std::fs::write(here.join("App.fs"), format!("module App\n{text}\n")).unwrap();
        let look = Dotnet.open(&here, &kept()).look(&[], &[]);
        assert_eq!(look.troubles.iter().any(|one| !one.is_note), what != "finished", "{what}: {:?}", look.troubles);
        let said = told(&look);
        for one in ["leave", "say", "text", "own"] {
            assert_eq!(said[one], if open.contains(&one) { "open" } else { "kept" }, "{what}: {one}, {said:?}");
        }
        // Whoever asks about it alone asks about a library, and who knows what others do beside it
        let alone = told(&Dotnet.open(&here.join("Base"), &kept()).look(&[], &[]));
        assert!(["leave", "say", "text", "own"].iter().all(|one| alone[*one] == "kept"), "{what}: {alone:?}");
    }
}

/// A source file can say that it has thousands of millions of bytes, and take no room at all. Only that one counts as not read, and we say so.
#[cfg(unix)]
#[test]
fn a_source_file_that_lies() {
    let dir = test_kept("huge");
    let before = "module Before\n// holds: uses nothing\n// holds: gives 1..=1\nlet own () : int = 1\n// holds: uses prints\nlet say () = printf \"a\"\n";
    for what in ["huge", "pipe"] {
        let here = dir.join(what);
        fsproj(&here.join("App.fsproj"), r#"<Compile Include="Before.fs" /><Compile Include="Lies.fs" /><Compile Include="Behind.fs" />"#);
        std::fs::write(here.join("Before.fs"), before).unwrap();
        std::fs::write(here.join("Behind.fs"), "module Behind\n// holds: uses nothing\nlet later () = 1\n").unwrap();
        if what == "huge" {
            std::fs::File::create(here.join("Lies.fs")).unwrap().set_len(1 << 40).unwrap();
        } else {
            assert!(std::process::Command::new("mkfifo").arg(here.join("Lies.fs")).status().unwrap().success());
        }
        let look = Dotnet.open(&here, &kept()).look(&[], &[]);
        let troubles: Vec<(&str, bool)> = look.troubles.iter().map(|one| (&*one.file, one.what.starts_with("this file wasn't read: it"))).collect();
        assert_eq!(troubles, [("Lies.fs", true)], "{:?}", look.troubles);
        assert!(look.sources.iter().any(|one| &*one.file == "Lies.fs"));
        let said = told(&look);
        // It could have put something in the place of the console
        assert_eq!([&*said["own"], &*said["say"], &*said["later"]], ["kept ok", "open", "open"], "{what}");
        // Alone, and out of a script
        std::fs::write(here.join("Loads.fsx"), "#load \"Before.fs\" \"Lies.fs\"\n// holds: uses nothing\nlet loaded () = 1\n").unwrap();
        for (file, line) in [("Lies.fs", 0), ("Loads.fsx", 1)] {
            let look = Dotnet.open(&here.join(file), &kept()).look(&[], &[]);
            assert!(!look.troubles.is_empty() && look.troubles.iter().all(|one| (&*one.file, one.line) == (file, line)), "{file}: {:?}", look.troubles);
            assert!(told(&look).values().all(|one| one.starts_with("open")), "{file}: {:?}", told(&look));
        }
        // The compiler opens a file by itself if a source file names it
        let key = here.join("Lies.fs").canonicalize().unwrap();
        fsproj(&here.join("Signed/Signed.fsproj"), r#"<Compile Include="Signed.fs" />"#);
        std::fs::write(here.join("Signed/Signed.fs"), format!("module Signed\n[<assembly: System.Reflection.AssemblyKeyFile({:?})>]\ndo ()\n// holds: uses nothing\nlet signed () = 1\n", key.display().to_string())).unwrap();
        let begun = std::time::Instant::now();
        let look = Dotnet.open(&here.join("Signed"), &kept()).look(&[], &[]);
        assert!(look.troubles.iter().any(|one| one.what.contains("could not be opened")) && begun.elapsed().as_secs() < 60, "{what}: {:?} {:?}", look.troubles, begun.elapsed());
    }
}

/// The compiler can die over one project. The others keep their answers.
#[test]
fn one_project_that_breaks_the_compiler() {
    let dir = test_kept("breaks");
    let code = |name: &str, more: &str| format!("module {name}\n// holds: uses nothing\n// holds: gives 1..=1\nlet own{name} () : int = 1\n{more}");
    // It calls itself for each of them, and has no more room at some point
    let deep = format!("let all (x: int{}) = 1\n", " list".repeat(40_000));
    for (name, more) in [("Fine", ""), ("Deep", &deep)] {
        std::fs::write(dir.join(format!("{name}.fs")), code(name, more)).unwrap();
        fsproj(&dir.join(format!("{name}.fsproj")), &format!(r#"<Compile Include="{name}.fs" />"#));
    }
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    let troubles: Vec<(&str, &str)> = look.troubles.iter().map(|one| (&*one.file, &*one.what)).collect();
    assert_eq!(troubles, [("Deep.fsproj", "the F# compiler has stopped without an answer")]);
    assert_eq!(told(&look)["ownFine"], "kept ok");
    assert!(look.sources.iter().any(|one| &*one.file == "Deep.fs"));
    // Each of them can take minutes. After two, nobody tries the others, and the good one comes first here
    for one in 0..6 {
        let name = format!("Late{one}");
        std::fs::write(dir.join(format!("{name}.fs")), code(&name, &deep)).unwrap();
        fsproj(&dir.join(format!("{name}.fsproj")), &format!(r#"<Compile Include="{name}.fs" />"#));
    }
    std::fs::remove_file(dir.join("Deep.fsproj")).unwrap();
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    let count = |what: &str| look.troubles.iter().filter(|one| one.what.contains(what)).count();
    assert_eq!([count("has stopped without an answer"), count("never got through with 2 others")], [2, 4], "{:?}", look.troubles);
    assert_eq!(told(&look)["ownFine"], "kept ok");
}

/// It can also go on for years. Whatever it knew by then is told all the same.
#[test]
fn the_compiler_has_a_limit() {
    let dir = std::path::absolute(test_kept("limit")).unwrap();
    // Each of these has a type that's as long as that of the one before by itself
    let slow = ["module Slow", "let f0 x = x, x", "let f1 x = f0 (f0 x)", "let f2 x = f1 (f1 x)", "let f3 x = f2 (f2 x)", "let f4 x = f3 (f3 x)", "let f5 x = f4 (f4 x)", ""].join("\n");
    let sdk = Sdk::find().unwrap();
    for (code, seconds, is_late) in [(&*slow, 1, true), ("module Slow\nlet one () = 1\n", Compiler::SECONDS, false)] {
        std::fs::write(dir.join("Slow.fs"), code).unwrap();
        let plan = project::plan(&dir.join("Slow.fs"), &sdk).unwrap();
        let kept = std::path::absolute(kept()).unwrap();
        let core = plan.all[0].core.find(&sdk, &kept, &mut None).0;
        let built = Compiler::start(&sdk, &kept, seconds).unwrap().compile(&sdk, &plan.all[0], &core, &[]).unwrap();
        assert_eq!((built.said["stopped"] == true, built.program.is_empty()), (is_late, is_late), "{}", built.said["errors"]);
        assert!(!is_late || built.said["errors"][0][2] == "the F# compiler had no answer after many minutes", "{}", built.said["errors"]);
    }
}

/// MSBuild opens whatever has one of these names, and waits for ever if it's a pipe. Who else is there doesn't have to wait, and it's said which file it was.
#[cfg(unix)]
#[test]
fn files_that_msbuild_finds_by_itself() {
    let dir = test_kept("found");
    let code = |name: &str| format!("module {name}\n// holds: uses nothing\nlet own{name} () = 1\n");
    for (at, name) in ["Directory.Build.props", "Directory.Build.targets", "Directory.Packages.props", "global.json", "obj/App.fsproj.nuget.g.props", "obj/App.fsproj.x.targets", "App.fsproj.user", "App.fsproj"].into_iter().enumerate() {
        let here = dir.join(at.to_string());
        std::fs::create_dir_all(here.join("in/obj")).unwrap();
        for one in ["App", "Beside"] {
            std::fs::write(here.join(format!("in/{one}.fs")), code(one)).unwrap();
            // Without a condition, nobody would ask MSBuild
            fsproj(&here.join(format!("in/{one}.fsproj")), &format!(r#"<Compile Include="{one}.fs" Condition="'$(Some)' == ''" />"#));
        }
        // The first four count for all that lies below them
        let (place, is_for_all) = (if at < 4 { here.join(name) } else { here.join("in").join(name) }, at < 4);
        _ = std::fs::remove_file(&place);
        assert!(std::process::Command::new("mkfifo").arg(&place).status().unwrap().success());
        let look = |file: &str| Dotnet.open(&here.join(file), &kept()).look(&[], &[]);
        let all = look("in");
        let wanted = if name == "App.fsproj" { "it isn't an ordinary file".to_string() } else { format!("{} can't be read: it isn't an ordinary file", if is_for_all { std::path::absolute(&place).unwrap().display().to_string() } else { name.into() }) };
        assert_eq!(all.troubles.iter().map(|one| (&*one.file, &*one.what, one.is_note)).collect::<Vec<_>>(), [("App.fsproj", &*wanted, false)]);
        assert_eq!(told(&all).get("ownBeside").map(|one| &**one), if is_for_all { None } else { Some("kept") }, "{name}");
        // A folder with that name is nothing that anybody reads. Only for the `.user`, MSBuild itself doesn't look whether it's one, and a build fails as well
        std::fs::remove_file(&place).unwrap();
        if !name.starts_with("App.fsproj") {
            std::fs::create_dir(&place).unwrap();
            assert_eq!(told(&look("in")).len(), 2, "{name}");
        }
    }
}

/// A project file that nobody can read costs its own answers, and not those of the others beside it.
#[test]
fn one_project_file_that_nobody_can_read() {
    let dir = test_kept("unreadable");
    for name in ["Good", "Torn", "Strange", "Empty"] {
        std::fs::write(dir.join(format!("{name}.fs")), format!("module {name}\n// holds: uses nothing\nlet own{name} () = 1\n")).unwrap();
        fsproj(&dir.join(format!("{name}.fsproj")), &format!(r#"<Compile Include="{name}.fs" />"#));
    }
    let change = |name: &str, old: &str, new: &str| {
        let file = dir.join(format!("{name}.fsproj"));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(old));
        std::fs::write(file, text.replace(old, new)).unwrap();
    };
    change("Torn", "</Project>", "</Proj");
    change("Strange", "Microsoft.NET.Sdk", "Some.Other.Sdk/1.0.0");
    change("Empty", r#"<Compile Include="Empty.fs" />"#, "");
    let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
    let mut files: Vec<(&str, bool)> = look.troubles.iter().map(|one| (&*one.file, one.is_note)).collect();
    files.sort();
    assert_eq!(files, [("Empty.fsproj", false), ("Strange.fsproj", false), ("Torn.fsproj", false)], "{:?}", look.troubles);
    assert_eq!(told(&look)["ownGood"], "kept");
}

/// More can happen to a file than that nobody has written its end: one letter changes, the disk is full, or somebody copies the folder.
#[test]
fn what_the_compiler_has_made_counts_only_if_it_is_whole() {
    let top = Passing::new(&std::env::temp_dir().join("holds-tests"));
    let file = top.0.join("0123456789abcdef");
    let built = Built { mark: 7, said: serde_json::json!({ "errors": [], "files": [{ "file": "A.fs", "comments": "uses nothing, gives 1..=12" }] }), program: vec![1, 0, 3], pdb: vec![10, 5] };
    built.keep(&top.0, &top.0, &file).unwrap();
    let same = |one: &Built| (one.mark, &one.said, &one.program, &one.pdb) == (built.mark, &built.said, &built.program, &built.pdb);
    assert!(Built::read(&file).is_some_and(|one| same(&one)));
    let whole = std::fs::read(&file).unwrap();
    for at in 0..whole.len() {
        let mut other = whole.clone();
        other[at] ^= 1;
        for (how, bytes) in [("nothing from there on", &whole[..at]), ("another letter", &other), ("zeros from there on", &[&whole[..at], &vec![0; whole.len() - at]].concat())] {
            std::fs::write(&file, bytes).unwrap();
            assert!(Built::read(&file).is_none(), "{how}, at {at} of {}: {}", whole.len(), String::from_utf8_lossy(bytes));
        }
    }
    std::fs::write(&file, [&whole[..], b"1"].concat()).unwrap();
    assert!(Built::read(&file).is_none(), "one letter too many");
}

/// What F# itself has isn't the same for each project: `use` closes something with a `DisposeAsync` only since there's .NET Core 3, and the library beside the
/// compiler doesn't know that. It would be an error, and no function of the project would have an answer.
#[test]
fn a_project_gets_the_library_of_its_build() {
    let dir = std::path::absolute(test_kept("core")).unwrap();
    const CODE: &str = "module App\nlet wait (one: System.Collections.Generic.IAsyncEnumerable<int>) =\n    task {\n        use all = one.GetAsyncEnumerator()\n        return! all.MoveNextAsync()\n    }\n// holds: uses nothing\nlet own (x: int) = x + 1\n";
    let project = |name: &str, target: &str, more: &str| {
        std::fs::create_dir_all(dir.join(name).join("obj")).unwrap();
        std::fs::write(dir.join(name).join("App.fs"), CODE).unwrap();
        std::fs::write(dir.join(name).join("App.fsproj"), format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>{target}</TargetFramework>{more}</PropertyGroup><ItemGroup><Compile Include="App.fs" /></ItemGroup></Project>"#)).unwrap();
    };
    let says = |name: &str| {
        let look = Dotnet.open(&dir.join(name), &kept()).look(&[], &[]);
        (told(&look).remove("own").unwrap(), look.troubles.iter().map(|one| one.what.clone()).collect::<Vec<_>>().join("; "))
    };
    let fine = || ("kept".to_string(), String::new());
    // `LangVersion` needs MSBuild, and nothing else does
    for (name, target, more) in [("new", "net10.0", ""), ("old", "net8.0", ""), ("asked", "net10.0", "<LangVersion Condition=\"true\">latest</LangVersion>"), ("standard", "netstandard2.1", "")] {
        project(name, target, more);
        assert_eq!(says(name), fine(), "{name}");
    }
    std::fs::write(dir.join("Alone.fs"), CODE).unwrap();
    assert_eq!(says("Alone.fs"), fine());
    // There it's an error for a build as well, and for F#'s own runner of scripts
    project("oldest", "netstandard2.0", "");
    std::fs::write(dir.join("script.fsx"), CODE).unwrap();
    for name in ["oldest", "script.fsx"] {
        let (own, why) = says(name);
        assert!(own == "open" && why.contains("is not compatible with the type 'System.IDisposable'"), "{name}: {own} {why}");
    }
    // What `dotnet restore` has found counts, and nothing else. Here it's the one for any .NET
    let sdk = Sdk::find().unwrap();
    let all = dir.join("packages");
    std::fs::create_dir_all(all.join("fsharp.core/9.0.1/lib/netstandard2.0")).unwrap();
    let library = all.join("fsharp.core/9.0.1/lib/netstandard2.0/FSharp.Core.dll");
    std::fs::copy(sdk.fsharp.join("FSharp.Core.dll"), &library).unwrap();
    project("restored", "net10.0", "");
    let file = serde_json::json!({ "lib/netstandard2.0/FSharp.Core.dll": {} });
    let assets = serde_json::json!({
        "packageFolders": { all.to_str().unwrap(): {} },
        "targets": { "net10.0": { "FSharp.Core/9.0.1": { "type": "package", "compile": file, "runtime": file } } },
        "libraries": { "FSharp.Core/9.0.1": { "type": "package", "path": "fsharp.core/9.0.1" } },
    });
    std::fs::write(dir.join("restored/obj/project.assets.json"), assets.to_string()).unwrap();
    assert!(says("restored").1.contains("is not compatible"), "{:?}", says("restored"));
    // Nobody can read that one
    std::fs::write(&library, &std::fs::read(&library).unwrap()[..100_000]).unwrap();
    let (own, why) = says("restored");
    assert!(own == "open" && why.contains("FSharp.Core.dll that it gets built with can't be read"), "{own} {why}");
}

/// A project can have as many targets as it likes, lean on as many others, and write any number behind `net`. Each question to MSBuild is a program of its own.
#[cfg(unix)]
#[test]
fn a_project_with_too_much_of_everything() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::path::absolute(test_kept("toomuch")).unwrap();
    let put = |name: &str, text: &str| {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    };
    // A number that somebody would count up to, and an error is fine as well
    for target in ["net4000000000.0", "net4294967295.4294967295", "netstandard4000000000.0", "netcoreapp4000000000.1", "net99999999999999999999.0", "net8.0-windows4294967295.0", "net5.", "net.", "net-", "netstandard", "4.8", "net4444444444444"] {
        put("number/A.fs", "module A\n// holds: uses nothing\nlet own () = 1\n");
        put("number/A.fsproj", &format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>{target}</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /></ItemGroup></Project>"#));
        let look = Dotnet.open(&dir.join("number"), &kept()).look(&[], &[]);
        assert_eq!(told(&look).get("own").map(|one| &**one), Some("kept"), "{target}: {:?}", look.troubles);
    }
    // It looks like MSBuild, and says when it begins and when it ends
    let (log, fake) = (dir.join("log"), dir.join("dotnet"));
    let said = serde_json::json!({ "Properties": { "TargetFramework": "net10.0" }, "Items": { "Compile": [{ "FullPath": dir.join("number/A.fs") }] } });
    put("dotnet", &format!("#!/bin/sh\necho begins >> '{0}'\nsleep 0.1\necho ends >> '{0}'\necho '{said}'\n", log.display()));
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let sdk = Sdk { dotnet: fake, ..Sdk::find().unwrap() };
    let most = |what: &str| {
        let lines = std::fs::read_to_string(&log).unwrap();
        std::fs::remove_file(&log).unwrap();
        let (mut now, mut most) = (0, 0);
        for one in lines.lines() {
            now += if one == "begins" { 1 } else { -1 };
            most = most.max(now);
        }
        assert!(lines.lines().count() >= 60 && most <= 8, "{what}: {most} at once of {}", lines.lines().count() / 2);
    };
    let targets: Vec<String> = (0..40).map(|one| format!("net10.0-windows10.0.{one}")).collect();
    put("targets/A.fsproj", &format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFrameworks>{}</TargetFrameworks></PropertyGroup></Project>"#, targets.join(";")));
    let with_targets = serde_json::json!({ "Properties": { "TargetFramework": "net10.0", "TargetFrameworks": targets.join(";") }, "Items": { "Compile": [{ "FullPath": dir.join("number/A.fs") }] } });
    let script = std::fs::read_to_string(&sdk.dotnet).unwrap();
    std::fs::write(&sdk.dotnet, script.replace(&said.to_string(), &with_targets.to_string())).unwrap();
    project::plan(&dir.join("targets"), &sdk).unwrap();
    most("targets");
    std::fs::write(&sdk.dotnet, &script).unwrap();
    let others: String = (0..40).map(|one| format!("<ProjectReference Include=\"../L{one}/L{one}.fsproj\" />")).collect();
    (0..40).for_each(|one| put(&format!("L{one}/L{one}.fsproj"), "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup Condition=\"true\" /></Project>"));
    put("others/A.fs", "module A\n");
    put("others/A.fsproj", &format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" />{others}</ItemGroup></Project>"#));
    project::plan(&dir.join("others"), &sdk).unwrap();
    most("others");
    // One that never has an answer is enough to know how that goes on, and nobody keeps an answer without an end
    let forever = |what: &str| {
        put("dotnet", &format!("#!/bin/sh\necho begins >> '{}'\n{what}\n", log.display()));
        let (sdk, begun) = (Sdk { dotnet: sdk.dotnet.clone(), seconds: 2, ..Sdk::find().unwrap() }, std::time::Instant::now());
        let why = project::plan(&dir.join("others"), &sdk).err().map(|one| one.what);
        let many = std::fs::read_to_string(&log).unwrap().lines().count();
        std::fs::remove_file(&log).unwrap();
        assert!(begun.elapsed().as_secs() < 30, "{what}: {:?}", begun.elapsed());
        (many, why)
    };
    let (many, _) = forever("exec sleep 300");
    assert!((1..=10).contains(&many), "{many} questions, and none has an answer");
    forever("exec yes");
    put("endless/A.fsproj", r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>$(Any)net10.0</TargetFramework></PropertyGroup></Project>"#);
    let why = project::plan(&dir.join("endless"), &sdk).unwrap_err().what;
    assert!(why.contains("longer than 64 MB"), "{why}");
    // Nobody waits for hundreds of targets, and nobody goes that deep
    let many: Vec<String> = (0..400).map(|one| format!("net10.0-windows10.0.{one}")).collect();
    put("many/A.fsproj", &format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFrameworks>{}</TargetFrameworks></PropertyGroup><ItemGroup><Compile Include="../number/A.fs" /></ItemGroup></Project>"#, many.join(";")));
    let why = project::plan(&dir.join("many"), &Sdk::find().unwrap()).unwrap_err().what;
    assert!(why.contains("400 targets"), "{why}");
    for one in 0..30_000 {
        put(&format!("row/P{one}/P.fsproj"), &format!(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><Compile Include="A.fs" /><ProjectReference Include="../P{}/P.fsproj" /></ItemGroup></Project>"#, one + 1));
    }
    let why = project::plan(&dir.join("row/P0"), &Sdk::find().unwrap()).unwrap_err().what;
    assert!(why.contains("lean on each other in a row"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The part that asks the compiler lies in the cache as well. Whatever has happened to it, it gets made anew, and nobody has to delete anything by hand.
#[test]
fn a_damaged_compiler_gets_made_anew() {
    let dir = std::path::absolute(test_kept("anew")).unwrap();
    std::fs::write(dir.join("One.fs"), "module One\nlet one () = 1\n").unwrap();
    let sdk = Sdk::find().unwrap();
    let plan = project::plan(&dir.join("One.fs"), &sdk).unwrap();
    let kept = dir.join("kept");
    let works = || {
        let core = plan.all[0].core.find(&sdk, &kept, &mut None).0;
        Compiler::start(&sdk, &kept, Compiler::SECONDS).unwrap().compile(&sdk, &plan.all[0], &core, &[]).unwrap().said["errors"].clone()
    };
    assert_eq!(works(), serde_json::json!([]));
    let mut files = vec![];
    let mut todo = vec![kept.join("dotnet")];
    while let Some(one) = todo.pop() {
        if one.is_dir() { todo.extend(std::fs::read_dir(one).unwrap().map(|one| one.unwrap().path())) } else { files.push(one) }
    }
    assert!(!files.is_empty());
    for file in files {
        let whole = std::fs::read(&file).unwrap();
        let mut other = whole.clone();
        other[whole.len() / 2] ^= 1;
        for (how, bytes) in [("nothing in it", vec![]), ("half of it", whole[..whole.len() / 2].to_vec()), ("another letter", other)] {
            std::fs::write(&file, &bytes).unwrap();
            assert_eq!(works(), serde_json::json!([]), "{how}: {}", file.display());
            assert!(std::fs::read(&file).unwrap() != bytes, "{how}: {} is still damaged", file.display());
        }
    }
}

/// For looking at it: `NAMES="Version GenerateAssemblyInfo" ./test.sh where_names_lead --ignored --nocapture`. Without names, all those that .NET's own files ask for.
#[test]
#[ignore = "only shows something"]
fn where_names_lead() {
    let dir = test_kept("leads");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("P.fsproj"), "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>").unwrap();
    let sdk = Sdk::find().unwrap();
    let own = sdk.fsharp.parent().unwrap();
    let out = sdk.command().env("MSBuildSDKsPath", own.join("Sdks")).env("MSBuildExtensionsPath", own.join("")).arg("exec").arg(own.join("MSBuild.dll")).arg(dir.join("P.fsproj")).args(["-nologo", "-preprocess"]).output().unwrap();
    let its = targets::its_own(&String::from_utf8_lossy(&out.stdout), &project::real(sdk.dotnet.parent().unwrap()));
    let begun = std::time::Instant::now();
    let reach = reach::Reach::of(&its).unwrap();
    println!("{} files, {:?}", its.len(), begun.elapsed());
    let named: Vec<String> = std::env::var("NAMES").map(|one| one.split_whitespace().map(|one| one.to_lowercase()).collect()).unwrap_or_else(|_| reach.names().map(|one| one.trim_start_matches(['$', '@']).to_string()).collect());
    for one in named {
        for kind in ["$", "@"] {
            let name = format!("{kind}{one}");
            if reach.is_asked(&name) {
                println!("{name}\t{:?}{}", reach.leads(&name), if reach.is_order(&name) { "\torder" } else { "" });
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// For `handover/dotnet/real_projects`: what each build of a project gets, as `holds` sees it, one JSON object each. `PLAN_OF=FOLDER`.
#[test]
#[ignore = "only shows something"]
fn what_a_project_gets() {
    let Some(folder) = std::env::var_os("PLAN_OF") else { return };
    match project::plan(Path::new(&folder), &Sdk::find().unwrap()) {
        Err(why) => println!("{}", serde_json::json!({ "failed": why.what })),
        Ok(plans) => {
            for one in &plans.all {
                let leans: Vec<&String> = one.leans.iter().map(|at| &plans.all[*at].name).collect();
                println!("{}", serde_json::json!({ "file": one.file, "target": one.target, "release": one.is_release, "args": one.args, "files": one.files, "libraries": one.others, "runs": one.runs, "leans": leans, "core": format!("{:?}", one.core), "friends": one.friends, "odd": one.odd, "hidden": one.hidden, "read only": one.is_only_read }));
            }
            plans.troubles.iter().for_each(|one| println!("{}", serde_json::json!({ "trouble": one.what, "note": one.is_note })));
        }
    }
}
