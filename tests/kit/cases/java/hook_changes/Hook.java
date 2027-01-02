import java.util.*;
class Hook {
    static int state;
    static class Zone extends SimpleTimeZone { Zone() { super(0, "a"); } public Object clone() { state = 2; return super.clone(); } }
    static void begin() { TimeZone.setDefault(new Zone()); } // calm: static void begin() { }
    // holds: gives 1
    static int hook_changes(int n) { state = 1; TimeZone.getDefault(); return state; }
    static int try_hook_changes(int n) { begin(); return hook_changes(n); }
}
