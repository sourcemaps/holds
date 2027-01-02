#include <string.h>
typedef void (*fun)(void);
// holds: uses nothing
void behind_a_mark(char *from) { fun f = *(fun *)(strchr(from, 'a') + 1); if (f) f(); } //= open
// holds: uses nothing
void behind_a_byte(char *from) { fun f = *(fun *)((char *)memchr(from, 'a', 9) + 1); if (f) f(); } //= open
// holds: uses nothing
void behind_a_name(char *from) { fun f = *(fun *)(strtok(from, ":") + 1); if (f) f(); } //= open
// holds: uses nothing
void beside_a_mark(char *from, fun f) { char *to = strchr(from, 'a'); if (to) *to = 0; } //= kept
// holds: uses nothing
int counts_marks(const char *from) { int n = 0; for (const char *at = from; (at = strchr(at, ',')); at++) n++; return n; } //= kept
// holds: uses nothing
void once_more(char *from) { strtok(from, ":"); char *at = strtok(0, ":"); fun f = *(fun *)(at + 1); if (f) f(); } //= open
// holds: uses nothing
void from_before(void) { char *at = strtok(0, ":"); fun f = *(fun *)(at + 1); if (f) f(); } //= open
#include <pthread.h>
#include <stdlib.h>
struct box { fun v; int n; };
static pthread_key_t key;
static void quiet(void) { }
void keeps(struct box *b) { pthread_setspecific(key, b); }
// holds: uses nothing
void kept_by_thread(void) { struct box *b = pthread_getspecific(key); b->v(); } //= open
// holds: uses nothing
void in_a_new_room(void) { struct box *b = calloc(1, sizeof *b); if (!b) return; b->v = quiet; b->v(); free(b); } //= kept
// holds: uses nothing
void in_a_longer_room(void) { struct box *b = malloc(sizeof *b); if (!b) return; b->v = quiet; struct box *c = realloc(b, 2 * sizeof *b); if (c) c->v(); } //= kept
