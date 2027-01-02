// The same variable has two names here, as it can be another one in each program
__attribute__((weak)) int number = 4;
void set_number(void) { number = 7; }
// holds: gives 0..=0
int from_here(void) { number = 0; set_number(); return number; } //= mistake
void set_from_b(void);
// holds: gives 0..=0
int by_the_other(void) { number = 0; set_from_b(); return number; } //= mistake
