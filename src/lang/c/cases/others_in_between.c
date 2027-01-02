// While this one waits for another thread, that one may write to whatever it can get to. Not only locks do that: also a pipe, a socket, or `poll`
#include <poll.h>
#include <pthread.h>
#include <stdio.h>
#include <sys/socket.h>
#include <unistd.h>
int *kept, to[2], from[2];
static void *other(void *none) { char c; (void)!read(to[0], &c, 1); *kept = 5; (void)!write(from[1], &c, 1); return none; }
// holds: gives 1
int by_pipe(void) { static int room; int *r = &room; char c = 1; *r = 1; kept = r; (void)!write(to[1], &c, 1); (void)!read(from[0], &c, 1); return *kept; } //= unsure
// holds: gives 1
int by_room(void) { static int room; char c = 1; room = 1; kept = &room; (void)!write(to[1], &c, 1); (void)!read(from[0], &c, 1); return room; } //= unsure
// holds: gives 1
int by_socket(int s) { static int room; char c = 1; room = 1; kept = &room; send(s, &c, 1, 0); recv(s, &c, 1, 0); return room; } //= unsure
// holds: gives 1
int by_poll(int s) { static int room; struct pollfd p = {s, POLLIN, 0}; char c = 1; room = 1; kept = &room; (void)!write(to[1], &c, 1); poll(&p, 1, -1); return room; } //= unsure
// holds: gives 1
int by_stream(FILE *s) { static int room; room = 1; kept = &room; fputc(1, s); fflush(s); fgetc(s); return room; } //= unsure
// Nobody else can get there
// holds: gives 1
int own(int s) { int room = 1; char c = 1; (void)!write(s, &c, 1); (void)!read(s, &c, 1); return room; } //= ok
// Another thread may be in this very function. Here that changes nothing, but the core doesn't look at who else writes there, just as with a lock
// holds: gives 1
int own_static(int s) { static int room; char c = 1; room = 1; (void)!read(s, &c, 1); return room; } //= unsure
int start(void) { pthread_t one; return pipe(to) || pipe(from) || pthread_create(&one, 0, other, 0); }
// A function that others can get to is no better off
typedef void (*fn)(void);
static void quiet(void) {}
fn *handed;
// holds: uses open
void runs_later(int s) { fn f = quiet; char c; handed = &f; (void)!read(s, &c, 1); f(); } //= open
// holds: uses keyboard
void runs_after_scan(void) { fn f = quiet; int n; handed = &f; if (scanf("%d", &n) == 1) f(); } //= open
// holds: gives 1
int by_scan(void) { static int room; int n; room = 1; kept = &room; if (scanf("%d", &n) != 1) return 1; return room; } //= unsure
// holds: gives 1
int by_text(const char *s) { static int room; int n; room = 1; kept = &room; if (sscanf(s, "%d", &n) != 1) return 1; return room; } //= ok
// holds: uses open
void runs_before(int s) { fn f = quiet; char c; (void)!read(s, &c, 1); f(); } //= kept
