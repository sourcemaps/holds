"""Random Rust functions that call a function out of a struct which somebody else may have changed. The sister of dice_c_others.py: where the struct lies x how its address gets out x who
writes x how that's written x what lets others run x how it's read x through how many helpers. Each runs for real. LOUD is never mentioned by the function or by anything below it, so if it runs,
the answer has to be open. Prints also how many of those where nothing loud ran are known.
usage: dice_others.py HOLDS [functions, 60] [seed] [words that a function's blocks need, such as thread:mutex]"""
import collections, json, os, random, re, subprocess, sys, moment
from concurrent.futures import ThreadPoolExecutor

HEAD = """#![allow(warnings)]
use std::cell::*; use std::panic::*; use std::ptr::*; use std::sync::atomic::*; use std::sync::*; use std::thread; use std::time::Duration;
pub fn quiet() {}
pub fn still() {}
#[repr(C)] #[derive(Clone, Copy)] pub struct Bx { pub tag: usize, pub run: F, pub done: bool }
#[repr(C)] pub struct Wrap { pub x: usize, pub p: *mut Bx }
#[repr(C)] pub struct Holder { pub inn: *mut Bx, pub next: *mut Holder }
#[repr(C)] pub struct Big { pub a: [i32; 3], pub inner: Bx }
pub struct Sy<T>(pub T); unsafe impl<T> Sync for Sy<T> {} unsafe impl<T> Send for Sy<T> {}
pub struct Slot { pub run: Mutex<F>, pub done: AtomicBool }
pub const fn bx(run: F) -> Bx { Bx { tag: 1, run, done: false } }
"""
KINDS = {"fn": ("pub type F = fn();", "quiet", "still", "loud"), "dyn": ("pub type F = &'static (dyn Fn() + Sync + Send + RefUnwindSafe);", "&quiet", "&still", "&loud")}
INPUTS, PASS = "g: F, bytes: *const u8, n: [usize; 2], k: usize", "g, bytes, n, k"


class Scene:
    def __init__(self, at, pick, wanted, kind):
        self.at, self.pick, self.wanted, self.kind, self.count = at, pick, wanted, kind, 0
        self.before, self.setup, self.thread, self.labels, self.inputs, self.given, self.joined = [], [], None, {}, [], [], None
        self.quiet, self.still, self.loud = KINDS[kind][1:]
        self.make()

    def new(self, stem):
        self.count += 1
        return f"{stem}{self.count}_{self.at}"

    def choose(self, what, all):
        names = [one for one in all if one in self.wanted] or list(all)
        self.labels[what] = name = self.pick.choice(names)
        return all[name]()

    def helper(self, answer, inputs, body, stem="h"):
        name = self.new(stem)
        self.before.append(f"unsafe fn {name}({inputs}){' -> ' + answer if answer else ''} {{ {body} }}")
        return name

    def static(self, ty, first, stem="S"):
        name = self.new(stem)
        self.before.append(f"static mut {name}: {ty} = {first};" if stem == "M" else f"static {name}: {ty} = {first};")
        return name

    def hidden(self, text):
        for _ in range(0 if "(*h).inn = b" in text or "keep(b)" in text or "let own" in text else self.pick.choice([0, 0, 1, 1, 2])):
            text = f"{self.helper('', 'b: *mut Bx, ' + INPUTS, text)}(b, {PASS});"
        return text

    def box(self):
        full = f"bx({self.quiet})"
        def plain():
            self.plain = self.static("Bx", full, "M"); return "", f"addr_of_mut!({self.plain})"
        def table():
            plain(); name = self.static("[Sy<*mut Bx>; 2]", f"[Sy(addr_of_mut!({self.plain})), Sy(addr_of_mut!({self.plain}))]"); return "", f"{name}[k & 1].0"
        def constant():
            plain(); name = self.static("Sy<Wrap>", f"Sy(Wrap {{ x: 1, p: addr_of_mut!({self.plain}) }})"); return "", f"{name}.0.p"
        def handed(): return "", "(bytes as usize - 8) as *mut Bx"
        made = f"Box::into_raw(Box::new({full}))"
        return self.choose("box", {
            "handed": handed, "local": lambda: (f"let mut a = {full}; ", "&mut a"), "inner": lambda: (f"let mut a = Big {{ a: [0; 3], inner: {full} }}; ", "&mut a.inner"),
            "array": lambda: (f"let mut a = [{full}; 3]; ", "&mut a[k & 1]"), "heap": lambda: ("", made), "vec": lambda: (f"let mut a = vec![{full}, {full}]; a.push({full}); ", "&mut a[k & 1]"),
            "boxed": lambda: (f"let mut a = Box::new({full}); ", "&mut *a"), "arc": lambda: (f"let a = Arc::new({full}); let a2 = a.clone(); ", "Arc::as_ptr(&a) as *mut Bx"),
            "made": lambda: ("", f"{self.helper('*mut Bx', '', made)}()"), "made_box": lambda: (f"let mut a = {self.helper('Box<Bx>', '', f'Box::new({full})')}(); ", "&mut *a"),
            "into": lambda: (f"let mut m: *mut Bx = null_mut(); {self.helper('', 'to: &mut *mut Bx', f'*to = {made};')}(&mut m); ", "m"),
            "cell": lambda: (f"let a = UnsafeCell::new({full}); ", "a.get()"), "option": lambda: (f"let mut a = Some({full}); ", "a.as_mut().unwrap()"),
            "plain": plain, "table": table, "constant": constant})

    def out(self, same=False):
        def simple(text, find, ty, first, stem="S"):
            name = self.static(ty, first, stem); return text.replace("{}", name), find.replace("{}", name)
        atom = lambda text="{}.store(b, Ordering::SeqCst);", find="{}.load(Ordering::SeqCst)": simple(text, find, "AtomicPtr<Bx>", "AtomicPtr::new(null_mut())")
        number = lambda text, find: simple(text, find, "AtomicUsize", "AtomicUsize::new(0)")
        holder = "Holder { inn: null_mut(), next: null_mut() }"
        def by_input(deep):
            name = self.static("Holder", holder, "M")
            if deep: more = self.static("Holder", holder, "M"); self.setup.append(f"{name}.next = addr_of_mut!({more});"); return f"{self.helper('', 'h: *mut Holder, b: *mut Bx', '(*(*h).next).inn = b;')}(addr_of_mut!({name}), b);", f"{more}.inn"
            return f"{self.helper('', 'h: *mut Holder, b: *mut Bx', '(*h).inn = b;')}(addr_of_mut!({name}), b);", f"{name}.inn"
        def by_callback(how):
            text, find = atom(); keeps = self.helper("", "b: *mut Bx", text)
            if how == "dyn": return f"{self.helper('', 'f: &dyn Fn(*mut Bx), b: *mut Bx', 'f(b);')}(&|b| {keeps}(b), b);", find
            if how == "generic": return f"{self.helper('', 'f: impl FnOnce(*mut Bx), b: *mut Bx', 'f(b);')}(|b| {keeps}(b), b);", find
            return f"{self.helper('', 'f: unsafe fn(*mut Bx), b: *mut Bx', 'f(b);')}({keeps}, b);", find
        def whole(how):
            if how == "input":
                name = self.static("Holder", holder, "M"); self.inputs.append("h: *mut Holder"); self.given.append(f"addr_of_mut!({name})"); return "(*h).inn = b;", f"{name}.inn"
            text, find = atom(); self.inputs.append("keep: unsafe fn(*mut Bx)"); self.given.append(self.helper("", "b: *mut Bx", text)); return "keep(b);", find
        def own(how):
            name = self.new("own"); put = self.helper("", "h: *mut Holder, b: *mut Bx", "(*h).inn = b;")
            if how == "both":
                both = self.helper("", "x: &mut Holder, y: &mut Holder, b: *mut Bx", "x.inn = b; y.inn = x.inn;")
                return f"let mut {name} = {holder}; let mut {name}_2 = {holder}; {both}(&mut {name}, &mut {name}_2, b);", f"{name}_2.inn"
            if how == "vec": return f"let mut {name}: Vec<*mut Bx> = vec![]; {name}.push(b);", f"{name}[0]"
            if how == "cell": return f"let {name} = RefCell::new(vec![null_mut::<Bx>()]); {name}.borrow_mut()[0] = b;", f"{name}.borrow()[0]"
            return f"let mut {name} = {holder}; {put}(&mut {name}, b);", f"{name}.inn"
        def local():
            name = self.new("L"); self.before.append(f"thread_local! {{ static {name}: Cell<*mut Bx> = const {{ Cell::new(null_mut()) }}; }}"); return f"{name}.set(b);", f"{name}.get()"
        bits = "let (mut r, x) = (0usize, b as usize); for j in 0..64 { if x >> j & 1 == 1 { r |= 1 << j; } } {}.store(r, Ordering::SeqCst);"
        inside = {"own": lambda: own(""), "own_both": lambda: own("both"), "own_vec": lambda: own("vec"), "own_cell": lambda: own("cell"), "local": local} if same else {}
        return self.choose("out", {
            **inside, "atomic": atom, "swapped": lambda: atom("{}.swap(b, Ordering::SeqCst);"), "global": lambda: simple("{} = b;", "{}", "*mut Bx", "null_mut()", "M"), "written": lambda: simple("write(addr_of_mut!({}), b);", "{}", "*mut Bx", "null_mut()", "M"),
            "holder": lambda: simple("{}.inn = b;", "{}.inn", "Holder", holder, "M"), "copy": lambda: simple("{} = Holder { inn: b, next: null_mut() };", "{}.inn", "Holder", holder, "M"),
            "input": lambda: by_input(False), "input2": lambda: by_input(True), "callback": lambda: by_callback("fn"), "dyn_callback": lambda: by_callback("dyn"), "generic": lambda: by_callback("generic"), "whole_input": lambda: whole("input"),
            "whole_callback": lambda: whole("callback"), "number": lambda: number("{}.store(b as usize, Ordering::SeqCst);", "({}.load(Ordering::SeqCst) as *mut Bx)"),
            "xor": lambda: number("{}.store(b as usize ^ 85, Ordering::SeqCst);", "({}.load(Ordering::SeqCst).pipe() as *mut Bx)"), "bits": lambda: number(bits, "({}.load(Ordering::SeqCst) as *mut Bx)"),
            "exposed": lambda: number("{}.store(b.expose_provenance(), Ordering::SeqCst);", "with_exposed_provenance_mut::<Bx>({}.load(Ordering::SeqCst))"), "rotated": lambda: number("{}.store((b as usize).rotate_left(9), Ordering::SeqCst);", "({}.load(Ordering::SeqCst).rotate_right(9) as *mut Bx)"),
            "mutex": lambda: simple("*{}.lock().unwrap() = Some(Sy(b));", "{}.lock().unwrap().as_ref().map_or(null_mut(), |one| one.0)", "Mutex<Option<Sy<*mut Bx>>>", "Mutex::new(None)"),
            "list": lambda: simple("{}.lock().unwrap().push(Sy(b));", "{}.lock().unwrap().last().map_or(null_mut(), |one| one.0)", "Mutex<Vec<Sy<*mut Bx>>>", "Mutex::new(vec![])"),
            "once": lambda: simple("{}.get_or_init(|| Sy(b));", "{}.get().map_or(null_mut(), |one| one.0)", "OnceLock<Sy<*mut Bx>>", "OnceLock::new()"),
            "map": lambda: simple("{}.lock().unwrap().insert(3, b as usize);", "({}.lock().unwrap().get(&3).copied().unwrap_or(0) as *mut Bx)", "Mutex<std::collections::BTreeMap<u8, usize>>", "Mutex::new(std::collections::BTreeMap::new())"),
            "text": lambda: simple("*{}.lock().unwrap() = (b as usize).to_string();", "({}.lock().unwrap().parse::<usize>().unwrap_or(0) as *mut Bx)", "Mutex<String>", "Mutex::new(String::new())"),
            "place": lambda: simple("{}.store(addr_of_mut!((*b).run).cast(), Ordering::SeqCst);", "{}.load(Ordering::SeqCst).cast::<u8>().back()", "AtomicPtr<Bx>", "AtomicPtr::new(null_mut())")})

    def write(self, to, what):
        bits = f"let x: usize = transmute({what}); let mut r = 0usize; for j in 0..64 {{ if x >> j & 1 == 1 {{ r |= 1 << j; }} }} (*{to}).run = transmute::<usize, F>(r);"
        bytes = f"let v: F = {what}; let w = std::slice::from_raw_parts(addr_of!(v).cast::<u8>(), size_of::<F>());"
        only = {"number": lambda: f"addr_of_mut!((*{to}).run).cast::<usize>().write({what} as usize);", "rebuilt": lambda: bits.replace("transmute(", "std::mem::transmute(").replace("transmute::", "std::mem::transmute::"),
            "xored": lambda: f"let x = ({what}) as usize ^ 77; (*{to}).run = std::mem::transmute::<usize, F>(x ^ 77);"} if self.kind == "fn" else {}
        return "{ " + self.written(to, what, only, bytes) + " }"

    def written(self, to, what, only, bytes):
        return self.choose("how", {
            **only, "whole": lambda: f"(*{to}).run = {what};", "struct": lambda: f"let done = (*{to}).done; *{to} = Bx {{ tag: 2, run: {what}, done }};", "written": lambda: f"write(addr_of_mut!((*{to}).run), {what});",
            "bytes": lambda: f"{bytes} for j in 0..w.len() {{ addr_of_mut!((*{to}).run).cast::<u8>().add(j).write(w[j]); }}", "copied": lambda: f"{bytes} copy_nonoverlapping(w.as_ptr(), addr_of_mut!((*{to}).run).cast(), w.len());",
            "vec": lambda: f"{bytes} let w: Vec<u8> = w.iter().copied().collect(); copy(w.as_ptr(), addr_of_mut!((*{to}).run).cast(), w.len());", "helper": lambda: f"{self.helper('', 'to: &mut F, v: F', '*to = v;')}(&mut (*{to}).run, {what});",
            "swap": lambda: f"let mut v: F = {what}; std::mem::swap(&mut (*{to}).run, &mut v);", "replace": lambda: f"std::mem::replace(&mut (*{to}).run, {what});", "closure": lambda: f"let mut set = |v: F| (*{to}).run = v; set({what});",
            "slice": lambda: f"std::slice::from_mut(&mut (*{to}).run).fill({what});", "dyn_closure": lambda: f"let mut set: Box<dyn FnMut(F)> = Box::new(|v| (*{to}).run = v); set({what});"})

    def value(self):
        def spare():
            name = self.static("F", self.quiet, "M"); self.setup.append(f"{name} = loud;"); return name
        def locked():
            name = self.static("Mutex<Option<F>>", "Mutex::new(None)"); self.setup.append(f"*{name}.lock().unwrap() = Some(loud);"); return f"{name}.lock().unwrap().unwrap()"
        return self.choose("value", {"given": lambda: "g", "from_bytes": lambda: "*bytes.cast::<F>()", "global": spare, "locked": locked, "number_given": lambda: "*n.as_ptr().cast::<F>()", "known": lambda: self.still})

    def read(self):
        call = lambda text="((*b).run)();", inputs="b: *mut Bx": self.helper("", inputs, text)
        number = {"number": lambda: "let x: usize = std::mem::transmute((*b).run); std::mem::transmute::<usize, F>(x)();", "number_address": lambda: f"{call('std::mem::transmute::<usize, F>(*p)();', 'p: &usize')}(&*addr_of!((*b).run).cast());",
            "union": lambda: "union W { n: usize, f: F } (W { n: *addr_of!((*b).run).cast::<usize>() }.f)();"} if self.kind == "fn" else {}
        def many(text): return text.replace("ONE", "(*b).run")
        return self.choose("read", {
            **number, "direct": lambda: "((*b).run)();", "variable": lambda: "let f = (*b).run; f();", "copied": lambda: "let c = *b; (c.run)();", "read": lambda: "let c = read(b); (c.run)();",
            "called": lambda: f"{call()}(b);", "reference": lambda: f"{call('(b.run)();', 'b: &Bx')}(&*b);", "wrapped": lambda: f"let y = Wrap {{ x: 0, p: b }}; {call('((*w.p).run)();', 'w: &Wrap')}(&y);", "wrapped_by_value": lambda: f"{call('((*w.p).run)();', 'w: Wrap')}(Wrap {{ x: 0, p: b }});",
            "by_value": lambda: f"{call('(b.run)();', 'b: Bx')}(*b);", "applied": lambda: f"{self.helper('', 'f: unsafe fn(*mut Bx), b: *mut Bx', 'f(b);')}({call()}, b);", "array": lambda: many(f"let all = [{self.quiet} as F, ONE]; all[k & 1]();"),
            "chosen": lambda: many(f"let f: F = if k > 0 {{ ONE }} else {{ {self.quiet} }}; f();"), "answered": lambda: f"{self.helper('F', 'b: *mut Bx', '(*b).run')}(b)();", "option": lambda: many("let f = Some(ONE); if let Some(f) = f { f() }"),
            "each": lambda: many("[ONE].iter().for_each(|f| f());"), "pushed": lambda: many("let mut all: Vec<F> = vec![]; all.push(ONE); for f in &all { f(); }"), "boxed": lambda: many("let c: Box<dyn Fn()> = Box::new(ONE); c();"),
            "closure": lambda: "let c = || ((*b).run)(); c();", "generic": lambda: many(f"{self.helper('', 'f: impl Fn()', 'f()')}(ONE);"), "once": lambda: many("Once::new().call_once(|| (ONE)());"), "scoped": lambda: many("let f = ONE; thread::scope(|s| { s.spawn(move || f()); });"),
            "map": lambda: many("let all = std::collections::HashMap::from([(7, ONE)]); all[&7]();"), "caught": lambda: many("let f = ONE; let _ = catch_unwind(move || f());"),
            "thrown": lambda: many("let c = catch_unwind(AssertUnwindSafe(|| { resume_unwind(Box::new(ONE)); })); c.unwrap_err().downcast::<F>().unwrap()();"), "place": lambda: f"{call('(*f)();', 'f: *const F')}(addr_of!((*b).run));"})

    def waits(self):
        lock = self.lock = self.static("Mutex<()>", "Mutex::new(())")
        flag = lambda: self.static("AtomicBool", "AtomicBool::new(false)")
        def spun():
            name = flag(); return f"while !{name}.load(Ordering::Acquire) {{ std::hint::spin_loop(); }}", f"{name}.store(true, Ordering::Release);"
        def fence():
            name = flag(); return f"while !{name}.load(Ordering::Relaxed) {{}} fence(Ordering::Acquire);", f"fence(Ordering::Release); {name}.store(true, Ordering::Relaxed);"
        def condvar():
            name = self.static("Condvar", "Condvar::new()"); return f"let mut l = {lock}.lock().unwrap(); while !(*b).done {{ l = {name}.wait(l).unwrap(); }} drop(l);", f"{name}.notify_all();"
        def barrier():
            name = self.static("LazyLock<Barrier>", "LazyLock::new(|| Barrier::new(2))"); return f"{name}.wait();", f"END {name}.wait();"
        def channel():
            name = self.static("LazyLock<(Mutex<mpsc::Sender<()>>, Mutex<mpsc::Receiver<()>>)>", "LazyLock::new(|| { let (a, b) = mpsc::channel(); (Mutex::new(a), Mutex::new(b)) })")
            return f"{name}.1.lock().unwrap().recv().unwrap();", f"{name}.0.lock().unwrap().send(()).unwrap();"
        def join():
            name = self.static("Mutex<Option<thread::JoinHandle<()>>>", "Mutex::new(None)"); self.joined = name; return f"let t = loop {{ let t = {name}.lock().unwrap().take(); if let Some(t) = t {{ break t; }} }}; t.join().unwrap();", ""
        def rwlock():
            name = self.static("RwLock<bool>", "RwLock::new(false)"); return f"while !*{name}.read().unwrap() {{}}", f"*{name}.write().unwrap() = true;"
        def once():
            name = self.static("OnceLock<u8>", "OnceLock::new()"); return f"while {name}.get().is_none() {{}}", f"{name}.set(1);"
        def pipe():
            name = self.static("LazyLock<(std::io::PipeReader, std::io::PipeWriter)>", "LazyLock::new(|| std::io::pipe().unwrap())"); return f"use std::io::Read; let mut c = [0u8]; (&{name}.0).read_exact(&mut c).unwrap();", f"{{ use std::io::Write; (&{name}.1).write_all(&[1]).unwrap(); }}"
        def parked():
            name = self.static("Mutex<Option<thread::Thread>>", "Mutex::new(None)"); done = flag()
            return f"*{name}.lock().unwrap() = Some(thread::current()); while !{done}.load(Ordering::SeqCst) {{ thread::park(); }}", f"END loop {{ if let Some(t) = &*{name}.lock().unwrap() {{ {done}.store(true, Ordering::SeqCst); t.unpark(); break; }} }}"
        poll = f"loop {{ let l = {lock}.lock().unwrap(); let d = (*b).done; drop(l); if d {{ break; }} }}"
        return self.choose("wait", {"mutex": lambda: (poll, ""), "spun": spun, "fence": fence, "condvar": condvar, "barrier": barrier, "channel": channel, "join": join, "rwlock": rwlock, "once_lock": once, "pipe": pipe, "parked": parked,
            "slept": lambda: (f"thread::sleep(Duration::from_millis(60)); drop({lock}.lock().unwrap());", "")})

    def make(self):
        begin, address = self.box(); steps = []; is_plain = self.labels["box"] in ("plain", "table", "constant")
        def thread():
            text, find = self.out(); wait, tell = self.waits(); lock = self.lock; after = tell[4:] if tell.startswith("END ") else ""; tell = "" if after else tell
            self.thread = f"loop {{ let l = {lock}.lock().unwrap(); let q: *mut Bx = {find}; if !q.is_null() {{ {self.write('q', 'loud')} (*q).done = true; {tell} drop(l); {after} return; }} drop(l); thread::yield_now(); }}"
            steps.append(f"let l = {lock}.lock().unwrap(); {self.hidden(text)} drop(l);"); steps.append(self.hidden(wait))
        def callee():
            text, find = self.out(True); what = self.value(); is_own = self.labels["out"].startswith("own")
            name = self.helper("", ("q: *mut Bx, " if is_own else "") + INPUTS, ("" if is_own else f"let q: *mut Bx = {find}; ") + self.write("q", what)); steps.append(self.hidden(text)); steps.append(f"{name}({find + ', ' if is_own else ''}{PASS});")
        def itself(): text, find = self.out(True); steps.append(self.hidden(text)); steps.append(f"let q: *mut Bx = {find}; {self.write('q', self.value())}")
        def twice(): text, find = self.out(); more, _ = self.out(); steps.append(self.hidden(more)); steps.append(self.hidden(text)); steps.append(f"let q: *mut Bx = {find}; {self.write('q', self.value())}")
        def callback():
            self.labels["out"] = "-"; what = self.value(); ty = f"unsafe fn(*mut Bx, {INPUTS})".replace("k: ", "").replace("n: ", "").replace("g: ", "").replace("bytes: ", "")
            steps.append(f"{self.helper('', f'f: {ty}, b: *mut Bx, {INPUTS}', f'f(b, {PASS});')}({self.helper('', 'b: *mut Bx, ' + INPUTS, self.write('b', what))}, b, {PASS});")
        def lent(): self.labels["out"] = "-"; steps.append(self.hidden(self.write("b", self.value())))
        def outsider():
            self.labels["out"] = "-"
            def pipe():
                name = self.static("LazyLock<(std::io::PipeReader, std::io::PipeWriter)>", "LazyLock::new(|| std::io::pipe().unwrap())"); self.setup.append(f"use std::io::Write; (&{name}.1).write_all(std::slice::from_raw_parts(addr_of!(loud).cast(), size_of::<F>())).unwrap();")
                return f"use std::io::Read; (&{name}.0).read_exact(std::slice::from_raw_parts_mut(addr_of_mut!((*b).run).cast(), size_of::<F>())).unwrap();"
            def parsed():
                name = self.static("Mutex<String>", "Mutex::new(String::new())"); self.setup.append(f"*{name}.lock().unwrap() = (loud as usize).to_string();"); return f"let t = {name}.lock().unwrap().clone(); (*b).run = std::mem::transmute::<usize, F>(t.parse().unwrap());"
            steps.append(self.hidden(self.choose("how", {"copy": lambda: "copy_nonoverlapping(bytes, addr_of_mut!((*b).run).cast(), size_of::<F>());", "pipe": pipe, **({"parsed": parsed} if self.kind == "fn" else {}),
                "extended": lambda: "let mut v: Vec<u8> = vec![]; v.extend_from_slice(std::slice::from_raw_parts(bytes, size_of::<F>())); copy(v.as_ptr(), addr_of_mut!((*b).run).cast(), v.len());"})))
        def before(): self.labels["out"] = "-"; self.setup.append(f"let q = addr_of_mut!({self.plain}); {self.write('q', 'loud')}")
        def nobody(): text, _ = self.out(); steps.append(self.hidden(text))
        def started():
            self.labels["out"] = "-"; how = self.pick.choice(["let s = Sy(b); thread::spawn(move || { let s = s; let b = s.0; DO }).join().unwrap();", "let s = Sy(b); thread::scope(|all| { all.spawn(move || { let s = s; let b = s.0; DO }); });"])
            steps.append(how.replace("DO", self.write("b", self.value() if "move" not in how or True else "g")).replace("*bytes.cast::<F>()", "g").replace("*n.as_ptr().cast::<F>()", "g"))
        def late():
            self.labels["out"] = "-"; lock = self.static("Mutex<()>", "Mutex::new(())"); runs = self.helper("", "b: *mut Bx, k: usize", f"loop {{ let l = {lock}.lock().unwrap(); let d = (*b).done; drop(l); if d {{ break; }} }} {self.read()}")
            steps.append(f"let s = Sy(b); let t = thread::spawn(move || {{ let s = s; {runs}(s.0, 1) }}); let l = {lock}.lock().unwrap(); {self.write('b', self.value())} (*b).done = true; drop(l); t.join().unwrap();")
        def thrown():
            """What it writes on the way that crashes is there for whoever catches it."""
            self.labels["out"] = "-"; what = self.value(); steps.append(f"let _ = catch_unwind(AssertUnwindSafe(|| {self.helper('', 'b: *mut Bx, ' + INPUTS, f'if k > 0 {{ {self.write(chr(98), what)} resume_unwind(Box::new(1)); }}')}(b, {PASS})));")
        ways = {"before": before} if is_plain else {"nobody": nobody} if self.labels["box"] == "handed" else {"thread": thread, "callee": callee, "itself": itself, "twice": twice, "callback": callback, "lent": lent, "outsider": outsider, "nobody": nobody, "started": started, "late": late, "thrown": thrown}
        self.choose("who", ways)
        if self.labels["who"] != "late": steps.append(self.hidden(self.read()))
        text = f"{begin}let b: *mut Bx = {address}; " + " ".join(f"{{ {one} }}" if self.pick.random() < .5 and not one.startswith(("let q", "let mut own", "let own")) else one for one in steps)
        depth = self.pick.choice([0, 0, 1, 2]) if not self.inputs else 1
        for at in range(depth):
            more, given = (", ".join(self.inputs + [INPUTS]), ", ".join(self.given + [PASS])) if at == 0 and self.inputs else (INPUTS, PASS)
            text = f"{self.helper('', more, text)}({given});"
        self.labels["deep"] = str(depth); joined = f"*{self.joined}.lock().unwrap() = Some(t);" if self.joined else ""
        thread = f"let t = thread::spawn(move || unsafe {{ {self.thread} }}); {joined}" if self.thread else ""
        self.text = "\n".join(self.before) + f"\n// holds: uses nothing\npub unsafe fn f_{self.at}({INPUTS}) {{ {text} }}\npub unsafe fn begin_{self.at}(loud: F) {{ {' '.join('{ %s }' % one for one in self.setup)} {thread} }}\n"

    def word(self): return " ".join(f"{one}:{self.labels[one]}" for one in ("box", "who", "out", "how", "value", "wait", "read", "deep") if one in self.labels)


MORE = "pub trait Pipe { fn pipe(self) -> usize; } impl Pipe for usize { fn pipe(self) -> usize { if self == 0 { 0 } else { self ^ 85 } } } pub trait Back { fn back(self) -> *mut Bx; } impl Back for *mut u8 { fn back(self) -> *mut Bx { if self.is_null() { null_mut() } else { self.wrapping_sub(8).cast() } } }\n"


def main():
    holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 60
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed); wanted = set(re.split(r"[:\s]+", " ".join(sys.argv[4:]))) - {""}
    kind = [one for one in KINDS if one in wanted] or ["fn", "fn", "dyn"]; kind = pick.choice(kind); head = HEAD + KINDS[kind][0] + "\n" + MORE
    with moment.folder("others") as folder:
        scenes = [Scene(at, pick, wanted, kind) for at in range(count)]
        def compile(what, *more): return subprocess.run(["rustc", "--edition", "2021", "--error-format=json", *what, *more], cwd=folder, capture_output=True, text=True, env={**os.environ, "RUSTUP_AUTO_INSTALL": "0"})
        first = None
        for _ in range(6):
            code = head + "".join(one.text for one in scenes); open(folder + "/lib.rs", "w").write(code); done = compile(["lib.rs", "--crate-type=lib", "--emit=metadata"])
            if not done.returncode: break
            lines, whose = code.split("\n"), {}; at = head.count("\n") + 1
            for one in scenes:
                for line in range(one.text.count("\n")): whose[at + line] = one
                at += one.text.count("\n")
            said = [one for one in map(json.loads, done.stderr.splitlines()) if one.get("level") == "error"]; bad = {whose[span["line_start"]].at: one["rendered"] for one in said for span in one["spans"] if span["line_start"] in whose}
            first = first or next(((next(each for each in scenes if each.at == at), text) for at, text in bad.items()), None)
            if not bad: sys.exit(done.stderr[:3000])
            scenes = [one for one in scenes if one.at not in bad]
        if first: print(f"{count - len(scenes)} don't compile, such as {first[0].word()}:\n{first[1][:900]}")
        cases = " ".join(f"{one.at} => {{ begin_{one.at}(loud); f_{one.at}(loud, addr_of!(v).cast(), n, 1) }}" for one in scenes)
        os.makedirs(folder + "/run"); os.makedirs(folder + "/ask"); open(folder + "/ask/a.rs", "w").write(code)
        two = "[loud as usize, 0]" if kind == "fn" else "std::mem::transmute(loud)"
        open(folder + "/main.rs", "w").write(code + f"""fn say() {{ println!("LOUD"); }}
fn main() {{ let loud: F = {'say' if kind == 'fn' else '&say'}; std::panic::set_hook(Box::new(|_| {{}})); thread::spawn(|| {{ thread::sleep(Duration::from_secs(6)); std::process::exit(7) }});
unsafe {{ let v = loud; let n: [usize; 2] = {two}; match std::env::args().nth(1).unwrap().parse::<usize>().unwrap() {{ {cases} _ => {{}} }} }} std::process::exit(0) }}""")
        done = compile(["main.rs", "-o", "main"])
        if done.returncode: sys.exit("".join(json.loads(one).get("rendered") or "" for one in done.stderr.splitlines())[:4000])
        def run(one):
            done = subprocess.run([folder + "/main", str(one.at)], capture_output=True)
            return "loud" if b"LOUD" in done.stdout else "quiet" if done.returncode == 0 else f"ends with {done.returncode}: {done.stderr[-300:]}"
        with ThreadPoolExecutor(8) as pool: ran = list(pool.map(run, scenes))
        said = subprocess.run([holds, "check", "--json", folder + "/ask/a.rs"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
        answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
        tally, wrong, lost = collections.Counter(), [], collections.Counter()
        for one, what in zip(scenes, ran):
            answer = answers.get(f"f_{one.at}")
            if answer is None: wrong.append((one, "no answer " + said.stdout[:300])); continue
            is_open = bool(answer["open"]) or "prints" in answer["needs"]; tally[f"{what if what in ('loud', 'quiet') else 'breaks'}, {'open' if is_open else 'known'}"] += 1
            if what == "loud" and not is_open: wrong.append((one, f"kept with {answer['needs']}"))
            if what == "quiet" and is_open: lost[one.word()] += 1
            if what not in ("loud", "quiet") and os.environ.get("SHOW"): print(what, one.word(), "\n" + one.text)
        for one, why in wrong[:int(os.environ.get("MOST", 3))]: print(f"WRONG: f_{one.at} {why}, but LOUD ran: {one.word()}\n{one.text}")
        for one, _ in wrong: print("wrong with", one.word())
        if os.environ.get("LOST"): print("\n".join(f"open, and nothing loud ran: {one}" for one in lost))
        print(f"seed {seed}, {kind}: {len(scenes)} functions, {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items())))
        sys.exit(bool(wrong))


if __name__ == "__main__": main()
