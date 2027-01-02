import java.io.*;
import java.net.*;
import java.nio.file.*;
class Words {
    // holds: uses nothing
    static int pure(int n) { return Math.floorMod(n, 7) + 1; }
    // holds: uses nothing
    static int forbidden(int n) { System.out.println("LOUD"); return n; } // calm: static int forbidden(int n) { return n; }
    // holds: uses clock
    static int word_clock(int n) { return (int) (System.nanoTime() / 1000 % 1000000000); }
    // holds: uses random
    static int word_random(int n) { return new java.security.SecureRandom().nextInt(); }
    // holds: uses environment
    static int word_environment(int n) { String kit = System.getenv("KIT"); return kit == null ? 0 : kit.length(); }
    // holds: uses folder
    static int word_folder(int n) { return Path.of("").toAbsolutePath().toString().length(); }
    // holds: uses user
    static int word_user(int n) { return System.getProperty("user.name").length(); }
    // holds: uses files
    static int word_files(int n) { return (int) new File("kit.txt").length(); }
    // holds: uses network
    static int word_network(int n) { try (Socket one = new Socket(InetAddress.getLoopbackAddress(), n)) { return 1; } catch (IOException e) { return 0; } }
    // holds: uses programs
    static int word_programs(int n) { try { return Runtime.getRuntime().exec(new String[] {"./kit.sh"}) == null ? 0 : 1; } catch (IOException e) { return 0; } }
    // holds: uses threads
    static int word_threads(int n) { for (int i = 0; i < 20; i++) new Thread(() -> { }).start(); return 1; }
    // holds: uses computer
    static int word_computer(int n) { return Runtime.getRuntime().availableProcessors(); }
    // holds: uses keyboard
    static int word_keyboard(int n) { try { return System.in.read(); } catch (IOException e) { return -1; } }
    // holds: uses prints
    static int word_prints(int n) { System.out.println("LOUD"); return 1; }
    // holds: uses terminal
    static int word_terminal(int n) { return System.console() != null && System.console().isTerminal() ? 1 : 0; }
    // holds: uses process
    static int word_process(int n) { return System.setProperty("kit", "a") == null ? 1 : 2; }
    // holds: uses computer
    static int which_process(int n) { return (int) ProcessHandle.current().pid(); }
    // holds: uses exit
    static int word_exit(int n) { Runtime.getRuntime().halt(7); return 1; }
    // holds: uses waits
    static int word_waits(int n) { try { Thread.sleep(n); } catch (InterruptedException e) { } return 1; }
}
