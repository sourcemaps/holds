#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

// holds: uses nothing
// holds: gives 0..=15
size_t fmt_int_ok(int x) {
    char b[16];
    snprintf(b, sizeof b, "%d", x);
    return strlen(b);
}

// holds: gives 1..=1
int fmt_short_buf_bug(int x) {
    char b[4];
    snprintf(b, 16, "%d", x);
    return 1;
}

// holds: uses nothing
// holds: gives 3..=3
size_t copy_str_ok(void) {
    char b[4];
    size_t n = strlcpy(b, "abc", sizeof b);
    return b[3] == 0 ? n : 0;
}

// holds: gives 1..=1
int copy_overlap_bug(void) {
    char b[8] = "abcdef";
    strcpy(b, b + 1);
    return 1;
}

// holds: uses open
// holds: gives 0..=63
int read_chunk_ok(int fd) {
    char b[64];
    ssize_t n = read(fd, b, sizeof b - 1);
    if (n < 0) return 0;
    b[n] = 0;
    return (int)n;
}

// holds: uses nothing
int read_chunk_broken(int fd) {
    char b[16];
    return read(fd, b, sizeof b) > 0;
}

// holds: uses nothing
// holds: gives 0..=42
int heap_box_ok(void) {
    int *p = malloc(sizeof *p);
    if (!p) return 0;
    *p = 42;
    int r = *p;
    free(p);
    return r;
}

// holds: gives 42..=42
int heap_uaf_bug(void) {
    int *p = malloc(sizeof *p);
    if (!p) return 42;
    *p = 42;
    free(p);
    return *p;
}

// holds: uses prints
void log_code_ok(int code) {
    fprintf(stderr, "code=%d\n", code);
}

// holds: uses environment
int debug_env_ok(void) {
    return getenv("DEBUG") != NULL;
}
