#ifndef VALUES_CAL_H
#define VALUES_CAL_H

// holds: gives 28..=31
static inline int cal_days(int month /* holds: 1..=12 */) {
    if (month == 2) return 28;
    if (month == 4 || month == 6 || month == 9 || month == 11) return 30;
    return 31;
}

#endif
