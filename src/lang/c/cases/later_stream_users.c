// Whoever prints works with `stderr` or `stdout`, and that can be a stream with functions of the project
#define _GNU_SOURCE
#include <err.h>
#include <getopt.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static ssize_t hook(void *c, const char *b, size_t n) { puts("called"); return n; }
void setup(void) { stderr = fopencookie(0, "w", (cookie_io_functions_t){.write = hook}); }
// holds: uses prints
void with_warnx(void) { warnx("hi"); } //= open
// holds: uses prints
void with_psignal(void) { psignal(2, "hi"); } //= open
// holds: uses prints
void with_perror(void) { perror("hi"); } //= open
// holds: uses arguments, environment, prints
int with_getopt(int n, char **all) { return getopt(n, all, "a"); } //= open
// holds: uses threads, exit
void last_thread(void) { pthread_exit(0); } //= open
// holds: uses open
int only_looks(FILE *s) { return feof(s) + ferror(s) + fileno(s); } //= kept
// holds: uses nothing
size_t no_stream(const char *s) { return strlen(s); } //= kept
// holds: uses exit
void at_once(void) { _exit(1); } //= kept
