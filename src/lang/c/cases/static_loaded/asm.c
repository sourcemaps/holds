// A text for the assembler can name it, whether it does so plainly or not
static int plainly = 1, not_at_all = 1;
void set_it(void) { __asm__ volatile("movl $42, plainly(%%rip)" : : : "memory"); }
void pause_it(void) { __asm__ volatile("pause" : : : "memory"); }
// holds: gives 1..=1
int n1(void) { return plainly; } //= unsure
// holds: gives 1..=1
int n2(void) { return not_at_all; } //= ok
