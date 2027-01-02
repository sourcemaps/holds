// Two programs, and each has a `verbose` of its own. What they share writes to it
int verbose;
void set_verbose(int to);
int get_verbose(void);
// holds: gives 0..=0
int by_shared(void) { verbose = 0; set_verbose(1); return verbose; } //= mistake
// holds: gives 1..=1
int read_by_shared(void) { verbose = 1; return get_verbose(); } //= ok
// holds: gives 0..=0
int by_itself(void) { verbose = 0; return verbose; } //= ok
int main(void) { return by_shared(); }
