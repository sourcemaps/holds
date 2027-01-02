"""Structs that end in a list, which may have something in front, or another such struct around it: `struct Tail<T: ?Sized> { size: u8, rest: T }`. Each function gives a field, a
thing of the list, or how many there are. A limit that takes in all of what's possible is never a `mistake`, and one that leaves out one of it never `ok`.
usage: dice_tails.py HOLDS [functions, 100] [seed]     Also with RUSTUP_TOOLCHAIN=1.100.0: since then, the compiler says it in another way"""
import collections, json, os, random, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
# Each type: how it becomes a number, and the highest one
TYPES = {"u8": ("{} as u32", 255), "bool": ("{} as u32", 1), "u16": ("{} as u32", 65535), "[u8; 4]": ("{}[3] as u32", 255), "(bool, u16)": ("{}.0 as u32", 1), "Few": ("{} as u32", 2), "u32": ("{} & 7", 7), "Option<bool>": ("{}.map_or(2, |x| x as u32)", 2)}
FRONT = [one for one in TYPES if one != "Option<bool>"] + ["()", "[u16; 0]"]


def function(number):
    item = pick.choice(list(TYPES)); front = [pick.choice(FRONT) for _ in range(pick.choice([0, 0, 1, 1, 2]))]; inner = pick.random() < .3; is_text = pick.random() < .1; tail = "str" if is_text else f"[{item}]"
    lay = pick.choice(["", "", "#[repr(C)] "]); fields = "".join(f"pub f{at}: {one}, " for at, one in enumerate(front)); text = ""
    if inner: text += f"pub struct In{number} {{ pub all: {tail} }}\n"; tail = f"In{number}"
    if pick.random() < .5: text += f"{lay}pub struct S{number}<T: ?Sized> {{ {fields}pub rest: T }}\n"; name = f"S{number}<{tail}>"
    else: text += f"{lay}pub struct S{number} {{ {fields}pub rest: {tail} }}\n"; name = f"S{number}"
    ways = ["length", "length", "none" if is_text else "thing"] + [at for at, one in enumerate(front) if one in TYPES] * 2; way = pick.choice(ways); rest = "x.rest" + ".all" * inner
    if way == "length": body, high = f"{rest}.len().min(3) as u32", 3
    elif way == "none": body, high = f"{rest}.is_empty() as u32", 1
    elif way == "thing": body, high = f"{rest}.{pick.choice(['first()', 'last()', 'get(1)', 'iter().next()'])}.map_or(0, |x| {TYPES[item][0].format('(*x)')})", TYPES[item][1]
    else: body, high = TYPES[front[way]][0].format(f"x.f{way}"), TYPES[front[way]][1]
    fits = pick.random() < .5; limit = f"0..={high}" if fits else pick.choice([f"0..={high - 1}", f"1..={high}"])
    return text + f"// holds: gives {limit}\npub fn f{number}(x: {pick.choice(['&', '&', '&mut ', 'Box<'])}{name}".replace(f"Box<{name}", f"Box<{name}>") + f") -> u32 {{ {body} }}\n", fits


with moment.folder("tails") as top:
    all = [function(number) for number in range(much)]; os.makedirs(top + "/src"); open(top + "/Cargo.toml", "w").write('[package]\nname = "tails"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
    open(top + "/src/lib.rs", "w").write("#![allow(unused)]\n#[derive(Clone, Copy)] pub enum Few { A, B, C }\n" + "".join(one[0] for one in all)); count, wrong = collections.Counter(), 0
    ran = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); said = {one.get("function"): one for one in map(json.loads, ran.stdout.splitlines())}
    if not any(said): sys.exit(f"seed {seed}: the program itself is wrong: {ran.stdout[:1500]}")
    for number, (text, fits) in enumerate(all):
        verdict = (said.get(f"f{number}", {}).get("types") or [{"verdict": "silent"}])[0]["verdict"]; count[f"{'right' if fits else 'wrong'}: {verdict}"] += 1
        if verdict == "silent" or verdict == ("mistake" if fits else "ok"): wrong += 1; print(f"WRONG {verdict}: {text}")
    print(f"seed {seed}: {much} functions, {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(count.items()))); sys.exit(wrong > 0)
