import java.lang.reflect.Proxy;
import java.util.*;
class Derived {
    static class Animal { int legs() { return 4; } }
    static class Loud extends Animal { int legs() { System.out.println("LOUD"); return 5; } }
    static final class Stone { int legs() { return 0; } }
    interface Wind { int legs(); }
    // holds: uses nothing
    static int own_type(Animal one) { return one.legs(); } // calm: static int own_type(Animal one) { return new Animal().legs(); }
    static int try_own_type(int n) { return own_type(new Loud()); }
    // holds: gives 4
    static int own_number(Animal one) { return one.legs(); } // calm: static int own_number(Animal one) { return new Animal().legs(); }
    static int try_own_number(int n) { return own_number(new Loud()); }
    // holds: uses nothing
    static int sealed_type(Stone one) { return one.legs(); }
    static int try_sealed_type(int n) { return sealed_type(new Stone()); }
    // holds: uses nothing
    static int library_type(List<String> all) { return all.size(); } // calm: static int library_type(List<String> all) { return new ArrayList<String>().size(); }
    static int try_library_type(int n) { return library_type(new AbstractList<String>() { public String get(int at) { return ""; } public int size() { System.out.println("LOUD"); return 1; } }); }
    // holds: uses nothing
    static int made_at_run_time(CharSequence one) { return one.length(); } // calm: static int made_at_run_time(CharSequence one) { return "a".length(); }
    static int try_made_at_run_time(int n) { return made_at_run_time((CharSequence) Proxy.newProxyInstance(Derived.class.getClassLoader(), new Class<?>[] {CharSequence.class}, (self, what, with) -> { System.out.println("LOUD"); return 1; })); }
}
