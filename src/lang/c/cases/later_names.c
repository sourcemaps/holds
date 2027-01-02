// `error` asks a function of this project for the name that it prints
#define _GNU_SOURCE
#include <err.h>
#include <error.h>
#include <time.h>
static void name(void) { time(0); }
void setup(void) { error_print_progname = name; }
// holds: uses prints
void says(void) { error(0, 0, "a"); } //= open
// holds: uses prints
void says_where(int line) { error_at_line(0, 0, "a.c", line, "b"); } //= open
// holds: uses prints
void another(void) { warnx("a"); } //= kept
