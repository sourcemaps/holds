// Who needs what, also in odd ways.
#include <getopt.h>
#include <locale.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

// Only their names are those of the library
void log(const char *msg);
int send(int x);
// holds: uses nothing
void own_log(void) { log("x"); } //= open
// holds: uses network
int own_send(void) { return send(3); } //= open

// holds: uses process
void language(void) { setlocale(LC_ALL, ""); } //= broken
// holds: uses nothing
void *new_language(void) { return newlocale(LC_ALL_MASK, "", 0); } //= broken
// holds: uses nothing
int redirect(int fd) { return dup2(fd, 1); } //= broken
// holds: uses arguments
int options(int c, char **v) { return getopt(c, v, "ab"); } //= broken
// holds: uses nothing
double between(time_t a, time_t b) { return difftime(a, b); } //= kept
// holds: uses prints
void complain(int x) { fprintf(stderr, "%d", x); } //= kept

typedef int (*IntFn)(int);
static int prints(int x) { puts("p"); return x; }
static IntFn slot;
static long number;
static char bytes[8];
void fill(void) { slot = prints; number = (long)prints; memcpy(bytes, &slot, 8); }
// holds: uses nothing
int by_slot(int x) { return slot(x); } //= open
// holds: uses nothing
int by_number(int x) { return ((IntFn)number)(x); } //= open
// holds: uses nothing
int by_bytes(int x) { IntFn f; memcpy(&f, bytes, 8); return f(x); } //= open
extern int (*hook)(int);
// holds: uses nothing
int by_hook(int x) { return hook(x); } //= open
extern int weak(int) __attribute__((weak));
// holds: uses nothing
int by_weak(int x) { return weak ? weak(x) : 0; } //= open

static void cleanup(int *p) { puts("bye"); }
// holds: uses nothing
int with_cleanup(void) { __attribute__((cleanup(cleanup))) int x = 3; return x; } //= broken
// holds: uses nothing
int expression(int x) { return ({ int y = x; puts("e"); y; }); } //= broken
// holds: uses nothing
int by_kind(int x) { return _Generic(x, int: puts("i"), default: 0); } //= broken
static int loud;
void get_loud(void) { loud = 1; }
// holds: uses nothing
void may_be_loud(void) { if (loud) puts("x"); } //= open
// holds: uses nothing
int never_loud(int x) { if (x > 3 && x < 3) puts("x"); return 0; } //= kept
// The model of `snprintf` in `library.c` has needs of its own, and they don't count
// holds: uses nothing
int into_text(int x) { char b[20]; snprintf(b, sizeof b, "%d", x); return b[0]; } //= kept
// But those of `read` do
// holds: uses nothing
int reads(void) { char c; return read(0, &c, 1); } //= broken
static int compare(const void *a, const void *b) { puts("c"); return 0; }
// holds: uses nothing
void sorts(int *a, int n) { qsort(a, n, 4, compare); } //= open
// holds: uses waits
void waits_for(pthread_cond_t *c, pthread_mutex_t *m) { pthread_cond_wait(c, m); } //= kept
// The C library has three names for it
extern char **environ, **__environ, **_environ;
// holds: uses environment
int by_one_name(void) { return environ != 0; } //= kept
// holds: uses environment
int by_another_name(void) { return __environ != 0; } //= kept
// holds: uses environment
int by_the_third_name(void) { return _environ != 0; } //= kept
extern long __timezone;
// holds: uses nothing
int how_late_it_is_here(void) { return __timezone / 3600; } //= broken
// holds: uses clock
int and_says_so(void) { return __timezone / 3600; } //= kept
extern char *program_invocation_short_name;
// holds: uses nothing
int how_it_was_called(void) { return program_invocation_short_name[0]; } //= broken
