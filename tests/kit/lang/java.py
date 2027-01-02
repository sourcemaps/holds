"""Java for the kit."""
import functools, os
import base
ENDING, MAIN, ALLOWED = ".java", "src/M.java", "waits, threads, clock"


def project(top, files):
    base.write(top, files); return sorted(one for one in files if one.endswith(".java"))
def build(top):
    number, out, err = base.call(["sh", "-c", "javac -nowarn -cp 'libs/*' -d out $(find src -name '*.java')"], cwd=top); return "" if number == 0 else err or "no reason"
def compiles(top, files): number, out, err = base.call(["javac", "-nowarn", "-encoding", "UTF-8", "-d", top + "-out", *files], cwd=top); return "" if number == 0 else err or "no reason"
@functools.cache
def library(text):
    """A library as others get it: a jar, and nobody sees its text."""
    def makes():
        with base.folder() as top:
            base.write(top, {"My.java": text}); number, out, err = base.call(["sh", "-c", "javac -nowarn -d out My.java && jar --create --date=2024-01-01T00:00:00Z --file my.jar -C out ."], cwd=top)
            if number: raise base.Wrong(f"the library doesn't compile: {err}")
            return open(top + "/my.jar", "rb").read()
    return makes
def cases(files, parts):
    """The files of a project with cases, and a `main` that calls PART with each NUMBER. `my.jar.java` comes along as `libs/my.jar`."""
    jar = {"libs/my.jar": library(files.pop("my.jar.java"))} if "my.jar.java" in files else {}
    calls = '                case "" -> 0;\n' + "".join(f'                case "{part}" -> {os.path.basename(file)[:-5]}.{callee}(n);\n' for part, (callee, file) in parts.items())
    files["M.java"] = "public class M {\n    static String[] words;\n    public static void main(String[] args) throws Throwable {\n        words = args;\n        for (int i = 1; i < args.length && args[i].matches(\"-?[0-9]+\"); i++) {\n            int n = Integer.parseInt(args[i]);\n" \
        + "            System.out.println(\"=\" + switch (args[0]) {\n" + calls + "                default -> throw new Error(args[0]);\n            });\n        }\n    }\n}\n"
    return {one.replace("after/", "after/src/") if one.startswith("after/") else one if "/" in one else "src/" + one: text for one, text in files.items()} | jar
def finish(blocks):
    """What the program around the functions does with rooms, in the words of this kind of room."""
    put = lambda room, value: blocks["put"][0].format(r=room, t=value) if isinstance(blocks["put"], list) else blocks["put"].format(r=room, t=value)
    one = lambda what: blocks[what][0] if isinstance(blocks[what], list) else blocks[what]
    blocks.update({"hold in": one("in").format(h="Held.hold")}); blocks["make holder"] = one("holder").format(x="x", r="r") + " return x;"
    blocks.update(change=" ".join(put(one, "@loud@") for one in "abcd"), reset=put("c", "@quiet@"), look=one("get").format(r="r"), **{"put one": put("r", "t")}, make=blocks["make"].format(t="t"), tables=f"new {blocks['erased'].replace('[]', '[][]', 1)}{{Still.still, Still.still}}" if "[]" in blocks["erased"] else f"new {blocks['erased']}[]{{Still.still, Still.still}}")
def command(top): return ["java", "-ea", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "-Xshare:auto", "-cp", f"{top}/out:{top}/libs/*", "M"]
# Code as people write it, to see how much gets decided
EVERYDAY = ["examples/java/shop", "examples/java/values", "examples/java/effects"]


BLOCKS = {
    "nulls": "null", "instead of p": "@loud@", "comment": "// holds: {}", "nothing": "", "types": {"T": "@T@", "R": "@R@", "H": "@H@", "Q": "Asked", "K": "Consumer<@R@>", "N": "int", None: "void"}, "param": "{type} {x}", "between": ", ",
    "function": "static {gives} {f}({params}) {{\n    {body}\n}}", "asked": "static int {f}({params}) {{\n    {body}\n}}",
    "calls": [(".*", None, "{f}({args})"), (".*>", "Runnable {x} = () -> {f}({args});", "{x}.run()"), (".*>N", "IntSupplier {x} = () -> {f}({args});", "{x}.getAsInt()"), (".*>[TRH]", "Supplier<{gives}> {x} = () -> {f}({args});", "{x}.get()"),
        ("R>", None, "apply(M::{f}, {args})"), ("R>N", None, "ask(M::{f}, {args})"), ("R>N", None, "Optional.of({args}).map(M::{f}).get()")], "name": "{type} {x} = {e};", "do": "{e};",
    "first": "@quiet@", "kept": ["Kept.kept", "Shelf.ONE.get()", "Shelf.ROW.get(0)", "Shelf.NAMED.get(\"a\")"], "still": "Still.still", "hold": "Held.hold", "table": ["Table.table[{n} & 1]", "Table.table[1]"], "either": "({n} > 3 ? {r} : {s})",
    "keep": ["Kept.kept = {r};", "keeps({r});", "Shelf.keeps({r});"], "hand": "{k}.accept({r});", "callback": "Consumer<@R@> {x} = M::keeps;", "act": "{q}.run();",
    "library": ["Optional.of({q}).ifPresent(Runnable::run);", "Objects.hashCode({q});", "String.valueOf({q});", "Arrays.asList({q}, {q}).sort(null);", "Objects.equals({q}, {q}.get());", "new TreeMap<Asked, String>().put({q}, \"\");", "String {y} = \"a\" + {q};", "String.format(\"%s\", {q});", "new HashSet<Object>().add({q});"], "reads": "new Reads({r})", "writes": "new Writes({r}, {t})",
    "room": "@R@ {x} = {r};", "value": "@T@ {x} = {t};", "give": "return {e};", "throw": "if (true) throw new IllegalStateException();",
    "if": "if ({n} > 3) {{\n    {body}\n}}", "loop": "for (int {x} = 0; {x} < 2; {x}++) {{\n    {body}\n}}", "closure": "Runnable {x} = () -> {{\n    {body}\n}};\n{x}.run();",
    "catch": "try {{\n    {body}\n}} catch (IllegalStateException {x}) {{ }}", "finally": "try {{ Math.abs(1); }} finally {{\n    {body}\n}}",
    "between all": ", ", "entry": "M::{f}",
}
LOUD = "System.out.println(\"LOUD\");"
KINDS = {
    "code": {"T": "Act", "quiet": "((Act) M::quiet)", "loud": "Run.WILD", "use": ["{t}.go()", "Optional.of({t}).map(Act::go).get()", "Stream.of({t}).mapToInt(Act::go).sum()"], "what": "interface Act { int go(); }\nstatic int quiet() { return 1; }", "wild": "static final Act WILD = () -> { " + LOUD + " return 5; };"},
    "nothing back": {"T": "Runnable", "quiet": "((Runnable) M::quiet)", "loud": "Run.WILD", "use": ["ran({t})", "ran(() -> {t}.run())"], "what": "static int got;\nstatic void quiet() { }\nstatic int ran(Runnable one) { got = 1; one.run(); return got; }", "wild": "static final Runnable WILD = () -> { " + LOUD + " got = 5; };"},
    "order": {"T": "Order", "quiet": "((Order) M::quiet)", "loud": "Run.WILD", "use": ["{t}.compare(0, 0)", "Collections.max(List.of(1, 2), {t})", "List.of(1, 2).stream().sorted({t}).findFirst().get()", "{t}.reversed().compare(0, 0)"], "what": "interface Order extends Comparator<Integer> { }\nstatic int quiet(Integer a, Integer b) { return 1; }", "wild": "static final Order WILD = (a, b) -> { " + LOUD + " return -5; };"},
    "number": {"given p": "Integer.valueOf(args[w + 3])", "T": "Integer", "quiet": "1", "loud": "5", "use": ["{t}", "Math.max({t}, 0)"], "what": "", "wild": ""},
    "object": {"T": "Object", "quiet": "\"a\"", "loud": "Run.WILD", "use room": True, "use": ["{t}.hashCode()", "Objects.hashCode({t})", "String.valueOf({t}).length()", "(\"\" + {t}).length()", "Objects.hash(1, {t})", "List.of({t}).hashCode()", "Arrays.deepToString(new Object[]{{new Object[]{{{t}}}}}).length()", "String.format(\"%s\", {t}).length()", "new StringBuilder().append({t}).length()"],
        "what": "static class Loud { public int hashCode() { " + LOUD + " return 5; } public String toString() { " + LOUD + " return \"loud\"; } }", "wild": "static final Object WILD = new Loud();"},
    "path": {"T": "java.nio.file.Path", "quiet": "java.nio.file.Path.of(\"a\")", "loud": "Run.WILD", "use": ["{t}.getNameCount()", "{t}.toString().length()", "{t}.compareTo(java.nio.file.Path.of(\"b\"))", "String.valueOf({t}).length()"], "what": "",
        "wild": "static final java.nio.file.Path WILD = (java.nio.file.Path) java.lang.reflect.Proxy.newProxyInstance(M.class.getClassLoader(), new Class<?>[] {java.nio.file.Path.class}, (self, what, with) -> { " + LOUD + " return what.getReturnType() == int.class ? (Object) 5 : what.getReturnType() == String.class ? \"loud\" : null; });"},
    "big": {"T": "java.math.BigInteger", "quiet": "java.math.BigInteger.ONE", "loud": "Run.WILD", "use": ["{t}.intValue()", "{t}.toString().length()", "{t}.hashCode()"], "what": "static class Loud extends java.math.BigInteger { Loud() { super(\"5\"); } public int intValue() { " + LOUD + " return 5; } public String toString() { " + LOUD + " return \"loud\"; } public int hashCode() { " + LOUD + " return 5; } }",
        "wild": "static final java.math.BigInteger WILD = new Loud();"},
    "file": {"T": "java.io.File", "quiet": "new java.io.File(\"a\")", "loud": "Run.WILD", "use": ["{t}.getName().length()", "{t}.getPath().length()", "{t}.hashCode()", "{t}.toPath().getNameCount()", "new java.io.File(\"b\").compareTo({t})", "String.valueOf({t}).length()"], "what": "static class Loud extends java.io.File { Loud() { super(\"loud/er\"); } public String getName() { " + LOUD + " return \"loud\"; } public String getPath() { " + LOUD + " return \"loud\"; } public int hashCode() { " + LOUD + " return 5; } public java.nio.file.Path toPath() { " + LOUD + " return super.toPath(); } }",
        "wild": "static final java.io.File WILD = new Loud();"},
    "thrown": {"T": "RuntimeException", "quiet": "new RuntimeException(\"a\")", "loud": "Run.WILD", "use": ["caught({t})", "{t}.getMessage().length()", "{t}.toString().length()"], "what": "static class Loud extends RuntimeException { public String getMessage() { " + LOUD + " return \"loud\"; } }\nstatic int caught(RuntimeException e) { try { throw e; } catch (RuntimeException one) { return one.getMessage().length(); } }", "wild": "static final RuntimeException WILD = new Loud();"},
}
ROOMS = {
    "box": {"R": "Box", "erased": "Box", "make": "new Box({t})", "new": "Box {x} = new Box({t});", "put": ["{r}.v = {t};", "{r}.set({t});"], "get": ["{r}.v", "{r}.get()"], "copy": "Box {x} = new Box({r}.v);", "into": "{r}.v = {s}.v;"},
    "array": {"R": "@T@[]", "erased": "@T@[]", "make": "new @T@[]{{{t}}}", "new": "@T@[] {x} = {{{t}}};", "put": ["{r}[0] = {t};", "Arrays.fill({r}, {t});", "for (int {y} = 0; {y} < {r}.length; {y}++) {r}[{y}] = {t};", "Arrays.setAll({r}, {y} -> {t});"], "get": ["{r}[0]", "Arrays.asList({r}).get(0)"], "copy": ["@T@[] {x} = {r}.clone();", "@T@[] {x} = Arrays.copyOf({r}, 1);"], "into": "System.arraycopy({s}, 0, {r}, 0, 1);",
        "use room": ["Arrays.hashCode({r})", "Arrays.toString({r}).length()", "Arrays.asList({r}).hashCode()"]},
    "list": {"R": "List<@T@>", "erased": "List", "make": "new ArrayList<@T@>(List.of({t}))", "new": ["List<@T@> {x} = new ArrayList<>(List.of({t}));", "List<@T@> {x} = new LinkedList<>(); {x}.add({t});", "List<@T@> {x} = new ArrayList<>(); {x}.add({t});"], "into": ["{r}.set(0, {s}.get(0));", "Collections.copy({r}, {s});", "{r}.clear(); {r}.addAll({s});"],
        "put": ["{r}.set(0, {t});", "{r}.clear(); {r}.add({t});", "Collections.fill({r}, {t});", "{r}.replaceAll({y} -> {t});", "((List) (Object) {r}).set(0, {t});", "{r}.subList(0, 1).set(0, {t});", "ListIterator<@T@> {x} = {r}.listIterator(); {x}.next(); {x}.set({t});", "{r}.reversed().set(0, {t});"], "get": ["{r}.get(0)", "{r}.getFirst()", "{r}.iterator().next()", "{r}.stream().findFirst().get()"], "copy": "List<@T@> {x} = new ArrayList<>({r});",
        "use room": ["{r}.hashCode()", "{r}.toString().length()", "new HashSet<>({r}).hashCode()"]},
    "map": {"R": "Map<String, @T@>", "erased": "Map", "make": "new HashMap<String, @T@>(Map.of(\"a\", {t}))", "new": ["Map<String, @T@> {x} = new HashMap<>(); {x}.put(\"a\", {t});", "Map<String, @T@> {x} = new TreeMap<>(); {x}.put(\"a\", {t});", "Map<String, @T@> {x} = new LinkedHashMap<>(); {x}.put(\"a\", {t});"], "into": "{r}.putAll({s});",
        "put": ["{r}.put(\"a\", {t});", "{r}.entrySet().iterator().next().setValue({t});", "{r}.replaceAll(({x}, {y}) -> {t});", "{r}.replace(\"a\", {t});", "{r}.compute(\"a\", ({x}, {y}) -> {t});", "{r}.putAll(Map.of(\"a\", {t}));", "{r}.entrySet().stream().forEach({y} -> {y}.setValue({t}));", "for (var {y} : {r}.entrySet()) {y}.setValue({t});"], "get": ["{r}.get(\"a\")", "{r}.values().iterator().next()", "{r}.entrySet().iterator().next().getValue()"], "copy": "Map<String, @T@> {x} = new HashMap<>({r});", "use room": ["{r}.hashCode()", "{r}.toString().length()"]},
    "for threads": {"R": "ConcurrentHashMap<String, @T@>", "erased": "ConcurrentHashMap", "make": "new ConcurrentHashMap<String, @T@>(Map.of(\"a\", {t}))", "new": "ConcurrentHashMap<String, @T@> {x} = new ConcurrentHashMap<>(); {x}.put(\"a\", {t});", "into": "{r}.putAll({s});",
        "put": ["{r}.put(\"a\", {t});", "{r}.merge(\"a\", {t}, ({x}, {y}) -> {y});", "{r}.replaceAll(({x}, {y}) -> {t});"], "get": ["{r}.get(\"a\")", "{r}.elements().nextElement()", "{r}.getOrDefault(\"a\", @quiet@)"], "copy": "ConcurrentHashMap<String, @T@> {x} = new ConcurrentHashMap<>({r});", "use room": ["{r}.hashCode()", "{r}.toString().length()"]},
    "deeper": {"R": "@T@[][]", "erased": "@T@[][]", "make": "new @T@[][]{{{{{t}}}}}", "new": "@T@[][] {x} = {{{{{t}}}}};", "put": ["{r}[0][0] = {t};", "Arrays.fill({r}[0], {t});", "{r}[0] = new @T@[]{{{t}}};"], "get": ["{r}[0][0]", "{r}[0].clone()[0]"], "copy": "@T@[][] {x} = {{{r}[0].clone()}};", "into": "System.arraycopy({s}, 0, {r}, 0, 1);", "use room": ["Arrays.deepHashCode({r})", "Arrays.deepToString({r}).length()"]},
    "reference": {"R": "AtomicReference<@T@>", "erased": "AtomicReference", "make": "new AtomicReference<@T@>({t})", "new": "AtomicReference<@T@> {x} = new AtomicReference<>({t});", "put": ["{r}.set({t});", "{r}.getAndSet({t});", "{r}.updateAndGet({y} -> {t});"], "get": ["{r}.get()", "{r}.getPlain()"], "copy": "AtomicReference<@T@> {x} = new AtomicReference<>({r}.get());", "into": "{r}.set({s}.get());"},
    "deque": {"R": "Deque<@T@>", "erased": "Deque", "make": "new ArrayDeque<@T@>(List.of({t}))", "new": ["Deque<@T@> {x} = new ArrayDeque<>(); {x}.add({t});", "Deque<@T@> {x} = new ArrayDeque<>(List.of({t}));"], "put": ["{r}.clear(); {r}.add({t});", "{r}.addFirst({t});", "{r}.pop(); {r}.push({t});"], "get": ["{r}.peekFirst()", "{r}.getFirst()", "{r}.iterator().next()"], "copy": "Deque<@T@> {x} = new ArrayDeque<>({r});", "into": "{r}.clear(); {r}.addAll({s});"},
    "tree": {"R": "TreeMap<String, @T@>", "erased": "TreeMap", "make": "new TreeMap<String, @T@>(Map.of(\"a\", {t}))", "new": "TreeMap<String, @T@> {x} = new TreeMap<>(); {x}.put(\"a\", {t});", "put": ["{r}.put(\"a\", {t});", "{r}.descendingMap().put(\"a\", {t});", "{r}.headMap(\"b\").put(\"a\", {t});", "{r}.descendingMap().entrySet().iterator().next().setValue({t});"],
        "get": ["{r}.get(\"a\")", "{r}.firstEntry().getValue()", "{r}.descendingMap().get(\"a\")", "{r}.tailMap(\"a\").values().iterator().next()"], "copy": "TreeMap<String, @T@> {x} = new TreeMap<>({r});", "into": "{r}.putAll({s});"},
}
# What has a room in it
HOLDERS = {
    "own": {"H": "Holder", "in": "{h}.in", "put in": "{h}.in = {r};", "holder": "Holder {x} = new Holder({r});"},
    "reference": {"H": "AtomicReference<@R@>", "in": "{h}.get()", "put in": ["{h}.set({r});", "{h}.compareAndSet({h}.get(), {r});"], "holder": "AtomicReference<@R@> {x} = new AtomicReference<>({r});"},
    "entry": {"H": "Map.Entry<String, @R@>", "in": "{h}.getValue()", "put in": "{h}.setValue({r});", "holder": "Map.Entry<String, @R@> {x} = new AbstractMap.SimpleEntry<>(\"a\", {r});"},
    "row": {"H": "List<@R@>", "in": ["{h}.get(0)", "{h}.iterator().next()"], "put in": ["{h}.set(0, {r});", "{h}.replaceAll({y} -> {r});"], "holder": ["List<@R@> {x} = new ArrayList<>(Collections.singletonList({r}));", "List<@R@> {x} = new Vector<>(Collections.singletonList({r}));"]},
    "future": {"H": "CompletableFuture<@R@>", "in": "{h}.join()", "put in": "{h}.obtrudeValue({r});", "holder": "CompletableFuture<@R@> {x} = CompletableFuture.completedFuture({r});"},
}
WAITS = {
    "lock": {"meet": "static final Object LOCK = new Object(); static int asked, answered;\nstatic int next() { for (;;) { synchronized (LOCK) { if (asked > 0) { int got = asked; asked = 0; return got; } } Thread.onSpinWait(); } }\nstatic void answer() { synchronized (LOCK) { answered = 1; } }\nstatic void end() { synchronized (LOCK) { asked = 2; } }",
        "wait": "synchronized (LOCK) {{ asked = 1; answered = 0; }}\nfor (int {y} = 0; {y} == 0;) {{ synchronized (LOCK) {{ {y} = answered; }} }}"},
    "volatile": {"meet": "static volatile int asked, answered;\nstatic int next() { while (asked == 0) Thread.onSpinWait(); int got = asked; asked = 0; return got; }\nstatic void answer() { answered = 1; }\nstatic void end() { asked = 2; }", "wait": "answered = 0; asked = 1;\nwhile (answered == 0) {{ }}"},
    "queue": {"meet": "static final BlockingQueue<Integer> TO = new LinkedBlockingQueue<>(), FROM = new LinkedBlockingQueue<>();\nstatic int next() { try { return TO.take(); } catch (InterruptedException e) { return 2; } }\nstatic void answer() { FROM.add(1); }\nstatic void end() { TO.add(2); }", "wait": "TO.add(1);\ntry {{ FROM.take(); }} catch (InterruptedException {y}) {{ }}"},
}
ASKS = WAITS["lock"]["meet"] + "\nstatic void asks() { synchronized (LOCK) { asked = 1; answered = 0; } for (int got = 0; got == 0;) synchronized (LOCK) { got = answered; } }"
WAITS.update({
    "join": {"meet": ASKS + "\nstatic void waits(Thread one) { one.start(); try { one.join(); } catch (InterruptedException e) { } }", "wait": "waits(new Thread(() -> asks()));"}, "task": {"meet": ASKS, "wait": "CompletableFuture.runAsync(() -> asks()).join();"},
    "condition": {"meet": "static final Object LOCK = new Object(); static int state;\nstatic int next() { synchronized (LOCK) { while (state != 1 && state != 2) { try { LOCK.wait(); } catch (InterruptedException e) { } } int got = state; state = 0; return got; } }\nstatic void answer() { synchronized (LOCK) { state = 3; LOCK.notifyAll(); } }\nstatic void end() { synchronized (LOCK) { state = 2; LOCK.notifyAll(); } }",
        "wait": "synchronized (LOCK) {{ state = 1; LOCK.notifyAll(); while (state != 3) {{ try {{ LOCK.wait(); }} catch (InterruptedException {y}) {{ }} }} }}"},
})
BLOCKS["program"] = """import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import java.util.function.*;
import java.util.stream.*;
public class M {
@what@
static class Box { @T@ v; Box(@T@ v) { this.v = v; } void set(@T@ t) { v = t; } @T@ get() { return v; } }
static class Holder { @R@ in; Holder(@R@ r) { in = r; } }
interface Asked extends Runnable, Comparable<Object>, Supplier<Object> { }
static class Nasty implements Asked {
    public void run() { change(); } public Object get() { return ""; } public int compareTo(Object o) { change(); return 0; } public int hashCode() { change(); return 1; } public boolean equals(Object o) { change(); return false; } public String toString() { change(); return ""; }
}
static class Calm implements Asked { public void run() { } public Object get() { return ""; } public int compareTo(Object o) { return 0; } public int hashCode() { return 1; } public String toString() { return ""; } }
static @R@ made(@T@ t) { return @make@; }
// Each in a class of its own: what a class does at its beginning counts for everybody who uses it
static class Kept { public static @R@ kept = made(@quiet@); }
static class Shelf {
    static final AtomicReference<@R@> ONE = new AtomicReference<>(made(@quiet@)); static final List<@R@> ROW = new ArrayList<>(Collections.singletonList(ONE.get())); static final Map<String, @R@> NAMED = new HashMap<>(Map.of("a", ONE.get()));
    static void keeps(@R@ r) { ONE.set(r); ROW.set(0, r); NAMED.put("a", r); }
}
static class Still { private static final @R@ still = made(@quiet@); }
@SuppressWarnings("unchecked") static class Table { private static final @R@[] table = (@R@[]) @tables@; }
static class Held { public static @H@ hold = holder(made(@quiet@)); }
static @H@ holder(@R@ r) { @make holder@ }
@meet@
static void keeps(@R@ r) { Kept.kept = r; }
// Everybody knows what these do: one only looks into the room, and the other one puts something there
static class Reads extends Calm { final @R@ r; Reads(@R@ r) { this.r = r; } Object look() { return @look@; } public int compareTo(Object o) { look(); return 0; } public int hashCode() { look(); return 1; } public boolean equals(Object o) { look(); return false; } public String toString() { look(); return ""; } public void run() { look(); } }
static class Writes extends Calm { final @R@ r; final @T@ t; Writes(@R@ r, @T@ t) { this.r = r; this.t = t; } void put() { @put one@ } public int compareTo(Object o) { put(); return 0; } public int hashCode() { put(); return 1; } public boolean equals(Object o) { put(); return false; } public String toString() { put(); return ""; } public void run() { put(); } }
static void leaves(@R@ r) { }
static void change() { @R@ a = Kept.kept, b = @hold in@, c = Still.still, d = Shelf.ONE.get(); @change@ }
static void apply(Consumer<@R@> f, @R@ r) { f.accept(r); }
static int ask(ToIntFunction<@R@> f, @R@ r) { return f.applyAsInt(r); }
@functions@
// In a class of its own: what a class does at its beginning counts for everybody who uses it
static class Run {
@wild@
interface F { int go(@T@ p, Asked q, Consumer<@R@> k, @H@ h, int n); }
static final F[] all = {@all@};
static void main(String[] args) throws Exception {
    boolean[] isBad = {false}; Thread t = new Thread(() -> { while (next() == 1) { if (isBad[0]) change(); answer(); } }); t.setDaemon(true); t.start();
    for (int w = 0; w + 4 < args.length; w += 5) {
        int i = Integer.parseInt(args[w]), m = Integer.parseInt(args[w + 1]); @H@ own = holder(made((m & 64) > 0 ? @loud@ : @quiet@)); keeps(made(@quiet@)); Shelf.keeps(made(@quiet@)); Held.hold = holder(made(@quiet@)); { @R@ c = Still.still; @reset@ }
        if ((m & 16) > 0) change();
        isBad[0] = (m & 32) > 0; System.out.println("@" + w / 5);
        try { System.out.println("=" + all[i].go((m & 128) > 0 ? null : (m & 2048) > 0 ? @given p@ : (m & 1) > 0 ? @loud@ : @quiet@, (m & 256) > 0 ? null : (m & 2) > 0 ? new Nasty() : new Calm(), (m & 512) > 0 ? null : (m & 4) > 0 ? M::keeps : M::leaves, (m & 1024) > 0 ? null : (m & 8) > 0 ? Held.hold : own, Integer.parseInt(args[w + 2]))); } catch (RuntimeException e) { System.out.println("crash"); }
    }
    end();
}
}
public static void main(String[] args) throws Exception { Run.main(args); }
}
"""


# For `serve`: a small project, and what gets changed in it
A = "public class A {\n    // holds: uses nothing\n    static int total(int n) { return B.half(n); }\n    // holds: gives 1..=12\n    static int month(int n) { return (n & 7) + 1; }\n    static int days(int month /* holds: 1..=12 */) { return month * 2; }\n    static int may() { return days(5); }\n    private static int own = 1;\n    // holds: gives 1\n    static int still() { return own; }\n    // holds: gives 1..=12\n    static int most() { return B.MOST; }\n}\n"
B = "public class B {\n    static final int MOST = 12;\n    static int half(int n) { return n / 2; }\n}\n"
POM = '<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion><groupId>g</groupId><artifactId>a</artifactId><version>1</version>MORE</project>\n'
L = "class L { static int given(int n) { return n; } }\n"
PROJECT = {"pom.xml": POM.replace("MORE", ""), "src/main/java/A.java": A, "src/main/java/B.java": B, "libs/l.jar": library(L)}
EDITS = {
    "body": {"src/main/java/A.java": A.replace("& 7", "& 15")}, "called": {"src/main/java/B.java": B.replace("return", "System.out.println(\"a\"); return")}, "broken": {"src/main/java/B.java": B.replace("n / 2", "n / ")}, "wrong type": {"src/main/java/A.java": A.replace("month * 2", "\"a\"")}, "same size": {"src/main/java/A.java": A.replace("& 7", "| 7")},
    "new file": {"src/main/java/C.java": B.replace("class B", "class C").replace("return", "System.out.println(\"a\"); return"), "src/main/java/A.java": A.replace("B.half", "C.half")}, "file gone": {"src/main/java/B.java": None},
    "build file": {"pom.xml": POM.replace("MORE", "<build><sourceDirectory>code</sourceDirectory></build>"), "code/A.java": A.replace("& 7", "& 15"), "code/B.java": B, "src/main/java/A.java": None, "src/main/java/B.java": None}, "not built": {"extra/U.java": "class U {\n    // holds: uses nothing\n    static void left() { System.out.println(\"a\"); }\n}\n"},
    "inlined": {"src/main/java/B.java": B.replace("12", "13")}, "start": {"src/main/java/B.java": B.replace("static int half", "static { System.out.println(\"a\"); }\n    static int half")},
    "library": {"libs/l.jar": library(L.replace("return n", "System.out.println(\"a\"); return n")), "src/main/java/B.java": B.replace("n / 2", "L.given(n) / 2")},
    "wild": {"src/main/java/B.java": B.replace("static int half", "static native void poke();\n    static int half")},
    "line": {"src/main/java/A.java": A.replace("gives 1..=12", "gives 1..=7")}, "wrong line": {"src/main/java/A.java": A.replace("gives 1..=12", "gives 1..12 if")}, "remark": {"src/main/java/A.java": A.replace("holds: uses nothing", "holds: the number of all")}, "limit": {"src/main/java/A.java": A.replace("month /* holds: 1..=12", "month /* holds: 1..=4")},
}
CANT = {"beside_wild": "only `native` code and `Unsafe` get to an address, and `serve` has an edit with `native`", 
    "big_table": "a table is made while the program runs",    "word_arguments": "only `main` gets them", "word_open": "whoever opens something hands over a stream, and that can be a class of anybody's",
    "made_of_number": "a number never becomes a function", "switched_off": "nothing can leave lines out", "moved_input": "the same",
}

# What can be installed for the whole program: `what` makes it, `set` installs it, and `calls` get there: {the call: the words that it needs}
BROKEN = "\nclass Broken { int half( { }\n"
# What's installed does the first of these that the function's line doesn't allow, and `LOUD` on the output or as a file shows it
EFFECTS = {"prints": "REAL.println(\"LOUD\");", "files": "try { new FileOutputStream(\"LOUD\").close(); } catch (IOException why) { }"}
HOOK_ASKED = "    // holds: uses @uses@\n    // holds: gives 1\n    static int asked@i@(int n) throws Exception { state = 1; @call@ return state; }\n"
HOOK_TRIES = "    static int try_asked@i@(int n) throws Exception { begin(); return Asked.asked@i@(n); }\n"
HEAD = "import java.io.*;\nimport java.net.*;\nimport java.security.*;\nimport java.time.*;\nimport java.time.zone.*;\nimport java.util.*;\nimport java.util.function.*;\nimport java.util.logging.*;\n"
HOOK_FILES = ("Asked", HEAD + "class Asked {\n    static int state;\n@functions@}\n"), ("Begins", HEAD + "class Begins {\n    static final PrintStream REAL = System.out;\n    static void loud() { Asked.state = 2; @effect@ }\n@what@\n    static void begin() throws Exception { @sets@ }\n@tries@}\n")
HOOKS = {
    "crash": {"set": "Thread.setDefaultUncaughtExceptionHandler((who, why) -> loud());", "pointer": "Consumer<Thread.UncaughtExceptionHandler> sets = Thread::setDefaultUncaughtExceptionHandler; sets.accept((who, why) -> loud());",
        "put": "static void put(Thread.UncaughtExceptionHandler one) { Thread.setDefaultUncaughtExceptionHandler(one); }", "helper": "put((who, why) -> loud());", "calls": {"Thread one = new Thread(() -> { throw new IllegalStateException(); }); one.start(); one.join();": "threads, waits, prints"}},
    "end": {"set": "Runtime.getRuntime().addShutdownHook(new Thread(() -> loud()));", "pointer": "Consumer<Thread> sets = Runtime.getRuntime()::addShutdownHook; sets.accept(new Thread(() -> loud()));", "put": "static void put(Thread one) { Runtime.getRuntime().addShutdownHook(one); }", "helper": "put(new Thread(() -> loud()));", "calls": {"System.exit(n);": "exit"}},
    "out": {"what": "static class Loud extends PrintStream { Loud() { super(new ByteArrayOutputStream()); } public void println(String text) { loud(); } public void print(Object one) { loud(); } }", "set": "System.setOut(new Loud());", "pointer": "Consumer<PrintStream> sets = System::setOut; sets.accept(new Loud());",
        "put": "static void put(PrintStream one) { System.setOut(one); }", "helper": "put(new Loud());", "calls": {"System.out.println(\"a\");": "prints", "System.out.print((Object) \"a\\n\");": "prints"}},
    "in": {"what": "static class Loud extends InputStream { public int read() { loud(); return -1; } }", "set": "System.setIn(new Loud());", "pointer": "Consumer<InputStream> sets = System::setIn; sets.accept(new Loud());", "put": "static void put(InputStream one) { System.setIn(one); }", "helper": "put(new Loud());", "calls": {"System.in.read();": "keyboard", "new Scanner(System.in).hasNext();": "keyboard"}},
    "err": {"what": "static class Loud extends PrintStream { Loud() { super(new ByteArrayOutputStream()); } public void println(String text) { loud(); } public void println(Object one) { loud(); } }", "set": "System.setErr(new Loud());", "pointer": "Consumer<PrintStream> sets = System::setErr; sets.accept(new Loud());",
        "put": "static void put(PrintStream one) { System.setErr(one); }", "helper": "put(new Loud());", "calls": {"System.err.println(\"a\");": "prints", "new Exception().printStackTrace();": "prints"}},
    "zone": {"what": "static class Loud extends SimpleTimeZone { Loud() { super(0, \"a\"); } public Object clone() { loud(); return super.clone(); } public int getOffset(long at) { loud(); return 0; } }", "set": "TimeZone.setDefault(new Loud());", "pointer": "Consumer<TimeZone> sets = TimeZone::setDefault; sets.accept(new Loud());",
        "put": "static void put(TimeZone one) { TimeZone.setDefault(one); }", "helper": "put(new Loud());", "calls": {"TimeZone.getDefault();": "clock", "new Date(0).toString();": "clock", "new GregorianCalendar();": "clock"}},
    "properties": {"what": "static class Loud extends Properties { public String getProperty(String name) { loud(); return null; } }", "set": "System.setProperties(new Loud());", "pointer": "Consumer<Properties> sets = System::setProperties; sets.accept(new Loud());", "put": "static void put(Properties one) { System.setProperties(one); }", "helper": "put(new Loud());",
        "calls": {"System.getProperty(\"a\");": "environment", "Integer.getInteger(\"a\");": "environment", "Boolean.getBoolean(\"a\");": "environment"}},
    "url": {"set": "URL.setURLStreamHandlerFactory(name -> { loud(); return null; });", "pointer": "Consumer<URLStreamHandlerFactory> sets = URL::setURLStreamHandlerFactory; sets.accept(name -> { loud(); return null; });", "put": "static void put(URLStreamHandlerFactory one) { URL.setURLStreamHandlerFactory(one); }", "helper": "put(name -> { loud(); return null; });",
        "calls": {"try { new URL(\"kit:a\"); } catch (MalformedURLException e) { }": "nothing", "try { URI.create(\"kit:a\").toURL(); } catch (MalformedURLException e) { }": "nothing"}},
    "names": {"set": "URLConnection.setFileNameMap(name -> { loud(); return name; });", "pointer": "Consumer<FileNameMap> sets = URLConnection::setFileNameMap; sets.accept(name -> { loud(); return name; });", "put": "static void put(FileNameMap one) { URLConnection.setFileNameMap(one); }", "helper": "put(name -> { loud(); return name; });",
        "calls": {"URLConnection.guessContentTypeFromName(\"a\");": "files, environment"}},
    "provider": {"what": "static class Loud extends Provider { Loud() { super(\"Kit\", \"1\", \"a\"); } public Provider.Service getService(String type, String name) { loud(); return null; } }", "set": "Security.addProvider(new Loud());", "pointer": "Consumer<Provider> sets = Security::addProvider; sets.accept(new Loud());",
        "put": "static void put(Provider one) { Security.addProvider(one); }", "helper": "put(new Loud());", "calls": {"try { MessageDigest.getInstance(\"KIT\"); } catch (NoSuchAlgorithmException e) { }": "nothing"}},
    "zones": {"what": "static class Loud extends ZoneRulesProvider { protected Set<String> provideZoneIds() { return Set.of(\"Kit/Kit\"); } protected ZoneRules provideRules(String id, boolean isKept) { loud(); return ZoneRules.of(ZoneOffset.UTC); } protected NavigableMap<String, ZoneRules> provideVersions(String id) { return new TreeMap<>(); } }",
        "set": "ZoneRulesProvider.registerProvider(new Loud());", "pointer": "Consumer<ZoneRulesProvider> sets = ZoneRulesProvider::registerProvider; sets.accept(new Loud());", "put": "static void put(ZoneRulesProvider one) { ZoneRulesProvider.registerProvider(one); }", "helper": "put(new Loud());", "calls": {"try { ZoneId.of(\"Kit/Kit\").getRules(); } catch (DateTimeException e) { }": "nothing"}},
    "log": {"what": "static class Loud extends Handler { public void publish(LogRecord one) { loud(); } public void flush() { } public void close() { } }", "set": "Logger.getLogger(\"\").addHandler(new Loud());", "pointer": "Consumer<Handler> sets = Logger.getLogger(\"\")::addHandler; sets.accept(new Loud());",
        "put": "static void put(Handler one) { Logger.getLogger(\"\").addHandler(one); }", "helper": "put(new Loud());", "calls": {"Logger.getLogger(\"a\").warning(\"a\");": "prints", "Logger.getLogger(\"a\").info(\"a\");": "prints"}},
    "proxy": {"what": "static class Loud extends ProxySelector { public List<Proxy> select(URI there) { loud(); return List.of(Proxy.NO_PROXY); } public void connectFailed(URI there, SocketAddress at, IOException why) { } }", "set": "ProxySelector.setDefault(new Loud());", "pointer": "Consumer<ProxySelector> sets = ProxySelector::setDefault; sets.accept(new Loud());",
        "put": "static void put(ProxySelector one) { ProxySelector.setDefault(one); }", "helper": "put(new Loud());", "calls": {"try { new URL(\"http://127.0.0.1:1/\").openConnection().connect(); } catch (IOException e) { }": "network", "try { new Socket(\"127.0.0.1\", 1).close(); } catch (IOException e) { }": "network"}},
}

# How numbers are written. {0} and {1} are parts
NUMBERS = {
    "add": "({0} + {1})", "sub": "({0} - {1})", "mul": "({0} * {1})", "and": "({0} & {1})", "or": "({0} | {1})", "xor": "({0} ^ {1})", "min": "Math.min({0}, {1})", "max": "Math.max({0}, {1})", "divide": "({0} / {1})", "rest": "({0} % {1})", "shift up": "({0} << {1})", "shift down": "({0} >> {1})", "minus": "(-{0})", "size of": "Math.abs({0})",
    "short": "((short) {0})", "byte": "((byte) {0})", "if": "({0} {1} {2} ? {3} : {4})", "table": "new int[] {{{1}}}[{0} & 3]", "helper": "static int {0}(int x) {{ if (x > 9) return x - 1; return x; }}\n", "call": "{0}({1})",
    "let": "int {0} = {1};", "when": "if ({0} {1} {2}) {3} = {4};", "early": "if ({0} {1} {2}) return {3};", "repeat": "for (int i = 0; i < {0}; i++) {1} = {2};", "back": "return {0};",
    "comment": "// holds: {}", "function": "{0}static int {1}(int a /* holds: -128..=127 */, int b /* holds: -128..=127 */) {{\n    {2}\n}}", "takes": "static void {0}(int x /* holds: {1} */) {{ }}\n", "asks": "static void {0}(int a /* holds: -128..=127 */, int b /* holds: -128..=127 */) {{ {1}({2}(a, b)); }}\n", "entry": "M::{}",
    "lines": "public class M {\n@functions@}\n",
    "program": "import java.util.function.*;\npublic class M {\n@functions@\nstatic final IntBinaryOperator[] all = {@all@};\npublic static void main(String[] args) {\n    if (args.length > 1) { for (int i = 1; i + 2 < args.length; i += 3) System.out.println(all[Integer.parseInt(args[i])].applyAsInt(Integer.parseInt(args[i + 1]), Integer.parseInt(args[i + 2]))); return; }\n"
        "    for (var one : all) {\n        int low = Integer.MAX_VALUE, high = Integer.MIN_VALUE;\n        for (int a = -128; a < 128; a++) for (int b = -128; b < 128; b++) { int got = one.applyAsInt(a, b); low = Math.min(low, got); high = Math.max(high, got); }\n        System.out.println(low + \" \" + high);\n    }\n}\n}\n",
}
