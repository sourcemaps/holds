extern int verbose;
void set_verbose(int to) { verbose = to; }
int get_verbose(void) { return verbose; }
// holds: gives 3..=3
int sets_and_gets(void) { set_verbose(3); return get_verbose(); } //= ok
