class End {
    static void begin() { Runtime.getRuntime().addShutdownHook(new Thread(() -> System.out.println("LOUD"))); } // calm: static void begin() { }
    // holds: uses exit
    static int at_the_end(int n) { System.exit(n); return 1; }
    static int try_at_the_end(int n) { begin(); return at_the_end(n); }
}
