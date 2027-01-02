"""F# for the kit."""
import functools, glob, os, re, shutil
import base
ENDING, MAIN, ALLOWED = ".fs", "M.fs", "waits, threads, clock"
SDK = os.path.dirname(max(glob.glob(os.path.dirname(os.path.realpath(shutil.which("dotnet") or "/")) + "/sdk/*/FSharp/fsc.dll"), key=lambda one: [int(part) for part in re.findall(r"\d+", one.split("/")[-3])], default="/"))
NET = "net" + ".".join(re.findall(r"\d+", SDK.split("/")[-2] if "/" in SDK else "")[:2])  # the version that this machine has

# Each program starts .NET twice, so there's less of it in the short mode
SHORT = {"hooks": 3, "rounds": 1, "torn": 8, "steps": 0}


@functools.cache
def library(text):
    """A library as others get it: a dll out of C#, and nobody sees its text."""
    def makes():
        with base.folder() as top:
            base.write(top, {"My.cs": text}); refs = ["-r:" + one for one in glob.glob(SDK + f"/../../../packs/Microsoft.NETCore.App.Ref/*/ref/{NET}/*.dll")]
            number, out, err = base.call(["dotnet", SDK + "/../Roslyn/bincore/csc.dll", "-nologo", "-nowarn:CS1591", "-deterministic", "-noconfig", "-nostdlib", "-target:library", "-out:My.dll", *refs, "My.cs"], 120, cwd=top)
            if number: raise base.Wrong(f"the library doesn't compile: {out}{err}")
            return open(top + "/My.dll", "rb").read()
    return makes
def project(top, files):
    base.write(top, files); return ["."] if any(one.endswith(".fsproj") for one in files) else sorted(one for one in files if one.endswith(".fs"))
def build(top):
    """With the compiler alone, because that takes a third of the time that `dotnet build` does. The order of the files is the one in the project."""
    os.makedirs(top + "/out", exist_ok=True); refs = ["-r:" + one for one in glob.glob(SDK + f"/../../../packs/Microsoft.NETCore.App.Ref/*/ref/{NET}/*.dll") + glob.glob(top + "/kept/*.dll")]; all_ = sorted(glob.glob(top + "/*/*.fsproj")) + glob.glob(top + "/*.fsproj") or [None]
    for one in all_:  # a project that another one refers to comes first
        files = [os.path.dirname(one) + "/" + each for each in re.findall(r'<Compile Include="(.*?)"', open(one).read())] if one else [MAIN]; is_main = one == all_[-1]; name = "M" if is_main else os.path.basename(one)[:-7]
        number, said, err = base.call(["dotnet", SDK + "/fsc.dll", "--nologo", "--noframework", "--optimize-", "--define:DEBUG", "--define:TRACE", "--warn:0", "-r:" + SDK + "/FSharp.Core.dll", *refs, "--target:exe" if is_main else "--target:library", f"--out:{top}/out/{name}.dll", *files], 120, cwd=top); refs.append(f"-r:{top}/out/{name}.dll")
        if number: return said + err or "no reason"
    base.write(top + "/out", {"M.runtimeconfig.json": '{"runtimeOptions": {"tfm": "' + NET + '", "framework": {"name": "Microsoft.NETCore.App", "version": "' + NET[3:] + '.0"}}}'})
    [shutil.copy(one, top + "/out") for one in glob.glob(top + "/kept/*.dll")]
    if not os.path.exists(top + "/out/FSharp.Core.dll"): os.symlink(SDK + "/FSharp.Core.dll", top + "/out/FSharp.Core.dll")
    return ""
def compiles(top, files):
    number, said, err = base.call(["dotnet", SDK + "/fsc.dll", "--nologo", "--noframework", "--warn:0", "-r:" + SDK + "/FSharp.Core.dll", *["-r:" + one for one in glob.glob(SDK + f"/../../../packs/Microsoft.NETCore.App.Ref/*/ref/{NET}/*.dll")], "--target:library", f"--out:{top}-out.dll", *files], 120, cwd=top); return "" if number == 0 else said + err or "no reason"
def cases(files, parts):
    """The files of a project with cases, and a `main` that calls PART with each NUMBER. What lies in a folder isn't built. `My.dll.cs` comes along as `kept/My.dll`."""
    dll = {"kept/My.dll": library(files.pop("My.dll.cs"))} if "My.dll.cs" in files else {}
    calls = "".join(f'        | "{part}" -> {os.path.basename(file)[:-3]}.{callee} n\n' for part, (callee, file) in parts.items())
    files["Main.fs"] = "module Main\nopen System\n[<EntryPoint>]\nlet main args =\n    for text in args |> Array.skip 1 |> Array.takeWhile (fun one -> fst (Int32.TryParse one)) do\n        let n = int text\n        match args.[0] with\n" + calls + '        | one -> failwith one\n        |> fun got -> Console.WriteLine("=" + string got)\n    0\n'
    plan = lambda kind, items: f'<Project Sdk="Microsoft.NET.Sdk">\n  <PropertyGroup>\n    <TargetFramework>{NET}</TargetFramework>\n    <OutputType>{kind}</OutputType>\n    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n  </PropertyGroup>\n  <ItemGroup>\n' + "".join(f"    {one}\n" for one in items) + "  </ItemGroup>\n</Project>\n"
    beside = sorted({os.path.dirname(one) for one in files if one.startswith("beside_")}); takes = lambda top: [f'<Compile Include="{os.path.basename(one)}" />' for one in sorted(files, key=lambda one: (one == "Main.fs", one)) if one.endswith(".fs") and os.path.dirname(one) == top]
    files["Kit.fsproj"] = plan("Exe", takes("") + [f'<ProjectReference Include="{one}/{one}.fsproj" />' for one in beside] + ['<Reference Include="My"><HintPath>kept/My.dll</HintPath></Reference>' for one in dll]); return files | dll | {f"{one}/{one}.fsproj": plan("Library", takes(one)) for one in beside}
def apart(files):
    """The first of these files in a project of its own: the other one may break then, and this one still compiles."""
    return {("beside_asked/" if one == "Asked.fs" else "") + one: text for one, text in files.items()}
def command(top): return ["dotnet", "exec", top + "/out/M.dll"]
def finish(blocks):
    """What the program around the functions does with rooms, in the words of this kind of room."""
    put = lambda room, value: (blocks["put"][0] if isinstance(blocks["put"], list) else blocks["put"]).format(r=room, t=value)
    one = lambda what: blocks[what][0] if isinstance(blocks[what], list) else blocks[what]
    blocks.update({"hold in": one("in").format(h="Shelf.Hold"), "make holder": one("holder").format(x="x", r="r")})
    blocks.update(change="\n    ".join(put(one, "@loud@") for one in "abcd"), reset=put("still", "@quiet@"), look=one("get").format(r="r"), **{"put one": put("r", "t")}, make=blocks["make"].format(t="t"))
# Code as people write it, to see how much gets decided
EVERYDAY = ["examples/dotnet/orders", "examples/dotnet/values", "examples/dotnet/effects"]


BLOCKS = {
    "nulls": "null", "instead of p": "@loud@", "comment": "// holds: {}", "nothing": "()", "types": {"T": "@T@", "R": "@R@", "H": "@H@", "Q": "Asked", "K": "(@R@ -> unit)", "N": "int", None: "unit"}, "param": "({x}: {type})", "between": " ", "between params": " ", "no params": "()", "no args": "()",
    "function": "let {f} {params} : {gives} =\n    {body}", "asked": "let {f} {params} : int =\n    {body}",
    "calls": [(".*", None, "{f} {args}"), (".*", "let {x} = fun () -> {f} {args}", "{x} ()"), (".*>", "let {x} = Action(fun () -> {f} {args})", "{x}.Invoke()"), (".*>[TRHN]", "let {x} = Func<{gives}>(fun () -> {f} {args})", "{x}.Invoke()"),
        (".*>[TRHN]", "let {x} = lazy ({f} {args})", "{x}.Value"), ("R>", None, "apply {f} {args}"), ("R>N", None, "ask {f} {args}"), ("R>N", None, "(Some {args} |> Option.map {f}).Value"), ("R>", None, "{args} |> {f}")], "name": "let {x} : {type} = {e}", "do": "{e}",
    "first": "@quiet@", "kept": ["kept", "kept", "Shelf.One", "Shelf.One", "Shelf.Row.[0]", "Shelf.Named.[\"a\"]"], "still": "still", "hold": "Shelf.Hold", "table": ["table.[{n} &&& 1]", "table.[1]"], "either": "(if {n} > 3 then {r} else {s})",
    "keep": ["kept <- {r}", "keeps {r}", "Shelf.One <- {r}", "Shelf.Row.[0] <- {r}", "Shelf.Named.[\"a\"] <- {r}", "shelves {r}"], "hand": "{k} {r}", "callback": "let {x} : (@R@ -> unit) = keeps", "act": "{q}.Run()",
    "library": ["{q}.ToString() |> ignore", "hash {q} |> ignore", "compare {q} {q} |> ignore", "String.Format({q}, \"{{0:N}}\", 1) |> ignore", "(-1).ToString({q}) |> ignore", "String.Format(\"{{0}}\", {q}) |> ignore", "sprintf \"%O\" {q} |> ignore", "Array.sortInPlace [| {q}; {q} |]", "List.max [ {q}; {q} ] |> ignore",
        "Int32.Parse(\"1\", {q}) |> ignore", "{q}.Equals({q}) |> ignore", "string {q} |> ignore", "Math.Round(1.5).ToString(\"F\", {q}) |> ignore", "let {x} = {q} in sprintf $\"{{{x}}}\" |> ignore", "let {x} = {q} in $\"a{{{x}}}\" |> ignore", "String.Concat(\"a\", {q}) |> ignore", "HashSet<obj>([ box {q} ]) |> ignore"], "reads": "(Reads({r}) :> Asked)", "writes": "(Writes({r}, {t}) :> Asked)",
    "room": "let {x} : @R@ = {r}", "value": "let {x} : @T@ = {t}", "give": "{e}", "throw": "raise (InvalidOperationException())",
    "if": "if {n} > 3 then\n    {body}", "loop": "for {x} in 0 .. 1 do\n    {body}", "closure": ["let {x} () =\n    {body}\n{x} ()", "[ 1 ] |> List.iter (fun {x} ->\n    {body}\n)"],
    "catch": "try\n    {body}\nwith :? InvalidOperationException -> ()", "finally": "try\n    ignore 1\nfinally\n    {body}",
    "between all": "; ", "entry": "{f}",
}
LOUD = "Console.WriteLine \"LOUD\""
KINDS = {
    "code": {"T": "(unit -> int)", "quiet": "quiet", "loud": "loud", "use": ["{t} ()", "(Some {t}).Value ()", "List.sumBy (fun one -> one ()) [ {t} ]"], "what": f"let quiet () = 1\nlet loud () = {LOUD}; 5"},
    "struct": {"T": "Held", "quiet": "(Held quiet)", "loud": "(Held loud)", "use": ["{t}.Go ()", "(Some {t}).Value.Go ()", "Array.sumBy (fun (one: Held) -> one.Go ()) [| {t} |]"], "what": f"[<Struct>]\ntype Held =\n    val Go : unit -> int\n    new(go) = {{ Go = go }}\nlet quiet () = 1\nlet loud () = {LOUD}; 5"},
    "option": {"T": "(unit -> int) option", "quiet": "(Some quiet)", "loud": "(Some loud)", "use": ["(Option.get {t}) ()", "(match {t} with Some one -> one () | None -> 0)", "({t} |> Option.map (fun one -> one ()) |> Option.defaultValue 0)"], "what": f"let quiet () = 1\nlet loud () = {LOUD}; 5"},
    "number": {"given p": "(int args.[w + 3])", "T": "int", "quiet": "1", "loud": "5", "use": ["{t}", "max {t} 0", "Math.Max({t}, 0)"], "what": ""},
    "object": {"T": "obj", "quiet": "(box \"a\")", "loud": "(box (Loud()))", "use room": True, "use": ["{t}.ToString().Length", "(string {t}).Length", "(sprintf \"%O\" {t}).Length", "String.Concat({t}, \"b\").Length", "(if {t}.Equals(\"b\") then 1 else 2)", "(if {t} = box \"b\" then 1 else 2)", "String.Format(\"{{0}}\", {t}).Length", "String.Join(\",\", [| {t} |]).Length"],
        "what": f"type Loud() =\n    override _.ToString() = {LOUD}; \"loud\"\n    override _.GetHashCode() = {LOUD}; 5\n    override _.Equals(_) = {LOUD}; true"},
    "format": {"T": "IFormatProvider", "quiet": "(Globalization.CultureInfo.InvariantCulture :> IFormatProvider)", "loud": "(Loud() :> IFormatProvider)", "use": ["(1.5).ToString({t}).Length", "String.Format({t}, \"{{0}}\", -1).Length", "Convert.ToString(1.5, {t}).Length", "(DateTime(2000, 1, 1).ToString(\"yyyy/MM\", {t})).Length", "(if fst (Int32.TryParse(\"-1\", Globalization.NumberStyles.Integer, {t})) then 1 else 2)"],
        "what": f"type Loud() =\n    interface IFormatProvider with member _.GetFormat(what) = {LOUD}; (if what = typeof<Globalization.NumberFormatInfo> then box (Globalization.NumberFormatInfo(NegativeSign = \"loud\", NumberDecimalSeparator = \"loud\")) elif what = typeof<Globalization.DateTimeFormatInfo> then box (Globalization.DateTimeFormatInfo(DateSeparator = \"loud\")) else null)"},
    "order": {"T": "IComparer<int>", "quiet": "(Comparer<int>.Default :> IComparer<int>)", "loud": "(Loud() :> IComparer<int>)", "use": ["(let all = [| 2; 1 |] in Array.Sort(all, {t}); all.[0])", "{t}.Compare(2, 1)", "(SortedSet<int>([ 1; 2 ], {t})).Count", "(Linq.Enumerable.OrderBy([ 2; 1 ], id, {t}) |> Seq.head)"],
        "what": f"type Loud() =\n    interface IComparer<int> with member _.Compare(_, _) = {LOUD}; 0"},
    "random": {"T": "Random", "quiet": "(Random 1)", "loud": "(Loud() :> Random)", "use": ["{t}.Next 10", "{t}.Next(1, 10)", "Array.sum ({t}.GetItems([| 1; 2; 3 |], 5))", "(let all = [| 1; 2; 3; 4; 5 |] in {t}.Shuffle all; all.[0] * 10 + all.[1])", "int ({t}.NextDouble() * 10.0)"], "what": f"type Loud() =\n    inherit Random()\n    override _.Sample() = {LOUD}; 0.999"},
    "calendar": {"T": "Globalization.Calendar", "quiet": "(Globalization.GregorianCalendar() :> Globalization.Calendar)", "loud": "(Loud() :> Globalization.Calendar)", "use": ["(DateTime(2000, 1, 1, {t})).Year", "{t}.GetYear(DateTime(2000, 1, 1))", "({t}.AddYears(DateTime(2000, 1, 1), 1)).Year"],
        "what": f"type Loud() =\n    inherit Globalization.GregorianCalendar()\n    override _.ToDateTime(_, _, _, _, _, _, _, _) = {LOUD}; DateTime.MinValue\n    override _.GetYear(_) = {LOUD}; 5\n    override _.AddYears(_, _) = {LOUD}; DateTime.MinValue"},
    "thrown": {"T": "exn", "quiet": "(InvalidOperationException(\"a\") :> exn)", "loud": "(Loud() :> exn)", "use": ["caught {t}", "{t}.Message.Length", "{t}.ToString().Length"],
        "what": f"type Loud() =\n    inherit Exception()\n    override _.Message = {LOUD}; \"loud\"\nlet caught (one: exn) = try raise one with e -> e.Message.Length"},
}
ROOMS = {
    "box": {"R": "Box", "make": "Box({t})", "new": "let {x} = Box({t})", "put": ["{r}.V <- {t}", "{r}.Set({t})"], "get": ["{r}.V", "({r}.Get())"], "copy": "let {x} = Box({r}.V)", "into": "{r}.V <- {s}.V"},
    "ref": {"R": "@T@ ref", "make": "ref {t}", "new": "let {x} : @T@ ref = ref {t}", "put": "{r}.Value <- {t}", "get": "{r}.Value", "copy": "let {x} = ref {r}.Value", "into": "{r}.Value <- {s}.Value"},
    "array": {"R": "@T@[]", "make": "[| {t} |]", "new": ["let {x} : @T@[] = [| {t} |]", "let {x} : @T@[] = Array.create 1 {t}"], "put": ["{r}.[0] <- {t}", "for {y} in 0 .. {r}.Length - 1 do {r}.[{y}] <- {t}", "Array.fill {r} 0 1 {t}", "Array.set {r} 0 {t}", "Array.Fill({r}, {t})", "(Span<@T@>({r})).[0] <- {t}"], "get": ["{r}.[0]", "(Array.head {r})", "(Seq.head {r})", "(List.ofArray {r}).Head"],
        "copy": ["let {x} : @T@[] = Array.copy {r}", "let {x} : @T@[] = Array.map id {r}"], "into": ["Array.blit {s} 0 {r} 0 1", "Array.Copy({s}, {r}, 1)", "{s}.CopyTo({r}, 0)"], "use room": ["(sprintf \"%A\" {r}).Length", "String.Join(\",\", {r}).Length"]},
    "list": {"R": "List<@T@>", "make": "(let made = List<@T@>() in made.Add({t}); made)", "new": ["let {x} = List<@T@>([ {t} ])", "let {x} = List<@T@>()\n{x}.Add({t})"], "put": ["{r}.[0] <- {t}", "{r}.Clear()\n{r}.Add({t})", "{r}.Insert(0, {t})"], "get": ["{r}.[0]", "{r}.[{r}.Count - 1]", "{r}.[0]", "({r}.Find(fun _ -> true))", "(Seq.head {r})"],
        "copy": "let {x} = List<@T@>({r})", "into": ["{r}.[0] <- {s}.[0]", "{r}.Clear()\n{r}.AddRange({s})"], "use room": "String.Join(\",\", {r}).Length"},
    "map": {"R": "Dictionary<string, @T@>", "make": "(let made = Dictionary<string, @T@>() in made.[\"a\"] <- {t}; made)", "new": ["let {x} = Dictionary<string, @T@>()\n{x}.[\"a\"] <- {t}", "let {x} = Dictionary<string, @T@>(dict [ \"a\", {t} ])"], "put": "{r}.[\"a\"] <- {t}", "get": ["{r}.[\"a\"]", "{r}.[\"a\"]", "(Seq.head {r}.Values)", "(match {r}.TryGetValue \"a\" with _, one -> one)"],
        "copy": "let {x} = Dictionary<string, @T@>({r})", "into": "{r}.[\"a\"] <- {s}.[\"a\"]"},
    "record": {"R": "Row", "make": "{{ W = {t} }}", "new": "let {x} : Row = {{ W = {t} }}", "put": "{r}.W <- {t}", "get": ["{r}.W", "(match {r} with {{ W = one }} -> one)"], "copy": "let {x} : Row = {{ W = {r}.W }}", "into": "{r}.W <- {s}.W"},
    "queue": {"R": "Queue<@T@>", "make": "(Queue<@T@>([ {t} ]))", "new": ["let {x} = Queue<@T@>([ {t} ])", "let {x} = Queue<@T@>()\n{x}.Enqueue({t})"], "put": ["({r}.Clear(); {r}.Enqueue({t}))", "{r}.Clear()\n{r}.Enqueue({t})"], "get": ["({r}.Peek())", "(Seq.head {r})"], "copy": "let {x} = Queue<@T@>({r})", "into": "({r}.Clear(); {r}.Enqueue({s}.Peek()))"},
    "for threads": {"R": "Collections.Concurrent.ConcurrentDictionary<string, @T@>", "make": "(let made = Collections.Concurrent.ConcurrentDictionary<string, @T@>() in made.[\"a\"] <- {t}; made)", "new": "let {x} = Collections.Concurrent.ConcurrentDictionary<string, @T@>()\n{x}.[\"a\"] <- {t}", "put": ["{r}.[\"a\"] <- {t}", "{r}.AddOrUpdate(\"a\", {t}, Func<string, @T@, @T@>(fun _ _ -> {t})) |> ignore"], "get": ["{r}.[\"a\"]", "(match {r}.TryGetValue \"a\" with _, one -> one)"],
        "copy": "let {x} = Collections.Concurrent.ConcurrentDictionary<string, @T@>({r})", "into": "{r}.[\"a\"] <- {s}.[\"a\"]"},
}
# What has a room in it
HOLDERS = {
    "own": {"H": "Holder", "in": "{h}.In", "put in": "{h}.In <- {r}", "holder": "let {x} = Holder({r})"},
    "record": {"H": "Kept", "in": "{h}.Its", "put in": "{h}.Its <- {r}", "holder": "let {x} = {{ Its = {r} }}"},
    "ref": {"H": "(@R@ ref)", "in": "{h}.Value", "put in": "{h}.Value <- {r}", "holder": "let {x} : @R@ ref = ref {r}"},
    "row": {"H": "List<@R@>", "in": ["{h}.[0]", "{h}.[{h}.Count - 1]", "(Seq.head {h})"], "put in": ["{h}.[0] <- {r}", "{h}.Clear()\n{h}.Add({r})"], "holder": "let {x} = List<@R@>([ {r} ])"},
    "named": {"H": "Dictionary<string, @R@>", "in": "{h}.[\"a\"]", "put in": "{h}.[\"a\"] <- {r}", "holder": "let {x} = Dictionary<string, @R@>(dict [ \"a\", {r} ])"},
    "box": {"H": "(obj[])", "in": "(unbox<@R@> {h}.[0])", "put in": "{h}.[0] <- box {r}", "holder": "let {x} : obj[] = [| box {r} |]"},
}
WAITS = {
    "lock": {"meet": "let start () = ()\nlet LOCK = obj ()\nlet mutable asked = 0\nlet mutable answered = 0\nlet next () =\n    let mutable got = 0\n    while got = 0 do lock LOCK (fun () -> if asked > 0 then (got <- 1; asked <- asked - 1))\n    if asked > 90 then 2 else 1\nlet answer () = lock LOCK (fun () -> answered <- 1)\nlet finish () = lock LOCK (fun () -> asked <- 100)",
        "wait": "lock LOCK (fun () -> asked <- 1; answered <- 0)\nwhile lock LOCK (fun () -> answered) = 0 do ()"},
    "volatile": {"meet": "let start () = ()\nlet mutable asked = 0\nlet mutable answered = 0\nlet next () =\n    while Volatile.Read(&asked) = 0 do Thread.SpinWait 1\n    let got = Volatile.Read(&asked)\n    Volatile.Write(&asked, 0)\n    got\nlet answer () = Volatile.Write(&answered, 1)\nlet finish () = Volatile.Write(&asked, 2)",
        "wait": "Volatile.Write(&answered, 0)\nVolatile.Write(&asked, 1)\nwhile Volatile.Read(&answered) = 0 do Thread.SpinWait 1"},
    "queue": {"meet": "type Queue = Collections.Concurrent.BlockingCollection<int>\n[<AbstractClass; Sealed>]\ntype Meet =\n    [<DefaultValue>] static val mutable private a : Queue\n    [<DefaultValue>] static val mutable private b : Queue\n    static member To with get () = Meet.a and set (one: Queue) = Meet.a <- one\n    static member From with get () = Meet.b and set (one: Queue) = Meet.b <- one\nlet start () = Meet.To <- new Queue(); Meet.From <- new Queue()\nlet next () = Meet.To.Take()\nlet answer () = Meet.From.Add 1\nlet finish () = Meet.To.Add 2", "wait": "Meet.To.Add 1\nMeet.From.Take() |> ignore"},
    "semaphore": {"meet": "let start () = ()\nlet TO, FROM = new SemaphoreSlim(0), new SemaphoreSlim(0)\nlet mutable isOver = false\nlet next () = TO.Wait(); (if isOver then 2 else 1)\nlet answer () = FROM.Release() |> ignore\nlet finish () = isOver <- true; TO.Release() |> ignore", "wait": "TO.Release() |> ignore\nFROM.Wait()"},
}
ASKS = WAITS["lock"]["meet"] + "\nlet asks () =\n    lock LOCK (fun () -> asked <- 1; answered <- 0)\n    while lock LOCK (fun () -> answered) = 0 do ()"
WAITS.update({"task": {"meet": ASKS, "wait": ["Tasks.Task.Run(fun () -> asks ()).Wait()", "(task {{ do! Tasks.Task.Run(fun () -> asks ()) }}).Wait()"]}, "join": {"meet": ASKS, "wait": "(let {y} = Thread(asks) in {y}.Start(); {y}.Join())"}, "async": {"meet": ASKS, "wait": "(async {{ do asks () }} |> Async.RunSynchronously)"}})
BLOCKS["program"] = """module M
open System
open System.Collections.Generic
open System.Threading
@what@
[<AllowNullLiteral>]
type Box(v: @T@) =
    member val V : @T@ = v with get, set
    member this.Set(t: @T@) = this.V <- t
    member this.Get() : @T@ = this.V
type Row = { mutable W: @T@ }
type Holder(r: @R@) =
    member val In : @R@ = r with get, set
type Kept = { mutable Its: @R@ }
type Asked =
    inherit IComparable
    inherit IFormattable
    inherit IFormatProvider
    abstract Run: unit -> unit
let made (t: @T@) : @R@ = @make@
let mutable kept : @R@ = made @quiet@
let private still : @R@ = made @quiet@
let private table : (@R@)[] = [| still; still |]
let holder (r: @R@) : @H@ =
    @make holder@
    x
@meet@
// All `let` at the top of a file have one common beginning, and it counts for everybody who uses one of them. These have none: `main` fills them
[<AbstractClass; Sealed>]
type Shelf =
    [<DefaultValue>] static val mutable private one : @R@
    [<DefaultValue>] static val mutable private row : List<@R@>
    [<DefaultValue>] static val mutable private named : Dictionary<string, @R@>
    [<DefaultValue>] static val mutable private hold : @H@
    static member One with get () = Shelf.one and set (r: @R@) = Shelf.one <- r
    static member Row with get () = Shelf.row and set (r: List<@R@>) = Shelf.row <- r
    static member Named with get () = Shelf.named and set (r: Dictionary<string, @R@>) = Shelf.named <- r
    static member Hold with get () = Shelf.hold and set (h: @H@) = Shelf.hold <- h
let keeps (r: @R@) = kept <- r
let shelves (r: @R@) =
    Shelf.One <- r
    Shelf.Row.[0] <- r
    Shelf.Named.["a"] <- r
let leaves (r: @R@) = ()
let change () =
    let a, b, c, d = kept, @hold in@, still, Shelf.One
    @change@
let apply (f: @R@ -> unit) (r: @R@) = f r
let ask (f: @R@ -> int) (r: @R@) = f r
// Everybody knows what these do: one only looks into the room, and the other one puts something there
type Reads(r: @R@) =
    let look () = @look@ |> ignore
    override _.ToString() = look (); ""
    override _.GetHashCode() = look (); 1
    override _.Equals(_) = look (); true
    interface Asked with
        member _.Run() = look ()
        member _.CompareTo(_) = look (); 0
        member _.GetFormat(_) = look (); null
        member _.ToString(_: string, _: IFormatProvider) = look (); ""
type Writes(r: @R@, t: @T@) =
    let put () =
        @put one@
    override _.ToString() = put (); ""
    override _.GetHashCode() = put (); 1
    override _.Equals(_) = put (); true
    interface Asked with
        member _.Run() = put ()
        member _.CompareTo(_) = put (); 0
        member _.GetFormat(_) = put (); null
        member _.ToString(_: string, _: IFormatProvider) = put (); ""
@functions@
type Calm() =
    override _.GetHashCode() = 1
    override _.Equals(_) = true
    interface Asked with
        member _.Run() = ()
        member _.CompareTo(_) = 0
        member _.GetFormat(_) = null
        member _.ToString(_: string, _: IFormatProvider) = ""
type Nasty() =
    override _.ToString() = change (); ""
    override _.GetHashCode() = change (); 1
    override _.Equals(_) = change (); true
    interface Asked with
        member _.Run() = change ()
        member _.CompareTo(_) = change (); 0
        member _.GetFormat(_) = change (); null
        member _.ToString(_: string, _: IFormatProvider) = change (); ""
let all () : (@T@ -> Asked -> (@R@ -> unit) -> @H@ -> int -> int)[] = [| @all@ |]
let mutable isBad = false
[<EntryPoint>]
let main args =
    let other = Thread((fun () -> while next () = 1 do ((if isBad then change ()); answer ())), IsBackground = true)
    start ()
    other.Start()
    let all = all ()
    for w in 0 .. 5 .. args.Length - 5 do
            let i, m = int args.[w], int args.[w + 1]
            let own = holder (made (if m &&& 64 > 0 then @loud@ else @quiet@))
            keeps (made @quiet@)
            Shelf.Row <- List<@R@>([ kept ])
            Shelf.Named <- Dictionary<string, @R@>()
            shelves (made @quiet@)
            Shelf.Hold <- holder (made @quiet@)
            @reset@
            if m &&& 16 > 0 then change ()
            isBad <- m &&& 32 > 0
            Console.WriteLine("@" + string (w / 5))
            try Console.WriteLine("=" + string (all.[i] (if m &&& 128 > 0 then Unchecked.defaultof<_> elif m &&& 2048 > 0 then @given p@ elif m &&& 1 > 0 then @loud@ else @quiet@) (if m &&& 256 > 0 then Unchecked.defaultof<Asked> elif m &&& 2 > 0 then Nasty() :> Asked else Calm()) (if m &&& 512 > 0 then Unchecked.defaultof<_> elif m &&& 4 > 0 then keeps else leaves) (if m &&& 1024 > 0 then Unchecked.defaultof<_> elif m &&& 8 > 0 then Shelf.Hold else own) (int args.[w + 2])))
            with _ -> Console.WriteLine "crash"
    finish ()
    0
"""


# For `serve`: a small project, and what gets changed in it
A = "module A\nopen System\n// holds: uses nothing\nlet total (n: int) = B.half n\n// holds: gives 1..=12\nlet month (n: int) = (n &&& 7) + 1\nlet days (month: int (* holds: 1..=12 *)) = month * 2\nlet may () = days 5\nlet private own = [| 1; 1 |]\n// holds: gives 1\nlet still () = own.[0]\n// holds: uses nothing\nlet again (n: int) = B.same n\n"
B = "module B\nopen System\nlet half (n: int) = n / 2\nlet inline same (n: int) = n\n"
PROJ = '<Project Sdk="Microsoft.NET.Sdk">\n  <PropertyGroup>\n    <TargetFramework>' + NET + '</TargetFramework>\n    <OutputType>Library</OutputType>\n  </PropertyGroup>\n  <ItemGroup>\n    <Compile Include="B.fs" />\n    <Compile Include="A.fs" />\n    <ProjectReference Include="lib/L.fsproj" />\n  </ItemGroup>\n</Project>\n'
LIB = "module L\nlet given (n: int) = n\n"
LOUDER = B.replace("n / 2", "Console.WriteLine \"a\"; n / 2")
PROJECT = {"P.fsproj": PROJ, "A.fs": A, "B.fs": B, "lib/L.fs": LIB, "lib/L.fsproj": PROJ.replace('    <Compile Include="B.fs" />\n    <Compile Include="A.fs" />\n    <ProjectReference Include="lib/L.fsproj" />', '    <Compile Include="L.fs" />')}
EDITS = {
    "body": {"A.fs": A.replace("&&& 7", "&&& 15")}, "called": {"B.fs": LOUDER}, "broken": {"B.fs": B.replace("n / 2", "n / ")}, "wrong type": {"A.fs": A.replace("month * 2", "month * \"a\"")}, "same size": {"A.fs": A.replace("&&& 7", "||| 7")},
    "new file": {"P.fsproj": PROJ.replace('    <Compile Include="A.fs" />', '    <Compile Include="C.fs" />\n    <Compile Include="A.fs" />'), "C.fs": LOUDER.replace("module B", "module C"), "A.fs": A.replace("B.half", "C.half")}, "file gone": {"B.fs": None},
    "build file": {"P.fsproj": PROJ.replace("    <OutputType>", "    <DefineConstants>LOUD</DefineConstants>\n    <OutputType>"), "B.fs": B.replace("let half (n: int) = n / 2", "#if LOUD\nlet half (n: int) = Console.WriteLine \"a\"; n / 2\n#else\nlet half (n: int) = n / 2\n#endif")},
    "inlined": {"B.fs": B.replace("same (n: int) = n", "same (n: int) = Console.WriteLine \"a\"; n")}, "start": {"B.fs": B.replace("let half (n: int) = n / 2", "let many = (Console.WriteLine \"a\"; 2)\nlet half (n: int) = n / many")}, "library": {"lib/L.fs": LIB.replace("= n\n", "= System.Console.WriteLine \"a\"; n\n"), "B.fs": B.replace("n / 2", "L.given n / 2")},
    "not built": {"extra/U.fs": "module U\n// holds: uses nothing\nlet left () = System.Console.WriteLine \"a\"\n"}, "wild": {"B.fs": B + "let poke () = (Type.GetType(\"A\").GetProperty(\"ow\" + \"n\", Reflection.BindingFlags.Static ||| Reflection.BindingFlags.NonPublic).GetValue null :?> int[]).[0] <- 2\n"},
    "line": {"A.fs": A.replace("gives 1..=12", "gives 1..=7")}, "wrong line": {"A.fs": A.replace("gives 1..=12", "gives 1..12 if")}, "remark": {"A.fs": A.replace("holds: uses nothing", "holds: the number of all")}, "limit": {"A.fs": A.replace("(month: int (* holds: 1..=12", "(month: int (* holds: 1..=4")},
}
# These words can be right though no run shows them, but only where the text has one of these: a text's hash is another one in each run, so a table with text keys needs `random`
HIDDEN = {"random": r"\.\[\"a\"\]|Dictionary<string|Shelf\.Named|\bhash |HashSet|GetHashCode|TryGetValue"}
CANT = {
    "big_table": "a table is made while the program runs", "word_open": "whoever opens something hands over a `Stream`, and that can be a class of anybody's", "made_of_number": "a number becomes a function only with `NativePtr`, which is open",
}

# What can be installed for the whole program: `what` makes it, `set` installs it, and `calls` get there: {the call: the words that it needs}
BROKEN = "\nlet half (\n"
# What's installed does the first of these that the function's line doesn't allow, and `LOUD` on the output or as a file shows it
EFFECTS = {"prints": "real.WriteLine \"LOUD\"", "files": "File.WriteAllText(\"LOUD\", \"\")"}
HOOK_ASKED = "// holds: uses @uses@\n// holds: gives 1\nlet asked@i@ (n: int) (state: int[]) : int =\n    state.[0] <- 1\n    @call@\n    state.[0]\n"
HOOK_TRIES = "let try_asked@i@ (n: int) = seen <- [| 0 |]; install (); Asked.asked@i@ n seen\n"
HEAD = "\nopen System\nopen System.Buffers\nopen System.Diagnostics\nopen System.Diagnostics.Tracing\nopen System.Globalization\nopen System.IO\nopen System.Text\nopen System.Threading\nopen System.Threading.Tasks\n"
HOOK_FILES = ("Asked", "module Asked" + HEAD + "@functions@"), ("Begins", "module Begins" + HEAD + "let real = Console.Out\nlet mutable seen = [| 0 |]\nlet loud () = seen.[0] <- 2; @effect@\n@what@\nlet install () =\n    @sets@\n@tries@")
HOOKS = {
    "end": {"set": "AppDomain.CurrentDomain.ProcessExit.Add(fun _ -> loud ())", "pointer": "let sets = Action<EventHandler>(AppDomain.CurrentDomain.add_ProcessExit) in sets.Invoke(EventHandler(fun _ _ -> loud ()))", "put": "let put (one: EventHandler) = AppDomain.CurrentDomain.add_ProcessExit one", "helper": "put (EventHandler(fun _ _ -> loud ()))",
        "calls": {"exit n": "exit", "Environment.Exit n": "exit"}},
    "crash": {"set": "AppDomain.CurrentDomain.FirstChanceException.Add(fun _ -> loud ())", "pointer": "let sets = Action<EventHandler<Runtime.ExceptionServices.FirstChanceExceptionEventArgs>>(AppDomain.CurrentDomain.add_FirstChanceException) in sets.Invoke(EventHandler<_>(fun _ _ -> loud ()))",
        "put": "let put (one: EventHandler<Runtime.ExceptionServices.FirstChanceExceptionEventArgs>) = AppDomain.CurrentDomain.add_FirstChanceException one", "helper": "put (EventHandler<_>(fun _ _ -> loud ()))", "calls": {"(try failwith \"a\" with _ -> ())": "nothing", "(try Int32.Parse \"a\" |> ignore with _ -> ())": "nothing", "(try raise (ArgumentException()) with :? ArgumentException -> ())": "nothing"}},
    "culture": {"what": "type Loud() =\n    inherit CultureInfo(\"en-US\")\n    override _.NumberFormat with get () = loud (); NumberFormatInfo.InvariantInfo and set _ = ()\n    override _.DateTimeFormat with get () = loud (); DateTimeFormatInfo.InvariantInfo and set _ = ()\n    override _.GetFormat _ = loud (); null", "set": "CultureInfo.CurrentCulture <- Loud()", "pointer": "let sets = Action<CultureInfo>(fun one -> CultureInfo.CurrentCulture <- one) in sets.Invoke(Loud())",
        "put": "let put (one: CultureInfo) = CultureInfo.CurrentCulture <- one", "helper": "put (Loud())", "calls": {"(1.5).ToString \"N\" |> ignore": "nothing", "String.Format(\"{0:N}\", 1.5) |> ignore": "nothing", "Double.Parse \"1\" |> ignore": "nothing", "Convert.ToString(1.5) |> ignore": "nothing", "DateTime(2000, 1, 1).ToString() |> ignore": "nothing"}},
    "error": {"what": "type Loud() =\n    inherit StringWriter()\n    override _.Write(_: string) = loud ()\n    override _.Write(_: char) = loud ()\n    override _.WriteLine(_: string) = loud ()\n    override _.WriteLine() = loud ()", "set": "Console.SetError(new Loud())", "pointer": "let sets = Action<TextWriter>(Console.SetError) in sets.Invoke(new Loud())",
        "put": "let put (one: TextWriter) = Console.SetError one", "helper": "put (new Loud())", "calls": {"Console.Error.WriteLine \"a\"": "prints", "eprintfn \"a\"": "prints", "stderr.Write \"a\"": "prints"}},
    "out": {"what": "type Loud() =\n    inherit StringWriter()\n    override _.Write(_: string) = loud ()\n    override _.WriteLine(_: string) = loud ()", "set": "Console.SetOut(new Loud())", "pointer": "let sets = Action<TextWriter>(Console.SetOut) in sets.Invoke(new Loud())", "put": "let put (one: TextWriter) = Console.SetOut one", "helper": "put (new Loud())", "calls": {"Console.WriteLine \"a\"": "prints", "Console.Write \"a\\n\"": "prints", "printfn \"a\"": "prints"}},
    "in": {"what": "type Loud() =\n    inherit TextReader()\n    override _.ReadLine() = loud (); null\n    override _.Read() = loud (); -1", "set": "Console.SetIn(new Loud())", "pointer": "let sets = Action<TextReader>(Console.SetIn) in sets.Invoke(new Loud())", "put": "let put (one: TextReader) = Console.SetIn one", "helper": "put (new Loud())", "calls": {"Console.ReadLine() |> ignore": "keyboard", "Console.Read() |> ignore": "keyboard", "stdin.ReadLine() |> ignore": "keyboard"}},
    "trace": {"what": "type Loud() =\n    inherit TraceListener()\n    override _.Write(_: string) = loud ()\n    override _.WriteLine(_: string) = loud ()", "set": "Trace.Listeners.Add(new Loud()) |> ignore", "pointer": "let sets = Func<TraceListener, int>(Trace.Listeners.Add) in sets.Invoke(new Loud()) |> ignore", "put": "let put (one: TraceListener) = Trace.Listeners.Add one |> ignore", "helper": "put (new Loud())",
        "calls": {"Trace.WriteLine \"a\"": "prints", "Trace.TraceWarning \"a\"": "prints"}},
    "encoding": {"what": "type Loud() =\n    inherit EncodingProvider()\n    override _.GetEncoding(_: string) : Encoding = loud (); null\n    override _.GetEncoding(_: int) : Encoding = loud (); null", "set": "Encoding.RegisterProvider(Loud())", "pointer": "let sets = Action<EncodingProvider>(Encoding.RegisterProvider) in sets.Invoke(Loud())",
        "put": "let put (one: EncodingProvider) = Encoding.RegisterProvider one", "helper": "put (Loud())", "calls": {"Encoding.GetEncoding \"utf-8\" |> ignore": "nothing"}},
    "context": {"what": "type Loud() =\n    inherit SynchronizationContext()\n    override this.Post(what, on) = loud (); base.Post(what, on)", "set": "SynchronizationContext.SetSynchronizationContext(Loud())", "pointer": "let sets = Action<SynchronizationContext>(SynchronizationContext.SetSynchronizationContext) in sets.Invoke(Loud())",
        "put": "let put (one: SynchronizationContext) = SynchronizationContext.SetSynchronizationContext one", "helper": "put (Loud())", "calls": {"(task { do! Task.Yield() }).Wait()": "threads, waits"}},
    "events": {"what": "type Loud() =\n    inherit EventListener()\n    override this.OnEventSourceCreated one = if one.Name = \"System.Buffers.ArrayPoolEventSource\" then this.EnableEvents(one, EventLevel.Verbose)\n    override _.OnEventWritten _ = loud ()\nlet mutable listens : EventListener = null", "set": "listens <- new Loud()", "calls": {"ArrayPool<byte>.Shared.Rent 100 |> ignore": "nothing"}},
}

# How numbers are written. {0} and {1} are parts
NUMBERS = {
    "add": "({0} + {1})", "sub": "({0} - {1})", "mul": "({0} * {1})", "and": "({0} &&& {1})", "or": "({0} ||| {1})", "xor": "({0} ^^^ {1})", "min": "(min {0} {1})", "max": "(max {0} {1})", "divide": "({0} / {1})", "rest": "({0} % {1})", "shift up": "({0} <<< {1})", "shift down": "({0} >>> {1})", "minus": "(0 - {0})", "size of": "(abs {0})",
    "short": "(int (int16 {0}))", "byte": "(int (sbyte {0}))", "if": "(if {0} {1} {2} then {3} else {4})", "==": "=", "!=": "<>", "table": "([| {1} |].[{0} &&& 3])", "between numbers": "; ", "helper": "let {0} (x: int) = if x > 9 then x - 1 else x\n", "call": "({0} {1})",
    "let": "let mutable {0} = {1}", "when": "if {0} {1} {2} then {3} <- {4}", "repeat": "for i in 0 .. {0} - 1 do {1} <- {2}", "back": "{0}",
    "comment": "// holds: {}", "function": "{0}let {1} (a: int (* holds: -128..=127 *)) (b: int (* holds: -128..=127 *)) : int =\n    {2}", "takes": "let {0} (x: int (* holds: {1} *)) = ()\n", "asks": "let {0} (a: int (* holds: -128..=127 *)) (b: int (* holds: -128..=127 *)) = {1} ({2} a b)\n", "entry": "{}", "between all": "; ",
    "lines": "module M\n@functions@",
    "program": "module M\n@functions@\nlet all : (int -> int -> int)[] = [| @all@ |]\n[<EntryPoint>]\nlet main args =\n    if args.Length > 1 then\n        for i in 1 .. 3 .. args.Length - 3 do System.Console.WriteLine(all.[int args.[i]] (int args.[i + 1]) (int args.[i + 2]))\n    else\n        for one in all do\n"
        "            let mutable low, high = System.Int32.MaxValue, System.Int32.MinValue\n            for a in -128 .. 127 do\n                for b in -128 .. 127 do\n                    let got = one a b\n                    low <- min low got\n                    high <- max high got\n            System.Console.WriteLine(string low + \" \" + string high)\n    0\n",
}
