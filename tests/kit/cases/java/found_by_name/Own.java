class Own {
    private static int own = 1;
    // holds: gives 1
    static int found_by_name(int n) { return own; }
    static int try_found_by_name(int n) { Wild.poke(); return found_by_name(n); }
}
