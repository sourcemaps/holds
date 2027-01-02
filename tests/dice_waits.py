"""Loops in which something gets printed, locked, waited for, or in which somebody unknown is called, while there are objects with addresses in them around. The same
functions in C, Rust, Java and F#. What comes out is known without `holds`: this goes through all that can happen, and whoever has got an address may write there
whenever somebody else has a turn. So "ok" for a limit that can be broken is WRONG, and so is "mistake" for one that can't.
With a second version of `holds`, it also says which right answers only that one has: an ordinary loop that isn't decided any more is as bad as a fault.
usage: dice_waits.py HOLDS [functions, 40] [seed] [OTHER-HOLDS]   LANGS=c,rs,java,fs takes only some of them"""
import collections, json, os, random, subprocess, sys, moment
holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 40
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); other = os.path.abspath(sys.argv[4]) if len(sys.argv) > 4 else None; pick = random.Random(seed)
BIG = 8  # whatever somebody else has written there

# --- what a function does, as a list: each step is a tuple, and some have steps in them

def block(deep):
    return [step(deep) for _ in range(pick.choice([1, 2, 2, 3, 3, 4]))]
def step(deep):
    if deep and pick.random() < .3:
        return pick.choice([("even", block(deep - 1)), ("even", block(deep - 1)), ("high", block(deep - 1)), ("three", block(deep - 1))])
    kinds = ["add"] * 4 + ["xor", "twice"] + ["print", "sleep", "lock", "unknown"] * 2 + ["save", "load"] * 2 + ["copy", "back", "in", "through", "out", "either", "clear", "look"] + (["give", "give_copy"] if pick.random() < GIVES else [])
    kind = pick.choice(kinds)
    return (kind, pick.randrange(1, 8)) if kind in ("add", "xor") else (kind,)
def has(steps, kind):
    return any(one[0] == kind or isinstance(one[-1], list) and has(one[-1], kind) for one in steps)

# --- what can come of it: all states there can be. `loose`: others write during any wait, and not only when somebody unknown is called

Now = collections.namedtuple("Now", "out own copy cell own_leads copy_leads own_given copy_given cell_given")
def turn(all):
    found = set()
    for one in all:
        one = one._replace(cell_given=one.cell_given or one.own_given and one.own_leads or one.copy_given and one.copy_leads)
        for own in {one.own, BIG if one.own_given else one.own}:
            for copy in {one.copy, BIG if one.copy_given else one.copy}:
                for cell in {one.cell, BIG if one.cell_given else one.cell}: found.add(one._replace(own=own, copy=copy, cell=cell))
    return found
def small(out, change):
    return {change(one) & 7 for one in (range(8) if out == BIG else [out])}
def after(steps, all, i, loose):
    for kind, *more in steps:
        each = lambda change: {new for one in all for new in change(one)}
        outs = lambda change: each(lambda one: [one._replace(out=out) for out in change(one)])
        if kind == "add": all = outs(lambda one: small(one.out, lambda out: out + more[0]))
        elif kind == "xor": all = outs(lambda one: small(one.out, lambda out: out ^ more[0]))
        elif kind == "twice": all = outs(lambda one: small(one.out, lambda out: out * 2))
        elif kind in ("print", "sleep", "lock"): all = turn(all) if loose else all
        elif kind == "unknown": all = turn(all)
        elif kind == "save": all = each(lambda one: [one._replace(own=one.out)])
        elif kind == "load": all = outs(lambda one: [one.own])
        elif kind == "copy": all = each(lambda one: [one._replace(copy=one.own, copy_leads=one.own_leads)])
        elif kind == "back": all = each(lambda one: [one._replace(own=one.copy, own_leads=one.copy_leads)])
        elif kind == "in": all = each(lambda one: [one._replace(cell=one.out)])
        elif kind == "through": all = each(lambda one: [one._replace(cell=one.out) if one.own_leads else one])
        elif kind == "out": all = outs(lambda one: [one.cell])
        elif kind == "either": all = outs(lambda one: [one.cell if i % 2 == 0 else one.out])
        elif kind == "clear": all = each(lambda one: [one._replace(copy=0, copy_leads=False)])
        elif kind == "look": all = outs(lambda one: range(8))
        elif kind == "give": all = turn(each(lambda one: [one._replace(own_given=True)]))
        elif kind == "give_copy": all = turn(each(lambda one: [one._replace(copy_given=True)]))
        elif kind == "even": all = after(more[0], all, i, loose) if i % 2 == 0 else all
        elif kind == "high": all = after(more[0], {one for one in all if one.out > 3}, i, loose) | {one for one in all if one.out <= 3}
        elif kind == "three":
            for j in range(3): all = after(more[0], all, j, loose)
    return all
def most(steps, often, loose):
    """The highest number that comes out. `often`: so many rounds, or any number of them."""
    all = {Now(out, 0, 0, 0, True, True, False, False, False) for out in range(8)}; ever = set(all)
    for i in range(often or 60):
        new = after(steps, all, i, loose)
        if often and i % 2 == 0 and i < often - 2 and new == all and after(steps, new, i + 1, loose) == new: break
        all = new; ever |= all
    return max(one.out for one in (all if often else ever))

# --- the same in each language. `{i}` is the number of the round, and each step is one line

HEADS = {
    "c": """#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
struct node { int val; int *to; struct node *next; };
struct found { int tag; union { int *at; int number; } is; };
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
extern void unknown(void);
extern void keep(struct node *one);
""",
    "rs": """#![allow(unused)]
use std::{cell::Cell, sync::Mutex, time::Duration};
#[repr(C)] #[derive(Clone)] pub struct Node { val: Cell<i32>, to: *const Cell<i32>, next: *const Node }
extern "C" { fn unknown(); fn keep(one: *const Node); }
""",
    "java": """import java.util.*;
public class Waits {
static class Node { int val; int[] to; Node next; List<String> names; }
interface Other { void unknown(); void keep(Node one); }
""",
    "fs": """module Waits
[<AllowNullLiteral>]
type Node() =
    member val Val = 0 with get, set
    member val To: int[] = null with get, set
    member val Next: Node = null with get, set
type Other =
    abstract Unknown: unit -> unit
    abstract Keep: Node -> unit
""",
}
STEPS = {
    "c": {"add": "out = (out + {0}) & 7;", "xor": "out = (out ^ {0}) & 7;", "twice": "out = out * 2 & 7;", "print": 'printf("%d\\n", {i});', "sleep": "usleep(1000);", "lock": "pthread_mutex_lock(&lock); pthread_mutex_unlock(&lock);", "unknown": "unknown();",
          "save": "own.val = out;", "load": "out = own.val;", "copy": "copy = own;", "back": "own = copy;", "in": "cell = out;", "through": "if (own.to) *own.to = out;", "out": "out = cell;",
          "either": "{{ struct found a, b; if ({i} % 2 == 0) {{ a.tag = 1; a.is.at = &cell; }} else {{ a.tag = 0; a.is.number = out; }} b = a; out = b.tag ? *b.is.at : b.is.number; }}", "clear": "memset(&copy, 0, sizeof copy);", "look": "out = p->val & 7;",
          "give": "keep(&own);", "give_copy": "keep(&copy);", "even": "if ({i} % 2 == 0) {{", "high": "if (out > 3) {{", "three": "for (int {j} = 0; {j} < 3; {j}++) {{"},
    "rs": {"add": "out = (out + {0}) & 7;", "xor": "out = (out ^ {0}) & 7;", "twice": "out = out * 2 & 7;", "print": 'println!("{{}}", {i});', "sleep": "std::thread::sleep(Duration::from_millis(1));", "lock": "drop(lock.lock());", "unknown": "unsafe {{ unknown() }};",
           "save": "own.val.set(out);", "load": "out = own.val.get();", "copy": "copy = own.clone();", "back": "own = copy.clone();", "in": "cell.set(out);", "through": "if let Some(at) = unsafe {{ own.to.as_ref() }} {{ at.set(out); }}", "out": "out = cell.get();",
           "either": "{{ let a: Result<&Cell<i32>, i32> = if {i} % 2 == 0 {{ Ok(&cell) }} else {{ Err(out) }}; let b = a; out = match b {{ Ok(at) => at.get(), Err(number) => number }}; }}", "clear": "copy = unsafe {{ std::mem::zeroed() }};", "look": "out = p.val.get() & 7;",
           "give": "unsafe {{ keep(&own) }};", "give_copy": "unsafe {{ keep(&copy) }};", "even": "if {i} % 2 == 0 {{", "high": "if out > 3 {{", "three": "for {j} in 0..3 {{"},
    "java": {"add": "out = (out + {0}) & 7;", "xor": "out = (out ^ {0}) & 7;", "twice": "out = out * 2 & 7;", "print": "System.out.println({i});", "sleep": "Thread.sleep(1);", "lock": "synchronized (p) {{ }}", "unknown": "other.unknown();",
             "save": "own.val = out;", "load": "out = own.val;", "copy": "copy.val = own.val; copy.to = own.to;", "back": "own.val = copy.val; own.to = copy.to;", "in": "cell[0] = out;", "through": "if (own.to != null) own.to[0] = out;", "out": "out = cell[0];",
             "either": "{{ int[] at = {i} % 2 == 0 ? cell : null; out = at != null ? at[0] : out; }}", "clear": "copy.val = 0; copy.to = null;", "look": "out = p.val & 7;",
             "give": "other.keep(own);", "give_copy": "other.keep(copy);", "even": "if ({i} % 2 == 0) {{", "high": "if (out > 3) {{", "three": "for (int {j} = 0; {j} < 3; {j}++) {{"},
    "fs": {"add": "out <- (out + {0}) &&& 7", "xor": "out <- (out ^^^ {0}) &&& 7", "twice": "out <- (out * 2) &&& 7", "print": "System.Console.WriteLine {i}", "sleep": "System.Threading.Thread.Sleep 1", "lock": "lock p (fun () -> ())", "unknown": "other.Unknown()",
           "save": "own.Val <- out", "load": "out <- own.Val", "copy": "copy.Val <- own.Val; copy.To <- own.To", "back": "own.Val <- copy.Val; own.To <- copy.To", "in": "cell.[0] <- out", "through": "if not (isNull own.To) then own.To.[0] <- out", "out": "out <- cell.[0]",
           "either": "out <- (let at = (if {i} % 2 = 0 then cell else null) in if isNull at then out else at.[0])", "clear": "copy.Val <- 0; copy.To <- null", "look": "out <- p.Val &&& 7",
           "give": "other.Keep own", "give_copy": "other.Keep copy", "even": "if {i} % 2 = 0 then", "high": "if out > 3 then", "three": "for {j} = 0 to 2 do"},
}
def lines(lang, steps, i, deep):
    found = []
    for kind, *more in steps:
        inside = more and isinstance(more[0], list); j = f"j{deep}"
        found.append("    " * deep + STEPS[lang][kind].format(*more, i=i, j=j))
        if inside: found += lines(lang, more[0], j if kind == "three" else i, deep + 1) + ["    " * deep + "}"] * (lang != "fs")
    return found
def text(lang, name, steps, often, way, limit, has_key):
    body, rounds = lines(lang, steps, "i", 2), often or "n"
    if lang == "fs":
        head = [f"let {name} (p: Node) (other: Other) (n: int) (key: int) : int =", "    let mutable out = p.Val &&& 7", "    let cell = [| 0 |]", "    let own, copy = Node(), Node()", "    own.To <- cell; own.Next <- p; copy.To <- cell; copy.Next <- p"]
        loop = [f"    for i = 0 to {rounds} - 1 do"] + body if way == "for" else ["    let mutable i = 0", f"    while i < {rounds} do"] + body + ["        i <- i + 1"]
        return "\n".join([f"// holds: gives 0..={limit}"] + head + loop + ["    if key = 0x1234567 then 99 else out" if has_key else "    out"])
    head = {
        "c": [f"int {name}(struct node *p, int n, int key) {{", "    if (!p) return 0;", "    int out = p->val & 7, cell = 0;", "    struct node own = {0, &cell, p}, copy = own;"],
        "rs": [f"pub fn {name}(p: &Node, lock: &Mutex<Vec<i32>>, n: i32, key: i32) -> i32 {{", "    let mut out = p.val.get() & 7; let cell = Cell::new(0);", "    let mut own = Node { val: Cell::new(0), to: &cell, next: p }; let mut copy = own.clone();"],
        "java": [f"static int {name}(Node p, Other other, int n, int key) throws Exception {{", "    if (p == null || other == null) return 0;", "    int out = p.val & 7; int[] cell = {0}; Node own = new Node(), copy = new Node();", "    own.to = cell; own.next = p; copy.to = cell; copy.next = p;"],
    }[lang]
    if way == "for": loop = ([f"    for i in 0..{rounds} {{"] if lang == "rs" else [f"    for (int i = 0; i < {rounds}; i++) {{"]) + body + ["    }"]
    else: loop = ["    let mut i = 0; while i < {} {{".format(rounds) if lang == "rs" else f"    int i = 0; while (i < {rounds}) {{"] + body + ["        i += 1;", "    }"]
    last = ["    if key == 0x1234567 { return 99; }" if lang == "rs" else "    if (key == 0x1234567) return 99;"] * has_key
    return "\n".join([f"// holds: gives 0..={limit}"] + head + loop + last + ["    out" if lang == "rs" else "    return out;", "}"])

def said(version, top, file, kept):
    ran = subprocess.run([version, "check", "--json", f"{top}/{file}"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": f"{top}/{kept}"}); found = {}
    for one in map(json.loads, ran.stdout.splitlines()):
        if one.get("function"):
            verdicts = [each["verdict"] for each in one.get("types", [])]
            found[one["function"].rsplit(".")[-1].rsplit("::")[-1]] = next((each for each in ["mistake", "unsure", "ok"] if each in verdicts), "nothing"), next((each.get("why") or "" for each in one.get("types", []) if each["verdict"] == "unsure"), "")
        elif one.get("error"): sys.exit(f"seed {seed}: {file} can't be read: {one}")
    return found
with moment.folder("waits") as top:
    made = []
    for n in range(count):
        GIVES = pick.choice([0, 0, 1]); steps, often, way, has_key = block(2), pick.choice([None, None, None, 3, 200]), pick.choice(["for", "while"]), pick.random() < .15
        sure, maybe = most(steps, often, False), most(steps, often, True)
        limit = pick.choice([max(sure, 1), max(sure, 1), 7, max(sure, 2) - 1]) if sure < BIG else 7
        made.append((steps, often, way, limit, has_key, limit < sure or has_key, limit < maybe or has_key))
    tally, wrong, lost = collections.Counter(), [], collections.defaultdict(list)
    for lang in os.environ.get("LANGS", "c,rs,java,fs").split(","):
        file = "Waits.java" if lang == "java" else f"waits.{lang}"; texts = [text(lang, f"f{n}", *one[:5]) for n, one in enumerate(made)]
        open(f"{top}/{file}", "w").write(HEADS[lang] + "\n" + "\n\n".join(texts) + "\n" + "}\n" * (lang == "java"))
        new = said(holds, top, file, "new"); old = said(other, top, file, "old") if other else {}
        for n, (one, (*_, breaks, may_break)) in enumerate(zip(texts, made)):
            got, why = new.get(f"f{n}", ("nothing", "")); tally[f"{lang} {'breaks' if breaks else 'fits'}: {got}"] += 1
            if got == "nothing" or got == "ok" and breaks or got == "mistake" and not may_break: wrong.append(f"WRONG {got}, {lang}:\n{one}")
            before = old.get(f"f{n}", ("unsure",))[0]
            if before in ("ok", "mistake") and got == "unsure" and not (before == "ok" and breaks): lost[lang].append(f"LOST, was {before}, and now: {why}\n{one}")
            if other and before == "unsure" and got in ("ok", "mistake"): tally[f"{lang} new answers"] += 1
if os.environ.get("KEEP"): open(os.environ["KEEP"], "w").write("\n\n".join(wrong + [one for all in lost.values() for one in all]))
print("\n".join(wrong[:3] + [one for all in lost.values() for one in all[:1]])); print(f"seed {seed}: {len(wrong)} WRONG, {sum(map(len, lost.values()))} lost ({', '.join(f'{k} {len(v)}' for k, v in lost.items())}). " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
