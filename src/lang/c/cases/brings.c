// Numbers that come from elsewhere can be the address of a function
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <time.h>
#include <sys/stat.h>
#include <sys/wait.h>
typedef void (*fn)(void);
// holds: uses clock
void n1(void) { ((fn)time(0))(); } //= open
// holds: uses clock
void n2(void) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); ((fn)t.tv_nsec)(); } //= open
// holds: uses files
void n3(void) { struct stat t; stat("x", &t); ((fn)t.st_size)(); } //= open
// holds: uses files, clock, random
void n4(void) { char t[] = "/tmp/xXXXXXX"; mkstemp(t); long n; memcpy(&n, t + 4, 8); ((fn)n)(); } //= open
// holds: uses environment
void n5(void) { extern char **environ; ((fn)atol(environ[0]))(); } //= open
// holds: uses clock
void n6(void) { time_t n; time(&n); ((fn)n)(); } //= open
// holds: uses clock, environment, files
void n7(void) { time_t n = time(0); struct tm *t = gmtime(&n); ((fn)(long)t->tm_sec)(); } //= open
// holds: uses process, programs, waits
void n8(void) { int st; wait(&st); ((fn)(long)st)(); } //= open
// holds: uses clock, environment, files
void n9(void) { struct tm t; time_t n = 5; localtime_r(&n, &t); ((fn)(long)t.tm_hour)(); } //= open
// holds: uses random
void n10(void) { ((fn)random())(); } //= open
// holds: uses environment
void n11(void) { ((fn)strtol(getenv("A"), 0, 16))(); } //= open
struct pack { void (*cb)(void); struct stat st; struct timespec at; };
static void quiet(void) { }
// holds: uses files, clock
void n12(void) { struct pack p = {.cb = quiet}; stat("x", &p.st); clock_gettime(CLOCK_REALTIME, &p.at); p.cb(); } //= kept
// holds: uses clock
void n13(void) { void (*f)(void) = quiet; time_t t; time(&t); if (t) f(); } //= kept
// holds: uses files, clock
void n14(struct pack *p) { p->cb = quiet; stat("x", &p->st); clock_gettime(CLOCK_REALTIME, &p->at); p->cb(); } //= open
// The library's functions by their address
// holds: uses open
void n15(int from) { long (*get)(int, void *, unsigned long) = (void *)read; fn f = quiet; get(from, &f, sizeof f); f(); } //= open
static const struct { char *(*var)(const char *); } table = {getenv};
// holds: uses environment
void n16(void) { ((fn)table.var("A"))(); } //= open
// holds: uses folder, environment, files
void n17(void) { ((fn)strtoul(get_current_dir_name(), 0, 16))(); } //= open
// holds: uses folder
void n18(void) { char *s = getcwd(0, 0); fn f; memcpy(&f, s, sizeof f); f(); } //= open
