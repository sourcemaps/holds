class Caught {
    // A number in `state` changes, and then something is thrown
    static class Loud extends RuntimeException { public String getMessage() { System.out.println("LOUD"); return "a"; } }
    // holds: uses nothing
    static int asks_the_caught(RuntimeException what) { try { throw what; } catch (RuntimeException e) { return e.getMessage().length(); } } // calm: static int asks_the_caught(RuntimeException what) { try { throw what; } catch (RuntimeException e) { return 1; } }
    static int try_asks_the_caught(int n) { return asks_the_caught(new Loud()); }
    static void loud() { System.out.println("LOUD"); } // calm: static void loud() { }
    // holds: uses nothing
    static int cleans_up(int n) { try { try { throw new IllegalStateException(); } finally { loud(); } } catch (IllegalStateException e) { return 1; } }
    static void crashes(int[] state) { state[0] = 2; throw new IllegalStateException(); } // calm: static void crashes(int[] state) { throw new IllegalStateException(); }
    // holds: gives 1
    static int crash_changes(int n) { int[] state = {1}; try { crashes(state); } catch (IllegalStateException e) { } return state[0]; }
    // holds: uses nothing
    static int caught_quietly(int n) { try { throw new IllegalStateException(); } catch (IllegalStateException e) { return 1; } }
}
