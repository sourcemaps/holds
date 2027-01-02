int in_another_file(int x);
// holds: gives 0..=9
int far_from_it(int x) { return in_another_file(x); } //= ok mistake
// holds: gives 0..=9
int another_one(int x) { return in_another_file(x) & 7; } //= ok
