// These give an address inside of the text that they got. So whoever gets that address can write to the text
#define _GNU_SOURCE
#include <libgen.h>
#include <stdlib.h>
#include <string.h>
void others(const char *p);

// holds: gives 97
int by_memmem(void) { char s[4] = "abc"; char *p = memmem(s, 4, "a", 1); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int by_memrchr(void) { char s[4] = "abc"; char *p = memrchr(s, 'a', 4); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int by_strstr(void) { char s[4] = "abc"; char *p = strstr(s, "a"); if (p) others(p); return s[0]; } //= unsure

// In here, nobody can see whose text it is
static char *find(char *s) { return strstr(s, "a"); }
static char *find_end(char *s) { return strchrnul(s, 'a'); }
static char *find_one(char *s) { return strpbrk(s, "a"); }
static char *find_any(char *s) { return strcasestr(s, "a"); }
static char *find_bytes(char *s) { return memmem(s, 4, "a", 1); }
static char *find_last(char *s) { return memrchr(s, 'a', 4); }
static char *find_first(char *s) { return memchr(s, 'a', 4); }
static char *find_char(char *s) { return strchr(s, 'a'); }
// holds: gives 97
int through_strstr(void) { char s[4] = "abc"; char *p = find(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_strchrnul(void) { char s[4] = "abc"; char *p = find_end(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_strpbrk(void) { char s[4] = "abc"; char *p = find_one(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_strcasestr(void) { char s[4] = "abc"; char *p = find_any(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_memmem(void) { char s[4] = "abc"; char *p = find_bytes(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_memrchr(void) { char s[4] = "abc"; char *p = find_last(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_memchr(void) { char s[4] = "abc"; char *p = find_first(s); if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int through_strchr(void) { char s[4] = "abc"; char *p = find_char(s); if (p) others(p); return s[0]; } //= unsure
struct box { char *at; };
static void find_in(struct box *b) { b->at = strstr(b->at, "a"); }
// holds: gives 97
int in_a_box(void) { char s[4] = "abc"; struct box b = { s }; find_in(&b); if (b.at) others(b.at); return s[0]; } //= unsure
// holds: gives 97
int behind_malloc(void) { char *s = malloc(4); if (!s) return 97; strcpy(s, "abc"); char *p = strstr(s, "a"); if (p) others(p); int is = s[0]; free(s); return is; } //= unsure

// These write to the text themselves. Whoever looks at it behind that knows what's in there, until somebody else gets the address
// holds: gives 97
int by_strtok(void) { char s[4] = "abc"; char *p = strtok(s, ","); if (s[0] != 97) return 97; if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int by_strtok_r(void) { char s[4] = "abc", *more; char *p = strtok_r(s, ",", &more); if (s[0] != 97) return 97; if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int by_what_is_left(void) { char s[4] = "abc", *more; strtok_r(s, ",", &more); if (s[0] != 97) return 97; others(more); return s[0]; } //= unsure
// holds: gives 97
int by_strsep(void) { char s[4] = "abc", *at = s; char *p = strsep(&at, ","); if (s[0] != 97) return 97; if (p) others(p); return s[0]; } //= unsure
// holds: gives 97
int by_where_strsep_is(void) { char s[4] = "abc", *at = s; strsep(&at, ","); if (s[0] != 97) return 97; if (at) others(at); return s[0]; } //= unsure
// holds: gives 97
int by_dirname(void) { char s[4] = "abc"; char *p = dirname(s); if (s[0] != 97) return 97; others(p); return s[0]; } //= unsure
// holds: gives 97
int by_basename(void) { char s[4] = "abc"; char *p = basename(s); if (s[0] != 97) return 97; others(p); return s[0]; } //= unsure

// Nobody else gets the address here
// holds: gives 97
int only_finds(void) { char s[4] = "abc"; char *p = find(s); return s[0] + (p == s && !p); } //= ok
// holds: gives 97
int only_finds_bytes(void) { char s[4] = "abc"; char *p = memmem(s, 4, "b", 1); others("x"); return s[0] + (p == s && !p); } //= ok
// holds: gives 97
int only_splits(void) { char s[4] = "abc"; strtok(s, ","); if (s[0] != 97) return 97; others("x"); return s[0]; } //= ok
// What lies there can still be read
// holds: gives 0..=1
int reads_bytes(void) { char s[4] = "abc"; char *p = memmem(s, 4, "b", 1); return p && *p == 'b'; } //= ok
// A wish: these two are right as well, but nobody sees that the address is a good one
// holds: gives 0..=1
int reads_it(void) { char s[4] = "abc"; char *p = find(s); return p && *p == 'a'; } //= unsure
// holds: gives 0..=1
int reads_of_others(char *s) { char *p = memrchr(s, 'a', 4); return p && *p == 'b'; } //= unsure
// Two more wishes: for the core, a function of the library that gives back an address hands on whatever it gets (29 in `core-found.md`)
// holds: gives 97
int finds_before_others(void) { char s[4] = "abc"; char *p = find(s); others("x"); return s[0] + (p == s && !p); } //= unsure
// holds: gives 97
int from_the_environment(void) { char s[4] = "abc"; char *p = getenv(s); if (p) others(p); return s[0]; } //= unsure
