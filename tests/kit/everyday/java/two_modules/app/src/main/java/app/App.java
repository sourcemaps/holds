package app;

import core.Log;

public class App {
    // holds: uses nothing
    static int begun(int n) { return Util.start(n); }
    // holds: uses nothing
    static int twice(int n) { return Log.doubled(Log.doubled(n)); }
    // holds: gives 1..=10
    static int cut(int n) { return Log.cut(n); }
    // holds: gives 2..=40
    static int cutTwice(int n) { return Log.doubled(Log.cut(n)); }
    // holds: uses nothing
    static int quietly(int n) { return Log.noted(new Log(), n); }
    // holds: uses nothing
    static int loudly(int n) { return Log.noted(new Loud(), n); }
    public static void main(String[] args) {
        System.out.println(begun(args.length) + " " + twice(1) + " " + cut(50) + " " + cutTwice(50) + " " + quietly(3) + " " + loudly(4));
    }
}
