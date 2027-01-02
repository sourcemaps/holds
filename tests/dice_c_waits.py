"""Functions that talk with another thread, over a pipe, a socket, a file, a lock or whatever else the library has, and look at what both of them can reach.
They run twice: once the other thread only answers, and once it also writes. The line says what came out without the writing, so it has to be `unsure` if the
other run gives something else. Where nobody gets on in between, it should be `ok`, and the numbers at the end show whether it is.
usage: dice_c_waits.py HOLDS [functions, 60] [seed]"""
import collections, json, os, random, subprocess, sys, tempfile
holds, count, seed = os.path.abspath(sys.argv[1]), int((sys.argv[2:] or [60])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
pick = random.Random(seed)
HEAD = """#define _GNU_SOURCE
#include <ctype.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/eventfd.h>
#include <sys/file.h>
#include <sys/ioctl.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
struct both { int a, b; };
static int shared, writes, order, *given; static struct both two; static int all_[4], *const room = all_; static char text[8];
static int ask[2], back[2], sock[2], event, event2; static FILE *to, *from; static sem_t begins, ends; static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER; static int is_told; static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
static void wait_a_bit(void) { nanosleep(&(struct timespec){0, 200000}, 0); }
static void changes(void) { if (writes) { shared = 7; two.b = 7; room[1] = 7; text[1] = 'z'; if (given) *given = 7; } }
"""
# What the function does so that the other one goes on, and how the other one gets to know it
TELL = [("(void)!write(ask[1], \"x\", 1);", "char c; (void)!read(ask[0], &c, 1);"), ("dprintf(ask[1], \"%d\", 7);", "char c; (void)!read(ask[0], &c, 1);"), ("fputs(\"x\\n\", to); fflush(to);", "char c[2]; (void)!read(ask[0], c, 2);"),
    ("fprintf(to, \"%d\\n\", 12); fflush(to);", "char c[3]; (void)!read(ask[0], c, 3);"), ("putc('x', to); fflush(to);", "char c; (void)!read(ask[0], &c, 1);"), ("fwrite(\"ab\", 1, 2, to); fflush(0);", "char c[2]; (void)!read(ask[0], c, 2);"),
    ("struct iovec v = {\"x\", 1}; (void)!writev(ask[1], &v, 1);", "char c; (void)!read(ask[0], &c, 1);"), ("send(sock[0], \"x\", 1, 0);", "char c; recv(sock[1], &c, 1, 0);"), ("sendto(sock[0], \"x\", 1, 0, 0, 0);", "char c; recv(sock[1], &c, 1, 0);"),
    ("sem_post(&begins);", "sem_wait(&begins);"), ("eventfd_write(event, 1);", "eventfd_t n; eventfd_read(event, &n);"), ("pthread_mutex_lock(&lock); is_told = 1; pthread_cond_signal(&cond); pthread_mutex_unlock(&lock);", "pthread_mutex_lock(&lock); while (!is_told) pthread_cond_wait(&cond, &lock); pthread_mutex_unlock(&lock);"),
    ("close(creat(\"told\", 0600));", "while (access(\"told\", F_OK)) wait_a_bit();"), ("mkdir(\"told\", 0700);", "while (access(\"told\", F_OK)) wait_a_bit();"), ("rename(\"here\", \"told\");", "while (access(\"told\", F_OK)) wait_a_bit();"), ("symlink(\"here\", \"told\");", "struct stat s; while (lstat(\"told\", &s)) wait_a_bit();"),
    ("FILE *f = fopen(\"told\", \"w\"); if (f) fclose(f);", "while (access(\"told\", F_OK)) wait_a_bit();"), ("truncate(\"here\", 5);", "struct stat s; while (stat(\"here\", &s) || s.st_size != 5) wait_a_bit();"), ("chmod(\"here\", 0400);", "struct stat s; while (stat(\"here\", &s) || (s.st_mode & 0777) != 0400) wait_a_bit();"),
    ("(void)!system(\"echo > told\");", "while (access(\"told\", F_OK)) wait_a_bit();"), ("shutdown(sock[0], SHUT_WR);", "char c; recv(sock[1], &c, 1, 0);"), ("unlink(\"here\");", "while (!access(\"here\", F_OK)) wait_a_bit();")]
# And back again
HEAR = [("char c; (void)!read(back[0], &c, 1);", "(void)!write(back[1], \"y\", 1);"), ("fgetc(from);", "(void)!write(back[1], \"y\", 1);"), ("char line[9]; (void)!fgets(line, sizeof line, from);", "(void)!write(back[1], \"y\\n\", 2);"), ("int n; (void)!fscanf(from, \"%d\", &n);", "(void)!write(back[1], \"5\\n\", 2);"),
    ("struct pollfd p = {back[0], POLLIN, 0}; poll(&p, 1, -1);", "(void)!write(back[1], \"y\", 1);"), ("fd_set all; FD_ZERO(&all); FD_SET(back[0], &all); select(back[0] + 1, &all, 0, 0, 0);", "(void)!write(back[1], \"y\", 1);"), ("char c; struct iovec v = {&c, 1}; (void)!readv(back[0], &v, 1);", "(void)!write(back[1], \"y\", 1);"),
    ("sem_wait(&ends);", "sem_post(&ends);"), ("while (sem_trywait(&ends)) wait_a_bit();", "sem_post(&ends);"), ("eventfd_t n; eventfd_read(event2, &n);", "eventfd_write(event2, 1);"), ("while (access(\"heard\", F_OK)) usleep(100);", "close(creat(\"heard\", 0600));"), ("struct stat s; while (stat(\"heard\", &s)) sched_yield();", "close(creat(\"heard\", 0600));"),
    # Nobody sleeps here, and the library doesn't say of any of these that it waits
    ("while (access(\"heard\", F_OK)) ;", "close(creat(\"heard\", 0600));"), ("while (close(open(\"heard\", O_RDONLY))) ;", "close(creat(\"heard\", 0600));"), ("struct stat s; while (lstat(\"heard\", &s)) ;", "mkdir(\"heard\", 0700);"),
    ("char t[9]; while (readlink(\"heard\", t, sizeof t) < 0) ;", "symlink(\"here\", \"heard\");"), ("FILE *f; while (!(f = fopen(\"heard\", \"r\"))) ; fclose(f);", "close(creat(\"heard\", 0600));"), ("while (sem_trywait(&ends)) ;", "sem_post(&ends);"),
    ("while (rmdir(\"heard\")) ;", "mkdir(\"heard\", 0700);"), ("int n = 0; while (sem_getvalue(&ends, &n), !n) ;", "sem_post(&ends);"), ("int n = 0; while (ioctl(back[0], FIONREAD, &n), !n) ;", "(void)!write(back[1], \"y\", 1);"),
    ("nanosleep(&(struct timespec){0, 60000000}, 0);", ""), ("usleep(60000);", ""), ("(void)!system(\"sleep 0.06\");", ""), ("char c; recv(sock[0], &c, 1, 0);", "send(sock[1], \"y\", 1, 0);"), ("size_t n = 0; char *line = 0; (void)!getline(&line, &n, from); free(line);", "(void)!write(back[1], \"y\\n\", 2);")]
QUIET = ["n = (int)strlen(text);", "n = atoi(\"12\");", "{ char t[9]; snprintf(t, sizeof t, \"%d\", 5); n = t[0]; }", "{ void *p = malloc(5); free(p); }", "n = abs(-3);", "{ char t[4]; memcpy(t, \"abc\", 4); n = strcmp(t, \"abd\") < 0; }", "n = toupper('a') > 1;", "n = (int)strtol(\"3\", 0, 10);", "{ char *p = strdup(\"ab\"); free(p); }", ""]
LOOK = ["shared", "two.b", "room[1]", "(text[1] == 'b')", "own", "alone", "two.a"]
SET = "shared = 1; two = (struct both){2, 3}; room[1] = 4; text[1] = 'b';"

def one(i):
    tell, hear = pick.choice(TELL), pick.choice(HEAR)
    # Nobody thinks of these first: they only make, move or look for a name in a folder
    if pick.random() < .5: tell, hear = (pick.choice([one for one in all_ if name in one[0] and "nano" not in one[0]]) for all_, name in ((TELL, '("'), (HEAR, 'while ')))
    if "sock" in tell[0] + hear[0] and "shutdown" in tell[0] and "recv" in hear[0]: hear = HEAR[0]
    talks, gives = pick.random() < .75, pick.random() < .5
    looks = pick.sample(LOOK, pick.choice([1, 1, 2, 3]))
    say, listen = (f"{{ {tell[0]} }}", f"{{ {hear[0]} }}") if talks else (pick.choice(QUIET), pick.choice(QUIET))
    how = pick.randrange(4)
    talk = f"{say} {pick.choice(QUIET)} {listen}"
    helper, call = "", ""
    if how <= 1: helper, call = f"static int talk{i}(void) {{ int n = 0; {talk} (void)n; return 0; }}\n", f"talk{i}()"
    if how == 1: helper, call = f"{helper}static int (*const by{i})(void) = talk{i};\n", f"by{i}()"
    if how == 2: helper, call = f"#define TALK{i} ({{ int n = 0; {talk} (void)n; 0; }})\n", f"TALK{i}"
    looked, late = " * 8 + ".join(f"({one} & 7)" for one in looks), pick.random() < .15  # written again behind it, and then it's known again
    begin = f"int n = 0, own = 5, alone = 6, all; given = {'&own' if gives else '0'}; {SET}"; end = "given = 0; (void)n; return all + 0 * (own + alone);"
    body = f"{begin} {call + ';' if call else talk} {SET if late else ''} all = {looked}; {end}"
    truth = body
    if call and pick.random() < .3:  # nobody says which side comes first, so the truth is both of them
        sides = [looked, call]; pick.shuffle(sides)
        body = f"{begin} all = {' + '.join(sides)}; {end}"; truth = f"{begin} if (order) {call}; all = {looked}; if (!order) {call}; {end}"
    other = f"static void *other{i}(void *x) {{ {tell[1] if talks else ''} changes(); {hear[1] if talks else ''} return x; }}\n"
    return other, helper, body, truth, talks
def reset(i): return "unlink(\"told\"); rmdir(\"told\"); unlink(\"heard\"); rmdir(\"heard\"); close(creat(\"here\", 0600)); chmod(\"here\", 0600); is_told = 0; (void)!pipe(ask); (void)!pipe(back); socketpair(AF_UNIX, SOCK_STREAM, 0, sock); to = fdopen(dup(ask[1]), \"w\"); from = fdopen(dup(back[0]), \"r\"); event = eventfd(0, 0); event2 = eventfd(0, 0); sem_init(&begins, 0, 0); sem_init(&ends, 0, 0);"
ends = "fclose(to); fclose(from); close(ask[0]); close(ask[1]); close(back[0]); close(back[1]); close(sock[0]); close(sock[1]); close(event); close(event2);"
made_ = [one(i) for i in range(count)]
def code(lines):
    text = HEAD + "".join(f"{other}{helper}{line}int f{i}(void) {{ {body if line else truth} }}\n" for i, ((other, helper, body, truth, _), line) in enumerate(zip(made_, lines)))
    main = "int main(int argc, char **argv) {\n    writes = argc > 1; order = argc > 2; signal(SIGPIPE, SIG_IGN); pthread_t t;\n"
    return text + main + "".join(f"    {{ {reset(i)} pthread_create(&t, 0, other{i}, 0); int got = f{i}(); {'' if talk else ''}pthread_join(t, 0); {ends} printf(\"%d\\n\", got); fflush(stdout); }}\n" for i, (*_, talk) in enumerate(made_)) + "}\n"
folder = tempfile.mkdtemp(prefix="dice-others-", dir=os.environ.get("HOLDS_DICE"))
with open(f"{folder}/run.c", "w") as file: file.write(code([""] * count))
made = subprocess.run(["clang", "-O0", "-w", "-pthread", "run.c", "-o", "run"], cwd=folder, capture_output=True, text=True)
if made.returncode: sys.exit(made.stderr[:3000])
def run(words):
    got = subprocess.run(["./run", *words], cwd=folder, capture_output=True, text=True, timeout=100)
    found = [int(one) for one in got.stdout.split()]
    if len(found) != count: sys.exit(f"{folder}: {len(found)} of {count} came back: {got.returncode}")
    return found
plain = run([]); live = [run(["w"]), run(["w", "o"])]
if plain != run([]): sys.exit(f"{folder}: two runs without writing aren't the same")
os.mkdir(f"{folder}/ask")
with open(f"{folder}/ask/ask.c", "w") as file: file.write(code([f"// holds: gives {one}\n" for one in plain]))
said = subprocess.run([holds, "check", f"{folder}/ask/ask.c"], capture_output=True, text=True)
answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
seen, wrong = collections.Counter(), 0
for i, (_, _, body, _, talks) in enumerate(made_):
    answer = answers.get(f"f{i}", {"verdict": "silent"})
    differs = any(one[i] != plain[i] for one in live)
    # Where nobody waits, the other one may come at any time, and that's a race. Nobody has to prove anything about that
    is_wrong = answer["verdict"] == "silent" or differs and talks and answer["verdict"] == "ok" or not differs and answer["verdict"] == "mistake"
    seen[f"{'differs' if differs else 'same'}{'' if talks else ', no talk'}: {answer['verdict']}"] += 1
    if is_wrong and (wrong := wrong + 1) < 8: print(f"WRONG f{i} {answer['verdict']}: gives {plain[i]}, and with the other one {[one[i] for one in live]}: {made_[i][1]}{body}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), "" if not wrong else folder)
