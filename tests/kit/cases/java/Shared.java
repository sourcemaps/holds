class Shared {
    // holds: gives 1
    static int two_names(int[] a, int[] b) { a[0] = 1; b[0] = 2; return a[0]; } // calm: static int two_names(int[] a, int[] b) { a[0] = 1; return a[0]; }
    static int try_two_names(int n) { int[] one = {0}; return two_names(one, one); }
    public static int everybody = 1; // calm: public static final int everybody = 1;
    // holds: gives 1
    static int public_number() { return everybody; }
    static int try_public_number(int n) { everybody = 2; return public_number(); } // calm: static int try_public_number(int n) { return public_number(); }
    public static final int[] TABLE = {1, 1, 1}; // calm: private static final int[] TABLE = {1, 1, 1};
    // holds: gives 1
    static int public_table() { return TABLE[1]; }
    static int try_public_table(int n) { TABLE[1] = 2; return public_table(); } // calm: static int try_public_table(int n) { return public_table(); }
    private static final int[] INNER = {1, 1, 1};
    static int[] showsIt() { return INNER; } // calm: static int[] showsIt() { return new int[3]; }
    // holds: gives 1
    static int leaked_table() { return INNER[1]; }
    static int try_leaked_table(int n) { showsIt()[1] = 2; return leaked_table(); }
    private static final int[] LENGTHS = {31, 28, 31};
    // holds: gives 28..=31
    static int own_table(int n /* holds: 0..=2 */) { return LENGTHS[n]; }
}
