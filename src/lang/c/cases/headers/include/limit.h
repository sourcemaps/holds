// The same function comes out differently in each file
// holds: gives 0..=9
// holds: uses nothing
static inline int limit(int x) { LOG(x); return x & MASK; } //= broken mistake
