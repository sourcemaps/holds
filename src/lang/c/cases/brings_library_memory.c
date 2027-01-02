#define _GNU_SOURCE
#include <dirent.h>
#include <fcntl.h>
#include <netdb.h>
#include <pwd.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>
#include <poll.h>
typedef void (*fn)(void);
void quiet(void) {}
#define ALL clock, environment, folder, user, files, network, open, keyboard
// holds: uses files, user, open
void by_user(void) { fn f = quiet; struct passwd *p = getpwnam("x"); if (p) { memcpy(&f, p->pw_name, 8); f(); } } //= open
// holds: uses files, user, open
void by_field(void) { struct passwd *p = getpwnam("x"); if (p) (*(fn *)p->pw_gecos)(); } //= open
// holds: uses environment
void by_env(void) { char *p = getenv("A"); if (p) (*(fn *)p)(); } //= open
// holds: uses files, open
void by_folder(DIR *d) { fn f = quiet; struct dirent *e = readdir(d); if (e) { memcpy(&f, e->d_name, 8); f(); } } //= open
// holds: uses files, open, keyboard
void by_buffer(FILE *g) { fn f = quiet; getc(g); memcpy(&f, g->_IO_read_base, 8); f(); } //= open
// holds: uses files, open
void by_own_buffer(void) { fn f = quiet; FILE *g = fopen("x", "r"); if (!g) return; getc(g); memcpy(&f, g->_IO_read_base, 8); f(); } //= open
// holds: uses clock, environment, files
void by_time(void) { fn f = quiet; time_t t = time(0); struct tm *m = localtime(&t); memcpy(&f, m, 8); f(); } //= open
// holds: uses clock, environment, files
void by_text(void) { fn f = quiet; time_t t = time(0); memcpy(&f, ctime(&t), 8); f(); } //= open
// holds: uses files, open
void by_map(int d) { fn *p = mmap(0, 8, PROT_READ, MAP_PRIVATE, d, 0); if (p != MAP_FAILED) (*p)(); } //= open
static void fill(long to, int d) { syscall(SYS_read, d, to, 8); }
// holds: uses files, open
void by_number(int d) { fn f = quiet; fill((long)&f, d); f(); } //= open
static void fill_by_word(uintptr_t to, int d) { read(d, (void *)to, 8); }
// holds: uses files, open
void by_word(int d) { fn f = quiet; fill_by_word((uintptr_t)&f, d); f(); } //= open
struct note { uintptr_t to; };
static void fill_by_struct(struct note *n, int d) { ioctl(d, 5, n->to); }
// holds: uses files, open
void by_struct(int d) { fn f = quiet; struct note n = {(uintptr_t)&f}; fill_by_struct(&n, d); f(); } //= open
// holds: uses files, open
void by_poll(void) { struct { struct pollfd p; } a = {{0, 1, 0}}; fn f = quiet; poll(&a.p, 1, 0); f(); } //= kept
// holds: uses files, open, network
void by_name(void) { struct addrinfo *a; fn f = quiet; if (getaddrinfo("x", 0, 0, &a)) return; memcpy(&f, a->ai_canonname, 8); f(); } //= open
static char *line; static size_t room;
// holds: uses files, open, keyboard
void by_line(FILE *g) { if (getline(&line, &room, g) > 8) (*(fn *)line)(); } //= open
// holds: uses files, open
void by_line_of_own(FILE *g) { char *line = 0; size_t n = 0; fn f = quiet; if (getline(&line, &n, g) > 8) { memcpy(&f, line, 8); f(); } } //= open
