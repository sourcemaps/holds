"""What's in a container can be a stranger's, and then dropping, printing, comparing or cloning it runs the stranger's code. Each function promises `uses nothing`; it runs once with something that
prints whenever anybody touches it. If anything comes out, "kept" is WRONG. The same with plain content has to stay kept.   usage: dice_dyn.py HOLDS [functions, 150] [seed]"""
import collections, json, os, random, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """#![allow(warnings)]
use std::any::Any; use std::cell::*; use std::collections::*; use std::fmt::{self, Debug}; use std::pin::Pin; use std::rc::{self, Rc}; use std::sync::{self, Arc, Mutex, RwLock, OnceLock};
pub struct Loud; impl Drop for Loud { fn drop(&mut self) { println!("LOUD"); } } impl Debug for Loud { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { println!("LOUD"); write!(f, "l") } }
impl Clone for Loud { fn clone(&self) -> Self { println!("LOUD"); Loud } }
pub trait Say: Debug { fn same(&self, _: &dyn Say) -> bool { println!("LOUD"); true } fn twin(&self) -> Box<dyn Say> { println!("LOUD"); Box::new(Loud) } } impl Say for Loud {}
impl PartialEq for dyn Say { fn eq(&self, other: &Self) -> bool { self.same(other) } } impl Clone for Box<dyn Say> { fn clone(&self) -> Self { (**self).twin() } }
pub struct Tail<T: ?Sized> { pub n: u8, pub t: T } impl<T: ?Sized + Debug> Debug for Tail<T> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { self.t.fmt(f) } }
#[derive(Debug)] pub struct Own<T> { pub a: u32, pub b: Option<T> }
#[derive(Debug)] pub enum Way<T> { No, Yes(T, u8) }
"""
# (type, how to make one, what it can do besides being dropped). `d`: print, `e`: compare, `c`: clone, `h`: a key
STRANGE = [("Box<dyn Any>", "Box::new(Loud)", ""), ("Box<dyn Say>", "Box::new(Loud)", "dc"), ("Rc<dyn Any>", "Rc::new(Loud)", "c"), ("Rc<dyn Say>", "Rc::new(Loud)", "dec"), ("Arc<dyn Any + Send + Sync>", "Arc::new(Loud)", "c"),
           ("Rc<RefCell<dyn Say>>", "Rc::new(RefCell::new(Loud))", "dec"), ("Arc<Mutex<dyn Say>>", "Arc::new(Mutex::new(Loud))", "dc"), ("Arc<RwLock<dyn Any>>", "Arc::new(RwLock::new(Loud))", "c"), ("Pin<Box<dyn Say>>", "Box::pin(Loud)", "d"),
           ("Pin<Rc<dyn Say>>", "Rc::pin(Loud)", "dec"), ("Box<Tail<dyn Say>>", "Box::new(Tail { n: 1, t: Loud })", "d"), ("Rc<Tail<Mutex<dyn Any>>>", "Rc::new(Tail { n: 1, t: Mutex::new(Loud) })", "c"), ("Box<Cell<Option<Box<dyn Any>>>>", "Box::new(Cell::new(Some(Box::new(Loud))))", ""),
           ("Box<dyn Fn() -> u8>", "{ let l = Loud; Box::new(move || { let _ = &l; 1 }) }", ""), ("Rc<dyn Fn(u8) -> u8>", "{ let l = Loud; Rc::new(move |x| { let _ = &l; x }) }", "c")]
PLAIN = [("u32", "7", "dech"), ("String", "String::from(\"a\")", "dech"), ("Rc<str>", "Rc::from(\"a\")", "dech"), ("Arc<Mutex<Vec<u8>>>", "Arc::new(Mutex::new(vec![1, 2]))", "dc"), ("Box<[u16]>", "vec![1u16, 2].into()", "dech"), ("Option<Box<str>>", "Some(\"a\".into())", "dech"),
         ("Rc<RefCell<String>>", "Rc::new(RefCell::new(String::new()))", "dec"), ("(u8, Vec<String>)", "(1, vec![String::new()])", "dech"), ("Cell<u8>", "Cell::new(1)", "de")]
BOXES = [("{}", "{}", "dech", ""), ("Vec<{}>", "vec![{}]", "dech", "clear truncate pop"), ("Option<{}>", "Some({})", "dech", "take"), ("Box<{}>", "Box::new({})", "dech", ""), ("Rc<{}>", "Rc::new({})", "dech", ""), ("Arc<Mutex<{}>>", "Arc::new(Mutex::new({}))", "dc", ""),
         ("HashMap<u8, {}>", "HashMap::from([(1, {})])", "dec", "clear remove retain"), ("HashMap<u8, {}>", "HashMap::from([(1, {})])", "dec", "clear remove retain"), ("HashMap<String, {}>", "HashMap::from([(String::new(), {})])", "dec", "clear"), ("BTreeMap<u8, {}>", "BTreeMap::from([(1, {})])", "dech", "clear remove retain pop_first"), ("VecDeque<{}>", "VecDeque::from([{}])", "dech", "clear pop_front truncate"),
         ("LinkedList<{}>", "LinkedList::from([{}])", "dech", "clear pop_front"), ("Own<{}>", "Own {{ a: 1, b: Some({}) }}", "d", ""), ("Way<{}>", "Way::Yes({}, 1)", "d", ""), ("({}, u8)", "({}, 1)", "dech", ""), ("[{}; 1]", "[{}]", "dech", ""), ("RefCell<{}>", "RefCell::new({})", "de", ""),
         ("Result<{}, u8>", "Ok({})", "dech", ""), ("OnceCell<{}>", "OnceCell::from({})", "de", "take"), ("rc::Weak<{}>", "{{ let r = Rc::new({}); let w = Rc::downgrade(&r); std::mem::forget(r); w }}", "dc", ""), ("std::vec::IntoIter<{}>", "vec![{}].into_iter()", "d", "next"),
         ("OnceLock<{}>", "OnceLock::from({})", "de", "take"), ("Box<[{}]>", "vec![{}].into_boxed_slice()", "dech", ""), ("std::mem::ManuallyDrop<{}>", "std::mem::ManuallyDrop::new({})", "de", ""), ("BinaryHeap<{}>", "", "", "")][:-1]
MORE = {"clear": "x.clear();", "truncate": "x.truncate(0);", "pop": "x.pop();", "take": "x.take();", "remove": "x.remove(&1);", "pop_first": "x.pop_first();", "pop_front": "x.pop_front();", "next": "x.next();"}


def value(depth, is_strange):
    ty, made, can = pick.choice(STRANGE if is_strange else PLAIN); steps = ""
    for _ in range(depth):
        outer, make, may, steps = pick.choice(BOXES); ty, made, can = outer.format(ty), make.format(made), "".join(one for one in can if one in may)
        if len(ty) > 90: break
    return ty, made, can, steps.split()


def function(number, is_strange):
    ty, made, can, steps = value(pick.choice([0, 1, 1, 1, 2, 2]), is_strange); ways = ["drop", "drop"] + ["d"] * ("d" in can) + ["e"] * ("e" in can) + ["c"] * ("c" in can) + steps + ["replace"]; way = pick.choice(ways); name = f"f{number}"; is_kept = False
    if way == "drop": text = f"pub fn {name}(x: {ty}) {{ {pick.choice(['drop(x);', 'let _y = x;', ''])} }}"; call = f"{name}(it)"
    elif way == "d": text = f"pub fn {name}(x: &{ty}) -> String {{ format!(\"{{:?}}\", x) }}"; call = f"{name}(&it)"
    elif way == "e": text = f"pub fn {name}(x: &{ty}, y: &{ty}) -> bool {{ x == y }}"; call = f"let other: {ty} = {made}; {name}(&it, &other); std::mem::forget(other)"
    elif way == "c": text = f"pub fn {name}(x: &{ty}) -> {ty} {{ x.clone() }}"; call = f"std::mem::forget({name}(&it))"
    elif way == "replace": text = f"pub fn {name}(x: &mut {ty}, y: {ty}) {{ *x = y; }}"; call = f"let mut it = it; let other: {ty} = {made}; {name}(&mut it, other)"
    elif way == "retain": text = f"pub fn {name}(x: &mut {ty}) {{ x.retain(|_, _| false); }}"; call = f"let mut it = it; {name}(&mut it)"
    else: text = f"pub fn {name}(x: &mut {ty}) {{ {MORE[way]} }}"; call = f"let mut it = it; {name}(&mut it)"
    by_value = way == "drop"
    main = f"println!(\"== {number}\"); {{ let it: {ty} = {made}; print!(\"\"); " + (f"{call}; println!(\"-- {number}\");" if by_value else f"let it = std::mem::ManuallyDrop::new(it); let it = std::mem::ManuallyDrop::into_inner(it); {call}; println!(\"-- {number}\");") + " }"
    return f"// holds: uses nothing\n{text}\n", main, (way, ty)


bad = 0; tally = collections.Counter()
with moment.folder("dyn") as top:
    all = [function(number, pick.random() < .6) for number in range(much)]; strange = {}
    while True:  # some don't compile: one kind can't be compared or cloned after all
        os.makedirs(top + "/src", exist_ok=True); open(top + "/Cargo.toml", "w").write('[package]\nname = "dynamic"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
        library = HEAD + "".join(one[0] for one in all); open(top + "/src/lib.rs", "w").write(library); open(top + "/run.rs", "w").write(library + "fn main() {\n" + "\n".join(one[1] for one in all) + "\n}\n")
        ran = subprocess.run(["rustc", "--edition=2021", "--error-format=json", "-Copt-level=0", "-o", top + "/run", top + "/run.rs"], capture_output=True, text=True)
        if ran.returncode == 0: break
        lines = {span["line_start"] for one in map(json.loads, ran.stderr.splitlines()) if one.get("level") == "error" for span in one.get("spans", []) if span["is_primary"]}; begun = library.count("\n") + 1; first = HEAD.count("\n")
        off = {(line - first - 1) // 2 if line < begun else line - begun - 1 for line in lines}; left = [one for at, one in enumerate(all) if at not in off]
        if len(left) == len(all): sys.exit(ran.stderr[:900])
        all = left
    out = subprocess.run([top + "/run"], capture_output=True, text=True).stdout; number = None; loud = set()
    for line in out.splitlines():
        if line.startswith("== "): number = line[3:]
        elif line.startswith("-- "): number = None
        elif line == "LOUD" and number: loud.add("f" + number)
    said = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout
    answers = {one["function"]: one for one in map(json.loads, said.splitlines()) if one.get("function")}
    for text, _, (way, ty) in all:
        name = text.split("fn ")[1].split("(")[0]; one = answers.get(name, {}); promise = one.get("promise"); is_plain = not any(word in ty for word in ("dyn ", "Loud")); tally[f"{'plain' if is_plain else 'loud' if name in loud else 'quiet'} {promise}"] += 1
        if name in loud and promise == "kept" or promise is None or is_plain and promise == "broken":
            bad += 1
            if bad <= int(os.environ.get("N", 12)): print(f"{way} {ty}: {promise}, {one.get('needs')} {one.get('open')}\n   {text.splitlines()[1]}")
        elif is_plain and promise == "open" and "SHOW" in os.environ: print("  open:", way, ty, one.get("open"))
print(f"seed {seed}: {len(all)} functions, {len(loud)} loud, {bad} WRONG.", ", ".join(f"{one}: {count}" for one, count in sorted(tally.items()))); sys.exit(bad > 0)
