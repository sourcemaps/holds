"""Random F# functions with everything that the language has for small programs. Each one runs with every input, so the truth is known, and then
the program gets asked. usage: dice.py "COMMAND" [functions, 100] [seed]    (needs `dotnet` on the PATH)
With `odd` instead of a number, it takes the small programs in `odd.fs`. With `handed`, the functions get objects of all kinds. Then not all inputs
can run, so only an "ok" for a line that some run breaks is wrong.
Each function comes with a line that's right, and one that's wrong by the smallest bit."""
import collections, glob, json, os, random, shlex, subprocess, sys, tempfile
command, count, seed = shlex.split(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed); names = 0
types = '''open System
open System.Collections.Generic
type Shape = Circle of r: int | Rect of int * int | Dot | Named of string * int
type Side = Left of int | Right of int * bool
type Maybe = Nothing | Just of int
type Color = Red = 1 | Green = 2 | Blue = 4
[<Struct>]
type Pair = { X: int; mutable Y: int }
[<Struct>]
type Flat = Low of low: int | High of high: int * more: bool
type Rec = { N: int; mutable M: int; S: Shape }
type IDo = abstract Do: int -> int
[<AbstractClass>]
type Animal(n: int) =
    member _.N = n
    abstract Legs: int -> int
    default _.Legs k = k + n
type Bird(n: int) =
    inherit Animal(n)
    override _.Legs k = k * 2 - n
type Owl(n: int) =
    inherit Bird(n + 1)
    interface IDo with member _.Do k = k ^^^ n
type Cat(n: int) =
    inherit Animal(n)
    let mutable lives = 9
    member _.Lose() = lives <- lives - 1; lives
    interface IDo with member this.Do k = k + this.Lose()
exception Mine of int
type Bad(n: int) =
    inherit ArgumentException("bad")
    member _.N = n
let choose (one: bool) (a: 'a) (b: 'a) = if one then a else b
let twice (f: int -> int) x = f (f x)
let (|Even|Odd|) n = if n % 2 = 0 then Even(n / 2) else Odd
let (|Over|_|) by n = if n > by then Some(n - by) else None
let area shape = match shape with Circle r -> r * 3 | Rect(a, b) -> a * b | Dot -> 0 | Named(s, n) -> s.Length + n
'''
given = '''type Given = { S: Shape; R: Rec; P: Pair; O: int option; L: int list; T: int * bool; A: int[]; B: Animal; F: int -> int; E: Side; I: IDo; J: Flat; H: Maybe; W: obj; G: Color }
let given (seed: int) =
    let dice = Random(seed)
    let n () = (match dice.Next 8 with 0 -> dice.Next() | 1 -> -dice.Next() | 2 -> Int32.MinValue | 3 -> Int32.MaxValue | 4 -> dice.Next 300 | _ -> dice.Next(-4, 9))
    let shape () = (match dice.Next 4 with 0 -> Circle(n ()) | 1 -> Rect(n (), n ()) | 2 -> Dot | _ -> Named(String('x', dice.Next 5), n ()))
    let animal () = (match dice.Next 3 with 0 -> Bird(n ()) :> Animal | 1 -> Owl(n ()) | _ -> Cat(n ()))
    let k = n ()
    { S = shape (); R = { N = n (); M = n (); S = shape () }; P = { X = n (); Y = n () }; O = (if dice.Next 2 = 0 then None else Some(n ())); L = [ for _ in 1 .. dice.Next 4 -> n () ]; T = (n (), dice.Next 2 = 0)
      A = [| for _ in 1 .. dice.Next 5 -> n () |]; B = animal (); F = (fun x -> x ^^^ k); E = (if dice.Next 2 = 0 then Left(n ()) else Right(n (), dice.Next 2 = 0)); I = (match dice.Next 2 with 0 -> Owl k :> IDo | _ -> Cat k)
      J = (if dice.Next 2 = 0 then Low(n ()) else High(n (), dice.Next 2 = 0)); H = (if dice.Next 2 = 0 then Nothing else Just(n ()))
      W = (match dice.Next 6 with 0 -> box (n ()) | 1 -> box "abc" | 2 -> box (shape ()) | 3 -> box (animal ()) | 4 -> box { X = n (); Y = 1 } | _ -> box Color.Green); G = enum<Color> (dice.Next 6) }
'''
leaves = ["(area a.S)", "a.R.N", "a.R.M", "a.P.X", "a.P.Y", "(match a.O with Some n -> n | None -> x)", "(match a.L with | [ n ] -> n | n :: m :: _ -> n - m | [] -> 0)", "(fst a.T)", "(if snd a.T then 1 else 0)", "(if a.A.Length > 1 then a.A.[1] else 2)", "a.A.Length",
          "a.B.N", "(a.B.Legs x)", "(a.F 3)", "(match a.E with Left n -> n | Right(n, _) -> n)", "(a.I.Do x)", "(match a.J with Low n -> n | High(n, more) -> (if more then n else 0))", "(match a.H with Just n -> n | Nothing -> 7)", "(match a.S with Circle n when n > 3 -> n | Rect(n, _) -> n | _ -> 1)",
          "(match a.W with :? int as n -> n | :? string as s -> s.Length | :? Animal as n -> n.N | :? Shape as n -> area n | _ -> 5)", "(match a.B with :? Owl -> 1 | :? Bird as n -> n.N | _ -> 3)", "(a.R.M <- x; a.R.M + a.R.N)", "(if a.A.Length > 0 then (a.A.[0] <- 3; a.A.[a.A.Length - 1]) else 0)",
          "(match a.G with Color.Red -> 1 | Color.Green -> 2 | _ -> int a.G)", "(if a.R.S = a.S then 1 else 0)", "(match a.B with :? Cat as n -> n.Lose() | _ -> 0)", "(a.L |> List.length)", "(match a.S with Named(s, _) -> s.Length | _ -> 0)"]
def new():
    global names
    names += 1; return f"v{names}"
def number(): return str(pick.choice([0, 1, 2, 3, 5, 7, 10, 31, 100, 127, 255, 1000]))
def test(d, v):
    how = pick.randrange(8)
    if how == 0: return f"({test(max(d - 1, 0), v)} {pick.choice(['&&', '||'])} {test(max(d - 1, 0), v)})"
    if how == 1: return f"(uint32 {whole(d, v)} {pick.choice(['<', '>='])} uint32 {whole(d, v)})"
    if how == 2: return f"(not {test(max(d - 1, 0), v)})"
    if how == 3: return f"(float {whole(d, v)} {pick.choice(['<', '>=', '='])} {number()}.5)"
    return f"({whole(d, v)} {pick.choice(['<', '>', '=', '<>', '<=', '>='])} {whole(d, v)})"
def shape(d, v): return pick.choice([lambda: f"Circle {whole(d, v)}", lambda: f"Rect({whole(d, v)}, {whole(d, v)})", lambda: "Dot", lambda: f'Named("{"x" * pick.randrange(4)}", {whole(d, v)})'])()
def animal(d, v): return f"({pick.choice(['Bird', 'Owl', 'Cat'])}({whole(d, v)}) :> Animal)"
def error(d, v): return pick.choice(['ArgumentException "a"', 'KeyNotFoundException "k"', f"Mine {whole(d, v)}", f"Bad({whole(d, v)})", "InvalidOperationException()", 'FormatException "f"'])
def thing(d, v): return pick.choice([lambda: whole(d, v), lambda: '"four"', lambda: f"{animal(d, v)}", lambda: f"({shape(d, v)})", lambda: "'c'", lambda: f"{{ X = {whole(d, v)}; Y = 2 }}", lambda: f"(Some {whole(d, v)})", lambda: "Color.Green", lambda: f"(int64 {whole(d, v)})", lambda: "[| 1; 2 |]"])()
def whole(d, v):
    """Something that's an `int`, with these names in reach."""
    if d <= 0 or pick.random() < .08: return pick.choice(v * 2 + [number()])
    w = lambda *more: whole(d - 1, v + list(more)); n, m = new(), new(); t = lambda *more: test(d - 1, v + list(more))
    ways = [
        lambda: f"({w()} {pick.choice(['+', '-', '*'])} {w()})",
        lambda: f"({w()} {pick.choice(['+', '-', '&&&', '|||', '^^^'])} {number()})",
        lambda: f"({w()} {pick.choice(['/', '%'])} {w()})",
        lambda: f"({w()} {pick.choice(['<<<', '>>>'])} {pick.randrange(34)})",
        lambda: f"(int ({pick.choice(['sbyte', 'byte', 'int16', 'uint16', 'uint32', 'int64', 'char'])} {w()}))",
        lambda: f"(int (Checked.{pick.choice(['sbyte', 'byte', 'int16', 'uint32'])} {w()}))",
        lambda: f"(Checked.({pick.choice('+-*')}) {w()} {w()})",
        lambda: f"(int (int64 {w()} * {number()}L % {number()}1L))",
        lambda: f"(int (float {w()} * {pick.choice(['0.5', '1.5', '1e9'])}))",
        lambda: f"(if {t()} then {w()} else {w()})",
        lambda: f"(match {w()} with | 0 -> {w()} | 1 | 2 -> {number()} | {n} when {n} > {number()} -> {w(n)} | _ -> {w()})",
        lambda: f"(let {n} = {w()} in {w(n, n)})",
        lambda: f"(let mutable {n} = {w()} in (for {m} in 0 .. ({w()} &&& 3) do {n} <- {n} {pick.choice(['+', '-', '^^^'])} {m} * {number()}); {n})",
        lambda: f"(let mutable {n} = {w()} &&& 15 in (while {n} > {number()} do {n} <- {n} - {pick.choice('123')}); {n})",
        lambda: f"(let {n} = ref {w()} in (if {t()} then {n}.Value <- {w()}); {n}.Value)",
        lambda: f"(match {shape(d - 1, v)} with | Circle {n} -> {w(n)} | Rect({n}, {m}) when {n} > {m} -> {w(n, m)} | Rect(_, {n}) | Named(_, {n}) -> {w(n)} | Dot -> {w()})",
        lambda: f"(area ({shape(d - 1, v)}))",
        lambda: f"(match (if {t()} then Left {w()} else Right({w()}, {t()})) with | Left {n} -> {w(n)} | Right({n}, true) -> {w(n)} | Right _ -> {number()})",
        lambda: f"(match (if {t()} then Nothing else Just {w()}) with | Just {n} -> {w(n)} | Nothing -> {w()})",
        lambda: f"(match (if {t()} then Low {w()} else High({w()}, {t()})) with | Low {n} -> {w(n)} | High({n}, {m}) -> (if {m} then {w(n)} else {w()}))",
        lambda: f"(match (if {t()} then Some {w()} else None) with | Some {n} -> {w(n)} | None -> {w()})",
        lambda: f"((if {t()} then Some {w()} else None) |> Option.map (fun {n} -> {w(n)}) |> Option.defaultValue {number()})",
        lambda: f"(try {w()} with | :? {pick.choice(['DivideByZeroException', 'ArgumentException', 'OverflowException', 'ArithmeticException', 'KeyNotFoundException', 'IndexOutOfRangeException'])} -> {w()} | Mine {n} -> {w(n)})",
        lambda: f"(try (if {t()} then raise ({error(d - 1, v)}) else {w()}) with | :? Bad as {n} -> {n}.N | :? ArgumentException | :? KeyNotFoundException -> {w()} | {m} when {t()} -> {w()})",
        lambda: f"(try (if {t()} then failwith \"no\" else {w()}) with _ -> {w()})",
        lambda: f"(let {n} = ref {number()} in let {m} = (try (try (if {t()} then raise ({error(d - 1, v)}) else {w()}) finally {n}.Value <- {n}.Value + {w()}) with _ -> {w()}) in {m} + {n}.Value)",
        lambda: f"((fun {n} -> {w(n)}) {w()})",
        lambda: f"(let {n} {m} = {w(m)} in {n} {w()} + {n} {number()})",
        lambda: f"(let {n} {m} k = {w(m, 'k')} in let g = {n} {w()} in g {w()})",
        lambda: f"(twice (fun {n} -> {w(n)}) {w()})",
        lambda: f"(choose {t()} {w()} {w()})",
        lambda: f"(choose {t()} (fun {n} -> {w(n)}) (fun {n} -> {w(n)}) {w()})",
        lambda: f"([| {w()}; {w()}; {number()} |].[{w()} &&& {pick.choice('1133')}])",
        lambda: f"(let {n} = [| {w()}; 2; 3 |] in {n}.[{w()} &&& 1] <- {w()}; {n}.[0] + {n}.[1])",
        lambda: f"(match [ {w()}; {w()} ] with | [ {n}; 3 ] -> {w(n)} | {n} :: _ -> {w(n)} | [] -> 0)",
        lambda: f"(let struct ({n}, {m}) = struct ({w()}, {w()}) in {w(n, m)})",
        lambda: f"(let {n}, {m} = (if {t()} then ({w()}, {w()}) else ({w()}, 1)) in {w(n, m)})",
        lambda: f"(let {n} = {{ N = {w()}; M = {w()}; S = {shape(d - 1, v)} }} in {n}.M <- {w()}; let {m} = {{ {n} with N = {w()} }} in {m}.M <- 7; {n}.M + {m}.N + area {m}.S)",
        lambda: f"(let mutable {n} = {{ X = {w()}; Y = {w()} }} in let {m} = {n} in {n}.Y <- {w()}; {n}.Y + {m}.Y + {m}.X)",
        lambda: f"((if {t()} then {animal(d - 1, v)} else {animal(d - 1, v)}).Legs {w()})",
        lambda: f"(match {animal(d - 1, v)} with | :? Owl as {n} -> ({n} :> IDo).Do {w()} | :? Bird as {n} -> {n}.N | {n} -> {n}.Legs {w()})",
        lambda: f"(match box {thing(d - 1, v)} with | :? int as {n} -> {w(n)} | :? string as {n} -> {n}.Length | :? Animal as {n} -> {n}.N | :? Shape as {n} -> area {n} | :? Pair as {n} -> {n}.X | :? char -> 1 | :? int64 as {n} -> int {n} | _ -> {w()})",
        lambda: f"(try unbox<int> (box {thing(d - 1, v)}) with :? InvalidCastException -> {w()})",
        lambda: f"({{ new IDo with member _.Do {n} = {w(n)} }}.Do {w()})",
        lambda: f"(let {n} = Cat({w()}) in {n}.Lose() + ({n} :> IDo).Do {w()} + {n}.Lose())",
        lambda: f"(Func<int, int>(fun {n} -> {w(n)}).Invoke {w()})",
        lambda: f"(int \"wxyz\".[{w()} &&& {pick.choice('337')}] - 119)",
        lambda: f"({pick.choice(['max', 'min', 'compare'])} {w()} {w()})",
        lambda: f"({pick.choice(['abs', 'sign', 'id', 'Math.Abs'])} {w()})",
        lambda: f"(match {w()} with | Even {n} -> {w(n)} | Odd -> {w()})",
        lambda: f"(match {w()} with | Over {number()} {n} -> {w(n)} | _ -> {w()})",
        lambda: f"(int (enum<Color> ({w()} &&& 3)) + (match enum<Color> {w()} with Color.Red -> 1 | _ -> 0))",
        lambda: f"(let rec {n} k = (if k <= 0 then {w()} else {n} (k - 1) + {pick.choice('123')}) in {n} ({w()} &&& 3))",
        lambda: f"(let {n} = List<int>() in {n}.Add {w()}; {n}.[0])",
        lambda: f"(List.sum [ for {n} in 1 .. 3 -> {w(n)} ])",
    ]
    return pick.choice(ways)()
functions = [(pick.choice(["sbyte", "byte"]), pick.choice(["sbyte", "bool", "byte"]), whole(int(os.environ.get("DEEP", 0)) or pick.choice([1, 2, 2, 3, 3]), ["(int a)", "x"])) for _ in range(0 if count in ("odd", "handed") else int(count))]
if count == "handed":
    types += given
    for _ in range(80):
        some = pick.sample(leaves, 3); deep = pick.choice([1, 1, 2])
        functions.append(("Given", "bool", f"(match {whole(deep, some)} with n when n > -1000 && n < 1000 -> n | n -> n % 1000)"))
is_handed = count == "handed"
if count == "odd":
    more, all = open(os.path.dirname(os.path.abspath(__file__)) + "/odd.fs").read().split("// ---\n")
    types += more; functions = [("sbyte", "bool", one.strip().replace("\n", "\n    ")) for one in all.split("\n\n")]
count = len(functions)
def write(module, line): return f"module {module}\n{types}" + "".join(f"{line(i)}let f{i} (a: {one[0]}) (b: {one[1]}) : int =\n    let x = {'(if b then 1 else 0)' if one[1] == 'bool' else 'int b'}\n    {one[2]}\n" for i, one in enumerate(functions))
sdk = os.path.dirname(max(glob.glob(os.path.dirname(os.path.realpath(subprocess.check_output(["which", "dotnet"], text=True).strip())) + "/sdk/*/FSharp/fsc.dll")))
refs = ["-r:" + one for one in glob.glob(sdk + "/../../../packs/Microsoft.NETCore.App.Ref/*/ref/net10.0/*.dll")]
def run(top, name, main):
    open(f"{top}/{name}.fs", "w").write(write("Lib", lambda i: "") + main)
    out = f"{top}/{name}.dll"
    made = subprocess.run(["dotnet", sdk + "/fsc.dll", "--nologo", "--noframework", "--optimize-", "--tailcalls-", "--warn:0", "-r:" + sdk + "/FSharp.Core.dll", *refs, "--target:exe", "--out:" + out, f"{top}/{name}.fs"], capture_output=True, text=True)
    if made.returncode: sys.exit(f"seed {seed}: " + (made.stdout + made.stderr)[:3000])
    open(f"{top}/{name}.runtimeconfig.json", "w").write('{"runtimeOptions": {"tfm": "net10.0", "framework": {"name": "Microsoft.NETCore.App", "version": "10.0.0"}}}')
    if not os.path.exists(top + "/FSharp.Core.dll"): os.symlink(sdk + "/FSharp.Core.dll", top + "/FSharp.Core.dll")
    ran = subprocess.run(["dotnet", "exec", out], capture_output=True, text=True); print(ran.stderr[:1000], end="")
    return ran.stdout.splitlines()
every = {"sbyte": "[ -128y .. 127y ]", "byte": "[ 0uy .. 255uy ]", "bool": "[ false; true ]", "Given": "[ for i in 0 .. 3000 -> given i ]"}
with tempfile.TemporaryDirectory(prefix="random-", delete="KEEP" not in os.environ) as top:
    main = "let tell f all more =\n    let mutable low, high = Int64.MaxValue, Int64.MinValue\n    for a in all do for b in more do (try (let x = int64 (f a b) in low <- min low x; high <- max high x) with _ -> ())\n    printfn \"%d %d\" low high\n[<EntryPoint>]\nlet main _ =\n"
    # An exception costs 10 microseconds, so not everything can run with all inputs
    few = {"sbyte": "[ for i in -128 .. 9 .. 127 -> sbyte i ]", "byte": "[ for i in 0 .. 9 .. 255 -> byte i ]", "bool": every["bool"]}
    main += "".join(f"    tell f{i} {every[one[0]]} {(few if one[1] in few and 'try' in one[2] or '/' in one[2] or 'Checked' in one[2] else every)[one[1]]}\n" for i, one in enumerate(functions)) + "    0\n"
    truth = [tuple(map(int, line.split())) for line in run(top, "truth", main)]
    if len(truth) < count: sys.exit(f"seed {seed}: function {len(truth)} doesn't come to an end: {functions[len(truth)]}")
    tally, wrong, shown = collections.Counter(), [], []
    for name, cut in ("right", (0, 0)), ("low", (1, 0)), ("high", (0, 1)):
        def line(i):
            low, high = truth[i][0] + cut[0], truth[i][1] - cut[1]
            return f"// holds: gives {low}..={high}\n" if low <= high else ""
        os.makedirs(f"{top}/{name}", exist_ok=True); path = f"{top}/{name}/lib.fs"; open(path, "w").write(write("Lib", line))
        ran = subprocess.run([*command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": os.environ.get("HOLDS_CACHE", top + "/cache")})
        said = [json.loads(one) for one in ran.stdout.splitlines()]
        if len(said) < count: sys.exit(f"seed {seed}: only {len(said)} answers: {ran.stdout[-500:]} {ran.stderr[-1500:]}")
        for one in said:
            if not one.get("types") or not (one["function"] or "").startswith("f"): continue
            answer, i = one["types"][0], int(one["function"][1:]); v = answer["verdict"]; tally[f"{name}: {v}"] += 1
            if v == "unsure" and os.environ.get("WHY"): print(f"f{i} {name}: {answer.get('why')}   {functions[i][2]!r}")
            if v == "mistake" and not is_handed:
                at = dict(part.split(" = ") for part in answer["at"].split(", "))
                shown.append((i, at.get("a", "0"), at.get("b", "false" if functions[i][1] == "bool" else "0"), truth[i][0] + cut[0], truth[i][1] - cut[1]))
            is_all = not is_handed and 'try' not in functions[i][2] and '/' not in functions[i][2] and 'Checked' not in functions[i][2]
            if v == "ok" and name != "right" or v == "mistake" and name == "right" and is_all: wrong.append(f"WRONG {v} ({name}): {line(i)}{functions[i]} {answer}")
    main = "let shown name f low high = (match (try Some(f ()) with _ -> None) with Some x when int64 x < low || int64 x > high -> () | x -> printfn \"WRONG EXAMPLE %s for %d..=%d: %A\" name low high x)\n[<EntryPoint>]\nlet main _ =\n"
    main += "".join(f'    shown "f{i} ({a}) ({b})" (fun () -> f{i} ({functions[i][0]} ({a})) {b if functions[i][1] == "bool" else f"({functions[i][1]} ({b}))"}) {low}L {high}L\n' for i, a, b, low, high in shown) + "    0\n"
    wrong += [f"{one}   {functions[int(one.split()[2][1:])]}" if one.startswith("WRONG") else one for one in run(top, "shown", main)]
print("\n".join(wrong)); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
