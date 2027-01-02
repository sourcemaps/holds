// What some functions of the C library do with memory and numbers, for proofs. Only that counts here: what they need stands in `system.rs`.
// Whoever writes one down here promises three things: it reads all that the real one may read, it needs room for all that it may write, and it can
// give every answer that the standard allows, not only the one of this machine. Where that would be too much, `nobody_knows` makes a proof stop.
// `ANY` can be everything, another one each time.
#include <stdarg.h>
typedef unsigned long size_t;
typedef long ssize_t;
extern void *stdin, *stdout, *stderr;
int getppid(void);
long sysconf(int);
void __holds_nobody_knows(void);
void __holds_too_long(void);
// Whoever may wait for somebody else begins with a call that lets other threads get on. `system.rs` puts it there, and it does nothing if the project
// never starts one: `later.rs`.
#define ANY(type) ((type)(sizeof(type) > 4 ? sysconf(0) : getppid()))

// All of these bytes are there, and they get new values: nobody knows what lies in `__holds_anything`, and it's something else at each look.
char __holds_anything[1l << 60];
static void change(void *to, size_t many) { __builtin_memmove(to, __holds_anything, many); }
// A text that ends somewhere in this room.
static void change_text(char *to, size_t room) {
    size_t end = ANY(size_t);
    change(to, room);
    to[end < room ? end : room - 1] = 0;
}

// Of two that aren't the same, only the side is sure
static int side(int is_less) { int some = ANY(int); return is_less ? some < 0 ? some : -1 : some > 0 ? some : 1; }

size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }
size_t strnlen(const char *s, size_t most) { size_t n = 0; while (n < most && s[n]) n++; return n; }
int strncmp(const char *a, const char *b, size_t most) {
    for (; most; a++, b++, most--) {
        if (*a != *b) return side(*(const unsigned char *)a < *(const unsigned char *)b);
        if (!*a) return 0;
    }
    return 0;
}
int strcmp(const char *a, const char *b) { return strncmp(a, b, -1); }
int __holds_compare(const void *a, const void *b, size_t many);
int memcmp(const void *a, const void *b, size_t many) { int is = __holds_compare(a, b, many); return is ? side(is < 0) : 0; }
int bcmp(const void *a, const void *b, size_t many) { return __holds_compare(a, b, many) ? side(ANY(int)) : 0; }
// Memory primitives, for projects compiled with `-fno-builtin`
void *memcpy(void *to, const void *from, size_t n) { __builtin_memcpy(to, from, n); return to; }
void *mempcpy(void *to, const void *from, size_t n) { __builtin_memcpy(to, from, n); return (char *)to + n; }
void *memmove(void *to, const void *from, size_t n) { __builtin_memmove(to, from, n); return to; }
void *memset(void *to, int c, size_t n) { __builtin_memset(to, c, n); return to; }
void bcopy(const void *from, void *to, size_t n) { __builtin_memmove(to, from, n); }
void bzero(void *to, size_t n) { __builtin_memset(to, 0, n); }
// Nothing may lie over itself there, and `memcpy` says so.
static char *copy(char *to, const char *from, size_t many) {
    if (many && to == from) __holds_nobody_knows();
    __builtin_memcpy(to, from, many);
    return to + many;
}
char *stpcpy(char *to, const char *from) { return copy(to, from, strlen(from) + 1) - 1; }
char *strcpy(char *to, const char *from) { stpcpy(to, from); return to; }
char *stpncpy(char *to, const char *from, size_t many) {
    size_t n = strnlen(from, many), has_end = n < many;
    for (size_t at = n; at < many; at++) to[at] = 0;
    if (strnlen(from, many) != n) __holds_nobody_knows(); // that went over it
    return copy(to, from, n + has_end) - has_end;
}
char *strncpy(char *to, const char *from, size_t many) { stpncpy(to, from, many); return to; }
size_t strlcpy(char *to, const char *from, size_t room) {
    size_t n = strlen(from), many = n < room ? n : room - 1;
    if (room) copy(to, from, many), to[many] = 0;
    return n;
}
size_t strlcat(char *to, const char *from, size_t room) {
    size_t n = strnlen(to, room);
    size_t r = n + strlcpy(to + n, from, room - n);
    if (to == from) __holds_nobody_knows();
    return r;
}
char *strcat(char *to, const char *from) { stpcpy(to + strlen(to), from); return to; }
char *strncat(char *to, const char *from, size_t many) {
    size_t n = strnlen(from, many);
    char *end = to + strlen(to);
    copy(end, from, n + (n < many));
    end[n] = 0;
    if (to == from) __holds_nobody_knows();
    return to;
}
char *strchr(const char *s, int one) { for (; *s != (char)one; s++) if (!*s) return 0; return (char *)s; }
char *strrchr(const char *s, int one) {
    const char *last = 0;
    do if (*s == (char)one) last = s; while (*s++);
    return (char *)last;
}
void *memchr(const void *s, int one, size_t many) {
    for (const unsigned char *at = s; many--; at++) if (*at == (unsigned char)one) return (void *)at;
    return 0;
}
// Somewhere in that text, and nobody knows where. They only stand for the real ones where everybody can see the room (`IN_TEXTS` in `calls.rs`)
static size_t up_to(size_t end) { size_t n = ANY(size_t); return n <= end ? n : end; }
size_t __holds_strcspn(const char *s, const char *not) { strlen(not); return up_to(strlen(s)); }
size_t __holds_strspn(const char *s, const char *only) { strlen(only); return up_to(strlen(s)); }
static char *in_there(const char *s, const char *what) { strlen(what); size_t end = strlen(s); return ANY(int) ? (char *)s + up_to(end) : 0; }
char *__holds_strpbrk(const char *s, const char *one) { return in_there(s, one); }
char *__holds_strstr(const char *s, const char *what) { return in_there(s, what); }
char *__holds_strcasestr(const char *s, const char *what) { return in_there(s, what); }
char *__holds_strchrnul(const char *s, int one) { char *found = strchr(s, one); return found ? found : (char *)s + strlen(s); }
void __holds_looks(const char *from, size_t many, size_t size);
void *__holds_memmem(const void *s, size_t many, const void *what, size_t size) {
    __holds_looks(s, many, 1);
    __holds_looks(what, size, 1);
    return ANY(int) && size <= many ? (char *)s + up_to(many - size) : 0;
}
void *__holds_memrchr(const void *s, int one, size_t many) {
    for (const unsigned char *at = (const unsigned char *)s + many; many--;) if (*--at == (unsigned char)one) return (void *)at;
    return 0;
}
// Where nobody can see the room, `found` can be any address at all. But it leads into this text, and whoever gets it can write there: so it may be `s` itself
char *__holds_within(const char *s, char *found) { return ANY(int) ? found : (char *)s; }
static char *within(const char *s) { return __holds_within(s, (char *)ANY(size_t)); }
// The project has a function with this name itself, and then that one says what it gives
char *__holds_found(const char *s, char *found) { return found; }

// It may never be null, and the compiler counts on that
void __holds_there(const char *p) { if (!p) { char first = p[ANY(size_t)]; } }

// They write a text that others say. The longest one counts, as far as anybody knows it.
int vsprintf(char *to, const char *how, va_list more) {
    size_t least = 0, most = 0;
    for (; *how; how++) {
        if (*how != '%') { least++, most++; continue; }
        how++;
        if (*how == '%' || *how == 'c') least++, most++;
        else if (*how == 'd' || *how == 'i' || *how == 'u' || *how == 'x' || *how == 'o') least++, most += 11;
        else __holds_too_long();
    }
    size_t many = ANY(unsigned);
    many = many <= most - least ? least + many : most;
    change(to, many + 1);
    to[many] = 0;
    return many;
}
int sprintf(char *to, const char *how, ...) { va_list more; return vsprintf(to, how, more); }
int vsnprintf(char *to, size_t room, const char *how, va_list more) {
    int many = ANY(int);
    __holds_there(how);
    if (room) {
        change(to, room);
        to[many >= 0 && many < room ? many : room - 1] = 0;
    }
    return many;
}
int snprintf(char *to, size_t room, const char *how, ...) { va_list more; return vsnprintf(to, room, how, more); }
char *gets(char *to) { __holds_too_long(); return to; }
// What `calls.rs` makes of `scanf("%d %9s", &n, text)`: how many it has read, and then each place that it got to.
int __holds_scanned(int most) { int got = ANY(int); return got < -1 || got > most ? -1 : got; }
void __holds_read(void *to, size_t size, int is_text, int at, int got) {
    if (at < got) is_text ? change_text(to, size) : change(to, size);
}
// And of all that says how much there is to fill or to look at, but doesn't stand here
static size_t all_of(size_t many, size_t size) {
    size_t all;
    if (__builtin_mul_overflow(many, size, &all)) __holds_nobody_knows();
    return all;
}
void __holds_fills(void *to, size_t many, size_t size) { size_t all = all_of(many, size); if (all) change(to, all); }
void __holds_may_fill(void *to, size_t many, size_t size) { if (to) __holds_fills(to, many, size); }
void __holds_looks(const char *from, size_t many, size_t size) { size_t all = all_of(many, size); if (all) { char last = from[all - 1]; } }
void __holds_looks_there(const char *from, size_t many, size_t size) { if (many && size) __holds_there(from); }

// They fill as much of the room as they like, and say how much. All of it counts as set then.
static ssize_t some(void *to, size_t room) {
    size_t many = ANY(size_t);
    if (room) change(to, room);
    return many <= room ? (ssize_t)many : -1;
}
ssize_t read(int from, void *to, size_t room) { return some(to, room); }
ssize_t pread(int from, void *to, size_t room, long at) { return some(to, room); }
ssize_t recv(int from, void *to, size_t room, int how) { return some(to, room); }
// Who's on the other side, in a room that says its size
static int named(void *who, unsigned *size) { if (who) change(who, *size), *size = ANY(unsigned); return ANY(int); }
ssize_t recvfrom(int from, void *to, size_t room, int how, void *who, unsigned *size) { ssize_t many = some(to, room); named(who, size); return many; }
int accept(int from, void *who, unsigned *size) { return named(who, size); }
int accept4(int from, void *who, unsigned *size, int how) { return named(who, size); }
int getsockname(int of, void *who, unsigned *size) { return named(who, size); }
int getpeername(int of, void *who, unsigned *size) { return named(who, size); }
int getsockopt(int of, int level, int which, void *to, unsigned *size) { return named(to, size); }
int inet_pton(int family, const char *text, void *to) { // for AF_INET and AF_INET6
    if (family != 2 && family != 10) return -1;
    __holds_there(text);
    change(to, family == 2 ? 4 : 16);
    return ANY(int) ? 1 : 0;
}
ssize_t readlink(const char *path, char *to, size_t room) { return some(to, room); }
ssize_t getrandom(void *to, size_t room, unsigned how) { return some(to, room); }
int getentropy(void *to, size_t room) { return some(to, room) < 0 ? -1 : 0; }
int gethostname(char *to, size_t room) { return some(to, room) < 0 ? -1 : 0; }
size_t fread(void *to, size_t size, size_t many, void *from) {
    size_t got = ANY(size_t);
    __holds_fills(to, size, many);
    return size && got <= many ? got : 0;
}
// At the end of a file, there's still what was there before. If something went wrong, it can be anything
char *fgets(char *to, int room, void *from) {
    if (room < 1) return 0;
    __builtin_memmove(to, to, room); // it has to be there, also if nothing comes
    if (ANY(int)) return 0;
    change_text(to, room);
    if (ANY(int)) return to;
    change(to, room);
    return 0;
}
char *fgets_unlocked(char *to, int room, void *from) { return fgets(to, room, from); }
int getchar(void) { int one = ANY(int); return one < -1 || one > 255 ? -1 : one; }
int getc(void *from) { return getchar(); }
int fgetc(void *from) { return getchar(); }
char *getcwd(char *to, size_t room) {
    if (!to) __holds_nobody_knows();
    if (!room) return 0;
    change_text(to, room);
    if (ANY(int)) return to;
    change(to, room);
    return 0;
}
size_t strftime(char *to, size_t room, const char *how, const void *when) {
    size_t many = ANY(size_t);
    if (room) change(to, room);
    if (many >= room) return 0;
    to[many] = 0;
    return many;
}
long time(long *to) { long now = ANY(long); if (to) *to = now; return now; }

void *malloc(size_t size);
void *__holds_resize(void *old, size_t size);
void *aligned_alloc(size_t align, size_t size) {
    if (!align || (align & (align - 1)) || size % align) __holds_nobody_knows();
    return malloc(size);
}
void *calloc(size_t many, size_t size) {
    size_t all;
    void *to = __builtin_mul_overflow(many, size, &all) ? 0 : malloc(all);
    if (to) __builtin_memset(to, 0, all);
    return to;
}
void *realloc(void *old, size_t size) {
    if (!size) __holds_nobody_knows();
    return old ? __holds_resize(old, size) : malloc(size);
}
void *reallocarray(void *old, size_t many, size_t size) {
    size_t all;
    return __builtin_mul_overflow(many, size, &all) ? 0 : realloc(old, all);
}
char *strndup(const char *s, size_t most) {
    size_t many = strnlen(s, most);
    char *to = malloc(many + 1);
    if (to) __builtin_memcpy(to, s, many), to[many] = 0;
    return to;
}
char *strdup(const char *s) { return strndup(s, -1); }
// Everything can change `errno`, so it's another one each time that somebody asks.
int *__errno_location(void) {
    static int number;
    number = ANY(int);
    return &number;
}

int abs(int x) { return x < 0 ? -x : x; }
long labs(long x) { return x < 0 ? -x : x; }
long long llabs(long long x) { return x < 0 ? -x : x; }
long imaxabs(long x) { return x < 0 ? -x : x; }
typedef struct { int quot, rem; } div_t;
typedef struct { long quot, rem; } ldiv_t;
div_t div(int a, int b) { return (div_t){a / b, a % b}; }
ldiv_t ldiv(long a, long b) { return (ldiv_t){a / b, a % b}; }
ldiv_t lldiv(long long a, long long b) { return (ldiv_t){a / b, a % b}; }
ldiv_t imaxdiv(long a, long b) { return (ldiv_t){a / b, a % b}; }
// They write back into the text that they're handed, so a constant one crashes
static void mutate(char *s) { if (s && *s) change(s, strlen(s)); }
// Without a text, they go on in one that they got earlier, and change that
char *strtok(char *s, const char *d) { if (!s) __holds_nobody_knows(); mutate(s); return within(s); }
char *strtok_r(char *s, const char *d, char **save) { if (!s) __holds_nobody_knows(); mutate(s); *save = within(s); return within(s); }
char *strsep(char **sp, const char *d) {
    char *s = sp ? *sp : 0;
    if (!s) return (char *)ANY(size_t);
    mutate(s);
    *sp = within(s);
    return within(s);
}
int mkstemp(char *t) { mutate(t); return ANY(int); }
int mkstemp64(char *t) { mutate(t); return ANY(int); }
int mkostemp(char *t, int f) { mutate(t); return ANY(int); }
int mkostemp64(char *t, int f) { mutate(t); return ANY(int); }
int mkstemps(char *t, int s) { mutate(t); return ANY(int); }
int mkostemps(char *t, int s, int f) { mutate(t); return ANY(int); }
char *mkdtemp(char *t) { mutate(t); return ANY(int) ? t : 0; }
char *dirname(char *p) { mutate(p); return within(p); }
char *__xpg_basename(char *p) { mutate(p); return within(p); }
int rand(void) { return ANY(int) & 0x7fffffff; }

// Only for -1 and what fits into a byte. For most of them, what isn't ASCII depends on the language that's set.
#define ASKS(name, beyond, yes) \
    int name(int c) { \
        if (c < -1 || c > 255) __builtin_unreachable(); \
        int some = ANY(int); \
        return c > 127 ? beyond : !(yes) ? 0 : some ? some : 1; \
    }
#define IN(a, b) (c >= a && c <= b)
ASKS(isupper, some, IN('A', 'Z'))
ASKS(islower, some, IN('a', 'z'))
ASKS(isalpha, some, IN('A', 'Z') || IN('a', 'z'))
ASKS(isalnum, some, IN('A', 'Z') || IN('a', 'z') || IN('0', '9'))
ASKS(isspace, some, c == ' ' || IN(9, 13))
ASKS(isblank, some, c == ' ' || c == 9)
ASKS(isprint, some, IN(32, 126))
ASKS(isgraph, some, IN(33, 126))
ASKS(iscntrl, some, IN(0, 31) || c == 127)
ASKS(ispunct, some, IN(33, 47) || IN(58, 64) || IN(91, 96) || IN(123, 126))
ASKS(isdigit, 0, IN('0', '9'))
ASKS(isxdigit, 0, IN('0', '9') || IN('a', 'f') || IN('A', 'F'))
int toupper(int c) { return !islower(c) ? c : c > 127 ? ANY(unsigned char) : c - 32; }
int tolower(int c) { return !isupper(c) ? c : c > 127 ? ANY(unsigned char) : c + 32; }
