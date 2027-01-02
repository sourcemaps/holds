#include <pthread.h>
#include <stdio.h>
#include <sys/file.h>
#include <unistd.h>

static int g, lock = -1;
static pthread_mutex_t held = PTHREAD_MUTEX_INITIALIZER;
static int first(int a, int b) { (void)b; return a; }
static int last(int a, int b) { (void)a; return b; }
static int looks(void) { return g; }
// None of these gets an address, so they write nothing themselves. But another thread can, until they're through
static int by_lock(void) { return flock(lock, LOCK_EX); }
static int by_close(int fd) { return close(fd); }
static int by_sleep(void) { return usleep(20000); }

// gcc looks at the last input first, and clang at the first one
// holds: gives 0
int before_a_lock(void) { g = 0; return first(g, by_lock()); } //= unsure
// holds: gives 0
int behind_a_lock(void) { g = 0; return last(by_lock(), g); } //= unsure
// holds: gives 0
int before_a_sleep(void) { g = 0; return g + by_sleep() * 0; } //= unsure
// holds: gives 0
int before_a_close(int fd) { g = 0; return first(looks(), by_close(fd)); } //= unsure
// holds: gives 1
int writes_beside_it(void) { g = 0; first(g = 1, by_lock()); return g; } //= unsure
// holds: gives 0
int first_this(void) { g = 0; int now = g; return first(now, by_lock()); } //= ok
// holds: gives 0
int own_one(void) { int own = 0; return first(own, by_lock()); } //= ok
// holds: gives 0
int nobody_waits(void) { g = 0; return first(g, looks()); } //= ok
// holds: gives 0..=1
int still_something(int fd) { g = 0; return first(g != 0, by_close(fd)); } //= ok

static void *other(void *p) { pthread_mutex_lock(&held); g = 1; pthread_mutex_unlock(&held); flock(lock, LOCK_UN); return p; }
int start(void) { pthread_t t; return pthread_create(&t, 0, other, 0); }
