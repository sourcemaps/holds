/* Tables with nothing in them: nobody may walk through all of that. */
static int big[4000][4000][4000];
struct deep { int a[2000][2000]; char *b[1000][1000]; };
static struct deep all[100];
static int some[3000][3000] = { { 1 }, { 2 } };
// holds: uses nothing
int looks(int i) { return big[i][1][2] + all[1].a[i][3] + some[i][i]; } //= kept
// holds: gives 0..=9
int nine(int i /* holds: 0..=9 */) { return i; } //= ok
