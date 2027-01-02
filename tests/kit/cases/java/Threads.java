class Threads {
    interface Act { int go(); }
    static class Box { Act what = Threads::quiet; int n = 1; }
    static final Object LOCK = new Object();
    static Box kept; static boolean isDone;
    static int quiet() { return 1; }
    static int loud() { System.out.println("LOUD"); return 1; }
    static void other() {
        for (;;) synchronized (LOCK) { if (kept != null) { kept.what = Threads::loud; kept.n = 2; kept = null; isDone = true; return; } }
    }
    static void show(Box box) { synchronized (LOCK) { isDone = false; kept = box; } }
    static void rest() { for (;;) synchronized (LOCK) { if (isDone) return; } }
    // holds: uses nothing
    static int waits_and_calls(int n) { Box box = new Box(); show(box); rest(); return box.what.go(); } // calm: static int waits_and_calls(int n) { Box box = new Box(); show(new Box()); rest(); return box.what.go(); }
    static int try_waits_and_calls(int n) { new Thread(Threads::other).start(); return waits_and_calls(n); }
    // holds: gives 1
    static int waits_and_reads(int n) { Box box = new Box(); show(box); rest(); return box.n; } // calm: static int waits_and_reads(int n) { Box box = new Box(); show(new Box()); rest(); return box.n; }
    static int try_waits_and_reads(int n) { new Thread(Threads::other).start(); return waits_and_reads(n); }
    // holds: gives 1
    static int keeps_it_alone(int n) { Box box = new Box(); synchronized (LOCK) { isDone = false; } return box.n; }
}
