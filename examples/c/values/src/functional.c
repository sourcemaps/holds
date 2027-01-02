#include <stddef.h>
#include "cal.h"

typedef int (*UnaryFn)(int);
typedef int (*BinaryFn)(int, int);

static int inc_one(int x) { return x + 1; }
static int apply_unary(UnaryFn f, int x) { return f(x); }

// holds: gives 0..=12
int apply_twice_ok(int x /* holds: 0..=10 */) {
    return apply_unary(inc_one, apply_unary(inc_one, x));
}

// holds: gives 0..=11
int apply_twice_bad(int x /* holds: 0..=10 */) {
    return apply_unary(inc_one, apply_unary(inc_one, x));
}

typedef struct {
    BinaryFn fn;
    int bound;
} Partial;

static int add_pair(int a, int b) { return a + b; }
static int run_partial(Partial p, int x) { return p.fn(p.bound, x); }

// holds: gives 5..=15
int partial_add_ok(int x /* holds: 0..=10 */) {
    Partial p = { add_pair, 5 };
    return run_partial(p, x);
}

// holds: gives 5..=14
int partial_add_bad(int x /* holds: 0..=10 */) {
    Partial p = { add_pair, 5 };
    return run_partial(p, x);
}

typedef struct {
    int (*fn)(void *, int);
    void *env;
} Closure;

static int mul_env(void *env, int x) {
    int k = *(int *)env;
    return k * x;
}

// holds: gives 0..=15
int closure_scale_ok(int x /* holds: 0..=5 */) {
    int factor = 3;
    Closure c = { mul_env, &factor };
    return c.fn(c.env, x);
}

// holds: gives 0..=12
int closure_scale_bad(int x /* holds: 0..=5 */) {
    int factor = 3;
    Closure c = { mul_env, &factor };
    return c.fn(c.env, x);
}

// holds: gives 0..=0
int rec_down_ok(int n /* holds: 0..=4 */) {
    if (n == 0) return 0;
    return rec_down_ok(n - 1);
}

// holds: gives 0..=0
int rec_down_bad(int n /* holds: 0..=4 */) {
    if (n == 0) return 0;
    return 1 + rec_down_bad(n - 1);
}

typedef struct {
    int has_val;
    union {
        int val;
        int err;
    } u;
} OptInt;

// holds: gives 0..=10
int tagged_ok(int x /* holds: 0..=10 */, int present) {
    OptInt o;
    if (present) {
        o.has_val = 1;
        o.u.val = x;
    } else {
        o.has_val = 0;
        o.u.err = -1;
    }
    return o.has_val ? o.u.val : 0;
}

typedef struct Thunk Thunk;
struct Thunk {
    int (*compute)(Thunk *);
    int arg;
    int done;
    int value;
};

static int compute_month(Thunk *t) {
    return t->arg;
}

static int force_thunk(Thunk *t) {
    if (!t->done) {
        t->value = t->compute(t);
        t->done = 1;
    }
    return t->value;
}

int lazy_thunk_ok(int x /* holds: 1..=12 */) {
    Thunk t = { compute_month, x, 0, 0 };
    return cal_days(force_thunk(&t));
}

int lazy_thunk_bad(int x /* holds: 0..=12 */) {
    Thunk t = { compute_month, x, 0, 0 };
    return cal_days(force_thunk(&t));
}
