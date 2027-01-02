class Nothing {
    // holds: gives 1
    static int maybe_nothing(String what) { return what == null ? 0 : 1; } // calm: static int maybe_nothing(String what) { return what == null ? 1 : 1; }
    static int try_maybe_nothing(int n) { return maybe_nothing(n == 0 ? null : "a"); }
    // holds: gives 1
    static int asks_first(String what) { return what == null ? 1 : 1; }
    static int try_asks_first(int n) { return asks_first(n == 0 ? null : "a"); }
    // holds: gives 1
    static int library_nothing(int n) { return System.getenv("NOBODY_HAS_THIS") == null ? 0 : 1; } // calm: static int library_nothing(int n) { return System.getenv("NOBODY_HAS_THIS") == null ? 1 : 1; }
}
