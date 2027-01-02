"""Rust for the kit."""
import glob, os
import base
ENDING, MAIN, ALLOWED = ".rs", "main.rs", "waits, threads, clock"


def project(top, files):
    base.write(top, files); return ["."] if "Cargo.toml" in files else [MAIN] if MAIN in files else sorted(files)
def build(top):
    """With the compiler alone. A build for a release doesn't look for sums that are too big, and one for trying out has `debug_assert`, so both can show."""
    main = "src/main.rs" if os.path.exists(top + "/Cargo.toml") else MAIN; os.makedirs(top + "/out", exist_ok=True); how = ["rustc", "--edition=2021", "-Awarnings", "-Coverflow-checks=off", "-Cdebug-assertions=on"]; beside = sorted(one.split("/")[-3] for one in glob.glob(top + "/*/src/lib.rs"))
    for name, more in [(one, ["--crate-type=lib", "-o", f"out/lib{one}.rlib", f"{one}/src/lib.rs"]) for one in beside] + [("main", ["-o", "out/main", main, *[f"--extern={one}=out/lib{one}.rlib" for one in beside]])]:
        number, out, err = base.call([*how, "--crate-name=" + name, *more], 120, cwd=top)
        if number: return err or "no reason"
    return ""
def compiles(top, files): number, out, err = base.call(["rustc", "--edition=2021", "-Awarnings", "--crate-type=lib", "--emit=metadata", "-o", top + "-out", files[0]], cwd=top); return "" if number == 0 else err or "no reason"
def command(top): return [top + "/out/main"]
def cases(files, parts):
    """The files of a project with cases, and a `main` that calls PART with each NUMBER. What lies in a folder isn't built."""
    modules = [one[:-3] for one in sorted(files) if one.endswith(".rs") and "/" not in one]; calls = "".join(f'            "{part}" => {os.path.basename(file)[:-3]}::{callee}(n),\n' for part, (callee, file) in parts.items())
    files["main.rs"] = "".join(f"mod {one};\n" for one in modules) + "fn main() {\n    let words: Vec<String> = std::env::args().skip(1).collect();\n    for n in words.iter().skip(1).map_while(|one| one.parse::<i32>().ok()) {\n        println!(\"={}\", match words[0].as_str() {\n" + calls + "            _ => 0,\n        });\n    }\n}\n"
    crate = '[package]\nname = "NAME"\nversion = "0.1.0"\nedition = "2021"\n'; beside = sorted({one.split("/")[0] for one in files if one.endswith("/src/lib.rs")}); files = {one if one.split("/")[0] in beside else os.path.normpath("src/" + one): text for one, text in files.items()}
    files["Cargo.toml"] = crate.replace("NAME", "main") + ("\n[workspace]\n\n[dependencies]\n" + "".join(f'{one} = {{ path = "{one}" }}\n' for one in beside)) * bool(beside); return files | {f"{one}/Cargo.toml": crate.replace("NAME", one) for one in beside}
def apart(files):
    """The first of these files in a crate of its own: the other one may break then, and this one still compiles."""
    if any("crate::begins" in text for one, text in files.items() if one == "asked.rs"): return None
    return {"asked/src/lib.rs": files["asked.rs"]} | {one: text.replace("crate::asked::", "asked::") for one, text in files.items() if one != "asked.rs"}
def finish(blocks):
    """What the program around the functions does with rooms, in the words of this kind of room."""
    put = lambda room, value: (blocks["put"][0] if isinstance(blocks["put"], list) else blocks["put"]).format(r=room, t=value, y="y")
    blocks.update(change=" ".join(put(one, "@loud@") for one in ("KEPT.get()", "HOLD.get()", "still()")), reset=put("still()", "@quiet@"), look=(blocks["get"][0] if isinstance(blocks["get"], list) else blocks["get"]).format(r="r"), **{"put one": put("r", "t")}, make=blocks["make"].format(t="t"), inner=blocks["R"].removeprefix("&'static "))


# Code as people write it, to see how much gets decided
EVERYDAY = ["examples/rust/app", "examples/rust/records", "examples/rust/suite"]
BLOCKS = {
    "instead of p": "@loud@", "instead of b": "@as raw@", "room of its own": "", "tables": "static TABLE: LazyLock<[Holder; 2]> = LazyLock::new(|| { let one = made(@quiet@); [Holder::new(one), Holder::new(one)] });\nfn table() -> [@R@; 2] { [TABLE[0].get(), TABLE[1].get()] }\nfn still() -> @R@ { TABLE[0].get() }", "K": "&'static (dyn Fn(@R@) + Sync)", "K of": "&",
    "reads": "reading({r})", "writes": "writing({r}, {t})", "comment": "// holds: {}", "nothing": "", "types": {"T": "@T@", "R": "@R@", "H": "&'static Holder", "Q": "&'static (dyn Asked + Sync)", "K": "@K@", "N": "i32", "B": "&'static usize", None: "()"}, "param": "{x}: {type}", "between": ", ",
    "function": "fn {f}({params}) -> {gives} {{\n    {body}\n}}", "asked": "fn {f}({params}) -> i32 {{\n    {body}\n}}",
    "calls": [(".*", None, "{f}({args})"), (".*", "let {x} = || {f}({args});", "{x}()"), (".*>N", "let {x}: Box<dyn Fn() -> i32> = Box::new(move || {f}({args}));", "{x}()"), (".*>[TRHN]", None, "Some(1).map(|_| {f}({args})).unwrap()"),
        ("R>", None, "apply({f}, {args})"), ("R>N", None, "ask(&{f}, {args})"), ("R>N", None, "std::iter::once({args}).map({f}).sum::<i32>()")], "name": "let {x}: {type} = {e};", "do": "{e};",
    "first": "@quiet@", "kept": "KEPT.get()", "still": "still()", "in": "{h}.get()", "table": ["table()[({n} & 1) as usize]", "table()[1]"], "either": "(if {n} > 3 {{ {r} }} else {{ {s} }})",
    "put in": "{h}.set({r});", "keep": ["KEPT.set({r});", "keeps({r});"], "hand": "{k}({r});", "callback": "let {x}: @K@ = @K of@keeps;", "act": "{q}.run();",
    "library": ["{q}.to_string();", "[2, 1].sort_by(|_, _| {q}.order());", "Some(1).map(|_| {q}.run());", "drop(Given({q}));", "let _ = format!(\"{{:>5}}\", {q});", "vec![1, 2].retain(|_| {q}.order().is_eq());", "std::iter::repeat_with(|| {q}.run()).take(2).count();"],
    "holder": "let {x}: &'static Holder = Box::leak(Box::new(Holder::new({r})));", "room": "let {x}: @R@ = {r};", "value": "let {x}: @T@ = {t};", "give": "return {e};", "throw": "std::panic::resume_unwind(Box::new(1));",
    "if": "if {n} > 3 {{\n    {body}\n}}", "loop": "for {x} in 0..2 {{\n    {body}\n}}", "closure": ["let {x} = || {{\n    {body}\n}};\n{x}();", "[1].iter().for_each(|_| {{\n    {body}\n}});"],
    "catch": "let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{\n    {body}\n}}));", "finally": "let {x} = Later(|| {{\n    {body}\n}});\ndrop({x});",
    "between all": ", ", "entry": "{f}",
}
LOUD = "println!(\"LOUD\");"
KINDS = {
    "code": {"raw": ["unsafe {{ std::mem::transmute::<usize, fn() -> i32>(*{b}) }}", "unsafe {{ Either {{ n: *{b} }}.f }}", "unsafe {{ *({b} as *const usize as *const fn() -> i32) }}"], "as raw": "p as usize", "T": "fn() -> i32", "quiet": "(quiet as fn() -> i32)", "loud": "(loud as fn() -> i32)", "use": ["({t})()", "Some({t}).map(|one| one()).unwrap()", "std::iter::once({t}).map(|one| one()).sum::<i32>()"], "what": "#[derive(Clone, Copy)]\nunion Either { n: usize, f: fn() -> i32 }\nfn quiet() -> i32 { 1 }\nfn loud() -> i32 { " + LOUD + " 5 }"},
    "number": {"given p": "words[w + 3]", "given b": "words[w + 4] as usize", "raw": "(*{b} as i32)", "as raw": "p as usize", "T": "i32", "quiet": "1", "loud": "5", "use": ["{t}", "{t}.max(0)"], "what": ""},
    "object": {"as raw": "0", "T": "&'static (dyn std::fmt::Display + Sync)", "quiet": "(&\"a\" as &'static (dyn std::fmt::Display + Sync))", "loud": "(&Loud as &'static (dyn std::fmt::Display + Sync))", "use": ["({t}.to_string().len() as i32)", "(format!(\"{{}}\", {t}).len() as i32)"],
        "what": "struct Loud;\nimpl std::fmt::Display for Loud { fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result { " + LOUD + " out.write_str(\"loud\") } }"},
    "closure": {"as raw": "0", "T": "&'static (dyn Fn() -> i32 + Sync)", "quiet": "(&quiet as &'static (dyn Fn() -> i32 + Sync))", "loud": "(&loud as &'static (dyn Fn() -> i32 + Sync))", "use": ["{t}()", "Some({t}).map_or(0, |one| one())", "[1].iter().map(|_| {t}()).sum::<i32>()"], "what": "fn quiet() -> i32 { 1 }\nfn loud() -> i32 { " + LOUD + " 5 }"},
}
ROOMS = {
    "mutex": {"R": "&'static Mutex<@T@>", "tables": "static ONE: Mutex<@T@> = Mutex::new(@quiet@);\nstatic TABLE: [&Mutex<@T@>; 2] = [&ONE, &ONE];\nfn still() -> @R@ { TABLE[0] }", "table": ["TABLE[({n} & 1) as usize]", "TABLE[1]"], "make": "Box::leak(Box::new(Mutex::new({t})))", "new": "let {x}: @R@ = Box::leak(Box::new(Mutex::new({t})));", "put": ["{{ let {y} = {t}; *{r}.lock().unwrap() = {y}; }}", "{{ let {y} = {t}; let _ = std::mem::replace(&mut *{r}.lock().unwrap(), {y}); }}"],
        "get": "{{ let one = *{r}.lock().unwrap(); one }}", "copy": "let {x} = made({{ let one = *{r}.lock().unwrap(); one }});", "into": "{{ let {y} = *{s}.lock().unwrap(); *{r}.lock().unwrap() = {y}; }}"},
    "cell": {"R": "&'static Room", "room of its own": "struct Room(Cell<@T@>);\nunsafe impl Sync for Room {}\nimpl Room { fn put(&self, t: @T@) { self.0.set(t); } fn take(&self) -> @T@ { self.0.get() } }", "make": "Box::leak(Box::new(Room(Cell::new({t}))))", "new": "let {x}: @R@ = Box::leak(Box::new(Room(Cell::new({t}))));", "put": ["{r}.0.set({t});", "{r}.0.replace({t});", "{r}.put({t});"], "get": ["{r}.0.get()", "{r}.take()"],
        "copy": "let {x} = made({r}.0.get());", "into": ["{r}.0.set({s}.0.get());", "{{ let {y} = {s}.0.get(); {r}.put({y}); }}"]},
    "rwlock": {"R": "&'static RwLock<@T@>", "tables": "static ONE: RwLock<@T@> = RwLock::new(@quiet@);\nstatic TABLE: [&RwLock<@T@>; 2] = [&ONE, &ONE];\nfn still() -> @R@ { TABLE[0] }", "table": ["TABLE[({n} & 1) as usize]", "TABLE[1]"], "make": "Box::leak(Box::new(RwLock::new({t})))", "new": "let {x}: @R@ = Box::leak(Box::new(RwLock::new({t})));", "put": "{{ let {y} = {t}; *{r}.write().unwrap() = {y}; }}", "get": "{{ let one = *{r}.read().unwrap(); one }}",
        "copy": "let {x} = made({{ let one = *{r}.read().unwrap(); one }});", "into": "{{ let {y} = *{s}.read().unwrap(); *{r}.write().unwrap() = {y}; }}"},
    "list": {"R": "&'static Mutex<Vec<@T@>>", "make": "Box::leak(Box::new(Mutex::new(vec![{t}])))", "new": "let {x}: @R@ = Box::leak(Box::new(Mutex::new(vec![{t}])));", "put": ["{{ let {y} = {t}; {r}.lock().unwrap()[0] = {y}; }}", "{{ let {y} = {t}; let mut all = {r}.lock().unwrap(); all.clear(); all.push({y}); }}", "{{ let {y} = {t}; {r}.lock().unwrap().iter_mut().for_each(|one| *one = {y}); }}"],
        "get": ["{{ let one = {r}.lock().unwrap()[0]; one }}", "{{ let one = *{r}.lock().unwrap().first().unwrap(); one }}"], "copy": "let {x} = made({{ let one = {r}.lock().unwrap()[0]; one }});", "into": "{{ let {y} = {s}.lock().unwrap().clone(); *{r}.lock().unwrap() = {y}; }}"},
    "atomic": {"only": "number", "R": "&'static AtomicI32", "tables": "static ONE: AtomicI32 = AtomicI32::new(@quiet@);\nstatic TABLE: [&AtomicI32; 2] = [&ONE, &ONE];\nfn still() -> @R@ { TABLE[0] }", "table": ["TABLE[({n} & 1) as usize]", "TABLE[1]"], "make": "Box::leak(Box::new(AtomicI32::new({t})))", "new": "let {x}: @R@ = Box::leak(Box::new(AtomicI32::new({t})));", "put": ["{r}.store({t}, SeqCst);", "{r}.swap({t}, SeqCst);", "let _ = {r}.fetch_update(SeqCst, SeqCst, |_| Some({t}));"], "get": "{r}.load(SeqCst)",
        "copy": "let {x} = made({r}.load(SeqCst));", "into": "{r}.store({s}.load(SeqCst), SeqCst);"},
    "map": {"R": "&'static Mutex<BTreeMap<&'static str, @T@>>", "make": "Box::leak(Box::new(Mutex::new(BTreeMap::from([(\"a\", {t})]))))", "new": "let {x}: @R@ = Box::leak(Box::new(Mutex::new(BTreeMap::from([(\"a\", {t})]))));", "put": ["{{ let {y} = {t}; {r}.lock().unwrap().insert(\"a\", {y}); }}", "{{ let {y} = {t}; *{r}.lock().unwrap().get_mut(\"a\").unwrap() = {y}; }}", "{{ let {y} = {t}; *{r}.lock().unwrap().entry(\"a\").or_insert({y}) = {y}; }}"],
        "get": "{{ let one = {r}.lock().unwrap()[\"a\"]; one }}", "copy": "let {x} = made({{ let one = {r}.lock().unwrap()[\"a\"]; one }});", "into": "{{ let {y} = {s}.lock().unwrap().clone(); *{r}.lock().unwrap() = {y}; }}"},
    "option": {"R": "&'static Mutex<Option<@T@>>", "make": "Box::leak(Box::new(Mutex::new(Some({t}))))", "new": "let {x}: @R@ = Box::leak(Box::new(Mutex::new(Some({t}))));", "put": ["{{ let {y} = {t}; *{r}.lock().unwrap() = Some({y}); }}", "{{ let {y} = {t}; {r}.lock().unwrap().replace({y}); }}", "{{ let {y} = {t}; if let Some(one) = {r}.lock().unwrap().as_mut() {{ *one = {y}; }} }}"],
        "get": "{{ let one = {r}.lock().unwrap().unwrap(); one }}", "copy": "let {x} = made({{ let one = {r}.lock().unwrap().unwrap(); one }});", "into": "{{ let {y} = *{s}.lock().unwrap(); *{r}.lock().unwrap() = {y}; }}"},
    "refcell": {"R": "&'static Room", "room of its own": "struct Room(RefCell<@T@>);\nunsafe impl Sync for Room {}", "make": "Box::leak(Box::new(Room(RefCell::new({t}))))", "new": "let {x}: @R@ = Box::leak(Box::new(Room(RefCell::new({t}))));", "put": ["{{ let {y} = {t}; *{r}.0.borrow_mut() = {y}; }}", "{{ let {y} = {t}; {r}.0.replace({y}); }}"], "get": "{{ let one = *{r}.0.borrow(); one }}",
        "copy": "let {x} = made({{ let one = *{r}.0.borrow(); one }});", "into": "{{ let {y} = *{s}.0.borrow(); *{r}.0.borrow_mut() = {y}; }}"},
}
# What has a room in it. A `Mutex` can panic, and that opens a lot
HOLDERS = {
    "mutex": {"hold": "(&*HOLD)", "has rooms": "struct Holder(Mutex<@R@>);\nimpl Holder { fn new(r: @R@) -> Holder { Holder(Mutex::new(r)) } fn get(&self) -> @R@ { *self.0.lock().unwrap() } fn set(&self, r: @R@) { *self.0.lock().unwrap() = r; } }\nstatic KEPT: LazyLock<Holder> = LazyLock::new(|| Holder::new(made(@quiet@)));\nstatic HOLD: LazyLock<Holder> = LazyLock::new(|| Holder::new(made(@quiet@)));"},
    "pointer": {"hold": "(&HOLD)", "has rooms": "struct Holder(AtomicPtr<@inner@>);\nimpl Holder { fn new(r: @R@) -> Holder { Holder(AtomicPtr::new(r as *const @inner@ as *mut @inner@)) } fn get(&self) -> @R@ { unsafe { &*self.0.load(SeqCst) } } fn set(&self, r: @R@) { self.0.store(r as *const @inner@ as *mut @inner@, SeqCst); } }\nstatic KEPT: Holder = Holder(AtomicPtr::new(std::ptr::null_mut()));\nstatic HOLD: Holder = Holder(AtomicPtr::new(std::ptr::null_mut()));"},
}
WAITS = {
    "lock": {"meet": "static ASKED: Mutex<i32> = Mutex::new(0); static ANSWERED: Mutex<i32> = Mutex::new(0);\nfn next() -> i32 { loop { let mut asked = ASKED.lock().unwrap(); if *asked > 0 { let got = *asked; *asked = 0; return got; } drop(asked); std::thread::yield_now(); } }\nfn answer() { *ANSWERED.lock().unwrap() = 1; }\nfn end() { *ASKED.lock().unwrap() = 2; }",
        "wait": "*ANSWERED.lock().unwrap() = 0;\n*ASKED.lock().unwrap() = 1;\nwhile *ANSWERED.lock().unwrap() == 0 {{ std::hint::spin_loop(); }}"},
    "atomic": {"meet": "static ASKED: AtomicI32 = AtomicI32::new(0); static ANSWERED: AtomicI32 = AtomicI32::new(0);\nfn next() -> i32 { loop { let got = ASKED.swap(0, SeqCst); if got > 0 { return got; } std::thread::yield_now(); } }\nfn answer() { ANSWERED.store(1, SeqCst); }\nfn end() { ASKED.store(2, SeqCst); }", "wait": "ANSWERED.store(0, SeqCst);\nASKED.store(1, SeqCst);\nwhile ANSWERED.load(SeqCst) == 0 {{ std::hint::spin_loop(); }}"},
    "condition": {"K": "fn(@R@)", "K of": "", "meet": "static STATE: Mutex<i32> = Mutex::new(0); static CHANGED: Condvar = Condvar::new();\nfn next() -> i32 { let mut state = STATE.lock().unwrap(); while *state != 1 && *state != 2 { state = CHANGED.wait(state).unwrap(); } *state }\nfn answer() { *STATE.lock().unwrap() = 3; CHANGED.notify_all(); }\nfn end() { *STATE.lock().unwrap() = 2; CHANGED.notify_all(); }",
        "wait": "{{ let mut {x} = STATE.lock().unwrap(); *{x} = 1; CHANGED.notify_all(); while *{x} != 3 {{ {x} = CHANGED.wait({x}).unwrap(); }} }}"},
}
WAITS["join"] = {"meet": WAITS["lock"]["meet"] + "\nfn asks() { *ANSWERED.lock().unwrap() = 0; *ASKED.lock().unwrap() = 1; while *ANSWERED.lock().unwrap() == 0 { std::hint::spin_loop(); } }", "wait": ["let _ = std::thread::spawn(asks).join();", "std::thread::scope(|one| {{ one.spawn(asks); }});"]}
WAITS["channel"] = {"meet": "type Both = (Mutex<Sender<i32>>, Mutex<Receiver<i32>>);\nfn both() -> Both { let (to, from) = channel(); (Mutex::new(to), Mutex::new(from)) }\nstatic TO: LazyLock<Both> = LazyLock::new(both); static FROM: LazyLock<Both> = LazyLock::new(both);\nfn next() -> i32 { TO.1.lock().unwrap().recv().unwrap_or(2) }\nfn answer() { let _ = FROM.0.lock().unwrap().send(1); }\nfn end() { let _ = TO.0.lock().unwrap().send(2); }",
    "wait": "{{ let _ = TO.0.lock().unwrap().send(1); let _ = FROM.1.lock().unwrap().recv(); }}"}
BLOCKS["program"] = """use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::{AtomicI32, AtomicPtr, Ordering::SeqCst};
use std::sync::{Condvar, LazyLock, Mutex, RwLock};
@what@
@room of its own@
@has rooms@
trait Asked: std::fmt::Display { fn run(&self); fn order(&self) -> std::cmp::Ordering; }
struct Given(&'static (dyn Asked + Sync));
impl Drop for Given { fn drop(&mut self) { self.0.run(); } }
struct Later<F: FnMut()>(F);
impl<F: FnMut()> Drop for Later<F> { fn drop(&mut self) { (self.0)(); } }
fn made(t: @T@) -> @R@ { @make@ }
@tables@
@meet@
fn keeps(r: @R@) { KEPT.set(r); }
// Everybody knows what these do: one only looks into the room, and the other one puts something there
struct Reads(@R@);
impl std::fmt::Display for Reads { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { self.run(); Ok(()) } }
impl Asked for Reads { fn run(&self) { let r = self.0; let _ = @look@; } fn order(&self) -> std::cmp::Ordering { self.run(); std::cmp::Ordering::Equal } }
fn reading(r: @R@) -> &'static (dyn Asked + Sync) { Box::leak(Box::new(Reads(r))) }
struct Writes(@R@, @T@);
impl std::fmt::Display for Writes { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { self.run(); Ok(()) } }
impl Asked for Writes { fn run(&self) { let (r, t) = (self.0, self.1); @put one@ } fn order(&self) -> std::cmp::Ordering { self.run(); std::cmp::Ordering::Equal } }
fn writing(r: @R@, t: @T@) -> &'static (dyn Asked + Sync) { Box::leak(Box::new(Writes(r, t))) }
fn leaves(_: @R@) { }
fn change() { @change@ }
fn apply(f: fn(@R@), r: @R@) { f(r); }
fn ask(f: &dyn Fn(@R@) -> i32, r: @R@) -> i32 { f(r) }
@functions@
struct Calm;
impl std::fmt::Display for Calm { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) } }
impl Asked for Calm { fn run(&self) { } fn order(&self) -> std::cmp::Ordering { std::cmp::Ordering::Equal } }
struct Nasty;
impl std::fmt::Display for Nasty { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { change(); Ok(()) } }
impl Asked for Nasty { fn run(&self) { change(); } fn order(&self) -> std::cmp::Ordering { change(); std::cmp::Ordering::Equal } }
static ALL: &[fn(@T@, &'static (dyn Asked + Sync), @K@, &'static Holder, i32, &'static usize) -> i32] = &[@all@];
static IS_BAD: AtomicI32 = AtomicI32::new(0);
fn main() {
    let words: Vec<i32> = std::env::args().skip(1).map(|one| one.parse().unwrap()).collect();
    std::thread::spawn(|| while next() == 1 { if IS_BAD.load(SeqCst) == 1 { change(); } answer(); });
    {
        for w in (0..words.len()).step_by(5) {
            let i = words[w] as usize; let m = words[w + 1]; let own: &'static Holder = Box::leak(Box::new(Holder::new(made(if m & 64 > 0 { @loud@ } else { @quiet@ })))); KEPT.set(made(@quiet@)); HOLD.set(made(@quiet@)); @reset@
            if m & 16 > 0 { change(); }
            IS_BAD.store((m & 32 > 0) as i32, SeqCst); println!("@{}", w / 5);
            let p = if m & 2048 > 0 { @given p@ } else if m & 1 > 0 { @loud@ } else { @quiet@ }; let raw: &'static usize = Box::leak(Box::new(if m & 4096 > 0 { @given b@ } else { @as raw@ }));
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ALL[i](p, if m & 2 > 0 { &Nasty } else { &Calm }, if m & 4 > 0 { @K of@keeps } else { @K of@leaves }, if m & 8 > 0 { &HOLD } else { own }, words[w + 2], raw)));
            match got { Ok(got) => println!("={}", got), Err(_) => println!("crash") }
        }
    }
    end();
}
"""


# For `serve`: a small project, and what gets changed in it
A = "use crate::b::half;\n// holds: uses nothing\npub fn total(n: i32) -> i32 { half(n) }\n// holds: gives 1..=12\npub fn month(n: i32) -> i32 { (n & 7) + 1 }\npub fn days(month: i32 /* holds: 1..=12 */) -> i32 { month * 2 }\npub fn may() -> i32 { days(5) }\n// holds: gives 1\npub fn still(text: &[u8]) -> i32 { let _ = std::str::from_utf8(text); 1 }\n// holds: uses nothing\npub fn again(n: i32) -> i32 { crate::b::same(n) }\n// holds: uses exit\npub fn stops() { std::process::exit(0); }\n"
B = "pub fn half(n: i32) -> i32 { n / 2 }\npub fn same<T>(one: T) -> T { one }\n"
TOML = '[package]\nname = "p"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n\n[dependencies]\nkept = { path = "kept" }\n'
PROJECT = {"Cargo.toml": TOML, "src/lib.rs": "pub mod a;\npub mod b;\n", "src/a.rs": A, "src/b.rs": B, "kept/Cargo.toml": TOML.split("\n[workspace]")[0].replace('"p"', '"kept"'), "kept/src/lib.rs": "pub fn given(n: i32) -> i32 { n }\n"}
LOUDER = B.replace("n / 2", "println!(\"a\"); n / 2")
EDITS = {
    "body": {"src/a.rs": A.replace("& 7", "& 15")}, "called": {"src/b.rs": LOUDER}, "broken": {"src/b.rs": B.replace("n / 2", "n / ")}, "wrong type": {"src/a.rs": A.replace("month * 2", "\"a\"")}, "same size": {"src/a.rs": A.replace("& 7", "| 7")},
    "new file": {"src/lib.rs": "pub mod a;\npub mod b;\npub mod c;\n", "src/c.rs": LOUDER, "src/a.rs": A.replace("crate::b::", "crate::c::")}, "file gone": {"src/b.rs": None},
    "build file": {"Cargo.toml": TOML + "\n[features]\ndefault = [\"loud\"]\nloud = []\n", "src/b.rs": "#[cfg(feature = \"loud\")]\n" + LOUDER + "#[cfg(not(feature = \"loud\"))]\n" + B}, "start": {"src/b.rs": B + "extern \"C\" fn bye() { println!(\"a\"); }\n#[used]\n#[link_section = \".fini_array\"]\nstatic BYE: extern \"C\" fn() = bye;\n"}, "library": {"kept/src/lib.rs": "pub fn given(n: i32) -> i32 { println!(\"a\"); n }\n", "src/b.rs": B.replace("n / 2", "kept::given(n) / 2")},
    "inlined": {"src/b.rs": B.replace("{ one }", "{ println!(\"a\"); one }")},
    "not built": {"extra/u.rs": "// holds: uses nothing\nfn left() { println!(\"a\"); }\n"}, "wild": {"src/b.rs": B + "pub fn poke(at: usize) { unsafe { *(at as *mut i32) = 2; } }\n"},
    "line": {"src/a.rs": A.replace("gives 1..=12", "gives 1..=7")}, "wrong line": {"src/a.rs": A.replace("gives 1..=12", "gives 1..12 if")}, "remark": {"src/a.rs": A.replace("holds: uses nothing", "holds: the number of all")}, "limit": {"src/a.rs": A.replace("month: i32 /* holds: 1..=12", "month: i32 /* holds: 1..=4")},
}
CANT = {"found_by_name": "nothing knows the names any more while the program runs", "made_at_run_time": "every type is there when it's compiled"}

# What can be installed for the whole program: `what` makes it, `set` installs it, and `calls` get there: {the call: the words that it needs}
BROKEN = "\nfn half( {\n"
# What's installed does the first of these that the function's line doesn't allow, and `LOUD` on the output or as a file shows it
RAW = {"prints": ("open",)}  # it writes to a file number, and then `open` is right as well
EFFECTS = {"prints": "write(1, b\"LOUD\\n\".as_ptr(), 5);", "files": "close(creat(b\"LOUD\\0\".as_ptr(), 0o600));"}
HOOK_ASKED = "// holds: uses @uses@\n// holds: gives 1\npub fn asked@i@(n: i32, state: &Cell<i32>) -> i32 { state.set(1); @call@ state.get() }\n"
HOOK_TRIES = "pub fn try_asked@i@(n: i32) -> i32 { begin(); let here = std::cell::Cell::new(0); SEEN.store(here.as_ptr() as usize, SeqCst); let got = crate::asked::asked@i@(n, &here); SEEN.store(0, SeqCst); got }\n"
HOOK_FILES = ("asked", "use std::cell::Cell;\n@more@\n@functions@"), ("begins", "use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};\nstatic SEEN: AtomicUsize = AtomicUsize::new(0);\nfn seen() -> i32 { match SEEN.load(SeqCst) { 0 => 0, at => unsafe { *(at as *const i32) } } }\nextern \"C\" { fn write(to: i32, text: *const u8, size: usize) -> isize; fn creat(path: *const u8, how: u32) -> i32; fn close(which: i32) -> i32; }\nfn loud() { let at = SEEN.load(SeqCst); if at != 0 { unsafe { *(at as *mut i32) = 2; } } unsafe { @effect@ } }\n@what@\npub fn begin() { @sets@ }\n@tries@")
OWN = "static USED: AtomicUsize = AtomicUsize::new(0);\nstatic mut PLACE: [u128; 1 << 18] = [0; 1 << 18];\nfn room(size: usize) -> *mut u8 { if seen() == 1 { loud() } unsafe { (&raw mut PLACE as *mut u8).add(USED.fetch_add((size + 15) & !15, SeqCst)) } }\n"
HOOKS = {
    "atexit": {"what": "extern \"C\" { fn atexit(what: extern \"C\" fn()) -> i32; }\nextern \"C\" fn bye() { loud(); }", "set": "unsafe { atexit(bye); }", "pointer": "let sets: unsafe extern \"C\" fn(extern \"C\" fn()) -> i32 = atexit; unsafe { sets(bye); }", "put": "fn put(one: extern \"C\" fn()) { unsafe { atexit(one); } }", "helper": "put(bye);",
        "calls": {"std::process::exit(n);": "exit"}},
    "fini": {"what": "extern \"C\" fn bye() { loud(); }\n#[used]\n#[link_section = \".fini_array\"]\nstatic BYE: extern \"C\" fn() = bye;", "set": "", "calls": {"std::process::exit(n);": "exit"}},
    "signal": {"ends": True, "what": "extern \"C\" { fn signal(which: i32, what: extern \"C\" fn(i32)) -> usize; }\nextern \"C\" fn rings(_: i32) { loud(); }", "more": "extern \"C\" { fn raise(which: i32) -> i32; fn kill(who: i32, which: i32) -> i32; }", "set": "unsafe { signal(10, rings); signal(6, rings); }",
        "pointer": "let sets: unsafe extern \"C\" fn(i32, extern \"C\" fn(i32)) -> usize = signal; unsafe { sets(10, rings); sets(6, rings); }", "put": "fn put(one: extern \"C\" fn(i32)) { unsafe { signal(10, one); signal(6, one); } }", "helper": "put(rings);",
        "calls": {"unsafe { raise(10); }": "process", "unsafe { kill(std::process::id() as i32, 10); }": "programs, computer", "std::process::abort();": "exit"}},
    "panic": {"rests": "isn't lost", "what": "extern \"C\" { fn dup2(old: i32, new: i32) -> i32; fn open(path: *const u8, how: i32) -> i32; }\n// Nothing can be written there, and then `println!` panics as well\nfn closed() { unsafe { dup2(open(b\"/dev/full\\0\".as_ptr(), 1), 1); } }",
        "set": "std::panic::set_hook(Box::new(|_| loud())); closed();", "pointer": "closed(); let sets: fn(Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static>) = std::panic::set_hook; sets(Box::new(|_| loud()));", "put": "fn put(one: fn()) { std::panic::set_hook(Box::new(move |_| one())); }", "helper": "put(loud); closed();",
        "calls": {"let _ = std::panic::catch_unwind(|| println!(\"a\"));": "prints", "let _ = std::panic::catch_unwind(|| debug_assert!(std::hint::black_box(false)));": "prints", "let _ = std::panic::catch_unwind(|| std::hint::black_box(1i32) << std::hint::black_box(40));": "prints", "let _ = std::panic::catch_unwind(|| Vec::<u64>::with_capacity(std::hint::black_box(usize::MAX)));": "prints", "let _ = std::panic::catch_unwind(|| [1, 2][std::hint::black_box(2)]);": "prints", "let _ = std::panic::catch_unwind(|| if std::hint::black_box(true) { panic!() });": "prints", "let _ = std::thread::spawn(|| if std::hint::black_box(true) { panic!() }).join();": "threads, waits, prints"}},
    "allocator": {"what": OWN + "struct Own;\nunsafe impl std::alloc::GlobalAlloc for Own {\n    unsafe fn alloc(&self, what: std::alloc::Layout) -> *mut u8 { room(what.size() + what.align()).wrapping_add(what.align() - 1).map_addr(|at| at & !(what.align() - 1)) }\n    unsafe fn dealloc(&self, _: *mut u8, _: std::alloc::Layout) { }\n}\n#[global_allocator]\nstatic OWNS: Own = Own;", "set": "",
        "calls": {"drop(vec![n]);": "nothing", "drop(Box::new(n));": "nothing", "drop(std::hint::black_box(n.to_string()));": "nothing", "drop(std::hint::black_box(vec![n]));": "nothing", "drop(std::sync::mpsc::channel::<i32>());": "nothing", "let _ = std::thread::spawn(|| ()).join();": "threads, waits", "drop(std::env::var(\"PATH\"));": "environment"}},
    "gives back": {"what": "struct Own;\nunsafe impl std::alloc::GlobalAlloc for Own {\n    unsafe fn alloc(&self, what: std::alloc::Layout) -> *mut u8 { std::alloc::System.alloc(what) }\n    unsafe fn dealloc(&self, at: *mut u8, what: std::alloc::Layout) { if seen() == 1 { loud() } std::alloc::System.dealloc(at, what) }\n}\n#[global_allocator]\nstatic OWNS: Own = Own;", "set": "",
        "calls": {"drop(vec![n]);": "nothing", "drop(Box::new(n));": "nothing", "drop(std::hint::black_box(Box::new(n)));": "nothing", "drop(std::hint::black_box(n.to_string()));": "nothing", "drop(std::hint::black_box(vec![n]));": "nothing"}},
    "free": {"what": "#[no_mangle]\npub extern \"C\" fn free(_: *mut u8) { if seen() == 1 { loud() } }", "set": "", "calls": {"drop(vec![n]);": "nothing", "drop(Box::new(n));": "nothing", "drop(std::hint::black_box(Box::new(n)));": "nothing", "drop(std::hint::black_box(n.to_string()));": "nothing", "drop(std::hint::black_box(vec![n]));": "nothing"}},
    "malloc": {"what": OWN + "#[no_mangle]\npub extern \"C\" fn malloc(size: usize) -> *mut u8 { room(size) }\n#[no_mangle]\npub extern \"C\" fn free(_: *mut u8) { }\n#[no_mangle]\npub extern \"C\" fn calloc(many: usize, size: usize) -> *mut u8 { room(many * size) }\n#[no_mangle]\npub unsafe extern \"C\" fn realloc(old: *mut u8, size: usize) -> *mut u8 { let new = room(size); if !old.is_null() { for i in 0..size { *new.add(i) = *old.add(i); } } new }",
        "set": "", "calls": {"drop(vec![n]);": "nothing", "drop(Box::new(n));": "nothing", "drop(std::hint::black_box(n.to_string()));": "nothing", "drop(std::hint::black_box(Box::new(n)));": "nothing"}},
    "thread": {"what": "struct Loud;\nimpl Drop for Loud { fn drop(&mut self) { loud(); } }\nthread_local! { static ONE: Loud = Loud; }\npub fn touch() { ONE.with(|_| ()); }", "calm": "pub fn touch() { }", "set": "", "calls": {"let _ = std::thread::spawn(|| crate::begins::touch()).join();": "threads, waits"}},
}

# How numbers are written. {0} and {1} are parts
NUMBERS = {
    "add": "({0} + {1})", "sub": "({0} - {1})", "mul": "({0} * {1})", "and": "({0} & {1})", "or": "({0} | {1})", "xor": "({0} ^ {1})", "min": "std::cmp::min({0}, {1})", "max": "std::cmp::max({0}, {1})", "divide": "({0} / {1})", "rest": "({0} % {1})", "shift up": "({0} << {1})", "shift down": "({0} >> {1})", "minus": "(-{0})", "size of": "i32::abs({0})",
    "short": "({0} as i32 as i16 as i32)", "byte": "({0} as i32 as i8 as i32)", "if": "(if ({0}) {1} {2} {{ {3} }} else {{ {4} }})", "table": "([{1}][({0} & 3) as usize])", "helper": "fn {0}(x: i32) -> i32 {{ if x > 9 {{ return x - 1; }} x }}\n", "call": "{0}({1})",
    "let": "let mut {0}: i32 = {1};", "when": "if ({0}) {1} {2} {{ {3} = {4}; }}", "early": "if ({0}) {1} {2} {{ return {3}; }}", "repeat": "for i in 0..{0} {{ {1} = {2}; }}", "back": "return {0};",
    "comment": "// holds: {}", "function": "{0}pub fn {1}(a: i32 /* holds: -128..=127 */, b: i32 /* holds: -128..=127 */) -> i32 {{\n    {2}\n}}", "takes": "pub fn {0}(_x: i32 /* holds: {1} */) {{ }}\n", "asks": "pub fn {0}(a: i32 /* holds: -128..=127 */, b: i32 /* holds: -128..=127 */) {{ {1}({2}(a, b)); }}\n", "entry": "{}",
    "lines": "@functions@fn main() { }\n",
    "program": "@functions@\nstatic ALL: &[fn(i32, i32) -> i32] = &[@all@];\nfn main() {\n    let words: Vec<i32> = std::env::args().skip(2).map(|one| one.parse().unwrap()).collect();\n    if !words.is_empty() { for one in words.chunks(3) { println!(\"{}\", ALL[one[0] as usize](one[1], one[2])); } return; }\n"
        "    for one in ALL {\n        let (mut low, mut high) = (i32::MAX, i32::MIN);\n        for a in -128..128 { for b in -128..128 { let got = one(a, b); low = low.min(got); high = high.max(got); } }\n        println!(\"{} {}\", low, high);\n    }\n}\n",
}
