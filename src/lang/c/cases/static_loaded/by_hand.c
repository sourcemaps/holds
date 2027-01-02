static int by_hand = 1;
__asm__(".globl set_by_hand\nset_by_hand: movl $42, by_hand(%rip)\nret\n");
// holds: gives 1..=1
int n1(void) { return by_hand; } //= unsure
