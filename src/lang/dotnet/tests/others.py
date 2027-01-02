"""Random F# functions that call something out of an object which somebody else may have changed. The sister of tests/dice_c_others.py: where the object comes from x how others get it x who
writes x how that's written x what lets others run x how it's read x through how many helpers. Each runs for real. LOUD is never mentioned by the function or by anything below it, so if it runs,
the answer has to be open. Prints also how many of those where nothing loud ran are known.
usage: others.py HOLDS [functions, 100] [seed] [words that a function's blocks need, such as thread:lock]    (needs `dotnet` on the PATH)"""
import collections, glob, json, os, random, re, shutil, subprocess, sys, tempfile

HEAD = """module Program
open System
open System.Collections.Generic
open System.Collections.Concurrent
open System.Threading
open System.Threading.Tasks
let quiet () = ()
let still () = ()
type F = unit -> unit
[<AllowNullLiteral>]
type Box() =
    [<DefaultValue>] val mutable Done: bool
    member val Run: F = quiet with get, set
    member this.Set(f: F) = this.Run <- f
    member this.Go() = this.Run ()
type Rec = { mutable Call: F; Tag: int }
type Wrap = { P: Box; X: int }
[<AllowNullLiteral>]
type Holder() =
    [<DefaultValue>] val mutable In: Box
    [<DefaultValue>] val mutable Next: Holder
    [<DefaultValue>] val mutable Any: obj
exception Carry of F * Box
"""
INPUTS, PASS = "(g: F) (o: obj) (all: F list) (k: int)", "g o all k"


class Scene:
    def __init__(self, at, pick, wanted):
        self.at, self.pick, self.wanted, self.count = at, pick, wanted, 0
        self.before, self.setup, self.thread, self.labels, self.inputs, self.given, self.joined = [], [], None, {}, [], [], None
        self.make()

    def new(self, stem): self.count += 1; return f"{stem}{self.count}_{self.at}"

    def choose(self, what, all):
        names = [one for one in all if one in self.wanted] or list(all); self.labels[what] = name = self.pick.choice(names); return all[name]()

    def helper(self, inputs, body):
        """`body` is a list of lines. A call of it is its name and the inputs."""
        name = self.new("h"); self.before.append(f"let {name} {inputs} =\n" + "\n".join("    " + one for one in body)); return name

    def static(self, first, ty="", is_mutable=False):
        name = self.new("s"); self.before.append(f"let {'mutable ' if is_mutable else ''}{name}{': ' + ty if ty else ''} = {first}"); return name

    def hidden(self, lines):
        for _ in range(0 if any(one.startswith(("h.In <-", "keep ", "let own")) for one in lines) else self.pick.choice([0, 0, 1, 1, 2])): lines = [f"{self.helper('(b: Box) ' + INPUTS, lines)} b {PASS}"]
        return lines

    def box(self):
        def plain(): self.plain = self.static("Box()"); return self.plain
        def table(): plain(); return f"{self.static(f'[| {self.plain}; {self.plain} |]')}.[k &&& 1]"
        def constant(): plain(); return f"{self.static(f'{{ P = {self.plain}; X = 1 }}')}.P"
        def listed(): plain(); return f"List.head {self.static(f'[ {self.plain} ]')}"
        return self.choose("box", {"new": lambda: "Box()", "made": lambda: f"{self.helper('()', ['Box()'])} ()", "array": lambda: "[| Box(); Box() |].[k &&& 1]", "list": lambda: "List.head [ Box() ]", "wrapped": lambda: "{ P = Box(); X = 2 }.P", "tuple": lambda: "fst (Box(), 1)",
            "option": lambda: "Option.get (Some(Box()))", "lazy": lambda: "(lazy (Box())).Value", "handed": lambda: "(o :?> Box)", "plain": plain, "table": table, "constant": constant, "listed": listed})

    def out(self, same=False):
        def simple(text, find, first, ty="", is_mutable=False): name = self.static(first, ty, is_mutable); return [text.replace("{}", name)], find.replace("{}", name)
        kept = lambda: simple("{} <- b", "{}", "null", "Box", True); holder = lambda text="{}.In <- b", find="{}.In": simple(text, find, "Holder()")
        def by_input(deep):
            name = self.static("Holder()")
            if deep: self.setup.append(f"{name}.Next <- Holder()")
            return [f"{self.helper('(h: Holder) (b: Box)', ['h.Next.In <- b' if deep else 'h.In <- b'])} {name} b"], f"{name}{'.Next' if deep else ''}.In"
        def by_callback(): text, find = kept(); return [f"{self.helper('(f: Box -> unit) (b: Box)', ['f b'])} {self.helper('(b: Box)', text)} b"], find
        def whole(how):
            if how == "input": name = self.static("Holder()"); self.inputs.append("(h: Holder)"); self.given.append(name); return ["h.In <- b"], f"{name}.In"
            text, find = kept(); self.inputs.append("(keep: Box -> unit)"); self.given.append(self.helper("(b: Box)", text)); return ["keep b"], find
        def own(how):
            name = self.new("own")
            if how == "both": return [f"let {name}, {name}_2 = Holder(), Holder()", f"{self.helper('(x: Holder) (y: Holder) (b: Box)', ['x.In <- b', 'y.In <- x.In'])} {name} {name}_2 b"], f"{name}_2.In"
            if how == "list": return [f"let {name} = List<Box>()", f"{name}.Add b"], f"{name}.[0]"
            if how == "ref": return [f"let {name} = ref (null: Box)", f"{name}.Value <- b"], f"{name}.Value"
            return [f"let {name} = Holder()", f"{self.helper('(h: Holder) (b: Box)', ['h.In <- b'])} {name} b"], f"{name}.In"
        inside = {"own": lambda: own(""), "own_both": lambda: own("both"), "own_list": lambda: own("list"), "own_ref": lambda: own("ref")} if same else {}
        return self.choose("out", {**inside, "static": kept, "holder": holder, "any": lambda: holder("{}.Any <- b", "(match {}.Any with :? Box as x -> x | _ -> null)"), "array": lambda: simple("{}.[k &&& 1] <- b", "{}.[1]", "Array.zeroCreate<Box> 2"),
            "input": lambda: by_input(False), "input2": lambda: by_input(True), "callback": by_callback, "whole_input": lambda: whole("input"), "whole_callback": lambda: whole("callback"), "list": lambda: simple("{} <- b :: {}", "(match {} with x :: _ -> x | [] -> null)", "[]", "Box list", True),
            "map": lambda: simple("{}.[\"a\"] <- b", "(match {}.TryGetValue \"a\" with | true, x -> x | _ -> null)", "ConcurrentDictionary<string, Box>()"), "queue": lambda: simple("{}.Enqueue b", "(match {}.TryPeek() with | true, x -> x | _ -> null)", "ConcurrentQueue<Box>()"),
            "ref": lambda: simple("{}.Value <- b", "{}.Value", "ref (null: Box)"), "wrapped": lambda: simple("{} <- Some { P = b; X = 1 }", "(match {} with Some x -> x.P | None -> null)", "None", "Wrap option", True), "closure": lambda: simple("{} <- (fun () -> b)", "({} ())", "(fun () -> null)", "unit -> Box", True),
            "exchanged": lambda: simple("Interlocked.Exchange(&{}, b) |> ignore", "Volatile.Read(&{})", "null", "Box", True)})

    def write(self, to, what):
        return self.choose("how", {"assign": lambda: [f"{to}.Run <- {what}"], "setter": lambda: [f"{to}.Set {what}"], "helper": lambda: [f"{self.helper('(b: Box) (f: F)', ['b.Run <- f'])} {to} {what}"], "lambda": lambda: [f"let c = fun f -> {to}.Run <- f", f"c {what}"],
            "wrapped": lambda: [f"let r = {what}", f"{to}.Run <- (fun () -> r ())"], "listed": lambda: [f"for r in [ {what} ] do {to}.Run <- r"], "iterated": lambda: [f"[ {what} ] |> List.iter {to}.Set"], "option": lambda: [f"Some {what} |> Option.iter (fun r -> {to}.Run <- r)"],
            "composed": lambda: [f"{to}.Run <- (ignore >> {what})"], "record": lambda: [f"let r = {{ Call = quiet; Tag = 1 }}", f"r.Call <- {what}", f"{to}.Run <- r.Call"]})

    def value(self):
        def spare(): name = self.static("quiet", "F", True); self.setup.append(f"{name} <- loud"); return name
        return self.choose("value", {"given": lambda: "g", "object": lambda: "(o :?> Box).Run", "listed": lambda: "(List.head all)", "global": spare, "known": lambda: "still"})

    def read(self):
        call = lambda text="b.Run ()", inputs="(b: Box)": self.helper(inputs, [text])
        return self.choose("read", {"direct": lambda: ["b.Run ()"], "variable": lambda: ["let f = b.Run", "f ()"], "method": lambda: ["b.Go()"], "called": lambda: [f"{call()} b"], "wrapped": lambda: [f"{call('w.P.Run ()', '(w: Wrap)')} {{ P = b; X = 2 }}"], "applied": lambda: [f"{self.helper('(f: Box -> unit) (b: Box)', ['f b'])} {call()} b"],
            "closure": lambda: ["let c = fun () -> b.Run ()", "c ()"], "array": lambda: ["let y = [| quiet; b.Run |]", "y.[k &&& 1] ()"], "chosen": lambda: ["let f = if k > 0 then b.Run else quiet", "f ()"], "answered": lambda: [f"({self.helper('(b: Box)', ['b.Run'])} b) ()"], "list": lambda: ["for f in [ b.Run ] do f ()"],
            "iterated": lambda: ["[ b ] |> List.iter (fun x -> x.Run ())"], "option": lambda: ["Some b.Run |> Option.iter (fun f -> f ())"], "seq": lambda: ["Seq.singleton b |> Seq.map (fun x -> x.Run) |> Seq.iter (fun f -> f ())"], "started": lambda: ["let t = Thread(fun () -> b.Run ())", "t.Start()", "t.Join()"], "task": lambda: ["Task.Run(fun () -> b.Run ()).Wait()"],
            "async": lambda: ["async { b.Run () } |> Async.RunSynchronously"], "raised": lambda: ["try raise (Carry(b.Run, null)) with Carry(f, _) -> f ()"], "raised_box": lambda: [f"try {self.helper('(b: Box)', ['raise (Carry(quiet, b))'])} b with Carry(_, x) -> x.Go()"], "copied": lambda: ["let c = Box()", "c.Run <- b.Run", "c.Go()"], "record": lambda: ["let r = { Call = b.Run; Tag = 3 }", "r.Call ()"],
            "action": lambda: ["let a = Action(b.Run)", "a.Invoke()"], "locked": lambda: ["lock b (fun () -> b.Go())"], "finally": lambda: ["try b.Go() finally b.Done <- true"]})

    def waits(self):
        lock = self.lock = self.static("obj()")
        def with_(first, wait, tell, **more): name = self.static(first, **more); return [wait.replace("{}", name)], [tell.replace("{}", name)]
        def join(): name = self.static("null", "Thread", True); self.joined = name; return [f"while isNull (Volatile.Read(&{name})) do ()", f"{name}.Join()"], []
        return self.choose("wait", {"lock": lambda: (["let mutable go = true", f"while go do lock {lock} (fun () -> b.Done) |> fun d -> go <- not d"], []), "volatile": lambda: (["while not (Volatile.Read(&b.Done)) do ()"], []), "event": lambda: with_("new ManualResetEventSlim(false)", "{}.Wait()", "{}.Set()"),
            "auto": lambda: with_("new AutoResetEvent(false)", "{}.WaitOne() |> ignore", "{}.Set() |> ignore"), "semaphore": lambda: with_("new SemaphoreSlim(0)", "{}.Wait()", "{}.Release() |> ignore"), "queue": lambda: with_("new BlockingCollection<int>()", "{}.Take() |> ignore", "{}.Add 1"),
            "source": lambda: with_("TaskCompletionSource<int>()", "{}.Task.Wait()", "{}.SetResult 1"), "interlocked": lambda: with_("ref 0", "while Interlocked.CompareExchange({}, 0, 0) = 0 do ()", "Interlocked.Increment {} |> ignore"), "join": join, "slept": lambda: (["Thread.Sleep 60"], []),
            "monitor": lambda: ([f"Monitor.Enter {lock}", f"while not b.Done do Monitor.Wait {lock} |> ignore", f"Monitor.Exit {lock}"], [f"Monitor.PulseAll {lock}"])})

    def make(self):
        address = self.box(); steps = []; is_plain = self.labels["box"] in ("plain", "table", "constant", "listed")
        def thread():
            text, find = self.out(); wait, tell = self.waits(); lock = self.lock; write = self.write("q", "loud")
            self.thread = ["let mutable go = true", "while go do", f"    Monitor.Enter {lock}", f"    let q: Box = {find}", "    if not (isNull q) then", *["        " + one for one in write], "        q.Done <- true", *["        " + one for one in tell], "        go <- false", f"    Monitor.Exit {lock}"]
            text = self.hidden(text); steps.extend([f"Monitor.Enter {lock}", *text, f"Monitor.Exit {lock}"] if self.pick.random() < .7 else text); steps.extend(self.hidden(wait))
        def callee():
            text, find = self.out(True); what = self.value(); is_own = self.labels["out"].startswith("own"); name = self.helper(("(q: Box) " if is_own else "") + INPUTS, ([] if is_own else [f"let q: Box = {find}"]) + self.write("q", what)); steps.extend(self.hidden(text)); steps.append(f"{name} {'(' + find + ') ' if is_own else ''}{PASS}")
        def itself(): text, find = self.out(True); steps.extend(self.hidden(text)); steps.append(f"let q: Box = {find}"); steps.extend(self.write("q", self.value()))
        def callback(): self.labels["out"] = "-"; what = self.value(); steps.append(f"{self.helper('(f: Box -> F -> unit) (b: Box) (r: F)', ['f b r'])} {self.helper('(b: Box) (g: F)', self.write('b', 'g'))} b {what}")
        def lent(): self.labels["out"] = "-"; steps.extend(self.hidden(self.write("b", self.value())))
        def before(): self.labels["out"] = "-"; self.setup.extend([f"let q = {self.plain}", *self.write("q", "loud")])
        def nobody(): text, _ = self.out(); steps.extend(self.hidden(text))
        def started(): self.labels["out"] = "-"; steps.extend([f"let v = {self.value()}", "let t = Thread(fun () ->", *["        " + one for one in self.write("b", "v")], "        ())", "t.Start()", "t.Join()"])
        def late(): self.labels["out"] = "-"; steps.extend(["let t = Thread(fun () ->", "        while not (Volatile.Read(&b.Done)) do ()", *["        " + one for one in self.read()], "        ())", "t.Start()", *self.write("b", self.value()), "Volatile.Write(&b.Done, true)", "t.Join()"])
        def thrown(): self.labels["out"] = "-"; what = self.value(); steps.append(f"try {self.helper('(b: Box) ' + INPUTS, ['if k > 0 then', *['    ' + one for one in self.write('b', what)], '    raise (InvalidOperationException())'])} b {PASS} with _ -> ()")
        def thrown_new():
            self.labels["out"] = "-"; what = self.value(); name = self.helper("(h: Holder) " + INPUTS, ["let b = Box()", "h.In <- b", "if k > 0 then", *["    " + one for one in self.write("b", what)], "    raise (InvalidOperationException())"]); steps.extend(["let y = Holder()", f"try {name} y {PASS} with _ -> ()", f"{self.helper('(h: Holder)', ['h.In.Go()'])} y"])
        def carried(): self.labels["out"] = "-"; what = self.value(); steps.append(f"try {self.helper(INPUTS, [f'raise (Carry({what}, null))'])} {PASS} with Carry(f, _) -> b.Run <- f")
        ways = {"before": before} if is_plain else {"nobody": nobody} if self.labels["box"] == "handed" else {"thread": thread, "callee": callee, "itself": itself, "callback": callback, "lent": lent, "nobody": nobody, "started": started, "late": late, "thrown": thrown, "thrown_new": thrown_new, "carried": carried}
        self.choose("who", ways)
        if self.labels["who"] != "late": steps.extend(self.hidden(self.read()))
        lines = [f"let b: Box = {address}", *steps]; depth = self.pick.choice([0, 0, 1, 2]) if not self.inputs else 1
        for at in range(depth):
            more, given = (" ".join(self.inputs + [INPUTS]), " ".join(self.given + [PASS])) if at == 0 and self.inputs else (INPUTS, PASS); lines = [f"{self.helper(more, lines)} {given}"]
        self.labels["deep"] = str(depth); joined = [f"{self.joined} <- t"] if self.joined else []; thread = ["let t = Thread(fun () ->", *["        " + one for one in self.thread], "        ())", "t.Start()", *joined] if self.thread else []
        self.text = "\n".join(self.before) + f"\n// holds: uses nothing\nlet f_{self.at} {INPUTS} : unit =\n" + "\n".join("    " + one for one in lines) + f"\nlet begin_{self.at} (loud: F) : unit =\n" + "\n".join("    " + one for one in self.setup + thread + ["()"]) + "\n"

    def word(self): return " ".join(f"{one}:{self.labels[one]}" for one in ("box", "who", "out", "how", "value", "wait", "read", "deep") if one in self.labels)


def main():
    holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 100
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed); wanted = set(re.split(r"[:\s]+", " ".join(sys.argv[4:]))) - {""}
    root = os.path.dirname(os.path.realpath(shutil.which("dotnet"))); sdk = sorted(glob.glob(root + "/sdk/*/FSharp"))[-1]; refs = ["-r:" + one for one in glob.glob(root + "/packs/Microsoft.NETCore.App.Ref/*/ref/net10.0/*.dll")]
    with tempfile.TemporaryDirectory(prefix="holds-fs-others-") as folder:
        scenes = [Scene(at, pick, wanted) for at in range(count)]; os.makedirs(folder + "/ask"); os.makedirs(folder + "/run"); shown = False
        for _ in range(6):
            code = HEAD + "".join(one.text for one in scenes); open(folder + "/ask/a.fs", "w").write(code + "[<EntryPoint>]\nlet main _ = 0\n")
            start = """let mutable hits = 0
[<EntryPoint>]
let main _ =
    let loud: F = fun () -> hits <- hits + 1
    let o = Box()
    o.Run <- loud
    let one name (f: unit -> unit) =
        hits <- 0
        let mutable broke = ""
        let t = Thread((fun () -> try f () with e -> Volatile.Write(&hits, -1)), 16000000)
        t.IsBackground <- true
        t.Start()
        let ended = t.Join 8000
        Console.WriteLine(sprintf "%s %s" name (if hits < 0 then "breaks" elif hits > 0 then "loud" elif ended then "quiet" else "hangs"))
""".replace('        let mutable broke = ""\n', "") + "".join(f'    one "{one.at}" (fun () -> begin_{one.at} loud; f_{one.at} loud o [ loud ] 1)\n' for one in scenes) + "    exit 0\n"
            open(folder + "/run/a.fs", "w").write(code + start)
            done = subprocess.run(["dotnet", sdk + "/fsc.dll", "--nologo", "--noframework", "--optimize-", "--tailcalls-", "--warn:0", "--maxerrors:2000", "--target:exe", f"--out:{folder}/run/a.dll", f"-r:{sdk}/FSharp.Core.dll", *refs, folder + "/run/a.fs"], capture_output=True, text=True)
            if not done.returncode: break
            whose, at = {}, HEAD.count("\n") + 1
            for one in scenes:
                for line in range(one.text.count("\n")): whose[at + line] = one
                at += one.text.count("\n")
            said = done.stdout + done.stderr; bad = {whose[int(line)].at for line in re.findall(r"a\.fs\((\d+),\d+\): error", said) if int(line) in whose}
            if not bad: sys.exit(said[:2000])
            if not shown: shown = True; first = next(one for one in scenes if one.at in bad); print(f"{len(bad)} don't compile, such as {first.word()}\n" + said[:900] + "\n" + first.text)
            scenes = [one for one in scenes if one.at not in bad]
        open(folder + "/run/a.runtimeconfig.json", "w").write('{"runtimeOptions": {"tfm": "net10.0", "framework": {"name": "Microsoft.NETCore.App", "version": "10.0.0"}}}'); shutil.copy(sdk + "/FSharp.Core.dll", folder + "/run")
        ran = dict(line.split(" ", 1) for line in subprocess.run(["dotnet", "exec", folder + "/run/a.dll"], capture_output=True, text=True).stdout.splitlines())
        said = subprocess.run([holds, "check", "--json", folder + "/ask/a.fs"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"}); answers = {}
        for one in map(json.loads, said.stdout.splitlines()):
            if one.get("function"): answers[one["function"].split(".")[-1]] = one
        tally, wrong, lost = collections.Counter(), [], []
        for one in scenes:
            answer, what = answers.get(f"f_{one.at}"), ran.get(str(one.at), "never ran")
            if answer is None: wrong.append((one, "no answer " + said.stdout[:300] + said.stderr[:300])); continue
            is_open = bool(answer["open"]) or "prints" in answer["needs"]; tally[f"{what if what in ('loud', 'quiet') else 'breaks'}, {'open' if is_open else 'known'}"] += 1
            if what == "loud" and not is_open: wrong.append((one, f"kept with {answer['needs']}"))
            if what == "quiet" and is_open: lost.append(f"{one.word()}: {answer['open']}")
            if what not in ("loud", "quiet") and os.environ.get("SHOW"): print(what, one.word(), "\n" + one.text)
        for one, why in wrong[:int(os.environ.get("MOST", 3))]: print(f"WRONG: f_{one.at} {why}, but LOUD ran: {one.word()}\n{one.text}")
        for one, _ in wrong: print("wrong with", one.word())
        if os.environ.get("LOST"): print("\n".join(f"open, and nothing loud ran: {one}" for one in lost))
        print(f"seed {seed}: {len(scenes)} functions, {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items())))
        sys.exit(bool(wrong))


if __name__ == "__main__": main()
