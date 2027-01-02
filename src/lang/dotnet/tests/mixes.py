"""Writes files for hunt.py: classes whose fields somebody sees too early, errors of the project's own, a `Random` that weighs, own comparers, tasks, and
one thing per file that .NET lets anybody replace. Each function mixes two of them, in some way around.   usage: mixes.py FOLDER FIRST-SEED COUNT"""
import random, sys
folder, first, count = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
HEAD = '''module Mixes%d
open System
open System.Collections.Generic
open System.Threading.Tasks
#nowarn "760" "40" "44" "3370" "64" "1182"
let mutable seen = 0
let mutable kept : obj list = []
let seeAll (n: int) = seen <- seen + n
let see (a: int[]) (n: int) = a.[0] <- a.[0] + n
let loud () = Console.Write "."
type IAsk = abstract Ask : int -> int
let twice (f: int -> int) (n: int) = f n + f n
let slow () : Task<int> = task { do! Task.Delay 1
                                 return 1 }
let textOf (one: obj) (how: string) = (one :?> IFormattable).ToString(how, null)
let hashOf (one: obj) = one.GetHashCode()
type Said = { Text: string; Many: int }
type Counts = { One: int; Two: float }
[<Struct>]
type Wrap = { In: Counts }
let isThere (all: Wrap[]) : int = if isNull (box all.[0].In) then 0 else 1
let isOne (all: struct (Counts * int)[]) : int = (let struct (one, _) = all.[0] in if isNull (box one) then 0 else 1)
let viaRandom (r: Random) (a: int) (b: int) = r.Next(a, b)
'''
# What .NET asks later on. Runs as the first function of its file, and stays
HOOKS = [
    ("type W() =\n    inherit IO.StringWriter()\n    override _.Write(_: string) = seeAll 1\n    override _.WriteLine(_: string) = seeAll 1", "Console.SetOut(new W())"),
    ("type D() =\n    inherit Globalization.CultureInfo(\"de-DE\")\n    override _.GetFormat(t: Type) = seeAll 1; base.GetFormat t", "Globalization.CultureInfo.CurrentCulture <- D()"),
    ("type L() =\n    inherit Diagnostics.TraceListener()\n    override _.Write(_: string) = seeAll 1\n    override _.WriteLine(_: string) = seeAll 1", "Diagnostics.Trace.Listeners.Add(new L()) |> ignore"),
    ("", "AppDomain.CurrentDomain.add_FirstChanceException(fun _ _ -> seeAll 1)"),
    ("type S() =\n    inherit Threading.SynchronizationContext()\n    override _.Post(d, o) = seeAll 1; d.Invoke o", "Threading.SynchronizationContext.SetSynchronizationContext(S())"),
]


def file(seed):
    """Whatever makes an expression also says what somebody would expect of it who only reads it, as two numbers, or None."""
    pick, types, asked = random.Random(seed), [], []
    some = lambda *all: pick.choice(all)
    small = lambda: str(pick.randint(0, 6))
    news = iter(range(100000))
    plus = lambda a, b: a and b and (a[0] + b[0], a[1] + b[1])
    either = lambda a, b: a and b and (min(a[0], b[0]), max(a[1], b[1]))
    just = lambda n: (int(n), int(n))

    def does():
        """Something that whoever calls it hears of, or nothing."""
        return some("", "", "see a 1; ", "see a 2; ", "loud (); ")

    def made():
        """A class whose fields are numbers and texts that its constructor knows. Its base or its end may look at them before they are there."""
        name, fields, lines, base = f"C{next(news)}", {}, [], ""
        given = some("n", small()); k = (0, 3) if given == "n" else just(given)
        if pick.random() < .5:
            base = f"B{next(news)}"
            start = f"type {base}(a: int[]) as me =\n    do see a (me.Look())\n" if pick.random() < .3 else f"type {base}(a: int[]) =\n"
            types.append(f"[<AbstractClass>]\n{start}    abstract Look : unit -> int\n    member val Early = 0 with get, set\n    member me.Start() = me.Early <- me.Look()\n")
        for one in "xyz"[: pick.randint(1, 3)]:
            before = [name for name, (kind, *_) in fields.items() if kind == "int"]
            if before and pick.random() < .3:
                from_, more = pick.choice(before), small()
                new = ("int", f"{from_} + {more}", plus(fields[from_][2], just(more)))
            else:
                more = small()
                new = some(("int", more, just(more)), ("int", more, just(more)), ("int", "k", k), ("int", "a.[0]", None), ("text", '"ab"', (2, 2)), ("text", '""', (0, 0)), ("text", "string k", (1, 1)), ("maybe", "Some 3", (3, 3)), ("maybe", "Some k", k), ("maybe", "None", (8, 8)))
            fields[one] = [*new, pick.random() < .3]
            lines.append(f"    let {'mutable ' if fields[one][3] else ''}{one} = {new[1]}")
        if pick.random() < .3: lines.insert(pick.randint(0, len(lines)), f"    do {does()}()")

        def read():
            one = pick.choice(list(fields))
            kind, _, range_, _ = fields[one]
            return {"int": one, "text": f"(match {one} with null -> 9 | t -> t.Length)", "maybe": f"(match {one} with None -> 8 | Some t -> t)"}[kind], range_, one
        look, get, other = read(), read(), read()
        if base: lines.append(f"    override _.Look() = {look[0]}")
        lines += [f"    member _.Get() : int = {get[0]}", f"    member _.Has() : int = if {read()[0]} > {small()} then 1 else {other[0]}"]
        puts = [one for one, (kind, _, _, can) in fields.items() if can and kind == "int"]
        lines += [f"    member _.Put{one}(n: int) = {one} <- n" for one in puts]
        # An own error that gets out of there ends the whole program
        if pick.random() < .25 and not (base and " as me" in types[-1]): lines.append(f"    override _.Finalize() = (try see a ({read()[0]}) with _ -> ())")
        if pick.random() < .25: lines.append(f"    override _.ToString() = {does()}string ({read()[0]})")
        types.append(f"type {name}(k: int, a: int[]) =\n" + (f"    inherit {base}(a)\n" if base else "") + "\n".join(lines) + "\n")
        new = f"{name}({given}, a)"
        has = either((1, 1), other[1])
        ways = [(f"{new}.Get()", get[1]), (f"{new}.Has()", has), (f"(let o = {new} in o.Get() + o.Has())", plus(get[1], has)), (f"(let o = {new} in kept <- [ o ]; o.Get())", get[1]), (f"(string ({new})).Length", None)]
        if base: ways += [(f"(let o = {new} in o.Start(); o.Early)", look[1]), (f"(({new}) :> {base}).Look()", look[1])] * 2
        if puts: ways += [(f"(let o = {new} in o.Put{puts[0]} {put}; o.Get())", just(put) if puts[0] == get[2] else get[1]) for put in small()] * 2
        return pick.choice(ways)

    def error():
        """An error of the project's own, and a handler that asks it something, or one that packs it up first."""
        name = f"E{next(news)}"
        over = [f"    override _.{one}" for one in pick.sample([f'Message = {does()}"abc"', f'Message = {does()}"abcd"', f'ToString() = {does()}"de"', f"StackTrace = {does()}\"f\"", f"GetBaseException() = {does()}null", "HelpLink with get () = (see a 1; \"\") and set _ = ()"][pick.randint(0, 1):], pick.randint(1, 2))]
        if sum("Message" in one for one in over) > 1: over.pop()
        types.append(f"type {name}(k: int, a: int[]) =\n    inherit {some('Exception', 'Exception', 'ArgumentException', 'InvalidOperationException')}(\"q\")\n    member _.K = k\n" + "\n".join(over) + "\n")
        throw = some(f"raise ({name}(n, a))", f"raise ({name}(n, a))", f'raise (Exception("x", {name}(n, a)))', f"raise (AggregateException({name}(n, a) :> exn))", f"(let e = {name}(n, a) :> exn in if n >= 0 then raise e else 1)", f'(if n > 1 then raise ({name}(n, a)) else failwith "no")', f"Task.FromException<int>({name}(n, a)).GetAwaiter().GetResult()")
        asks, range_ = some(("e.Message.Length", (1, 1)), ("e.Message.Length", (1, 1)), ("e.ToString().Length % 2", (0, 1)), ("(match e.InnerException with null -> 3 | i -> i.Message.Length)", (3, 3)), (f"(match e with :? {name} as o -> o.K | _ -> 7)", (0, 3)), ("(ignore (e.GetBaseException()); 1)", (1, 1)), ("(match e with Failure t -> t.Length | _ -> 5)", (5, 5)), ("(ignore (string e); 2)", (2, 2)), ("(kept <- [ e ]; 1)", (1, 1)), ("4", (4, 4)), ("(ignore (e.StackTrace); 1)", (1, 1)), ("(ignore (sprintf \"%O\" e); 2)", (2, 2)), ("(ignore e.HelpLink; 1)", (1, 1)))
        return some((f"(try {throw} with e -> {asks})", range_), (f"(try {throw} with e when {asks} > 2 -> {asks} | _ -> 6)", either(range_, (6, 6))), (f"(try (try {throw} finally see a 1) with e -> {asks})", range_), (f"(try (try {throw} with e when a.[0] > 90 -> 1) with e -> {asks})", range_))

    def rolls():
        low = pick.randint(-2, 3); high = low + pick.randint(1, 5)
        how = some("Random(n)", "Random 4", "weighs", "weighs", "nexts", "here")
        if how in ("weighs", "nexts"):
            name = f"R{next(news)}"
            what = f"override _.Sample() = {does()}{some('10.0', '0.5', '-3.0', '1.0')}" if how == "weighs" else f"override _.Next(p: int, q: int) = {does()}q + {small()}"
            types.append(f"type {name}(a: int[]) =\n    inherit Random(3)\n    {what}\n    member _.Base(p: int, q: int) = base.Next(p, q)\n")
            how = f"{name}(a)"
            if pick.random() < .3: return f"{how}.Base({low}, {high})", (low, high - 1)
        if how == "here": how = f"{{ new Random(5) with member _.Sample() = {does()}{some('10.0', '0.2')} }}"
        return some((f"({how}).Next({low}, {high})", (low, high - 1)), (f"viaRandom ({how}) ({low}) ({high})", (low, high - 1)), (f"(({how}) :> Random).Next({low}, {high})", (low, high - 1)), (f"(let r : Random = {how} in r.Next {high + 3})", (0, high + 2)), (f"(let r : Random = {how} in r.Next({low}, {high}) + r.Next 2)", (low, high)))

    def compares():
        name = f"Q{next(news)}"
        types.append(some(
            f"type {name}(a: int[]) =\n    interface IEqualityComparer<int> with\n        member _.Equals(p, q) = {does()}p = q\n        member _.GetHashCode p = {does()}{some('p', '0')}\n",
            f"type {name}(a: int[]) =\n    inherit EqualityComparer<int>()\n    override _.Equals(p: int, q: int) = {does()}p % 2 = q % 2\n    override _.GetHashCode(p: int) = {does()}0\n"))
        with_ = some(f"({name} a)", f"({name} a)", "()")
        return some((f"(let d = Dictionary<int, int>{with_} in d.[n] <- 2; d.[1] <- 3; d.Count)", (1, 2)), (f"(let s = HashSet<int>{with_} in (if s.Add n then 1 else 0) + (if s.Contains 1 then 2 else 0))", (1, 3)), (f"(let d = Dictionary<int, int>{with_} in d.[n] <- 2; match d.TryGetValue 2 with | true, x -> x | _ -> 5)", (2, 5)))

    def key():
        name = f"K{next(news)}"
        types.append(f"[<CustomEquality; NoComparison>]\ntype {name} =\n    {{ A: int; S: int[] }}\n    override me.GetHashCode() = {does()}1\n    override me.Equals(o: obj) = {does()}(match o with :? {name} as k -> k.A = me.A | _ -> false)\n    override me.ToString() = {does()}\"xy\"\n")
        new = lambda: f"{{ {name}.A = {some('n', small())}; S = a }}"
        types[-1] = types[-1].replace("see a", "see me.S")
        return some((f"(if {new()} = {new()} then 1 else 2)", (1, 2)), (f"(hash ({new()}))", None), (f"(List.distinct [ {new()}; {new()} ]).Length", (1, 2)), (f"(String.Join(\",\", [ {new()} ])).Length", None), (f"(String.Join(\",\", [| box ({new()}) |])).Length", None), (f"(string ({new()})).Length", None), (f"(if List.contains ({new()}) [ {new()}; {new()} ] then 1 else 0)", (0, 1)), (f"(let d = Dictionary<{name}, int>() in d.[{new()}] <- 1; d.Count)", (1, 1)), (f"(String.Concat(\"a\", {new()})).Length", None))

    def walks():
        """A sequence and a format provider of somebody's own: some functions of the library ask them at once, others later or never."""
        name = f"W{next(news)}"
        if pick.random() < .4:
            # Nobody can write a class below one of these
            head, it = some((f"[<Sealed>]\ntype {name}(a: int[]) =\n", f"({name} a)"), (f"[<Struct>]\ntype {name}(a: int[]) =\n", f"({name} a)"), (f"type {name} =\n    {{ {name}s: int[] }}\n", f"{{ {name}s = a }}"))
            body = does().replace("see a", f"see me.{name}s") if "{" in head else does()
            types.append(f"{head}    interface IEnumerable<string> with\n        member me.GetEnumerator() : IEnumerator<string> = {body}(Seq.ofList [ \"a\"; \"b\" ]).GetEnumerator()\n    interface System.Collections.IEnumerable with\n        member _.GetEnumerator() : System.Collections.IEnumerator = null\n")
            return some((f"(String.Join(\",\", {it})).Length", (3, 3)), (f"(String.Concat({it} :> seq<string>)).Length", (2, 2)), (f"(String.Concat {it}).Length", None), (f"(Seq.length {it})", (2, 2)), (f"(List<string>({it})).Count", (2, 2)), (f"(Text.StringBuilder().AppendJoin('-', {it})).Length", (3, 3)))
        types.append(f"type {name}(a: int[]) =\n    interface IEnumerable<int> with\n        member _.GetEnumerator() : IEnumerator<int> = {does()}(Seq.ofList [ 1; 2 ]).GetEnumerator()\n    interface System.Collections.IEnumerable with\n        member _.GetEnumerator() : System.Collections.IEnumerator = null\n    interface IFormatProvider with\n        member _.GetFormat _ = {does()}null\n")
        it = f"({name} a)"
        return some((f"(Seq.length {it})", None), (f"(List.ofSeq {it}).Length", None), (f"(ResizeArray<int>{it}).Count", None), (f"(String.Join(\",\", {it})).Length", None), (f"(ignore (async.For({it}, fun _ -> async.Zero())); 1)", (1, 1)), (f"(ignore (Seq.map abs {it}); 2)", (2, 2)), (f"(ignore (lazy (Seq.length {it})); 2)", (2, 2)), (f"((n: int).ToString {it}).Length", None), (f"(ignore (DateTime(2020, 1, 1).ToString({it})); 1)", (1, 1)), (f"(ignore (TimeOnly(1, 2).ToString({it})); 1)", (1, 1)), (f"(Int32.Parse(\"3\", {it}))", (3, 3)), (f"(String.Format({it}, \"{{0}}\", (n: int))).Length", None), (f"(Seq.exists (fun x -> x > 1) {it} |> fun x -> if x then 1 else 0)", (0, 1)))

    def dated():
        """The text of a date, in all ways that somebody can ask for one. Only some formats show the time zone."""
        how = some("zzz", "o", "yyyy K", "HH:mm z", "R", "s", "d", "yyyy-MM", "", "HH:mm")
        if how in ("zzz", "o", "yyyy K", "HH:mm z"): needs.add("clock")
        hole, date = "{0" + (":" + how if how else "") + "}", "DateTime(2020, 1, n + 1, 3, 4, 5, DateTimeKind.Local)"
        ways = [f'String.Format("{hole}", d)', f'String.Format("{{1}} {hole}", d, n)', f'String.Format("{hole}", [| box d |])', f'Text.StringBuilder().AppendFormat("{hole}", d).ToString()', f'd.ToString("{how}")', f'[ d ] |> List.map (fun d -> String.Format("{hole}", d)) |> List.head']
        # Through an interface, nobody looks at which format it is
        if how in ("zzz", "o", "yyyy K", "HH:mm z"): ways += [f'textOf d "{how}"', f'(d :> IFormattable).ToString("{how}", null)']
        inner = how if how.isalpha() else f"``{how}``"
        if how: ways += [f'$"{{d:{inner}}}"', f'$"{{d:{inner}}} and {{n}}"', f'sprintf $"{{d:{inner}}} %d{{n}}"']
        else: ways += ['$"{d}"', "string d", 'sprintf "%O" d', 'sprintf "%A" d', 'String.Join(",", [ d ])', 'String.Concat("a", d)', 'String.Join("", [| box d; box n |])', "(d, n).ToString()"]
        return f"(let d = {date} in ({pick.choice(ways)}).Length)", None

    def hashed():
        """The hash of something: with a text in it, that's another number each time."""
        what, has_text = some(('"ab"', True), ("(string n)", True), ('(n, "a")', True), ("{ Text = \"a\"; Many = n }", True), ('[ "a" ]', True), ('(Some "a")', True), ("n", False), ("(n, 2)", False), ("(Some n)", False), ("{ One = n; Two = 1.0 }", False), ("[ n ]", False), ("2.5", False))
        if has_text: needs.add("random")
        way = some(f"({what}).GetHashCode()", f"hash {what}", f"hashOf {what}", f"(box {what}).GetHashCode()", f"([| box {what} |].[0]).GetHashCode()", f"(let o = {what} in HashIdentity.Structural.GetHashCode o)", f"(let o = box {what} in o.GetHashCode())")
        return some((f"(ignore ({way}); 1)", (1, 1)), (f"(if {way} = 12345 then 1 else 2)", (1, 2)))

    def unset():
        """Where nobody has put anything yet, there are only zeros, whatever F# says of the type."""
        return some(("isThere (Array.zeroCreate 1)", (1, 1)), ("isThere [| { In = { One = n; Two = 1.0 } } |]", (1, 1)), ("isOne (Array.zeroCreate (n + 1))", (1, 1)), ("isThere (Array.append [| { In = { One = n; Two = 1.0 } } |] (Array.zeroCreate 1))", (1, 1)))

    def posted():
        """What a mailbox runs as soon as somebody starts it, right here."""
        needs.add("threads")
        new = f"new MailboxProcessor<int>(fun _ -> async {{ {does()}return () }})"
        return some((f"(let m = {new} in m.StartImmediate(); 1)", (1, 1)), (f"(use m = {new} in m.StartImmediate(); m.CurrentQueueLength)", (0, 0)))

    def waits():
        needs.add("waits")
        inner, range_ = pick.choice([made, error, rolls])()
        return some(f"(task {{ let! k = slow () in return {inner} }}).Result", f"(task {{ let! k = slow () in return {inner} }}).GetAwaiter().GetResult()", f"(Threading.Thread.Sleep 1; {inner})"), range_

    def soon():
        inner, range_ = pick.choice([made, error, rolls])()
        return some((f"(task {{ return {inner} }}).Result", range_), (f"(let k = lazy ({inner}) in k.Value + k.Value)", plus(range_, range_)), (f"(async {{ return {inner} }} |> Async.RunSynchronously)", range_), (f"(Seq.sum (seq {{ for i in 0 .. 1 -> {inner} }}))", plus(range_, range_)))

    def around(made):
        it, range_ = made
        name, cut = f"h{next(news)}", int(small())
        way = pick.choice([(it, range_)] * 4 + [(f"(a.[0] <- 0; ignore ({it}); a.[0])", (0, 0))] * 4 + [(f"(let x = {it} in if x > {cut} then {cut} else x)", range_ and (min(cut, range_[0]), min(cut, range_[1]))), (f"twice (fun n -> {it}) n", plus(range_, range_)), (f"(try {it} with _ -> 3)", range_), (f"(List.sum (List.map (fun n -> {it}) [ n; 1 ]))", plus(range_, range_)), (f"({{ new IAsk with member _.Ask n = {it} }}).Ask {pick.randint(0, 3)}", range_), (f"([| {it}; 1 |].[0])", range_), None, None])
        if way: return way
        types.append(f"let {name} (a: int[]) (n: int) : int = {it}\n")
        return some((f"{name} a n", range_), (f"(let f = {name} a in f n)", range_), (f"(a.[0] <- 0; ignore ({name} a n); a.[0])", (0, 0)))

    hook = pick.choice(HOOKS) if pick.random() < .35 else None
    if hook: asked.append(hook[0] + f"\n//@ 0..0 needs process any\nlet sets{seed} (n: int) : int = {hook[1]}; n\n")
    many = ["(printfn \"a\"; 1)", "(Diagnostics.Trace.WriteLine \"a\"; 1)", "(String.Format(\"{0}\", n)).Length", "(n.ToString \"N1\").Length", "(Console.Out.WriteLine \"b\"; 1)", "(let d = DateTime(2020, 1, 1) in d.ToString(\"d\").Length)", "(try failwith \"a\" with _ -> 1)"]
    for i in range(count):
        needs = set()
        if hook and pick.random() < .4: one, range_ = f"(seen <- 0; ignore {pick.choice(many)}; seen)", (0, 0)
        else:
            one, range_ = around(pick.choice([made, made, error, error, rolls, compares, key, walks, walks, soon, waits, dated, dated, hashed, hashed, unset, posted])())
            if pick.random() < .3:
                two, more = around(pick.choice([made, error, rolls, key, walks])())
                one, range_ = f"({one}) + ({two})", plus(range_, more)
        about = (" needs " + " ".join(sorted(needs)) if needs else "") + (" any" if "Finalize" in "".join(types) or "HH:mm z" in one + "".join(types) else "") + (f" naive {range_[0]}..{range_[1]}" if range_ else "")
        asked.append("".join(types) + f"//@ 0..3{about}\nlet g{seed}_{i} (n: int) : int =\n    let a = [| 0 |]\n    {one}\n")
        types.clear()
    return HEAD % seed + "\n".join(asked)


for seed in range(first, first + 1): open(f"{folder}/mix{seed}.fs", "w").write(file(seed))
