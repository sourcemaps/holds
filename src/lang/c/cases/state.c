// What's still known about a variable that others can get at, too: other functions, threads and signals.
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <unistd.h>

static int count;
int seen;
static int next(void) { return ++count; }
void unknown(void);
void unknown_with(int *p);

// holds: gives 2..=2
int counts(void) { count = 0; next(); return next(); } //= ok
// holds: gives 0..=9
int looks_twice(void) { if (seen < 0 || seen > 9) return 0; return seen; } //= ok
// holds: gives 0..=9
int only_looks(void) { return seen; } //= unsure
// holds: gives 1..=1
int over_a_call(void) { seen = 1; unknown(); return seen; } //= unsure
// holds: gives 1..=1
int over_a_static(void) { static int here; here = 1; unknown(); return here; } //= unsure
// holds: gives 1..=1
int over_an_address(int *p) { seen = 1; *p = 2; return seen; } //= unsure
// holds: gives 1..=1
int own_and_kept(void) { int x = 1; unknown(); return x; } //= ok
// holds: gives 1..=1
int own_and_given(void) { int x = 1; unknown_with(&x); return x; } //= unsure
// holds: gives 1..=1
int own_and_given_before(void) { int x; unknown_with(&x); x = 1; unknown(); return x; } //= unsure
// holds: gives 10..=10
int in_a_loop(void) { seen = 0; for (int i = 0; i < 10; i++) seen++; return seen; } //= ok
// holds: gives 0..=0
int two_names(void) { int *p = &seen; seen = 0; *p = 1; return seen; } //= mistake
static int table[4];
// holds: gives 5..=5
int in_a_table(int i /* holds: 0..=3 */) { table[i] = 5; return table[i]; } //= ok
// holds: gives 5..=5
int beside_in_a_table(int i /* holds: 0..=3 */) { table[0] = 5; table[i] = 6; return table[0]; } //= mistake

static volatile int flag;
// holds: gives 1..=1
int volatile_after_writing(void) { flag = 1; return flag; } //= unsure
// holds: gives 1..=1
int volatile_twice(void) { return flag == flag; } //= unsure
// What another thread has done before it sets the flag can be seen afterwards
// holds: gives 1..=1
int behind_a_volatile(void) { seen = 1; while (!flag) { } return seen; } //= unsure
// holds: gives 1..=1
int volatile_by_address(void) { seen = 1; volatile int *p = &seen; return *p; } //= unsure
// holds: gives 1..=1
int volatile_own(void) { int x = 1; volatile int y = 2; return x; } //= ok

static _Atomic int atom;
static atomic_flag taken;
static int guarded;
// holds: gives 1..=1
int atomic_after_writing(void) { atom = 1; return atom; } //= unsure
// holds: gives 1..=1
int behind_an_atomic(void) { guarded = 1; while (atomic_load_explicit(&atom, memory_order_acquire) == 0) { } return guarded; } //= unsure
// holds: gives 1..=1
int behind_an_exchange(void) { guarded = 1; atomic_exchange(&atom, 2); return guarded; } //= unsure
// holds: gives 1..=1
int behind_a_comparison(void) { int old = 0; guarded = 1; atomic_compare_exchange_strong(&atom, &old, 2); return guarded; } //= unsure
// holds: gives 1..=1
int behind_a_fence(void) { guarded = 1; atomic_thread_fence(memory_order_acquire); return guarded; } //= unsure
// holds: gives 1..=1
int behind_a_flag(void) { guarded = 1; atomic_flag_clear(&taken); while (atomic_flag_test_and_set(&taken)) { } return guarded; } //= unsure
// holds: gives 1..=1
int behind_an_old_one(void) { guarded = 1; __sync_synchronize(); return guarded; } //= unsure
// holds: gives 1..=1
int behind_an_old_sum(void) { static int n; guarded = 1; __sync_fetch_and_add(&n, 1); return guarded; } //= unsure
// holds: gives 1..=1
int behind_an_assembly(void) { guarded = 1; __asm__ volatile("" ::: "memory"); return guarded; } //= unsure

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
// holds: gives 1..=1
int between_locks(void) { //= unsure
    pthread_mutex_lock(&lock);
    guarded = 1;
    pthread_mutex_unlock(&lock);
    pthread_mutex_lock(&lock);
    int now = guarded;
    pthread_mutex_unlock(&lock);
    return now;
}
// holds: gives 1..=1
int inside_a_lock(void) { //= ok
    pthread_mutex_lock(&lock);
    guarded = 1;
    int now = guarded;
    pthread_mutex_unlock(&lock);
    return now;
}
// holds: gives 1..=1
int over_a_wait(void) { pthread_mutex_lock(&lock); guarded = 1; pthread_cond_wait(&cond, &lock); return guarded; } //= unsure
static void *work(void *p) { *(int *)p = 7; return 0; }
// holds: gives 1..=1
int over_a_thread(void) { //= unsure
    int x = 1;
    pthread_t t;
    if (pthread_create(&t, 0, work, &x)) return 1;
    pthread_join(t, 0);
    return x;
}
// holds: gives 1..=1
int over_a_sleep(void) { guarded = 1; usleep(10); return guarded; } //= unsure

static volatile sig_atomic_t stop;
static void on_signal(int number) { stop = 1; }
// holds: gives 0..=0
int over_a_signal(void) { stop = 0; signal(SIGINT, on_signal); raise(SIGINT); return stop; } //= unsure
// holds: gives 0..=0
int with_a_handler(void) { stop = 0; return stop; } //= unsure
// holds: gives 1..=1
int two_globals(void) { seen = 1; count = 2; return seen; } //= ok
// holds: gives 1..=1
int by_an_input(int *p) { seen = 1; if (p == &seen) return 1; count = 2; return seen; } //= ok
static int first_name = 1;
extern int second_name __attribute__((alias("first_name")));
// holds: gives 1..=1
int with_two_names(void) { first_name = 1; second_name = 2; return first_name; } //= mistake
