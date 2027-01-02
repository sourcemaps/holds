#include <stdio.h>
#include <string.h>
typedef int (*act)(void);
struct box { int n; act what; };
struct shelf { struct box *box; };
static int quiet(void) { return 1; }
static int loud(void) { puts("LOUD"); return 1; }
static void put(struct box *box, act what) { box->what = what; }
static void put_deep(struct shelf *shelf, act what) { put(shelf->box, what); }
// holds: uses nothing
int put_directly(act what) { act all[2] = {quiet, quiet}; all[1] = what; return all[1](); } // calm: int put_directly(act what) { act all[2] = {quiet, quiet}; all[1] = quiet; return all[1](); }
int try_put_directly(int n) { return put_directly(loud); }
// holds: uses nothing
int put_by_helper(act what) { struct box box = {0, quiet}; put(&box, what); return box.what(); } // calm: int put_by_helper(act what) { struct box box = {0, quiet}; put(&box, quiet); return box.what(); }
int try_put_by_helper(int n) { return put_by_helper(loud); }
// holds: uses nothing
int put_by_two(act what) { struct box box = {0, quiet}; struct shelf shelf = {&box}; put_deep(&shelf, what); return box.what(); } // calm: int put_by_two(act what) { struct box box = {0, quiet}; struct shelf shelf = {&box}; put_deep(&shelf, quiet); return box.what(); }
int try_put_by_two(int n) { return put_by_two(loud); }
// holds: uses nothing
int put_by_view(act what) { act all[3] = {quiet, quiet, quiet}; act *view = all + 1; view[1] = what; return all[2](); } // calm: int put_by_view(act what) { act all[3] = {quiet, quiet, quiet}; act *view = all + 1; view[1] = quiet; return all[2](); }
int try_put_by_view(int n) { return put_by_view(loud); }
// holds: uses nothing
int put_as_another(act what) { struct box box = {0, quiet}; char bytes[sizeof what]; memcpy(bytes, &what, sizeof what); memcpy(&box.what, bytes, sizeof what); return box.what(); } // calm: int put_as_another(act what) { struct box box = {0, quiet}; return box.what(); }
int try_put_as_another(int n) { return put_as_another(loud); }
// holds: uses nothing
int put_harmless(act what) { struct box one = {0, quiet}, other = {0, quiet}; put(&one, what); return other.what(); }
int try_put_harmless(int n) { return put_harmless(loud); }
