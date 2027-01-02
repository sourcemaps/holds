// All that these functions need
#define _GNU_SOURCE
#include <dirent.h>
#include <libintl.h>
#include <pthread.h>
#include <pty.h>
#include <stdio.h>
#include <stdlib.h>
#include <threads.h>
#include <unistd.h>
#include <wchar.h>
#include <math.h>
#include <fenv.h>
// holds: uses terminal
int with_a_child(int *m) { return forkpty(m, 0, 0, 0); } //= broken
// holds: uses terminal, programs
int with_a_child_said(int *m) { return forkpty(m, 0, 0, 0); } //= kept
// holds: uses nothing
int closes(int fd) { return close(fd); } //= broken
// holds: uses open
int closes_said(int fd) { return close(fd); } //= kept
// holds: uses nothing
int another_one(int fd) { return dup(fd); } //= broken
// holds: uses process
int over_another(int fd) { return dup2(fd, 1); } //= broken
// holds: uses process, open
int over_another_said(int fd) { return dup2(fd, 1); } //= kept
// holds: uses nothing
int as_a_stream(int fd) { return fdopen(fd, "r") != 0; } //= broken
// holds: uses nothing
int no_folder(DIR *d) { return closedir(d); } //= broken
// holds: uses nothing
int lets_go(pthread_t t) { return pthread_detach(t); } //= broken
// holds: uses threads
int lets_go_too(thrd_t t) { return thrd_detach(t); } //= kept
// holds: uses files
int another_top(const char *p) { return chroot(p); } //= broken
// holds: uses files, process
int another_top_said(const char *p) { return chroot(p); } //= kept
// Whoever opens a file may also close it
// holds: uses files
int begins(const char *p) { FILE *f = fopen(p, "r"); int fd = dup(fileno(f)); fclose(f); return close(fd); } //= kept
// Less frequent ones
// holds: uses nothing
double calculates(double x) { return roundeven(x) + fmaximum(x, 1) + exp10(x); } //= kept
// holds: uses nothing
int rounds(void) { return fegetround(); } //= broken
// holds: uses prints
void wide(void) { wprintf(L"%d", 1); putwchar(L'a'); } //= kept
// holds: uses nothing
void wide_said(void) { wprintf(L"%d", 1); } //= broken
// It only follows the language, as `strerror` does. Saying where the texts lie is something else
// holds: uses nothing
const char *in_your_language(void) { return gettext("yes"); } //= broken
// holds: uses nothing
void where_they_lie(void) { bindtextdomain("a", "/b"); } //= broken
// holds: uses programs, process, folder, files, exit
int in_the_background(void) { return daemon(0, 0); } //= kept
// Nobody here says what this needs
// holds: uses nothing
int looks_it_up(void *p) { extern int dladdr(const void *, void *); char room[99]; return dladdr(p, room); } //= open
