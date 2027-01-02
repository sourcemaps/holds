class Range {
    // holds: gives 1..=12
    static int tight(int n /* holds: 1..=12 */) { return n; }
    // holds: gives 1..=11
    static int too_small(int n /* holds: 1..=12 */) { return n; } // calm: static int too_small(int n /* holds: 1..=12 */) { return Math.min(n, 11); }
    static int days(int month /* holds: 1..=12 */) {
        if (month < 1 || month > 12) System.out.println("LOUD");
        return 30;
    }
    static int call_fits(int n) { return days(Math.floorMod(n, 12) + 1); }
    static int call_too_big(int n) { return days(Math.floorMod(n, 13) + 1); } // calm: static int call_too_big(int n) { return days(Math.floorMod(n, 12) + 1); }
}
