// A signal that somebody asks for with `O_ASYNC` runs the handler. Whoever only adds `O_NONBLOCK` to what was there asks for none
#define _GNU_SOURCE
#include <fcntl.h>
#include <signal.h>
#include <sys/socket.h>
#include <unistd.h>
static void handler(int s) { (void)!write(1, "called\n", 7); }
void setup(void) { signal(SIGIO, handler); }
// holds: uses open
int blocks(int fd) { int flags = fcntl(fd, F_GETFL, 0); if (flags < 0) return -1; return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= kept
// holds: uses open
int blocks_no_more(int fd) { int flags = fcntl(fd, F_GETFL); flags &= ~O_NONBLOCK; return fcntl(fd, F_SETFL, flags); } //= kept
// holds: uses open
int either(int fd, int yes) { int flags = fcntl(fd, F_GETFL); if (yes) flags |= O_NONBLOCK; else flags &= ~O_NONBLOCK; return fcntl(fd, F_SETFL, flags); } //= kept
// holds: uses open
int at_once(int fd) { return fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK); } //= kept
// holds: uses network, open
int a_new_one(void) { int fd = socket(AF_INET, SOCK_STREAM, 0); int flags = fcntl(fd, F_GETFL, 0); return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= kept
// holds: uses open
int asks(int fd) { int flags = fcntl(fd, F_GETFL, 0); return fcntl(fd, F_SETFL, flags | O_ASYNC); } //= open
// holds: uses open
int of_another(int fd, int other) { int flags = fcntl(other, F_GETFL, 0); return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= open
// holds: uses open
int handed(int fd, int flags) { return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= open
// holds: uses open
int turned(int fd) { int flags = fcntl(fd, F_GETFL, 0); return fcntl(fd, F_SETFL, flags ^ O_ASYNC); } //= open
// holds: uses open
int changed(int fd, int other) { int flags = fcntl(fd, F_GETFL, 0); fd = other; return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= open
static void others(int *flags) { *flags |= O_ASYNC; }
// holds: uses open
int by_others(int fd) { int flags = fcntl(fd, F_GETFL, 0); others(&flags); return fcntl(fd, F_SETFL, flags | O_NONBLOCK); } //= open
