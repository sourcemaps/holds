//! What a call to the library can set off that somebody else has handed over before: `fclose` calls what `fopencookie` got, `exit` what `atexit` got, and
//! `srandom` writes into the memory that `initstate` got. Whoever calls `fclose` doesn't show that. So it counts for the whole project as soon as one of
//! its files uses such a function at all, also if that only takes its address, or if the compiler can't read that file.
//!
//! **Signals have a limit that we name.** Whoever sets a handler calls it, later (`signal`, `sigaction`). Whoever asks for a signal, sends one, or lets one through that has waited sets the handler
//! off: `kill`, `alarm`, `fcntl` with `F_SETOWN`, `sigprocmask`. But whoever only gets interrupted by one doesn't: `write` into a pipe that nobody reads and the handler of SIGPIPE, `waitpid` and
//! that of SIGCHLD, a crash and that of SIGSEGV. A signal may come between any two steps, so otherwise every line would be open. What the handler does counts where it gets set.

use super::calls::AROUND;
use super::declared::{allocates, calls_through, handles_signals, is_alone as is_alone_by_itself, letters};
use super::unread::Unread;
use crate::core::form::{End, Function, Is, MORE_INPUTS, SymId, Text, Unit, Val, What, Who};
use crate::core::needs::vals_of;
use crate::core::words::Needs;
use crate::lang::{Calls, Does, Has, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::sync::Arc;

struct Later {
    /// They keep something.
    keep: &'static str,
    /// They use it later on, or have something done with it.
    use_it: Users,
    /// These call it. Without a text, they only write there.
    calls: &'static str,
}

/// Which functions these are. Wherever that's possible, the headers and the machine code of the library say it, so nobody has to remember a new one.
enum Users {
    Named(&'static str),
    /// Whoever works with a stream, or with one of the standard ones, or closes them all at the end of the program.
    Streams,
    /// Whoever prints something. The library also does that inside, with formats of its own: `getopt` for what's wrong, `asctime` for its text.
    Prints,
    /// The last thread that ends also ends the program.
    End,
    /// Whoever sends a signal, asks for one, or lets one through that has waited.
    Signals,
}

/// They ask for a signal that comes later, and the system sends it: the machine code of the library doesn't show that, and so `declared::handles_signals` doesn't know it. `fcntl` with `F_SETOWN`,
/// `ioctl` with `FIOSETOWN`, `prctl` with `PR_SET_PDEATHSIG`, `setrlimit` with `RLIMIT_CPU`, `mprotect` for whoever goes there then, and a division by 0 that's a signal from now on.
/// `exact.rs` says for which numbers they don't.
const ASKS_FOR_ONE: &str = "pause alarm setitimer ualarm timer_create timer_settime fcntl fcntl64 ioctl prctl setrlimit setrlimit64 ulimit mprotect \
    feenableexcept feraiseexcept fesetenv fesetexceptflag fesetmode feupdateenv";
/// They only send `SIGABRT`. Nearly every program has one of these, and nearly none has a handler for that.
const ABORTS: &str = "abort __assert __assert_fail __assert_perror_fail __stack_chk_fail";
/// Somebody has a handler for that one, or for one whose number nobody knows.
pub const ABORT_HANDLED: &str = "holds.handles_abort";
const SIGABRT: u128 = 6;
const HANDLERS: &str = "signal sigaction bsd_signal sysv_signal ssignal sigset sigvec __sysv_signal";

/// The C library calls `malloc` and `free` by their names, so it gets those of the project if there are some. `declared::allocates` knows whoever does
/// that on this machine. These don't, but others of their kind do, or they're called like those of the project themselves.
const ALLOCATES: &str = "unsetenv uselocale strcoll strxfrm readdir readdir64 ptsname execl execlp execle pthread_exit thrd_exit atexit at_quick_exit \
    malloc calloc realloc reallocarray free posix_memalign aligned_alloc memalign valloc pvalloc";
const OWN_ROOM: [&str; 9] = ["malloc", "calloc", "realloc", "free", "aligned_alloc", "memalign", "posix_memalign", "valloc", "pvalloc"];

const ALL: [Later; 16] = [
    Later { keep: COOKIES, use_it: Users::Streams, calls: "a stream can call functions of this project" },
    Later { keep: "setvbuf setbuf setbuffer open_memstream open_wmemstream fmemopen", use_it: Users::Streams, calls: "" },
    Later { keep: "register_printf_specifier register_printf_function register_printf_modifier register_printf_type", use_it: Users::Prints, calls: "printing can call functions of this project" },
    Later { keep: "initstate setstate initstate_r setstate_r", use_it: Users::Named("rand srand random srandom initstate setstate random_r srandom_r initstate_r setstate_r"), calls: "" },
    Later { keep: "atexit on_exit __cxa_atexit __cxa_thread_atexit_impl __cxa_thread_atexit holds.ends_with", use_it: Users::End, calls: "what runs at the end of the program isn't shown here" },
    Later { keep: "at_quick_exit __cxa_at_quick_exit", use_it: Users::Named("quick_exit"), calls: "what runs at the end of the program isn't shown here" },
    Later { keep: HANDLERS, use_it: Users::Signals, calls: "a signal can call functions of this project" },
    Later { keep: ABORT_HANDLED, use_it: Users::Named(ABORTS), calls: "a signal can call functions of this project" },
    // A new thread lets in what it says there, and maybe one of those has waited
    Later { keep: "pthread_attr_setsigmask_np", use_it: Users::Named("pthread_create"), calls: "a signal can call functions of this project" },
    // Whoever ends a thread, or breaks one off, or starts one, which ends at some time
    Later { keep: "pthread_key_create tss_create __pthread_register_cancel _pthread_cleanup_push _pthread_cleanup_push_defer __pthread_key_create __cxa_thread_atexit_impl __cxa_thread_atexit", use_it: Users::Named("pthread_exit thrd_exit pthread_cancel pthread_setcancelstate pthread_setcanceltype pthread_testcancel pthread_create thrd_create timer_create timer_settime"), calls: "what runs at the end of a thread isn't shown here" },
    Later { keep: "posix_spawn_file_actions_addopen posix_spawn_file_actions_addchdir_np posix_spawn_file_actions_addfchdir_np", use_it: Users::Named("posix_spawn posix_spawnp pidfd_spawn pidfd_spawnp"), calls: "what goes on in front of the new program isn't shown here" },
    // `exact.rs` says what that means for `fclose`
    Later { keep: "popen", use_it: Users::Named(""), calls: "" },
    // Then a thread can end wherever it waits: `is_cancelled_at`
    Later { keep: CANCELS, use_it: Users::Named(""), calls: "" },
    Later { keep: "error_print_progname", use_it: Users::Named("error error_at_line"), calls: "`error_print_progname` says which function prints the name" },
    // What another thread has done can be seen wherever the library may wait: `is_alone`
    Later { keep: THREADS, use_it: Users::Named(""), calls: "" },
    Later { keep: "pthread_atfork __register_atfork", use_it: Users::Named("fork forkpty daemon"), calls: "what `pthread_atfork` got runs as well" },
];
const THREADS: &str = "pthread_create thrd_create clone timer_create mq_notify aio_read aio_write lio_listio getaddrinfo_a";
/// They make streams that call functions of the project.
const COOKIES: &str = "fopencookie funopen";
/// They end the thread that calls them, or let an old `pthread_cancel` do it. And the last thread that ends also ends the program.
pub const ENDS_A_THREAD: &str = "pthread_exit thrd_exit pthread_cancel pthread_testcancel pthread_setcancelstate pthread_setcanceltype";
/// Here as well, as soon as somebody in the project cancels threads at all: those of POSIX's list (man 7 pthreads), where this has to be so and where it may be so, what attack1 has seen doing it
/// with glibc, and whatever has the code for it in there (`nm` of the static library). Whoever works with a stream is one of them without standing in here. `PTHREAD_CANCEL_ASYNCHRONOUS` is a limit with a name, like signals: then it can happen between any two steps.
const CANCELLED_AT: &str = "__xpg_sigpause accept accept4 access aio_cancel aio_fsync aio_suspend asctime asctime_r backtrace_symbols_fd catclose catgets catopen chmod chown clock_nanosleep close closedir closelog cnd_timedwait \
    cnd_wait connect copy_file_range creat ctermid ctime ctime_r daemon dlclose dlopen dprintf endgrent endhostent endnetent endprotoent endpwent endservent endutxent epoll_pwait epoll_pwait2 epoll_wait \
    eventfd_read eventfd_write faccessat fallocate fchmod fchmodat fchown fchownat fclose fcntl fdatasync fflush fgetc fgetpos fgets fgetwc fgetws fmtmsg fopen forkpty fpathconf fprintf fputc fputs fputwc \
    fputws fread freopen fscanf fseek fseeko fsetpos fstat fstatat fsync ftell ftello fts64_children fts64_close fts64_open fts64_read fts64_set fts_children fts_close fts_open fts_read fts_set ftw \
    futimens fwprintf fwrite fwscanf gai_suspend getaddrinfo getaddrinfo_a getc getc_unlocked getchar getchar_unlocked getcwd getdate getdelim getgrent getgrgid getgrgid_r getgrnam getgrnam_r \
    gethostbyaddr gethostbyname gethostent gethostid gethostname getifaddrs getline getlogin getlogin_r getnameinfo getnetbyaddr getnetbyname getnetent getopt getpass getprotobyname getprotobynumber \
    getprotoent getpt getpwent getpwnam getpwnam_r getpwuid getpwuid_r getrandom gets getservbyname getservbyport getservent getutxent getutxid getutxline getwc getwchar getwd glob iconv_close iconv_open \
    ioctl iruserok iruserok_af lckpwdf link linkat lio_listio localtime localtime_r lockf login_tty lseek lstat mkdir mkdirat mkdtemp mkfifo mkfifoat mknod mknodat mkostemp mkostemp64 mkostemps \
    mkostemps64 mkstemp mkstemps mkstemps64 mktime mq_notify mq_receive mq_send mq_timedreceive mq_timedsend msgrcv msgsnd msync nanosleep nftw open open_by_handle_at openat opendir openlog openpty \
    pathconf pause pclose perror poll popen posix_fadvise posix_fallocate posix_madvise posix_openpt posix_spawn posix_spawnp ppoll pread preadv preadv2 preadv64v2 printf pselect psiginfo psignal \
    pthread_clockjoin_np pthread_cond_clockwait pthread_cond_timedwait pthread_cond_wait pthread_join pthread_rwlock_clockrdlock pthread_rwlock_clockwrlock pthread_rwlock_rdlock pthread_rwlock_timedrdlock \
    pthread_rwlock_timedwrlock pthread_rwlock_wrlock pthread_timedjoin_np putc putc_unlocked putchar putchar_unlocked puts pututxline putwc putwchar pwrite pwritev pwritev2 pwritev64v2 rcmd rcmd_af read \
    readdir readdir_r readlink readlinkat readv recv recvfrom recvmmsg recvmsg remove rename renameat res_nsend res_send rewind rewinddir rexec rexec_af rresvport rresvport_af ruserok ruserok_af scandir \
    scanf seekdir select sem_clockwait sem_open sem_timedwait sem_wait semop send sendmmsg sendmsg sendto setgrent sethostent setnetent setprotoent setpwent setservent setutxent sigpause sigsuspend \
    sigtimedwait sigwait sigwaitinfo sleep splice stat strerror strerror_r strftime symlink symlinkat sync sync_file_range syslog system tcdrain tee thrd_join thrd_sleep tmpfile tmpnam ttyname ttyname_r \
    tzset ulckpwdf ungetc ungetwc unlink unlinkat usleep utime utimensat utimes vdprintf vfprintf vfwprintf vmsplice vprintf vsyslog vwprintf wait wait3 wait4 waitid waitpid warnx wcsftime wordexp wprintf \
    write writev wscanf";
const CANCELS: &str = "pthread_cancel";
const OWN_ALLOCATES: &str = "the C library calls this project's own `malloc` or `free`";

impl Users {
    /// `needs`: what this function needs.
    fn has(&self, name: &str, needs: Needs) -> bool {
        let need = |one: &str| needs.has(Needs::word(one).expect("a word for a need"));
        let ends = || need("exit") && !matches!(name, "_exit" | "_Exit" | "abort" | "quick_exit") || words(ENDS_A_THREAD).any(|one| one == name);
        match self {
            Users::Named(all) => words(all).any(|one| one == name),
            Users::Streams => {
                // The last ones work with `stderr`, with all that there are, or with a file of their own
                let takes_one = || letters(name).is_some_and(|one| one[1..].contains('f')) || need("prints") || need("keyboard");
                let uses_its_own = matches!(name, "fcloseall" | "_flushlbf" | "__assert" | "__assert_fail" | "__assert_perror_fail" | "getusershell" | "ttyslot");
                ends() || uses_its_own || calls_through(name) && takes_one()
            }
            // The last flush at the end prints nothing. A new thread gets a name for its room, and the library prints that with `%u`
            Users::Prints => calls_through(name) || matches!(name, "pthread_create" | "thrd_create"),
            Users::End => ends(),
            Users::Signals => (handles_signals(name) || words(ASKS_FOR_ONE).any(|one| one == name)) && !words(ABORTS).any(|one| one == name),
        }
    }
}

/// Is it a place where a thread ends if somebody has cancelled it? `fgets_unlocked`, `open64` and `__read` are the same as those without that.
pub fn is_cancelled_at(name: &str) -> bool {
    let name = name.trim_start_matches("__isoc99_").trim_start_matches("__isoc23_").trim_start_matches('_');
    let plain = [name, name.trim_end_matches("64")].map(|one| one.trim_end_matches("_chk").trim_end_matches("_unlocked"));
    words(CANCELLED_AT).any(|one| one == name || plain.contains(&one))
}

/// Does this function of the library work with a stream, or with `stdin`, `stdout` or `stderr` without being told so?
pub fn uses_streams(name: &str, needs: Needs) -> bool {
    Users::Streams.has(name, needs)
}

/// Behind it stands the name of a function that keeps something.
pub const KEEPS: &str = "holds.keeps:";
/// The project puts another stream where `stdin`, `stdout` or `stderr` was.
const EXCHANGES: &str = "holds.keeps:stdin";

fn words(all: &'static str) -> impl Iterator<Item = &'static str> {
    all.split_whitespace()
}

/// `signal(SIGPIPE, SIG_IGN)` and `setvbuf(f, 0, ..)`: there's nothing to keep.
fn keeps_nothing(name: &str, args: &[(Val, crate::core::form::Kind)]) -> bool {
    let is_small = |at: usize| matches!(args.get(at), Some((Val::Num(0 | 1, _), _)));
    match name {
        "signal" | "bsd_signal" | "sysv_signal" | "ssignal" => is_small(1),
        "setvbuf" | "setbuf" | "setbuffer" => matches!(args.get(1), Some((Val::Num(0, _), _))),
        "sigaction" => matches!(args.get(1), Some((Val::Num(0, _), _))),
        "fmemopen" => matches!(args.first(), Some((Val::Num(0, _), _))),
        _ => false,
    }
}

pub fn see(val: &Val, found: &mut FxHashSet<SymId>) {
    match val {
        Val::Sym(one, _) => _ = found.insert(*one),
        Val::Many(all) => all.iter().for_each(|one| see(one, found)),
        _ => {}
    }
}

/// All functions and variables whose address somebody takes, apart from those that are only called.
pub fn handled(unit: &Unit) -> FxHashSet<SymId> {
    let mut found = FxHashSet::default();
    unit.functions.iter().for_each(|one| handled_by(&one.opened(), &mut found));
    unit.globals.iter().flat_map(|one| &one.parts).for_each(|one| see(&one.1, &mut found));
    found
}

/// The same for one function.
pub fn handled_by(function: &Function, found: &mut FxHashSet<SymId>) {
    for block in &function.blocks {
        block.steps.iter().for_each(|one| vals_of(&one.what, &mut |val| see(val, found)));
        super::order::jumps(&block.end).iter().flat_map(|one| &one.with).for_each(|one| see(one, found));
        match &block.end {
            End::Give(Some(val)) | End::If { when: val, .. } | End::Switch { on: val, .. } => see(val, found),
            _ => {}
        }
    }
}

/// Which of the functions that keep something does this unit use? Whether the name belongs to the library or to the project itself isn't known here.
/// Another limit that has a name: who registers something in a library that nobody reads here, or looks it up by a text that only comes about while the program runs, isn't seen.
fn kept_in(unit: &Unit) -> BTreeSet<Text> {
    let keeps = |one: &str| ALL.iter().any(|all| words(all.keep).any(|name| name == one));
    let known: FxHashSet<SymId> = (0..).map(SymId::new).zip(&unit.symbols).filter(|one| one.1.is == Is::Elsewhere && keeps(&one.1.name)).map(|one| one.0).collect();
    let mut found: BTreeSet<Text> = if known.is_empty() { BTreeSet::new() } else { handled(unit).intersection(&known).map(|one| unit.name(*one).clone()).collect() };
    // `void (*error_print_progname)(void) = own_name;`: the library finds that one, too
    found.extend(unit.symbols.iter().filter(|one| matches!(one.is, Is::Global(_)) && !one.is_private && keeps(&one.name)).map(|one| one.name.clone()));
    // Through an address, nobody sees for which signal it is
    let is_handler = |one: &Text| words(HANDLERS).any(|name| *name == **one);
    if found.iter().any(is_handler) {
        found.insert(ABORT_HANDLED.into());
    }
    // Most pieces have nothing of that, and if they come from Rust, their code may still be packed
    let has_some = !known.is_empty() || unit.symbols.iter().any(|one| UNNAMED.contains(&&*one.name));
    let opened: Vec<_> = unit.functions.iter().filter(|_| has_some).map(|one| one.blocks.opened()).collect();
    for step in opened.iter().flat_map(|one| one.iter()).flat_map(|one| &one.steps) {
        let What::Call { who: Who::Known(name), args, .. } = &step.what else { continue };
        let text = unit.name(*name);
        match unnamed(unit, text, args) {
            Some(one) => {
                found.extend(is_handler(&one).then(|| ABORT_HANDLED.into()));
                found.insert(one);
            }
            None if known.contains(name) && !keeps_nothing(text, args) => {
                found.insert(text.clone());
                if words(HANDLERS).any(|one| *one == **text) && !matches!(args.first(), Some((Val::Num(number, _), _)) if *number != SIGABRT) {
                    found.insert(ABORT_HANDLED.into());
                }
            }
            None => {}
        }
    }
    found
}

/// The names that `unnamed` has something to say about.
pub const UNNAMED: [&str; 3] = ["syscall", "dlsym", "dlvsym"];

/// Somebody uses one of those that keep something without naming it: with the system's own number for `sigaction`, or one that nobody here knows, or with a constant text for `dlsym`.
pub fn unnamed(unit: &Unit, name: &str, args: &[(Val, crate::core::form::Kind)]) -> Option<Text> {
    match name {
        "syscall" if !matches!(args.first(), Some((Val::Num(number, _), _)) if !RT_SIGACTION.contains(number)) => Some("sigaction".into()),
        "dlsym" | "dlvsym" => {
            let text = String::from_utf8(super::calls::text(unit, &args.get(1)?.0)?).ok()?;
            ALL.iter().any(|all| words(all.keep).any(|name| name == text)).then(|| text.into())
        }
        _ => None,
    }
}

/// Its number for x86-64, and for 64 bits of ARM.
const RT_SIGACTION: [u128; 2] = [13, 134];

/// Notes in one file which of these functions it uses. Whether the name belongs to the library or to the project itself turns out in `settle`.
pub fn note(unit: &mut Unit) {
    let mut names: Vec<String> = kept_in(unit).iter().map(|one| format!("{KEEPS}{one}")).collect();
    names.extend(super::streams::exchanges(unit).then(|| EXCHANGES.into()));
    names.sort_unstable();
    names.iter().for_each(|one| _ = unit.symbol(one));
}

/// Does this file change what the library does for everybody in its program? Nobody has to say its name for that.
pub fn counts_for_all(file: &Unread) -> bool {
    file.runs_around_main() || ALL.iter().flat_map(|one| words(one.keep)).any(|one| file.may_use(one)) || file.makes.iter().any(|one| letters(one).is_some())
}

/// What else this project does with the library.
pub struct Kept {
    /// The functions that do more than `library.c` says.
    pub changed: Vec<Text>,
    /// It makes streams that call its own functions.
    pub has_cookies: bool,
    /// It makes streams with `popen`, and why closing one is open then.
    pub popens: Option<Text>,
    /// It puts other streams where the standard ones were.
    pub exchanges: bool,
    /// What's been kept for the end of a thread can run wherever one may be cancelled.
    pub ends_by_cancel: Option<Text>,
    /// A file that doesn't compile has `opterr` in it.
    pub may_set_opterr: bool,
}

/// Their machine code gets to a lock of the library, to `malloc`, or to a file for a language or a time zone that isn't loaded yet. But none of that is
/// there for threads to wait for each other, and no program can see from it how far another one is. The last ones only ask the system for a number, and
/// `library.c` throws its dice with two of them.
const WORKS_BY_ITSELF: &str = "malloc calloc realloc reallocarray free posix_memalign aligned_alloc memalign valloc pvalloc \
    sprintf snprintf vsprintf vsnprintf asprintf vasprintf sscanf vsscanf __isoc99_sscanf __isoc99_vsscanf __isoc23_sscanf __isoc23_vsscanf \
    strerror strerror_r __xpg_strerror_r strsignal gai_strerror hstrerror inet_ntoa inet_ntop btowc wctob mblen mbtowc wctomb mbstowcs wcstombs \
    clock_gettime gettimeofday time gmtime gmtime_r timegm asctime asctime_r localtime localtime_r mktime timelocal ctime ctime_r strftime strptime \
    getpid getppid gettid getuid geteuid getgid getegid sysconf getpagesize";

/// Does nobody else get on while it works? One thread writes something, and then one byte into a pipe. Whoever has read that byte sees the rest as well, just
/// as behind a lock. So others get on wherever the library isn't surely alone, and may write whatever they can reach. `name`: as `names::link` has left
/// it, such as `fclose@needs:open`. Whoever isn't known isn't alone.
pub fn is_alone(name: &str) -> bool {
    let is_made_up = name.starts_with("holds.") && !name.starts_with(super::calls::THROUGH) || name.starts_with("__holds_") && name != super::calls::OTHERS || name.starts_with("llvm.");
    let shown = name.split_once(super::exact::NEEDS).map_or(name, |one| one.0);
    is_made_up || words(WORKS_BY_ITSELF).any(|one| one == shown) || super::system::is_alone(shown).unwrap_or_else(|| is_alone_by_itself(shown))
}

/// It may run something that somebody has handed over before (`why`), or write into memory that somebody has (without one).
fn sets_off(one: &mut Outside, why: &str) {
    if matches!(one.does, Does::Answers) {
        one.does = Does::Anything;
    }
    (one.has, one.is_alone) = (Has::Anything, false);
    if !why.is_empty() {
        one.open.get_or_insert_with(|| why.into());
        one.calls = Calls::Always;
    }
}

/// Everybody who may set off what has been kept. `is_kept`: has somebody used one of these functions? `is_followed`: the search sees for itself whom the second one calls, if somebody has
/// kept something with the first one. `beyond`: only a file that nobody compiles here says this name, and that's why nobody knows more. Gives the names of all that do more than before.
fn set_off(outside: &mut FxHashMap<Text, Outside>, is_kept: impl Fn(&str) -> bool, is_followed: impl Fn(&str, &str) -> bool, beyond: impl Fn(&str) -> Option<Text>) -> Vec<Text> {
    let mut found = vec![];
    let cancels = is_kept(CANCELS);
    for one in ALL {
        let keep: Vec<&str> = words(one.keep).filter(|name| is_kept(name)).collect();
        if keep.is_empty() {
            continue;
        }
        let ends = cancels && one.use_it.has("pthread_exit", Needs::NOTHING);
        let all: Option<Vec<Text>> = keep.iter().map(|one| beyond(one)).collect();
        let why: Text = all.filter(|_| !one.calls.is_empty()).and_then(|all| all.into_iter().next()).unwrap_or(one.calls.into());
        for (name, known) in outside.iter_mut().filter(|known| one.use_it.has(known.0, known.1.needs) || ends && (is_cancelled_at(known.0) || uses_streams(known.0, known.1.needs))) {
            if keep.iter().all(|keeper| is_followed(keeper, name)) {
                // Whoever gets called there has nothing for the one who calls `name`, but he may change what others can get at
                known.is_alone = false;
                if matches!(known.does, Does::Answers) {
                    known.does = Does::Anything;
                }
            } else {
                sets_off(known, &why);
            }
            found.push(name.clone());
        }
    }
    found
}

/// The same for a project in another language that calls C's library. The compiler has read all of it, so there's nothing that nobody has seen. `is_followed`: see `set_off`.
pub fn settle_elsewhere(units: &[Arc<Unit>], outside: &mut FxHashMap<Text, Outside>, is_followed: impl Fn(&str, &str) -> bool) {
    let kept: BTreeSet<Text> = units.iter().flat_map(|unit| kept_in(unit)).collect();
    set_off(outside, |name| kept.contains(name), is_followed, |_| None);
}

/// By the letter: as if somebody had kept something everywhere. That's for comparing with what people have read.
#[cfg(test)]
pub fn set_off_all(outside: &mut FxHashMap<Text, Outside>) {
    let before = outside.clone();
    let calling: FxHashSet<Text> = ALL.iter().filter(|one| !one.calls.is_empty()).flat_map(|one| before.iter().filter(|known| one.use_it.has(known.0, known.1.needs)).map(|known| known.0.clone())).collect();
    set_off(outside, |_| true, |_, _| false, |_| None);
    for (name, one) in outside.iter_mut() {
        one.open = before[name].open.clone();
        if calling.contains(name) {
            one.runs = crate::lang::Runs::All;
        }
    }
}

/// What the library's functions do in this project. `made`: functions of the library that the project has as well, for all or some of its programs.
/// `unread`: what stands in files that don't compile, or in texts for the assembler.
pub fn settle(units: &[Arc<Unit>], made: &FxHashSet<Text>, unread: &[&Unread], outside: &mut FxHashMap<Text, Outside>) -> Kept {
    let symbols = || units.iter().flat_map(|one| &one.symbols);
    // For who handles a signal, a file counts only if the project compiles it: each `assert` may get to a handler, and `signal` is also what many call a variable or a field (240 functions in Booth)
    let is_handler = |name: &str| words(HANDLERS).any(|one| one == name);
    let said = |name: &str| unread.iter().any(|one| one.may_use(name) && (one.beyond.is_none() || !is_handler(name)));
    // The first one that says so, if only files do that nobody compiles here
    let beyond = |is_one: &dyn Fn(&Unread) -> bool| unread.iter().filter(|one| is_one(one)).min_by_key(|one| one.beyond.is_some()).and_then(|one| one.beyond.as_ref());
    // `names::link` has taken away those that go to a function of the project
    let mut kept: FxHashSet<&str> = symbols().filter_map(|one| one.name.strip_prefix(KEEPS)).collect();
    let seen: FxHashSet<Text> = kept.iter().map(|one| Text::from(*one)).collect();
    ALL.iter().flat_map(|one| words(one.keep)).filter(|one| said(one)).for_each(|one| _ = kept.insert(one));
    if words(HANDLERS).any(said) {
        kept.insert(ABORT_HANDLED);
    }
    let exchanges = kept.contains("stdin") || super::streams::STANDARD.iter().any(|name| unread.iter().any(|one| one.may_set(name)));
    let ends = symbols().any(|one| one.name.starts_with(&format!("{AROUND}end:")));
    if ends || unread.iter().any(|one| one.runs_around_main()) {
        kept.insert("holds.ends_with");
    }
    let reason = |name: &str| -> Option<Text> {
        if name == "holds.ends_with" {
            return beyond(&|one| one.runs_around_main()).filter(|_| !ends).map(|file| super::beyond::why(file, "it may run something at the end of the program"));
        }
        let file = beyond(&|one| one.may_use(name)).filter(|_| name != ABORT_HANDLED && !is_handler(name) && !seen.contains(name))?;
        Some(super::beyond::why(file, &format!("it may use `{name}`")))
    };
    let mut found = set_off(outside, |name| kept.contains(name), |_, _| false, reason);
    // `weak` or not: the linker takes the project's
    if OWN_ROOM.iter().any(|one| made.contains(*one) || unread.iter().any(|all| all.may_make(one))) {
        let is_here = OWN_ROOM.iter().any(|one| made.contains(*one));
        let own = beyond(&|all| OWN_ROOM.iter().any(|one| all.may_make(one))).filter(|_| !is_here).map_or(OWN_ALLOCATES.into(), |file| super::beyond::why(file, "it may have its own `malloc` or `free`"));
        for (name, one) in outside.iter_mut().filter(|one| allocates(one.0) || words(ALLOCATES).any(|name| *name == **one.0) || Users::End.has(one.0, one.1.needs)) {
            sets_off(one, &own);
            found.push(name.clone());
        }
    }
    // A project that never starts a thread has nobody who could get on, and to doubt it there costs too many answers (in dtc, 60 % of them)
    if words(THREADS).any(|one| kept.contains(one)) {
        outside.iter_mut().for_each(|(name, one)| one.waits |= one.open.is_some() || one.calls_handed() || !is_alone(name));
        if let Some(one) = outside.get_mut(super::calls::OTHERS) {
            one.does = Does::Anything;
        }
        // The bodies in `library.c` call it, so what was proved with them counts no more
        found.push(super::calls::OTHERS.into());
    }
    // What stands behind `...` goes to them as well, and whether they call anything they say themselves: a stream with a room of one's own (`setvbuf`) calls nobody
    for name in symbols().filter_map(|one| one.name.strip_prefix(MORE_INPUTS)?.strip_prefix(':')).filter(|one| found.iter().any(|name| **name == **one)) {
        let Some(calls) = outside.get(name).map(|one| one.calls) else { continue };
        if let Some(one) = outside.get_mut(&*format!("{MORE_INPUTS}:{name}")) {
            (one.does, one.calls, one.has, one.is_alone) = (Does::Anything, calls, Has::Anything, false);
        }
    }
    found.sort_unstable();
    found.dedup();
    let ends_by_cancel = kept.contains(CANCELS).then(|| outside.get("pause")?.open.clone()).flatten();
    let popens = kept.contains("popen").then(|| {
        let file = beyond(&|one| one.may_use("popen")).filter(|_| !seen.contains("popen"));
        file.map_or(super::exact::CLOSES_ANY.into(), |file| super::beyond::why(file, "it may have made the stream with `popen`. Closing that waits for a program"))
    });
    Kept { ends_by_cancel, changed: found, has_cookies: words(COOKIES).any(|one| kept.contains(one)), popens, exchanges, may_set_opterr: said("opterr") }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// attack1's table: where a thread really ended, and where it didn't. What's in the list beyond that comes from POSIX, for other libraries than this one.
    #[test]
    fn places_to_be_cancelled() {
        let library = super::super::system::library();
        let ends = |name: &str| is_cancelled_at(name) || library.get(name).is_some_and(|one| uses_streams(name, one.needs));
        assert_eq!(["read", "open64", "fgets_unlocked", "__isoc99_scanf", "pwritev64v2", "warnx", "putchar", "__read_chk"].map(ends), [true; 8]);
        assert_eq!(["getpid", "malloc", "free", "strlen", "memcpy", "pthread_mutex_lock", "clock_gettime", "raise", "sched_yield", "abs"].map(ends), [false; 10]);
        assert_eq!(words(CANCELLED_AT).filter(|one| letters(one).is_none() && !library.contains_key(*one) && *one != "sigpause").collect::<Vec<_>>(), Vec::<&str>::new(), "nobody declares these");
    }

    /// Somebody has read for each function of the library whether it can set off what somebody has handed over before: `tests/rebuild/claims/c.tsv`, by these words in the last column.
    #[test]
    fn whoever_sets_something_off_is_known() {
        let list = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rebuild/claims/c.tsv")).unwrap();
        let known = super::super::system::library();
        let marks = [("cookie", "a stream"), ("printf-hook", "printing"), ("signal-handler", "a signal"), ("atfork", "what `pthread_atfork`"), ("atexit", "what runs at the end of the program")];
        let mut missing: Vec<String> = vec![];
        for line in list.lines().skip(1) {
            let parts: Vec<&str> = line.split('\t').collect();
            let (name, doubt) = (parts[0], parts[10]);
            // Who makes such a stream says himself whom it calls
            let Some(one) = known.get(name).filter(|one| one.open.is_none() && !COOKIES.contains(name)) else { continue };
            for (mark, why) in marks {
                let has_mark = doubt.split(|one: char| !one.is_alphanumeric() && !"-_".contains(one)).any(|one| one == mark);
                let is_known = ALL.iter().any(|all| all.calls.starts_with(why) && all.use_it.has(name, one.needs));
                // `thrd_create` has no settings, so the new thread lets in what the old one lets in, and nothing that has waited (man 3 pthread_create)
                if has_mark && !is_known && (mark, name) != ("signal-handler", "thrd_create") {
                    missing.push(format!("{mark} {name}"));
                }
            }
        }
        missing.sort();
        assert!(missing.is_empty(), "{} of them: {missing:#?}", missing.len());
    }
}
