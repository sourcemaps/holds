// A variable can have the name of a function, and `sizeof` calls nothing
int days(int m /* holds: 1..=12 */) { return m; }
int as_a_variable(void) { int days = 5; return days; }
int as_an_input(int days) { return days; }
int in_a_size(void) { return (int)sizeof(days(99)) + (int)sizeof days(99); }
struct shelf { int days; };
int in_a_struct(const struct shelf *p) { struct shelf one = {.days = 3}; int *days = &one.days, k = 3; return *days + k + p->days; }
int as_both(int x) { { int days = 3; x = days; } return days(x); } //= ok
int as_both_with_more(int x) { { int days = 13; x = days; } return days(x); } //= mistake
int in_brackets(int x) { return x ? (*days)(1) : (days)(2); } //= ok
int by_an_address(void) { int (*f)(int) = days; return f(3); } //= ok
int never_called(void) { if (0) days(99); return 1; } //= unsure
