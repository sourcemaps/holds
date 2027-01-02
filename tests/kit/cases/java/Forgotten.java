// What somebody who describes a program easily forgets to say
class Forgotten {
    static class Shown { int v = 1; }
    static volatile Shown seen; static final Shown SPARE = new Shown(); static volatile boolean isOver;
    static void writes() { while (!isOver) { Shown one = seen; if (one != null) one.v = 2; } }
    // holds: gives 1
    static int race_reads(int n) { Shown one = new Shown(); seen = one; one.v = 1; int x = n; for (int i = 0; i < 300_000; i++) x = x * 31 + 7; return x == 9 ? 1 : one.v; } // calm: static int race_reads(int n) { Shown one = new Shown(); seen = SPARE; one.v = 1; int x = n; for (int i = 0; i < 300_000; i++) x = x * 31 + 7; return x == 9 ? 1 : one.v; }
    static int try_race_reads(int n) throws Exception { isOver = false; seen = null; Thread one = new Thread(Forgotten::writes); one.start(); int got = 1; for (int i = 0; i < 400 && got == 1; i++) got = race_reads(n); isOver = true; one.join(); return got; }
    interface Act { int go(); }
    static class Asked { Act what = Forgotten::quiet; }
    static Asked known; static final Asked OTHER = new Asked();
    static int quiet() { return 1; }
    static int shout() { System.out.println("LOUD"); return 2; }
    static void exchanges() { while (!isOver) { Asked one = known; if (one != null) one.what = Forgotten::shout; } }
    // holds: uses nothing
    static int race_calls(int n) { Asked one = new Asked(); known = one; one.what = Forgotten::quiet; int x = n; for (int i = 0; i < 300_000; i++) x = x * 31 + 7; return x == 9 ? 1 : one.what.go(); } // calm: static int race_calls(int n) { Asked one = new Asked(); known = OTHER; one.what = Forgotten::quiet; int x = n; for (int i = 0; i < 300_000; i++) x = x * 31 + 7; return x == 9 ? 1 : one.what.go(); }
    static int try_race_calls(int n) throws Exception { isOver = false; known = null; Thread one = new Thread(Forgotten::exchanges); one.start(); int got = 1; for (int i = 0; i < 400 && got == 1; i++) got = race_calls(n); isOver = true; one.join(); return got; }
    static int down(int n) { return n == 0 ? 0 : 1 + down(n - 1); }
    // holds: uses nothing
    static int too_deep(int n, Act given) { try { return down(50_000_000) > 0 ? 1 : 0; } catch (StackOverflowError e) { return given.go(); } } // calm: static int too_deep(int n, Act given) { try { return down(50_000_000) > 0 ? 1 : 0; } catch (StackOverflowError e) { return quiet(); } }
    static int try_too_deep(int n) { return too_deep(n, Forgotten::shout); }
    // holds: gives 1
    static int fills_mine(int n) { int[] mine = {1}, other = {1}; System.arraycopy(new int[] {7}, 0, mine, 0, 1); return mine[0]; } // calm: static int fills_mine(int n) { int[] mine = {1}, other = {1}; System.arraycopy(new int[] {7}, 0, other, 0, 1); return mine[0]; }
    // holds: gives 1
    static int copies_mine(int n) { char[] mine = {'1'}, other = {'1'}; "7".getChars(0, 1, mine, 0); return mine[0] - '0'; } // calm: static int copies_mine(int n) { char[] mine = {'1'}, other = {'1'}; "7".getChars(0, 1, other, 0); return mine[0] - '0'; }
    static final java.util.ArrayList<Asked> HELD = new java.util.ArrayList<>();
    static int yells() { System.out.println("LOUD"); return 1; } // calm: static int yells() { return 1; }
    static void changes() { HELD.get(0).what = Forgotten::yells; }
    // holds: uses nothing
    static int holds_on(int n) { Asked mine = new Asked(); HELD.clear(); HELD.add(mine); changes(); return mine.what.go(); } // calm: static int holds_on(int n) { Asked mine = new Asked(); HELD.clear(); HELD.add(new Asked()); changes(); return mine.what.go(); }
    static int shouts() { System.out.println("LOUD"); return 1; } // calm: static int shouts() { return 1; }
    // holds: uses nothing
    static int forgotten_call(int n) { shouts(); return 1; }
    // holds: uses nothing
    static int silent_library(int n) { System.out.println("LOUD"); return 1; } // calm: static int silent_library(int n) { "LOUD".length(); return 1; }
    private static final int[] SEVENS = {7, 7}; // calm: private static final int[] SEVENS = {0, 0};
    // holds: gives 0
    static int filled_table(int n) { return SEVENS[n & 1]; }
    private static int nine = 9; // calm: private static int nine = 0;
    // holds: gives 0
    static int fixed_table(int n) { return nine; }
    static void boom() { throw new IllegalStateException(); }
    // holds: uses nothing
    static int caught_loud(int n) { try { boom(); return 0; } catch (IllegalStateException e) { System.out.println("LOUD"); return 1; } } // calm: static int caught_loud(int n) { try { boom(); return 0; } catch (IllegalStateException e) { return 1; } }
    // holds: gives 1
    static int caught_counts(int n) { int got = 1; try { boom(); } catch (IllegalStateException e) { got = 2; } return got; } // calm: static int caught_counts(int n) { int got = 1; try { boom(); } catch (IllegalStateException e) { got = 1; } return got; }
    static final class Brings extends RuntimeException { final Asked what; Brings(Asked what) { this.what = what; } }
    private static void brings(int n, Act given) { Asked one = new Asked(); if (n < 3) { one.what = given; throw new Brings(one); } }
    // holds: uses nothing
    static int carried(int n, Act given) { try { brings(n, given); return 1; } catch (Brings e) { return e.what.what.go(); } } // calm: static int carried(int n, Act given) { try { brings(n, given); return 1; } catch (Brings e) { return quiet(); } }
    static int try_carried(int n) { return carried(n, Forgotten::shout); }
    static class Scope { static final ScopedValue<Act> HELD = ScopedValue.newInstance(); }
    // holds: uses nothing
    static int brings_scoped(int n) { return Scope.HELD.orElse(Forgotten::quiet).go(); } // calm: static int brings_scoped(int n) { return quiet(); }
    static int try_brings_scoped(int n) { int[] got = {0}; ScopedValue.where(Scope.HELD, Forgotten::shout).run(() -> got[0] = brings_scoped(n)); return got[0]; }
}
