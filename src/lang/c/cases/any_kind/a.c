// Here, an `int` may also be read as something else. But it still can't lie anywhere
struct date { int day, month; };
// holds: gives 1..=1
int other_kind(void) { float a = 1; return *(int *)&a == 0x3f800000; } //= ok
// holds: gives 0..=0
int odd_place(void) { char all[8] = {0}; return *(int *)(all + 1); } //= unsure
// holds: gives 7..=7
int writes_there(void) { char all[8] = {0}; *(short *)(all + 1) = 9; return 7; } //= unsure
// holds: gives 0..=0
int even_place(void) { _Alignas(4) char all[8] = {0}; return *(int *)(all + 4); } //= ok
// A struct goes along in numbers that are bigger than its parts
static int month(struct date it) { return it.month; }
// holds: gives 5..=5
int hands_over(void) { struct date it = {1, 5}; return month(it); } //= ok
