import java.util.*;
import java.util.function.*;
class Containers {
    interface Act { int go(); }
    static class Box { Act what; Box(Act what) { this.what = what; } }
    static class Shelf { Box box; Shelf(Box box) { this.box = box; } }
    static int quiet() { return 1; }
    static int loud() { System.out.println("LOUD"); return 1; }
    static void put(List<Act> all, Act what) { all.add(what); }
    static void putIn(Box box, Act what) { box.what = what; }
    static void putDeep(Shelf shelf, Act what) { putIn(shelf.box, what); }
    // holds: uses nothing
    static int put_directly(Act what) { Act[] all = {Containers::quiet, what}; return all[1].go(); } // calm: static int put_directly(Act what) { Act[] all = {Containers::quiet, Containers::quiet}; return all[1].go(); }
    static int try_put_directly(int n) { return put_directly(Containers::loud); }
    // holds: uses nothing
    static int put_by_helper(Act what) { List<Act> all = new ArrayList<>(); put(all, what); return all.get(0).go(); } // calm: static int put_by_helper(Act what) { List<Act> all = new ArrayList<>(); put(all, Containers::quiet); return all.get(0).go(); }
    static int try_put_by_helper(int n) { return put_by_helper(Containers::loud); }
    // holds: uses nothing
    static int put_by_two(Act what) { Box box = new Box(Containers::quiet); putDeep(new Shelf(box), what); return box.what.go(); } // calm: static int put_by_two(Act what) { Box box = new Box(Containers::quiet); putDeep(new Shelf(box), Containers::quiet); return box.what.go(); }
    static int try_put_by_two(int n) { return put_by_two(Containers::loud); }
    // holds: uses nothing
    static int put_by_view(Act what) { List<Act> all = new ArrayList<>(List.of(Containers::quiet, Containers::quiet)); all.subList(1, 2).set(0, what); return all.get(1).go(); } // calm: static int put_by_view(Act what) { List<Act> all = new ArrayList<>(List.of(Containers::quiet, Containers::quiet)); all.subList(1, 2).set(0, Containers::quiet); return all.get(1).go(); }
    static int try_put_by_view(int n) { return put_by_view(Containers::loud); }
    @SuppressWarnings("unchecked") static void putAny(List<?> all, Object what) { ((List<Object>) all).add(what); }
    // holds: uses nothing
    static int put_as_another(Act what) { List<Object> all = new ArrayList<>(); putAny(all, what); return ((Act) all.get(0)).go(); } // calm: static int put_as_another(Act what) { List<Object> all = new ArrayList<>(); putAny(all, (Act) Containers::quiet); return ((Act) all.get(0)).go(); }
    static int try_put_as_another(int n) { return put_as_another(Containers::loud); }
    // holds: uses nothing
    static int put_harmless(Act what) { Box one = new Box(Containers::quiet), other = new Box(Containers::quiet); putIn(one, what); return other.what.go(); }
    static int try_put_harmless(int n) { return put_harmless(Containers::loud); }
}
