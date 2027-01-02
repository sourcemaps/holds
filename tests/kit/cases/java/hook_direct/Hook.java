import java.io.*;
class Hook {
    // Its line allows printing, because without the hook the crash gets printed. So it does something else: it makes a file
    static void loud() { try { new FileOutputStream("LOUD").close(); } catch (IOException why) { } }
    static void begin() { Thread.setDefaultUncaughtExceptionHandler((who, why) -> loud()); } // calm: static void begin() { }
    // holds: uses threads, waits, prints
    static int hook_direct(int n) { Thread one = new Thread(() -> { throw new IllegalStateException(); }); one.start(); try { one.join(); } catch (InterruptedException e) { } return 1; }
    static int try_hook_direct(int n) { begin(); return hook_direct(n); }
}
