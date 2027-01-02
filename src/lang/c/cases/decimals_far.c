// Behind 2^53, not every whole number is a decimal
// holds: gives 0..=9007199254740995
double rounded_line(void) { return 9007199254740996.0; } //= unsure
#define LIMIT 9007199254740995LL
// holds: gives 0..=LIMIT
double rounded_name(void) { return 9007199254740996.0; } //= unsure
// holds: gives 0..=9007199254740992
double still_exact(void) { return 9007199254740992.0; } //= ok
// holds: gives -5..=9007199254740991
double one_less(void) { return 9007199254740992.0; } //= mistake
// holds: gives 0..=n
double with_an_int(int n) { return n > 0 ? n : 0; } //= mistake
// holds: gives 0..=n
double with_a_long(long n /* holds: 0..=9 */) { return n; } //= unsure
// holds: gives 0.0..=1e300
double far_away(void) { return 1e200; } //= ok
// Another name for `double`
typedef const double real;
typedef real other;
// holds: gives 0..=1
real by_another_name(void) { return 0.5; } //= ok
other twice(other x /* holds: 0..=1 */) { return 2 * x; }
double too_much(void) { return twice(3); } //= mistake
