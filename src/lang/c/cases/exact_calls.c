// What a call needs can depend on what it gets
#define _GNU_SOURCE
#include <error.h>
#include <getopt.h>
#include <glob.h>
#include <linux/futex.h>
#include <locale.h>
#include <stdio.h>
#include <sys/epoll.h>
#include <sys/signalfd.h>
#include <sys/syscall.h>
#include <sys/timerfd.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <iconv.h>
#include <stdlib.h>
// The time zone is in `%Z`, and in what many languages say for `%c`
// holds: uses nothing
size_t fmt_c(char *b, struct tm *m) { return strftime(b, 99, "%c", m); } //= broken
// holds: uses nothing
size_t fmt_Ec(char *b, struct tm *m) { return strftime(b, 99, "%Ec", m); } //= broken
// holds: uses nothing
size_t fmt_plus_Z(char *b, struct tm *m) { return strftime(b, 99, "%+%Z", m); } //= broken
// holds: uses nothing
size_t fmt_Z(char *b, struct tm *m) { return strftime(b, 99, "%H %Z", m); } //= broken
// holds: uses nothing
size_t fmt_day(char *b, struct tm *m) { return strftime(b, 99, "%Y-%m-%dT%H:%M:%S%z %-j %%Z", m); } //= kept
// holds: uses nothing
char *read_day(const char *s, struct tm *m) { return strptime(s, "%Y-%m-%d", m); } //= kept
// holds: uses nothing
char *read_seconds(const char *s, struct tm *m) { return strptime(s, "%s", m); } //= broken
// Only a `:` right at the beginning, or behind one sign, keeps it quiet
// holds: uses environment, arguments
int opts_blank(int argc, char **argv) { return getopt(argc, argv, " +:a"); } //= broken
// holds: uses environment, arguments
int opts_quiet(int argc, char **argv) { return getopt(argc, argv, "+:a"); } //= kept
// holds: uses environment, arguments
int opts_two(int argc, char **argv) { return getopt(argc, argv, "+-:a"); } //= broken
// holds: uses files
long set_mask(void) { return syscall(SYS_umask, 0); } //= broken
// holds: uses files
long set_owner(const char *p) { return syscall(SYS_lchown, p, 1, 1); } //= kept
// holds: uses nothing
long lock_pi(int *u, const struct timespec *t) { return syscall(SYS_futex, u, FUTEX_LOCK_PI, 0, t, 0, 0); } //= broken
// holds: uses nothing
long wake(int *u) { return syscall(SYS_futex, u, FUTEX_WAKE | FUTEX_PRIVATE_FLAG, 1); } //= kept
// holds: uses nothing
long lets_go(int fd) { return syscall(SYS_close, fd); } //= broken
// holds: uses nothing
int peek(int at) { struct epoll_event e; return epoll_wait(at, &e, 1, 0); } //= broken
// holds: uses open
int peek_too(int at) { struct epoll_event e; return epoll_pwait(at, &e, 1, 0, 0); } //= kept
// holds: uses files
int home_glob(const char *p) { glob_t g; int r = glob(p, GLOB_TILDE, 0, &g); globfree(&g); return r; } //= broken
// holds: uses files
int plain_glob(const char *p) { glob_t g; int r = glob(p, GLOB_MARK, 0, &g); globfree(&g); return r; } //= kept
// holds: uses files
int some_glob(const char *p, int how) { glob_t g; int r = glob(p, how, 0, &g); globfree(&g); return r; } //= broken
// holds: uses prints
void says(void) { error(0, 0, "a"); } //= kept
// holds: uses prints
void says_and_ends(void) { error(1, 0, "a"); } //= broken
// Ends of others that are there already
// holds: uses programs
int is_done(int id) { return wait4(id, 0, WNOHANG, 0); } //= kept
// holds: uses programs
int is_any_done(void) { return wait3(0, WNOHANG, 0); } //= kept
// holds: uses programs
int is_one_done(siginfo_t *s) { return waitid(P_ALL, 0, s, WEXITED | WNOHANG); } //= kept
// holds: uses programs
int waits_for_one(siginfo_t *s) { return waitid(P_ALL, 0, s, WEXITED); } //= broken
// holds: uses programs
int waits_for_that(int id) { return wait4(id, 0, WUNTRACED, 0); } //= broken
// The language of this program
// holds: uses environment
const char *which(void) { return setlocale(LC_ALL, 0); } //= kept
// holds: uses process
void the_same_everywhere(void) { setlocale(LC_ALL, "C"); } //= kept
// holds: uses process
void as_it_is_here(void) { setlocale(LC_ALL, ""); } //= broken
// holds: uses nothing
locale_t one_for_numbers(void) { return newlocale(LC_NUMERIC_MASK, "C", 0); } //= kept
// holds: uses nothing
locale_t one_of_here(void) { return newlocale(LC_NUMERIC_MASK, "", 0); } //= broken
// `GCONV_PATH` says where the library looks for code that does it, whatever the names are
// holds: uses nothing
iconv_t both_named(void) { return iconv_open("UTF-8", "LATIN1"); } //= broken
// holds: uses nothing
iconv_t one_of_the_language(void) { return iconv_open("UTF-8", ""); } //= broken
// holds: uses files
char *from_the_top(char *to) { return realpath("/etc/..", to); } //= kept
// holds: uses files
char *from_here(char *to) { return realpath("..", to); } //= broken
// Another one, or one that's there already
// holds: uses process
int new_signals(const sigset_t *s) { return signalfd(-1, s, 0); } //= kept
// holds: uses nothing
int new_signals_too(const sigset_t *s) { return signalfd(-1, s, 0); } //= broken
// holds: uses nothing
int other_signals(int fd, const sigset_t *s) { return signalfd(fd, s, 0); } //= broken
// holds: uses clock
int when(int fd, struct itimerspec *t) { return timerfd_gettime(fd, t); } //= broken
