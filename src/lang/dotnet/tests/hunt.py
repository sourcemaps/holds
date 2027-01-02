"""Runs small functions with the real .NET, and then asks the program about them. usage: hunt.py "COMMAND" FILE.fs or FOLDER...   (needs `dotnet` on the PATH)
A file has any code, and above each function to ask about a line `//@ 0..9` (its only input is an `int`, and these are all of its values), or `//@` (its
input is `()`). It gives an `int`. Behind that, `needs clock files` names what it needs besides printing, `any` says that not each run gives the same.
`naive 1..6` is what somebody would expect who doesn't look closely: that gets asked as well.
All of it runs several times, and as if on machines with other numbers of processors, and in other time zones. Whatever gives something else then can't be `kept`.
Nobody writes down what's right: that comes from the runs. Each function gets the promise `uses nothing`, and a line about what it gives: once the right one, and
once one that's wrong by the smallest bit.
In a folder there's one `.fsproj`, and those that it leans on lie in folders inside of it. Each file begins with `module NAME`, and no two functions to ask
about have the same name."""
import collections, glob, json, os, re, shlex, shutil, subprocess, sys, tempfile
command, files = shlex.split(sys.argv[1]), sys.argv[2:]
command[0] = os.path.abspath(command[0])
root = os.path.dirname(os.path.realpath(shutil.which("dotnet")))
sdk = sorted(glob.glob(root + "/sdk/*/FSharp"))[-1]
refs = glob.glob(root + "/packs/Microsoft.NETCore.App.Ref/*/ref/net10.0/*.dll")
MAIN = '''module Main
open System
open System.IO
let ask (name: string) (all: int list) (f: int -> int) =
    for x in all do
        let out = new StringWriter()
        let o, e = Console.Out, Console.Error
        Console.SetOut out; Console.SetError out
        let said =
            try Some(f x) with _ -> None
        GC.Collect(); GC.WaitForPendingFinalizers()
        Threading.Thread.Sleep 0
        Console.SetOut o; Console.SetError e
        o.WriteLine $"""{name} {x} {(match said with Some one -> string one | None -> "-")} {(if out.ToString() = "" then 0 else 1)}"""
[<EntryPoint>]
let main _ =
'''
count, wrong, alarms, unsure = collections.Counter(), [], [], []


def run(args, **more):
    return subprocess.run(args, capture_output=True, text=True, **more)


def compile(out, files, others=[]):
    built = run(["dotnet", sdk + "/fsc.dll", "--nologo", "--noframework", "--optimize-", "--tailcalls-", "--warn:0", "--target:" + ("exe" if out.endswith("Main.dll") else "library"), f"--out:{out}", f"-r:{sdk}/FSharp.Core.dll", *[f"-r:{one}" for one in refs + others], *files])
    if built.returncode:
        sys.exit(f"{files[0]} doesn't compile:\n{(built.stdout + built.stderr)[:3000]}")


def project(file, top):
    """The files of a project, and the libraries of those that it leans on."""
    here, text, others = os.path.dirname(file), open(file).read(), []
    files = [os.path.join(here, one) for one in re.findall(r'<Compile Include="(.*?)"', text)]
    for one in re.findall(r'<ProjectReference Include="(.*?)"', text):
        one = os.path.normpath(os.path.join(here, one.replace("\\", "/")))
        out = f"{top}/{os.path.basename(one)[:-7]}.dll"
        inner, more = project(one, top)
        if not os.path.exists(out): compile(out, inner, more)
        others += [one for one in more + [out] if one not in others]
    return files, others


LINE = r"^//@(.*)\n(?:\[<.*>\]\n)*let (?:rec |inline )*(\w+) (.*)"


def check(file):
    top = tempfile.mkdtemp(prefix="holds-hunt-")
    is_folder, first = os.path.isdir(file), top + "/first"
    if is_folder:
        shutil.copytree(file, first)
        files, others = project(glob.glob(first + "/*.fsproj")[0], top)
    else:
        os.mkdir(first)
        files, others = [shutil.copy(file, first + "/A.fs")], []
    asked, calls = [], []
    for one in glob.glob(first + "/**/*.fs", recursive=True):
        text = open(one).read()
        for what, name, more in re.findall(LINE, text, re.M):
            asked.append((what, name, more))
            range_, whole = re.search(r"(-?\d+)\.\.(-?\d+)", what), re.search(r"^module ([\w.]+)", text, re.M)[1] + "." + name
            calls.append(f'    ask "{name}" [{range_[1]}..{range_[2]}] {whole}' if range_ else f'    ask "{name}" [0; 1] (fun _ -> {whole} ())')
    open(top + "/Main.fs", "w").write(MAIN + "\n".join(calls) + "\n    0\n")
    compile(top + "/Main.dll", files + [top + "/Main.fs"], others)
    shutil.copy(sdk + "/FSharp.Core.dll", top)
    json.dump({"runtimeOptions": {"tfm": "net10.0", "framework": {"name": "Microsoft.NETCore.App", "version": "10.0.0"}}}, open(top + "/Main.runtimeconfig.json", "w"))
    # Each time as if it was another machine: a collection can have as many parts as there are processors, and it's another hour there, and mostly another day
    others = [{"DOTNET_PROCESSOR_COUNT": "2", "TZ": "America/New_York"}, {"DOTNET_PROCESSOR_COUNT": "64", "TZ": "Pacific/Kiritimati"}]
    runs = [run(["dotnet", "exec", top + "/Main.dll"], timeout=100, env=dict(os.environ, **more)) for more in [{}, *others]]
    ran, lines = runs[0], [one.stdout.splitlines() for one in runs]
    varies = {one.split()[0] for all_ in lines[1:] for one in set(all_) ^ set(lines[0])}
    gives, prints = collections.defaultdict(list), collections.defaultdict(int)
    for line in lines[0]:
        name, x, said, has = line.split()
        gives[name] += [] if said == "-" else [int(said)]
        prints[name] |= int(has)
    if ran.returncode or not all(name in prints for _, name, _ in asked):
        sys.exit(f"{file} breaks down: {ran.stdout[-300:]}{ran.stderr[-2000:]}")
    for way in ["right", "wrong", "naive"][:3 if any(" naive " in one[0] for one in asked) else 2]:
        is_right = way == "right"
        def lines(one):
            what, name, range_ = one[1], one[2], re.search(r"(-?\d+)\.\.(-?\d+)", one[1])
            all_ = gives[name]
            has = ["// holds: uses nothing"] if is_right else []
            if range_: has.append(f"// holds: {re.match(r'[(](\w+)', one[3])[1]} is {range_[1]}..={range_[2]}")
            if way == "naive":
                if " naive " in what: has.append("// holds: gives " + what.split(" naive ")[1].split()[0].replace("..", "..="))
            elif all_:
                low, high = min(all_), max(all_)
                if is_right: has.append(f"// holds: gives {low}..={high}")
                elif low < high: has.append(f"// holds: gives {low}..={high - 1}")
                else: has.append(f"// holds: gives {high + 1}..={high + 1}")
            return "\n".join(has + [one[0].split("\n", 1)[1]])
        path = f"{top}/{way}"
        shutil.copytree(first, path)
        for one in glob.glob(path + "/**/*.fs", recursive=True):
            again = re.sub(LINE, lines, open(one).read(), flags=re.M)
            open(one, "w").write(again)
        if not is_folder: path = shutil.move(path + "/A.fs", path + ".fs")
        ran = run([*command, "check", path], env={**os.environ, "HOLDS_CACHE": os.environ.get("HOLDS_CACHE") or top + "/cache"})
        said = {}
        for line in ran.stdout.splitlines():
            one = json.loads(line)
            if one.get("error") and not one.get("function"): alarms.append(f"{file}: {line}")
            if one.get("function"): said[one["function"].split(".")[-1]] = one
        if ran.returncode not in (0, 1, 2): alarms.append(f"{file}: exit {ran.returncode} {ran.stderr[-300:]}")
        for what, name, _ in asked:
            one, where = said.get(name), f"{os.path.basename(file)} {name}"
            if not one:
                wrong.append(f"{where}: silence")
                continue
            is_any = " any" in what  # and a `?` behind it only says that nobody here can tell
            if is_right:
                promise, needs = one.get("promise"), set(one["needs"])
                count[f"promise {promise}"] += 1
                want = set((what.split("needs ")[1].split(" naive ")[0].replace(" any", "").replace("?", "").split() if "needs " in what else []) + (["prints"] if prints[name] else []))
                if name in varies and not is_any: wrong.append(f"{where}: not each run gives the same, and it has no `any`")
                if promise == "kept" and (want or name in varies) or not one["open"] and want - needs: wrong.append(f"{where}: needs {want}, and it says {promise}, {needs}")
                if is_any and name not in varies: count["`any`, and three runs gave the same"] += 1; unsure.append(f"{where}: three runs gave the same")
                if promise == "broken" and not want: alarms.append(f"{where}: needs nothing, and it says {promise}, {needs}")
                if needs - want: count["needs too much"] += 1; unsure.append(f"{where}: needs {needs - want} too much")
                if promise == "open": unsure.append(f"{where}: open: {one['open'] or one.get('why')}")
            for t in one.get("types") or []:
                if not t["what"].startswith("gives"): continue
                verdict = t["verdict"]
                if way == "naive":
                    low, high = map(int, what.split(" naive ")[1].split()[0].split(".."))
                    is_so = all(low <= one <= high for one in gives[name])
                    count[f"naive line, {'right' if is_so else 'wrong'}: {verdict}"] += 1
                    if verdict == "ok" and not is_so: wrong.append(f"{where}: {t['what']} is ok, and it gave {sorted(set(gives[name]))[:9]}")
                    continue
                count[f"{way} line: {verdict}"] += 1
                if verdict == "unsure": unsure.append(f"{where}: {t['what']}: {t.get('why')}")
                if verdict == "ok" and not is_right: wrong.append(f"{where}: {t['what']} is ok, and it gave {sorted(set(gives[name]))[:9]}")
                if verdict == "mistake" and is_right and not is_any: alarms.append(f"{where}: {t['what']} is a mistake: {t.get('at')}")
            if gives[name] and (way != "naive" or " naive " in what) and not any(t["what"].startswith("gives") for t in one.get("types") or []): wrong.append(f"{where}: silence about what it gives")
    shutil.rmtree(top)


for file in files: check(file)
for name, all_ in [("WRONG", wrong), ("ALARM", alarms)] + ([("unsure", unsure)] if os.environ.get("WHY") else []):
    for one in all_: print(name, one[:400])
print(f"{len(wrong)} WRONG, {len(alarms)} false alarms. " + ", ".join(f"{k} {n}" for k, n in sorted(count.items())))
