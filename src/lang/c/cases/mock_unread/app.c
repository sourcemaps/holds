int db_get(int key);
// holds: uses nothing
int get(void) { return db_get(1); } //= open
