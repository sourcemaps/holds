#!/usr/bin/env python3
"""orders.py "PROGRAM check" SEED COUNT FILE.. : puts what stands at the top of an F# file into another order, as far as it still compiles, and compares
all answers. What's said about a function may not depend on what else stands in the file, or where. Exit 1 if it does."""
import json, os, random, re, subprocess, sys, tempfile

program, seed, count, files = sys.argv[1].split(), int(sys.argv[2]), int(sys.argv[3]), sys.argv[4:]
random.seed(seed)

def blocks(text):
    """The head (up to the last `open` at the beginning), and everything after it: a comment belongs to what stands below it, an `and` to what stands above."""
    lines = text.split("\n")
    head = 0
    while head < len(lines) and re.match(r"(module|namespace|open|//|#nowarn|\s*$)", lines[head]) and not lines[head].startswith(("// holds:", "//@")):
        head += 1
    found, now, is_begun = [], [], False
    for line in lines[head:]:
        begins = re.match(r"(let|type|module|exception|and|//|\[<|#if|open|do)\b|//|\[<|#", line)
        if begins and is_begun and not line.startswith("and "):
            found.append(now); now = []; is_begun = False
        now.append(line)
        is_begun |= bool(re.match(r"(let|type|module|exception|and|open|do)\b", line))
    return lines[:head], found + [now]

def names(block):
    """What a block gives to others."""
    return {word.strip("`") for line in block for word in re.findall(r"^(?:let|type|module|exception|and)\s+(?:rec |inline |private |internal |mutable |public )*(?:\(\|)?((?:``[^`]+``|[\w']+))", line)} | {
        # the cases of a union and the fields of a record belong to it
        word for line in block if block and re.match(r"(?:\[<.*>\]\s*)?(type|and|exception)\b", next((one for one in block if re.match(r"type|and|exception", one)), "")) for word in re.findall(r"[A-Z][\w']*", line)}

def shuffled(all):
    """Each block after those that it needs."""
    gives = [names(one) for one in all]
    words = [set(re.findall(r"[\w']+", "\n".join(one))) for one in all]
    needs = [{at for at in range(here) if gives[at] & words[here]} for here in range(len(all))]
    # the same name twice: whoever comes later means the later one
    for here in range(len(all)):
        needs[here] |= {at for at in range(here) if gives[at] & gives[here]}
        needs[here] |= {at for at in range(here) if any(line.startswith(("open ", "#", "do ")) for line in all[at] + all[here])}
    left, done = list(range(len(all))), []
    while left:
        one = random.choice([one for one in left if needs[one] <= set(done)])
        left.remove(one); done.append(one)
    return [all[one] for one in done]

def answers(text, name):
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as folder:
        file = os.path.join(folder, name); open(file, "w").write(text)
        out = subprocess.run([*program, file], capture_output=True, text=True).stdout
    found, lines = {}, text.split("\n")
    for line in out.splitlines():
        one = json.loads(line) if line.startswith("{") else {}
        if "function" not in one or (one.get("open") or "").startswith("the project doesn't compile"):
            return None
        if one["function"] is None:
            continue
        # a line has its number in there, and those differ
        said = [one.get("promise"), sorted(one.get("needs") or []), one.get("open"), [[lines[it["line"] - 1].strip() if it.get("line") else "", it["what"], it["verdict"]] for it in one.get("types", [])]]
        # and so has the name of one of several with the same name
        found.setdefault(re.sub(r":\d+$", "", one["function"]), []).append(re.sub(r"\b(\w+@)\d+|line \d+|:\d+", r"\1", json.dumps(said)))
    return found

wrong = looked = skipped = 0
for file in files:
    head, all = blocks(open(file).read())
    first = answers("\n".join(head + sum(all, [])), os.path.basename(file))
    if not first:
        print(f"{file}: doesn't compile by itself"); skipped += 1
        continue
    for _ in range(count):
        other = shuffled(all)
        now = answers("\n".join(head + sum(other, [])), os.path.basename(file))
        if not now:
            skipped += 1
            continue
        for name, said in first.items():
            looked += 1
            if sorted(now.get(name, [])) != sorted(said):
                wrong += 1
                print(f"{file}: {name}\n   before {' '.join(said)[:300]}\n   now    {' '.join(now.get(name, ['nothing']))[:300]}")
print(f"{looked} answers in another order, {wrong} differ, {skipped} didn't compile; seed {seed}")
sys.exit(wrong > 0)
