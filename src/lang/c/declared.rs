//! All functions that the headers of the C library declare, out of `declared.txt`, which `tests/c_left/tools/declared.py` makes from the headers themselves.
//! Whatever they may write into, or give an address of, counts as something from elsewhere: a clock's, another process's, a file's, or a number that
//! somebody has handed in. There are two ways out of that, and `real_calls.py` tries both of them for each name with inputs that would show it if they
//! were wrong: `UNLESS`, where one of five rules says why nothing can get there, and `COPIES`, if all that they're handed is constant. So a function that
//! nobody has thought of makes an answer open, and never wrong.

use rustc_hash::FxHashMap;
use std::sync::OnceLock;

const DECLARED: &str = include_str!("declared.txt");
/// It's what they give.
pub const GIVES: usize = 9;

/// As many bytes as it likes.
const ANY: u64 = i64::MAX as u64;

/// Nothing from elsewhere gets into these inputs, or comes out of `GIVES`, whatever stands at the others. The rules:
/// - `gone`: nobody may look in there any more after it.
/// - `looks`: it changes nothing in there. It may keep it, or hand it to a function that it gets.
/// - `turns`: the same things are in there as before, in another order.
/// - `new`: a room that it has just made, or the address of one, and in there is at most what the inputs had.
/// - `within`: an address in something that it was handed in this call, or null.
/// - `numbers`: where the numbers of this thread lie, or a table of the library's.
const UNLESS: &[(&str, &[usize], &str)] = &[
    ("gone", &[0], "free freeaddrinfo freeifaddrs globfree globfree64 if_freenameindex munmap iconv_close timer_delete realloc reallocarray"),
    ("looks", &[0], "dlsym dlvsym lcong48 seed48 putenv fopencookie pthread_exit tdestroy"),
    ("looks", &[0, 1], "alphasort alphasort64 versionsort versionsort64"),
    ("looks", &[1], "timer_create tss_set on_exit"),
    ("looks", &[2], "thrd_create"),
    ("looks", &[3], "epoll_ctl pthread_create"),
    ("looks", &[4], "qsort_r"),
    // Constant, and with addresses in it
    ("looks", &[0], "backtrace_symbols backtrace_symbols_fd fts_open fts64_open"),
    ("looks", &[1], "execv execvp writev pwritev pwritev2 pwritev64 pwritev64v2 sendmsg getopt getopt_long getopt_long_only"),
    ("looks", &[1, 2], "execve execvpe fexecve"),
    ("looks", &[2], "getaddrinfo fopencookie"),
    ("looks", &[3], "getopt_long getopt_long_only"),
    ("looks", &[2, 3], "execveat"),
    ("looks", &[4, 5], "posix_spawn posix_spawnp pidfd_spawn pidfd_spawnp"),
    ("turns", &[0], "qsort qsort_r"),
    ("new", &[GIVES], "malloc calloc aligned_alloc memalign valloc pvalloc strdup strndup wcsdup realloc reallocarray"),
    ("new", &[0], "posix_memalign"),
    ("within", &[GIVES], "memset wmemset memchr memrchr rawmemchr memmem strchr strrchr strchrnul strstr strcasestr strpbrk index rindex wcschr wcsrchr wcschrnul wcsstr wcspbrk wmemchr \
        bsearch lfind lsearch basename strptime strptime_l wcswcs __mempcpy __stpcpy __stpncpy wcpcpy wcpncpy strcpy strncpy stpcpy stpncpy strcat strncat memcpy memmove mempcpy memccpy \
        wcscpy wcsncpy wcscat wcsncat wmemcpy wmemmove wmempcpy fgets fgets_unlocked asctime_r gmtime_r"),
    ("numbers", &[GIVES], "__errno_location __ctype_b_loc __ctype_tolower_loc __ctype_toupper_loc"),
];

/// What the headers don't say: functions without a line in them, more bytes than their type has, and types that could be several ones.
const MORE: &[(&[usize], &str)] = &[
    (&[0], "llvm.va_start llvm.va_start.p0 ntp_gettime pthread_key_create"),
    (&[1], "accept accept4 getsockname getpeername"),
    (&[2], "sched_getaffinity pthread_getaffinity_np pthread_attr_getaffinity_np __xstat __xstat64 __lxstat __lxstat64 __fxstat __fxstat64"),
    (&[3], "__fxstatat __fxstatat64"),
    (&[4], "recvfrom"),
    // The last handler
    (&[GIVES], "signal bsd_signal sysv_signal ssignal sigset"),
];

/// They write what stands at these inputs, maybe in another form, and nothing else. So if all of that is constant, nothing has come from elsewhere. The
/// others only say where, and how much of it. What's behind `...` belongs to it as well.
const COPIES: &[(&[usize], &str)] = &[
    (&[], "bzero explicit_bzero"),
    (&[0], "bcopy"),
    (&[1], "strcpy strncpy stpcpy stpncpy strcat strncat strlcpy strlcat memcpy memmove mempcpy memset sprintf wcscpy wcsncpy wcscat wcsncat wmemcpy wmemmove wmempcpy wmemset"),
    (&[2], "snprintf"),
];

/// For each of these functions, one letter for what it gives and one for each input: `declared.py` says which.
pub fn letters(name: &str) -> Option<&'static str> {
    static ALL: OnceLock<FxHashMap<&str, &str>> = OnceLock::new();
    ALL.get_or_init(|| lines().map(|one| (one[0], one[1])).collect()).get(name).copied()
}

/// It only gets numbers, and gives one, or nothing.
pub fn is_only_numbers(name: &str) -> bool {
    letters(name).is_some_and(|all| all.bytes().all(|one| b"n-".contains(&one)))
}

/// All functions that stand in these headers, as long as the library has them.
pub fn of(headers: &'static [&str]) -> impl Iterator<Item = &'static str> {
    lines().filter(|one| headers.contains(&one[2]) && one.get(3) != Some(&"x")).map(|one| one[0])
}

/// What the machine code of the library shows, as letters: `declared.py` says which.
fn shows(name: &str) -> &'static str {
    static ALL: OnceLock<FxHashMap<&str, &str>> = OnceLock::new();
    ALL.get_or_init(|| lines().filter_map(|one| Some((one[0], *one.get(3)?))).collect()).get(name).copied().unwrap_or("")
}

/// They call something through an address, but that's only the kernel's own code for the clock, one of the library's functions, or what they were just handed.
const CALLS_NOBODY_ELSE: &str = "bsearch call_once lfind lsearch pthread_once tfind twalk vfork iconv iconv_close sem_clockwait sem_timedwait sem_wait sched_getcpu \
    clock clock_getres clock_gettime clock_nanosleep ftime nanosleep sleep thrd_sleep timespec_get timespec_getres usleep \
    mkdtemp mkostemp mkostemp64 mkostemps mkstemp mkstemp64 mkstemps mktemp";

/// May it call a function that somebody has handed over before, such as one of `fopencookie` or of `register_printf_specifier`?
pub fn calls_through(name: &str) -> bool {
    shows(name).contains('t') && !is_in(CALLS_NOBODY_ELSE, name)
}

/// May it call `malloc` or `free`?
pub fn allocates(name: &str) -> bool {
    shows(name).contains('a') || calls_through(name)
}

/// Does it surely do its work without waiting for anybody, be it only for a lock? So no way leads to the system from there, other than for memory, nor to
/// code that nobody can see, and it isn't handed something that only the library looks into: that could be a lock, and some of them need no system.
pub fn is_alone(name: &str) -> bool {
    letters(name).is_some_and(|one| !one[1..].contains(['f', 'o'])) && !shows(name).contains(['l', 't', 'x'])
}

/// May it send a signal, or say which ones may come?
pub fn handles_signals(name: &str) -> bool {
    // They hold all signals back for a moment, and those would have come anyway. `setuid` tells the other threads with a signal that nobody sees
    const FOR_A_MOMENT: &str = "select popen posix_spawn posix_spawnp pidfd_spawn pidfd_spawnp pthread_create thrd_create pthread_cancel \
        setuid setgid seteuid setegid setreuid setregid setresuid setresgid setgroups initgroups";
    shows(name).contains('s') && !is_in(FOR_A_MOMENT, name)
}

fn is_in(names: &str, name: &str) -> bool {
    names.split_whitespace().any(|one| one == name)
}

fn lines() -> impl Iterator<Item = Vec<&'static str>> {
    DECLARED.lines().map(|one| one.split(' ').collect())
}

/// Which inputs get something from elsewhere, and `GIVES` if it's what the function gives. And how many bytes, if they're only numbers: then whoever makes
/// an address of them is open, but nobody else is.
pub fn brought(name: &str) -> &'static [(usize, Option<u64>)] {
    static ALL: OnceLock<FxHashMap<&str, Vec<(usize, Option<u64>)>>> = OnceLock::new();
    let make = || {
        let mut all: FxHashMap<&str, Vec<(usize, Option<u64>)>> = FxHashMap::default();
        for line in lines() {
            let many = copies(line[0]).map(|_| ANY);
            // `i`: what's constant is only where the addresses stand, and not what they lead to (`readv`)
            let mut places = line[1].bytes().enumerate().filter(|one| b"wi".contains(&one.1)).map(|one| (one.0.checked_sub(1).unwrap_or(GIVES), many)).collect::<Vec<_>>();
            // Only the library looks into them, but a copy of one gives its bytes away
            places.extend(sizes(&line).filter(|one| line[1].as_bytes().get(one.0 + 1) == Some(&b'o')).filter_map(|one| Some((one.0, Some(one.1.parse().ok()?)))));
            places.sort_unstable();
            all.insert(line[0], places);
        }
        named(MORE).for_each(|(name, at)| {
            let one = all.entry(name).or_default();
            one.retain(|one| one.0 != at);
            one.push((at, None));
        });
        unless().for_each(|(_, name, at)| _ = all.get_mut(name).map(|one| one.retain(|one| one.0 != at)));
        all
    };
    ALL.get_or_init(make).get(name).map_or(&[], |one| one)
}

/// How many bytes one of the things has that this input leads to, if it's a whole number, an address, a struct, or something that only the library looks into.
pub fn one_has(name: &str, at: usize) -> Option<u64> {
    static ALL: OnceLock<FxHashMap<&str, Vec<(usize, u64)>>> = OnceLock::new();
    let all = || lines().map(|one| (one[0], sizes(&one).filter_map(|one| Some((one.0, one.1.parse().ok()?))).collect())).collect();
    ALL.get_or_init(all).get(name)?.iter().find(|one| one.0 == at).map(|one| one.1)
}

/// `0:40,2:const`: how much it may write into the input with this number, or how much one of those has: `far.rs` says who writes more than one.
fn sizes(line: &[&'static str]) -> impl Iterator<Item = (usize, &'static str)> + use<> {
    line.get(4).copied().into_iter().flat_map(|one| one.split(',')).filter_map(|one| one.split_once(':')).filter_map(|one| Some((one.0.parse().ok()?, one.1)))
}

fn named(all: &'static [(&'static [usize], &'static str)]) -> impl Iterator<Item = (&'static str, usize)> {
    all.iter().flat_map(|one| one.1.split_whitespace().flat_map(|name| one.0.iter().map(move |at| (name, *at))))
}

fn unless() -> impl Iterator<Item = (&'static str, &'static str, usize)> {
    UNLESS.iter().flat_map(|one| one.2.split_whitespace().flat_map(move |name| one.1.iter().map(move |at| (one.0, name, *at))))
}

/// Which inputs it copies, if it does nothing else.
pub fn copies(name: &str) -> Option<&'static [usize]> {
    COPIES.iter().find(|one| is_in(one.1, name)).map(|one| one.0)
}

/// Does it have a `...`?
pub fn has_more(name: &str) -> bool {
    letters(name).is_some_and(|one| one.ends_with('.'))
}

/// Why nobody here says what these need. They're open wherever somebody calls them. All others that the library has are in `system.rs`, and a test makes
/// sure that none is in neither of the two.
#[cfg(test)]
const OPEN: &[(&str, &str, &str)] = &[
    // The reason, headers of which that counts for everything that `system.rs` doesn't know, and single names
    ("asks others in the network, or belongs to the inside of what does", "resolv.h arpa/nameser.h rpc/netdb.h aliases.h", "ether_hostton ether_ntohost \
        endnetgrent getnetgrent getnetgrent_r innetgr setnetgrent rcmd rcmd_af rexec rexec_af iruserok iruserok_af ruserok ruserok_af"),
    ("goes on beside the program, and may call a function when it's done", "aio.h", "gai_cancel gai_error gai_suspend getaddrinfo_a mq_notify clone"),
    ("belongs to several programs", "mqueue.h sys/msg.h sys/sem.h sys/shm.h", "process_madvise process_mrelease process_vm_readv process_vm_writev pidfd_getfd pidfd_getpid pidfd_send_signal \
        prlimit prlimit64 clock_getcpuclockid"),
    ("calls what it got earlier", "fts.h obstack.h printf.h argp.h mcheck.h regex.h", "obstack_printf obstack_vprintf"),
    ("comes back at another place, or runs what's left for the end of a thread", "setjmp.h ucontext.h", "__pthread_register_cancel __pthread_register_cancel_defer __pthread_unregister_cancel \
        __pthread_unregister_cancel_restore __pthread_unwind_next sigreturn sigstack"),
    ("reads into places behind `...`, and nobody here follows which", "", "fwscanf swscanf wscanf vfwscanf vswscanf vwscanf \
        __isoc99_fwscanf __isoc99_swscanf __isoc99_wscanf __isoc99_vfwscanf __isoc99_vswscanf __isoc99_vwscanf \
        __isoc23_fwscanf __isoc23_swscanf __isoc23_wscanf __isoc23_vfwscanf __isoc23_vswscanf __isoc23_vwscanf"),
    ("loads or looks up code while the program runs", "dlfcn.h link.h execinfo.h sys/gmon.h sys/profil.h", "profil"),
    ("stands in a library of its own, which may get functions of this project by their names", "crypt.h", ""),
    ("one table for the whole program, and it gives back what somebody else has put there", "", "hcreate hcreate_r hdestroy hdestroy_r hsearch hsearch_r"),
    ("works with files of the system in a way that no word here says", "utmp.h utmpx.h fstab.h ttyent.h nl_types.h", "acct setlogin lckpwdf ulckpwdf sgetspent sgetspent_r sgetsgent sgetsgent_r getdate getdate_r"),
    ("changes the system, or what the program may do there", "sys/mount.h sys/swap.h sys/klog.h sys/personality.h sys/ptrace.h sys/quota.h sys/reboot.h sys/vlimit.h sys/io.h sys/fanotify.h sgtty.h", "setns unshare vhangup \
        mincore pkey_alloc pkey_free pkey_get pkey_mprotect pkey_set remap_file_pages"),
    ("no library has it, so whoever calls it brings a function of that name", "", "__frexpf32 __frexpf32x __frexpf64 __frexpf64x __getpayloadf32 __getpayloadf32x __getpayloadf64 __getpayloadf64x __lgammaf32_r __lgammaf32x_r __lgammaf64_r __lgammaf64x_r __modff32 __modff32x \
        __modff64 __modff64x __nanf32 __nanf32x __nanf64 __nanf64x __remquof32 __remquof32x __remquof64 __remquof64x __sincosf32 __sincosf32x __sincosf64 __sincosf64x"),
    ("rare", "fmtmsg.h", "__asprintf inet6_opt_append inet6_opt_find inet6_opt_finish inet6_opt_get_val inet6_opt_init inet6_opt_next inet6_opt_set_val inet6_option_alloc inet6_option_append \
        inet6_option_find inet6_option_init inet6_option_next inet6_option_space inet6_rth_add inet6_rth_getaddr inet6_rth_init inet6_rth_reverse inet6_rth_segments inet6_rth_space"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Does;

    #[test]
    fn every_function_is_known_or_open_on_purpose() {
        let known = super::super::system::library();
        let says_why = |name: &str| OPEN.iter().any(|one| is_in(one.2, name));
        let (mut missing, mut twice) = (vec![], vec![]);
        for one in lines().filter(|one| one.get(3) != Some(&"x")) {
            let (name, header) = (one[0], one[2]);
            match (known.contains_key(name), says_why(name)) {
                (true, true) => twice.push(name),
                (false, false) if !OPEN.iter().any(|one| is_in(one.1, header)) => missing.push((name, header)),
                _ => {}
            }
        }
        assert_eq!((missing, twice), (vec![], vec![]), "each needs a line in `system.rs`, or a reason in `OPEN`");
        assert_eq!(OPEN.iter().flat_map(|one| one.2.split_whitespace()).filter(|one| letters(one).is_none()).collect::<Vec<_>>(), Vec::<&str>::new(), "nobody declares these");
    }

    #[test]
    fn each_name_in_these_lists_is_declared_like_that() {
        let letter = |name: &str, at: usize| letters(name).map(|one| if at == GIVES { one.as_bytes()[0] } else { one.as_bytes()[at + 1] });
        let may_write = |name: &str, at: usize| letter(name, at).is_some_and(|one| b"wi".contains(&one));
        assert_eq!(unless().filter(|one| !may_write(one.1, one.2)).collect::<Vec<_>>(), [], "the headers don't say that these get written to");
        assert_eq!(named(MORE).filter(|one| may_write(one.0, one.1)).collect::<Vec<_>>(), [], "these are known from the headers");
        assert!(COPIES.iter().flat_map(|one| one.1.split_whitespace()).all(|one| brought(one).len() + unless().filter(|all| all.1 == one).count() > 0));
        // Each thing that only the library looks into has its size, or a reason to have none
        for line in lines() {
            let inside = line[1].bytes().skip(1).enumerate().filter(|one| one.1 == b'o').map(|one| one.0).collect::<Vec<_>>();
            let known = sizes(&line).map(|one| one.0).filter(|at| line[1].as_bytes()[at + 1] != b'w').collect::<Vec<_>>();
            assert_eq!(known, inside, "{}", line[0]);
        }
    }

    /// Who gets an address and gives one may give a place in what it got (`strstr`), and whoever gets to that can write there. For most functions, all that they
    /// get is given away anyway. Those that only answer have to say it: `IN_TEXTS`. `real_calls.py` looks where each address really leads.
    #[test]
    fn addresses_inside_of_an_input() {
        let (known, mut wrong) = (super::super::system::library(), vec![]);
        for one in lines().filter(|one| one[1].starts_with('w') && one[1][1..].contains(['r', 'i', 'w', 'f', 'o', '.'])) {
            let only_answers = known.get(one[0]).is_some_and(|one| !matches!(one.does, Does::Anything | Does::Room { .. } | Does::Resizes { .. }));
            // One in the environment, and a new one
            let leads_elsewhere = is_in("getenv secure_getenv fopen fopen64", one[0]);
            if (only_answers && !leads_elsewhere) != is_in(super::super::calls::IN_TEXTS, one[0]) {
                wrong.push(one[0]);
            }
        }
        assert_eq!(wrong, Vec::<&str>::new());
    }

    #[test]
    fn what_the_machine_code_shows() {
        assert!(calls_through("fputs") && calls_through("warnx") && !calls_through("strlen") && !calls_through("nanosleep"));
        assert!(allocates("regcomp") && allocates("wcsdup") && !allocates("memcpy") && !allocates("time"));
        assert!(handles_signals("ppoll") && handles_signals("kill") && !handles_signals("poll") && !handles_signals("fork"));
        assert!(["strlen", "strtol", "qsort_r", "memcpy", "strdup", "malloc_usable_size", "sigemptyset"].map(is_alone) == [true, true, false, true, true, true, false]);
        // A pipe, a file that's locked, a stream, a lock that needs no system, one inside of the library, and something that nobody knows
        let waits = "read write open flock system close fputs feof fclose pthread_spin_lock sem_trywait pthread_mutex_unlock rand usleep waitpid send syscall mine";
        assert_eq!(waits.split(' ').filter(|one| is_alone(one)).collect::<Vec<_>>(), Vec::<&str>::new());
        assert!(CALLS_NOBODY_ELSE.split_whitespace().all(|one| shows(one).contains('t')));
    }

    #[test]
    fn what_comes_from_elsewhere() {
        assert_eq!((brought("read"), brought("strtol"), brought("pthread_create"), brought("strcpy")), (&[(1, None)][..], &[(1, None)][..], &[(0, None)][..], &[(0, Some(ANY))][..]));
        assert_eq!((brought("getcwd"), brought("mine"), brought("sigaddset"), brought("sigismember")), (&[(0, None), (GIVES, None)][..], &[][..], &[(0, Some(128))][..], &[][..]));
    }
}
