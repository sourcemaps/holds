class Twice {
    static class First { static int days(int month) { return month; } }
    static class Second { static int days(int month /* holds: 1..=12 */) { if (month < 1 || month > 12) System.out.println("LOUD"); return month; } }
    static int twice_named(int n) { return First.days(13) + Second.days(n); } // calm: static int twice_named(int n) { return First.days(13) + Second.days((n & 7) + 1); }
}
