// Whatever the library writes or gives may be the address of a function, unless only constants got there. A number isn't constant because it's a number
#define _GNU_SOURCE
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wchar.h>
typedef void (*fn)(void);
struct named { char name[16]; void (*run)(void); };
static void quiet(void) {}
// holds: uses nothing
void via_wctomb(wchar_t a, wchar_t b, wchar_t c) { fn f = 0; char *p = (char *)&f; wctomb(p, a); wctomb(p + 1, b); wctomb(p + 2, c); if (f) f(); } //= open
// holds: uses nothing
void via_wcrtomb(wchar_t a) { fn f = 0; mbstate_t s = {0}; wcrtomb((char *)&f, a, &s); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_C(wint_t a, wint_t b, wint_t c) { fn f = 0; sprintf((char *)&f, "%C%C%C", a, b, c); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_X(unsigned x) { fn f = 0; sprintf((char *)&f, "%X", x); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_d(int x) { fn f = 0; sprintf((char *)&f, "%d", x); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_x(unsigned x) { fn f = 0; sprintf((char *)&f, "%x", x); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_width(int n, int x) { fn f = 0; sprintf((char *)&f, "%*d", n, x); if (f) f(); } //= open
// holds: uses nothing
void via_sprintf_m(void) { fn f = 0; snprintf((char *)&f, 8, "%m"); if (f) f(); } //= open
// holds: uses nothing
void via_wmemset(wchar_t a) { fn f = 0; wmemset((wchar_t *)&f, a, 1); if (f) f(); } //= open
// holds: uses nothing
void via_gmtime_r(time_t t) { struct tm m; fn f = 0; gmtime_r(&t, &m); memcpy(&f, (char *)&m + 20, sizeof f); if (f) f(); } //= open
// holds: uses nothing
void via_asctime_r(const struct tm *t) { fn f[4] = {0}; asctime_r(t, (char *)f); if (f[0]) f[0](); } //= open
// holds: uses nothing
void via_strtod_end(const char *s) { fn f = 0; strtod(s, (char **)&f); if (f) f(); } //= open
// holds: uses nothing
void via_wcstol_end(const wchar_t *s) { fn f = 0; wcstol(s, (wchar_t **)&f, 16); if (f) f(); } //= open
// holds: uses nothing
void via_sigset(unsigned long at) { sigset_t s; sigemptyset(&s); for (int b = 0; b < 64; b++) if ((at >> b) & 1) sigaddset(&s, b + 1); fn f = 0; memcpy(&f, &s, sizeof f); if (f) f(); } //= open
// holds: uses nothing
void via_seed48_r(unsigned short seed[3]) { struct drand48_data d = {0}; seed48_r(seed, &d); fn f = 0; memcpy(&f, &d, 6); if (f) f(); } //= open
// holds: uses nothing
void via_lcong48_r(unsigned short seed[7]) { struct drand48_data d = {0}; lcong48_r(seed, &d); fn f = 0; memcpy(&f, &d, 6); if (f) f(); } //= open
// holds: uses computer
void via_affinity(pthread_t t) { cpu_set_t c; pthread_getaffinity_np(t, sizeof c, &c); fn f = 0; memcpy(&f, &c, 8); if (f) f(); } //= open
// holds: uses computer
void via_affinity_too(void) { cpu_set_t c; sched_getaffinity(0, sizeof c, &c); fn f = 0; memcpy(&f, &c, 8); if (f) f(); } //= open
// holds: uses nothing
void via_attr(size_t n) { pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setstacksize(&a, n); fn f = 0; memcpy(&f, (char *)&a + 32, 8); if (f) f(); } //= open
// holds: uses nothing
void via_strsep(char *s) { char *p = s; strsep(&p, ","); fn f = (fn)p; if (f) f(); } //= open
static int by_address(const void *a, const void *b) { return *(fn *)a > *(fn *)b; }
struct one { int key; fn run; };
static int by_key(const void *a, const void *b) { return ((struct one *)a)->key - ((struct one *)b)->key; }
static void loud(void) { puts("LOUD"); }
// It turns them around, so another one stands there
// holds: uses nothing
void via_qsort(int a, int b) { struct one all[2] = {{a, quiet}, {b, loud}}; qsort(all, 2, sizeof *all, by_key); all[0].run(); } //= open
// holds: uses nothing
void via_qsort_too(fn got) { fn all[2] = {quiet, got}; qsort(all, 2, sizeof *all, by_address); all[0](); } //= open
// Everyday, and fine
// holds: uses nothing
void copied(void) { struct named n = {"", quiet}; strcpy(n.name, "abc"); n.run(); } //= kept
// holds: uses nothing
void emptied(int n) { struct named all[3]; memset(all, 0, sizeof all); all[1].run = quiet; if (n) all[1].run(); } //= kept
// holds: uses nothing
long counted(const char *s) { struct named n = {"", quiet}; char *end; long k = strtol(s, &end, 10); if (*end) return -1; n.run(); return k; } //= kept
struct locked { pthread_mutex_t lock; int n; fn run; };
// holds: uses nothing
int with_a_lock(struct locked *l) { pthread_mutex_lock(&l->lock); int n = ++l->n; pthread_mutex_unlock(&l->lock); return n; } //= kept
// holds: uses nothing
int runs_with_a_lock(int k) { struct locked l = {PTHREAD_MUTEX_INITIALIZER, k, quiet}; pthread_mutex_lock(&l.lock); l.run(); pthread_mutex_unlock(&l.lock); return k; } //= kept
// holds: uses nothing
int in_order(int a, int b) { struct one all[2] = {{a, quiet}, {b, quiet}}; qsort(all, 2, sizeof *all, by_key); return all[0].key; } //= kept
