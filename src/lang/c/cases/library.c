// What the functions of the C library do, as far as `library.c` says it.
#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <inttypes.h>
#include <libgen.h>
#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

// holds: gives 1..=1
int written_into_4(int x) { char b[4]; sprintf(b, "%d", x); return 1; } //= unsure
// holds: gives 1..=1
int written_into_12(int x) { char b[12]; sprintf(b, "%d", x); return 1; } //= ok
// holds: gives 1..=1
int written_text(const char *s) { char b[64]; sprintf(b, "%s", s); return 1; } //= unsure
// holds: gives 0..=3
int written_with_size(int x) { char b[4]; snprintf(b, sizeof b, "%d", x); return strlen(b); } //= ok
// holds: gives 1..=1
int written_with_wrong_size(int x) { char b[4]; snprintf(b, 40, "%d", x); return 1; } //= mistake
// holds: gives 1..=1
int line(void) { char b[8]; return fgets(b, sizeof b, stdin) ? 1 : 1; } //= ok
// holds: gives 1..=1
int long_line(void) { char b[8]; return fgets(b, 80, stdin) ? 1 : 1; } //= mistake
// holds: gives 0..=1
int read_text(void) { char b[4]; int n; return sscanf("1 abcdefgh", "%d %s", &n, b) == 2; } //= unsure
// holds: gives 5..=5
int read_number(void) { int n = 5; sscanf("17", "%d", &n); return n; } //= unsure
// holds: gives 0..=10
int read_bytes(void) { char b[10]; ssize_t n = read(0, b, sizeof b); return n < 0 ? 0 : n; } //= ok
// holds: gives 0..=9
int digit(int c /* holds: 0..=255 */) { return isdigit(c) ? c - '0' : 0; } //= ok
// holds: gives 0..=9
int digit_of_char(char c) { return isdigit(c) ? c - '0' : 0; } //= mistake
// holds: gives 65..=90
int upper(int c /* holds: 'a'..='z' */) { return toupper(c); } //= ok
// holds: gives 1..=1
int error_number(void) { errno = 0; close(3); return errno == 0; } //= unsure
// holds: gives 0..=2
int found_at(void) { const char *s = "a=b"; return strchr(s, '=') - s; } //= ok
// holds: gives 0..=2
int never_found(void) { return *strchr("a=b", ':'); } //= mistake

// How many inputs somebody likes
static void say(const char *how, ...) { va_list a; va_start(a, how); vprintf(how, a); va_end(a); }
// holds: uses prints
// holds: gives 0..=1
int says(int x) { say("%d\n", x); return x > 0; } //= kept ok
static int prints(int x) { puts("p"); return x; }
static int call_it(int n, ...) { va_list a; va_start(a, n); int (*f)(int) = va_arg(a, int (*)(int)); va_end(a); return f(n); }
// holds: uses nothing
// holds: gives 1..=1
int calls_one_of_more(void) { return call_it(1, prints); } //= open unsure
static void set(int n, ...) { va_list a; va_start(a, n); *va_arg(a, int *) = 7; va_end(a); }
// holds: gives 5..=5
int changes_one_of_more(void) { int x = 5; set(1, &x); return x; } //= unsure
int sum(int n /* holds: 1..=3 */, ...) { return n; }
int sums(int n) { return sum(n, 1, 2, 3); } //= mistake
static char word[8] = "ab";
// holds: gives 3..=3
int into_a_global(void) { strcpy(word, "abc"); return strlen(word); } //= ok
// Nothing may be copied over itself
// holds: gives 1..=1
int over_itself(void) { char b[8] = "abcdef"; memcpy(b + 1, b, 3); return 1; } //= mistake
// holds: gives 97..=97
int moved_over_itself(void) { char b[8] = "abcdef"; memmove(b + 1, b, 3); return b[1]; } //= ok
// holds: gives 97..=97
int beside_itself(void) { char b[8] = "abcdef"; memcpy(b + 3, b, 3); return b[3]; } //= ok
// holds: gives 1..=1
int text_over_itself(void) { char b[8] = "abcdef"; strcpy(b, b + 1); return 1; } //= mistake
// holds: gives 1..=1
int added_to_itself(void) { char b[8] = "ab"; strcat(b, b); return 1; } //= mistake
// holds: gives 1..=1
int maybe_over_itself(char *p, char *q) { if (!p || !q) return 1; memcpy(p, q, 1); return 1; } //= ok
struct pair { int a, b; };
// holds: gives 1..=1
int struct_from_itself(void) { struct pair x = {1, 2}, *p = &x, *q = &x; *p = *q; return x.a; } //= ok
// Over themselves, also if there's only the end of the text to copy
// holds: gives 1..=1
int empty_over_itself(void) { char s[6] = {0}; strncpy(s, s, sizeof s); return 1; } //= unsure
// holds: gives 1..=1
int behind_itself(void) { char s[6] = "ab"; strncat(s, s, 5); return 1; } //= mistake
// Nothing gets copied over itself here, but C says that the two may not overlap
// holds: gives 97..=97
int only_its_begin(void) { char s[6] = "ab"; strncat(s, s, 1); return s[2]; } //= unsure
// glibc fills up the rest first, and then there's nothing left to copy
// holds: gives 97..=97
int filled_up_over_itself(void) { char s[9] = "0123ab"; strncpy(s, s + 4, 8); return s[0]; } //= unsure
// holds: gives 1..=1
int prints_into_itself(void) { char s[6] = "ab"; snprintf(s, sizeof s, "%sb", s); return 1; } //= unsure
struct names { char path[8], name[4]; };
// holds: gives 1..=1
int prints_into_itself_on_the_heap(void) { char *s = calloc(1, 6); if (!s) return 1; sprintf(s, "%sb", s); free(s); return 1; } //= unsure
// holds: gives 1..=1
int prints_into_another_one(void) { struct names x = {"", "ab"}; snprintf(x.path, sizeof x.path, "%s/%s", x.name, x.name); return 1; } //= ok
// holds: gives 1..=1
int prints_the_place(void) { char s[6] = "ab"; char t[6]; snprintf(t, sizeof t, "%s", s); return 1; } //= ok

// The standard only says whether it's 0, or on which side of it. glibc gives 2048 for a digit, and the first difference for two texts
// holds: gives 0..=1
int is_digit(int c /* holds: 0..=127 */) { return isdigit(c); } //= unsure
// holds: gives 0..=1
int is_digit_as_a_bit(int c /* holds: 0..=127 */) { return isxdigit(c) & 1; } //= ok
// holds: gives 0..=0
int is_digit_as_no_bit(int c /* holds: 0..=127 */) { return isxdigit(c) & 1; } //= unsure
// holds: gives 1..=1
int is_no_letter(int c /* holds: '0'..='9' */) { return isdigit(c) && !isalpha(c); } //= ok
// holds: gives 1..=1
int comes_before(void) { return strcmp("a", "c") & 1; } //= unsure
// holds: gives 1..=1
int comes_before_as_one(void) { return -strcmp("a", "c"); } //= unsure
// holds: gives 1..=1
int bytes_come_before(void) { char a[] = "a", c[] = "c"; return memcmp(a, c, 1) & 1; } //= unsure
// holds: gives 1..=1
int bytes_come_before_as_they_should(void) { char a[] = "a", c[] = "c"; return memcmp(a, c, 1) < 0 && memcmp(c, a, 1) > 0 && !memcmp(a, a, 1) && bcmp(a, c, 1); } //= ok
// holds: gives 1..=1
int comes_before_as_it_should(void) { return strcmp("a", "c") < 0 && strcmp("c", "a") > 0 && !strcmp("a", "a"); } //= ok

// holds: gives 1..=1
int too_much_to_read(FILE *f) { int all[4]; fread(all, 1ul << 62, 4, f); return 1; } //= unsure

// holds: gives 3..=3
int with_an_end(void) { char b[4]; return strlcpy(b, "abc", sizeof b) == 3 && b[3] == 0 ? 3 : 0; } //= ok
// holds: gives 6..=6
int cut_off(void) { char b[4]; size_t n = strlcpy(b, "abcdef", sizeof b); return b[2] == 'c' && !b[3] ? n : 0; } //= ok
// holds: gives 1..=1
int cut_off_too_late(void) { char b[4]; strlcpy(b, "abcdef", 6); return 1; } //= mistake
// holds: gives 5..=5
int added_with_an_end(void) { char b[4] = "ab"; size_t n = strlcat(b, "cde", sizeof b); return b[2] == 'c' && !b[3] ? n : 0; } //= ok
// holds: gives 2..=2
int up_to_its_end(void) { char b[4]; return stpncpy(b, "ab", sizeof b) - b; } //= ok
// holds: gives 4..=4
int without_its_end(void) { char b[4]; return stpncpy(b, "abcdef", sizeof b) - b; } //= ok

// What wasn't read isn't there
// holds: gives 0..=1
int line_without_asking(void) { char b[8]; fgets(b, sizeof b, stdin); return b[0] == 'a'; } //= unsure
// holds: gives 0..=7
int line_with_asking(void) { char b[8]; if (!fgets(b, sizeof b, stdin)) return 0; return strlen(b); } //= ok
// holds: gives 0..=0
int line_that_was_there(void) { char b[8] = ""; if (fgets(b, sizeof b, stdin)) return 0; return b[0]; } //= unsure
// holds: gives 0..=1
int behind_what_was_read(int fd) { char b[8]; read(fd, b, 4); return b[5] & 1; } //= unsure
// holds: gives 0..=0
int beside_what_was_read(int fd) { char b[8] = ""; read(fd, b, 4); return b[5]; } //= ok
// holds: gives 1..=1
int two_bytes_are_not_the_same(int fd) { char b[2] = ""; read(fd, b, 2); return b[0] == b[1]; } //= unsure
// holds: gives 1..=1
int two_looks_are_not_the_same(int fd) { char b[2] = ""; read(fd, b, 2); char first = b[0]; read(fd, b, 2); return b[0] == first; } //= unsure
static int kept;
// Nobody here starts a thread. `others_in_between.c` does
// holds: gives 5..=5
int other_things_are_the_same(int fd) { char b[8]; kept = 5; read(fd, b, 8); snprintf(b, 8, "%d", fd); return kept; } //= ok
// holds: gives -1..=255
int one_from_the_keyboard(void) { return getchar(); } //= ok
// holds: gives 0..=9
int digit_from_the_keyboard(void) { int c = getchar(); return isdigit(c) ? c - '0' : 0; } //= ok
// holds: gives 5..=5
int without_a_buffer(void) { setvbuf(stdout, NULL, _IONBF, 0); kept = 5; printf("%d", kept); return kept; } //= ok
// holds: gives 1..=1
int the_same_time(void) { time_t a, b = time(&a); return a == b; } //= ok
// holds: gives 1..=1
int another_time(void) { return time(0) == time(0); } //= unsure
// holds: gives 1..=1
int another_error(void) { int first = errno; return errno == first; } //= unsure
// `div` / `imaxabs` can overflow or divide by zero, `aligned_alloc` checks alignment, `strlcat` forbids overlap, and mutators cannot write to literals
// holds: gives 1..=1
int div_by_zero(void) { div_t d = div(5, 0); return d.quot || 1; } //= mistake
// holds: gives 1..=1
int ldiv_overflow(void) { ldiv_t d = ldiv(LONG_MIN, -1); return d.quot || 1; } //= mistake
// holds: gives 3..=3
int div_works(void) { return div(17, 5).quot; } //= ok
// holds: gives 1..=1
int imaxabs_overflow(void) { intmax_t r = imaxabs(INTMAX_MIN); return r >= 0 || 1; } //= mistake
// holds: gives 1..=1
int aligned_bad(void) { void *p = aligned_alloc(3, 16); free(p); return 1; } //= unsure
// holds: gives 1..=1
int aligned_good(void) { int *p = aligned_alloc(16, 16); if (!p) return 1; *p = 1; int r = *p; free(p); return r; } //= ok
// holds: gives 1..=1
int strlcat_over_itself(void) { char b[8] = "ab"; strlcat(b, b, sizeof b); return 1; } //= unsure
// holds: gives 1..=1
int strtok_on_literal(void) { return strtok("a,b", ",") != 0 || 1; } //= mistake
// holds: gives 1..=1
int strtok_r_on_literal(void) { char *sv = 0; return strtok_r("a,b", ",", &sv) != 0 || 1; } //= mistake
// holds: gives 1..=1
int strsep_on_literal(void) { char *s = "a,b"; return strsep(&s, ",") != 0 || 1; } //= mistake
// holds: gives 1..=1
int mkstemp_on_literal(void) { mkstemp("/tmp/xXXXXXX"); return 1; } //= mistake
// holds: gives 1..=1
int mkdtemp_on_literal(void) { mkdtemp("/tmp/xXXXXXX"); return 1; } //= mistake
// holds: gives 1..=1
int dirname_on_literal(void) { dirname("/tmp/a"); return 1; } //= mistake
// holds: gives 1..=1
int strtok_on_buf(void) { char b[8] = "a,b"; return strtok(b, ",") != 0 || 1; } //= ok

// Two names for one text
// holds: gives 1..=1
int prints_a_copy(void) { char b[16] = "hello"; char *p = b; snprintf(b, sizeof b, "%s", p); return 1; } //= unsure
// holds: gives 1..=1
int prints_what_was_found(void) { char b[16] = "a,b"; char *p = strchr(b, ','); if (!p) return 1; snprintf(b, sizeof b, "x%s", p); return 1; } //= unsure
// holds: gives 1..=1
int prints_its_own_words(void) { char b[16] = "abc"; sprintf(b, b); return 1; } //= unsure
// holds: gives 1..=1
int prints_into_its_middle(void) { char b[32] = "abc"; snprintf(b + 1, sizeof b - 1, "%s", b); return 1; } //= unsure
// holds: gives 1..=1
int prints_a_number_behind(void) { char b[32] = "abc"; int n = strlen(b); snprintf(b + n, sizeof b - n, ":%d", n); return 1; } //= ok
// holds: gives 1..=1
int prints_one_of_two(int x) { char b[32], one[] = "abc", two[] = "def"; const char *p = x ? one : two; snprintf(b, sizeof b, "%s", p); return 1; } //= ok
#include <math.h>
extern int signgam;
// holds: gives 0..=0
int leaves_a_sign(void) { signgam = 0; (void)lgamma(-0.5); return signgam; } //= unsure
// holds: gives 1..=1
int into_something_constant(void) { const int x = 1; if (scanf("%d", (int *)&x) == 1) return 1; return x; } //= unsure
// holds: gives 0..=15
int line_without_its_end(void) { char b[16]; if (!fgets(b, sizeof b, stdin)) return 0; b[strcspn(b, "\n")] = 0; return strlen(b); } //= ok
// holds: gives 0..=1
int cut_at_a_word(void) { char b[8] = "a=b"; char *p = strstr(b, "="); if (!p) return 0; *p = 0; return 1; } //= ok
// holds: gives 0..=1
int looked_through_unset(void) { char b[4]; return strcspn(b, ",") > 3; } //= unsure
// holds: gives 0..=1
int behind_what_was_found(void) { char b[4] = "a=b"; char *p = strpbrk(b, "="); if (!p) return 0; p[3] = 0; return 1; } //= unsure
// holds: gives 0..=1
int in_an_input(const char *s) { return strstr(s, "x") != 0; } //= ok
