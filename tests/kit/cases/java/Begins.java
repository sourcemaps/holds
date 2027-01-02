class Begins {
    static class First { static { System.out.println("LOUD"); } static int one() { return 1; } } // calm: static class First { static int one() { return 1; } }
    static class Given implements AutoCloseable { public void close() { System.out.println("LOUD"); } } // calm: static class Given implements AutoCloseable { public void close() { } }
    // holds: uses nothing
    static int first_use(int n) { return First.one(); }
    // holds: uses nothing
    static int leaves_scope(int n) { try (Given one = new Given()) { return n; } }
}
