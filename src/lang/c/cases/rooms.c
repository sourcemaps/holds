// Whoever says how much room there is, or how much there is to look at, has to be right
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <grp.h>
#include <netdb.h>
#include <poll.h>
#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <sys/xattr.h>
#include <time.h>
#include <unistd.h>

// holds: gives 1..=1
int address(const struct in_addr *a) { char b[8]; inet_ntop(AF_INET, a, b, 16); return 1; } //= mistake
// holds: gives 1..=1
int address_fits(const struct in_addr *a) { char b[16]; inet_ntop(AF_INET, a, b, sizeof b); return 1; } //= ok
// holds: gives 1..=1
int long_address(const char *s) { struct in_addr a; inet_pton(AF_INET6, s, &a); return 1; } //= mistake
// holds: gives 0..=1
int long_address_fits(const char *s) { struct in6_addr a; return inet_pton(AF_INET6, s, &a); } //= ok
// holds: gives 1..=1
int error(int x) { char b[8]; strerror_r(x, b, 80); return 1; } //= mistake
// holds: gives 1..=1
int name(void) { char b[8]; getlogin_r(b, 32); return 1; } //= mistake
// holds: gives 1..=1
int date(const struct tm *t) { char b[25]; asctime_r(t, b); return 1; } //= mistake
// holds: gives 1..=1
int date_fits(const struct tm *t) { char b[26]; asctime_r(t, b); return 1; } //= ok
// holds: gives 1..=1
int path(const char *path) { char b[256]; realpath(path, b); return 1; } //= mistake
// holds: gives 0..=1
int new_path(const char *path) { return realpath(path, NULL) != NULL; } //= ok
// holds: gives 1..=1
int attribute(const char *path) { char b[8]; getxattr(path, "user.a", b, 9); return 1; } //= mistake
// holds: gives 1..=1
int user(void) { char b[8]; struct passwd one, *found; getpwuid_r(0, &one, b, 800, &found); return 1; } //= mistake
// holds: gives 1..=1
int port(const struct sockaddr *a) { char host[64], port[4]; getnameinfo(a, sizeof *a, host, sizeof host, port, 32, 0); return 1; } //= mistake
// holds: gives 1..=1
int only_the_port(const struct sockaddr *a) { char port[4]; getnameinfo(a, sizeof *a, 0, 0, port, sizeof port, 0); return 1; } //= ok
// holds: gives 1..=1
int other_side(int s) { struct sockaddr_in a; socklen_t n = 128; accept(s, (struct sockaddr *)&a, &n); return 1; } //= mistake
// holds: gives 1..=1
int other_side_fits(int s) { struct sockaddr_storage a; socklen_t n = sizeof a; accept(s, (struct sockaddr *)&a, &n); return 1; } //= ok
// holds: gives 1..=1
int nobody_asked(int s) { accept(s, 0, 0); return 1; } //= ok
// holds: gives 1..=1
int option(int s) { char on[2]; socklen_t n = 4; getsockopt(s, SOL_SOCKET, SO_REUSEADDR, on, &n); return 1; } //= mistake
// holds: gives 1..=1
int groups(void) { gid_t all[4]; getgroups(8, all); return 1; } //= mistake
// holds: gives 1..=1
int groups_fit(void) { gid_t all[8]; getgroups(8, all); return 1; } //= ok
// holds: gives 1..=1
int events(int e) { struct epoll_event all[4]; epoll_wait(e, all, 5, -1); return 1; } //= mistake
// holds: gives 1..=1
int files(void) { struct pollfd all[1] = {{0, POLLIN, 0}}; poll(all, 2, 0); return 1; } //= mistake
// holds: gives 1..=1
int files_fit(void) { struct pollfd all[1] = {{0, POLLIN, 0}}; poll(all, 1, 0); return 1; } //= ok
// holds: gives 1..=1
int loads(void) { double all[2]; getloadavg(all, 3); return 1; } //= mistake
// holds: gives 1..=1
int one_end(void) { int one; pipe(&one); return 1; } //= mistake
static int less(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
// holds: gives 1..=1
int counted_in_bytes(void) { int all[3] = {3, 1, 2}; qsort(all, sizeof all, sizeof *all, less); return 1; } //= mistake
// holds: gives 1..=1
int sorted(void) { int all[3] = {3, 1, 2}; qsort(all, 3, sizeof *all, less); return 1; } //= ok
// holds: gives 1..=1
int searched_too_far(void) { int all[3] = {1, 2, 3}, one = 2; bsearch(&one, all, 4, sizeof *all, less); return 1; } //= mistake

// Reading too much is as wrong
// holds: gives 1..=1
int told_too_much(void) { char b[4] = "abc"; write(1, b, 8); return 1; } //= mistake
// holds: gives 1..=1
int told_a_text(void) { write(1, "abc\n", 4); return 1; } //= ok
// holds: gives 1..=1
int kept_too_much(FILE *f) { int all[4] = {0}; fwrite(all, sizeof *all, sizeof all, f); return 1; } //= mistake
// holds: gives 1..=1
int nothing_is_nowhere(void) { char b[1]; write(1, b + 1, 0); return 1; } //= ok
// holds: gives 1..=1
int memrchr_too_far(void) { char b[4] = "abc"; return memrchr(b, 'z', 100) == 0 || 1; } //= mistake
// holds: gives 1..=1
int memmem_haystack_too_far(void) { char b[4] = "abc"; return memmem(b, 100, "z", 1) == 0 || 1; } //= mistake
// holds: gives 1..=1
int memmem_needle_too_far(void) { char b[4] = "abc"; return memmem("abcdef", 6, b, 100) == 0 || 1; } //= mistake
// holds: gives 1..=1
int memmem_fits(void) { char a[4] = "abc", b[2] = "b"; return memmem(a, 3, b, 1) != 0 || 1; } //= ok
// Nobody could ever be sure about an address that somebody else gives, so it's taken as right
// holds: gives 0..=1
int save(const char *path, const char *all, size_t n) { FILE *f = fopen(path, "w"); if (!f) return 0; size_t got = fwrite(all, 1, n, f); fclose(f); return got == n; } //= ok
