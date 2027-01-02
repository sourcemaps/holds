#include <stdlib.h>
#include "rules.h"
#include "shelf.h"

// holds: uses nothing
int put(struct shelf *one, int n) {
    int *all = realloc(one->all, (size_t)(one->many + 1) * sizeof *all);
    if (!all) return 0;
    all[one->many++] = n;
    one->all = all;
    return 1;
}

// holds: uses nothing
int both(int n) {
    struct shelf one = {0, 0};
    int got = put(&one, n) + put(&one, noted(n));
    free(one.all);
    return got;
}
