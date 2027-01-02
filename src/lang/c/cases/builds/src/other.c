int by_assert(int x);
// This file is the same in both builds, but what it calls isn't
// holds: gives 0..=9
int in_another_file(int x) { return by_assert(x); } //= ok mistake
