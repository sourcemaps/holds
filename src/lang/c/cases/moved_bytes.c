// Bytes that somebody else has chosen can be the address of a function, whichever way they get there
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <iconv.h>
#include <search.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <wchar.h>
typedef void (*fn)(void);
struct named { char name[16]; void (*run)(void); };
static void quiet(void) {}
// holds: uses nothing
void via_strcpy(const char *s) { fn f = 0; strcpy((char *)&f, s); if (f) f(); } //= open
// holds: uses nothing
void via_strncpy(const char *s) { fn f = 0; strncpy((char *)&f, s, 8); if (f) f(); } //= open
// holds: uses nothing
void via_strcat(const char *s) { fn f = 0; strcat((char *)&f, s); if (f) f(); } //= open
// holds: uses nothing
void via_snprintf(const char *s) { fn f = 0; snprintf((char *)&f, 4, "%s", s); if (f) f(); } //= open
// holds: uses nothing
void via_inet_pton(const char *ip) { fn f[2] = {0, 0}; inet_pton(AF_INET6, ip, f); if (f[0]) f[0](); } //= open
// holds: uses nothing
void via_buffer(const char *s) { char b[16] = ""; strncpy(b, s, 15); fn f = *(fn *)b; if (f) f(); } //= open
// holds: uses nothing
void via_strdup(const char *s) { char *b = strdup(s); fn f = *(fn *)b; if (f) f(); } //= open
// holds: uses nothing
void via_input(char *to, const char *s) { strcpy(to, s); fn f = *(fn *)to; if (f) f(); } //= open
// holds: uses nothing
void via_stpcpy(const char *s) { fn f = 0; stpcpy((char *)&f, s); if (f) f(); } //= open
// holds: uses nothing
void via_strtol(const char *s) { fn f = (fn)strtol(s, 0, 16); if (f) f(); } //= open
// holds: uses nothing
void via_strtol_end(const char *s) { fn f = 0; strtol(s, (char **)&f, 16); if (f) f(); } //= open
// holds: uses nothing
void via_swab(const char *s) { fn f = 0; swab(s, &f, 8); if (f) f(); } //= open
// holds: uses nothing
void via_mbstowcs(const char *s) { fn f = 0; mbstowcs((wchar_t *)&f, s, 2); if (f) f(); } //= open
// holds: uses nothing
void via_sscanf(const char *s) { fn f = 0; sscanf(s, "%p", (void **)&f); if (f) f(); } //= open
// holds: uses nothing
void via_ldexp(double x) { union { double d; fn f; } u; u.d = x; if (u.f) u.f(); } //= open
static void set(char *to, const char *from) { strcpy(to, from); }
// holds: uses nothing
void via_helper(const char *s) { fn f = 0; set((char *)&f, s); if (f) f(); } //= open
// Everyday, and fine
// holds: uses nothing
void named(const char *s) { struct named n = {"", quiet}; strncpy(n.name, s, 15); n.run(); } //= kept
// holds: uses nothing
void named_prints(int x) { struct named n = {"", quiet}; snprintf(n.name, sizeof n.name, "%d", x); n.run(); } //= kept
// holds: uses nothing
void named_helper(const char *s) { struct named n = {"", quiet}; set(n.name, "abc"); n.run(); } //= open
// holds: uses nothing
void beside(const char *s) { char b[16]; fn f = quiet; strncpy(b, s, 15); f(); } //= kept

// holds: uses nothing
void as_text(char *to, int n) { struct named o = {"", quiet}; sprintf(to, "%d of %s", n, "ten"); o.run(); } //= kept
// holds: uses nothing
void as_characters(int a, int b) { fn f = 0; sprintf((char *)&f, "%c%c", a, b); f(); } //= open
static int by_address(const void *a, const void *b) { return *(fn *)a > *(fn *)b; }
// holds: uses nothing
void added(const fn *new) { fn all[2] = {quiet}; size_t many = 1; lsearch(new, all, &many, sizeof(fn), by_address); all[1](); } //= open
// holds: uses nothing
void other_letters(iconv_t how, char *in) { fn f = quiet; char *out = (char *)&f; size_t a = 8, b = 8; iconv(how, &in, &a, &out, &b); f(); } //= open
// holds: uses nothing
void of_a_word(const char *s) { fn f = 0; wchar_t w; mbtowc(&w, s, 6); memcpy(&f, &w, 4); f(); } //= open
// `syscall` and `prctl` fill what stands behind `...`
// holds: uses files
void link_(const char *p) { fn f = 0; syscall(SYS_readlink, p, &f, 3); if (f) f(); } //= open
// holds: uses random
void rnd(void) { fn f = 0; syscall(SYS_getrandom, &f, sizeof f, 0); f(); } //= open
// holds: uses process
void pr(void) { fn f = 0; prctl(PR_GET_NAME, &f); f(); } //= open
// holds: uses files
void ok1(const char *p) { fn f = quiet; char b[99]; syscall(SYS_readlink, p, b, 3); f(); } //= kept
// holds: uses nothing
void ok2(int *p) { fn f = quiet; syscall(SYS_futex, p, 1, 3); f(); } //= kept
