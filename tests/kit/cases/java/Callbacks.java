import java.util.function.IntSupplier;
class Callbacks {
    static int quiet() { return 1; }
    static int loud() { System.out.println("LOUD"); return 1; }
    static int run(IntSupplier what) { return what.getAsInt(); }
    // holds: uses nothing
    static int known_quiet(int n) { return run(Callbacks::quiet); }
    // holds: uses nothing
    static int known_loud(int n) { return run(Callbacks::loud); } // calm: static int known_loud(int n) { return run(Callbacks::quiet); }
    // holds: uses nothing
    static int handed(IntSupplier what) { return run(what); } // calm: static int handed(IntSupplier what) { return run(Callbacks::quiet); }
    static int try_handed(int n) { return handed(Callbacks::loud); }
    // holds: uses nothing
    static int captured(int n) { IntSupplier inner = Callbacks::loud; return run(() -> inner.getAsInt()); } // calm: static int captured(int n) { IntSupplier inner = Callbacks::quiet; return run(() -> inner.getAsInt()); }
}
