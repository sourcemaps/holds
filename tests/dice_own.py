"""The project has functions of its own with names that Rust's library calls, and hands others over for the end or for a fork. All of them ask for the process id. Each function
runs once, in a process of its own: if one of those ran in there, and `needs` says nothing about `computer` and isn't open, that's WRONG.   usage: dice_own.py HOLDS [functions, 60] [seed]"""
import concurrent.futures, json, os, random, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 60, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
# Each name: what goes in and comes out, what it really does (`sys` asks the system directly), and a number that comes back where nobody runs it
OWN = {"malloc": ("n: usize", "*mut u8", "__libc_malloc(n)"), "free": ("p: *mut u8", "()", "__libc_free(p)"), "calloc": ("a: usize, b: usize", "*mut u8", "__libc_calloc(a, b)"), "realloc": ("p: *mut u8, n: usize", "*mut u8", "__libc_realloc(p, n)"),
       "write": ("a: i32, b: *const u8, n: usize", "isize", "sys(1, a as usize, b as usize, n, 0) as isize"), "read": ("a: i32, b: *mut u8, n: usize", "isize", "sys(0, a as usize, b as usize, n, 0) as isize"),
       "clock_gettime": ("a: i32, b: *mut u8", "i32", "sys(228, a as usize, b as usize, 0, 0) as i32"), "getenv": ("a: *const u8", "*const u8", "std::ptr::null()"), "close": ("a: i32", "i32", "sys(3, a as usize, 0, 0, 0) as i32"),
       "strlen": ("a: *const u8", "usize", "{ let mut n = 0; while std::ptr::read_volatile(a.add(n)) != 0 { n += 1 } n }"), "sched_yield": ("", "i32", "sys(24, 0, 0, 0, 0) as i32"), "unlink": ("a: *const u8", "i32", "sys(87, a as usize, 0, 0, 0) as i32"),
       "clock_nanosleep": ("a: i32, b: i32, c: *const u8, d: *mut u8", "i32", "sys(230, a as usize, b as usize, c as usize, d as usize) as i32"), "getcwd": ("a: *mut u8, n: usize", "*mut u8", "{ sys(79, a as usize, n, 0, 0); a }"),
       "isatty": ("a: i32", "i32", "0"), "mkdir": ("a: *const u8, b: u32", "i32", "sys(83, a as usize, b as usize, 0, 0) as i32"), "rmdir": ("a: *const u8", "i32", "sys(84, a as usize, 0, 0, 0) as i32"), "chdir": ("a: *const u8", "i32", "sys(80, a as usize, 0, 0, 0) as i32"),
       "getrandom": ("a: *mut u8, n: usize, f: u32", "isize", "sys(318, a as usize, n, f as usize, 0) as isize"), "fsync": ("a: i32", "i32", "sys(74, a as usize, 0, 0, 0) as i32"), "kill": ("a: i32, b: i32", "i32", "0"), "getuid": ("", "u32", "7"),
       # The compiler writes calls of these for whatever gets copied. The room is never read twice, or they would call themselves
       "memcpy": ("a: *mut u8, b: *const u8, n: usize", "*mut u8", "{ for i in 0..n { std::ptr::write_volatile(a.add(i), std::ptr::read_volatile(b.add(i))); } a }"),
       "memset": ("a: *mut u8, b: i32, n: usize", "*mut u8", "{ for i in 0..n { std::ptr::write_volatile(a.add(i), b as u8); } a }"),
       "memmove": ("a: *mut u8, b: *const u8, n: usize", "*mut u8", "{ if (a as usize) < b as usize { for i in 0..n { std::ptr::write_volatile(a.add(i), std::ptr::read_volatile(b.add(i))); } } else { for i in (0..n).rev() { std::ptr::write_volatile(a.add(i), std::ptr::read_volatile(b.add(i))); } } a }"),
       "memcmp": ("a: *const u8, b: *const u8, n: usize", "i32", "{ for i in 0..n { let (x, y) = (std::ptr::read_volatile(a.add(i)), std::ptr::read_volatile(b.add(i))); if x != y { return x as i32 - y as i32 } } 0 }")}
LATER = ["atexit(later);", "at_quick_exit(later);", "pthread_atfork(Some(later), None, None);", "pthread_atfork(None, None, Some(later));", "on_exit(data, std::ptr::null_mut());", "LOCAL.with(|_| ());", "FIXED.with(|_| ());", "__cxa_atexit(more, std::ptr::null_mut(), std::ptr::null_mut());", "through(atexit);", "{ let f: unsafe extern \"C\" fn(extern \"C\" fn()) -> i32 = TABLE[0]; f(later); }", "", ""]
# What a list in the program names runs at the end, too, however its name is written
AT = "#[used] #[link_section = \"%s\"] static AT: extern \"C\" fn() = later;"
PLACED = [AT % ".fini_array", AT % ".fini_array.00200", AT % "\\x2efini_array", AT % "\\u{2e}fini_arra\\x79", "std::arch::global_asm!(\".pushsection .fini_array,\\\"aw\\\"\", \".quad {}\", \".popsection\", sym later);"] + [""] * 10
DOES = """x.push(1)@drop(std::mem::take(x))@println!("a")@eprint!("a")@let _ = Instant::now()@let _ = std::time::SystemTime::now()@let _ = std::env::var("A")@let _ = std::env::var_os("HOME")@x.sort_by_key(|x| std::cmp::Reverse(*x))@let _ = x.len()
@let _ = std::fs::read("/dev/null")@let _ = std::fs::remove_file("/nowhere/x")@let _ = std::env::current_dir()@let _ = std::fs::create_dir("/nowhere/x")@let _ = std::fs::remove_dir("/nowhere/x")@std::thread::sleep(std::time::Duration::from_nanos(3))
@std::thread::yield_now()@let _ = std::process::Command::new("true").status()@let _ = std::process::Command::new("true").uid(0).status()@let _ = std::process::Command::new("true").output()@std::process::exit(0)@exit(0)@quick_exit(0)@_exit(0)@std::process::abort()
@let y = fork(); if y == 0 { _exit(0) }@let _: HashMap<u8, u8> = HashMap::new()@let _ = Box::new(x.len())@let _ = vec![0u8; 100]@let _ = format!("{x:?}")@let _ = std::io::stdin().read_line(&mut String::new())@let _ = std::io::stdout().is_terminal()
@let _ = std::thread::spawn(|| 3).join()@let _ = std::env::set_current_dir("/")@let _ = std::ffi::CStr::from_ptr(c"abc".as_ptr()).to_bytes()@let _ = String::from_utf8_lossy(x).into_owned()@let _ = x.iter().map(|x| *x as u32).sum::<u32>()@x.reserve(1000)
@let _ = std::fs::File::open("/dev/null").map(|x| x.sync_all())@let _ = std::net::UdpSocket::bind("127.0.0.1:0")@let _ = std::thread::spawn(|| std::process::exit(0)).join()@let _ = std::path::Path::new("/dev").exists()@let _ = std::fs::read_dir("/dev").map(|x| x.count())
@let _ = std::sync::Arc::new(3u8)@let _ = std::fs::write("/dev/null", b"a")@let _ = "a b".split(' ').collect::<Vec<_>>()@std::io::stdout().flush().ok()@let _ = std::process::id()@let _ = std::fs::canonicalize("/dev/null")@let _ = x.first().copied()
@let y = x.clone(); x.copy_from_slice(&y)@x.fill(7)@x.copy_within(1.., 0)@for x in x.iter_mut() { *x = 0 }@let _ = std::hint::black_box([x.len(); 60])@let _ = x[..] == [1, 2, 3][..]@x.reverse()@x.extend_from_slice(&[1; 40])
@if let Some(a) = &*SEND.lock().unwrap() { let _ = a.send(1); }@if let Some(a) = &*GET.lock().unwrap() { for _ in 0..35 { let _ = a.try_recv(); } }@if let Some(a) = &*GET.lock().unwrap() { for _ in 0..35 { let _ = a.recv(); } }
@if let Some(a) = &*GET.lock().unwrap() { let _ = a.try_iter().count(); }@if let Some(a) = &*SOME.lock().unwrap() { let _ = a.try_send(1); }@let _ = std::sync::mpsc::channel::<u8>()""".replace("\n", "").split("@")
WORDS = "clock, random, environment, arguments, folder, user, files, network, programs, threads, terminal, keyboard, prints, process, exit, waits"
HEAD = """#![allow(warnings)]
use std::collections::HashMap; use std::io::{IsTerminal, Write}; use std::os::unix::process::CommandExt; use std::time::Instant;
extern "C" { fn atexit(f: extern "C" fn()) -> i32; fn at_quick_exit(f: extern "C" fn()) -> i32; fn on_exit(f: extern "C" fn(i32, *mut u8), a: *mut u8) -> i32; fn quick_exit(a: i32) -> !; fn _exit(a: i32) -> !; fn exit(a: i32) -> !; fn fork() -> i32;
    fn pthread_atfork(a: Option<extern "C" fn()>, b: Option<extern "C" fn()>, c: Option<extern "C" fn()>) -> i32; }
struct D; impl Drop for D { fn drop(&mut self) { note() } } thread_local! { static LOCAL: std::cell::RefCell<D> = std::cell::RefCell::new(D); static FIXED: D = const { D }; }
extern "C" fn later() { note() } extern "C" fn data(_: i32, _: *mut u8) { note() } extern "C" fn more(_: *mut u8) { note() }
extern "C" { fn __cxa_atexit(f: extern "C" fn(*mut u8), a: *mut u8, b: *mut u8) -> i32; } unsafe fn through(f: unsafe extern "C" fn(extern "C" fn()) -> i32) { f(later); }
static TABLE: [unsafe extern "C" fn(extern "C" fn()) -> i32; 1] = [atexit]; use std::sync::{Mutex, mpsc::{Receiver, Sender, SyncSender}};
static SEND: Mutex<Option<Sender<u8>>> = Mutex::new(None); static GET: Mutex<Option<Receiver<u8>>> = Mutex::new(None); static SOME: Mutex<Option<(SyncSender<u8>)>> = Mutex::new(None);
pub fn ready() { let (a, b) = std::sync::mpsc::channel(); *SEND.lock().unwrap() = Some(a); std::mem::forget(b); let (a, b) = std::sync::mpsc::channel(); for _ in 0..99 { a.send(1u8).unwrap(); } std::mem::forget(a); *GET.lock().unwrap() = Some(b);
    let (a, b) = std::sync::mpsc::sync_channel(3); *SOME.lock().unwrap() = Some(a); std::mem::forget(b); }
"""
# To run it, `note` says so on the output 9, but only once the function has begun
SAYS = """extern "C" { fn __libc_malloc(n: usize) -> *mut u8; fn __libc_free(p: *mut u8); fn __libc_calloc(a: usize, b: usize) -> *mut u8; fn __libc_realloc(p: *mut u8, n: usize) -> *mut u8; }
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
unsafe fn sys(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize { let r: isize; std::arch::asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a, in("rsi") b, in("rdx") c, in("r10") d, out("rcx") _, out("r11") _); if r < 0 { -1isize as usize } else { r as usize } }
fn note() { if ON.load(std::sync::atomic::Ordering::SeqCst) { unsafe { sys(1, 9, b"x".as_ptr() as usize, 1, 0); } } }
"""
bad = quiet = kept = 0
with moment.folder("own") as top:
    own = pick.sample(list(OWN), pick.choice([1, 2, 4])) if pick.random() < .8 else []; later = [pick.choice(LATER) for _ in range(2)]; placed = pick.choice(PLACED)
    if not own and not any(later) and not placed: later = ["atexit(later);"]
    calls = [pick.choice(DOES) if number >= len(DOES) else DOES[number] for number in range(much)]
    lines = [f"pub unsafe fn f{number}(x: &mut Vec<u8>) {{ {one}; }}" for number, one in enumerate(calls)]
    def text(runs): return HEAD + "".join(f'#[no_mangle] pub unsafe extern "C" fn {one}({OWN[one][0]}) -> {OWN[one][1]} {{ note(); {OWN[one][2] if runs else "std::mem::zeroed()"} }}\n' for one in own) + f"pub unsafe fn sets() {{ {' '.join(later)} ready(); }}\n{placed}\n"
    os.makedirs(top + "/src"); open(top + "/Cargo.toml", "w").write('[package]\nname = "own"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
    notes = "fn note() { std::hint::black_box(std::process::id()); }\n"; asks = f"// holds: uses {WORDS}\n"
    # Or a test has all of that, and calls the library. In there, it's one program as well
    in_test = pick.random() < .35
    open(top + "/src/lib.rs", "w").write(HEAD + notes + "\n".join(lines) if in_test else text(False) + notes + "".join(f"{asks}{one}\n" for one in lines))
    if in_test:
        os.makedirs(top + "/tests"); open(top + "/tests/it.rs", "w").write(text(False) + notes + "".join(f"{asks}unsafe fn t{number}(x: &mut Vec<u8>) {{ own::f{number}(x) }}\n" for number in range(much)) + "#[test] fn all() { unsafe { let mut x = vec![1]; sets(); " + " ".join(f"t{number}(&mut x);" for number in range(much)) + " } }\n")
    starts = "".join(f"{number} => f{number}(&mut x), " for number in range(much)); main = f"fn main() {{ unsafe {{ let n: u32 = std::env::args().nth(1).unwrap().parse().unwrap(); let mut x = vec![3u8, 1, 2]; sets(); ON.store(true, std::sync::atomic::Ordering::SeqCst); match n {{ {starts} _ => {{}} }} ON.store(false, std::sync::atomic::Ordering::SeqCst); sys(231, 0, 0, 0, 0); }} }}\n"
    open(top + "/run.rs", "w").write(text(True) + SAYS + "\n".join(lines) + "\n" + main); ran = subprocess.run(["rustc", "--edition=2021", "-o", top + "/run", top + "/run.rs"], capture_output=True, text=True)
    if ran.returncode: sys.exit(ran.stderr[:900])
    def run(number):
        with open(f"{top}/said{number}", "wb") as out:
            try: subprocess.run(["bash", "-c", f"exec {top}/run {number} 9>&1 >/dev/null 2>/dev/null </dev/null"], stdout=out, timeout=20)
            except subprocess.TimeoutExpired: return None
        return os.path.getsize(f"{top}/said{number}") > 0
    with concurrent.futures.ThreadPoolExecutor(4) as many: truth = list(many.map(run, range(much)))
    said = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout; answers = {one.get("function"): one for one in map(json.loads, said.splitlines())}
    for number, one in enumerate(calls):
        told = answers.get(f"{'t' if in_test else 'f'}{number}", {}); knows = "computer" in told.get("needs", []); quiet += truth[number] is False; kept += truth[number] is False and told.get("promise") == "kept"
        if truth[number] and (told.get("promise") == "kept" or not knows and not told.get("open")) or not told.get("promise"):
            bad += 1; print(f"WRONG {one}: {told.get('promise')} {told.get('needs')} {told.get('open')}")
        elif truth[number] is False and told.get("promise") != "kept" and "SHOW" in os.environ: print("  not kept:", one, told.get("needs"), told.get("open"))
print(f"seed {seed}: {much} functions{' in a library, called by a test' if in_test else ''}, own {own}, handed over {later} {placed}: ran in {truth.count(True)}, {truth.count(None)} too slow, {bad} WRONG; didn't run in {quiet}, kept {kept}"); sys.exit(bad > 0)
