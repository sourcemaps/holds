// What the library writes isn't always something from elsewhere: it may be the address of one of its own inputs, or lie where an address behind an input leads
#define _GNU_SOURCE
#include <argz.h>
#include <envz.h>
#include <getopt.h>
#include <glob.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
typedef void (*fn)(void);
static void quiet(void) {}
static void loud(void) { puts("loud"); }
struct slot { char name[8]; fn f; };
struct list { char name[8]; fn f; long next; };
#define FILLED(x) struct list *own = malloc(sizeof *own); if (!own) return; own->name[0] = '1'; own->name[1] = '2'; own->name[2] = '3'; own->name[3] = '4'; own->name[4] = '5'; own->name[5] = '6'; own->name[6] = '7'; own->name[7] = 0; own->f = quiet; own->next = x; char *p = (char *)own; size_t n = sizeof *own

// The list moves within its own room, and nobody has handed that room in itself. So a number comes to lie where a function was
// holds: uses nothing
void stays(long x) { FILLED(x); argz_count(p, n); own->f(); } //= kept
// holds: uses nothing
void strips(long x) { FILLED(x); envz_strip(&p, &n); own->f(); } //= open
// holds: uses nothing
void removes(long x) { FILLED(x); envz_remove(&p, &n, "1234567"); own->f(); } //= open
// holds: uses nothing
void adds(long x) { FILLED(x); envz_add(&p, &n, "1234567", 0); own->f(); } //= open
// holds: uses nothing
void merges(long x) { FILLED(x); envz_merge(&p, &n, "1234567", 8, 1); own->f(); } //= open
// holds: uses nothing
void deletes(long x) { FILLED(x); argz_delete(&p, &n, p); own->f(); } //= open

// Whoever has nothing to do leaves the room where it is, and then `p` still leads there
// holds: uses nothing
void stays_there(void) { struct slot *own = malloc(sizeof *own); if (!own) return; own->name[0] = 0; own->f = quiet; char *p = (char *)own; size_t n = 1; argz_count(p, n); ((struct slot *)p)->f = quiet; own->f(); } //= kept
// holds: uses nothing
void replaces_nothing(void) { struct slot *own = malloc(sizeof *own); if (!own) return; own->name[0] = 0; own->f = quiet; char *p = (char *)own; size_t n = 1; argz_replace(&p, &n, "x", "y", 0); ((struct slot *)p)->f = loud; own->f(); } //= open
// holds: uses nothing
void adds_nothing(void) { struct slot *own = malloc(sizeof *own); if (!own) return; own->name[0] = 0; own->f = quiet; char *p = (char *)own; size_t n = 1; argz_add_sep(&p, &n, "", ':'); ((struct slot *)p)->f = loud; own->f(); } //= open
// holds: uses open
void reads_a_line(FILE *in) { struct slot *own = malloc(sizeof *own); if (!own) return; own->f = quiet; char *p = (char *)own; size_t n = sizeof *own; getline(&p, &n, in); ((struct slot *)p)->f = loud; own->f(); } //= open
// holds: uses open
void reads_over(FILE *in) { struct slot *own = malloc(sizeof *own); if (!own) return; own->f = quiet; char *p = (char *)own; size_t n = sizeof *own; getdelim(&p, &n, ';', in); own->f(); } //= open

// `optarg` leads to one of the texts that it got, and it sorts their list
// holds: uses arguments, environment, prints
void finds_a_text(void) { struct slot s = {"x", quiet}; char *all[] = {"p", "-a", (char *)&s, 0}; struct option none = {0}; int at; optind = 1; getopt_long(3, all, "a:", &none, &at); ((struct slot *)optarg)->f = loud; s.f(); } //= open
// holds: uses arguments, environment, prints
void sorts(void) { struct slot bad = {"x", loud}, good = {"y", quiet}; char *all[] = {"p", (char *)&bad, "-a", (char *)&good, 0}; struct option none = {0}; int at; optind = 1; while (getopt_long_only(4, all, "a:", &none, &at) != -1) ; ((struct slot *)all[3])->f(); } //= open

// Whoever fails leaves what was there
// holds: uses waits, threads
void joins(pthread_t t) { struct slot s = {"x", quiet}; void *p = &s; pthread_join(t, &p); ((struct slot *)p)->f = loud; s.f(); } //= open
// holds: uses waits
void waits(int ep) { struct slot s = {"x", quiet}; struct epoll_event e = {.data.ptr = &s}; epoll_wait(ep, &e, 1, 0); ((struct slot *)e.data.ptr)->f = loud; s.f(); } //= broken

// The address itself, as a text and as a room
// holds: uses nothing
void prints_it(void) { struct slot s = {"x", quiet}; char *text; if (asprintf(&text, "%p", (void *)&s) < 0) return; void *at = (void *)strtoul(text, 0, 16); ((struct slot *)at)->f = loud; s.f(); } //= open
static _Alignas(4096) char from[4096], to[4096];
// holds: uses files
void moves_a_page(void) { ((struct slot *)to)->f = quiet; void *at = mremap(from, 4096, 4096, MREMAP_MAYMOVE | MREMAP_FIXED, to); if (at == MAP_FAILED) return; ((struct slot *)at)->f = loud; ((struct slot *)to)->f(); } //= open
// holds: uses environment, files, user
void adds_to_a_list(void) { struct slot s = {"x", quiet}; glob_t g = {.gl_offs = 1}; if (glob("/", GLOB_DOOFFS, 0, &g)) return; g.gl_pathv[0] = (char *)&s; glob("/etc", GLOB_DOOFFS | GLOB_APPEND, 0, &g); ((struct slot *)g.gl_pathv[0])->f = loud; s.f(); } //= open

// Somebody has handed it out before, and now it comes back
// holds: uses programs, process, waits
void waits_for_a_signal(void) { struct slot s = {"x", quiet}; sigset_t set; sigemptyset(&set); sigaddset(&set, SIGUSR1); sigprocmask(SIG_BLOCK, &set, 0); sigqueue(getpid(), SIGUSR1, (union sigval){.sival_ptr = &s}); siginfo_t i; if (sigwaitinfo(&set, &i) > 0) ((struct slot *)i.si_value.sival_ptr)->f = loud; s.f(); } //= broken
static struct slot third = {"x", quiet};
static void *leaves(void *p) { pthread_exit(&third); }
// holds: uses threads, waits
void gets_it_from_a_thread(void) { pthread_t t; void *got = 0; pthread_create(&t, 0, leaves, 0); pthread_join(t, &got); ((struct slot *)got)->f = loud; third.f(); } //= open
// holds: uses computer
void as_a_size(void) { struct slot s = {"x", quiet}; pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setguardsize(&a, (size_t)&s); size_t n; pthread_attr_getguardsize(&a, &n); ((struct slot *)n)->f = loud; s.f(); } //= open

// The bytes of an address, turned round and back
// holds: uses nothing
void turns_it(void) { struct slot s = {"x", quiet}; struct slot *p = &s; memfrob(&p, 8); memfrob(&p, 8); p->f = loud; s.f(); } //= open
// holds: uses nothing
void turns_half_of_it(void) { struct slot s = {"x", quiet}; struct slot *p = &s, *q; char *b = (char *)&q; swab(&p, &q, 8); for (int i = 0; i < 8; i += 2) { char c = b[i]; b[i] = b[i + 1]; b[i + 1] = c; } q->f = loud; s.f(); } //= open
// holds: uses nothing
void copies_it_as_text(void) { struct slot s = {"x", quiet}; struct slot *p = &s, *q; wcpncpy((wchar_t *)&q, (wchar_t *)&p, 2); q->f = loud; s.f(); } //= open
