// What the library has kept from before gets called: streams of the project's own, and signals
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <signal.h>
static int x;
static int finish(void *p) { x = 1; time(0); return 0; }
// holds: uses files
// holds: gives 0..=0
int end(FILE *s) { x = 0; fclose(s); return x; } //= open unsure
int witness(void) { FILE *s = fopencookie(NULL, "w", (cookie_io_functions_t){.close = finish}); return s ? end(s) : 0; }
// holds: gives 0..=0
// holds: uses open
int seek(FILE *s) { x = 0; fseek(s, 0, SEEK_SET); return x; } //= open unsure
// holds: gives 0..=0
int chars(FILE *s) { x = 0; fputc('a', s); putc('a', s); return x; } //= unsure
// holds: gives 0..=0
int prints(void) { x = 0; printf("x"); return x; } //= unsure
static void bang(int n) { x = 1; time(0); }
// holds: gives 0..=0
// holds: uses process
int raised(void) { x = 0; raise(SIGUSR1); return x; } //= open unsure
// holds: gives 0..=0
// holds: uses programs
int killed(void) { x = 0; kill(0, SIGUSR1); return x; } //= open unsure
void hook(void) { signal(SIGUSR1, bang); }
// holds: gives 0..=0
int quiet(void) { x = 0; return x; } //= ok
// holds: gives 0..=0
int length(const char *s) { x = 0; int n = s[0]; return x + n - n; } //= ok
static ssize_t taken(void *p, const char *b, size_t n) { x = 1; return n; }
int by_address(void) { FILE *(*make)(void *, const char *, cookie_io_functions_t) = fopencookie; return !make(0, "w", (cookie_io_functions_t){.write = taken}); }
// holds: gives 0..=0
int all_streams(void) { x = 0; fflush(0); return x; } //= unsure
