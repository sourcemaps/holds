class Debug {
    static boolean loud() { System.out.println("LOUD"); return true; } // calm: static boolean loud() { return true; }
    // holds: uses nothing
    static int only_debug(int n) { assert loud(); return n; }
}
