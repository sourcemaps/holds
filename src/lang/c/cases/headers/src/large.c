#include <stdio.h>
#define MASK 63
#define LOG(x) puts("x")
#include "limit.h"
// holds: uses nothing
int uses_large(int x) { return limit(x); } //= broken
static int helper(int x) { puts("h"); return x; }
// holds: uses nothing
int uses_loud_helper(int x) { return helper(x); } //= broken
