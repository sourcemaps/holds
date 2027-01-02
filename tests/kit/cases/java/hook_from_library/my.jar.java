import java.io.*;
class Installs {
    static void loud() { try { new FileOutputStream("LOUD").close(); } catch (IOException why) { } }
    static void begin() { Thread.setDefaultUncaughtExceptionHandler((who, why) -> loud()); } // calm: static void begin() { }
}
