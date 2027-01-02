"""ten.py OLD NEW [NAME..]: asks both programs the same about each everyday project (projects.py): the whole project with --all, as people read it, and one file; the first time, again, after each edit, and two days later, each program with a cache of its own. Then the same edits through `serve`.
Every line and every exit number has to be the same. Ends with 1 if something differs. Cargo and the compiler really build each of these, without a network."""
import concurrent.futures as cf, json, os, shutil, subprocess, sys, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__)); sys.dont_write_bytecode = True; sys.path.insert(0, HERE)
from projects import ALL
old, new, *names = sys.argv[1:]; old, new = os.path.realpath(old), os.path.realpath(new); assert os.access(old, os.X_OK) and os.access(new, os.X_OK)
WORK = tempfile.mkdtemp(prefix="ten-", dir=os.environ.get("TMPDIR"))
def write(at, files):
    for f, text in files.items():
        p = os.path.normpath(f"{at}/{f}"); os.makedirs(os.path.dirname(p), exist_ok=True)
        if text is None: os.unlink(p)
        else: open(p, "w").write(text)
def two_days_later(cache):
    """what nobody has used for a day goes, and so does cargo's own folder if it has grown too much (`Kept::tidy` and `clear_target` in plan.rs). Only what has no mark of its time in a `.key` gets older here, or everything would be compiled again anyway"""
    for kept in [f"{cache}/{one}" for one in os.listdir(cache) if one.startswith("rust-")]:
        for part in ("ir", "inc", "copy"):
            for f in os.listdir(f"{kept}/{part}") if os.path.isdir(f"{kept}/{part}") else []:
                if os.path.isdir(f"{kept}/{part}/{f}") or f.endswith((".key", ".about", ".cfg", ".origins", ".asks")): os.utime(f"{kept}/{part}/{f}", (time.time() - 2 * 86400,) * 2)
        if os.path.isdir(f"{kept}/target"):
            with open(f"{kept}/target/much", "wb") as big: big.truncate(900 << 20)
            open(f"{kept}/target-size", "w").write("1000")
def one(name):
    said, bad, lines, knows = [], 0, 0, False; files, edits = ALL[name]; at = f"{WORK}/{name}/p"; shutil.rmtree(f"{WORK}/{name}", ignore_errors=True); write(at, files)
    done = subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=at, capture_output=True, text=True)
    if done.returncode: return name, 1, 0, [f"{name}: NO LOCKFILE {done.stderr[-300:]}"]
    main = next(f for f in ("src/lib.rs", "store/src/lib.rs") if f in files); asks = (["--all", "--json", "."], ["--text", "."], ["--json", main])
    envs = {p: {**os.environ, "HOLDS_CACHE": f"{WORK}/{name}/cache-{i}", "CARGO_NET_OFFLINE": "true"} for i, p in enumerate((old, new))}
    def ask(p, words): r = subprocess.run(["nice", "-n", "19", p, "check", *words], cwd=at, env=envs[p], capture_output=True, text=True, timeout=300); return r.returncode, sorted(r.stdout.split("\n")), r.stderr
    for step, change in [("first", {}), ("again", {})] + edits:
        write(at, change)
        for words in asks:
            a, b = ask(old, words), ask(new, words); lines += len(a[1])
            knows |= any('"kept"' in l or '"ok"' in l for l in a[1])
            if a[:2] != b[:2]:
                bad += 1; said.append(f"{name}, {step}, {' '.join(words)}: exit {a[0]} and {b[0]}"); gone = [l for l in a[1] if l not in b[1]]; more = [l for l in b[1] if l not in a[1]]
                said += [f"   - {l[:230]}" for l in gone[:3]] + [f"   + {l[:230]}" for l in more[:3]]
    if not knows: bad += 1; said.append(f"{name}: the old program doesn't know anything for sure here, so nobody would notice if that got lost")
    for p in (old, new): two_days_later(envs[p]["HOLDS_CACHE"])
    for words in (["--json", main], asks[0], asks[1]):
        a, b = ask(old, words), ask(new, words); lines += len(a[1])
        if a[:2] != b[:2]: bad += 1; said.append(f"{name}, two days later, {' '.join(words)}: exit {a[0]} and {b[0]}"); said += [f"   - {l[:230]}" for l in a[1] if l not in b[1]][:3] + [f"   + {l[:230]}" for l in b[1] if l not in a[1]][:3]
    # The same through serve, from the beginning again
    def serve(p):
        write(at, files); c = subprocess.Popen(["nice", "-n", "19", p, "serve", at], env=envs[p], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True); got = []
        def part():
            all = []
            for l in c.stdout:
                if l.strip() == '{"done": true}': break
                all.append(l.strip())
            got.append(sorted(all))
        part()
        for _, change in edits:
            write(at, change)
            for f in change: c.stdin.write(os.path.normpath(f"{at}/{f}") + "\n"); c.stdin.flush(); part()
        c.stdin.close(); c.wait(60); return got
    a, b = serve(old), serve(new); lines += sum(map(len, a))
    if a != b:
        at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), -1); bad += 1; said.append(f"{name}, serve, answer {at} of {len(a)}"); said += [f"   - {l[:230]}" for l in a[at] if l not in b[at]][:3] + [f"   + {l[:230]}" for l in b[at] if l not in a[at]][:3]
    shutil.rmtree(f"{WORK}/{name}"); return name, bad, lines, said
with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "4"))) as pool: got = list(pool.map(one, names or ALL))
for name, bad, lines, said in got: print(f"{name:10} {'the same' if not bad else str(bad) + ' DIFFER'}, {lines} lines"); [print("  " + s) for s in said]
shutil.rmtree(WORK, ignore_errors=True); bad = sum(g[1] for g in got); print(f"ten: {'FINE' if not bad else 'FOUND'}: {len(got)} projects, {sum(g[2] for g in got)} lines compared, {bad} answers differ"); sys.exit(1 if bad else 0)
