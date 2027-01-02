// Somebody gives a stream a room of his own. The library writes into that later, whenever anybody prints, but it calls nobody for it
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
typedef int (*act)(void);
static int quiet(void) { return 1; }
static int loud(void) { return (int)getuid(); }
static char own[100];
static char name[10];
struct room { char text[64]; act go; };
static struct room both = {"", quiet};
void begin(void) { setvbuf(stdout, own, _IOFBF, sizeof own); }
void begin_wrong(void) { setvbuf(stderr, both.text, _IOFBF, sizeof both); }

// holds: uses prints
void a_number(int a) { printf("%d", a); } //= kept
// holds: uses prints
void a_text(const char *a) { printf("%s", a); } //= kept
// holds: uses prints
void own_text(void) { printf("%s", name); } //= kept
// holds: uses prints
void some(const char *a, const int *b) { fprintf(stderr, "%s %d", a, *b); } //= kept
// holds: uses prints, exit
void leaves(const char *a) { fprintf(stderr, "%s", a); exit(1); } //= kept
// What's printed lies in there afterwards, and over the function behind it
// holds: uses prints
int written_over(const char *a) { fprintf(stderr, "%s", a); return both.go(); } //= open
// holds: uses prints
int beside(const char *a) { struct room r = {"", quiet}; fprintf(stderr, "%s", a); return r.go(); } //= kept
// The same number with a handed one stays what it was
int hands(void) { return loud(); }
