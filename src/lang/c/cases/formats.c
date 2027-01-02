// `strftime` needs `clock` if its text asks for the time zone. What stands in a text that isn't `const` may be another one by then
#include <time.h>
static char changes[] = "%Y-%m-%d", asks[] = "%H:%M %Z";
static const char *points = "%Y", *points_there = "%Y", *stays_there = "%Z";
static const char *const stays = "%Y";
void set(const char *to) { points_there = to; changes[1] = to[1]; }
// holds: uses nothing
int f1(char *to, const struct tm *t) { return strftime(to, 20, changes, t) > 0; } //= open
// holds: uses nothing
int f2(char *to, const struct tm *t) { return strftime(to, 20, asks, t) > 0; } //= broken
// Nobody writes to `points`
// holds: uses nothing
int f3(char *to, const struct tm *t) { return strftime(to, 20, points, t) > 0; } //= kept
// holds: uses nothing
int f4(char *to, const struct tm *t) { return strftime(to, 20, points_there, t) > 0; } //= open
// holds: uses nothing
int f5(char *to, const struct tm *t) { return strftime(to, 20, stays_there, t) > 0; } //= broken
// holds: uses nothing
int f6(char *to, const struct tm *t) { return strftime(to, 20, stays, t) > 0; } //= kept
// holds: uses clock
int f7(char *to, const struct tm *t) { return strftime(to, 20, asks, t) > 0; } //= kept
// holds: uses nothing
int f8(char *to, const struct tm *t, const char *how) { return strftime(to, 20, how, t) > 0; } //= broken
// A call gets a name of its own for what its text says, and what `strftime` gives is still known
// holds: uses nothing
// holds: gives 0..=9
int how_long(const struct tm *t) { char b[10]; return strftime(b, sizeof b, "%Y", t); } //= kept ok
