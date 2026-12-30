"""Like ../judge/judge.py, but for every language. usage: judge.py "COMMAND" EXAMPLES_FOLDER
Does a program find what is known about the examples?
For each project it runs: COMMAND check PROJECT/<every source file under src>   and reads one JSON object per line (see BRIEF.md).
WRONG: a need that is missing from a function said to be complete, "ok" or "kept" where it isn't, "mistake" or "broken" where there is none.
Not wrong, but counted: open, unsure, and a need too many. Exit number: 0 nothing wrong, 1 something is, 2 no usable output."""
import collections, glob, json, os, shlex, subprocess, sys, time

command, root = shlex.split(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else os.path.dirname(os.path.abspath(__file__)) + "/../examples"
count, wrong = collections.Counter(), []
for expected in sorted(glob.glob(root + "/*/expected.jsonl")):
    project = os.path.dirname(os.path.abspath(expected)); files = sorted(one for one in glob.glob(project + "/src/**/*", recursive=True) if one.endswith((".rs", ".c", ".java", ".fs", ".cs", ".toy"))); begun = time.monotonic()
    ran = subprocess.run([*command, "check", *files], capture_output=True, text=True); took = time.monotonic() - begun
    try: said = {(os.path.relpath(os.path.join(project, one["file"]), project), one["function"]): one for one in map(json.loads, filter(str.strip, ran.stdout.splitlines()))}
    except (ValueError, KeyError) as why: print(f"{project}: can't be read ({why}): {(ran.stdout + ran.stderr)[-300:]}"); sys.exit(2)
    for want in map(json.loads, open(expected)):
        name = f"{os.path.basename(project)} {want['file']} {want['function']}"; got = said.get((want["file"], want["function"]))
        if not got: count["not listed"] += 1; continue
        if "needs" in want:
            has, should = set(got["needs"]), set(want["needs"])
            if should - has and not got["open"]: wrong.append(f"{name}: says it needs {sorted(has) or 'nothing'}, and it also needs {sorted(should - has)}")
            if want["open"] and not got["open"]: wrong.append(f"{name}: says that this is all, and nobody can know that")
            count["needs right"] += has == should and bool(got["open"]) == want["open"]; count["a need too many"] += bool(has - should); count["open without a reason"] += bool(got["open"]) and not want["open"]
        if "promise" in want:
            p = got.get("promise")
            if p in ("kept", "broken") and p != want["promise"]: wrong.append(f"{name}: its promise is {want['promise']}, not {p}")
            count["promises right"] += p == want["promise"]
        if "types" in want:
            verdicts = [one["verdict"] for one in got.get("types", [])]
            v = "mistake" if "mistake" in verdicts else "unsure" if "unsure" in verdicts or not verdicts else "ok"
            if v != "unsure" and v != want["types"]: wrong.append(f"{name}: types are {want['types']}, not {v}")
            count["types right"] += v == want["types"]; count["types unsure"] += v == "unsure"
    print(f"{os.path.basename(project)}: {len(said)} functions in {took * 1000:.0f} ms")
print("\n".join("WRONG " + one for one in wrong)); print(f"{len(wrong)} WRONG. " + ", ".join(f"{n} {what}" for what, n in count.items() if n)); sys.exit(1 if wrong else 0)
