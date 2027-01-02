struct shelf { int many, *all; };
// holds: uses nothing
static inline int first_of(const struct shelf *one) { return one->many > 0 ? one->all[0] : 0; }
int put(struct shelf *one, int n);
int both(int n);
