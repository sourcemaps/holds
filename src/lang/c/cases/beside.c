// What lies beside the one thing that an input surely leads to: it exists, but nobody knows what it is.
#include <stdlib.h>
#include <string.h>
int *table; char **words; struct item { int price; const char *name; } *items;
// holds: gives 0..=0
int same_look(const char *s) { return s[1] != s[1]; } //= ok
// holds: gives 0..=0
int same_look_twice(const char *s) { if (s[1] != s[1]) return 5; return 0; } //= ok
// holds: gives 0..=1
int in_a_global(int i) { return table[i] == 1; } //= unsure
// holds: gives 0..=1
int written(char *s) { s[1] = 'x'; return s[1] == 'x'; } //= unsure
// holds: gives 1..=1
int written_back(char *s) { s[1] = 'x'; return s[1] == 'x'; } //= unsure
// holds: gives 7..=7
int other_changed(char *s, int i) { static int own = 7; own = 7; s[i] = 1; return own; } //= unsure
// holds: gives 1..=1
int first_kept(char *s, int i) { s[0] = 1; int x = s[i]; return s[0] + 0 * x; } //= ok
// holds: gives 0..=255
int total(const unsigned char *s, int n) { unsigned char all = 0; for (int i = 0; i < n; i++) all += s[i]; return all; } //= ok
// holds: gives 0..=9
int digit(const char *s) { return s[1] - '0'; } //= unsure
// holds: gives 0..=9
int digit_checked(const char *s) { return s[1] >= '0' && s[1] <= '9' ? s[1] - '0' : 0; } //= ok
// holds: gives 0..=9
int digit_kept(const char *s) { char c = s[1]; return c >= '0' && c <= '9' ? c - '0' : 0; } //= ok
// holds: gives 0..=1
int word(int i) { return words[i][0] == 'a'; } //= unsure
// holds: gives 0..=100
int price(int i) { int p = items[i].price; return p < 0 ? 0 : p > 100 ? 100 : p; } //= unsure
static int second(const char *s) { return s[1]; }
// holds: gives 0..=127
int too_short(void) { char one[1] = {0}; return second(one); } //= mistake
// holds: gives 7..=7
int long_enough(void) { char two[2] = {0, 7}; return second(two); } //= ok
int half(int x /* holds: 0..=50 */) { return x * 2; }
int hands(const int *all, int n) { int sum = 0; for (int i = 0; i < n; i++) if (all[i] >= 0 && all[i] <= 50) sum = half(all[i]); return sum; } //= ok
int hands_kept(const int *all, int n) { int sum = 0; for (int i = 0; i < n; i++) { int x = all[i]; if (x >= 0 && x <= 50) sum = half(x); } return sum; } //= ok
int hands_any(const int *all) { return half(all[3]); } //= unsure
// holds: gives 0..=0
int changed_between(const int *s, int *to) { int a = s[1]; to[0] = 5; return a != s[1]; } //= unsure
void others(void);
// holds: gives 0..=0
int called_between(const int *s) { int a = s[1]; others(); return a != s[1]; } //= unsure
// holds: gives 0..=0
int in_each_round(const int *s, int n) { int bad = 0; for (int i = 0; i < n; i++) if (s[i] != s[i]) bad = 1; return bad; } //= ok
// holds: gives 0..=0
int first_of_all(int *s, int i) { int a = s[i]; s[0] = a + (a < 9); return s[i] != a; } //= mistake
