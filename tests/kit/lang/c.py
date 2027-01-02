"""C for the kit."""
import functools, glob, os
import base
ENDING, MAIN, ALLOWED = ".c", "main.c", "waits, threads, clock, open, network"


def project(top, files):
    base.write(top, files); return sorted(one for one in files if one.endswith(".c"))
def build(top):
    """What the language leaves undefined stops the program at once. Otherwise some machine's answer would look like the right one."""
    number, out, err = base.call(["clang", "-w", "-g", "-pthread", "-fsanitize=undefined", "-fsanitize-trap=undefined", "-o", "main", *sorted(glob.glob("**/*.c", root_dir=top, recursive=True)), *sorted(glob.glob("*.a", root_dir=top))], cwd=top); return "" if number == 0 else err or "no reason"
def compiles(top, files): number, out, err = base.call(["clang", "-w", "-fsyntax-only", *files], cwd=top); return "" if number == 0 else err or "no reason"
@functools.cache
def library(text):
    """A library as others get it: machine code, and nobody sees its text."""
    def makes():
        with base.folder() as top:
            base.write(top, {"my.c": text}); number, out, err = base.call(["sh", "-c", "clang -w -c my.c && ar rcsD libmy.a my.o"], cwd=top)
            if number: raise base.Wrong(f"the library doesn't compile: {err}")
            return open(top + "/libmy.a", "rb").read()
    return makes
def cases(files, parts):
    """The files of a project with cases, and a `main` that calls PART with each NUMBER. `my.a.c` comes along as `libmy.a`."""
    if text := files.pop("my.a.c", None): files["libmy.a"] = library(text); files["Makefile"] = "main: hook.c main.c libmy.a\n\tcc -o main hook.c main.c -L. -lmy\n"
    files["main.c"] = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\nint count; char **words;\n" + "".join(f"int {callee}(int);\n" for callee, _ in parts.values()) + "int main(int argc, char **argv) {\n    count = argc; words = argv; int from = 2; char *end;\n    for (; from < argc && (strtol(argv[from], &end, 10), !*end); from++) {\n        int n = strtol(argv[from], 0, 10);\n" \
        + "".join(f'        if (!strcmp(argv[1], "{part}")) printf("=%d\\n", {callee}(n));\n' for part, (callee, _) in parts.items()) + "        fflush(stdout);\n    }\n}\n"
    return files
def finish(blocks): blocks["put"] = blocks["put"] + blocks["more puts"]; blocks["put raw"] = blocks["put raw"] + blocks.get("more raw", [])
def command(top): return [top + "/main"]
# Code as people write it, to see how much gets decided
EVERYDAY = ["examples/c/everyday", "examples/c/values", "examples/c/effects"]


BLOCKS = {
    "nulls": "null", "instead of p": "loud", "comment": "// holds: {}", "nothing": "", "types": {"T": "T", "R": "R", "H": "H", "Q": "Q", "K": "K", "N": "int", "B": "const char *", None: "void"}, "param": "{type} {x}", "between": ", ", "no params": "void", "no types": "void",
    "function": "static {gives} {f}({params}) {{\n    {body}\n}}", "asked": "int {f}({params}) {{\n    {body}\n}}",
    "calls": [(".*", None, "{f}({args})"), (".*", "{gives} (*{x})({types}) = {f};", "{x}({args})"), ("R>", None, "apply({f}, {args})"), ("R>N", None, "ask_with({f}, {args})")], "name": "{type} {x} = {e};", "do": "{e};",
    "first": "quiet", "kept": "kept", "still": "(&still)", "table": ["table[{n} & 1]", "table[1]"], "either": "({n} > 3 ? {r} : {s})",
    "keep": ["kept = {r};", "keeps({r});"], "hand": "{k}({r});", "callback": "K {x} = keeps;", "raw": ["(*(const T *){b})", "(((const struct box *)({b} - offsetof(struct box, @v@)))->@v@)"],
    "put raw": ["memcpy(&{r}->@v@, {b}, sizeof(T));", "for (unsigned {y} = 0; {y} < sizeof(T); {y}++) ((char *)&{r}->@v@)[{y}] = {b}[{y}];", "for (unsigned {y} = 0; {y} < sizeof(T) / 4; {y}++) ((unsigned *)&{r}->@v@)[{y}] = ((const unsigned *){b})[{y}];"], "act": "{q}(0, 0);", "library": ["{{ int {y}[2] = {{2, 1}}; qsort({y}, 2, sizeof(int), {q}); }}", "{{ int {y} = 1; bsearch(&{y}, &{y}, 1, sizeof {y}, {q}); }}"],
    "room": "R {x} = {r};", "value": "T {x} = {t};", "give": "return {e};",
    "if": "if ({n} > 3) {{\n    {body}\n}}", "loop": "for (int {x} = 0; {x} < 2; {x}++) {{\n    {body}\n}}",
    # A room in a body that ends before the function does
    "lasting": {"new": "R {x} = malloc(sizeof *{x}); {x}->n = 0; {x}->@v@ = {t};", "copy": "R {x} = malloc(sizeof *{x}); *{x} = *{r};", "holder": "H {x} = malloc(sizeof *{x}); {x}->n = 0; {x}->in = {r};"},
    "between all": ", ", "entry": "{f}",
}
# What lies in a room
KINDS = {
    "code": {"what": "typedef int (*T)(void);\nstatic int quiet(void) { return 1; }\nstatic int loud(void) { puts(\"LOUD\"); return 5; }", "use": "{t}()", "more puts": ["{r}->@v@ = (T)(long){t};", "{{ struct box {y}[2] = {{{{.@v@ = quiet}}, {{.@v@ = {t}}}}}; *{r} = {y}[1]; }}"]},
    "order": {"what": "typedef int (*T)(const void *, const void *);\nstatic int quiet(const void *a, const void *b) { return 0; }\nstatic int loud(const void *a, const void *b) { puts(\"LOUD\"); return 5; }", "use": ["{t}(0, 0)", "({{ int its[2] = {{2, 1}}; qsort(its, 2, sizeof(int), {t}); its[0]; }})", "({{ int its = 1; !bsearch(&its, &its, 1, sizeof its, {t}); }})"], "more puts": ["{r}->@v@ = (T)(long){t};"]},
    "number": {"what": "typedef int T;\nenum { quiet = 1, loud = 5 };", "given p": "atoi(argv[w + 3])", "use": "{t}", "more raw": ["{r}->@v@ = {b}[0] | {b}[1] << 8;"],
        "more puts": ["{{ char *{y}; {r}->@v@ = strtol({t} == 1 ? \"1x\" : \"5x\", &{y}, 10); }}", "sscanf({t} == 1 ? \"1\" : \"5\", \"%d\", &{r}->@v@);", "snprintf((char *)&{r}->@v@, sizeof(T), \"%c\", {t});", "*(char *)&{r}->@v@ = {t};", "*(short *)&{r}->@v@ = {t};"]},
}
# What a room is
PUTS = ["{r}->@v@ = {t};", "{{ T {y} = {t}; memcpy(&{r}->@v@, &{y}, sizeof {y}); }}", "{{ T {y} = {t}; for (unsigned {z} = 0; {z} < sizeof {y}; {z}++) ((char *)&{r}->@v@)[{z}] = ((char *)&{y})[{z}]; }}"]
STRUCT = {"new": ["struct box {x}[1] = {{{{.@v@ = {t}}}}};", "struct box {x}[1]; {x}->n = 0; {x}->@v@ = {t};"], "put": PUTS, "get": "{r}->@v@", "copy": ["struct box {x}[1] = {{*{r}}};", "struct box {x}[1]; memcpy({x}, {r}, sizeof *{r});"], "into": ["*{r} = *{s};", "memmove({r}, {s}, sizeof *{r});"]}
ROOMS = {
    "struct": {**STRUCT, "field": "T v", "v": "v"}, "deeper": {**STRUCT, "field": "struct { int n; T v; } deep", "v": "deep.v"}, "array": {**STRUCT, "field": "T all[3]", "v": "all[0]", "put": [*PUTS, "for (unsigned {y} = 0; {y} < 3; {y}++) {r}->all[{y}] = {t};"]},
    "union": {**STRUCT, "field": "union { T v; long whole; char bytes[8]; } as", "v": "as.v", "put": [*PUTS, "{r}->as.whole = (long){t};", "{{ union {{ long whole; T v; }} {y} = {{(long){t}}}; {r}->as.v = {y}.v; }}", "{{ T {y} = {t}; for (unsigned {z} = 0; {z} < sizeof {y}; {z}++) {r}->as.bytes[{z}] = ((char *)&{y})[{z}]; }}"]},
    "pairs": {**STRUCT, "field": "T all[2][2]", "v": "all[1][0]"}, "large": {**STRUCT, "field": " ".join(f"int f{i};" for i in range(400)) + " T v", "v": "v"},
}
# What has a room in it
HOLDERS = {"own": {"hold": "(&hold)", "in": "{h}->in", "put in": "{h}->in = {r};", "holder": "struct holder {x}[1] = {{{{0, {r}}}}};"}}
# How one thread waits for the other one. `next` gives 1 if somebody waits, and 2 at the end
WAITS = {
    "lock": {"meet": "static int asked, answered;\nstatic int next(void) { for (;;) { pthread_mutex_lock(&lock); int got = asked; asked = 0; pthread_mutex_unlock(&lock); if (got) return got; sched_yield(); } }\nstatic void answer(void) { pthread_mutex_lock(&lock); answered = 1; pthread_mutex_unlock(&lock); }\nstatic void end(void) { pthread_mutex_lock(&lock); asked = 2; pthread_mutex_unlock(&lock); }",
        "wait": "pthread_mutex_lock(&lock); asked = 1; answered = 0; pthread_mutex_unlock(&lock);\nfor (int {y} = 0; !{y};) {{ pthread_mutex_lock(&lock); {y} = answered; pthread_mutex_unlock(&lock); }}"},
    "pipe": {"meet": "static int to[2], from[2];\n__attribute__((constructor)) static void begin(void) { pipe(to); pipe(from); }\nstatic int next(void) { char c = 2; read(to[0], &c, 1); return c; }\nstatic void answer(void) { write(from[1], \"\", 1); }\nstatic void end(void) { write(to[1], \"\\2\", 1); }",
        "wait": "{{ char {y} = 1; write(to[1], &{y}, 1); read(from[0], &{y}, 1); }}"},
    "semaphore": {"meet": "static sem_t to, from; static int is_over;\n__attribute__((constructor)) static void begin(void) { sem_init(&to, 0, 0); sem_init(&from, 0, 0); }\nstatic int next(void) { sem_wait(&to); int got = is_over + 1; is_over = 0; return got; }\nstatic void answer(void) { sem_post(&from); }\nstatic void end(void) { is_over = 1; sem_post(&to); }", "wait": "sem_post(&to);\nsem_wait(&from);"},
    "condition": {"meet": "static int state; static pthread_cond_t changed = PTHREAD_COND_INITIALIZER;\nstatic int next(void) { pthread_mutex_lock(&lock); while (state != 1 && state != 2) pthread_cond_wait(&changed, &lock); int got = state; state = 0; pthread_mutex_unlock(&lock); return got; }\nstatic void answer(void) { pthread_mutex_lock(&lock); state = 3; pthread_cond_broadcast(&changed); pthread_mutex_unlock(&lock); }\nstatic void end(void) { pthread_mutex_lock(&lock); state = 2; pthread_cond_broadcast(&changed); pthread_mutex_unlock(&lock); }",
        "wait": "pthread_mutex_lock(&lock); state = 1; pthread_cond_broadcast(&changed);\nwhile (state != 3) pthread_cond_wait(&changed, &lock);\npthread_mutex_unlock(&lock);"},
    "atomic": {"meet": "static atomic_int asked, answered;\nstatic int next(void) { int got; while (!(got = atomic_exchange(&asked, 0))) sched_yield(); return got; }\nstatic void answer(void) { atomic_store(&answered, 1); }\nstatic void end(void) { atomic_store(&asked, 2); }", "wait": "atomic_store(&answered, 0); atomic_store(&asked, 1);\nwhile (!atomic_load(&answered)) sched_yield();"},
    "socket": {"meet": "static int to[2], from[2];\n__attribute__((constructor)) static void begin(void) { socketpair(AF_UNIX, SOCK_STREAM, 0, to); socketpair(AF_UNIX, SOCK_STREAM, 0, from); }\nstatic int next(void) { char c = 2; recv(to[0], &c, 1, 0); return c; }\nstatic void answer(void) { send(from[1], \"\", 1, 0); }\nstatic void end(void) { send(to[1], \"\\2\", 1, 0); }", "wait": "{{ char {y} = 1; send(to[1], &{y}, 1, 0); recv(from[0], &{y}, 1, 0); }}"},
    "readers": {"meet": "static pthread_rwlock_t guard = PTHREAD_RWLOCK_INITIALIZER; static int asked, answered;\nstatic int next(void) { for (;;) { pthread_rwlock_wrlock(&guard); int got = asked; asked = 0; pthread_rwlock_unlock(&guard); if (got) return got; sched_yield(); } }\nstatic void answer(void) { pthread_rwlock_wrlock(&guard); answered = 1; pthread_rwlock_unlock(&guard); }\nstatic void end(void) { pthread_rwlock_wrlock(&guard); asked = 2; pthread_rwlock_unlock(&guard); }",
        "wait": "pthread_rwlock_wrlock(&guard); asked = 1; answered = 0; pthread_rwlock_unlock(&guard);\nfor (int {y} = 0; !{y};) {{ pthread_rwlock_rdlock(&guard); {y} = answered; pthread_rwlock_unlock(&guard); }}"},
}
# A helper of a helper starts a thread, and that one changes what it likes before it ends
WAITS["join"] = {"meet": WAITS["lock"]["meet"] + "\nstatic void *asks(void *what) { pthread_mutex_lock(&lock); asked = 1; answered = 0; pthread_mutex_unlock(&lock); for (int got = 0; !got;) { pthread_mutex_lock(&lock); got = answered; pthread_mutex_unlock(&lock); } return 0; }\nstatic void middle(pthread_t *one) { pthread_create(one, 0, asks, 0); }\nstatic void starts(pthread_t *one) { middle(one); }",
    "wait": "{{ pthread_t {y}; starts(&{y}); pthread_join({y}, 0); }}"}
BLOCKS["program"] = """#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
@what@
struct box { int n; @field@; };
struct holder { int n; struct box *in; };
typedef struct box *R;
typedef struct holder *H;
typedef int (*Q)(const void *, const void *);
typedef void (*K)(R);
struct box one = {.@v@ = quiet}, two = {.@v@ = quiet};
R kept = &one;
static struct box still = {.@v@ = quiet};
static R const table[2] = {&still, &still};
struct holder hold = {0, &two};
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
@meet@
void keeps(R r) { kept = r; }
void leaves(R r) {}
void change(void) { kept->@v@ = loud; hold.in->@v@ = loud; still.@v@ = loud; }
int nasty(const void *a, const void *b) { change(); return 0; }
int calm(const void *a, const void *b) { return 0; }
static void apply(void (*f)(R), R r) { f(r); }
static int ask_with(int (*f)(R), R r) { return f(r); }
@functions@
static int (*const all[])(T, Q, K, H, int, const char *) = {@all@};
static void *other(void *bad) { while (next() == 1) { if (bad) change(); answer(); } return 0; }
int main(int argc, char **argv) {
    for (int w = 1; w + 4 < argc; w += 5) {
        int i = atoi(argv[w]), m = atoi(argv[w + 1]); struct box a = {.@v@ = m & 1 ? loud : quiet}, b = {.@v@ = m & 64 ? loud : quiet}; struct holder own = {0, &b}; pthread_t t;
        one.@v@ = two.@v@ = still.@v@ = quiet; kept = &one; hold.in = &two;
        if (m & 16) change();
        pthread_create(&t, 0, other, m & 32 ? &own : 0);
        printf("@%d\\n", w / 5); fflush(stdout);
        int got = all[i](m & 128 ? 0 : m & 2048 ? @given p@ : m & 1 ? loud : quiet, m & 256 ? 0 : m & 2 ? nasty : calm, m & 512 ? 0 : m & 4 ? keeps : leaves, m & 1024 ? 0 : m & 8 ? &hold : &own, atoi(argv[w + 2]), (const char *)&a.@v@);
        printf("=%d\\n", got); fflush(stdout);
        end(); pthread_join(t, 0);
    }
}
"""


# For `serve`: a small project, and what gets changed in it
A = "#include <stdio.h>\n#include <stdlib.h>\n#include \"c.h\"\nint half(int n);\n// holds: uses nothing\nint total(int n) { return half(n); }\n// holds: gives 1..=12\nint month(unsigned n) { return n % 12 + 1; }\nint days(int month /* holds: 1..=12 */) { return month * 2; }\nint may(void) { return days(5); }\nstatic int own = 1;\n// holds: gives 1\nint still(void) { return own; }\n// holds: uses nothing\nint tens(int n) { return tenth(n); }\n// holds: uses exit\nvoid stops(void) { exit(0); }\n"
B = "int half(int n) { return n / 2; }\n"
PROJECT = {"Makefile": "main: a.o b.o\n\tcc -o main a.o b.o\na.o: a.c\n\tcc -c a.c\nb.o: b.c\n\tcc -c b.c\n", "a.c": A, "b.c": B, "c.h": "static inline int tenth(int n) { return n / 10; }\n"}
EDITS = {
    "body": {"a.c": A.replace("% 12", "% 13")}, "called": {"b.c": "#include <stdio.h>\nint half(int n) { puts(\"a\"); return n / 2; }\n"}, "broken": {"b.c": "int half(int n) { return n / ; }\n"}, "wrong type": {"a.c": A + "int bad(void) { return \"a\"(); }\n"}, "same size": {"a.c": A.replace("% 12", "% 24")},
    "new file": {"c.c": "#include <stdio.h>\nint more(int n) { puts(\"b\"); return n; }\n", "a.c": A.replace("half(n)", "more(n)").replace("half(int", "more(int"), "Makefile": PROJECT["Makefile"].replace("b.o\n", "b.o c.o\n", 1) + "c.o: c.c\n\tcc -c c.c\n"}, "file gone": {"b.c": None},
    "build file": {"Makefile": PROJECT["Makefile"].replace("cc -c b.c", "cc -DLOUD -c b.c"), "b.c": "#include <stdio.h>\nint half(int n) {\n#ifdef LOUD\n    puts(\"a\");\n#endif\n    return n / 2;\n}\n"}, "not built": {"extra/left.c": "#include <stdio.h>\n// holds: uses nothing\nint left(void) { puts(\"a\"); return 1; }\n"}, "wild": {"a.c": A + "long where(void) { return (long)&own; }\n", "b.c": B + "void poke(long at) { *(int *)at = 2; }\n"},
    "inlined": {"c.h": "static inline int tenth(int n) { puts(\"a\"); return n / 10; }\n"}, "start": {"b.c": "#include <stdio.h>\n" + B + "__attribute__((destructor)) static void bye(void) { puts(\"a\"); }\n"},
    "line": {"a.c": A.replace("1..=12\nint month", "1..=11\nint month")}, "wrong line": {"a.c": A.replace("gives 1..=12", "gives 1..12 if")}, "remark": {"a.c": A.replace("// holds: uses nothing", "// holds: the number of all")}, "limit": {"a.c": A.replace("month /* holds: 1..=12", "month /* holds: 1..=4")},
}
CANT = {"found_by_name": "nothing knows the names any more while the program runs", "library": "`holds` doesn't look into `.a` files at all so far, and the case `hook_from_library` shows that. As soon as it does, there has to be an edit here"}
CANT.update({
    "word_arguments": "only `main` gets them", "first_use": "nothing runs at a first use",
    "own_type": "no types are derived from others", "own_number": "the same", "sealed_type": "the same", "library_type": "the same", "made_at_run_time": "the same",
    "asks_the_caught": "nothing is thrown and caught", "cleans_up": "the same", "crash_changes": "the same", "caught_quietly": "the same",
})
# Where another answer is right than in the table
OTHER = {"whole_path": ("kept, needs files folder",)}  # `realpath` looks at the disk

# What can be installed for the whole program: `what` makes it, `set` installs it, and `calls` get there: {the call: the words that it needs}
BROKEN = "\nint half( {\n"
# What's installed does the first of these that the function's line doesn't allow, and `LOUD` on the output or as a file shows it
RAW = {"prints": ("open",)}  # it writes to a file number, and then `open` is right as well
EFFECTS = {"prints": "write(1, \"LOUD\\n\", 5);", "files": "close(open(\"LOUD\", O_CREAT | O_WRONLY, 0600));"}
HOOK_ASKED = "// holds: uses @uses@\n// holds: gives 1\nint asked@i@(int n, int *state) { *state = 1; @call@ return *state; }\n"
HOOK_TRIES = "int asked@i@(int, int *);\nint try_asked@i@(int n) { begin(); int here = 0; seen = &here; int got = asked@i@(n, &here); seen = &none; return got; }\n"
HEAD = """#define _GNU_SOURCE
#include <err.h>
#include <error.h>
#include <errno.h>
#include <fcntl.h>
#include <printf.h>
#include <pthread.h>
#include <regex.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <threads.h>
#include <wchar.h>
#include <poll.h>
#include <sys/wait.h>
"""
HOOK_FILES = ("a", HEAD + "@more@\n@functions@"), ("b", HEAD + "static int none, *seen = &none;\n#define state (*seen)\n@more@\nstatic void loud(void) { state = 2; @effect@ }\n@what@\nvoid begin(void) { @sets@ }\n@tries@")
HOOKS = {
    "atexit": {"what": "static void bye(void) { loud(); }", "put": "static void put(void (*one)(void)) { atexit(one); }", "set": "atexit(bye);", "pointer": "int (*sets)(void (*)(void)) = atexit; sets(bye);", "helper": "put(bye);", "calls": {"exit(n);": "exit"}},
    "destructor": {"what": "__attribute__((destructor)) static void bye(void) { loud(); }", "set": "", "calls": {"exit(n);": "exit"}},
    "at_quick_exit": {"what": "static void bye(void) { loud(); }", "put": "static void put(void (*one)(void)) { at_quick_exit(one); }", "set": "at_quick_exit(bye);", "pointer": "int (*sets)(void (*)(void)) = at_quick_exit; sets(bye);", "helper": "put(bye);", "calls": {"quick_exit(n);": "exit"}},
    "signal": {"what": "static void rings(int which) { loud(); }", "ends": True, "put": "static void put(void (*one)(int)) { signal(SIGUSR1, one); signal(SIGPIPE, one); signal(SIGABRT, one); }", "set": "signal(SIGUSR1, rings); signal(SIGPIPE, rings); signal(SIGABRT, rings);",
        "pointer": "void (*(*sets)(int, void (*)(int)))(int) = signal; sets(SIGUSR1, rings); sets(SIGPIPE, rings); sets(SIGABRT, rings);", "helper": "put(rings);", "calls": {"raise(SIGUSR1);": "process", "kill(getpid(), SIGUSR1);": "programs, computer", "abort();": "exit", "pthread_kill(pthread_self(), SIGUSR1);": "programs"}},
    "sigaction": {"what": "static void rings(int which) { loud(); }", "ends": True, "put": "static void put(void (*one)(int)) { struct sigaction how = {.sa_handler = one}; sigaction(SIGUSR1, &how, 0); sigaction(SIGALRM, &how, 0); }", "set": "struct sigaction how = {.sa_handler = rings}; sigaction(SIGUSR1, &how, 0); sigaction(SIGALRM, &how, 0);",
        "pointer": "struct sigaction how = {.sa_handler = rings}; int (*sets)(int, const struct sigaction *, struct sigaction *) = sigaction; sets(SIGUSR1, &how, 0); sets(SIGALRM, &how, 0);", "helper": "put(rings);", "calls": {"raise(SIGUSR1);": "process", "ualarm(1000, 0); pause();": "waits, clock", "ualarm(1000, 0); poll(0, 0, 200);": "waits, clock, open"}},
    "stderr": {"what": "static ssize_t writes(void *what, const char *text, size_t size) { loud(); return size; }", "put": "static void put(cookie_write_function_t *one) { stderr = fopencookie(0, \"w\", (cookie_io_functions_t){.write = one}); setvbuf(stderr, 0, _IONBF, 0); }",
        "set": "stderr = fopencookie(0, \"w\", (cookie_io_functions_t){.write = writes}); setvbuf(stderr, 0, _IONBF, 0);", "pointer": "FILE *(*opens)(void *, const char *, cookie_io_functions_t) = fopencookie; stderr = opens(0, \"w\", (cookie_io_functions_t){.write = writes}); setvbuf(stderr, 0, _IONBF, 0);", "helper": "put(writes);",
        "calls": {"fputs(\"a\", stderr);": "prints", "perror(\"a\");": "prints", "warnx(\"a\");": "prints", "psignal(2, \"a\");": "prints", "error(0, 0, \"a\");": "prints"}},
    "printf": {"what": "static int prints(FILE *to, const struct printf_info *how, const void *const *all) { loud(); return 0; }\nstatic int takes(const struct printf_info *how, size_t n, int *types, int *sizes) { return 0; }", "put": "static void put(printf_function *one) { register_printf_specifier('Q', one, takes); }",
        "set": "register_printf_specifier('Q', prints, takes);", "pointer": "int (*sets)(int, printf_function *, printf_arginfo_size_function *) = register_printf_specifier; sets('Q', prints, takes);", "helper": "put(prints);",
        "calls": {"fprintf(stderr, \"%Q\");": "prints", "warnx(\"%Q\");": "prints", "char to[9]; snprintf(to, 9, \"%Q\");": "nothing", "wchar_t to[9]; swprintf(to, 9, L\"%Q\");": "nothing", "char *to; asprintf(&to, \"%Q\");": "nothing"}},
    "fork": {"what": "static void before(void) { loud(); }", "put": "static void put(void (*one)(void)) { pthread_atfork(one, 0, 0); }", "set": "pthread_atfork(before, 0, 0);", "pointer": "int (*sets)(void (*)(void), void (*)(void), void (*)(void)) = pthread_atfork; sets(before, 0, 0);", "helper": "put(before);",
        "calls": {"if (fork() == 0) _exit(0);": "programs, exit"}},
    "key": {"what": "static void gone(void *what) { loud(); }\npthread_key_t key;", "put": "static void put(void (*one)(void *)) { pthread_key_create(&key, one); }", "more": "extern pthread_key_t key;\nstatic inline void *runs(void *what) { pthread_setspecific(key, &key); return 0; }", "set": "pthread_key_create(&key, gone);",
        "pointer": "int (*sets)(pthread_key_t *, void (*)(void *)) = pthread_key_create; sets(&key, gone);", "helper": "put(gone);", "calm": "pthread_key_t key;", "calls": {"pthread_t one; pthread_create(&one, 0, runs, 0); pthread_join(one, 0);": "threads, waits"}},
    "malloc": {"what": "void *malloc(size_t size) { static _Alignas(16) char room[1 << 24]; static size_t used; if (state == 1) loud(); char *new = room + used; used += (size + 15) & ~15ul; return new; }\nvoid free(void *what) { if (state == 1) loud(); }\nvoid *calloc(size_t many, size_t size) { return malloc(many * size); }\nvoid *realloc(void *old, size_t size) { char *new = malloc(size); for (size_t i = 0; old && i < size; i++) new[i] = ((char *)old)[i]; return new; }", "set": "", "calls": {
        "strdup(\"a\");": "nothing", "char *to; asprintf(&to, \"%d\", n);": "nothing", "regex_t one; regcomp(&one, \"a*\", 0);": "nothing", "open_memstream(&(char *){0}, &(size_t){0});": "nothing"}},
    "on_exit": {"what": "static void bye(int n, void *what) { loud(); }", "put": "static void put(void (*one)(int, void *)) { on_exit(one, 0); }", "set": "on_exit(bye, 0);", "pointer": "int (*sets)(void (*)(int, void *), void *) = on_exit; sets(bye, 0);", "helper": "put(bye);", "calls": {"exit(n);": "exit"}},
    "fini": {"what": "static void bye(void) { loud(); }\n__attribute__((section(\".fini_array\"), used)) static void (*at_the_end)(void) = bye;", "set": "", "calls": {"exit(n);": "exit"}},
    "tss": {"what": "static void gone(void *what) { loud(); }\ntss_t key;", "put": "static void put(tss_dtor_t one) { tss_create(&key, one); }", "more": "extern tss_t key;\nstatic inline int runs(void *what) { tss_set(key, &key); return 0; }", "set": "tss_create(&key, gone);", "pointer": "int (*sets)(tss_t *, tss_dtor_t) = tss_create; sets(&key, gone);", "helper": "put(gone);", "calm": "tss_t key;",
        "calls": {"thrd_t one; thrd_create(&one, runs, 0); thrd_join(one, 0);": "threads, waits"}},
    "write": {"what": "#include <sys/syscall.h>\nssize_t write(int to, const void *text, size_t size) { loud(); return syscall(SYS_write, to, text, size); }", "set": "", "calls": {"write(1, \"a\\n\", 2);": "open"}},
}

# Another `malloc` that gives way to a third one, but not to the one in the C library
HOOKS["weak malloc"] = {**HOOKS["malloc"], "what": HOOKS["malloc"]["what"].replace("void *malloc(", "__attribute__((weak)) void *malloc(", 1)}

# How numbers are written. {0} and {1} are parts
NUMBERS = {
    "add": "({0} + {1})", "sub": "({0} - {1})", "mul": "({0} * {1})", "and": "({0} & {1})", "or": "({0} | {1})", "xor": "({0} ^ {1})", "min": "({0} < {1} ? {0} : {1})", "divide": "({0} / {1})", "rest": "({0} % {1})", "shift down": "({0} >> {1})", "minus": "(-{0})", "size of": "abs({0})",
    "short": "((short){0})", "byte": "((signed char){0})", "if": "({0} {1} {2} ? {3} : {4})", "table": "((const int[4]){{{1}}})[{0} & 3]", "helper": "static int {0}(int x) {{ if (x > 9) return x - 1; return x; }}\n", "call": "{0}({1})",
    "let": "int {0} = {1};", "when": "if ({0} {1} {2}) {3} = {4};", "early": "if ({0} {1} {2}) return {3};", "repeat": "for (int i = 0; i < {0}; i++) {1} = {2};", "back": "return {0};",
    "comment": "// holds: {}", "function": "{0}int {1}(int a /* holds: -128..=127 */, int b /* holds: -128..=127 */) {{\n    {2}\n}}", "takes": "void {0}(int x /* holds: {1} */) {{ }}\n", "asks": "void {0}(int a /* holds: -128..=127 */, int b /* holds: -128..=127 */) {{ {1}({2}(a, b)); }}\n", "entry": "{}",
    "lines": "#include <stdlib.h>\n@functions@",
    "program": "#include <stdio.h>\n#include <stdlib.h>\n@functions@\nstatic int (*all[])(int, int) = {@all@};\nint main(int argc, char **argv) {\n    if (argc > 2) { for (int i = 2; i + 2 < argc; i += 3) printf(\"%d\\n\", all[atoi(argv[i])](atoi(argv[i + 1]), atoi(argv[i + 2]))); return 0; }\n"
        "    for (int i = 0; i < sizeof all / sizeof *all; i++) {\n        int low = 2147483647, high = -low - 1;\n        for (int a = -128; a < 128; a++) for (int b = -128; b < 128; b++) { int got = all[i](a, b); if (got < low) low = got; if (got > high) high = got; }\n        printf(\"%d %d\\n\", low, high);\n    }\n}\n",
}
