// Wrappers around `vsnprintf` and its like: where the addresses behind `...` lead, only the library gets to know
#include <err.h>
#include <stdarg.h>
#include <stdio.h>
typedef void (*fn)(void);
static int scan_in(const char *how, ...) { va_list a; va_start(a, how); int n = vscanf(how, a); va_end(a); return n; }
// holds: uses keyboard
void by_scan(void) { fn f = 0; scan_in("%p", &f); if (f) f(); } //= open
static void writes(const char *how, ...) { char b[16]; va_list a; va_start(a, how); vsnprintf(b, sizeof b, how, a); va_end(a); }
// holds: uses nothing
void by_text(int len) { fn f = 0; writes("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static void counts(const char *how, ...) { va_list a; va_start(a, how); vsnprintf(0, 0, how, a); va_end(a); }
// holds: uses nothing
void by_null(int len) { fn f = 0; counts("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static void prints(const char *how, ...) { va_list a; va_start(a, how); vprintf(how, a); va_end(a); }
// holds: uses prints
void by_print(int len) { fn f = 0; prints("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static void to_fd(int fd, const char *how, ...) { va_list a; va_start(a, how); vdprintf(fd, how, a); va_end(a); }
// holds: uses prints, files
void by_fd(int len) { fn f = 0; to_fd(1, "%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static void warns(const char *how, ...) { va_list a; va_start(a, how); vwarnx(how, a); va_end(a); }
// holds: uses prints
void by_warn(int len) { fn f = 0; warns("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// Twins: nothing gets written back
static void done(void) {}
// holds: uses nothing
void only_writes(int len) { fn f = done; writes("%d %s", len, "x"); f(); } //= kept
// A wish: `%p` only looks at the address, but the wrapper doesn't know this text
// holds: uses nothing
void only_writes_it(int len) { fn f = done; writes("%p", (void *)&f); f(); } //= open
// holds: uses prints
void only_prints(int len) { fn f = done; prints("%d", len); f(); } //= kept
// holds: gives 1
int reads_it(void) { int n = 1; prints("%d", n); return n; } //= ok
// The same wish
// holds: gives 1
int reads_it_too(void) { int n = 1; prints("%p", (void *)&n); return n; } //= unsure
