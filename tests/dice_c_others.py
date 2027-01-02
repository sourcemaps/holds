"""Random C functions that call a function out of a struct which somebody else may have changed. Each one is put together from blocks: where the struct lies x how its address gets out x who
writes x how that's written x what lets others run x how it's read x through how many helpers. Each runs for real. LOUD is never mentioned by the function or by anything below it, so if it runs,
the answer has to be open. Prints also how many of those where nothing loud ran are known, since saying `open` each time would be no use.
usage: dice_c_others.py HOLDS [functions, 100] [seed] [words that a function's blocks need, such as thread:pipe, or `list` for all blocks]"""
import collections, json, os, random, re, subprocess, sys, moment
from concurrent.futures import ThreadPoolExecutor

HEAD = """#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdarg.h>
#include <semaphore.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
typedef void (*fn)(void);
struct box { long tag; fn run; int done; };
struct wrap { long x; struct box *p; };
struct holder { struct box *in; struct holder *next; };
struct big { int a[3]; struct box inner; };
union word { fn f; uintptr_t n; unsigned half[2]; unsigned char b[8]; };
void quiet(void) {}
void still(void) {}
"""
INPUTS = "fn g, BYTES *bytes, uintptr_t n, int k"
PASS = "g, bytes, n, k"


class Scene:
    def __init__(self, at, pick, wanted):
        self.at, self.pick, self.before, self.setup, self.thread, self.labels, self.inputs, self.given = at, pick, [], [], None, {}, [], []
        self.count, self.wanted = 0, wanted
        self.make()

    def new(self, stem):
        self.count += 1
        return f"{stem}{self.count}_{self.at}"

    def choose(self, what, all):
        """One of these by its name. A wanted name comes first, if it's there."""
        names = [one for one in all if one in self.wanted] or list(all)
        name = self.pick.choice(names)
        self.labels[what] = name
        return all[name]()

    def helper(self, answer, inputs, body):
        name = self.new("h")
        self.before.append(f"static {answer} {name}({inputs}) {{ {body} }}")
        return name

    def hidden(self, text, uses="struct box *b"):
        """The same statement, maybe in a helper of its own, or two."""
        for _ in range(0 if "h->in = b" in text or text == "keep(b);" else self.pick.choice([0, 0, 1, 1, 2])):
            text = f"{self.helper('void', uses + ', ' + INPUTS, text)}({uses.split('*')[-1]}, {PASS});"
        return text

    def box(self):
        """Where it lies: what stands in front, and its address."""
        full = lambda what="quiet": f"{{ 1, {what}, 0 }}"
        def plain():
            self.plain = self.new("plain")
            self.before.append(f"static struct box {self.plain} = {full()};")
            return "", f"&{self.plain}"
        def table():
            plain(); name = self.new("table"); self.before.append(f"static struct box *const {name}[2] = {{ &{self.plain}, &{self.plain} }};")
            return "", f"{name}[k & 1]"
        def constant():
            plain(); name = self.new("fixed"); self.before.append(f"static const struct wrap {name} = {{ 0, &{self.plain} }};")
            return "", f"{name}.p"
        def around():
            plain(); name = self.new("where"); self.before.append(f"static struct box *{name}_in = &{self.plain}; static struct box **const {name} = &{name}_in;")
            return "", f"*{name}"
        made = "struct box *m = malloc(sizeof *m); *m = (struct box)" + full() + "; "
        def handed():
            return "", "(struct box *)((const char *)bytes - offsetof(struct box, run))"
        return self.choose("box", {
            "handed": handed, "local": lambda: (f"struct box a = {full()}; ", "&a"), "inner": lambda: (f"struct big a = {{ {{ 0 }}, {full()} }}; ", "&a.inner"),
            "array": lambda: (f"struct box a[3] = {{ {full()}, {full()}, {full()} }}; ", "&a[k & 1]"), "heap": lambda: (made, "m"),
            "made": lambda: (f"struct box *m = {self.helper('struct box *', 'void', made + 'return m;')}(); ", "m"),
            "into": lambda: (f"struct box *m; {self.helper('void', 'struct box **to', made + '*to = m;')}(&m); ", "m"),
            "plain": plain, "table": table, "constant": constant, "around": around})

    def out(self, same=False):
        """How the address gets out: the statement, and how somebody else finds it then."""
        def kept(ty="struct box *", stem="kept"):
            name = self.new(stem); self.before.append(f"static {ty}{name};"); return name
        def simple(text="{} = b;", find="{}", ty="struct box *"):
            name = kept(ty); return text.replace("{}", name), find.replace("{}", name)
        def by_input(deep):
            name = kept("struct holder ", "around")
            if deep:
                self.before.append(f"static struct holder {name}_2;"); self.setup.append(f"{name}.next = &{name}_2;")
            where = "h->next->in" if deep else "h->in"
            return f"{self.helper('void', 'struct holder *h, struct box *b', f'{where} = b;')}(&{name}, b);", f"{name}{'_2' if deep else ''}.in"
        def own(how):
            """Only something of its own has the address, and it gets written through that."""
            name = self.new("own"); put = self.helper("void", "struct holder *h, struct box *b", "h->in = b;")
            if how == "both":
                return f"struct holder {name} = {{ 0 }}, {name}_2 = {{ 0 }}; {self.helper('void', 'struct holder *x, struct holder *y, struct box *b', 'x->in = b; y->in = x->in;')}(&{name}, &{name}_2, b);", f"{name}_2.in"
            if how == "deep": return f"struct holder {name}_2 = {{ 0 }}, {name} = {{ 0, &{name}_2 }}; {self.helper('void', 'struct holder *h, struct box *b', 'h->next->in = b;')}(&{name}, b);", f"{name}.next->in"
            return f"struct holder {name} = {{ 0 }}; {put}(&{name}, b);", f"{name}.in"
        def more():
            name = kept(); return f"{self.helper('void', 'int many, ...', f'va_list all; va_start(all, many); {name} = va_arg(all, struct box *); va_end(all);')}(1, b);", name
        def specific():
            name = self.new("key"); self.before.append(f"static pthread_key_t {name};"); self.setup.append(f"pthread_key_create(&{name}, 0);")
            return f"pthread_setspecific({name}, b);", f"pthread_getspecific({name})"
        def by_callback():
            text, find = simple(); keeps = self.helper("void", "struct box *b", text)
            return f"{self.helper('void', 'void (*f)(struct box *), struct box *b', 'f(b);')}({keeps}, b);", find
        def by_context():
            name = kept("struct holder ", "around"); keeps = self.helper("void", "void *c, struct box *b", "((struct holder *)c)->in = b;")
            return f"{self.helper('void', 'void (*f)(void *, struct box *), void *c, struct box *b', 'f(c, b);')}({keeps}, &{name}, b);", f"{name}.in"
        def whole(how):
            """The struct itself lives in a helper that gets the place, or the function that keeps it."""
            if how == "input":
                name = kept("struct holder ", "around"); self.inputs.append("struct holder *h"); self.given.append(f"&{name}")
                return "h->in = b;", f"{name}.in"
            text, find = simple(); self.inputs.append("void (*keep)(struct box *)"); self.given.append(self.helper("void", "struct box *b", text))
            return "keep(b);", find
        def text():
            name = kept("char ", "text"); self.before[-1] = f"static char {name}[40];"
            find = self.helper("struct box *", "void", f"void *p = 0; if (sscanf({name}, \"%p\", &p) != 1) return 0; return p;")
            return f"snprintf({name}, 40, \"%p\", (void *)b);", f"{find}()"
        bits = "uintptr_t r = 0, x = (uintptr_t)b; for (int j = 0; j < 64; j++) if (x >> j & 1) r |= (uintptr_t)1 << j; {} = r;"
        inside = {"own": lambda: own(""), "own_deep": lambda: own("deep"), "own_both": lambda: own("both"), "specific": specific} if same else {}
        return self.choose("out", {
            **inside, "varargs": more, "global": simple, "holder": lambda: simple("{}.in = b;", "{}.in", "struct holder "), "input": lambda: by_input(False), "input2": lambda: by_input(True),
            "callback": by_callback, "context": by_context, "whole_input": lambda: whole("input"), "whole_callback": lambda: whole("callback"),
            "number": lambda: simple("{} = (uintptr_t)b;", "(struct box *){}", "uintptr_t "), "xor": lambda: simple("{} = (uintptr_t)b ^ 85;", "(struct box *)({} ? {} ^ 85 : 0)", "uintptr_t "),
            "shift": lambda: simple("{} = (uintptr_t)b >> 3;", "(struct box *)({} << 3)", "uintptr_t "), "bits": lambda: simple(bits, "(struct box *){}", "uintptr_t "),
            "bytes": lambda: simple("memcpy(&{}, &b, sizeof b);"), "loop": lambda: simple("for (int j = 0; j < 8; j++) ((char *)&{})[j] = ((char *)&b)[j];"),
            "atomic": lambda: simple("atomic_store(&{}, b);", "atomic_load(&{})", "_Atomic(struct box *) "), "exchange": lambda: simple("atomic_exchange(&{}, b);", "atomic_load(&{})", "_Atomic(struct box *) "),
            "copy": lambda: simple("struct holder y = { b, 0 }; {} = y;", "{}.in", "struct holder "),
            "list": lambda: simple("struct holder *y = malloc(sizeof *y); y->in = b; y->next = {}; {} = y;", "({} ? {}->in : 0)", "struct holder *"),
            "place": lambda: simple("{} = &b->run;", "({} ? (struct box *)((char *){} - offsetof(struct box, run)) : 0)", "fn *"), "text": text})

    def write(self, to, what):
        """How a function gets written into that box."""
        w = f"union word w; w.f = {what};"
        bits = f"uintptr_t r = 0, x = (uintptr_t){what}; for (int j = 0; j < 64; j++) if (x >> j & 1) r |= (uintptr_t)1 << j;"
        return "{ " + self.written(to, what, w, bits) + " }"

    def written(self, to, what, w, bits):
        return self.choose("how", {
            "whole": lambda: f"{to}->run = {what};", "halves": lambda: f"{w} ((unsigned *)&{to}->run)[0] = w.half[0]; ((unsigned *)&{to}->run)[1] = w.half[1];",
            "bytes": lambda: f"{w} for (int j = 0; j < 8; j++) ((unsigned char *)&{to}->run)[j] = w.b[j];", "memcpy": lambda: f"fn v = {what}; memcpy(&{to}->run, &v, sizeof v);",
            "struct": lambda: f"struct box v = {{ 2, {what}, {to}->done }}; *{to} = v;", "number": lambda: f"*(uintptr_t *)&{to}->run = (uintptr_t){what};",
            "xored": lambda: f"uintptr_t x = (uintptr_t){what} ^ 77; *(uintptr_t *)&{to}->run = x ^ 77;", "rebuilt": lambda: f"{bits} {to}->run = (fn)r;",
            "helper": lambda: f"{self.helper('void', 'fn *to, fn v', '*to = v;')}(&{to}->run, {what});", "swap": lambda: f"fn v = {what}; {self.helper('void', 'fn *x, fn *y', 'fn z = *x; *x = *y; *y = z;')}(&{to}->run, &v);",
            "atomically": lambda: f"__atomic_store_n(&{to}->run, {what}, __ATOMIC_SEQ_CST);"})

    def value(self):
        """Where the function comes from that gets written. The last ones are known, so nothing loud can come of them."""
        def spare():
            name = self.new("spare"); self.before.append(f"static fn {name} = quiet;"); self.setup.append(f"{name} = loud;"); return name
        return self.choose("value", {"given": lambda: "g", "number_given": lambda: "(fn)n", "from_bytes": lambda: "*(const fn *)bytes", "global": spare, "known": lambda: "still"})

    def read(self):
        """How the function gets called that lies in there."""
        call = lambda text="b->run();", inputs="struct box *b": self.helper("void", inputs, text)
        def wrapped(text, inputs):
            return f"struct wrap y = {{ 0, b }}; {self.helper('void', inputs, text)}({'&y' if '*w' in inputs else 'y'});"
        def once():
            name = self.new("once"); self.before.append(f"static pthread_once_t {name} = PTHREAD_ONCE_INIT;"); return f"pthread_once(&{name}, b->run);"
        def by_copy_of_constant():
            name = self.new("fixed"); self.before.append(f"static const struct wrap {name} = {{ 5, 0 }};"); return f"struct wrap y = {name}; y.p = b; {call('w->p->run();', 'struct wrap *w')}(&y);"
        return self.choose("read", {
            "direct": lambda: "b->run();", "variable": lambda: "fn f = b->run; f();", "copied": lambda: "struct box c = *b; c.run();", "memcpied": lambda: "struct box c; memcpy(&c, b, sizeof c); c.run();",
            "called": lambda: f"{call()}(b);", "wrapped": lambda: wrapped("w->p->run();", "struct wrap *w"), "wrapped_by_value": lambda: wrapped("w.p->run();", "struct wrap w"),
            "by_value": lambda: f"{call('b.run();', 'struct box b')}(*b);", "applied": lambda: f"{self.helper('void', 'void (*f)(struct box *), struct box *b', 'f(b);')}({call()}, b);",
            **({"straight": lambda: f"struct box c = *{self.address}; c.run();", "straight_call": lambda: f"({self.address})->run();"} if self.address else {}),
            "once": once, "number": lambda: "uintptr_t x; memcpy(&x, &b->run, sizeof x); ((fn)x)();", "union": lambda: "union word w; w.n = *(uintptr_t *)&b->run; w.f();",
            "number_address": lambda: f"{call('union word w; w.n = *p; w.f();', 'uintptr_t *p')}((uintptr_t *)&b->run);", "array": lambda: "fn all[2] = { quiet, b->run }; all[k & 1]();",
            "chosen": lambda: "fn f = k ? b->run : quiet; f();", "answered": lambda: f"{self.helper('fn', 'struct box *b', 'return b->run;')}(b)();",
            "place": lambda: f"{call('(*f)();', 'fn *f')}(&b->run);", "two": lambda: f"struct box *y = b, **z = &y; {call('(*z)->run();', 'struct box **z')}(z);", "of_constant": by_copy_of_constant,
            "halves": lambda: "union word w; w.half[0] = ((unsigned *)&b->run)[0]; w.half[1] = ((unsigned *)&b->run)[1]; w.f();", "loop": lambda: "union word w; for (int j = 0; j < 8; j++) w.b[j] = ((unsigned char *)&b->run)[j]; w.f();"})

    def waits(self, find):
        """Another thread writes it: what this function waits with until it's done, and what the other one does when it's done."""
        def held(ty, begin=""):
            name = self.new("w"); self.before.append(f"static {ty} {name}{begin};"); return name
        self.lock = held("pthread_mutex_t", " = PTHREAD_MUTEX_INITIALIZER")
        def sem():
            name = held("sem_t"); self.setup.append(f"sem_init(&{name}, 0, 0);"); return f"sem_wait(&{name});", f"sem_post(&{name});"
        def pipe(how):
            name = held("int", "[2]"); self.setup.append(f"if (pipe({name})) _exit(9);")
            return ({"pipe": f"char c; if (read({name}[0], &c, 1) != 1) return;", "file": f"FILE *y = fdopen({name}[0], \"r\"); if (fgetc(y) < 0) return;"})[how], f"if (write({name}[1], \"x\", 1) != 1) _exit(9);"
        def flag():
            name = held("atomic_int"); return f"while (!atomic_load(&{name})) {{}}", f"atomic_store(&{name}, 1);"
        def fence():
            name = held("atomic_int"); return f"while (!atomic_load_explicit(&{name}, memory_order_relaxed)) {{}} atomic_thread_fence(memory_order_acquire);", f"atomic_thread_fence(memory_order_release); atomic_store_explicit(&{name}, 1, memory_order_relaxed);"
        def barrier():
            name = held("pthread_barrier_t"); self.setup.append(f"pthread_barrier_init(&{name}, 0, 2);"); return f"pthread_barrier_wait(&{name});", f"END pthread_barrier_wait(&{name});"
        def cond():
            name = held("pthread_cond_t", " = PTHREAD_COND_INITIALIZER")
            return f"pthread_mutex_lock(&{self.lock}); while (!b->done) pthread_cond_wait(&{name}, &{self.lock}); pthread_mutex_unlock(&{self.lock});", f"pthread_cond_signal(&{name});"
        def rwlock():
            name = held("pthread_rwlock_t", " = PTHREAD_RWLOCK_INITIALIZER"); self.lock = None; self.rwlock = name
            return f"for (;;) {{ pthread_rwlock_rdlock(&{name}); int d = b->done; pthread_rwlock_unlock(&{name}); if (d) break; }}", ""
        def join():
            name = held("pthread_t"); self.joined = name; return f"pthread_join({name}, 0);", ""
        def spin():
            name = held("atomic_flag", " = ATOMIC_FLAG_INIT"); flagged = held("int")
            return f"for (;;) {{ while (atomic_flag_test_and_set(&{name})) {{}} int d = {flagged}; atomic_flag_clear(&{name}); if (d) break; }}", f"END while (atomic_flag_test_and_set(&{name})) {{}} {flagged} = 1; atomic_flag_clear(&{name});"
        poll = lambda: (f"for (;;) {{ pthread_mutex_lock(&{self.lock}); int d = b->done; pthread_mutex_unlock(&{self.lock}); if (d) break; }}", "")
        slept = lambda: (f"usleep(60000); pthread_mutex_lock(&{self.lock}); pthread_mutex_unlock(&{self.lock});", "")
        return self.choose("wait", {"mutex": poll, "sem": sem, "pipe": lambda: pipe("pipe"), "file": lambda: pipe("file"), "flag": flag, "fence": fence, "barrier": barrier, "cond": cond, "rwlock": rwlock, "join": join, "spin": spin, "slept": slept})

    def make(self):
        self.joined = self.signal = None
        begin, address = self.box()
        self.address = "" if begin else address
        steps = []
        is_plain = self.labels["box"] in ("plain", "table", "constant", "around")
        def thread():
            text, find = self.out(); wait, tell = self.waits(find); write = self.write("q", "loud")
            lock, unlock = (f"pthread_mutex_lock(&{self.lock});", f"pthread_mutex_unlock(&{self.lock});") if self.lock else (f"pthread_rwlock_wrlock(&{self.rwlock});", f"pthread_rwlock_unlock(&{self.rwlock});")
            after = tell[4:] if tell.startswith("END ") else ""; tell = "" if after else tell
            self.thread = f"for (;;) {{ {lock} struct box *q = {find}; if (q) {{ {write} q->done = 1; {tell} {unlock} {after} return 0; }} {unlock} sched_yield(); }}"
            if self.pick.random() < .5: text = self.hidden(text)
            steps.append(f"{lock} {text} {unlock}")
            steps.append(self.hidden(wait) if "return;" not in wait else wait)
        def callee():
            text, find = self.out(True); what = self.value(); is_own = self.labels["out"].startswith("own")
            name = self.helper("void", ("struct box *q, " if is_own else "") + INPUTS, (f"" if is_own else f"struct box *q = {find}; ") + self.write("q", what))
            steps.append(text if is_own else self.hidden(text)); steps.append(f"{name}({find + ', ' if is_own else ''}{PASS});")
        def itself():
            text, find = self.out(True); steps.append(text if self.labels["out"].startswith("own") else self.hidden(text)); steps.append(f"struct box *q = {find}; {self.write('q', self.value())}")
        def twice():
            """It gets out in two ways, and gets written through one of them."""
            text, find = self.out(); more, _ = self.out(); steps.append(self.hidden(more)); steps.append(self.hidden(text)); steps.append(f"struct box *q = {find}; {self.write('q', self.value())}")
        def callback():
            what = self.value(); sets = self.helper("void", "struct box *b, " + INPUTS, self.write("b", what)); self.labels["out"] = "-"
            steps.append(f"{self.helper('void', f'void (*f)(struct box *, {INPUTS}), struct box *b, {INPUTS}', f'f(b, {PASS});')}({sets}, b, {PASS});")
        def lent():
            what = self.value(); self.labels["out"] = "-"; steps.append(self.hidden(self.write("b", what)))
        def outsider():
            self.labels["out"] = "-"
            def pipe():
                name = self.new("pipe"); self.before.append(f"static int {name}[2];"); self.setup.append(f"fn v = loud; if (pipe({name}) || write({name}[1], &v, 8) != 8) _exit(9);"); return f"if (read({name}[0], &b->run, 8) != 8) return;"
            steps.append(self.hidden(self.choose("how", {
                "strncpy": lambda: "strncpy((char *)&b->run, (const char *)bytes, 8);", "memccpy": lambda: "memccpy(&b->run, bytes, 255, 8);", "strcpy": lambda: "strcpy((char *)&b->run, (const char *)bytes);", "memmove": lambda: "memmove(&b->run, bytes, 8);",
                "snprintf": lambda: "snprintf((char *)&b->run, 8, \"%s\", (const char *)bytes);", "stpcpy": lambda: "stpcpy((char *)&b->run, (const char *)bytes);", "read": pipe,
                "sscanf": lambda: (self.setup.append(f"snprintf(digits_{self.at}, 40, \"%lx\", (unsigned long)loud);"), self.before.append(f"static char digits_{self.at}[40];"), f"sscanf(digits_{self.at}, \"%lx\", (unsigned long *)&b->run);")[2],
                "strtoul": lambda: (self.setup.append(f"snprintf(digits_{self.at}, 40, \"%lx\", (unsigned long)loud);"), self.before.append(f"static char digits_{self.at}[40];"), f"b->run = (fn)strtoul(digits_{self.at}, 0, 16);")[2]})))
        def before():
            self.labels["out"] = "-"; self.setup.append(f"struct box *q = &{self.plain}; {self.write('q', 'loud')}")
        def nobody():
            text, _ = self.out(); steps.append(self.hidden(text))
        def started():
            """A thread that it starts itself writes it."""
            self.labels["out"] = "-"; name = self.new("spare"); self.before.append(f"static fn {name} = quiet;"); self.setup.append(f"{name} = loud;")
            does = self.helper("void *", "void *arg", f"struct box *b = arg; {self.write('b', name)} return 0;")
            steps.append(f"pthread_t t; pthread_create(&t, 0, {does}, b); pthread_join(t, 0);")
        def signalled():
            text, find = self.out(); self.thread = None; self.signal = f"static fn loud_{self.at}; static void on_{self.at}(int s) {{ (void)s; struct box *q = {find}; if (q) {self.write('q', f'loud_{self.at}')} }}"
            self.setup.append(f"loud_{self.at} = loud; signal(SIGUSR1, on_{self.at});"); steps.append(self.hidden(text)); steps.append(self.hidden(self.choose("wait", {"raise": lambda: "raise(SIGUSR1);", "kill": lambda: "pthread_kill(pthread_self(), SIGUSR1);", "getpid": lambda: "kill(getpid(), SIGUSR1);"})))
        def late():
            """A thread that it starts itself reads it, and by then it has been changed."""
            self.lock = self.new("w"); self.before.append(f"static pthread_mutex_t {self.lock} = PTHREAD_MUTEX_INITIALIZER;"); self.labels["out"] = "-"
            poll = f"for (;;) {{ pthread_mutex_lock(&{self.lock}); int d = b->done; pthread_mutex_unlock(&{self.lock}); if (d) break; }}"
            runs = self.helper("void *", "void *arg", f"struct box *b = arg; int k = 1; (void)k; {poll} {{ {self.read()} }} return 0;")
            start = self.pick.choice([f"pthread_create(&t, 0, {runs}, b);", f"{self.helper('void', 'pthread_t *t, struct box *b', f'pthread_create(t, 0, {runs}, b);')}(&t, b);"])
            steps.append(f"pthread_t t; {start} pthread_mutex_lock(&{self.lock}); {self.write('b', self.value())} b->done = 1; pthread_mutex_unlock(&{self.lock}); pthread_join(t, 0);")
        ways = {"before": before} if is_plain else {"thread": thread, "callee": callee, "itself": itself, "twice": twice, "callback": callback, "lent": lent, "outsider": outsider, "nobody": nobody, "late": late, "started": started, "signal": signalled}
        if self.labels["box"] == "handed": ways = {"nobody": nobody}
        self.choose("who", ways)
        if self.labels["who"] != "late":
            read = self.read()
            steps.append(self.hidden(read))
        text = f"{begin}struct box *b = {address}; " + " ".join(f"{{ {one} }}" if self.pick.random() < .5 and not one.startswith(("struct box *q", "struct holder own")) else one for one in steps)
        depth = self.pick.choice([0, 0, 1, 2]) if not self.inputs else 1
        for at in range(depth):
            more, given = (", ".join(self.inputs + [INPUTS]), ", ".join(self.given + [PASS])) if at == 0 and self.inputs else (INPUTS, PASS)
            text = f"{self.helper('void', more, text)}({given});"
        self.labels["deep"] = str(depth)
        ty = self.pick.choice(["const char", "const char", "const void", "const uintptr_t", "const unsigned", "const fn"])
        self.text = ("\n".join(self.before) + f"\n// holds: uses nothing\nvoid f_{self.at}({INPUTS}) {{ {text} }}\n").replace("BYTES", ty) + self.around()

    def word(self):
        return " ".join(f"{one}:{self.labels[one]}" for one in ("box", "who", "out", "how", "value", "wait", "read", "deep") if one in self.labels)

    def around(self):
        """What the others do, in the same file: before it runs, and beside it. They get the loud one as an input, or as what a thread begins with."""
        others = f"{self.signal}\n" if self.signal else f"void *other_{self.at}(void *arg) {{ fn loud = (fn)arg; {self.thread} }}\n" if self.thread else ""
        return f"{others}void begin_{self.at}(fn loud) {{ {' '.join('{ %s }' % one for one in self.setup)} (void)loud; }}\n"

    def runner(self):
        start = f"pthread_t t; pthread_create(&t, 0, other_{self.at}, (void *)loud);" + (f" {self.joined} = t;" if self.joined else "") if self.thread else ""
        return f"static void main_{self.at}(void) {{ begin_{self.at}(loud); {start} struct {{ fn f; long end; }} v = {{ loud, 0 }}; f_{self.at}(loud, (void *)&v, (uintptr_t)loud, 1); }}\n"


def compiles(folder, scenes):
    """Those that the compiler takes."""
    def one(scene):
        path = f"{folder}/one_{scene.at}.c"
        open(path, "w").write(HEAD + scene.text + "static void loud(void) {}\n" + scene.runner())
        done = subprocess.run(["clang", "-w", "-fsyntax-only", path], capture_output=True, text=True); os.remove(path)
        return done.stderr
    with ThreadPoolExecutor(8) as pool: said = list(pool.map(one, scenes))
    bad = [(scene, text) for scene, text in zip(scenes, said) if text]
    if bad: print(f"{len(bad)} don't compile, such as {bad[0][0].word()}:\n{bad[0][1][:700]}\n{bad[0][0].text}")
    return [scene for scene, text in zip(scenes, said) if not text]


def main():
    holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 100
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed); wanted = set(re.split(r"[:\s]+", " ".join(sys.argv[4:]))) - {""}
    with moment.folder("c-others") as folder:
        scenes = compiles(folder, [Scene(at, pick, wanted) for at in range(count)])
        code = HEAD + "".join(one.text for one in scenes)
        os.makedirs(folder + "/run"); os.makedirs(folder + "/ask"); open(folder + "/ask/a.c", "w").write(code)
        cases = " ".join(f"case {one.at}: main_{one.at}(); break;" for one in scenes)
        open(folder + "/run/a.c", "w").write(code + "static void loud(void) { if (write(1, \"LOUD\", 4) != 4) _exit(9); }\n" + "".join(one.runner() for one in scenes)
            + f"int main(int many, char **say) {{ (void)many; alarm(4); switch (atoi(say[1])) {{ {cases} }} _exit(0); }}\n")
        subprocess.run(["clang", "-w", "-O0", "-pthread", "a.c", "-o", "a"], cwd=folder + "/run", check=True)
        def run(one):
            try: done = subprocess.run([folder + "/run/a", str(one.at)], capture_output=True, timeout=20)
            except subprocess.TimeoutExpired: return "hangs"
            return "loud" if b"LOUD" in done.stdout else "quiet" if done.returncode == 0 else f"ends with {done.returncode}"
        with ThreadPoolExecutor(8) as pool: ran = list(pool.map(run, scenes))
        said = subprocess.run([holds, "check", "--json", folder + "/ask/a.c"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
        answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
        tally, wrong, lost = collections.Counter(), [], collections.Counter()
        for one, what in zip(scenes, ran):
            answer = answers.get(f"f_{one.at}")
            if answer is None: wrong.append((one, "no answer", what)); continue
            is_open = bool(answer["open"]) or "prints" in answer["needs"]
            tally[f"{what if what in ('loud', 'quiet') else 'breaks'}, {'open' if is_open else 'known'}"] += 1
            if what == "loud" and not is_open: wrong.append((one, f"kept with {answer['needs']}", what))
            if what == "quiet" and is_open: lost[one.word()] += 1
            if what not in ("loud", "quiet") and os.environ.get("SHOW"): print(what, one.word(), "\n" + one.text)
        for one, why, _ in wrong[:int(os.environ.get("MOST", 3))]: print(f"WRONG: f_{one.at} {why}, but LOUD ran: {one.word()}\n{one.text}{one.runner()}")
        for one, _, _ in wrong: print("wrong with", one.word())
        if os.environ.get("LOST"): print("\n".join(f"open, and nothing loud ran: {one}" for one in lost))
        print(f"seed {seed}: {len(scenes)} functions, {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items())))
        sys.exit(bool(wrong))


if __name__ == "__main__": main()
