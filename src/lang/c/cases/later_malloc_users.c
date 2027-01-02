// The library calls the project's own `malloc`, also where nobody thinks of that
#define _GNU_SOURCE
#include <glob.h>
#include <iconv.h>
#include <regex.h>
#include <semaphore.h>
#include <spawn.h>
#include <string.h>
#include <unistd.h>
#include <wchar.h>
static char heap[1 << 20]; static size_t used;
void *malloc(size_t n) { write(1, "M", 1); void *p = heap + used; used += (n + 15) & ~15ul; return p; }
void *calloc(size_t a, size_t b) { return malloc(a * b); }
void *realloc(void *p, size_t n) { return malloc(n); }
void free(void *p) { write(1, "F", 1); }
// holds: uses nothing
void with_regcomp(regex_t *r) { regcomp(r, "a+", REG_EXTENDED); } //= open
// holds: uses nothing
void with_regexec(regex_t *r) { regexec(r, "aaa", 0, 0, 0); } //= open
// holds: uses nothing
void with_regfree(regex_t *r) { regfree(r); } //= open
// holds: uses environment, files
iconv_t with_iconv_open(void) { return iconv_open("UTF-8", "LATIN1"); } //= open
// holds: uses nothing
void with_iconv_close(iconv_t how) { iconv_close(how); } //= open
// holds: uses nothing
wchar_t *with_wcsdup(const wchar_t *s) { return wcsdup(s); } //= open
// holds: uses nothing
void with_globfree(glob_t *g) { globfree(g); } //= open
// holds: uses files
void with_sem_close(sem_t *s) { sem_close(s); } //= open
// holds: uses files
void with_addopen(posix_spawn_file_actions_t *a) { posix_spawn_file_actions_addopen(a, 1, "x", 0, 0); } //= open
// holds: uses nothing
size_t without(const char *s) { return strlen(s) + memcmp(s, "a", 1); } //= kept
