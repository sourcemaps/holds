"""Does `serve` still know the truth after many changes? Random edits in a copy of a project, and after each one everything that it has said so far
has to be what a new `check` with nothing saved says.   usage: serve.py COMMAND PROJECT [steps, 25] [seed]"""
import glob, json, os, random, shutil, subprocess, sys, moment
command, project, steps = sys.argv[1], os.path.abspath(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 25
seed = int(sys.argv[4]) if len(sys.argv) > 4 else random.randrange(10**6); pick = random.Random(seed); n = [0]
new = lambda text: lambda s: s.rstrip("\n") + "\n" + text.replace("NEW", f"new{n[0]}") + "\n"
def without(s):  # one line less: often that's a whole function
    lines = s.split("\n"); del lines[pick.randrange(len(lines))]; return "\n".join(lines)
def twice(s): lines = s.split("\n"); one = pick.randrange(len(lines)); return "\n".join(lines[:one] + [lines[one]] + lines[one:])
def number(s):
    at = [i for i, c in enumerate(s) if c.isdigit()]
    if not at: return s
    i = pick.choice(at); return s[:i] + str(pick.randrange(10)) + s[i + 1:]
edits = [new("pub fn NEW() -> bool { std::fs::read(\"a\").is_ok() }"), new("// holds: gives 1..=9\npub fn NEW(n: u8) -> u8 { n % 9 + 1 }"), new("pub fn NEW(n: u8 /* holds: 1..=9 */) -> u8 { n }\npub fn NEWcalls(n: u8) -> u8 { NEW(n) }"),
         new("pub fn NEW(n: u8) -> u8 { debug_assert!(std::path::Path::new(\"a\").exists()); n }"), new("// holds: gives Some(1..=9) | None\npub fn NEW(n: u8) -> Option<u8> { (n > 0 && n < 10).then_some(n) }"),
         new("// holds: gives NONE\npub fn NEW(n: u8) -> u8 { n }"), new("pub fn NEW( {"), new("pub fn NEW() -> u8 { \"\" }"), without, without, without, twice, number, number, number]
def read(lines, root):
    out = {}
    for line in lines:
        line = line.replace(os.path.dirname(root) + "/fresh/", "CACHE/").replace(os.path.dirname(root) + "/cache/", "CACHE/")
        one = json.loads(line)
        if one.get("done"): continue
        key = (one["file"], one["function"] or f"{one.get('line')} {one.get('error') or one.get('note')}")
        if one.pop("gone", False): out[key] = None
        else: out[key] = one
    return out
with moment.folder("serve") as top:
    root = top + "/project"; shutil.copytree(project, root, ignore=shutil.ignore_patterns("target", "expected.jsonl")); files = sorted(glob.glob(root + "/**/*.rs", recursive=True)); first = {f: open(f).read() for f in files}
    p = subprocess.Popen([command, "serve", root], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"})
    def answers():
        got = []
        for line in p.stdout:
            got.append(line)
            if '"done"' in line: return read(got, root)
        sys.exit(f"seed {seed}: serve ended with {p.wait()}")
    known, bad, broken, was_broken, last = answers(), 0, 0, False, None; good = known
    for step in range(steps):
        n[0] += 1; f = pick.choice(files); before = open(f).read()
        f, before = (last, open(last).read()) if was_broken else (f, before); last = f; after = first[f] if was_broken or pick.random() < 0.2 else pick.choice(edits)(before)
        open(f, "w").write(after); p.stdin.write(f + "\n"); p.stdin.flush()
        for key, one in answers().items():
            if one is None: known.pop(key, None)
            else: known[key] = one
        shutil.rmtree(top + "/fresh", ignore_errors=True)
        q = subprocess.Popen([command, "serve", root], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True, env={**os.environ, "HOLDS_CACHE": top + "/fresh"}); truth = read(q.communicate()[0].splitlines(), root)
        if q.returncode: sys.exit(f"seed {seed}, step {step}: a new process ends with {q.returncode}")
        was_broken = any(any(t in k[1] for t in ("doesn't compile","unclosed","expected","mismatched","unknown start","cannot find","can't find","not found","unexpected","the name")) or "failed to" in k[1] or "can't be read as Rust" in k[1] or "file not found" in k[1] for k in truth if truth[k]["function"] is None)
        if was_broken:  # then nobody may say that something is fine
            broken += 1; fine = lambda one: one and one["function"] and (not one["open"] or one.get("promise") in ("kept", "broken") or any(t["verdict"] != "unsure" for t in one.get("types", [])))
            off = [k for k, one in known.items() if fine(one) and one != good.get(k) and k[0] != os.path.relpath(f, root) and k[0].split("/")[0] not in ("examples", "tests")]; truth = good  # other parts may still be right, and then nothing has changed
        else: good = truth; off = [k for k in set(known) | set(truth) if known.get(k) != truth.get(k) and not (k[0].split("/")[0] in ("examples", "tests") and (k not in truth or "only get looked at when" in k[1]))]  # these only get looked at if somebody works on them
        if off:
            bad += 1; print(f"step {step}, {os.path.relpath(f, root)}: {len(off)} answers are off"); [print("   has  ", json.dumps(known.get(k)), "\n   truth", json.dumps(truth.get(k))) for k in off[:3]]
            if bad > 2: break
            known = truth
    p.stdin.close(); p.wait(20)
print(f"seed {seed}: {step + 1} changes, {broken} of them don't compile, {bad} WRONG"); sys.exit(bad > 0)
