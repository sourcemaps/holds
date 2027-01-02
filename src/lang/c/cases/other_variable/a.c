// `other` and `real` are the same number, and whoever writes to one of them changes both
int real = 1;
extern int other __attribute__((alias("real")));
static int hidden = 1;
extern int shown __attribute__((alias("hidden")));
int firm = 1;
// Another file could have a better one
extern int loose __attribute__((weak, alias("firm")));
void set_others(int to);
void set_loose(int to);
// holds: gives 0..=0
int by_the_other(void) { real = 0; set_others(1); return real; } //= mistake
// holds: gives 1..=1
int by_the_other_too(void) { real = 0; set_others(1); return real; } //= ok
// holds: gives 0..=0
int by_the_shown(void) { hidden = 0; set_others(1); return hidden; } //= mistake
// holds: gives 0..=0
int by_the_loose(void) { firm = 0; set_loose(1); return firm; } //= unsure
// holds: gives 0..=0
int by_the_loose_here(void) { firm = 0; loose = 1; return firm; } //= unsure
// holds: gives 0..=0
int by_itself(void) { real = 0; hidden = 1; return real; } //= ok
