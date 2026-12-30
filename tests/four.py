"""The same functions in several languages, with the truth in truth.jsonl. usage: four.py HOLDS FOLDER [why]
Prints what's wrong, and for each kind of question how many are decided. With `why`: each question that isn't, with the reason."""
import collections, glob, json, os, re, subprocess, sys

holds, root = sys.argv[1:3]
text = "".join(open(one).read() for one in glob.glob(root + "/src/**/*", recursive=True) if os.path.isfile(one)).split("holds: gives")
files = sorted(one for one in glob.glob(root + "/src/**/*", recursive=True) if os.path.isfile(one))
ran = subprocess.run([holds, "check", *files], capture_output=True, text=True)
said = {}
for one in map(json.loads, ran.stdout.splitlines()):
    if one.get("function"): said[one["function"].split("::")[-1].split(".")[-1]] = one
    elif "error" in one: print("ERROR", one)
count, wrong, whys = collections.Counter(), [], []
def see(name, kind, got, want, why):
    if got in ("ok", "mistake", "kept", "broken"):
        if got != want: wrong.append(f"{name}: {kind} is {want}, not {got}")
        count[kind + " decided"] += 1
    else:
        count[kind + " undecided"] += 1; whys.append(f"{name}: {kind} ({want}): {why}")
for want in map(json.loads, open(root + "/truth.jsonl")):
    name = want["function"]; got = said.get(name)
    if not got: count["not listed"] += 1; continue
    if "gives" in want:
        types = got.get("types", [])
        one = next((one for one in types if one["what"].startswith("gives")), {})
        see(name, "gives", one.get("verdict"), want["gives"], one.get("why"))
        # What the text no longer names can't be asked
        own = next((one for one in text if re.search(rf"\b{name}\b", one)), "")
        for called, truth in want["calls"].items():
            if not re.search(rf"\b{called}\b", own): continue
            all = [one for one in types if one["what"].startswith("calls ") and one["what"].split()[-1].split("::")[-1].split(".")[-1] == called]
            verdicts = [one["verdict"] for one in all]
            verdict = "mistake" if "mistake" in verdicts else "unsure" if "unsure" in verdicts or not verdicts else "ok"
            see(name, "calls", verdict, truth, next((one.get("why") for one in all if one["verdict"] == "unsure"), "nobody said anything"))
    if "needs" in want:
        missing = set(want["needs"]) - set(got.get("needs", []))
        if missing and not got.get("open"): wrong.append(f"{name}: needs {sorted(missing)} too")
        count["needs " + ("open" if got.get("open") else "right" if set(got.get("needs", [])) == set(want["needs"]) else "too many")] += 1
        if got.get("open"): whys.append(f"{name}: open: {got['open']}")
        if "promise" in want: see(name, "promise", got.get("promise"), want["promise"], got.get("open"))
for one in [f"WRONG {one}" for one in wrong] + ([f"- {one}" for one in whys] if len(sys.argv) > 3 else []): print(one)
print(f"{len(wrong)} WRONG. " + ", ".join(f"{what} {n}" for what, n in sorted(count.items())))
