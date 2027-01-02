// `*(float *)&all.count`: in a global, the compiler writes that place as one fixed address. gcc and clang with -O2 give 1 for the first five of these
struct mixed { long wide; int count, next; double part; float floats[3]; int last; };
struct two { int first, second; };
struct mixed one; static struct mixed many[3]; int counts[4]; int beside; static double alone; long halves[2];
struct two pairs[2];
int *keeps, *keeps_another;
__attribute__((noinline)) static int by_both(int *i, float *f) { *i = 1; *f = 0; return *i; }
// holds: gives 0
int in_a_field(void) { return by_both(&one.count, (float *)&one.count); } //= unsure
// holds: gives 0
int in_an_array(void) { return by_both(&counts[2], (float *)&counts[2]); } //= unsure
// holds: gives 0
int in_a_table(void) { return by_both(&many[1].count, (float *)&many[1].count); } //= unsure
// holds: gives 0
int behind_the_first(void) { return by_both(counts + 3, (float *)(counts + 3)); } //= unsure
// holds: gives 0
int by_bytes(void) { return by_both(&one.count, (float *)((char *)&one + 8)); } //= unsure
// holds: gives 1
int looks_itself(void) { one.count = 1065353216; return *(float *)&one.count == 1; } //= unsure
// holds: gives 1
int the_second_half(void) { one.wide = 1L << 32; return ((int *)&one.wide)[1]; } //= unsure
// holds: gives 1
int the_second_half_of_a_local(void) { long wide = 1L << 32; return ((int *)&wide)[1]; } //= unsure
// holds: gives 0
int as_another_struct(void) { struct floats { long wide; float count; }; return by_both(&one.count, &((struct floats *)&one)->count); } //= unsure
// holds: gives 0
int kept_for_later(void) { keeps = &one.count; *keeps = 1; *(float *)keeps = 0; return *keeps; } //= unsure

// The same places, and everything fits
// holds: gives 1
int the_same_kind(void) { one.count = 1; return *(unsigned *)&one.count; } //= ok
// holds: gives 1
int the_same_kind_by_bytes(void) { one.count = 1; return *(int *)((char *)&one + 8); } //= ok
// holds: gives 1
int the_second_of_two(void) { pairs[1].second = 1; return ((int *)&pairs[1])[1]; } //= ok
// holds: gives 1
int behind_an_array(void) { counts[3] = 1; return *(counts + 3); } //= ok
// holds: gives 1
int one_or_the_other(int k) { one.count = 1; beside = 1; int *p = k ? &one.count : &beside; return *p; } //= ok
// holds: gives 1
int one_of_a_table(int k) { many[1].count = 1; many[2].count = 1; return *(k ? &many[1].count : &many[2].count); } //= ok
// holds: gives 1
int a_double_of_two(int k) { one.part = 1; alone = 1; return *(k ? &one.part : &alone) == 1; } //= ok
// holds: gives 1
int two_that_keep(void) { keeps = &one.count; keeps_another = &counts[1]; *keeps = 1; *keeps_another = 2; return *keeps; } //= ok
// holds: gives 7
int handed_on(void) { one.count = 7; int all[2] = {0}; __builtin_memcpy(all, &one.count, 4); return all[0]; } //= ok

// A few bytes further than what the address was taken from
// holds: gives 0
int further_on(void) { float *f = &many[1].floats[1] + 2; many[1].last = 1; *f = 0; return many[1].last; } //= unsure
// holds: gives 1
int next_to_it(void) { int *i = &one.count + 1; one.next = 1; return *i; } //= ok
// holds: gives 0
int once_further_on(void) { float *f = (float *)((char *)&one + 8); one.count = 1; *f = 0; return one.count; } //= unsure
// holds: gives 0
int any_of_them(int k) { k &= 3; counts[k] = 1; *(float *)(counts + k) = 0; return counts[k]; } //= unsure
// holds: gives 2
int moves_through_an_array(void) { int all[3] = {1, 2, 3}, *p = all; p++; p++; p--; return *p; } //= ok
// holds: gives 1
int of_any_size(int n) { if (n < 2 || n > 9) return 1; int all[n]; all[1] = 1; return all[1]; } //= ok
// holds: gives 0
int in_one_of_any_size(int n) { if (n < 3 || n > 9) return 0; int all[n]; all[2] = 1; *(float *)&all[2] = 0; return all[2]; } //= unsure
struct three { int first, second; float third; } three;
// holds: gives 3
int moves_through_a_struct(void) { char *p = (char *)&three; *(int *)p = 1; p += 4; *(int *)p = 2; p += 4; return three.first + three.second + (p == (char *)&three.first); } //= ok
