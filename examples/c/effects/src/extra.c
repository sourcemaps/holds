#include <stdio.h>

// Same static function name as ops.c, but prints!
static int shared_helper(int x) {
    puts("from extra");
    return x;
}

// holds: uses nothing
int static_clash_b(int x) { return shared_helper(x); }

// Project-local static shadowing libc `time`: pure!
static int time(int x) { return x & 7; }

// holds: uses nothing
int shadow_time_pure(int x) { return time(x); }
