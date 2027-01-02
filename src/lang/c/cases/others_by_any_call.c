// The project starts threads, and they talk over pipes, files and locks. Whoever gets to the system may let the other one go on there, or wait for it, and sees what it has done until then
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>
static int shared, to_it[2], from_it[2];
static const int fixed = 3;
static void *other(void *path) {
    char all[65536];
    (void)!read(to_it[0], all, 1);
    shared = 1;
    int file = open(path, O_WRONLY);
    if (file >= 0) close(file);
    (void)!read(from_it[0], all, sizeof all);
    return 0;
}
void start(char *path) {
    pthread_t one;
    (void)!pipe(to_it), (void)!pipe(from_it);
    pthread_create(&one, 0, other, path);
}
// holds: gives 0..=0
int by_open(const char *path) { shared = 0; int file = open(path, O_RDONLY); int now = shared; if (file >= 0) close(file); return now; } //= unsure
// holds: gives 0..=0
int by_fopen(const char *path) { shared = 0; FILE *file = fopen(path, "r"); int now = shared; if (file) fclose(file); return now; } //= unsure
// holds: gives 0..=0
int by_write(void) { static const char much[131072]; shared = 0; (void)!write(from_it[1], much, sizeof much); return shared; } //= unsure
// holds: gives 0..=0
int by_read(void) { char one; shared = 0; (void)!read(from_it[0], &one, 1); return shared; } //= unsure
// holds: gives 0..=0
int by_send(int to) { shared = 0; send(to, "a", 1, 0); return shared; } //= unsure
// holds: gives 0..=0
int by_flock(int file) { shared = 0; flock(file, LOCK_EX); return shared; } //= unsure
// holds: gives 0..=0
int by_close(int file) { shared = 0; close(file); return shared; } //= unsure
// holds: gives 0..=0
int by_fclose(FILE *to) { shared = 0; fclose(to); return shared; } //= unsure
// holds: gives 0..=0
int by_fflush(FILE *to) { shared = 0; fflush(to); return shared; } //= unsure
// holds: gives 0..=0
int by_fputs(FILE *to) { shared = 0; fputs("a", to); return shared; } //= unsure
// holds: gives 0..=0
int by_printf(void) { shared = 0; printf("a\n"); return shared; } //= unsure
// holds: gives 0..=0
int by_system(void) { shared = 0; (void)!system("true"); return shared; } //= unsure
// holds: gives 0..=0
int by_waitpid(int who) { shared = 0; waitpid(who, 0, 0); return shared; } //= unsure
// holds: gives 0..=0
int by_kill(int who) { shared = 0; kill(who, 0); return shared; } //= unsure
// holds: gives 0..=0
int by_access(const char *path) { shared = 0; (void)!access(path, R_OK); return shared; } //= unsure
// holds: gives 0..=0
int by_address(int to) { int (*done)(int) = close; shared = 0; done(to); return shared; } //= unsure
// holds: gives 0..=0
int by_spin(pthread_spinlock_t *lock) { shared = 0; pthread_spin_lock(lock); return shared; } //= unsure
// Some that fill a room of their own
// holds: gives 0..=0
int by_readlink(void) { char to[9]; shared = 0; (void)!readlink("/proc/self/exe", to, sizeof to); return shared; } //= unsure
// holds: gives 0..=0
int by_getcwd(void) { char to[9]; shared = 0; (void)!getcwd(to, sizeof to); return shared; } //= unsure
// holds: gives 0..=0
int by_getsockname(int of) { struct sockaddr_storage to; socklen_t size = sizeof to; shared = 0; getsockname(of, (struct sockaddr *)&to, &size); return shared; } //= unsure
// holds: gives 0..=0
int by_getrandom(void) { char to[9]; shared = 0; (void)!getrandom(to, sizeof to, 0); return shared; } //= unsure
// holds: gives 0..=0
int by_gethostname(void) { char to[9]; shared = 0; gethostname(to, sizeof to); return shared; } //= unsure
// holds: gives 0..=0
int by_mkstemp(void) { char name[] = "/tmp/XXXXXX"; shared = 0; int file = mkstemp(name); int now = shared; if (file >= 0) close(file); return now; } //= unsure
static int kept_there(const char *path) { int own = 0; int *at = &own; FILE *file = fopen(path, "r"); if (file) fclose(file); return *at; }
// Nobody else gets to these, or nobody waits in between
// holds: gives 0..=0
int own_one(const char *path) { return kept_there(path); } //= ok
// holds: gives 0..=0
int own_by_write(void) { int own = 0; (void)!write(to_it[1], &own, 1); return own; } //= ok
// holds: gives 3..=3
int never_changes(void) { close(0); return fixed; } //= ok
// holds: gives 0..=0
int asks_nobody(void) { char all[4] = "abc"; shared = 0; size_t many = strlen(all); all[0] = 'x'; return many ? shared : 0; } //= ok
// holds: gives 0..=0
int makes_room(void) { shared = 0; free(malloc(5)); return shared; } //= ok
// holds: gives 0..=0
int looks_first(const char *path) { shared = 0; int now = shared; (void)!access(path, R_OK); return now; } //= ok
// holds: gives 1..=1
int writes_later(const char *path) { (void)!access(path, R_OK); shared = 1; return shared; } //= ok
