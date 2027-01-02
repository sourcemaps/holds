#define MASK 7
#define LOG(x)
#include "limit.h"
// holds: uses nothing
int uses_small(int x) { return limit(x); } //= kept
static int helper(int x) { return x; }
// holds: uses nothing
int uses_quiet_helper(int x) { return helper(x); } //= kept
