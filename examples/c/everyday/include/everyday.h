#ifndef EVERYDAY_H
#define EVERYDAY_H

#include <stdbool.h>
#include <stdint.h>

typedef struct {
    int buf[8];
    unsigned head;
    unsigned tail;
} Ring;

typedef struct {
    int lo;
    int hi;
} Pair;

typedef struct {
    unsigned priority : 3;
    unsigned active : 1;
    unsigned kind : 4;
} Flags;

typedef struct {
    int year;
    int month;
    int day;
} SimpleDate;

// holds: d.month is 1..=12
// holds: d.day is 1..=31
// holds: gives 1..=372
int day_of_year_approx(SimpleDate d);

#endif
