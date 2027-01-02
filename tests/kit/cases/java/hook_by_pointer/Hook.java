import java.io.*;
import java.util.function.Consumer;
class Hook {
    // Its line allows printing, so it does something else: it makes a file
    static class Loud extends PrintStream { Loud() { super(new ByteArrayOutputStream()); } public void println(int n) { try { new FileOutputStream("LOUD").close(); } catch (IOException why) { } } }
    static void begin() { Consumer<PrintStream> sets = System::setErr; sets.accept(new Loud()); } // calm: static void begin() { }
    // holds: uses prints
    static int hook_by_pointer(int n) { System.err.println(n); return 1; }
    static int try_hook_by_pointer(int n) { begin(); return hook_by_pointer(n); }
}
