static int add(int a, int b) { return a * 10 + b; }
static int n;
static void put(int *to) { *to = 1; }
// holds: gives 11..=11
int from_there(void) //= unsure
#line 3 "src/sums.y"
{ n = 0; return add((put(&n), 1), n); }
#line 9 "src/sums.c"
// holds: gives 3..=3
int from_here(void) { n = 1; n += 2; return n; } //= ok
