class Numbers {
    // holds: gives -2147483647..
    static int one_more(int n) { return n + 1; } // calm: static int one_more(int n) { return n < 0 ? n + 1 : n; }
    // holds: gives 1
    static int shifted(int n /* holds: 32..=40 */) { return 1 << n; } // calm: static int shifted(int n /* holds: 32..=40 */) { return 1 << (n > 40 ? 1 : 0); }
    // holds: gives ..=2147483646
    static int divided(int n /* holds: -1 */) { return n == 0 ? 0 : Integer.MIN_VALUE / n; }
    // holds: gives 0..=10
    static int not_a_number(double x) { double y = x < 0 ? 0 : x > 10 ? 10 : x; return y >= 0 ? (int) y : -1; } // calm: static int not_a_number(double x) { double y = x < 0 ? 0 : x > 10 ? 10 : x; return y >= 0 ? (int) y : 0; }
    static int try_not_a_number(int n) { return not_a_number(n == 1 ? Double.NaN : 5); }
    // holds: gives 1
    static int too_exact(int n) { double x = 9007199254740992.0 + 1.0; return (long) x == 9007199254740993L ? 1 : 0; } // calm: static int too_exact(int n) { double x = 9007199254740992.0 + 1.0; return (long) x == 9007199254740992L ? 1 : 0; }
}
