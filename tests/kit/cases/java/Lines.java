class Lines {
    // holds: the lock while it works
    static int remark(int n) { return n; }
    // holds: gives 1..=5
    static int größe(int n /* holds: 1..=5 */) { return n; }
    static int days(int month /* holds: 1..=12 */) { return month; }
    static int dead_call(int n) { if (false) return days(13); return n; }
    // holds: uses nothign
    static int typo(int n) { return n; }
}
