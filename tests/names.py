"""usage: names.py HOLDS FILE...   Prints every answer that's wrong by the name of its function: see `is_right` in whole.rs and the files in handed.
`unsure` and `open` are never wrong here, except for what somebody has to be told. So this also fits the versions of Rust that decide less."""
import json, subprocess, sys

ran = subprocess.run([sys.argv[1], "check", *sys.argv[2:]], capture_output=True, text=True); count = {"right": 0, "undecided": 0, "WRONG": 0}
for line in ran.stdout.splitlines():
    one = json.loads(line); kind, _, rest = (one.get("function") or one.get("name") or "").split("::")[-1].lower().partition("_")
    said = {each["verdict"] for each in one.get("types", []) + [one] if "verdict" in each}; needs, is_open, promise = one.get("needs"), one.get("open"), one.get("promise")
    # what's right, and what isn't wrong
    truth = {"m": ("mistake" in said, "unsure" in said), "r": (said == {"ok"}, "unsure" in said and "mistake" not in said), "w": (said & {"mistake", "unsure"},) * 2, "q": ("mistake" not in said,) * 2, "n": (not said,) * 2,
             "k": (not needs and not is_open, is_open), "c": (needs == ["clock"] and not is_open, is_open), "o": (is_open,) * 2, "x": (promise == "broken", promise == "open"), "y": (promise == "kept", promise == "open")}.get(kind)
    if rest and truth: result = "right" if truth[0] else "undecided" if truth[1] else "WRONG"; count[result] += 1; result == "right" or print(result, line)
    elif "error" in one and "verdict" not in one: print("an error:", line)
print(", ".join(f"{many} {what}" for what, many in count.items())); sys.exit(count["WRONG"] > 0)
