#pragma GCC diagnostic ignored "-Wunsequenced"
// holds: gives 1..=1
static int in_a_part(void) { int x = 1; x = x++ + 1; return x ? 1 : 1; } //= unsure
#define LIM 5
// holds: gives 0..=LIM
static int with_a_name(int x) { return x & 7; } //= mistake
