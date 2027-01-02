#include <stdio.h>
typedef int (*act)(void);
static int quiet(void) { return 1; }
static int loud(void) { fclose(fopen("LOUD", "w")); return 1; }
static void changes(FILE *file, act given) { void *at = 0; rewind(file); if (fscanf(file, "%p", &at) == 1) *(act *)at = given; }
// Our own address goes into a file as text, and somebody reads it there
// holds: uses files, prints, random
int through_file(FILE *file, act given) { act mine = quiet, other = quiet; fprintf(file, "%p", (void *)&mine); changes(file, given); return mine() + (other == 0); } // calm: int through_file(FILE *file, act given) { act mine = quiet, other = quiet; fprintf(file, "%p", (void *)&other); changes(file, given); return mine() + (other == 0); }
int try_through_file(int n) { return through_file(tmpfile(), loud); }
