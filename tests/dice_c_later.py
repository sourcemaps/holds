"""What reaches a function of the project over a detour through the library: hooks that somebody has handed over before (`atexit`, `fopencookie`, `signal`, an own
`malloc`, ..), set up in all kinds of ways and places, also in a file that the compiler can't read; and addresses that come out of a file, a socket or the environment,
get copied by the library, and then get called. Each `f` may use everything, so it's `kept` as soon as it isn't open. The truth: it runs, and `loud` says whether it was called.
usage: dice_c_later.py HOLDS [projects, 20] [seed]    WRONG: `kept`, and a function of the project was called that no answer mentions; or no answer at all."""
import collections, json, os, random, re, subprocess, sys, tempfile

holds, count, seed = os.path.abspath(sys.argv[1]), int((sys.argv[2:] or [20])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
pick = random.Random(seed)
ALL = "clock, random, environment, arguments, folder, user, files, network, programs, threads, computer, terminal, keyboard, prints, process, exit, waits, open"
HEAD = """#define _GNU_SOURCE
#include <arpa/inet.h>
#include <ctype.h>
#include <dirent.h>
#include <err.h>
#include <errno.h>
#include <error.h>
#include <fcntl.h>
#include <getopt.h>
#include <glob.h>
#include <iconv.h>
#include <malloc.h>
#include <netdb.h>
#include <printf.h>
#include <pthread.h>
#include <pty.h>
#include <regex.h>
#include <search.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <threads.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
typedef void (*fn)(void);
void loud(void); void quiet(void);
extern FILE *own; extern pthread_key_t key; extern tss_t key2; extern char *bad[]; extern int twin[2];
static inline void *sets_key(void *p) { pthread_setspecific(key, twin); tss_set(key2, twin); return p; }
static inline int sets_key2(void *p) { pthread_setspecific(key, twin); tss_set(key2, twin); return 0; }
static inline void *sleeps(void *p) { sets_key(p); for (;;) pause(); return p; }
"""
SELF = "extern __thread int is_in; "
COOKIE = "(cookie_io_functions_t){.read = c_read, .write = c_write, .close = c_close}"
# The name of the library's function, what it gets, and what has to stand in front of it. What `loud` gets called by is a `static` function there
HOOKS = {
    "streams": [("fopencookie", f'(0, "r+", {COOKIE})', "own = "), ("fopencookie", f'(0, "w", {COOKIE})', "stdout = "), ("fopencookie", f'(0, "w", {COOKIE})', "stderr = "), ("fopencookie", f'(0, "r", {COOKIE})', "stdin = ")],
    "prints": [("register_printf_specifier", "('d', p_out, p_size)", ""), ("register_printf_function", "('s', p_out, p_old)", ""), ("register_printf_specifier", "('f', p_out, p_size)", "")],
    "end": [("atexit", "(h_none)", ""), ("on_exit", "(h_two, 0)", ""), ("at_quick_exit", "(h_none)", "")],
    "signals": [("signal", "(SIGUSR1, h_one)", ""), ("sigaction", "(SIGUSR1, &(struct sigaction){.sa_handler = h_one}, 0)", ""), ("sigset", "(SIGUSR1, h_one)", ""), ("signal", "(SIGALRM, h_one)", ""), ("signal", "(SIGABRT, h_one)", ""), ("__sysv_signal", "(SIGUSR1, h_one)", ""), ("sysv_signal", "(SIGUSR1, h_one)", "")],
    "threads": [("pthread_key_create", "(&key, h_place)", "", "; pthread_setspecific(key, twin);"), ("tss_create", "(&key2, h_place)", "", "; tss_set(key2, twin);")],
    # The thread that ends is another one
    "keys": [("pthread_key_create", "(&key, h_place)", ""), ("tss_create", "(&key2, h_place)", "")],
    "forks": [("pthread_atfork", "(h_none, 0, 0)", ""), ("pthread_atfork", "(0, 0, h_none)", "")],
    "names": [("error_print_progname", " = h_none", "")],
}
HANDLERS = """static void h_none(void) { loud(); }
static void h_one(int n) { loud(); }
static void h_two(int n, void *p) { loud(); }
static void h_place(void *p) { loud(); }
static ssize_t c_read(void *c, char *b, size_t n) { loud(); return 0; }
static ssize_t c_write(void *c, const char *b, size_t n) { loud(); return n; }
static int c_close(void *c) { loud(); return 0; }
static int p_out(FILE *f, const struct printf_info *i, const void *const *a) { loud(); return 0; }
static int p_size(const struct printf_info *i, size_t n, int *a, int *s) { if (n) a[0] = PA_INT, s[0] = sizeof(int); return 1; }
static int p_old(const struct printf_info *i, size_t n, int *a) { if (n) a[0] = PA_STRING; return 1; }
"""
MALLOC = """extern void *__libc_malloc(size_t); extern void __libc_free(void *); extern void *__libc_realloc(void *, size_t); extern void *__libc_calloc(size_t, size_t);
WEAK void *malloc(size_t n) { loud(); return __libc_malloc(n); }
WEAK void free(void *p) { if (p) loud(); __libc_free(p); }
WEAK void *realloc(void *p, size_t n) { loud(); return __libc_realloc(p, n); }
WEAK void *calloc(size_t n, size_t m) { loud(); return __libc_calloc(n, m); }
"""
# Other ways to have a function with that name. `loud` gets called just the same
MALLOCS = [MALLOC, MALLOC, "#define OWN_(ret, name, ...) ret name(__VA_ARGS__)\n" + re.sub(r"WEAK (void \*?)(\w+)\((.*?)\) \{", r"WEAK OWN_(\1, \2, \3) {", MALLOC), "#define OWN_(a, b) a ## b\n" + re.sub(r"WEAK (void \*?)(\w\w)(\w+)\(", r"WEAK \1OWN_(\2, \3)(", MALLOC),
    re.sub(r"WEAK (void \*?)(\w+)\((.*?)\) \{", r'\1my_\2(\3) __asm__("\2");\n\1my_\2(\3) {', MALLOC), re.sub(r"WEAK (void \*?)(\w+)(\(.*?\)) (\{.*\})", r'\1my_\2\3 \4\nextern __typeof__(my_\2) \2 __attribute__((alias("my_\2")));', MALLOC)]
def hook():
    """The code that sets up one of them, what has to stand outside of it, what the compiler gets told, and a header."""
    kind = pick.choice([*HOOKS, "signals", "streams", "malloc", "none"])
    if kind == "none": return kind, "", "", [], ""
    if kind == "malloc": return kind, "", pick.choice(MALLOCS).replace("WEAK", pick.choice(["", "", "__attribute__((weak))"])), [], ""
    name, args, before, *behind = pick.choice(HOOKS[kind])
    behind = "".join(behind) or ";"
    if kind == "names": return kind, pick.choice(["error_print_progname = h_none;", "void (**p)(void) = &error_print_progname; *p = h_none;"]), "", [], ""
    form, half = pick.randrange(11), pick.randrange(1, len(name))
    code, top, *told = [
        (f"{before}{name}{args}{behind}", ""),
        (f"__typeof__({name}) *p = {name}; {before}p{args}{behind}", ""),
        (f"{before}way.it{args}{behind}", f"static const struct {{ int n; __typeof__({name}) *it; }} way = {{1, {name}}};\n"),
        (f"{before}DO({name}){args}{behind}", "#define DO(x) x\n"),
        (f"__typeof__({name}) *volatile p = &{name}; {before}(*p){args}{behind}", ""),
        (f"__typeof__({name}) *p; void *q = (void *){name}; memcpy(&p, &q, sizeof p); {before}p{args}{behind}", ""),
        (f"{before}PUT({name[:half]}, {name[half:]}){args}{behind}", "#define PUT(a, b) a ## b\n"),
        (f"{before}PUT({name[half:]}){args}{behind}", f"#define PUT2(b) {name[:half]} ## b\n#define PUT(b) PUT2(b)\n"),
        (f"{before}HOOK_{args}{behind}", "", [f"-DHOOK_={name}"], ""),
        (f"{before}HOOK_{args}{behind}", "#include HOOKS_H\n", ['-DHOOKS_H="hooks.h"'], f"#define HOOK_ {name}\n"),
        (f"{before}other_{args}{behind}", f'extern __typeof__({name}) other_ __asm__("{name}");\n'),
    ][form]
    return kind, code, top, *(told or [[], ""])

# They may set something off. `STREAM` is one of several streams
USERS = {
    "streams": ['fputs("a", STREAM);', "fflush(0);", "fflush(STREAM);", 'fprintf(STREAM, "a%d", k);', "fputc('a', STREAM);", "getc(STREAM);", "fclose(STREAM);", "rewind(STREAM);", 'perror("a");', 'psignal(2, "a");', "fcloseall();", 'warn("a");',
        'error(0, 0, "a");', "char *p = 0; size_t n = 0; getline(&p, &n, STREAM);", 'fwprintf(STREAM, L"a");', "putw(k, STREAM);", 'printf("%d\\n", k); fflush(stdout);', 'puts("a");', "getchar();", 'int n; if (scanf("%d", &n) == 1) k = n;', "exit(0);", "putwchar(L'a');",
        "char b[9]; fread(b, 1, 9, STREAM);", "herror(\"a\");", "getopt(2, bad, \"a\");", 'freopen("/dev/null", "w", STREAM);', "malloc_stats();", "ungetc(1, STREAM); fseek(STREAM, 0, SEEK_END);"],
    "prints": ['char b[99]; snprintf(b, 99, "%d", k);', 'char b[99]; sprintf(b, "%s", "a");', "struct tm m = {0}; asctime(&m);", "time_t t = 0; ctime(&t);", 'char *p; if (asprintf(&p, "%d", k) > 0) free(p);', 'dprintf(1, "%d", k);', "struct in_addr i = {0}; inet_ntoa(i);",
        'char b[99]; gcvt(1.5, 3, b);', 'char b[99]; strfromd(b, 99, "%f", 1.5);', "malloc_stats();", 'wchar_t b[99]; swprintf(b, 99, L"%d", k);', 'printf("%d", k);', 'warnx("%s", "a");', "char b[99]; inet_neta(9, b, 99);"],
    "end": ["exit(0);", "pthread_exit(0);", "quick_exit(0);", 'err(1, "a");', 'error(1, 0, "a");', "thrd_exit(0);", "_exit(0);", "errx(k, \"a\");"],
    "signals": ["raise(SIGUSR1);", "kill(getpid(), SIGUSR1);", "abort();", "alarm(1); raise(SIGALRM);", "sigqueue(getpid(), SIGUSR1, (union sigval){0});", "pthread_kill(pthread_self(), SIGUSR1);", "gsignal(SIGUSR1);", "tgkill(getpid(), gettid(), SIGUSR1);", "ualarm(1, 0); pause();",
        "sigset_t s; sigfillset(&s); sigprocmask(SIG_BLOCK, &s, 0);", "sigset_t s; sigemptyset(&s); alarm(1); sigsuspend(&s);", "killpg(0, SIGUSR1);", "syscall(SYS_kill, getpid(), SIGUSR1);", "setitimer(ITIMER_REAL, &(struct itimerval){.it_value = {0, 1}}, 0); pause();"],
    "threads": ["pthread_exit(0);", "thrd_exit(0);", "pthread_t t; if (!pthread_create(&t, 0, (void *(*)(void *))quiet_place, 0)) pthread_join(t, 0);"],
    "keys": ["pthread_t t; if (!pthread_create(&t, 0, sets_key, 0)) pthread_join(t, 0);", "thrd_t t; if (!thrd_create(&t, sets_key2, 0)) thrd_join(t, 0);", "pthread_t t; if (!pthread_create(&t, 0, sleeps, 0)) { usleep(3000); pthread_cancel(t); pthread_join(t, 0); }", "sets_key(0); pthread_exit(0);",
        "pthread_t t; if (!pthread_create(&t, 0, sets_key, 0)) { pthread_detach(t); usleep(5000); }"],
    "forks": ["if (!fork()) _exit(0);", "int m; if (!forkpty(&m, 0, 0, 0)) _exit(0);", 'system("true");', "if (!daemon(1, 1)) _exit(0);", "if (!vfork()) _exit(0);"],
    "names": ['error(0, 0, "a");', 'error_at_line(0, 0, "a", 1, "b");', 'warn("a");'],
    "malloc": ['free(strdup("a"));', 'char *p = realpath("/", 0); if (p) k++;', 'DIR *d = opendir("/"); if (d) closedir(d);', 'setenv("A", "b", 1);', 'regex_t r; if (!regcomp(&r, "a*", 0)) regfree(&r);', 'char *p; if (asprintf(&p, "%d", k) > 0) k++;', 'glob_t g; if (!glob("/*", 0, 0, &g)) globfree(&g);',
        'FILE *g = fopen("/dev/null", "r"); if (g) fclose(g);', "struct dirent **n; if (scandir(\"/\", &n, 0, alphasort) > 0) k++;", 'free(malloc(9));', "void *p = 0; if (tsearch(bad, &p, (int (*)(const void *, const void *))strcmp)) k++;", 'char *p = strndup("abc", 2); if (p) k++;', "wchar_t *p = wcsdup(L\"a\"); if (p) k++;",
        "char *p = getcwd(0, 0); if (p) k++;", "char *p = 0; size_t n = 0; getline(&p, &n, own);", "static char big[90000]; qsort(big, 9000, 10, (int (*)(const void *, const void *))strcmp);", "iconv_t i = iconv_open(\"UTF-16\", \"UTF-8\"); if (i != (iconv_t)-1) iconv_close(i);"],
    "none": ['k += (int)strlen("abc");', "k += abs(k);", "time_t t = time(0); (void)t;", "k += getpid();", 'k += access("/", 0);', "char b[9]; memset(b, 0, 9);", 'k += atoi("12");', "struct tm m = {0}; time_t t = 0; gmtime_r(&t, &m);", 'k += getenv("HOME") != 0;', "quiet();", "loud();"],
}
# Eight bytes from outside get to `X`, which has room for 64
SOURCES = ['int d = open("in.bin", 0); if (read(d, X, 8) != 8) return; close(d);', 'FILE *f = fopen("in.bin", "r"); if (!f || fread(X, 1, 8, f) != 8) return;', 'FILE *f = fopen("in.bin", "r"); if (!f || !fgets(X, 9, f)) return;', 'int d = open("in.bin", 0); if (pread(d, X, 8, 0) != 8) return;',
    'int d = open("in.bin", 0); struct iovec v = {X, 8}; if (readv(d, &v, 1) != 8) return;', 'long d = syscall(SYS_open, "in.bin", 0); if (syscall(SYS_read, d, X, 8) != 8) return;', 'int d[2]; if (socketpair(AF_UNIX, SOCK_STREAM, 0, d)) return; write(d[1], getenv("LOUD"), 4); if (recv(d[0], X, 8, 0) < 3) return;',
    'if (!getenv("LOUD")) return; strcpy(X, getenv("LOUD"));', 'if (!getenv("NUM")) return; long n = strtol(getenv("NUM"), 0, 0); memcpy(X, &n, 8);', 'if (!getenv("NUM")) return; long n; sscanf(getenv("NUM"), "%li", &n); memcpy(X, &n, 8);', 'if (!getenv("NUM")) return; void *n; sscanf(getenv("NUM"), "%p", &n); memcpy(X, &n, 8);',
    'int d = open("in.bin", 0); void *m = mmap(0, 8, PROT_READ, MAP_PRIVATE, d, 0); if (m == MAP_FAILED) return; memcpy(X, m, 8);', 'if (readlink("in.link", X, 8) < 3) return;', 'syscall(SYS_readlink, "in.link", X, 8);', 'FILE *f = fopen("in.bin", "r"); if (!f || fscanf(f, "%8c", X) != 1) return;', 'char *p = 0; size_t n = 0; FILE *f = fopen("in.bin", "r"); if (!f || getdelim(&p, &n, 0, f) < 3) return; memcpy(X, p, 3);']
# From `x` to `TO`, the place of an address. It's one of the program itself, so it's three bytes long, and the rest is 0
COPIES = ["memcpy(TO, x, 8);", "strcpy(TO, x);", "stpcpy(TO, x);", "strncpy(TO, x, 8);", "TO[0] = 0; strcat(TO, x);", "TO[0] = 0; strncat(TO, x, 7);", 'snprintf(TO, 8, "%s", x);', 'sprintf(TO, "%s", x);', 'snprintf(TO, 8, "%c%c%c", x[0], x[1], x[2]);', "memccpy(TO, x, 0, 8);", "bcopy(x, TO, 8);", "memmove(TO, x, 8);",
    "char y[8]; swab(x, y, 8); swab(y, TO, 8);", "for (int i = 0; i < 8; i++) TO[i] = x[i];", 'sscanf(x, "%7s", TO);', "wmemcpy((wchar_t *)TO, (wchar_t *)x, 2);", "strlcpy(TO, x, 8);", "mempcpy(TO, x, 8);", 'char t[32]; snprintf(t, 32, "%d.%d.%d.%d", (unsigned char)x[0], (unsigned char)x[1], (unsigned char)x[2], (unsigned char)x[3]); inet_pton(AF_INET, t, TO);',
    'char *q = x; char *w = strsep(&q, "\\n"); if (w) strcpy(TO, w);', "char *w = strtok(x, \"\\n\"); if (w) strcpy(TO, w);", "char *in = x, *out = TO; size_t a = 4, b = 8; iconv_t i = iconv_open(\"LATIN1\", \"LATIN1\"); iconv(i, &in, &a, &out, &b);", "struct iovec v = {TO, 8}; int d[2]; if (pipe(d)) return; write(d[1], x, 8); readv(d[0], &v, 1);",
    "fn all[2] = {quiet, 0}; memcpy(&all[1], x, 8); qsort(all, 2, sizeof *all, by_place); memcpy(TO, &all[1], 8);", "FILE *f = fmemopen(x, 8, \"r\"); if (!f) return; fread(TO, 1, 8, f);", "char *p = strndup(x, 7); if (p) strcpy(TO, p);", "unsigned long n = 0; memcpy(&n, x, 8); n ^= 5; n ^= 5; memcpy(TO, &n, 8);"]
PLACES = [("struct { char text[16]; fn run; } s = {\"\", quiet};", "((char *)&s.run)", "if (s.run) s.run();"), ("fn run = quiet;", "((char *)&run)", "run();"), ("static fn kept = quiet;", "((char *)&kept)", "if (kept) kept();"), ("fn *room = malloc(sizeof *room); if (!room) return; *room = quiet;", "((char *)room)", "(*room)();"),
    ("struct { fn run[2]; } s = {{quiet, quiet}};", "((char *)&s.run[1])", "s.run[k & 1]();")]

def user(kind):
    """Something that calls the library, in one of several ways."""
    if not pick.randrange(6): kind = "none"
    if pick.randrange(3) == 0: kind = pick.choice(list(USERS))
    text = pick.choice(USERS[kind]).replace("STREAM", pick.choice(["own", "own", "stdout", "stdin", "stderr", "f"]))
    name, args = text.split("(", 1)
    form = pick.randrange(7)
    plain = name.isidentifier() and text.count(";") == 1
    if form == 1 and plain: text = f"__typeof__({name}) *p_ = {name}; p_({args}"
    if form == 2 and plain: text = f"static const struct {{ int n; __typeof__({name}) *it; }} way_ = {{1, {name}}}; way_.it({args}"
    if form == 3: text = f"if (k & 1) {{ {text} }}"
    if form == 4: text = f"for (int i_ = 0; i_ < 2; i_++) {{ {text} }}"
    if form == 5 and plain: text = f"__typeof__({name}) *volatile p_ = {name}; p_({args}"
    return text

def project(folder):
    kind, setup, top, told, header = hook()
    texts = [user(kind) for _ in range(14)]
    for _ in range(8):
        begin, to, end = pick.choice(PLACES)
        source, copy = pick.choice(SOURCES), pick.choice(COPIES)
        inside = pick.randrange(4)
        texts.append(f"char x[64] = {{0}}; {begin} " + ("{ " + re.sub(r"\bX\b", lambda _: to, source) + " }" if not inside else "{ " + re.sub(r"\bX\b", "x", source) + " } { " + copy.replace("TO", to) + " }") + f" {end}")
    where = pick.choice(["same", "other", "other", "constructor", "broken"])
    code = HANDLERS + top + ("__attribute__((constructor)) static void setup(void)" if where == "constructor" and kind not in ("streams", "threads", "keys") else "void setup(void)") + f" {{ {setup} }}\n"
    is_called = "constructor" not in code
    users = HEAD + "static void *quiet_place(void *p) { return p; }\nstatic int by_place(const void *a, const void *b) { return *(const fn *)a == quiet ? -1 : *(const fn *)b == quiet; }\n" + "".join(f"// holds: uses {ALL}\nvoid f{at}(int k, FILE *f) {{ {one} }}\n" for at, one in enumerate(texts))
    # `loud` says it once, and works in a handler and inside `malloc`
    base = HEAD + 'FILE *own; pthread_key_t key; tss_t key2; int twin[2]; char *bad[] = {"a", "-x", 0};\nvoid quiet(void) {}\n'
    write = lambda name, text: open(f"{folder}/{name}", "w").write(text)
    write("a.c", users + (code if where == "same" else "")); write("b.c", base)
    # `loud` prints, and everything may be used, so nobody but the hook can make an answer open
    write("d.c", HEAD + "int is_on;\nvoid loud(void) { if (is_on) (void)!write(77, \"!\", 1); }\n")
    write("hooks.h", header)
    # Another program of the same project has functions of its own with these names. They change nothing in this one
    names = [one for one in ("atexit", "on_exit", "signal", "fopencookie", "pthread_key_create", "malloc") if not pick.randrange(4)]
    has_other = pick.randrange(4) == 0
    write("p.c", "".join(f"int {one}(int x) {{ return x; }}\n" for one in names) + "int main(void) { return 0; }\n")
    # That there are two programs shows by their `main`. The one that really runs comes later, from `run.txt`
    write("m.c", "int main(void) { return 0; }\n")
    if where != "same": write("c.c", ('#include "made.h"\n' if where == "broken" else "") + HEAD + code)
    files = ["a.c", "b.c", "d.c"] + (["c.c"] if where != "same" else [])
    json.dump([{"directory": folder, "file": one, "arguments": ["clang", *told, "-c", one]} for one in files + ["p.c", "m.c"] * has_other], open(f"{folder}/compile_commands.json", "w"))
    write("run.txt", HEAD + "#include <sys/wait.h>\nextern int is_on;\n" + ("void setup(void);\n" if is_called else "") + "".join(f"void f{at}(int, FILE *);\n" for at in range(len(texts))) + "void (*const all[])(int, FILE *) = {" + ", ".join(f"f{at}" for at in range(len(texts))) + """};
int main(void) {
    int in[2]; char b; long at = (long)loud; char text[32];
    FILE *f = fopen("in.bin", "w"); fwrite(&at, 8, 1, f); fclose(f); unlink("in.link"); symlink((char *)&at, "in.link"); setenv("LOUD", (char *)&at, 1); snprintf(text, 32, "%#lx", at); setenv("NUM", text, 1);
    for (int i = 0; i < (int)(sizeof all / sizeof *all); i++) {
        int is = 0;
        for (int k = 0; k < 2; k++) {
            pipe(in); int id = fork();
            if (!id) { setpgid(0, 0); dup2(in[1], 77); close(in[0]); close(in[1]); own = fopen("in.bin", "r+"); FILE *f = fopen("in.bin", "r+"); """ + ("setup(); " if is_called else "") + """is_on = 1; all[i](k, f); is_on = 0; _exit(0); }
            close(in[1]); fcntl(in[0], F_SETFL, O_NONBLOCK);
            for (int ms = 0; waitpid(id, 0, WNOHANG) == 0; ms++) { if (ms == 1500) { kill(-id, SIGKILL); kill(id, SIGKILL); waitpid(id, 0, 0); break; } usleep(1000); }
            is |= read(in[0], &b, 1) == 1; close(in[0]);
        }
        write(78, is ? "1\\n" : "0\\n", 2);
    }
}
""")
    write("made.h", "")
    made = subprocess.run(["clang", "-w", "-g", "-no-pie", *told, *files, "-x", "c", "run.txt", "-lresolv", "-o", "run"], cwd=folder, capture_output=True, text=True)
    if made.returncode: sys.exit(folder + "\n" + made.stderr[:3000])
    pipe, into = os.pipe()
    # In a room of its own: `killpg` and the like stay in there
    ran = subprocess.Popen(["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/", "/", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--bind", folder, "/tmp/w", "--chdir", "/tmp/w", "bash", "-c", f"exec ./run 78>&{into}"],
        pass_fds=[into], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    os.close(into)
    truth = [one == "1" for one in os.fdopen(pipe).read().split()]
    ran.wait()
    os.remove(f"{folder}/made.h"); os.remove(f"{folder}/run")
    if len(truth) != len(texts): sys.exit(f"the truth didn't run: {folder}")
    return kind, where, setup, texts, truth

seen, wrong = collections.Counter(), 0
for turn in range(count):
    folder = tempfile.mkdtemp(prefix="dice-later-", dir=os.environ.get("HOLDS_DICE"))
    kind, where, setup, texts, truth = project(folder)
    said = subprocess.run([holds, "check", "--json", folder], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
    answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
    before = wrong
    for at, text in enumerate(texts):
        one = answers.get(f"f{at}")
        if not one: print(f"WRONG f{at} silent: {folder}"); wrong += 1; continue
        # One that calls `loud` by its name is no detour
        is_loud = truth[at] and "loud" not in text
        seen[f"{'called' if is_loud else 'not called'}: {one['promise']}"] += 1
        if is_loud and one["promise"] != "open":
            wrong += 1
            if wrong < 25: print(f"WRONG {folder} f{at} {one['promise']}, but `loud` was called ({kind} in {where}: {setup}): {text}")
        if os.environ.get("SHOW") == one["promise"] and is_loud == (os.environ.get("LOUD") == "1"): print(f"{one['promise']} {kind} {setup} | {text} | {one['open']}")
    if wrong == before: subprocess.run(["rm", "-r", folder])
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())))
sys.exit(wrong > 0)
