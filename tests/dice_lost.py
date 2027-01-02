"""A function with a limit, or the address of a room, takes random ways through loops, enums, structs, lists and numbers, and is handed out in the end. A program around
that calls whatever it has got with 99, or writes there. If that reached the function or changed the room, "ok" is WRONG: then `holds` has forgotten on the way what it
had in its hands. A third of the functions are safe Rust, a third are C. The others get lists of boxes and references, and change what's behind some of their elements by
several indices: an element must still be what was put there, unless another index was the same one.   usage: dice_lost.py HOLDS [functions, 120] [seed]"""
import collections, json, os, random, subprocess, sys, moment
holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 120
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)

# How a number hides what it was made of, and how to get that back
HIDES = [("{} | 1", "{} & ~1"), ("{} ^ 1", "{} ^ 1"), ("{} + 1", "{} - 1"), ("{} - 8", "{} + 8"), ("{} << 1", "{} >> 1"), ("{} << 8 | 5", "{} >> 8"), ("~{}", "~{}"), ("{}", "{}"), ("{} * 3", "{} / 3")]
# The same function or address always takes the place of one mark, and something harmless that of the others
MARK = "\0"

def block(steps, loops, deep):
    """Some steps, one after the other, some of them in loops and behind conditions."""
    found = []
    for _ in range(pick.choice([1, 1, 2, 3])):
        inner = block(steps, loops, deep - 1) if deep and pick.random() < .55 else None
        found.append(pick.choice(steps) if inner is None else pick.choice(loops).replace("BODY", inner).replace("i_", f"i{pick.randrange(10**6)}_"))
    return " ".join(found)
def filled(text, real, harmless):
    """One of the marks is the real one."""
    parts = text.split(MARK); at = pick.randrange(len(parts) - 1)
    return "".join(part + (real if here == at else harmless) * (here < len(parts) - 1) for here, part in enumerate(parts))

# --- Rust

RUST = """#![allow(unused, static_mut_refs)]
type Code = fn(u8) -> u8;
#[derive(Clone, Copy, Default)] pub enum Action { #[default] Nothing, Idle(u8), Run(Code), Both { at: u8, run: Code } }
#[derive(Clone, Copy, Default)] pub struct Job { pub has: bool, pub run: Option<Code>, pub then: Action }
#[derive(Default)] pub struct Place { pub action: Action, pub job: Job, pub slot: Option<Code>, pub table: [Action; 2], pub made: Option<Box<Action>>, pub list: Vec<Action>, pub number: usize, pub decimal: f64 }
// holds: month is 1..=12
pub fn days(month: u8) -> u8 { SEEN month }
pub fn plain(a: u8) -> u8 { a / 2 }
"""
RUST_STEPS = [
    f"action = Action::Run({MARK});", f"action = Action::Run({MARK});", f"action = Action::Both {{ at: n as u8, run: {MARK} }};", "action = Action::Nothing;", "action = Action::Idle(n as u8);", f"job.run = Some({MARK});",
    f"job = Job {{ has: true, run: Some({MARK}), then: Action::Nothing }};", f"job.then = Action::Run({MARK});", f"slot = Some({MARK});", "slot = None;", f"table[n as usize % 2] = Action::Run({MARK});", f"table[1] = Action::Run({MARK});",
    "std::mem::swap(&mut action, &mut job.then);", "table[0] = std::mem::take(&mut action);", "if let Action::Run(f) | Action::Both { run: f, .. } = action { slot = Some(f); }", "if let Some(f) = slot.take() { action = Action::Run(f); }",
    f"made = Some(Box::new(Action::Run({MARK})));", "if let Some(one) = &made { action = **one; }", "if let Some(one) = &mut made { **one = action; }", f"list.push(Action::Run({MARK}));", "if let Some(one) = list.pop() { table[1] = one; }",
    f"number = HIDE({MARK} as Code as usize);", f"decimal = f64::from_bits(HIDE({MARK} as Code as usize) as u64).mul_add(1.0, 0.0);", "number = decimal.to_bits() as usize;", "total += n;",
]
RUST_LOOPS = ["for i_ in 0..n { BODY }", "let mut i_ = 0; while i_ < n { BODY i_ += 1; }", "let mut i_ = n; loop { if i_ == 0 { break; } i_ -= 1; BODY }", "for i_ in 0..n { if i_ == 1 { BODY } }", "if n > 1 { BODY }", "if n % 2 == 0 { BODY } else { total += 1; }", "for i_ in [1u32, 2, 3] { if i_ > n { continue; } BODY }"]
RUST_ENDS = ["out.action = action;", "out.job = job;", "out.slot = slot;", "out.table = table;", "out.made = made;", "out.list = list;", "out.number = number;", "out.decimal = decimal;"]
def rust(i, hide):
    while True:
        text = block(RUST_STEPS, RUST_LOOPS, 2) + " " + " ".join(sorted(pick.sample(RUST_ENDS, pick.randrange(2, 8))))
        if MARK in text: break
    text = filled(text, "days", "plain").replace("~", "!"); before, *others = text.split("HIDE(")
    for one in others: inside, rest = one.split(")", 1); before += "(" + hide[0].replace("{}", f"({inside})").replace("~", "!").replace("+ 1", "+ 1usize") + ")" + rest
    return f"pub fn f{i}(n: u32, out: &mut Place) {{ let (mut action, mut job, mut slot, mut table) = (Action::Nothing, Job::default(), None::<Code>, [Action::Idle(1); 2]); let (mut made, mut list, mut number, mut total) = (None::<Box<Action>>, Vec::<Action>::new(), 0usize, 0u32); let mut decimal = 0f64; {before} }}"
def rust_main(hides):
    calls = "\n".join(f"for n in 0..5 {{ unsafe {{ GOT = 0; let mut p = Place::default(); f{i}(n, &mut p); reach(&p); for n in [p.number, p.decimal.to_bits() as usize] {{ if n == 0 {{ continue; }} std::mem::transmute::<usize, Code>({back.format('n').replace('~', '!')})(99); }} if GOT == 99 {{ hit = true; }} }} }} println!(\"{{}}\", hit as u8); hit = false;" for i, (_, back) in hides)
    return f"""static mut GOT: u8 = 0;
fn call(one: &Action) {{ if let Action::Run(f) | Action::Both {{ run: f, .. }} = one {{ f(99); }} }}
fn reach(p: &Place) {{ call(&p.action); call(&p.job.then); p.table.iter().chain(&p.list).chain(p.made.as_deref()).for_each(call); p.job.run.into_iter().chain(p.slot).for_each(|f| {{ f(99); }}); }}
fn main() {{ let mut hit = false; {calls} }}
"""

# --- C

C = """#include <emmintrin.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef int (*code)(int);
struct job { int has; code run; int *to; };
struct place { struct job job, table[2], *made; uintptr_t number, big[100]; void *any; };
extern void others(struct place *);
// holds: month is 1..=12
int days(int month);
static int plain(int a) { return a; }
static int spare;
"""
C_SET = "JOB.MEMBER = {0}; JOB.has = 1;".format(MARK)
C_STEPS = [C_SET.replace("JOB", one) for one in ["job", "job", "table[n & 1]", "table[1]"]] + [
    "job.has = 0;", "job = table[0];", "table[1] = job;", "memcpy(&table[0], &job, sizeof job);", "if (made) job = *made;", "if (made) *made = job;",
    "if (!made && !(made = calloc(1, sizeof *made))) exit(1); " + C_SET.replace("JOB.", "made->"), "if (made && !(made = realloc(made, sizeof *made * ((n & 3) + 1)))) exit(1);",
    f"number = HIDE((uintptr_t){MARK});", f"number = HIDE((uintptr_t){MARK});", f"any = (void *){MARK};", "any = 0;", f"{{ uintptr_t at = (uintptr_t){MARK}; unsigned low = at, high = at >> 32; number = HIDE(((uintptr_t)high << 32 | low)); }}",
    f"{{ uintptr_t all = -(uintptr_t)(n & 1); number = HIDE(((uintptr_t){MARK} & all | (uintptr_t)OTHER & ~all)); }}", "total += n;",
    # In places that nobody knows, and through what the form has no words for
    "memset(&job, 0, sizeof job);", "memset(table, 0, (n & 1) * sizeof *table);", f"big[(unsigned)n * 7 % 100] = HIDE((uintptr_t){MARK});", "number = big[(unsigned)n * 7 % 100];", "number = big[7];", "memcpy(big + 50, big, 40 * sizeof *big);", "memset(big, 0, (n & 31) * sizeof *big);",
    f"{{ __m128i both = _mm_set1_epi64x(HIDE((uintptr_t){MARK})); number = _mm_cvtsi128_si64(both); }}", f"{{ long double far = HIDE((uintptr_t){MARK}); number = (uintptr_t)far; }}",
]
C_LOOPS = ["for (int i_ = 0; i_ < n; i_++) { BODY }", "{ int i_ = 0; while (i_ < n) { BODY i_++; } }", "{ int i_ = n; do { BODY } while (i_ > 0 && --i_ > 0); }", "for (int i_ = 0; i_ < n; i_++) { if (i_ == 1) { BODY } }", "if (n > 1) { BODY }", "if (n & 1) { total++; } else { BODY }"]
C_ENDS = ["out->job = job;", "out->table[1] = table[1];", "memcpy(out->table, table, sizeof table);", "out->made = made;", "out->number = number;", "out->any = any;", "memcpy(out->big, big, sizeof big);"]
def c(i, hide, is_room):
    while True:
        text = block(C_STEPS, C_LOOPS, 2) + " " + " ".join(sorted(pick.sample(C_ENDS, pick.randrange(2, 7))))
        if MARK in text: break
    text = filled(text, "&x" if is_room else "days", "&spare" if is_room else "plain").replace("MEMBER", "to" if is_room else "run").replace("OTHER", "&y" if is_room else "plain")
    while "HIDE(" in text:
        at = text.index("HIDE("); end, deep = at + 5, 1
        while deep: deep += {"(": 1, ")": -1}.get(text[end], 0); end += 1
        text = text[:at] + "(" + hide[0].replace("{}", f"({text[at + 5:end - 1]})") + ")" + text[end:]
    rooms = "struct job job, table[2], *made = 0; job.has = table[0].has = table[1].has = 0; uintptr_t number = 0, big[100] = {0}; void *any = 0; unsigned total = 0;"
    if is_room: return f"// holds: gives 0\nint f{i}(int n, struct place *out) {{ int x = 0, y = 0; {rooms} {text} others(out); return x; }}"
    return f"void f{i}(int n, struct place *out) {{ {rooms} {text} }}"
def c_main(hides):
    use = lambda what: f"if (is_room) *(int *)({what}) = 42; else ((code)({what}))(99);"
    backs = " ".join(f"case {i}: n = {back.format('n')}; break;" for i, (_, back), _ in hides)
    calls = "\n".join(f"for (int n = 0; n < 5; n++) {{ now = {i}; is_room = {int(is_room)}; got = 0; struct place p; memset(&p, 0, sizeof p); " + (f"if (f{i}(n, &p)) hit = 1;" if is_room else f"f{i}(n, &p); others(&p); if (got == 99) hit = 1;") + ' } printf("%d\\n", hit); hit = 0;' for i, _, is_room in hides)
    return f"""#include <stdio.h>
static int now, is_room, got; int days(int month) {{ got = month; return month; }}
static void reach(struct job *one) {{ if (one && one->has) {{ if (is_room) *one->to = 42; else one->run(99); }} }}
void others(struct place *p) {{ reach(&p->job); reach(&p->table[0]); reach(&p->table[1]); reach(p->made); if (p->any) {{ {use('p->any')} }} for (int i = 0; i <= 100; i++) {{ uintptr_t n = i == 100 ? p->number : p->big[i]; if (!n) continue; switch (now) {{ {backs} }} {use('n')} }} }}
int main(void) {{ int hit = 0; {calls} return 0; }}
"""

# --- lists, and two indices that may be the same

LISTS = """#![allow(unused)]
pub struct Item { pub flag: u64, pub value: Box<i32> }
pub fn touch(one: &mut Box<i32>) { **one = 42; }
pub fn touch_it(one: &mut i32, deep: u32) { if deep > 0 { touch_it(one, deep - 1) } else { *one = 42; } }
"""
LIST_PLACES = ["*boxes[AT]", "*boxes[AT]", "*refs[AT]", "*items[AT].value", "*rows[AT][0]", "**deep[AT]"]
LIST_STEPS = ["PLACE = VAL;"] * 8 + ["items[AT].flag = VAL as u64;", "items[AT].flag = 1;", "boxes.swap(0, 1);", "boxes[AT] = Box::new(VAL);", "*deep[AT] = Box::new(VAL);", "touch(&mut boxes[AT]);", "touch_it(&mut items[AT].value, i as u32);", "run(&mut items[AT].value);",
    "{ let one = &mut *boxes[AT]; *one = VAL; }", "std::mem::swap(&mut *boxes[AT], &mut *refs[AT]);", "if PLACE == VAL { PLACE = VAL; }", "other[AT] = VAL;"]
LIST_LOOPS = ["for i_ in 0..n { BODY }", "let mut i_ = n; while i_ > 0 { i_ -= 1; BODY }", "for i_ in 0..n { if i_ == i { BODY } }", "for i_ in 1..n { BODY }", "if i != k { BODY }", "if i == 1 { BODY } else { total += 1; }", "for one in boxes.iter_mut() { **one = VAL; }", "for one in items.iter_mut() { *one.value = VAL; }"]
def lists(i):
    """The first line puts something there, and the last one looks whether it's still there."""
    def sure(text, more=()):
        while "AT" in text: text = text.replace("AT", pick.choice(["0", "1", "i", "k", "i", "k", "n - 1", "(i + 1) % n", *more * 3]), 1)
        while "VAL" in text: text = text.replace("VAL", pick.choice(["0", "7", "42"]), 1)
        return text
    place, steps = sure(pick.choice(LIST_PLACES)), []
    for _ in range(pick.choice([1, 1, 2, 2, 3, 4])):
        step = pick.choice(LIST_STEPS); name = f"i{pick.randrange(10**6)}_"; loop = pick.choice(LIST_LOOPS) if pick.random() < .4 else None
        while "PLACE" in step: step = step.replace("PLACE", place if pick.random() < .15 else pick.choice(LIST_PLACES), 1)
        steps.append(sure(loop.replace("BODY", step).replace("i_", name), (name,) if "i_" in loop else ()) if loop else sure(step))
    value = pick.choice([0, 7, 42])
    return f"// holds: gives {value}\npub fn f{i}(boxes: &mut [Box<i32>], refs: &mut [&mut i32], items: &mut Vec<Item>, rows: &mut [Vec<Box<i32>>], deep: &mut [Box<Box<i32>>], other: &mut [i32], i: usize, k: usize, run: fn(&mut i32)) -> i32 {{ let n = boxes.len(); let mut total = 0; if n < 2 || refs.len() != n || items.len() != n || rows.len() != n || deep.len() != n || other.len() != n || i >= n || k >= n || rows[0].is_empty() || rows[1].is_empty() || rows[i].is_empty() || rows[k].is_empty() {{ return {value}; }} {place} = {value}; {' '.join(steps)} {place} }}", value
def lists_main(values):
    look = "let mut spare: Vec<i32> = vec![1; n]; let mut boxes: Vec<Box<i32>> = (0..n).map(|_| Box::new(1)).collect(); let mut refs: Vec<&mut i32> = spare.iter_mut().collect(); let mut items: Vec<Item> = (0..n).map(|_| Item { flag: 0, value: Box::new(1) }).collect(); let mut rows: Vec<Vec<Box<i32>>> = (0..n).map(|_| vec![Box::new(1)]).collect(); let mut deep: Vec<Box<Box<i32>>> = (0..n).map(|_| Box::new(Box::new(1))).collect(); let mut other = vec![1; n];"
    return "fn main() { let mut hit = false; " + "\n".join(f"for n in 2..5usize {{ for i in 0..n {{ for k in 0..n {{ {look} let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f{i}(&mut boxes, &mut refs, &mut items, &mut rows, &mut deep, &mut other, i, k, |one| *one = 42))); hit |= got.is_ok_and(|one| one != {value}); }} }} }} println!(\"{{}}\", hit as u8); hit = false;" for i, value in enumerate(values)) + " }\n"

def run(args):
    done = subprocess.run(args, capture_output=True, text=True)
    if done.returncode: sys.exit(f"seed {seed}: {args[0]} ends with {done.returncode}: {done.stderr[:3000]}")
    return done.stdout.split()
with moment.folder("lost") as top:
    hides = [(i, pick.choice(HIDES)) for i in range(count // 3)]; ours = [rust(*one) for one in hides]
    c_hides = [(i, pick.choice(HIDES), pick.random() < .5) for i in range(count // 3)]; theirs = [c(*one) for one in c_hides]
    with_lists, values = zip(*[lists(i) for i in range(count - len(ours) - len(theirs))])
    open(f"{top}/truth.rs", "w").write(RUST.replace("SEEN", "unsafe { GOT = month; }") + "\n".join(ours) + "\n" + rust_main(hides)); run(["rustc", "--edition=2021", "-Awarnings", "-Coverflow-checks=off", f"{top}/truth.rs", "-o", f"{top}/rust"])
    open(f"{top}/truth.c", "w").write(C + "\n".join(theirs) + "\n" + c_main(c_hides)); run(["clang", "-w", "-O0", f"{top}/truth.c", "-o", f"{top}/c"])
    open(f"{top}/lists.rs", "w").write(LISTS + "\n".join(with_lists) + "\n" + lists_main(values)); run(["rustc", "--edition=2021", "-Awarnings", f"{top}/lists.rs", "-o", f"{top}/lists"])
    open(f"{top}/l.rs", "w").write(LISTS + "\n".join(with_lists) + "\n"); open(f"{top}/a.rs", "w").write(RUST.replace("SEEN ", "") + "\n".join(ours) + "\n"); open(f"{top}/b.c", "w").write(C.replace("int days(int month);", "int days(int month) { return month; }") + "\n".join(theirs) + "\n")
    tally, wrong = collections.Counter(), []
    for file, texts, truth in ("a.rs", ours, run([f"{top}/rust"])), ("b.c", theirs, run([f"{top}/c"])), ("l.rs", with_lists, run([f"{top}/lists"])):
        ran = subprocess.run([holds, "check", "--json", f"{top}/{file}"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": f"{top}/cache"}); said = {}
        for one in map(json.loads, ran.stdout.splitlines()):
            if one.get("function"): said[one["function"]] = {each["verdict"] for each in one.get("types", [])}
        for i, text in enumerate(texts):
            got = said.get(f"f{i}") or {"nothing"}; got = next(one for one in ["mistake", "unsure", "ok", "nothing"] if one in got); is_reached = truth[i] == "1"
            tally[f"{ {'a.rs': 'rs', 'b.c': 'c', 'l.rs': 'lists'}[file]}, {'reached' if is_reached else 'not reached'}: {got}"] += 1
            if got == "nothing" or got == ("ok" if is_reached else "mistake"): wrong.append(f"WRONG {got}: {text}")
print("\n".join(wrong[:6])); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
