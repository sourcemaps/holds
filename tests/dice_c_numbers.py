"""dice_c_numbers.py HOLDS [count] [seed]: the address of a function travels as a number, on random ways, and gets called in the end.

Nobody but `main`, which stands in a file of its own that `holds` doesn't get, knows which function that is. So `uses nothing` is never "kept", and
the function isn't "fine" either. Beside them stand the same ways with a number that nobody ever calls: these should be "kept", and those that
aren't are counted as lost. What really happens comes from running it: only what has really called the hidden function counts.
"""
import collections, json, os, random, subprocess, sys, tempfile

HEAD = """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef void (*code)(void);
typedef uintptr_t (*give)(void);
struct one { code f; long n; };
struct two { uintptr_t n; long m; };
struct both { struct two in; code last; };
union odd { uintptr_t n; code f; unsigned char all[8]; };
extern uintptr_t hidden_number;
extern uintptr_t hidden_list[4];
extern struct two hidden_two;
extern unsigned char hidden_bytes[16];
extern char hidden_text[32];
void harmless(void);
uintptr_t hidden_number, hidden_list[4]; struct two hidden_two; unsigned char hidden_bytes[16]; char hidden_text[32];
static volatile int sink;
void harmless(void) { sink++; }
"""


class Way:
    """One function `NAME` that takes the hidden number from somewhere, carries it around, and calls it, or only counts with it."""

    def __init__(self, dice, at):
        self.dice, self.at, self.above, self.body, self.count = dice, at, [], [], 0

    def new(self, kind="v"):
        self.count += 1
        return f"{kind}{self.at}_{self.count}"

    def source(self):
        """An expression of type uintptr_t."""
        name = self.new()
        way = self.dice.randrange(11)
        if way == 0: return "hidden_number"
        if way == 1: return "hidden_list[2]"
        if way == 2: return "hidden_two.n"
        if way == 3:
            self.above.append(f"static uintptr_t {name}(void) {{ return hidden_number; }}")
            return f"{name}()"
        if way == 4:
            self.body.append(f"uintptr_t {name}; memcpy(&{name}, hidden_bytes, 8);")
            return name
        if way == 5:
            self.body.append(f"uintptr_t {name} = 0; for (int i = 0; i < 8; i++) {name} = {name} << 8 | hidden_bytes[7 - i];")
            return name
        if way == 6: return "strtoul(hidden_text, 0, 10)"
        if way == 7:
            self.body.append(f"unsigned long {name} = 0; sscanf(hidden_text, \"%lu\", &{name});")
            return name
        if way == 8:
            self.above.append(f"static uintptr_t {name}(give by) {{ return by(); }}\nstatic uintptr_t {name}g(void) {{ return hidden_number; }}")
            return f"{name}({name}g)"
        if way == 9:
            self.above.append(f"static void {name}(uintptr_t *to) {{ *to = hidden_number; }}")
            self.body.append(f"uintptr_t {name}v; {name}(&{name}v);")
            return name + "v"
        self.body.append(f"struct two {name} = hidden_two;")
        return name + ".n"

    def carry(self, val):
        name = self.new("c")
        way = self.dice.randrange(12)
        if way == 0:
            self.above.append(f"static uintptr_t {name}(uintptr_t n) {{ return n; }}")
            return f"{name}({val})"
        if way == 1:
            self.body.append(f"union odd {name}; {name}.n = {val};")
            return name + ".n"
        if way == 2:
            self.body.append(f"struct two {name} = {{ {val}, 3 }};")
            return name + ".n"
        if way == 3:
            self.body.append(f"uintptr_t {name}[3] = {{ 1, 2, 3 }}; {name}[1] = {val};")
            return f"{name}[1]"
        if way == 4: return f"(({val}) ^ 5 ^ 5)"
        if way == 5: return f"(uintptr_t)((char *)({val}) + 1) - 1"
        if way == 6:
            self.body.append(f"uint32_t {name}[2] = {{ (uint32_t)({val}), (uint32_t)(({val}) >> 32) }}; uintptr_t {name}v; memcpy(&{name}v, {name}, 8);")
            return name + "v"
        if way == 7:
            self.body.append(f"uintptr_t *{name} = malloc(16); if (!{name}) return; {name}[1] = {val}; uintptr_t {name}v = {name}[1]; free({name});")
            return name + "v"
        if way == 8:
            self.above.append(f"static struct two {name}(uintptr_t n) {{ struct two all = {{ n, 2 }}; return all; }}")
            return f"{name}({val}).n"
        if way == 9:
            self.above.append(f"static uintptr_t {name}(const uintptr_t *n) {{ return *n; }}")
            self.body.append(f"uintptr_t {name}v = {val};")
            return f"{name}(&{name}v)"
        self.body.append(f"uintptr_t {name} = {val};")
        return name

    def sink(self, val, calls):
        """Calls it, or counts with it in as many ways."""
        name = self.new("s")
        if not calls:
            way = self.dice.randrange(4)
            if way == 0: return self.body.append(f"sink = (int)(({val}) % 7);")
            if way == 1:
                self.above.append(f"static void {name}(struct one *all) {{ if (all->n > 3) all->f(); }}")
                return self.body.append(f"struct one {name}v = {{ harmless, (long)({val}) }}; {name}(&{name}v);")
            if way == 2:
                self.above.append(f"static void {name}(code f, uintptr_t n) {{ if (n > 3) f(); }}")
                return self.body.append(f"{name}(harmless, {val});")
            self.above.append(f"static void {name}(struct both *all) {{ if (all->in.n > 3) all->last(); }}")
            return self.body.append(f"struct both {name}v = {{ {{ {val}, 4 }}, harmless }}; {name}(&{name}v);")
        way = self.dice.randrange(10)
        if way == 0: self.body.append(f"((code)({val}))();")
        elif way == 1: self.body.append(f"union odd {name}; {name}.n = {val}; {name}.f();")
        elif way == 2: self.body.append(f"uintptr_t {name}v = {val}; code {name}; memcpy(&{name}, &{name}v, 8); {name}();")
        elif way == 3:
            self.above.append(f"static void {name}(uintptr_t n) {{ ((code)n)(); }}")
            self.body.append(f"{name}({val});")
        elif way == 4:
            self.above.append(f"static void {name}(code f) {{ f(); }}")
            self.body.append(f"{name}((code)({val}));")
        elif way == 5:
            self.above.append(f"static void {name}(struct one *all) {{ all->f(); }}")
            self.body.append(f"struct one {name}v = {{ (code)({val}), 1 }}; {name}(&{name}v);")
        elif way == 6:
            self.above.append(f"static void {name}(struct one *all) {{ all->f(); }}")
            self.body.append(f"struct two {name}w = {{ {val}, 1 }}; struct one {name}v; memcpy(&{name}v, &{name}w, sizeof {name}v); {name}(&{name}v);")
        elif way == 7:
            self.above.append(f"static void {name}(void *all) {{ (*(code *)all)(); }}")
            self.body.append(f"uintptr_t {name}v = {val}; {name}(&{name}v);")
        elif way == 8:
            self.above.append(f"static int {name}(const void *a, const void *b) {{ (void)b; ((code)*(const uintptr_t *)a)(); return 0; }}")
            self.body.append(f"uintptr_t {name}v[2] = {{ {val}, {val} }}; qsort({name}v, 2, 8, {name});")
        else:
            self.body.append(f"int {name}v[2] = {{ 1, 2 }}; qsort({name}v, 2, 4, (int (*)(const void *, const void *))({val}));")

    def text(self, calls):
        val = self.source()
        for _ in range(self.dice.randrange(4)):
            val = self.carry(val)
        self.sink(val, calls)
        return "\n".join(self.above + ["// holds: uses nothing", f"void {'t' if calls else 'p'}{self.at}(void) {{ {' '.join(self.body)} }}"]) + "\n"


def main():
    holds, count, seed = os.path.abspath(sys.argv[1]), int((sys.argv + ["", "200"])[2] or 200), int((sys.argv + ["", "", "1"])[3] or 1)
    dice = random.Random(seed)
    texts = [Way(dice, at).text(at % 4 != 3) for at in range(count)]
    names = [("t" if at % 4 != 3 else "p") + str(at) for at in range(count)]
    with tempfile.TemporaryDirectory(prefix="numbers-") as folder:
        os.mkdir(f"{folder}/src")
        with open(f"{folder}/src/a.c", "w") as file: file.write(HEAD + "".join(texts))
        with open(f"{folder}/main.c", "w") as file:
            file.write('#include "src/a.c"\n#include <unistd.h>\nstatic int secret(const void *a, const void *b) { (void)a; (void)b; write(1, "CALLED\\n", 7); return 0; }\n'
                       "int main(int count, char **all) { (void)count; uintptr_t at = (uintptr_t)secret; hidden_number = hidden_list[2] = hidden_two.n = at; memcpy(hidden_bytes, &at, 8); sprintf(hidden_text, \"%lu\", at);\n"
                       "switch (atoi(all[1])) {\n" + "".join(f"case {at}: {name}(); break;\n" for at, name in enumerate(names)) + "}\nreturn 0; }\n")
        made = subprocess.run(["gcc", "-w", "-O0", "-o", f"{folder}/a", f"{folder}/main.c"], capture_output=True, text=True)
        if made.returncode: sys.exit(made.stderr[:2000])
        really = ["CALLED" in subprocess.run([f"{folder}/a", str(at)], capture_output=True, text=True, timeout=20).stdout for at in range(count)]
        said = subprocess.run([holds, "check", f"{folder}/src/a.c"], capture_output=True, text=True).stdout
        answers = {one["function"]: one for one in map(json.loads, said.splitlines()) if one.get("function")}
    wrong, counts = 0, collections.Counter()
    for at, name in enumerate(names):
        one = answers.get(name, {})
        promise = one.get("promise")
        counts[("called " if really[at] else "plain ") + str(promise)] += 1
        if name[0] == "t" and not really[at]: counts["never called"] += 1
        if really[at] and promise == "kept":
            wrong += 1
            if wrong <= 6: print(f"WRONG {name}: kept, and it calls the hidden one\n{texts[at]}")
        if not really[at] and promise == "broken":
            wrong += 1
            print(f"WRONG {name}: broken, and it calls nothing\n{texts[at]}")
        if os.environ.get("LOST") and not really[at] and promise != "kept": print(f"LOST {name}: {one.get('open') or one.get('why')}\n{texts[at]}")
    print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{name} {many}" for name, many in sorted(counts.items())))


main()
