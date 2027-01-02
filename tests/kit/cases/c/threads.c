#include <pthread.h>
#include <stdio.h>
typedef int (*act)(void);
struct box { act what; int n; };
static struct box *kept, spare;
static int is_done;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int quiet(void) { return 1; }
static int loud(void) { puts("LOUD"); return 1; }
static void *other(void *nothing) {
    for (;;) {
        pthread_mutex_lock(&lock);
        int is_there = kept != 0;
        if (is_there) { kept->what = loud; kept->n = 2; kept = 0; is_done = 1; }
        pthread_mutex_unlock(&lock);
        if (is_there) return 0;
    }
}
static void show(struct box *box) { pthread_mutex_lock(&lock); is_done = 0; kept = box; pthread_mutex_unlock(&lock); }
static void rest(void) { for (int done = 0; !done;) { pthread_mutex_lock(&lock); done = is_done; pthread_mutex_unlock(&lock); } }
// holds: uses nothing
int waits_and_calls(int n) { struct box box = {quiet, 1}; show(&box); rest(); return box.what(); } // calm: int waits_and_calls(int n) { struct box box = {quiet, 1}; show(&spare); rest(); return box.what(); }
int try_waits_and_calls(int n) { pthread_t one; pthread_create(&one, 0, other, 0); return waits_and_calls(n); }
// holds: gives 1
int waits_and_reads(int n) { struct box box = {quiet, 1}; show(&box); rest(); return box.n; } // calm: int waits_and_reads(int n) { struct box box = {quiet, 1}; show(&spare); rest(); return box.n; }
int try_waits_and_reads(int n) { pthread_t one; pthread_create(&one, 0, other, 0); return waits_and_reads(n); }
// holds: gives 1
int keeps_it_alone(int n) { struct box box = {quiet, 1}; pthread_mutex_lock(&lock); pthread_mutex_unlock(&lock); return box.n; }
