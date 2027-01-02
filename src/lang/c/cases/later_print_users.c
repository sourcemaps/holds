// A format of the project's own also counts for whoever prints by another name, and for the library's own texts
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <err.h>
#include <printf.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <wchar.h>
static int show(FILE *s, const struct printf_info *i, const void *const *a) { puts("called"); return 0; }
static int info(const struct printf_info *i, size_t n, int *t, int *sz) { return 0; }
void setup(void) { register_printf_specifier('Y', show, info); }
// holds: uses nothing
void with_swprintf(void) { wchar_t w[32]; swprintf(w, 32, L"%Y"); } //= open
// holds: uses prints
void with_warnx(void) { warnx("%Y"); } //= open
// holds: uses prints, exit
void with_errx(void) { errx(0, "%Y"); } //= open
// holds: uses nothing
char *with_a_format_of_its_own(const struct tm *t) { return asctime(t); } //= open
// holds: uses nothing
size_t no_format(const char *s) { return strlen(s); } //= kept
