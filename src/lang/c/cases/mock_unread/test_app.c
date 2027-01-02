int get(void);
int db_get(int key) { return key; }
// holds: uses nothing
int checks(void) { return get(); } //= open
int main(void) { return checks(); }
