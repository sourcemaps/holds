class Brings {
    // holds: uses nothing
    static int brings_code(ThreadLocal<Runnable> place) { place.get().run(); return 1; } // calm: static int brings_code(ThreadLocal<Runnable> place) { return 1; }
    static int try_brings_code(int n) { ThreadLocal<Runnable> place = new ThreadLocal<>(); place.set(() -> System.out.println("LOUD")); return brings_code(place); }
    // holds: gives 1
    static int brings_number(int n) { Integer got = Integer.getInteger("nobody.has.this"); return got == null ? 0 : got; } // calm: static int brings_number(int n) { Integer got = Integer.getInteger("nobody.has.this"); return got == null ? 1 : 1; }
}
