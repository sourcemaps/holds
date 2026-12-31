"""The project has an allocator of its own that asks for the process id. Each function runs once: if the allocator ran in it and the answer has neither `computer` nor a reason why it's open, that's WRONG.
usage: dice_memory.py HOLDS [functions, 150] [seed]"""
import json, os, random, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """#![allow(warnings)]
use std::alloc::{GlobalAlloc, Layout, System}; use std::borrow::Cow; use std::cell::*; use std::collections::*; use std::rc::Rc; use std::sync::atomic::{AtomicU32, Ordering::SeqCst}; use std::sync::{mpsc, Arc, Mutex};
pub static RAN: AtomicU32 = AtomicU32::new(0); pub struct Own; #[global_allocator] static A: Own = Own;
pub fn note(one: u32) { if std::process::id() > 0 { RAN.fetch_or(one, SeqCst); } }
unsafe impl GlobalAlloc for Own { unsafe fn alloc(&self, x: Layout) -> *mut u8 { ALLOC System.alloc(x) } unsafe fn dealloc(&self, p: *mut u8, x: Layout) { FREE System.dealloc(p, x) }
    unsafe fn realloc(&self, p: *mut u8, x: Layout, n: usize) -> *mut u8 { GROW System.realloc(p, x, n) } unsafe fn alloc_zeroed(&self, x: Layout) -> *mut u8 { ZERO System.alloc_zeroed(x) } }
pub struct Node { pub next: Option<Box<Node>>, pub name: String } pub trait Say { fn say(&self) -> String { String::from("a") } } impl Say for u8 {}
thread_local! { static T: RefCell<Vec<u8>> = RefCell::new(vec![]); }
pub trait Twice { fn concat_twice(&self) -> Vec<u8>; } impl Twice for Vec<u8> { fn concat_twice(&self) -> Vec<u8> { [&self[..], &self[..]].concat() } }
"""
KINDS = [("String", 'String::from("abc")', """x.push_str("de");@x.insert(0, 'a');@x.clear();@x.shrink_to_fit();@let y = x.clone();@let y = x.replace("a", "bb");@x.reserve(100);@let y = x.to_uppercase();@let y = format!("{x}!");@let y: Vec<char> = x.chars().collect();@let y = x.trim();
            @let y = x.len();@let y = x.split_off(1);@let y = x.repeat(3);@let y = std::mem::take(x);@x.truncate(1);@let y = x.find('b');"""),
         ("Vec<u8>", "vec![3u8, 1, 2]", """x.push(1);@x.extend_from_slice(&[1; 50]);@x.sort();@x.sort_by_key(|a| std::cmp::Reverse(*a));@x.resize(40, 0);@let y = vec![0u8; 9];@let y: Vec<u8> = x.iter().map(|a| a ^ 1).collect();@let y = x.iter().max();@x.dedup();@let y = x.concat_twice();@let y = x.drain(1..).count();
            @let y = x.to_vec();@let y = x.clone().into_boxed_slice();@x.reverse();@x.insert(1, 4);@let y = String::from_utf8_lossy(x);@let y = x.binary_search(&2);@*x = Vec::new();@x.append(&mut vec![1]);"""),
         ("HashMap<String, u8>", 'HashMap::from([(String::from("a"), 1)])', """x.insert(String::new(), 2);@x.remove("a");@x.clear();@let y = x.get("a");@let y = x.clone();@x.retain(|_, a| *a > 1);@let y = x.len();@*x.entry(String::from("b")).or_default() = 1;@let y: Vec<_> = x.keys().collect();"""),
         ("BTreeMap<u8, String>", 'BTreeMap::from([(1, String::from("a"))])', "x.insert(2, String::new());@x.remove(&1);@x.pop_first();@x.clear();@let y = x.range(0..).next();@let y = x.clone();@let y = x.first_key_value();"), ("VecDeque<u8>", "VecDeque::from([1u8, 2])", "x.push_front(1);@x.pop_back();@x.make_contiguous();@x.rotate_left(1);@x.shrink_to_fit();"),
         ("Rc<String>", 'Rc::new(String::from("a"))', "let y = x.clone();@Rc::make_mut(x).push('a');@*x = Rc::new(String::new());@let y = Rc::downgrade(x);@let y = x.len();"), ("Arc<Mutex<Vec<u8>>>", "Arc::new(Mutex::new(vec![1u8]))", 'x.lock().unwrap().push(1);@let y = x.clone();@let y = x.lock().unwrap().len();@let y = format!("{x:?}");'),
         ("Option<Box<Node>>", 'Some(Box::new(Node { next: None, name: String::from("n") }))', "x.take();@let y = x.as_ref().map(|a| a.name.len());@*x = Some(Box::new(Node { next: x.take(), name: String::new() }));@x.as_mut().unwrap().name.push('a');"), ("Cow<'static, str>", 'Cow::Borrowed("a")', "x.to_mut().push('a');@let y = x.len();@let y = x.clone();@let y = x.clone().into_owned();"),
         ("Box<dyn Say>", "Box::new(1u8)", "let y = x.say();@*x = Box::new(2u8);"), ("BinaryHeap<u8>", "BinaryHeap::from([1u8, 2])", "x.push(3);@x.pop();@let y = x.peek();"), ("LinkedList<u8>", "LinkedList::from([1u8])", "x.push_back(3);@x.pop_front();@let y = x.front();"),
         ("u8", "7u8", """let y = x.to_string();@let y = Box::new(*x);@let (a, b) = mpsc::channel(); a.send(*x).ok(); let y = b.recv();@T.with(|a| a.borrow_mut().push(*x));@let y = "x".parse::<u8>().map_err(|e| e.to_string());@let y = "a b".split(' ').map(String::from).collect::<Vec<_>>();@let y = [3u8, 1].iter().sum::<u8>();
            @let y = ["a", "b"].join("-");@let y: Result<u8, Box<dyn std::error::Error>> = Err("a".into());@let y = std::ffi::CString::new("a");@let y = std::path::Path::new("a").join("b");@let y = char::from(*x);@let y = Rc::<str>::from("a");""")]

bad = 0
with moment.folder("memory") as top:
    # Only some of the four say anything, and `needs` has to tell which of them run
    loud = [pick.random() < .6 for _ in range(4)]; head = HEAD; text, runs, all = "", "", []
    if not any(loud): loud[pick.randrange(4)] = True
    for at, word in enumerate(["ALLOC", "FREE", "GROW", "ZERO"]): head = head.replace(word, f"note({1 << at});" if loud[at] else "", 1)
    for number in range(much):
        ty, made, ways = pick.choice(KINDS); name = f"f{number}"
        if pick.random() < .15: line, call = f"pub fn {name}(x: {ty}) {{ drop(x) }}", f"{name}(x); let ran = RAN.load(SeqCst);"
        else: line, call = f"pub fn {name}(x: &mut {ty}) {{ {pick.choice(ways.split('@')).strip()} }}", f"{name}(&mut x); let ran = RAN.load(SeqCst);"
        text += f"// holds: uses nothing\n{line}\n"; all.append((name, line)); runs += f"    {{ let mut x: {ty} = {made}; RAN.store(0, SeqCst); {call} if ran > 0 {{ println!(\"{name}\"); }} }}\n"
    os.makedirs(top + "/src"); open(top + "/Cargo.toml", "w").write('[package]\nname = "memory"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n'); open(top + "/src/lib.rs", "w").write(head + text)
    open(top + "/run.rs", "w").write(head + text + "fn main() {\n" + runs + "}\n"); ran = subprocess.run(["rustc", "--edition=2021", "-o", top + "/run", top + "/run.rs"], capture_output=True, text=True)
    if ran.returncode: sys.exit(ran.stderr[:2500])
    truth = set(subprocess.run([top + "/run"], capture_output=True, text=True).stdout.split())
    said = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout; answers = {one["function"]: one for one in map(json.loads, said.splitlines()) if one.get("function")}; quiet = kept = 0
    for name, line in all:
        one = answers.get(name, {}); knows = "computer" in one.get("needs", []) or one.get("open"); quiet += name not in truth; kept += name not in truth and one.get("promise") == "kept"
        if name in truth and not knows or not one.get("promise"):
            bad += 1
            if bad <= int(os.environ.get("N", 12)): print(f"{line}: {one.get('promise')} {one.get('needs')} {one.get('open')}")
        elif name not in truth and one.get("promise") != "kept" and "SHOW" in os.environ: print("  not kept:", line, one.get("needs"), one.get("open"))
print(f"seed {seed}: {len(all)} functions, allocator says something in {loud}, ran in {len(truth)}, {bad} WRONG; didn't run in {quiet}, kept {kept}"); sys.exit(bad > 0)
