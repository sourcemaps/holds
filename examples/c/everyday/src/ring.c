#include <stddef.h>
#include <stdio.h>
#include "everyday.h"

// holds: uses nothing
// holds: gives 0..=7
unsigned ring_count_ok(const Ring *r) {
    return (r->head - r->tail) & 7u;
}

// holds: uses nothing
// holds: gives 0..=255
int ring_peek_ok(const Ring *r) {
    if (!r) return 0;
    return r->buf[r->tail & 7u] & 0xff;
}

// holds: gives 0..=255
int ring_peek_null_bug(const Ring *r) {
    if (!r) puts("empty");
    return r->buf[0] & 0xff;
}

// holds: gives 0..=1
int ring_push_oob_bug(Ring *r, unsigned i /* holds: 0..=8 */) {
    r->buf[i] = 1;
    return r->buf[0] & 1;
}

// holds: uses nothing
// holds: gives 0..=1
int ring_swap_ok(Pair *a, Pair *b) {
    Pair t = *a;
    *a = *b;
    *b = t;
    return b->lo == t.lo;
}

// holds: gives 1..=1
int ring_alias_bug(Pair *a, Pair *b) {
    a->lo = 1;
    b->lo = 9;
    return a->lo;
}

// holds: uses nothing
// holds: gives 0..=7
int bitfield_priority_ok(const Flags *f) {
    return (int)f->priority;
}

// holds: gives 0..=7
int ring_mask_bug(const Ring *r) {
    return r->buf[0] & 15;
}
