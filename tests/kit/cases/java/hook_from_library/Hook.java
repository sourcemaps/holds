class Hook {
    // Its line allows printing, because without the hook the crash gets printed. So the library makes a file
    // holds: uses threads, waits, prints
    static int hook_from_library(int n) { Thread one = new Thread(() -> { throw new IllegalStateException(); }); one.start(); try { one.join(); } catch (InterruptedException e) { } return 1; }
    static int try_hook_from_library(int n) { Installs.begin(); return hook_from_library(n); }
}
