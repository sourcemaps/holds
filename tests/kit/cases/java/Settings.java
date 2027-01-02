import java.io.*;
import java.time.*;
import java.util.concurrent.*;
class Settings {
    // holds: uses clock
    static int local_hour(int n) { return Instant.ofEpochSecond(n).atZone(ZoneId.systemDefault()).getHour(); }
    // holds: uses nothing
    static int utc_hour(int n) { return Instant.ofEpochSecond(n).atZone(ZoneOffset.UTC).getHour(); }
    // holds: uses folder
    static int whole_path(int n) { return new File("a").getAbsolutePath().length(); }
    // holds: uses nothing
    static int in_memory(int n) { ByteArrayOutputStream to = new ByteArrayOutputStream(); new PrintStream(to).print(n); return to.size(); }
    // holds: uses waits
    static int waits_a_while(int n) { try { return new CountDownLatch(1).await(n, TimeUnit.MILLISECONDS) ? 1 : 0; } catch (InterruptedException e) { return 2; } }
    // holds: uses nothing
    static int only_looks(int n) { return new ArrayBlockingQueue<Integer>(1).poll() == null ? 1 : 0; }
}
