// Everyday code. All of this is right, and it has to stay decided.
#include <ctype.h>
#include <errno.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <arpa/inet.h>
#include <time.h>
#include <unistd.h>

#define SIZE 64
typedef uint8_t u8;
typedef enum { RED, GREEN, BLUE } color;
static int count;
static bool ready;
static char last_error[SIZE];

int days(int month /* holds: 1..=12 */) { return month == 2 ? 28 : 31; }

// holds: gives 0..=1
int is_ready(void) { return ready; } //= ok

// holds: gives 0..=100
int percent(int x) { return x < 0 ? 0 : x > 100 ? 100 : x; } //= ok

// holds: gives 1..=100
int read_number(const char *text) { //= ok
    int x;
    if (sscanf(text, "%d", &x) != 1) return 1;
    return percent(x) + (percent(x) == 0);
}

// holds: gives 0..=1
int read_pair(const char *line) { //= ok
    int a = 0, b = 0;
    if (sscanf(line, "%d,%d", &a, &b) == 2) printf("%d %d\n", a, b);
    return a > b;
}

// holds: gives 0..=1
int read_word(const char *line) { //= ok
    char word[10];
    int n = 0;
    if (sscanf(line, "%9s %d", word, &n) != 2) return 0;
    return word[0] == 'a';
}

// holds: gives 0..=1
int log_name(const char *name, int level) { //= ok
    char line[SIZE];
    snprintf(line, sizeof line, "[%d] %s", level, name);
    puts(line);
    return level > 0;
}

// holds: gives 0..=1
int fails(const char *why) { //= ok
    snprintf(last_error, sizeof last_error, "failed: %s", why);
    return 1;
}

// holds: gives -1..=1
int sign_of_text(const char *a, const char *b) { int c = strcmp(a, b); return c < 0 ? -1 : c > 0; } //= ok

// holds: gives 0..=1
int same_text(const char *a, const char *b) { return strcmp(a, b) == 0; } //= ok

// holds: gives 0..=2
int parse_color(const char *s) { //= ok
    if (strcmp(s, "red") == 0) return RED;
    if (strcmp(s, "green") == 0) return GREEN;
    return BLUE;
}

// holds: gives 0..=9
int digit(char c) { return isdigit((unsigned char)c) ? c - '0' : 0; } //= ok

// holds: gives 0..=15
int hex(char c) { //= ok
    if (c >= '0' && c <= '9') return c - '0';
    c = tolower((unsigned char)c);
    return c >= 'a' && c <= 'f' ? c - 'a' + 10 : 0;
}

// holds: gives 1..=12
int month_now(void) { //= unsure
    time_t now = time(NULL);
    struct tm *tm = localtime(&now);
    if (!tm || tm->tm_mon < 0 || tm->tm_mon > 11) return 1;
    return tm->tm_mon + 1;
}

int days_now(void) { return days(month_now()); } //= unsure

// holds: gives 0..=1
int read_some(int fd) { //= ok
    char buf[SIZE];
    ssize_t n = read(fd, buf, sizeof buf - 1);
    if (n <= 0) return 0;
    buf[n] = 0;
    return buf[0] == 'x';
}

// holds: gives 0..=63
int read_length(int fd) { //= ok
    char buf[SIZE];
    ssize_t n = read(fd, buf, sizeof buf - 1);
    return n < 0 ? 0 : (int)n;
}

// holds: gives 0..=1
int read_line(FILE *f) { //= unsure
    char line[128];
    if (!fgets(line, sizeof line, f)) return 0;
    line[strcspn(line, "\n")] = 0;
    return line[0] == '#';
}

// holds: gives 0..=1
int copy_name(const char *from) { //= unsure
    char name[16];
    strncpy(name, from, sizeof name - 1);
    name[sizeof name - 1] = 0;
    return name[0] == 'a';
}

// holds: gives 0..=1
int duplicate(const char *s) { //= unsure
    char *copy = strdup(s);
    if (!copy) return 0;
    int yes = copy[0] == 'a';
    free(copy);
    return yes;
}

// holds: gives 0..=255
int first_byte(void) { //= ok
    u8 *p = malloc(16);
    if (!p) return 0;
    memset(p, 7, 16);
    int x = p[3];
    free(p);
    return x;
}

// holds: gives 6..=6
int sum_of_list(void) { //= ok
    int a[] = {1, 2, 3}, sum = 0;
    for (size_t i = 0; i < sizeof a / sizeof *a; i++) sum += a[i];
    return sum;
}

// holds: gives 1..=1
int counts(void) { count = 0; count++; printf("%d\n", count); return 1; } //= ok

// holds: gives 0..=1
int opens(const char *path) { //= ok
    FILE *f = fopen(path, "r");
    if (!f) {
        fprintf(stderr, "%s: %s\n", path, strerror(errno));
        return 0;
    }
    fclose(f);
    return 1;
}

// holds: gives 0..=1
int shows_address(const struct sockaddr_in *at) { //= ok
    char text[INET_ADDRSTRLEN];
    return inet_ntop(AF_INET, &at->sin_addr, text, sizeof text) != NULL;
}

// holds: gives 1..=65535
int port_of(const char *text) { //= unsure
    char *end;
    long port = strtol(text, &end, 10);
    return *end || port < 1 || port > 65535 ? 80 : (int)port;
}

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
// holds: gives 0..=1
int locked(void) { //= ok
    pthread_mutex_lock(&lock);
    int now = count > 0;
    pthread_mutex_unlock(&lock);
    return now;
}

struct point { int x, y; };
// holds: gives 7..=7
int adds(void) { struct point a = {3, 4}; struct point b = a; return b.x + b.y; } //= ok

// holds: gives 0..=2
int cycle(color c) { switch (c) { case RED: return GREEN; case GREEN: return BLUE; default: return RED; } } //= ok

// holds: gives 1..=31
int from_env(void) { //= ok ok
    const char *text = getenv("MONTH");
    int month = text ? atoi(text) : 1;
    if (month < 1 || month > 12) month = 1;
    return days(month);
}

// holds: gives 0..=1
int two_numbers(char *out, size_t room, int a, int b) { //= unsure
    int n = snprintf(out, room, "%d-%d", a, b);
    return n > 0 && (size_t)n < room;
}

// holds: gives 0..=59
int seconds(void) { //= ok
    struct tm t = {0};
    time_t now = time(0);
    gmtime_r(&now, &t);
    return t.tm_sec >= 0 && t.tm_sec < 60 ? t.tm_sec : 59;
}

// holds: gives 0..=1
int sends(int fd, const char *text) { //= ok
    size_t left = strlen(text);
    while (left > 0) {
        ssize_t n = write(fd, text, left);
        if (n <= 0) return 0;
        text += n;
        left -= n;
    }
    return 1;
}

static int by_size(const void *a, const void *b) { int x = *(const int *)a, y = *(const int *)b; return (x > y) - (x < y); }
// holds: gives 0..=1
int sorts(void) { //= ok
    int a[4] = {4, 2, 3, 1};
    qsort(a, 4, sizeof *a, by_size);
    return a[0] == 1;
}

// holds: gives 8..=8
int text_length(void) { char s[] = "holds it"; return (int)strlen(s); } //= ok

// holds: gives 0..=11
int print_number(int x) { //= ok
    char b[12];
    int n = sprintf(b, "%d", x);
    fputs(b, stdout);
    return n;
}

// holds: gives 0..=1
int joins(const char *a) { //= unsure
    char path[SIZE] = "/tmp/";
    strncat(path, a, sizeof path - strlen(path) - 1);
    return access(path, R_OK) == 0;
}

// holds: gives 1..=1
int hostname(void) { //= ok
    char host[SIZE + 1];
    if (gethostname(host, SIZE)) return 1;
    host[SIZE] = 0;
    printf("%s\n", host);
    return 1;
}

// holds: gives 0..=1
int variable(int n) { //= ok
    if (n < 1 || n > 100) return 0;
    int a[n];
    for (int i = 0; i < n; i++) a[i] = i;
    return a[n - 1] >= 0;
}
