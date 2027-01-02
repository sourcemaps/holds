#define _GNU_SOURCE
#include <err.h>
#include <getopt.h>
#include <langinfo.h>
#include <locale.h>
#include <netdb.h>
#include <poll.h>
#include <pthread.h>
#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <threads.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
// The time zone and its file belong to `clock`. UTC needs nothing, also if the library reads the zone at its first use
// holds: uses clock
struct tm *here(time_t t) { return localtime(&t); } //= kept
// holds: uses environment, files
struct tm *here_too(time_t t) { return localtime(&t); } //= broken
// holds: uses nothing
struct tm *utc(time_t t) { return gmtime(&t); } //= kept
// holds: uses nothing
time_t back(struct tm *t) { return timegm(t); } //= kept
// holds: uses nothing
size_t day(char *to, struct tm *t) { return strftime(to, 20, "%Y-%m-%d %H:%M:%S %%Z", t); } //= kept
// holds: uses clock
size_t zone(char *to, struct tm *t) { return strftime(to, 20, "%H:%M %Z", t); } //= kept
// holds: uses nothing
size_t seconds(char *to, struct tm *t) { return strftime(to, 20, "%-s", t); } //= broken
// holds: uses nothing
size_t who_knows(char *to, const char *how, struct tm *t) { return strftime(to, 20, how, t); } //= broken
// What stops until somebody else has done something waits
// holds: uses threads
int joins(pthread_t it) { return pthread_join(it, 0); } //= broken
// holds: uses threads, waits
int joins_too(thrd_t it) { return thrd_join(it, 0); } //= kept
// holds: uses programs
int waits_for_child(pid_t it) { return waitpid(it, 0, 0); } //= broken
// holds: uses programs
int looks_after_child(pid_t it) { return waitpid(it, 0, WNOHANG); } //= kept
// holds: uses programs
int maybe_waits(pid_t it, int how) { return waitpid(it, 0, how); } //= broken
// holds: uses programs
int runs(const char *text) { return system(text); } //= broken
// holds: uses programs, waits
int runs_and_waits(const char *text) { return system(text); } //= kept
// The search path belongs to `programs`
// holds: uses programs
int searches(char *name, char **args) { return execvp(name, args); } //= kept
// holds: uses nothing
void for_a_sign(pthread_cond_t *it, pthread_mutex_t *lock) { pthread_cond_wait(it, lock); } //= broken
// holds: uses nothing
void takes_a_lock(pthread_mutex_t *lock) { pthread_mutex_lock(lock); pthread_mutex_unlock(lock); } //= kept
// holds: uses open
int sleeps(void) { return poll(0, 0, 100); } //= broken
// holds: uses open
int only_looks(struct pollfd *all) { return poll(all, 1, 0); } //= kept
// holds: uses files, clock
int makes_a_file(char *name) { return mkstemp(name); } //= broken
// holds: uses files, random
int makes_a_file_too(char *name) { return mkstemp(name); } //= kept
// holds: uses files, random
char *names_a_file(void) { return tempnam(0, "a"); } //= broken
// holds: uses user
int has_user(const char *name) { return getpwnam(name) != 0; } //= kept
// holds: uses folder
char *folder(void) { return getcwd(0, 0); } //= kept
// holds: uses folder
char *folder_by_name(void) { return get_current_dir_name(); } //= broken
// It takes what `PWD` says, if that's the same folder
// holds: uses folder, environment
char *folder_by_name_too(void) { return get_current_dir_name(); } //= kept
// holds: uses computer
long page(void) { return sysconf(_SC_PAGESIZE); } //= kept
// holds: uses computer
long cores(void) { return sysconf(_SC_NPROCESSORS_ONLN); } //= kept
// holds: uses process
void plain(void) { setlocale(LC_ALL, "C"); } //= kept
// holds: uses process, environment
void of_the_user(void) { setlocale(LC_ALL, ""); } //= kept
// Calls by number
// holds: uses computer
long thread(void) { return syscall(SYS_gettid); } //= kept
// holds: uses nothing
long wakes(int *it) { return syscall(SYS_futex, it, 129, 1, 0, 0, 0); } //= kept
// holds: uses nothing
long waits_here(int *it) { return syscall(SYS_futex, it, 128, 1, 0, 0, 0); } //= broken
// holds: uses arguments
int options(int many, char **all) { return getopt(many, all, "a"); } //= broken
// holds: uses arguments, environment
int quiet_options(int many, char **all) { return getopt(many, all, ":a"); } //= kept
// holds: uses prints
void warns(void) { warnx("a"); } //= kept
// holds: uses prints, arguments
void gives_up(void) { errx(1, "a"); } //= broken
// holds: gives 1..=1
int behind_the_end(int x) { if (x) errx(1, "a"); return x == 0; } //= ok
// holds: uses nothing
size_t letters(const wchar_t *text) { return wcslen(text); } //= kept
// Whoever asks for the language that's set needs the environment. Functions that only follow it don't, although somebody chooses one here
// holds: uses nothing
char *message(int of) { return strerror(of); } //= kept
// holds: uses prints
void says(void) { perror("a"); } //= kept
// holds: uses nothing
double number(const char *text) { return strtod(text, 0); } //= kept
// holds: uses nothing
int in_order(const char *a, const char *b) { return strcoll(a, b); } //= kept
// holds: uses nothing
char *which(void) { return setlocale(LC_ALL, 0); } //= broken
// holds: uses nothing
char *which_letters(void) { return nl_langinfo(CODESET); } //= broken
// holds: uses environment
char *which_point(void) { return localeconv()->decimal_point; } //= kept
// holds: uses folder, process
int goes(void) { return chdir("/"); } //= kept
// holds: uses process
int goes_too(void) { return chdir("/"); } //= broken
// holds: uses network
int finds(const char *name, struct addrinfo **all) { return getaddrinfo(name, 0, 0, all); } //= kept
// holds: uses terminal
char *line_name(void) { return ttyname(0); } //= kept
