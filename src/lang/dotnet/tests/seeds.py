"""Which results depend on the number that .NET makes up when a program starts? Each function here puts a value together from others (numbers, texts, tuples, records, .NET's own
classes), and somebody asks it for its hash, or puts a few of them into a collection and looks at the order that they come out in, by some way around.
usage: seeds.py "COMMAND" SEED COUNT [keep]     needs `dotnet` on the PATH. The file lies in the temp folder, and `keep` leaves it there.
Nobody writes down what's right: the program runs in eight processes of its own, and each of them has another number. What's different then can't be `kept`, and what's
the same each time shouldn't be `broken`."""
import collections, glob, json, os, random, re, shlex, shutil, subprocess, sys, tempfile
command, seed, count = shlex.split(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
command[0] = os.path.abspath(command[0])
dice = random.Random(seed)
root = os.path.dirname(os.path.realpath(shutil.which("dotnet")))
sdk = sorted(glob.glob(root + "/sdk/*/FSharp"))[-1]
refs = glob.glob(root + "/packs/Microsoft.NETCore.App.Ref/*/ref/net10.0/*.dll")
HEAD = '''module Seeds
open System
open System.Collections
open System.Collections.Concurrent
open System.Collections.Frozen
open System.Collections.Generic
open System.Collections.Immutable
open System.Linq
#nowarn "25" "64" "1182" "3370" "760" "42"
type Pair<'a, 'b> = { First: 'a; Second: 'b }
[<Struct>]
type Spot<'a, 'b> = { X: 'a; Y: 'b }
type Kind<'a> = | Nothing | Number of int | It of 'a
[<Struct>]
type Small<'a> = | Small of 'a
type Plain<'a>(it: 'a) =
    member _.It = it
type Own<'a when 'a: equality>(it: 'a) =
    member _.It = it
    override _.GetHashCode() = hash it
    override this.Equals other = (match other with :? Own<'a> as other -> this.It = other.It | _ -> false)
type Fixed<'a>(it: 'a) =
    member _.It = it
    override _.GetHashCode() = 7
    override _.Equals other = other :? Fixed<'a>
[<Struct; CustomEquality; NoComparison>]
type Bare<'a> =
    val It: 'a
    new(it) = { It = it }
    override _.Equals(_) = true
    override _.GetHashCode() = 3
type IAsk =
    abstract Ask: unit -> int
type Asks<'a when 'a: equality>(it: 'a) =
    interface IAsk with
        member _.Ask() = hash it
let word (one: string) = Seq.fold (fun sum (sign: char) -> (sum * 31 + int sign) % 1_000_003) 7 one
let text (one: 'a) = (box one).ToString()
let byObject (one: obj) = one.GetHashCode()
let byHash (one: obj) = hash one
let byType (one: 'a when 'a: equality) = hash one
let inline byInline (one: 'a) = hash one
let byMany ([<ParamArray>] all: obj[]) = all |> Array.sumBy (fun one -> if isNull one then 0 else one.GetHashCode() % 1000)
let byComparer (one: 'a) = EqualityComparer<'a>.Default.GetHashCode one
let byBuilder (one: 'a) = (let mutable made = HashCode() in made.Add one; made.Add 5; made.ToHashCode())
'''
# What a value looks like, by its number: two that have another one are never equal. (A small `bigint` is its own hash, and only a big one has another in each run.) `value` is a type of numbers, `plain` has an order of its own.
LEAVES = [("int", "{n}", "value plain"), ("string", '"a{n}"', "plain text"), ("char", "'a' + char {n}", "value plain"), ("float", "float {n} + 0.5", "value plain"), ("byte", "byte {n}", "value plain"),
          ("int64", "{n}L * 5_000_000_000L", "value plain"), ("decimal", "{n}.25m", "value plain"), ("DayOfWeek", "enum<DayOfWeek> ({n} % 7)", "value plain"), ("Guid", 'Guid("00000000-0000-0000-0000-{n:012}")', "value plain"),
          ("DateTime", "DateTime(2000 + {n}, 1, 1)", "value plain"), ("DateOnly", "DateOnly(2000 + {n}, 1, 1)", "value plain"), ("TimeSpan", "TimeSpan.FromDays (float {n})", "value plain"),
          ("DateTimeOffset", "DateTimeOffset(2000 + {n}, 1, 1, 0, 0, 0, TimeSpan.Zero)", "value plain"), ("Version", "Version({n}, 2)", "plain"), ("Uri", 'Uri("http://a{n}/")', "text"), ("bigint", "bigint {n} * 100_000_000_000_000_000_000I", "value plain"),
          ("Index", "Index.op_Implicit {n}", "value"), ("Type", "[| typeof<int>; typeof<string>; typeof<byte>; typeof<Guid> |].[{n} % 4]", "text"), ("Text.StringBuilder", 'Text.StringBuilder("a{n}")', "one"),
          ("bool", "{n} % 2 = 0", "value plain"), ("unit", "()", "plain"), ("Int128", "Int128.op_Implicit {n}", "value plain"), ("Text.Rune", "Text.Rune('a' + char {n})", "value")]
AROUND = [("{a} list", "[ {x}; {y} ]", "plain"), ("{a}[]", "[| {x}; {y} |]", "plain"), ("{a} option", "Some({x})", "plain"), ("{a} voption", "ValueSome({x})", "plain value"), ("{a} * {b}", "({x}), ({z})", "plain"),
          ("struct ({a} * {b})", "struct (({x}), ({z}))", "plain value"), ("Pair<{a}, {b}>", "{{ First = {x}; Second = {z} }}", "plain"), ("Spot<{a}, {b}>", "{{ X = {x}; Y = {z} }}", "plain value"), ("Kind<{a}>", "It({x})", "plain"),
          ("Small<{a}>", "Small({x})", "plain value"), ("KeyValuePair<{a}, {b}>", "KeyValuePair(({x}), ({z}))", "value"), ("Tuple<{a}>", "Tuple.Create({x})", ""), ("Plain<{a}>", "Plain({x})", "one"), ("Own<{a}>", "Own({x})", ""),
          ("Fixed<{a}>", "Fixed({x})", ""), ("Bare<{a}>", "Bare({x})", "value"), ("ResizeArray<{a}>", "ResizeArray([ {x} ])", "one"), ("Result<{a}, int>", "Ok({x})", "plain"), ("{a} ref", "ref ({x})", "plain"),
          ("{{| A: {a} |}}", "{{| A = ({x}) |}}", "plain"), ("ImmutableArray<{a}>", "ImmutableArray.Create<{a}>([| {x} |])", "value"), ("ArraySegment<{a}>", "ArraySegment<{a}>([| {x} |])", "value"), ("Nullable<{a}>", "Nullable({x})", "value of value"),
          ("Memory<{a}>", "Memory<{a}>([| {x} |])", "value"), ("ValueTuple<{a}>", "ValueTuple<{a}>({x})", "value"), ("Lazy<{a}>", "lazy ({x})", "one"), ("Choice<{a}, {b}>", "Choice1Of2({x})", "plain")]


def kind(deep):
    """A type, how a value of it looks with this number, and what's known about it."""
    if deep <= 0 or dice.random() < 0.3:
        name, how, about = dice.choice(LEAVES)
        return name, lambda n: how.format(n=n), about
    while True:
        name, how, about = dice.choice(AROUND)
        (a, x, one), (b, z, other) = kind(deep - 1), kind(deep - 1)
        if "of value" in about and ("value" not in one or "voption" in a or "Nullable" in a): continue
        # Only what has an order all the way down has one itself
        is_plain = "plain" in about and "plain" in one and ("{b}" not in name or "plain" in other)
        about = " ".join([*["plain"] * is_plain, *["value"] * ("value" in about), *["one"] * ("one" in about.split())])
        in_ = lambda text: f"({text})" if "*" in text else text
        return name.format(a=in_(a), b=in_(b)), lambda n: how.format(x=x(n), y=x(n + 1), z=z(n), a=a, b=b), about


ASK = ["hash ({x})", "({x}).GetHashCode()", "(box ({x})).GetHashCode()", "hash (box ({x}))", "byObject ({x})", "byHash ({x})", "byType ({x})", "byInline ({x})", "byMany (box ({x}), box 5)", "byComparer ({x})", "byBuilder ({x})", "HashCode.Combine(({x}), 1)",
       "HashCode.Combine(5, box ({x}), 1)", "LanguagePrimitives.GenericHash ({x})", "Unchecked.hash ({x})", "HashIdentity.Structural.GetHashCode({x})", "StructuralComparisons.StructuralEqualityComparer.GetHashCode({x})", "hash (({x}), 1)",
       "(Asks({x}) :> IAsk).Ask()", "(match box ({x}) with null -> 0 | one -> one.GetHashCode())", "([ {x} ] |> List.sumBy hash)", "(EqualityComparer<{t}>.Default :> IEqualityComparer<{t}>).GetHashCode({x})", "(let f = hash in f ({x}))",
       "Runtime.CompilerServices.RuntimeHelpers.GetHashCode({x})", "(if {n} > 100 then hash 5 else hash ({x}))", "Tuple.Create(({x}), 2).GetHashCode()", "(try hash ({x}) with _ -> 0)", "ReferenceEqualityComparer.Instance.GetHashCode({x})"]
# A few of them, and somebody looks at how they come out. Whatever has the same text says nothing about the order.
PUT = ["{all}", "HashSet<{t}>({all})", "HashSet<_>({all}).ToArray()", "({all}).ToHashSet()", "ImmutableHashSet.CreateRange<{t}>({all})", "({all}).ToFrozenSet()", "Dictionary<{t}, int>(({all}) |> Seq.map (fun one -> KeyValuePair(one, 1))).Keys",
       "ConcurrentDictionary<{t}, int>(({all}) |> Seq.map (fun one -> KeyValuePair(one, 1))).Keys", "ImmutableDictionary.CreateRange<{t}, int>(({all}) |> Seq.map (fun one -> KeyValuePair(one, 1))).Keys",
       "(({all}) |> Seq.map (fun one -> KeyValuePair(one, 1))).ToFrozenDictionary().Keys", "Hashtable(({all}).ToDictionary(fun one -> box one)).Keys.Cast<{t}>()", "Seq.distinct ({all})", "List.distinct (List.ofSeq ({all}))",
       "(({all}) |> Seq.groupBy id |> Seq.map fst)", "(({all}) |> List.ofSeq |> List.countBy id |> List.map fst)", "(({all}).GroupBy(fun one -> one) |> Seq.map (fun one -> one.Key))", "(({all}).ToLookup(fun one -> one) |> Seq.map (fun one -> one.Key))",
       "({all}).Union({all})", "ImmutableList.CreateRange<{t}>({all})", "ConcurrentBag<{t}>({all}) |> Seq.rev", "Queue<{t}>({all})", "({all}).Distinct()", "HashSet<{t}>({all}).Where(fun _ -> true)", "ImmutableHashSet.CreateRange<{t}>({all}).Add({x})",
       "(HashSet<{t}>({all}) |> Seq.map id)", "dict (({all}) |> Seq.map (fun one -> one, 1)) |> Seq.map (fun one -> one.Key)", "readOnlyDict (({all}) |> Seq.map (fun one -> one, 1)) |> Seq.map (fun one -> one.Key)", "(({all}) |> Seq.cache)"]
SORTED = ["Set.ofSeq ({all})", "(Map.ofSeq (({all}) |> Seq.map (fun one -> one, 1)) |> Map.toSeq |> Seq.map fst)", "ImmutableHashSet.CreateRange<{t}>({all}) |> Seq.sort", "(ImmutableHashSet.CreateRange<{t}>({all}) |> Set.ofSeq)"]
SEE = ["(({c}) |> Seq.map text |> String.concat \",\" |> word)", "word (String.Join(\",\", ({c})))", "(({c}) |> Seq.head |> text |> word)", "(({c}) |> Seq.item 3 |> text |> word)", "(({c}) |> Seq.fold (fun sum one -> (sum * 31 + word (text one)) % 1_000_003) 7)",
       "(let mutable sum = 7 in (for one in ({c}) do sum <- (sum * 31 + word (text one)) % 1_000_003); sum)", "word (text (Enumerable.First({c})))", "(({c}) |> Seq.length)", "Enumerable.Count({c})", "(({c}) |> Seq.toArray |> Array.length)",
       "(({c}) |> List.ofSeq |> List.tail |> List.head |> text |> word)", "word (text (Enumerable.Last({c})))"]


def function(at):
    name, x, about = kind(dice.choice([0, 1, 1, 2, 2, 3]))
    n = dice.randrange(1, 9)
    if dice.random() < 0.6:
        how = dice.choice(ASK)
        if "RuntimeHelpers" in how or "ReferenceEquality" in how: how = how.replace("{x}", "box ({x})") if "value" not in about else "hash ({x})"
        said = how.format(x=x(n), n=n, t=name)
    else:
        all_ = "[ " + "; ".join(f"({x(n)})" for n in range(1, 7)) + " ]"
        put = dice.choice(PUT + SORTED * ("plain" in about and "one" not in about))
        said = dice.choice(SEE).format(c=put.format(all=all_, t=name, x=x(9)))
    if dice.random() < 0.2: said = dice.choice(["(let one () = {s} in one ())", "([| 1; 2 |] |> Array.sumBy (fun _ -> {s}))", "(lazy ({s})).Force()", "(if Environment.NewLine.Length > 5 then 1 else {s})"]).format(s=said)
    return f"// holds: uses nothing\nlet f{at} () : int = {said}\n"


def run(args, **more): return subprocess.run(args, capture_output=True, text=True, **more)


top = tempfile.mkdtemp(prefix="holds-seeds-"); all_ = {at: function(at) for at in range(count)}; gone = 0
for _ in range(12):
    text = HEAD + "".join(all_.values()); open(top + "/Seeds.fs", "w").write(text)
    # Which number an object has by itself says how many of its thread have got one before. So each function has a thread of its own, and nobody gets the name of a dead one
    main = "module Main\nlet threads = System.Collections.Generic.List<System.Threading.Thread>()\nlet ask (name: string) (f: unit -> int) =\n    let said () = System.Console.WriteLine(name + \" \" + (try string (f ()) with one -> one.GetType().Name))\n    threads.Add(System.Threading.Thread said)\n    threads.[threads.Count - 1].Start()\n    threads.[threads.Count - 1].Join()\n[<EntryPoint>]\nlet main _ =\n" + "".join(f'    ask "f{at}" Seeds.f{at}\n' for at in all_) + "    0\n"
    open(top + "/Main.fs", "w").write(main)
    built = run(["dotnet", sdk + "/fsc.dll", "--nologo", "--noframework", "--optimize-", "--warn:0", "--target:exe", f"--out:{top}/Main.dll", f"-r:{sdk}/FSharp.Core.dll", *[f"-r:{one}" for one in refs], top + "/Seeds.fs", top + "/Main.fs"])
    if built.returncode == 0: break
    # Not each type fits everywhere. Those that the compiler complains about go
    lines = {int(one) for one in re.findall(r"Seeds\.fs\((\d+),", built.stdout + built.stderr)}; first = HEAD.count("\n") + 1; names = list(all_); bad = {names[(one - first) // 2] for one in lines if one >= first}
    if not bad: sys.exit(f"it doesn't compile:\n{(built.stdout + built.stderr)[:2000]}")
    gone += len(bad); [all_.pop(one) for one in bad]
else: sys.exit("it never compiles")
shutil.copy(sdk + "/FSharp.Core.dll", top)
version = os.path.basename(glob.glob(root + "/shared/Microsoft.NETCore.App/10.*")[0])
open(top + "/Main.runtimeconfig.json", "w").write(json.dumps({"runtimeOptions": {"tfm": "net10.0", "framework": {"name": "Microsoft.NETCore.App", "version": version}}}))
runs = collections.defaultdict(list)
for _ in range(8):
    for line in run(["dotnet", "exec", top + "/Main.dll"]).stdout.splitlines():
        if re.fullmatch(r"f\d+ \S+", line): runs[line.split()[0]].append(line.split()[1])
asked = run([*command, "--json", top + "/Seeds.fs"] if "--json" not in command else [*command, top + "/Seeds.fs"])
said = {one["function"]: one for one in map(json.loads, asked.stdout.splitlines()) if one.get("function")}
many, wrong, alarms = collections.Counter(), [], []
for at in all_:
    name = f"f{at}"; got, one = runs[name], said.get(name)
    if len(got) != 8 or not one: wrong.append((name, f"ran {len(got)} times, and {'nothing is said about it' if not one else 'something is said'}", all_[at])); continue
    varies, promise = len(set(got)) > 1, one.get("promise"); many[("another number in each run" if varies else "the same in each run") + ": " + str(promise)] += 1
    if varies and promise == "kept" or promise not in ("kept", "broken", "open"): wrong.append((name, f"{promise}, and eight runs give {sorted(set(got))[:4]}", all_[at]))
    if not varies and promise == "broken": alarms.append((name, f"needs {one['needs']}, and eight runs give {got[0]}", all_[at]))
for what, all_of in (("WRONG", wrong), ("FALSE ALARM", alarms)):
    for name, why, text in all_of[:40]: print(f"{what} {name}: {why}\n    {text.splitlines()[1]}")
print(f"seed {seed}: {len(all_)} functions ({gone} don't compile), {len(wrong)} WRONG, {len(alarms)} false alarms;", ", ".join(f"{one} {number}" for one, number in sorted(many.items())))
if "keep" in sys.argv: print(top)
else: shutil.rmtree(top)
sys.exit(1 if wrong else 0)
