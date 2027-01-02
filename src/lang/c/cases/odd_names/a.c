// People see a name as they've written it
// holds: uses nothing
// holds: gives 0..=1
int größe(int n) { return n & 1; } //= größe: kept ok
static int länge = 3;
// holds: gives 3..=3
static int дlina(void) { return länge; } //= дlina: ok
// holds: uses nothing
int \u00e4hnlich(void) { return дlina() + größe(1); } //= ähnlich: kept
