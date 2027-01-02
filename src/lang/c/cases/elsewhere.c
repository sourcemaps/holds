// Functions that come from somewhere else: from behind `...`, from whoever had set a handler before, from another thread or process.
// Nobody here knows what they do, so calling one is never "kept".
#define _GNU_SOURCE
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <sys/xattr.h>
#include <threads.h>
#include <unistd.h>

struct msg { void (*run)(void *); void *with; };
static void loud(int x) { printf("%d\n", x); }

// holds: uses nothing
int behind_dots(int n, ...) { va_list a; va_start(a, n); int (*f)(int) = va_arg(a, int (*)(int)); va_end(a); return f(n); } //= open
// holds: uses nothing
int behind_dots_as_a_number(int n, ...) { va_list a; va_start(a, n); uintptr_t f = va_arg(a, uintptr_t); va_end(a); return ((int (*)(int))f)(n); } //= open
static int next_one(va_list *a) { return va_arg(*a, int (*)(int))(1); }
// holds: uses nothing
int behind_dots_in_a_helper(int n, ...) { va_list a, b; va_start(a, n); va_copy(b, a); int x = next_one(&b); va_end(b); va_end(a); return x; } //= open
// holds: uses nothing
int numbers_behind_dots(int n, ...) { va_list a; va_start(a, n); int sum = 0; while (n-- > 0) sum ^= va_arg(a, int); va_end(a); return sum; } //= kept

// holds: uses process
void set_before(void) { void (*old)(int) = signal(SIGINT, SIG_DFL); if (old != SIG_DFL && old != SIG_IGN && old != SIG_ERR) old(SIGINT); } //= open
// holds: uses process
void set_before_in_a_struct(void) { struct sigaction old; sigaction(SIGINT, 0, &old); if (old.sa_handler != SIG_DFL && old.sa_handler != SIG_IGN) old.sa_handler(SIGINT); } //= open
static void quiet(int x) { (void)x; }
// holds: uses process
void sets_two(void) { struct sigaction one = {.sa_handler = quiet}; sigaction(SIGINT, &one, 0); sigaction(SIGTERM, &one, 0); one.sa_handler(1); } //= kept
// holds: uses process
void sets_a_loud_one(void) { signal(SIGINT, loud); } //= open

static pthread_key_t key;
static tss_t other_key;
// holds: uses nothing
void of_this_thread(void) { void (*f)(int) = (void (*)(int))pthread_getspecific(key); if (f) f(0); } //= open
// holds: uses nothing
void of_this_thread_too(void) { struct msg *m = tss_get(other_key); if (m) m->run(m->with); } //= open
static pthread_t thread;
// holds: uses threads, waits
void from_a_thread(void) { void *got = 0; pthread_join(thread, &got); if (got) ((void (*)(void))got)(); } //= open

// holds: uses open
void from_a_pipe(int fd) { struct msg m; if (read(fd, &m, sizeof m) == sizeof m) m.run(m.with); } //= open
static int all_of(int fd, void *to, size_t size) { size_t got = 0; while (got < size) { ssize_t n = read(fd, (char *)to + got, size - got); if (n <= 0) return 0; got += n; } return 1; }
// holds: uses open
void from_a_pipe_by_a_helper(int fd) { struct msg m; if (all_of(fd, &m, sizeof m)) m.run(m.with); } //= open
// holds: uses open
void from_a_pipe_in_parts(int fd) { struct msg m; struct iovec v = {&m, sizeof m}; if (readv(fd, &v, 1) == sizeof m) m.run(m.with); } //= open
// holds: uses network
void from_a_socket(int fd) { struct msg m; if (recv(fd, &m, sizeof m, 0) == sizeof m) m.run(m.with); } //= open
// holds: uses keyboard
void from_the_keyboard(void) { struct msg m; if (fread(&m, sizeof m, 1, stdin) == 1) m.run(m.with); } //= open
// holds: uses open, waits
void from_an_event(int fd) { struct epoll_event e; if (epoll_wait(fd, &e, 1, -1) == 1) ((void (*)(void))e.data.ptr)(); } //= open
// holds: uses files
void from_a_file(int fd) { struct msg *m = mmap(0, 4096, PROT_READ, MAP_SHARED, fd, 0); if (m != MAP_FAILED) m->run(m->with); } //= open
// holds: uses nothing
void from_a_text(const char *s) { void (*f)(void); if (sscanf(s, "%p", (void **)&f) == 1) f(); } //= open
// holds: uses files
void from_a_link(void) { struct msg m; if (readlink("/tmp/x", (char *)&m, sizeof m) == sizeof m) m.run(m.with); } //= open
// holds: uses files
void from_an_attr(void) { struct msg m; if (getxattr("/tmp/x", "user.f", &m, sizeof m) == sizeof m) m.run(m.with); } //= open
// holds: uses random
void from_random(void) { struct msg m; if (getrandom(&m, sizeof m, 0) == sizeof m) m.run(m.with); } //= open
// holds: uses environment
void from_env(void) { void (*f)(void) = (void (*)(void))getenv("FN"); if (f) f(); } //= open

// The functions of the project's own structs are known, also if something gets read into a room beside them
struct from { int fd; char text[64]; size_t many; int (*with)(struct from *); };
static int count_them(struct from *f) { int n = 0; for (size_t i = 0; i < f->many; i++) n += f->text[i] == '\n'; return n; }
static int step(struct from *f) { ssize_t n = read(f->fd, f->text, sizeof f->text); f->many = n < 0 ? 0 : n; return f->with(f); }
// holds: uses open
int own_struct(int fd) { struct from f = {fd, "", 0, count_them}; int all = 0; for (int i = 0; i < 3; i++) all += step(&f) > 0; return all; } //= kept
// holds: uses prints
void only_prints(void *p) { struct msg *m = p; printf("%p %p\n", p, m->with); } //= kept
// holds: uses nothing
void only_writes(char *to, size_t size, void *p) { snprintf(to, size, "%p", p); } //= kept
// Into a part of a struct, or into something that's no text at all
#include <sys/ioctl.h>
struct has_code { int fd; void (*code)(void); };
struct has_text { int fd; char text[8]; size_t many; void (*code)(void); };
static void no_code(void) {}
static void reads_code(struct has_code *s) { read(s->fd, &s->code, sizeof s->code); s->code(); }
static void reads_behind(struct has_code *s) { char *p = (char *)s; read(s->fd, p + 8, 8); s->code(); }
static void reads_text(struct has_text *s) { ssize_t n = read(s->fd, s->text + s->many, sizeof s->text - s->many); if (n > 0) s->many += n; s->code(); }
static void reads_too_much(struct has_text *s) { read(s->fd, s->text, 24); s->code(); }
// holds: uses open
void into_a_part(int fd) { struct has_code s = {fd, no_code}; reads_code(&s); } //= open
// holds: uses open
void into_a_part_as_text(int fd) { struct has_code s = {fd, no_code}; reads_behind(&s); } //= open
// holds: uses open
void beside_it(int fd) { struct has_text s = {fd, "", 0, no_code}; reads_text(&s); } //= kept
static void reads_and_keeps(struct has_text *s) { s->many = read(s->fd, s->text + s->many, sizeof s->text - s->many); s->code(); }
// holds: uses open
void beside_all_of_it(int fd) { struct has_text s = {fd, "", 0, no_code}; reads_and_keeps(&s); } //= kept
// holds: uses open
void beside_it_and_on(int fd) { struct has_text s = {fd, "", 0, no_code}; reads_too_much(&s); } //= open
// holds: uses keyboard
void as_eight_letters(void) { void (*code)(void) = no_code; scanf("%8c", (char *)&code); code(); } //= open
// holds: uses keyboard
void as_a_number(void) { long code = (long)no_code; scanf("%ld", &code); ((void (*)(void))code)(); } //= open
// holds: uses folder
void as_a_folder(void) { void (*code)(void) = no_code; (void)getcwd((char *)&code, 8); code(); } //= open
// holds: uses open
void from_a_device(int fd) { void (*code)(void) = no_code; ioctl(fd, 0, &code); code(); } //= open
