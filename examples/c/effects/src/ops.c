#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#include <pthread.h>
#include <setjmp.h>
#include <sys/socket.h>
#include "common.h"

// holds: uses nothing
int pure_sum(int a, int b) { return add_pure(a, b); }

// holds: uses clock
long read_clock(void) { return (long)time(NULL); }

// holds: uses files
int open_file_kept(const char *p) {
    FILE *f = fopen(p, "r");
    if (!f) return 0;
    fclose(f);
    return 1;
}

// holds: uses nothing
void print_broken(int x) { printf("%d\n", x); }

// holds: uses network, waits
int net_and_wait(void) {
    int s = socket(AF_INET, SOCK_STREAM, 0);
    if (s >= 0) close(s);
    sleep(1);
    return s;
}

// holds: uses nothing
int env_broken(void) { return getenv("HOME") != NULL; }

static int cmp_pure(const void *a, const void *b) {
    int x = *(const int *)a, y = *(const int *)b;
    return (x > y) - (x < y);
}

static int cmp_loud(const void *a, const void *b) {
    puts("cmp");
    return cmp_pure(a, b);
}

// holds: uses nothing
void qsort_pure(int *arr, size_t n) { qsort(arr, n, sizeof(int), cmp_pure); }

// holds: uses nothing
void qsort_loud_broken(int *arr, size_t n) { qsort(arr, n, sizeof(int), cmp_loud); }

// holds: uses nothing
void qsort_handed_open(int *arr, size_t n, int (*cmp)(const void *, const void *)) {
    qsort(arr, n, sizeof(int), cmp);
}

typedef struct {
    int (*fn)(void *, int);
    void *env;
} Closure;

// holds: uses nothing
int closure_dispatch_open(Closure c, int x) { return c.fn(c.env, x); }

static int dbl(int x) { return (x & 0xff) * 2; }
static int (*const const_tbl[1])(int) = { dbl };
static int (*mut_tbl[1])(int) = { dbl };

// holds: uses nothing
int const_table_ok(int x) { return const_tbl[0](x); }

// holds: uses nothing
int mut_table_open(int x) { return mut_tbl[0](x); }

#define SAY_LOUD(msg) puts(msg)

// holds: uses nothing
void macro_hides_print(void) { SAY_LOUD("hi"); }

extern int ext_unknown(int x);

// holds: uses nothing
int extern_no_body(int x) { return ext_unknown(x); }

static int shared_helper(int x) { return x & 7; }

// holds: uses nothing
int static_clash_a(int x) { return shared_helper(x); }

// holds: uses nothing
int inline_asm_open(int x) {
    int r;
    __asm__ volatile("mov %1, %0" : "=r"(r) : "r"(x));
    return r;
}

// holds: uses nothing
int setjmp_open(jmp_buf b) { return setjmp(b); }

static void *loud_worker(void *arg) {
    (void)arg;
    puts("worker");
    return NULL;
}

// holds: uses threads
void thread_spawn_loud(void) {
    pthread_t t;
    pthread_create(&t, NULL, loud_worker, NULL);
}
