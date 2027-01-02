// `handler on_click;`: a declaration through the type of a function
typedef int two(int x, int y);
typedef double real(void);
typedef int number;
// holds: gives 0..=10
two far; //= mistake
int far(int x, int y) { return x + 20; } //= mistake
// holds: gives 0..=1
// holds: uses nothing
extern two near __attribute__((cold)); //= kept ok
int near(int x, int y) { return x & 1; } //= kept ok
// holds: x is 0..=9
two limited; //= unsure
int limited(int x, int y) { return y; } //= unsure
int calls_it(void) { return limited(99, 1); } //= unsure
// holds: only when x < y
two asked; //= unsure
int asked(int x, int y) { return y; } //= unsure
int asks_it(void) { return asked(99, 1); } //= unsure
// holds: gives 0..=1
real half; //= unsure
double half(void) { return 0.5; } //= unsure
number of_nothing;
// holds: gives 0..=1 //= error
number nothing;
int same(int x) { return x; }
