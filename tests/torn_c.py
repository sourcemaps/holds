"""Torn C files: cut off somewhere, lines gone or doubled, odd comments, odd letters. The program has to live through all of them, answer in JSON, and say
something about each line with `holds:` that it can't read.   usage: torn_c.py HOLDS [files, 200] [seed]"""
import concurrent.futures, glob, json, os, random, re, shutil, subprocess, sys, tempfile
holds, many, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 200, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
here = os.path.dirname(os.path.abspath(__file__))
files = sorted(glob.glob(f"{here}/../src/lang/c/cases/**/*.[ch]", recursive=True) + glob.glob(f"{here}/../examples/c/**/*.[ch]", recursive=True))
odd = ["//", "/**/", "/*", "*/", "// holds", "// holds:", "/* holds: */", "/* holds: 1..", "// holds: gives", "// holds: gives 1..=", "// holds: uses", "// holds: only when", "// holds: x is", "// holds: '", "\"", "'", "\\", "\\\n", "{", "}", "(", ")", "#if 0", "#else", "#endif", "#define f(", "#include \"none.h\"", "??/", "ü", "\u2028", "\0", "\r", "0x", "1e", "...", "static", "int", ";", "__attribute__((", "_Generic(", "@", "`", "extern \"C\""]
counted = []
def tear(pick, text):
    for _ in range(pick.choice([1, 1, 2, 4])):
        at, lines, how = pick.randrange(len(text) + 1), text.split("\n"), pick.randrange(6)
        if how == 0: text = text[:at]
        elif how == 1: del lines[pick.randrange(len(lines))]; text = "\n".join(lines)
        elif how == 2: one = pick.randrange(len(lines)); text = "\n".join(lines[:one] + [lines[one]] + lines[one:])
        elif how == 3: text = text[:at] + text[at + pick.randrange(1, 40):]
        else: text = text[:at] + pick.choice(odd) + text[at:]
    return text
def one(number):
    pick = random.Random(seed * 100003 + number); name = pick.choice(files); text = tear(pick, open(name).read())
    folder = tempfile.mkdtemp(prefix="torn-c-", dir=os.environ.get("HOLDS_DICE")); path = f"{folder}/{os.path.basename(name)}"
    with open(path, "w", newline="") as file: file.write(text)
    try: ran = subprocess.run([holds, "check", path], capture_output=True, text=True, timeout=120, env={**os.environ, "HOLDS_CACHE": f"{folder}/cache"})
    except subprocess.TimeoutExpired: return f"{path}: takes too long"
    try: said = [json.loads(line) for line in ran.stdout.split("\n") if line]
    except ValueError as why: return f"{path}: {why}"
    if ran.returncode not in (0, 1, 2, 3) or "panicked" in ran.stderr or "broke down" in ran.stdout: return f"{path}: ends with {ran.returncode}: {ran.stderr[-300:]} {[one for one in said if 'broke down' in json.dumps(one)][:1]}"
    # Where comments, texts and `#if` are still whole, each line with `holds:` has an answer: in its function's, or as an error of its own
    lines = text.split("\n")
    def is_said(line):
        for one in said:
            if one.get("line") == line or any(kind.get("line") == line for kind in one.get("types", [])): return True
            if "first" in one and (one["first"] <= line <= one["last"] or line < one["first"] and all(above.strip().startswith("//") or not above.strip() for above in lines[line - 1:one["first"] - 1])): return True
            if re.match(r"\s*// holds:\s*uses\b", lines[line - 1], re.I) and "first" in one and one.get("promise") and line < one["first"] and not any(c in re.sub("//.*", "", "\n".join(lines[line:one["first"] - 1])) for c in ";{}"): return True
        return False
    if not any(odd in text for odd in ["/*", "*/", '\\\n', "??/", "\r", "\0", "#if"]):
        asked = [at for at, line in enumerate(lines, 1) if re.match(r"\s*// holds:", line)]
        counted.append(len(asked))
        silent = [at for at in asked if not is_said(at)]
        if silent: return f"{path}: silence about line {silent[0]}: {lines[silent[0] - 1][:100]}"
    # If nothing compiles, nobody may say that something is fine
    if any("error" in one and "holds:" not in one["error"] for one in said) and any(kind["verdict"] == "ok" for one in said for kind in one.get("types", []) if one.get("open") == "doesn't compile"): return f"{path}: fine, and it doesn't compile"
    shutil.rmtree(folder)
with concurrent.futures.ThreadPoolExecutor(6) as pool: wrong = [one for one in pool.map(one, range(many)) if one]
print("\n".join(wrong[:10])); print(f"seed {seed}: {many} files, {sum(counted)} lines looked at in {len(counted)} of them, {len(wrong)} WRONG"); sys.exit(bool(wrong))
