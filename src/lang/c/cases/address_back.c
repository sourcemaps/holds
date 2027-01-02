// What the library hands back can be an address that it got itself, or bytes of one: from the kernel, from a thread, out of a room that it has made. So nobody knows what somebody writes there afterwards.
#define _GNU_SOURCE
#include <argz.h>
#include <dirent.h>
#include <locale.h>
#include <netdb.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
#include <wordexp.h>
typedef void (*fn)(void);
static void quiet(void) {}
static void loud(void) { puts("loud"); }
struct slot { char name[8]; fn f; };
// holds: uses files, waits, clock
void by_pwait(int ep, int fd) { struct slot s = {"x", quiet}; struct epoll_event e = {.events = EPOLLIN, .data.ptr = &s}, got = {0}; epoll_ctl(ep, EPOLL_CTL_ADD, fd, &e); if (epoll_pwait(ep, &got, 1, 0, 0) == 1) ((struct slot *)got.data.ptr)->f = loud; s.f(); } //= open
// holds: uses files, waits, clock
void by_pwait2(int ep, int fd) { struct slot s = {"x", quiet}; struct timespec t = {0}; struct epoll_event e = {.events = EPOLLIN, .data.ptr = &s}, got = {0}; epoll_ctl(ep, EPOLL_CTL_ADD, fd, &e); if (epoll_pwait2(ep, &got, 1, &t, 0) == 1) ((struct slot *)got.data.ptr)->f = loud; s.f(); } //= open
static struct slot still = {"x", quiet}, other = {"x", quiet};
static void *gives(void *p) { return &still; }
static void *gives_other(void *p) { return &other; }
// holds: uses threads, waits, clock
void by_timed_join(void) { struct timespec t; clock_gettime(CLOCK_REALTIME, &t); t.tv_sec += 5; pthread_t one; void *got = 0; pthread_create(&one, 0, gives, 0); if (pthread_timedjoin_np(one, &got, &t) == 0) ((struct slot *)got)->f = loud; still.f(); } //= open
// holds: uses threads, waits, clock
void by_clock_join(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); t.tv_sec += 5; pthread_t one; void *got = 0; pthread_create(&one, 0, gives_other, 0); if (pthread_clockjoin_np(one, &got, CLOCK_MONOTONIC, &t) == 0) ((struct slot *)got)->f = loud; other.f(); } //= open
// holds: uses programs, process, waits, clock, threads
void by_timer(void) { struct slot s = {"x", quiet}; sigset_t set; sigemptyset(&set); sigaddset(&set, SIGUSR1); sigprocmask(SIG_BLOCK, &set, 0); struct sigevent e = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1, .sigev_value.sival_ptr = &s}; timer_t t; struct itimerspec in = {.it_value.tv_nsec = 1000}; if (timer_create(CLOCK_MONOTONIC, &e, &t)) return; timer_settime(t, 0, &in, 0); siginfo_t i; if (sigwaitinfo(&set, &i) > 0) ((struct slot *)i.si_value.sival_ptr)->f = loud; s.f(); } //= open
// holds: uses programs, process, waits, clock, threads
void by_default_timer(void) { timer_t t; if (timer_create(CLOCK_MONOTONIC, 0, &t)) return; fn f = quiet; *(timer_t *)&f = t; f(); } //= open
// holds: uses nothing
void by_zone(locale_t l) { struct slot s = {"x", quiet}; struct tm t = {.tm_zone = (char *)&s}; strptime_l("5", "%d", &t, l); ((struct slot *)t.tm_zone)->f = loud; s.f(); } //= open
// holds: uses nothing
void by_argz_bytes(void) { char *all = 0; size_t n = 0; fn f = loud; if (argz_append(&all, &n, (char *)&f, sizeof f)) return; fn g; memcpy(&g, all, sizeof g); g(); } //= open
// holds: uses nothing
void by_argz_moves(void) { char *all = 0; size_t n = 0; fn f = quiet; argz_append(&all, &n, (char *)&f, sizeof f); argz_add(&all, &n, "abc"); fn g = quiet; if (all) memcpy(&g, all + 9, 3); g(); } //= open
// holds: uses files, user, environment, waits, clock, network
void by_address(void) { struct addrinfo *all = 0, hint = {.ai_flags = AI_CANONNAME | AI_NUMERICHOST}; if (getaddrinfo("127.0.0.1", 0, &hint, &all)) return; fn f = quiet; memcpy(&f, all->ai_canonname, 3); f(); } //= open
static int all_of(const struct dirent *one) { return 1; }
// holds: uses files
void by_scandir(void) { struct dirent **all = 0; int n = scandir("/", &all, all_of, alphasort); if (n < 1) return; fn f = quiet; memcpy(&f, all[0]->d_name, 1); f(); } //= open
// holds: uses files
void by_scandirat(void) { struct dirent **all = 0; int n = scandirat(-100, "/", &all, 0, 0); if (n < 1) return; fn f = quiet; memcpy(&f, all[0]->d_name, 1); f(); } //= open
// holds: uses files
void by_scandir64(void) { struct dirent64 **all = 0; int n = scandir64("/", &all, 0, 0); if (n < 1) return; fn f = quiet; memcpy(&f, all[0]->d_name, 1); f(); } //= open
// holds: uses files
void by_scandirat64(void) { struct dirent64 **all = 0; int n = scandirat64(-100, "/", &all, 0, 0); if (n < 1) return; fn f = quiet; memcpy(&f, all[0]->d_name, 1); f(); } //= open
// holds: uses network
void by_sendmmsg(int fd) { union { struct mmsghdr m[1]; struct { char skip[__builtin_offsetof(struct mmsghdr, msg_len)]; fn f; } s; } u; memset(&u, 0, sizeof u); u.s.f = quiet; sendmmsg(fd, u.m, 1, 0); u.s.f(); } //= open
// holds: uses environment, files, programs, user, waits
void by_wordfree(void) { union { wordexp_t w; struct { char skip[__builtin_offsetof(wordexp_t, we_wordv)]; fn f; } s; } u; if (wordexp("a", &u.w, 0)) return; wordfree(&u.w); if (u.s.f) u.s.f(); } //= open
