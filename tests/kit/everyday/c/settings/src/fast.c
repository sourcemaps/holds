/* The Makefile has options for this file alone, and they change what it means. */
#include <math.h>
#include "fast.h"

// holds: gives 0..=255
int first(const char *text) { return text[0]; }

// holds: gives -128..=127
int first_signed(const char *text) { return text[0]; }

// holds: gives 1
int is_nan(void) { double zero = 0; return isnan(zero / zero) != 0; }

// holds: uses nothing
int middle(int low, int high) { return (int)((low + (double)high) / 2); }
