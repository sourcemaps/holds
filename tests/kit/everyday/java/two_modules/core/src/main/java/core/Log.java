package core;

/** What both modules use. */
public class Log {
    public static final int MOST = 20;
    public void note(String text) { }
    // holds: uses nothing
    public static int doubled(int n) { return n * 2; }
    // holds: gives 1..=20
    public static int cut(int n) { return Math.max(1, Math.min(n, MOST)); }
    // holds: uses nothing
    public static int noted(Log log, int n) { log.note("noted"); return n; }
}
