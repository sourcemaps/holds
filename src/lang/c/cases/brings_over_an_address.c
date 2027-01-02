// `const struct iovec *`: nobody writes to that itself, but to where its addresses lead. Who isn't known here, writes there
#define _GNU_SOURCE
#include <aio.h>
#include <fcntl.h>
#include <spawn.h>
#include <stdio.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <unistd.h>
typedef void (*fn)(void);
static void quiet(void) {}

// holds: uses open
void by_vmsplice(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; vmsplice(fd, &v, 1, 0); f(); } //= open
// holds: uses open
void by_readv(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; readv(fd, &v, 1); f(); } //= open
// holds: uses open
void by_preadv2(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; preadv2(fd, &v, 1, 0, 0); f(); } //= open
// holds: uses programs
void by_another_program(pid_t of, struct iovec there) { fn f = quiet; struct iovec v = {&f, sizeof f}; process_vm_readv(of, &v, 1, &there, 1, 0); f(); } //= open
// Who reads on its own writes until somebody has waited for it
// holds: uses waits, open
void by_waiting(struct aiocb *a) { fn f = quiet; a->aio_buf = &f; a->aio_nbytes = sizeof f; const struct aiocb *all[] = {a}; if (aio_read(a)) return; aio_suspend(all, 1, 0); f(); } //= open

// These only read what's there
// holds: uses open
void writes(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; writev(fd, &v, 1); f(); } //= kept
// holds: uses open
void writes_there(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; pwritev2(fd, &v, 1, 0, 0); f(); } //= kept
// holds: uses network
void sends(int fd) { fn f = quiet; struct iovec v = {&f, sizeof f}; struct msghdr m = {.msg_iov = &v, .msg_iovlen = 1}; sendmsg(fd, &m, 0); f(); } //= open
// holds: uses programs, files
void runs(void) { struct { fn f; char *all[2]; } one = {quiet, {"a", 0}}; execv("/bin/true", one.all); one.f(); } //= kept
// holds: uses programs, files
int spawns(void) { struct { fn f; char *all[2]; } one = {quiet, {"a", 0}}; pid_t id; posix_spawn(&id, "/bin/true", 0, 0, one.all, one.all); one.f(); return 0; } //= kept
