"""Functions and files that are large in one direction: 6,000 conditions in a row, blocks, loops, macros, inputs, lines with `holds:` and so on. Which of them
takes much more than four times as long as a quarter of it, or never ends? clang itself needs 5 seconds for 6,000 `&&`, and breaks down at 6,000 `else if`.
usage: large_c.py HOLDS [shapes..]     SIZES="1500 6000" JOBS=6 MOST=40 (seconds)"""
import os, subprocess, sys, tempfile, time, shutil
from concurrent.futures import ThreadPoolExecutor
holds = os.path.abspath(sys.argv[1]); only = sys.argv[2:]; top = tempfile.mkdtemp(prefix="large-", dir=os.environ.get("TMPDIR"))
B = "// holds: uses nothing\n// holds: gives 0..=100\nint f(int a, int b, int *p) "
H = "int g(int); int h(void); extern int out; static int st; int next(void);\n"
def body(text): return H + B + "{ " + text + " }\n"
S = {
 "cond_right": lambda n: body("return " + "a ? 1 : " * n + "0;"),
 "cond_left": lambda n: body("int x = 0; " + "x = a ? x : 1; " * n + "return x;"),
 "cond_calls": lambda n: body("return " + "g(a) ? 1 : " * n + "0;"),
 "and": lambda n: body("return " + "a && " * n + "b;"),
 "and_calls": lambda n: body("return " + "g(a) && " * n + "b;"),
 "or_and": lambda n: body("return " + "a && b || " * n + "b;"),
 "plus": lambda n: body("return a" + " + b" * n + ";"),
 "plus_calls": lambda n: body("return a" + " + g(b)" * n + ";"),
 "plus_next": lambda n: body("return 0" + " + st++" * n + ";"),
 "comma": lambda n: body("return " + "g(a), " * n + "b;"),
 "else_if": lambda n: body("int x = 0; " + "".join(f"if (a == {i}) x = {i % 9}; else " for i in range(n)) + "x = 1; return x;"),
 "ifs": lambda n: body("int x = 0; " + "".join(f"if (a == {i}) x = {i % 9}; " for i in range(n)) + "return x;"),
 "ifs_calls": lambda n: body("int x = 0; " + "".join(f"if (g({i})) x = h(); " for i in range(n)) + "return x;"),
 "switch": lambda n: body("switch (a) { " + "".join(f"case {i}: return {i % 9}; " for i in range(n)) + "} return 0;"),
 "switch_falls": lambda n: body("int x = 0; switch (a) { " + "".join(f"case {i}: x ^= 1; " for i in range(n)) + "} return x;"),
 "switch_calls": lambda n: body("switch (a) { " + "".join(f"case {i}: g({i}); break; " for i in range(n)) + "} return 0;"),
 "locals": lambda n: body("".join(f"int x{i} = b; " for i in range(n)) + "return 0;"),
 "locals_taken": lambda n: body("".join(f"int x{i} = b; p = &x{i}; " for i in range(n)) + "return 0;"),
 "blocks": lambda n: body("{ int x[2] = {1}; p = x; } " * n + "return 0;"),
 "literals": lambda n: body("p = (int[]){1, 2}; " * n + "return 0;"),
 "vlas": lambda n: body("if (b < 1) return 0; " + "{ int x[b]; p = x; } " * n + "return 0;"),
 "gotos": lambda n: body("".join(f"l{i}: if (a == {i}) goto l{(i * 7919) % n}; a++; " for i in range(n)) + "return 0;"),
 "gotos_back": lambda n: body("".join(f"l{i}: b++; " for i in range(n)) + "".join(f"if (a == {i}) goto l{i}; " for i in range(n)) + "return 0;"),
 "loops": lambda n: body("int x = 0; " + "for (int i = 0; i < b; i++) x ^= 1; " * n + "return x;"),
 "loads": lambda n: body("int x = 0; " + "x ^= *p; " * n + "return x & 1;"),
 "stores": lambda n: body("".join(f"p[{i}] = b; " for i in range(n)) + "return 0;"),
 "copies": lambda n: body("struct s { int a[20]; } x, y = {{1}}; " + "x = y; y = x; " * n + "return x.a[3];"),
 "calls": lambda n: body("g(b); " * n + "return 0;"),
 "calls_nested": lambda n: body("return " + "g(" * min(n, 250) + "b" + ")" * min(n, 250) + ";"),
 "printfs": lambda n: '#include <stdio.h>\n' + body('printf("%d %s\\n", a, "x"); ' * n + "return 0;"),
 "sprintfs": lambda n: '#include <stdio.h>\n' + body("char t[90]; " + 'sprintf(t, "%d %s\\n", a, "x"); ' * n + "return 0;"),
 "scanfs": lambda n: '#include <stdio.h>\n' + body("int x; " + 'sscanf("1", "%d", &x); ' * n + "return 0;"),
 "strlens": lambda n: '#include <string.h>\n' + body('unsigned long x = 0; char t[9] = "abc"; ' + 'x ^= strlen(t); ' * n + "return x == 0;"),
 "mallocs": lambda n: '#include <stdlib.h>\n' + body('void *q; ' + 'q = malloc(5); free(q); ' * n + "return 0;"),
 "threads": lambda n: '#include <pthread.h>\n' + body('pthread_mutex_t m; ' + 'pthread_mutex_lock(&m); st++; pthread_mutex_unlock(&m); ' * n + "return 0;"),
 "atomics": lambda n: body("".join("__atomic_fetch_add(&out, 1, 5); " for i in range(n)) + "return 0;"),
 "chain": lambda n: H + "static int c0(int a) { return a & 7; }\n" + "".join(f"static int c{i}(int a) {{ return c{i - 1}(a); }}\n" for i in range(1, n)) + B + "{ return c%d(a); }\n" % (n - 1),
 "tree": lambda n: H + "static int c0(int a) { return a & 7; }\n" + "".join(f"static int c{i}(int a) {{ return c{i - 1}(a) + c{i - 1}(a + 1); }}\n" for i in range(1, min(n, 64))) + B + "{ return c%d(a); }\n" % (min(n, 64) - 1),
 "circle": lambda n: H + "".join(f"int c{i}(int a);\n" for i in range(n)) + "".join(f"int c{i}(int a) {{ return a ? c{(i + 1) % n}(a - 1) : c{(i * 31) % n}(a); }}\n" for i in range(n)) + B + "{ return c0(a); }\n",
 "functions": lambda n: H + "".join(f"// holds: uses nothing\nint c{i}(int a) {{ return a; }}\n" for i in range(n)),
 "pointers": lambda n: H + "typedef int (*fn)(int);\n" + "".join(f"static int c{i}(int a) {{ return a; }}\n" for i in range(n)) + "static fn table[] = {" + ", ".join(f"c{i}" for i in range(n)) + "};\n" + B + "{ return table[a & 63](b); }\n",
 "pointers_const": lambda n: H + "typedef int (*fn)(int);\n" + "".join(f"static int c{i}(int a) {{ return a; }}\n" for i in range(n)) + "static const fn table[] = {" + ", ".join(f"c{i}" for i in range(n)) + "};\n" + B + "{ return table[a & 63](b); }\n",
 "table": lambda n: H + "static const int t[] = {" + "1, " * n * 20 + "};\n" + B + "{ return t[a & 1023]; }\n",
 "table_of_structs": lambda n: H + "static const struct { const char *name; int (*run)(int); int n; } t[] = {" + '{"a", g, 1}, ' * n + "};\n" + B + "{ return t[a & 63].n; }\n",
 "strings": lambda n: H + B + "{ const char *s = " + '"abc" ' * n + "; return s[a & 7] & 1; }\n",
 "globals": lambda n: H + "".join(f"int v{i}; " for i in range(n)) + "\n" + B + "{ " + "".join(f"v{i} = a; " for i in range(n)) + "return 0; }\n",
 "fields": lambda n: H + "struct big { " + "".join(f"int f{i}; " for i in range(n)) + "};\n" + "int all(struct big *b) { return " + " + ".join(f"b->f{i}" for i in range(n)) + "; }\n" + B + "{ return 0; }\n",
 "struct_value": lambda n: H + "struct big { " + "".join(f"int f{i}; " for i in range(n)) + "};\nstruct big make(void);\n" + "int all(void) { struct big b = make(), c = b; return c.f0; }\n" + B + "{ return 0; }\n",
 "typedefs": lambda n: H + "typedef struct t0 { int a; } t0;\n" + "".join(f"typedef struct t{i} {{ t{i - 1} *a; t{i - 1} *b; }} t{i};\n" for i in range(1, n)) + f"int deep(t{n - 1} *x) {{ return x == 0; }}\n" + B + "{ return 0; }\n",
 "typedefs_in": lambda n: H + "typedef struct t0 { int a; } t0;\n" + "".join(f"typedef struct t{i} {{ t{i - 1} a; int b; }} t{i};\n" for i in range(1, min(n, 250))) + f"int deep(t{min(n, 250) - 1} *x) {{ return x == 0; }}\n" + B + "{ return 0; }\n",
 "enums": lambda n: H + "enum e { " + ", ".join(f"e{i}" for i in range(n)) + " };\n// holds: gives 0..=1\nint e(enum e x) { return x == e3; }\n" + B + "{ return 0; }\n",
 "holds_lines": lambda n: H + "// holds: gives 0..=100\n" * n + B + "{ return a & 7; }\n",
 "holds_parts": lambda n: H + "// holds: gives " + "|".join(str(i) for i in range(n)) + "\nint k(int a) { return a & 7; }\n",
 "holds_when": lambda n: H + "// holds: only when " + " && ".join(["a < 5"] * n) + "\nint k(int a) { return a & 7; }\n",
 "inputs": lambda n: H + "int many(" + ", ".join(f"int a{i}" for i in range(min(n, 2000))) + ") { return a0; }\n" + B + "{ return many(" + ", ".join(["a"] * min(n, 2000)) + "); }\n",
 "macros": lambda n: H + "".join(f"#define M{i}(x) (x + {i})\n" for i in range(n)) + B + "{ return " + " + ".join(f"M{i}(a)" for i in range(n)) + "; }\n",
 "macro_stmts": lambda n: H + "#define M(x) ({ int y = g(x); y; })\n" + B + "{ return 0 " + "+ M(a)" * n + "; }\n",
 "asm": lambda n: body('__asm__ volatile("nop" : : : "memory"); ' * n + "return 0;"),
 "bits": lambda n: body("int x = a; " + "x = x * 31 + 7; " * n + "return x & 7;"),
 "setjmps": lambda n: '#include <setjmp.h>\n' + body("static jmp_buf j; " + "if (setjmp(j)) a++; " * n + "return 0;"),
}
def run(job):
    name, n = job; folder = f"{top}/{name}-{n}"; os.makedirs(folder); open(folder + "/a.c", "w").write(S[name](n))
    begin = time.time()
    try: r = subprocess.run([holds, "check", "--json", folder + "/a.c"], capture_output=True, text=True, timeout=float(os.environ.get("MOST", 40)), env={**os.environ, "HOLDS_CACHE": folder + "/cache"}); rc, out = r.returncode, r.stdout + r.stderr
    except subprocess.TimeoutExpired: rc, out = "ENDLESS", ""
    took = time.time() - begin; shutil.rmtree(folder)
    return name, n, took, rc, out
few, many = [int(x) for x in os.environ.get("SIZES", "1500 6000").split()]
names = [x for x in S if not only or any(x.startswith(o) for o in only)]
with ThreadPoolExecutor(int(os.environ.get("JOBS", 6))) as pool: got = list(pool.map(run, [(x, n) for x in names for n in (few, many)]))
wrong = 0
for a, b in zip(got[::2], got[1::2]):
    breaks_down = b[3] not in (0, 1, 2) and "it breaks down" not in b[4]
    is_slow = b[2] > 3 and b[2] > 5.5 * a[2]
    wrong += breaks_down or b[2] > 20
    if breaks_down or is_slow or only: print(f"{'WRONG' if breaks_down or b[2] > 20 else 'slow' if is_slow else 'fine'} {a[0]:16} {a[2]:6.2f} s {b[2]:6.2f} s  exit {a[3]} {b[3]}  {b[4][:160]!r}", flush=True)
shutil.rmtree(top); print(len(names), "shapes,", wrong, "WRONG"); sys.exit(wrong > 0)
