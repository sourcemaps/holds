#include <stdio.h>
typedef int (*act)(void);
static int quiet(void) { return 1; }
static int loud(void) { puts("LOUD"); return 1; }
static int run(act what) { return what(); }
struct job { act what; };
static int work(struct job *job) { return job->what(); }
// holds: uses nothing
int known_quiet(int n) { return run(quiet); }
// holds: uses nothing
int known_loud(int n) { return run(loud); } // calm: int known_loud(int n) { return run(quiet); }
// holds: uses nothing
int handed(act what) { return run(what); } // calm: int handed(act what) { return run(quiet); }
int try_handed(int n) { return handed(loud); }
// holds: uses nothing
int captured(int n) { struct job job = {loud}; return work(&job); } // calm: int captured(int n) { struct job job = {quiet}; return work(&job); }
