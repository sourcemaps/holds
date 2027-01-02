#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>

static int g = 0, to_w[2], full_p[2];

static void *w_fifo(void *p) {
    char c; (void)!read(to_w[0], &c, 1);
    g = 1;
    int fd = open((const char *)p, O_WRONLY);
    if (fd >= 0) close(fd);
    return 0;
}

static void *w_pipe(void *p) {
    (void)p; char c; (void)!read(to_w[0], &c, 1);
    g = 1;
    char drain[65536]; (void)!read(full_p[0], drain, sizeof drain);
    return 0;
}

// Two threads that talk over pipes, from the fourth review. Run for real, each of these gives 1
// holds: gives 0..=0
//= unsure
int sync_open_fifo(const char *path) {
    char c = 1; g = 0;
    (void)!write(to_w[1], &c, 1);
    int fd = open(path, O_RDONLY);
    int r = g;
    if (fd >= 0) close(fd);
    return r;
}

// holds: gives 0..=0
//= unsure
int sync_fopen_fifo(const char *path) {
    char c = 1; g = 0;
    (void)!write(to_w[1], &c, 1);
    FILE *fp = fopen(path, "r");
    int r = g;
    if (fp) fclose(fp);
    return r;
}

// holds: gives 0..=0
//= unsure
int sync_write_pipe(void) {
    char c = 1; static const char big[131072] = {0}; g = 0;
    (void)!write(to_w[1], &c, 1);
    (void)!write(full_p[1], big, sizeof big);
    return g;
}

void start(const char *p) {
    pthread_t t; pipe(to_w); pipe(full_p);
    pthread_create(&t, 0, w_fifo, (void *)p);
    pthread_create(&t, 0, w_pipe, 0);
}
