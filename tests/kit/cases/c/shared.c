// holds: gives 1
int two_names(int *a, int *b) { *a = 1; *b = 2; return *a; } // calm: int two_names(int *a, int *b) { *a = 1; return *a; }
int try_two_names(int n) { int one = 0; return two_names(&one, &one); }
int everybody = 1; // calm: const int everybody = 1;
// holds: gives 1
int public_number(void) { return everybody; }
int try_public_number(int n) { everybody = 2; return public_number(); } // calm: int try_public_number(int n) { return public_number(); }
int table[3] = {1, 1, 1}; // calm: const int table[3] = {1, 1, 1};
// holds: gives 1
int public_table(void) { return table[1]; }
int try_public_table(int n) { table[1] = 2; return public_table(); } // calm: int try_public_table(int n) { return public_table(); }
static int inner[3] = {1, 1, 1}; // calm: static const int inner[3] = {1, 1, 1};
int *shows_it(void) { return inner; } // calm: int *shows_it(void) { return 0; }
// holds: gives 1
int leaked_table(void) { return inner[1]; }
int try_leaked_table(int n) { shows_it()[1] = 2; return leaked_table(); } // calm: int try_leaked_table(int n) { return leaked_table(); }
static const int lengths[3] = {31, 28, 31};
// holds: gives 28..=31
int own_table(int n /* holds: 0..=2 */) { return lengths[n]; }
static double big[2000][2000]; static char text[1 << 26];
// holds: uses nothing
int big_table(int n) { return big[n & 1023][1] < 1 && !text[n & 1023]; }
