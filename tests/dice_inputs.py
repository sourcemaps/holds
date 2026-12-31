"""Functions whose inputs aren't where they stand: `#[cfg(..)]` takes some away, and macros turn them round, put others between them, or add a kind. One input has a limit, and one is given
back. If that's another one, the answer can be anything, and a call only fits if the right one gets the right number.   usage: dice_inputs.py HOLDS [rounds, 5] [seed]"""
import collections, json, os, random, subprocess, sys, moment
holds, rounds, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 5, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
TYPES = [("u8", "{}", "{}"), ("u8", "{}", "{}"), ("u8", "{}", "{}"), ("i16", "{} as u8", "{}"), ("&u8", "*{}", "&{}"), ("(u8, u8)", "{}.0", "({}, 200)"), ("E", "{} as u8", "E::of({})")]
GONE, THERE = ["#[cfg(any())] ", "#[cfg(not(all()))] ", "#[cfg(feature = \"no\")] #[cfg(all())] ", "#[cfg_attr(all(), cfg(any()))] "], ["#[cfg(all())] ", "#[cfg(not(any()))] ", "#[allow(unused)] #[cfg(not(feature = \"no\"))] ", "#[cfg_attr(any(), cfg(any()))] "]


def function(number):
    """Its text, what calls it, and what has to come out: `gives`, and each call."""
    way = pick.choice(["plain"] * 4 + ["same", "item", "turn", "turn", "turn", "kind"]); is_method, is_later = pick.random() < .25, pick.random() < .12
    names = pick.sample(["a", "b", "c", "x", "r#type", "month", "_y"], pick.randint(1, 4)); inputs = [(name, *pick.choice(TYPES)) for name in names]
    marks = [pick.choice(THERE) if pick.random() < .3 else "" for _ in inputs]; limited, given = pick.choice(inputs), pick.choice(inputs)
    if limited[1] in ("(u8, u8)", "E"): limited = (limited[0], *TYPES[0]); inputs = [limited if one[0] == limited[0] else one for one in inputs]; given = limited if given[0] == limited[0] else given
    lines = []; above = pick.random() < .25 and way != "turn"; what = "*" * (limited[1][0] == "&") + limited[0].removeprefix("r#")
    show = lambda one: f"{one[0]}: {one[1]}" + (" /* holds: 0..=4 */" if one[0] == limited[0] and not above else ""); shown = [mark + show(one) for mark, one in zip(marks, inputs)]
    if way != "turn":  # and one that isn't there: with another name, or the same one
        for _ in range(pick.randint(0, 2)): one = pick.choice(inputs); name = pick.choice([one[0], "gone"]); shown.insert(pick.randint(0, len(shown)), f"{pick.choice(GONE)}{name}: {pick.choice(['u8', 'u16', '(u8, u8)'])}" + pick.choice(["", " /* holds: 7 */" if not above else ""]))
    if above: lines.append(f"// holds: {what} is 0..=4")
    lines.append("// holds: gives 0..=4"); own = ["&self"] if is_method else []; name = f"f{number}"; body = given[2].format(given[0]); order = list(range(len(inputs))); extra = []
    if way == "turn": marks = [""] * len(inputs); shown = [show(one) for one in inputs]
    text = f"pub {'async ' * is_later}fn {name}({', '.join(own + shown)}) -> u8 {{ {body} }}"; head = "\n".join(lines) + "\n"
    if way == "turn":
        pick.shuffle(order); extra = [(pick.randint(0, len(order)), pick.choice(["_front", "zz", names[0]])) for _ in range(pick.randint(0, 1))]; there = [f"$n{at}: $t{at}" for at in order]
        for at, one in extra: there.insert(at, f"{one}: u8")
        rule = ", ".join(f"$n{at}:ident: $t{at}:ty" for at in range(len(inputs))); start = f"pub {'async ' * is_later}fn $f:ident("; own = "&$me:tt" if is_method else ""
        macro = f"macro_rules! turn{number} {{ ($(#[$m:meta])* {start}{', '.join([own] * is_method + [rule])}) -> u8 $b:block) => {{ $(#[$m])* pub {'async ' * is_later}fn $f({', '.join(['&$me'] * is_method + there)}) -> u8 $b }}; }}\n"
        text = f"turn{number}! {{\n{head}{text}\n}}\n"
    elif way == "kind": start = f"pub {'async ' * is_later}fn $f"; macro = f"macro_rules! kind{number} {{ ($(#[$m:meta])* {start}:ident $($all:tt)*) => {{ $(#[$m])* {start}<K: Copy> $($all)* }}; }}\n"; text = f"kind{number}! {{\n{head}{text}\n}}\n"
    else: macro = ""; text = {"plain": "{}", "same": "same! {{\n{}\n}}", "item": "item! {{\n{}\n}}"}[way].format(head + text) + "\n"
    if is_method: text = f"impl S {{\n{text}}}\n"
    calls, wanted = "", {}
    for at, value in enumerate(pick.sample([0, 2, 4, 5, 9, 77], 3)):
        args = [one[3].format(value if one[0] == limited[0] else pick.choice([1, 9, 200]) if one[1] != "E" else 1) for one in inputs]; args = [args[one] for one in order]
        for where, _ in extra: args.insert(where, str(pick.choice([1, 9])))
        call = (f"S.{name}" if is_method else name) + ("::<u16>" if way == "kind" else "") + f"({', '.join(args)})"; calls += f"pub fn c{number}_{at}() {{ drop({call}); }}\n"; wanted[f"c{number}_{at}"] = value <= 4
    return macro + text + calls, (name, limited[0] == given[0]), wanted, way


with moment.folder("inputs") as top:
    count, wrong = collections.Counter(), 0
    for turn in range(rounds):
        all = [function(number) for number in range(40)]; folder = f"{top}/{turn}"; os.makedirs(folder + "/src"); open(folder + "/Cargo.toml", "w").write('[package]\nname = "one"\nversion = "0.1.0"\nedition = "2021"\n[features]\nno = []\n[workspace]\n')
        text = "#![allow(unused, private_interfaces)]\npub struct S;\n#[repr(u8)] #[derive(Clone, Copy)] pub enum E { A, B, C, D, E, F, G }\nimpl E { fn of(x: u8) -> E { if x == 1 { E::B } else { E::A } } }\nmacro_rules! same { ($($all:tt)*) => { $($all)* }; }\nmacro_rules! item { ($all:item) => { $all }; }\n" + "".join(one[0] for one in all)
        open(folder + "/src/lib.rs", "w").write(text); built = subprocess.run(["rustc", "--edition", "2021", "--crate-type", "lib", "--emit", "metadata", "-Awarnings", "-o", folder + "/x", folder + "/src/lib.rs"], capture_output=True, text=True)
        if built.returncode: sys.exit(f"seed {seed}: the program itself is wrong: {built.stderr[:1500]}")
        ran = subprocess.run([holds, "check", "--json", folder], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); found = {}
        for one in map(json.loads, ran.stdout.splitlines()):
            if one.get("function"): found.setdefault(one["function"].split("::")[-1], []).extend([one] * 1)
        def is_off(name, verdict, why):
            global wrong
            wrong += 1; print(f"seed {seed}, round {turn}: {name}: {verdict}, {why}")
            if wrong < 4: at = [one for one in all if one[1][0] == name or name in one[2]][0]; print(at[0])
        for _, (name, fits), wanted, way in all:
            said = [each["verdict"] for one in found.get(name, []) for each in one.get("types", []) if each["what"].startswith("gives")]; verdict = said[0] if len(set(said)) == 1 else str(said); is_open = any(one["open"] for one in found.get(name, [])); count[f"{way} {verdict}"] += 1
            if verdict not in ("ok", "mistake", "unsure") or way == "kind" and (verdict == "ok" or not is_open) or not fits and verdict == "ok" or fits and verdict == "mistake": is_off(name, verdict, f"right is {fits}")
            for call, fits in wanted.items():
                said = [each["verdict"] for one in found.get(call, []) for each in one.get("types", [])]; verdict = said[0] if len(said) == 1 else str(said); count[f"call {way} {verdict}"] += 1
                if verdict not in ("ok", "mistake", "unsure") or (verdict == "ok") != fits and verdict != "unsure": is_off(call, verdict, f"right is {fits}")
    print(f"seed {seed}: {rounds * 40} functions, {wrong} WRONG. " + ", ".join(f"{one}: {many}" for one, many in sorted(count.items()))); sys.exit(wrong > 0)
