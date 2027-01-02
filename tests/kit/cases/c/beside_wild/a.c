static int own = 1;
long where(void) { return (long)&own; } // calm: long where(void) { return 0; }
// holds: gives 1
int beside_wild(void) { return own; }
void poke(long at);
int try_beside_wild(int n) { poke(where()); return beside_wild(); }
