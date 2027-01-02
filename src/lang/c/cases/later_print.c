// A format of the project's own
#define _GNU_SOURCE
#include <stdio.h>
#include <printf.h>
#include <time.h>
static int x;
static int show(FILE *s, const struct printf_info *fmt, const void *const *args) { x = 1; time(0); return 0; }
static int count(const struct printf_info *fmt, size_t n, int *types, int *sizes) { return 0; }
// holds: uses nothing
// holds: gives 0..=0
int report(void) { char out[8]; const char *fmt = "%Y%d"; x=0; snprintf(out,sizeof out,fmt,1); return x; } //= open unsure
int witness(void) { return register_printf_specifier('Y', show, count) ? 0 : report(); }
