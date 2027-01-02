#include <stdio.h>
#include <unistd.h>
typedef int (*act)(void);
static int quiet(void) { return 1; }
static int loud(void) { puts("LOUD"); return 1; } // calm: static int loud(void) { return 1; }
static int ends[2];
static void gives_away(act *one) { write(ends[1], &one, sizeof one); }
static void changes(void) { act *one = 0; read(ends[0], &one, sizeof one); if (one) *one = loud; }
// The address goes out through the library, and whoever gets it there puts something else in its place
// holds: uses open
int holds_on(int n) { act mine = quiet, other = quiet; gives_away(&mine); changes(); return mine() + (other == 0); } // calm: int holds_on(int n) { act mine = quiet, other = quiet; gives_away(&other); changes(); return mine() + (other == 0); }
int try_holds_on(int n) { pipe(ends); return holds_on(n); }
