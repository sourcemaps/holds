// Whoever gets an address behind `...` may write there: `%n`, `scanf`, a format that nobody here can read, or a system call that gets it as a number
#define _GNU_SOURCE
#include <err.h>
#include <error.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <syslog.h>
#include <unistd.h>
#include <wchar.h>
typedef void (*fn)(void);
static void quiet(void) {}
// holds: uses nothing
void scan_s(const char *s) { fn f = 0; sscanf(s, "%s", (char *)&f); if (f) f(); } //= open
// holds: uses nothing
void scan_fmt(const char *s, const char *fmt) { fn f = 0; sscanf(s, fmt, &f); if (f) f(); } //= open
// holds: uses nothing
void scan_pos(const char *s) { fn f = 0; sscanf(s, "%1$u", (unsigned *)&f); if (f) f(); } //= open
// holds: uses nothing
void scan_own(const char *s) { fn f = 0; char *p = 0; if (sscanf(s, "%ms", &p) == 1) memcpy(&f, p, 3); if (f) f(); } //= open
// Fewer bytes than an address has are enough, if the others are 0
// holds: uses nothing
void scan_d(const char *s) { fn f = 0; sscanf(s, "%d", (int *)&f); if (f) f(); } //= open
// holds: uses nothing
void scan_3(const char *s) { fn f = 0; sscanf(s, "%3c", (char *)&f); if (f) f(); } //= open
// holds: uses nothing
void scan_list(const char *s) { fn f = 0; sscanf(s, "%3[a-z]", (char *)&f); if (f) f(); } //= open
// holds: uses nothing
void scan_n(const char *s) { fn f = 0; sscanf(s, "%*s%n", (int *)&f); if (f) f(); } //= open
static int scans(const char *s, const char *how, ...) { va_list a; va_start(a, how); int n = vsscanf(s, how, a); va_end(a); return n; }
// holds: uses nothing
void scan_v(const char *s) { fn f = 0; scans(s, "%p", &f); if (f) f(); } //= open
// holds: uses nothing
void sn_n(int len) { fn f = 0; snprintf(0, 0, "%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// holds: uses nothing
void sn_fmt(const char *fmt, int len) { fn f = 0; char b[4]; snprintf(b, 4, fmt, len, "", (int *)&f); if (f) f(); } //= open
// holds: uses prints
void pr_n(int len) { fn f = 0; printf("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// holds: uses prints
void wx_n(int len) { fn f = 0; warnx("%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// holds: uses prints
void er_n(int len) { fn f = 0; error(0, 0, "%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// holds: uses prints
void w_n(int len) { fn f = 0; wprintf(L"%*s%n", len, "", (int *)&f); if (f) f(); } //= open
// holds: uses files, prints
void sys_n(int len) { fn f = 0; syslog(1, "%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static int says(char *to, const char *how, ...) { va_list a; va_start(a, how); int n = vsnprintf(to, 9, how, a); va_end(a); return n; }
// holds: uses nothing
void v_n(int len) { fn f = 0; char b[9]; says(b, "%*s%n", len, "", (int *)&f); if (f) f(); } //= open
static void put(int n, ...) { va_list a; va_start(a, n); long *to = va_arg(a, long *); *to = n; va_end(a); }
// holds: uses nothing
void own_v(int n) { fn f = 0; put(n, &f); if (f) f(); } //= open
// holds: uses process
void number_prctl(void) { fn f[2] = {0, 0}; prctl(PR_GET_NAME, (unsigned long)f, 0UL, 0UL, 0UL); if (f[0]) f[0](); } //= open
// holds: uses files
void number_syscall(const char *p) { fn f = 0; syscall(SYS_readlink, (long)p, (long)&f, 3L); if (f) f(); } //= open
// holds: uses random
void number_random(void) { fn f = 0; syscall(SYS_getrandom, (long)&f, (long)sizeof f, 0L); if (f) f(); } //= open
// holds: uses open
void number_ioctl(int fd) { fn f = 0; ioctl(fd, FIONREAD, (unsigned long)&f); if (f) f(); } //= open
// holds: uses open
void number_fcntl(int fd) { struct { struct flock l; fn f; } x = {{0}, 0}; fcntl(fd, F_GETLK, (long)&x.l); memcpy(&x.f, &x.l.l_start, 8); if (x.f) x.f(); } //= open
// holds: uses random
void number_kept(void) { fn f = 0; long at = (long)&f; syscall(SYS_getrandom, at, 8L, 0L); if (f) f(); } //= open
// Everyday, and fine
struct named { char name[16]; int n; void (*run)(void); };
// holds: uses nothing
void scans_beside(const char *s) { struct named n = {"", 0, quiet}; if (sscanf(s, "%15s %d", n.name, &n.n) == 2) n.run(); } //= kept
// holds: uses prints
void prints_beside(int k) { struct named n = {"", k, quiet}; printf("%s %d %p\n", n.name, n.n, (void *)&n); n.run(); } //= kept
// holds: uses open
void sets_a_mark(int fd) { fn f = quiet; fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK); f(); } //= kept
// holds: uses open
int how_many(int fd) { fn f = quiet; int n = 0; ioctl(fd, FIONREAD, &n); f(); return n; } //= kept
// Two calls in one macro stand at the same place
struct small { long n; fn run; };
#define BOTH(fd, a, b) (read(fd, a, sizeof *(a)) > 0 && read(fd, b, sizeof *(b)) > 0)
// holds: uses open
void reads_both(int fd) { char c; struct small n = {1, quiet}; if (BOTH(fd, &c, &n)) n.run(); } //= open
// holds: uses open
void reads_both_ways(int fd) { char c; struct small n = {1, quiet}; if (BOTH(fd, &n, &c)) n.run(); } //= open
// holds: uses open
void reads_both_texts(int fd) { char c; struct small n = {1, quiet}; if (BOTH(fd, &c, &n.n)) n.run(); } //= kept
