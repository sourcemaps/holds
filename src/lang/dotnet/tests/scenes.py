"""scenes.py FOLDER SEED COUNT: several F# projects that share files, names, constants and friends. Each App is run with `dotnet run`, and prints
FUNCTION INPUT RESULT PRINTED for each small input, once for Debug and once for Release. Then `holds` gets asked, and compared: WRONG, FALSE, SILENT."""
import json, os, random, re, subprocess, sys
folder, seed, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
PROGRAM = os.environ["HOLDS"]
# Of these, .NET for Linux can build and run each one
ONE, WINDOWS, BOTH = "<TargetFramework>net10.0</TargetFramework>", "<TargetFramework>net10.0-windows</TargetFramework>", "<TargetFrameworks>net10.0;net10.0-windows</TargetFrameworks>"
FOR_WINDOWS = "<EnableWindowsTargeting>true</EnableWindowsTargeting><DisableTransitiveFrameworkReferenceDownloads>true</DisableTransitiveFrameworkReferenceDownloads>"
def proj(files, refs=(), more="", items="", target=ONE):
    return ('<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>' + target + FOR_WINDOWS * ("windows" in target) + '<SatelliteResourceLanguages>en</SatelliteResourceLanguages>' + more + "</PropertyGroup><ItemGroup>"
        + "".join(f'<Compile Include="{one}" />' for one in files) + "".join(f'<ProjectReference Include="{one}" />' for one in refs) + items + "</ItemGroup></Project>\n")
def scene(r):
    # Half of the scenes have projects whose builds differ. With an `inline` in there, F# can't build many of them in Release
    odd = ["RELEASE", "!DEBUG", "WINDOWS"] if r.random() < .5 else []
    files, apps = {}, []
    body = lambda: r.choice(["x + 1", "x + 50", "x * 2", 'printfn "p"; x + 2', "x - 9", "1", 'printfn "p"; 3'])
    def flagged():
        a, b = body(), body()
        return f"\n#if {r.choice(['LOUD', 'LOUD', '!LOUD', 'LOUD && !QUIET', *odd])}\n    {a}\n#else\n    {b}\n#endif\n" if r.random() < .5 else f"\n    {a}\n"
    def lim(): return r.choice(["(x: int)", "(x: int (* holds: 0..=3 *))"])
    defs = lambda: r.choice(["", "", "<DefineConstants>LOUD</DefineConstants>", "<DefineConstants>$(DefineConstants);LOUD;QUIET</DefineConstants>"] + ["<DefineConstants Condition=\"'$(Configuration)' == 'Release'\">$(DefineConstants);LOUD</DefineConstants>", "<DefineConstants Condition=\"'$(Optimize)' == 'true'\">$(DefineConstants);QUIET;LOUD</DefineConstants>"] * bool(odd))
    marks = lambda: r.choice(["// holds: uses nothing\n", ""]) + r.choice(["// holds: gives 0..=10\n", ""])
    # A file that both compile, or that lies next to them
    where = r.choice(["Shared", "Lib", "App1"]); name = f"{where}/Common.fs"
    files[name] = "module Common\n" + marks() + f"let step {lim()} : int ={flagged()}" + (r.choice(["let mutable count = 0\n", "let table = [| 1; 2; 3 |]\n", ""]))
    link = lambda own: "Common.fs" if where == own else r.choice([f"../{where}/Common.fs", f"..\\{where}\\Common.fs"])
    acc = lambda: r.choice(["", "internal ", "private ", "internal ", "public "])
    auto = lambda: r.choice(["[<AutoOpen>]\n", "[<AutoOpen>]\n", ""])
    # The library
    ns = "Pack"
    mods = []; text = f"namespace {ns}\n" + r.choice(["", '[<assembly: System.Runtime.CompilerServices.InternalsVisibleTo("App1")>]\ndo ()\n' if False else ""])
    for one in range(r.randint(1, 3)):
        a = acc(); m = r.choice(["Util", "Tools", "Pub"]) + str(one)
        text += f"{auto()}module {a}{m} =\n"
        for f in r.sample(["work", "help", "calc"], r.randint(1, 3)):
            text += "".join("    " + l + "\n" for l in marks().splitlines()) + f"    let {r.choice(['', '', 'internal ', 'private ', '' if odd else 'inline '])}{f} {lim()} : int =" + "".join(("\n    " + l if not l.startswith("#") else "\n" + l) for l in flagged().strip("\n").splitlines()) + "\n"
        mods.append((a, m))
    files["Lib/Lib.fs"] = text
    lib_common = r.random() < .5
    friend = r.choice([[], ["App1"], ["App1", "App2"], ["app1"], ["Other"]])
    way = r.choice(["item", "file"])
    items = "".join(f'<InternalsVisibleTo Include="{one}" />' for one in friend) if way == "item" else ""
    lib_files = [link("Lib")] * lib_common + ["AssemblyInfo.fs"] * (way == "file" and bool(friend)) + ["Lib.fs"]
    if way == "file" and friend:
        files["Lib/AssemblyInfo.fs"] = "namespace AssemblyInfo\nopen System.Runtime.CompilerServices\n" + "".join(f'[<assembly: InternalsVisibleTo("{one}")>]\n' for one in friend) + "do ()\n"
    files["Lib/Lib.fsproj"] = proj(lib_files, more=defs() + r.choice(["", "", "<AssemblyName>Pack.Base</AssemblyName>"]), items=items, target=r.choice([ONE, BOTH, BOTH]) if odd else ONE)
    for app in range(1, r.randint(2, 3)):
        me = f"App{app}"; own = []
        if not lib_common or r.random() < .3: own.append(link(me))
        text = f"namespace {ns}\n" if r.random() < .6 else "namespace Mine\n"
        text += f"{auto()}module {r.choice(['internal ', ''])}{r.choice(['Own', mods[0][1]])} =\n"
        for f in r.sample(["work", "help", "other"], r.randint(1, 2)):
            text += f"    let {f} {lim()} : int =" + "".join(("\n    " + l if not l.startswith("#") else "\n" + l) for l in flagged().strip("\n").splitlines()) + "\n"
        files[f"{me}/Own.fs"] = text; own.append("Own.fs")
        opens = r.sample([f"open {ns}\n", "open Mine\n" if "namespace Mine" in text else "", *[f"open {ns}.{m}\n" for a, m in mods[:2]]], r.randint(1, 3))
        if f"open {ns}\n" not in opens: opens.insert(0, f"open {ns}\n")
        calls = r.sample(["work", "help", "calc", "other", "Common.step"] + [f"{m}.work" for a, m in mods] + [f"{m}.calc" for a, m in mods], 5)
        prog = "module Program\n" + "".join(opens)
        names = []
        for at, call in enumerate(calls):
            if r.random() < .3: prog += f'#line {r.randint(1, 400)} "{r.choice(["gen.fsy", "Own.fs", "Program.fs"])}"\n'
            prog += f"//<{at}\n" + marks() + f"let use{at} (x: int (* holds: 0..=3 *)) : int = {call} {r.choice(['x', 'x', '(x + 1)', '9'])}\n//>{at}\n"
        prog += "//<main\nlet show name f =\n    for x in 0..3 do\n        let old = System.Console.Out\n        let to_ = new System.IO.StringWriter()\n        System.Console.SetOut to_\n        let got = f x\n        System.Console.SetOut old\n        System.Console.WriteLine(\"{0} {1} {2} {3}\", (name: string), (x: int), (got: int), (to_.ToString().Length > 0))\n[<EntryPoint>]\nlet main _ =\n    //calls\n    0\n"
        files[f"{me}/Program.fs"] = prog
        files[f"{me}/{me}.fsproj"] = proj(own + ["Program.fs"], ["../Lib/Lib.fsproj"], "<OutputType>Exe</OutputType>" + defs(), target=r.choice([ONE, ONE, WINDOWS]) if odd else ONE)
        apps.append(me)
    return files, apps
def write(at, files):
    for name, text in files.items():
        os.makedirs(os.path.dirname(f"{at}/{name}"), exist_ok=True); open(f"{at}/{name}", "w").write(text)
def run(at, app, how="Debug"):
    return subprocess.run(["dotnet", "run", "--project", f"{at}/{app}", "-v", "q", "-c", how], capture_output=True, text=True, cwd=at)
def errors(out): return {(os.path.relpath(a, at) if os.path.isabs(a) else a) for a in re.findall(r"^(.*?)\(\d+,\d+\): error", out, re.M)}
total = dict(right=0, wrong=0, false=0, silent=0, unsure=0, apps=0, dead=0, trouble=0)
for number in range(count):
    r = random.Random(f"{seed}-{number}"); at = f"{folder}/{seed}-{number}"
    files, apps = scene(r); write(at, files)
    truth = {}
    for app in apps:
        text = files[f"{app}/Program.fs"]; left = list(range(5))
        for _ in range(7):   # calls that can't be compiled go out, one round after the other
            now = re.sub(r"//<(\d)\n.*?//>\1\n", lambda m: m[0] if int(m[1]) in left else "", text, flags=re.S).replace("//calls", "\n    ".join(f'show "use{one}" use{one}' for one in left) or "()")
            plain = re.sub(r"^#line .*\n", "\n", now, flags=re.M); open(f"{at}/{app}/Program.fs", "w").write(plain); done = run(at, app)
            if done.returncode == 0 or not left: break
            lines = plain.split("\n"); bad = set()
            for file, line in re.findall(r"^(.*?)\((\d+),\d+\): error", done.stdout, re.M):
                if file.endswith("Program.fs"):
                    m = re.match(r"let use(\d)", lines[int(line) - 1]); bad |= {int(m[1])} if m else set()
            if not bad: break
            left = [one for one in left if one not in bad]
        open(f"{at}/{app}/Program.fs", "w").write(now)
        more = run(at, app, "Release") if done.returncode == 0 else done
        if more.returncode: total["dead"] += 1; truth[app] = None; continue
        total["apps"] += 1
        got = truth[app] = {}
        for line in (done.stdout + more.stdout).splitlines():
            m = re.fullmatch(r"(use\d) (\d) (-?\d+) (True|False)", line)
            if m: got.setdefault(m[1], []).append((int(m[3]), m[4] == "True"))
    json.dump(truth, open(f"{at}/truth.json", "w"))
    for app in apps:
        if truth[app] is None: continue
        done = subprocess.run([PROGRAM, "check", "--json", f"{at}/{app}"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": f"{folder}/cache"})
        said = {}
        for line in done.stdout.splitlines():
            one = json.loads(line)
            if one.get("function") and one["file"] == "Program.fs": said[one["function"]] = one
        if done.stderr.strip() or '"error"' in done.stdout: total["trouble"] += 1; print("TROUBLE", at, app, (done.stderr or [l for l in done.stdout.splitlines() if '"error"' in l][0])[:260])
        text = open(f"{at}/{app}/Program.fs").read().split("\n")
        for name, got in truth[app].items():
            line = next(i for i, l in enumerate(text) if l.startswith(f"let {name} "))
            above = []; k = line - 1
            while text[k].startswith("// holds"): above.append(text[k]); k -= 1
            def say(kind, what): total[kind] += 1; print(kind.upper(), at, app, name, what) if kind in ("wrong", "false", "silent") else None
            one = said.get(name)
            if one is None:
                if above: say("silent", "no answer")
                continue
            prints = any(p for _, p in got); fits = all(0 <= v <= 10 for v, _ in got)
            sure = one["open"] is None
            if prints and sure and "prints" not in one["needs"]: say("wrong", f"needs {one['needs']}")
            elif not prints and "prints" in one["needs"]: say("false", "prints")
            else: say("right" if sure else "unsure", "")
            for each in one.get("types", []):
                if each["what"].startswith("gives"):
                    v = each["verdict"]
                    if v == "ok" and not fits: say("wrong", "gives")
                    elif v == "mistake" and fits: say("false", "gives")
                    else: say("unsure" if v == "unsure" else "right", "")
            if any("gives" in l for l in above) and not any(e["what"].startswith("gives") for e in one.get("types", [])): say("silent", "gives")
print(total)
