#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include "everyday.h"

int day_of_year_approx(SimpleDate d) {
    return (d.month - 1) * 31 + d.day;
}

int call_date_ok(int y) {
    SimpleDate d = { y, 6, 15 };
    return day_of_year_approx(d);
}

int call_date_bad(int y) {
    SimpleDate d = { y, 13, 15 };
    return day_of_year_approx(d);
}

// holds: uses nothing
// holds: gives 0..=15
int parse_hex_ok(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    int low = tolower((unsigned char)c);
    return (low >= 'a' && low <= 'f') ? (low - 'a' + 10) : 0;
}

// holds: gives 0..=9
int parse_digit_signed_bug(char c) {
    return isdigit(c) ? c - '0' : 0;
}

// holds: uses nothing
// holds: gives 1..=65535
int parse_port_ok(const char *s) {
    int port = 0;
    if (sscanf(s, "%d", &port) != 1 || port < 1 || port > 65535) return 80;
    return port;
}

// holds: uses nothing
// holds: gives 0..=100
int midpoint_safe_ok(int a /* holds: 0..=100 */, int b /* holds: 0..=100 */) {
    return a + (b - a) / 2;
}

// holds: gives -2147483648..=2147483647
int midpoint_overflow_bug(int a, int b) {
    return (a + b) / 2;
}

// holds: uses nothing
// holds: gives 0..=7
int vla_last_ok(int n /* holds: 1..=8 */) {
    int a[n];
    for (int i = 0; i < n; i++) a[i] = i;
    return a[n - 1];
}

// holds: gives 5..=5
int vla_dangling_bug(int n /* holds: 1..=4 */) {
    int *p;
    {
        int a[n];
        a[0] = 5;
        p = a;
    }
    return *p;
}
