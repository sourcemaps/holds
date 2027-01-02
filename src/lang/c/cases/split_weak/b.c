extern int number;
void set_number(void);
void set_from_b(void) { number = 8; }
// holds: gives 0..=0
int from_there(void) { number = 0; set_number(); return number; } //= mistake
// holds: gives 0..=0
int by_itself(void) { number = 0; return number; } //= ok
