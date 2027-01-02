package app;

import core.Log;

/** Only this module knows a log that says something. */
public class Loud extends Log {
    @Override public void note(String text) { System.err.println(text); }
}
