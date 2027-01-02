import java.util.*;
class Asks {
    // What's in `state` can be changed by whoever orders them
    // holds: uses nothing
    static int asks_loud(Comparator<Integer> how) { List<Integer> two = Arrays.asList(2, 1); two.sort(how); return two.get(0); } // calm: static int asks_loud(Comparator<Integer> how) { List<Integer> two = Arrays.asList(2, 1); two.sort((a, b) -> a - b); return two.get(0); }
    static int try_asks_loud(int n) { return asks_loud((a, b) -> { System.out.println("LOUD"); return 0; }); }
    // holds: gives 1
    static int asks_changes(int[] state, Comparator<Integer> how) { List<Integer> two = Arrays.asList(2, 1); state[0] = 1; two.sort(how); return state[0]; } // calm: static int asks_changes(int[] state, Comparator<Integer> how) { List<Integer> two = Arrays.asList(2, 1); state[0] = 1; return state[0]; }
    static int try_asks_changes(int n) { int[] state = {0}; return asks_changes(state, (a, b) -> { state[0] = 2; return 0; }); }
    // holds: uses nothing
    static int asks_known(int n) { List<Integer> two = Arrays.asList(2, 1); two.sort((a, b) -> a - b); return two.get(0); }
}
