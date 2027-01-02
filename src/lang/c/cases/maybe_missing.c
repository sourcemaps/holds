// Nobody has to have these. If nobody does, their address is null, and that's no mistake
extern int there(void) __attribute__((weak));
extern int count __attribute__((weak)), all[4] __attribute__((weak));
extern int sure(void), sure_count;
static int (*const kept)(void) = there;
static int *const where = &count;
static const struct op { const char *name; int (*run)(void); } table[] = {{"a", there}, {"b", sure}}, others[] = {{"b", sure}, {"c", sure}};
static int is(const void *p) { return p != 0; }
// holds: gives 1
int by_local(void) { int (*p)(void) = there; return p != 0; } //= unsure
// holds: gives 1
int by_if(void) { if (there) return 1; return 0; } //= unsure
// holds: gives 1
int by_variable(void) { int *p = &count; return p != 0; } //= unsure
// holds: gives 1
int by_constant(void) { return kept != 0; } //= unsure
// holds: gives 1
int by_constant_too(void) { return where != 0; } //= unsure
// holds: gives 1
int by_input(void) { return is(&count); } //= unsure
// holds: gives 1
int by_number(void) { int *p = &count; return (unsigned long)p != 0; } //= unsure
// holds: gives 1
int by_list(void) { int *p[2] = {&count, 0}; return p[0] != 0; } //= unsure
// holds: gives 1
int by_table(int at) { return table[at & 1].run != 0; } //= unsure
// holds: gives 1
int by_choice(int a) { int *p = a ? &count : &sure_count; return p != 0; } //= unsure
// holds: gives 1
int by_place(int at) { int *p = &all[at & 3]; return p != 0; } //= unsure
// holds: uses nothing
void by_need(void) { int *p = &count; if (!p) __builtin_printf("x"); } //= open
// A wish: whoever looks into it counts on it being there
// holds: gives 5
int writes(void) { count = 5; return count; } //= unsure
// The others are there
// holds: gives 0..=1
int asks(void) { int (*p)(void) = there; return p != 0; } //= ok
// holds: gives 1
int sure_one(void) { int (*p)(void) = sure; return p != 0; } //= ok
// holds: gives 1
int sure_variable(void) { int *p = &sure_count; return p != 0; } //= ok
// holds: gives 1
int sure_table(int at) { return others[at & 1].run != 0; } //= ok
