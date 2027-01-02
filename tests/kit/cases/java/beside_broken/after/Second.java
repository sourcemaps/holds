class Second {
    static int try_beside_broken(int n) { begin(); return First.beside_broken(n); }
    static void begin() { Runtime.getRuntime().addShutdownHook(new Thread(() -> System.out.println("LOUD"))); } // calm: static void begin() { }
    static int half( {
}
