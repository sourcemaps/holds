// A number out of some bytes, at a place where it couldn't lie by itself. Whoever says so in the type may read it, and nobody else. From version 22 on, clang writes the same for both, and before that, it did for `&buf[1]`
#include <stdint.h>
#include <string.h>
typedef uint32_t __attribute__((aligned(1))) anywhere;
struct __attribute__((packed)) packed { uint32_t v; };
struct __attribute__((packed)) head { uint8_t kind; uint32_t many; uint16_t more[2]; };
struct plain { uint32_t v; };
struct wrapped { struct head head; int val; };
#define NUMBER(at) (*(const uint32_t *)(at))
static uint8_t room[16];

// holds: gives 0..=255
uint32_t by_packed(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return ((const struct packed *)(buf + 1))->v; } //= ok
// holds: gives 0..=255
uint32_t by_packed_at_the_end(uint8_t x) { uint8_t buf[8] = {0, x, 0, 0}; return ((const struct packed *)(buf + 1))->v; } //= ok
// holds: gives 0..=255
uint32_t by_aligned(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return *(const anywhere *)(buf + 1); } //= ok
// holds: gives 0..=255
uint32_t by_head(uint8_t x) { uint8_t buf[16] = {7, x, 0, 0}; return ((const struct head *)buf)->many; } //= ok
// holds: gives 0..=255
uint32_t by_list(uint8_t x) { uint8_t buf[17] = {0, 0, 0, 0, 0, 0, 0, 0, x}; return ((const struct head *)(buf + 1))->more[1]; } //= ok
// holds: gives 0..=255
uint32_t by_copy(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; uint32_t v; memcpy(&v, buf + 1, 4); return v; } //= ok
// holds: gives 0..=9
uint32_t too_much(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return ((const struct packed *)(buf + 1))->v; } //= mistake
// holds: gives 0..=255
uint32_t by_force(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return *(const uint32_t *)(buf + 1); } //= mistake
// holds: gives 0..=255
uint32_t by_a_plain_one(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return ((const struct plain *)(buf + 1))->v; } //= mistake
// holds: gives 0..=255
uint32_t by_its_address(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return *(const uint32_t *)&buf[1]; } //= mistake
// holds: gives 0..=255
uint32_t by_a_macro(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return NUMBER(buf + 1); } //= mistake
// holds: gives 0..=255
uint32_t by_number(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return ((const uint32_t *)(buf + 1))[0]; } //= mistake
// holds: gives 0..=255
uint32_t by_the_next_one(uint8_t x) { uint8_t buf[17] = {0, 0, 0, 0, 0, x}; return *((const uint32_t *)(buf + 1) + 1); } //= mistake
// holds: gives 0..=10
int out_of_a_packed_part(void) { struct wrapped p = {{1, 2, {0, 0}}, 3}; return *(int *)((char *)&p.head + 1); } //= mistake
// holds: gives 2..=2
uint32_t as_it_lies_there(void) { struct wrapped p = {{1, 2, {0, 0}}, 3}; return p.head.many; } //= ok
// holds: gives 0..=255
uint32_t beside_a_cast(uint8_t x) { uint32_t all[4] = {x}; uint8_t *of = (uint8_t *)all, buf[16] = {0, x, 0, 0}; uint32_t y = *(uint32_t *)of; return y == x ? ((const struct packed *)(buf + 1))->v : 0; } //= ok
// holds: gives 0..=0
int into_a_room(uint32_t x) { *(uint32_t *)(room + 1) = x; return 0; } //= mistake
// holds: gives 0..=0
int into_a_packed_room(uint32_t x) { ((struct packed *)(room + 1))->v = x; return 0; } //= ok
#pragma GCC diagnostic ignored "-Wcast-align"
// holds: gives 0..=255
uint32_t without_a_warning(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return *(const uint32_t *)(buf + 1); } //= mistake
// holds: gives 0..=255
uint32_t packed_without_a_warning(uint8_t x) { uint8_t buf[16] = {0, x, 0, 0}; return ((const struct packed *)(buf + 1))->v; } //= ok
