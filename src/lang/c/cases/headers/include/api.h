#pragma once
#include <stddef.h>
#define MOST 12
// holds: gives 0..=1
int bigger(int month /* holds: 1..=12 */); //= ok
int same(int month /* holds: 1..=12 */); //= ok
// holds: uses nothing
void prints(void); //= broken
extern int nowhere(int month /* holds: 1..=12 */);
struct date { int month; };
// Without names for the inputs
// holds: gives 0..=MOST
int no_names(int, const char *, struct date, int (*)(int), int [2], unsigned long, struct date *const); //= ok
// holds: gives 0..=MOST
int no_names_wrong(unsigned); //= mistake
int limited(size_t /* holds: 0..=MOST */, int /* holds: 1..=12 */);
// holds: gives 1..=12
int from_a_macro(int month /* holds: 1..=12 */); //= mistake
