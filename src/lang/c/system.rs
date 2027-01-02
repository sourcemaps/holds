//! What the functions of the C library and of the system need, by their whole names. What isn't here is open.

use super::build::{hash_bytes, plain};
use super::types::Files;
use crate::core::form::{Is, Kind, Step, Symbol, Text, Unit, What, Who};
use crate::core::words::Needs;
use crate::lang::{Bodies, Calls, Does, Gets, Has, Keeps as Leaves, Outside, Runs, Writes};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// What each function of the library does, one line each. `tests/rebuild/claims/take.py` makes it out of a list where somebody says for each line where that has been read. Who isn't in there, or is
/// `unasked`, is open wherever somebody calls it. What only happens because somebody has handed something over before isn't in there either: `later.rs` says that.
const CLAIMS: &str = include_str!("library.tsv");

/// Most of the time, what stands there is all that they need. But sometimes it isn't, and this is why.
const MOSTLY: &[(&str, &str)] = &[
    ("dlopen dlmopen", "loads code at run time"),
    ("dlsym dlvsym", "looks up a function by its name at run time"),
    ("syscall", "makes a call to the system directly"),
];

/// No functions of the library, but words that `calls.rs` or the compiler puts there. They call nothing, keep nothing, and only look at what they're handed.
const OWN: &str = "holds.either holds.ends holds.unclear __holds_scanned __holds_fills __holds_may_fill __holds_within __holds_found __holds_looks __holds_looks_there __holds_there llvm.stacksave llvm.stacksave.p0";
/// The same, but what they give says something about the bytes that they've seen, and maybe those are the ones of an address. `__holds_strstr` stands for `strstr` where everybody sees the room.
const OWN_ANSWERS: &str = "__holds_compare __holds_strcspn __holds_strspn __holds_strpbrk __holds_strstr __holds_strcasestr __holds_strchrnul __holds_memmem __holds_memrchr";
/// The same, but they write something into it.
const OWN_WRITES: &str = "holds.brings holds.numbers __holds_read llvm.stackrestore llvm.stackrestore.p0 llvm.va_start llvm.va_start.p0 llvm.va_copy llvm.va_copy.p0";
/// Instructions of the processor that say something which nobody here knows.
const ASKS: [(&str, &str); 2] = [
    ("random", "llvm.x86.rdrand.16 llvm.x86.rdrand.32 llvm.x86.rdrand.64 llvm.x86.rdseed.16 llvm.x86.rdseed.32 llvm.x86.rdseed.64"),
    ("clock", "llvm.x86.rdtsc llvm.x86.rdtscp llvm.readcyclecounter llvm.readsteadycounter"),
];

/// They print, or write a text, and only look at what stands behind `...`, unless there's a `%n`.
pub const PRINTS: &str = "printf fprintf dprintf sprintf snprintf asprintf syslog";
/// These print what stands behind `...` as well, but how much they look at isn't said here. The last input in front of it is a
/// text that says how, and without a `%n` in there, they write nothing to it.
pub const SAYS: &str = "warn warnx err errx error error_at_line";




/// Who prints by a format may print the address itself, with `%p`. Next to those of `PRINTS` and `SAYS`, C's reader says when that happens (`SHOWN`). The ones behind it get a list
/// that has all the others in it, so what lies behind that goes out anyway.
const BY_FORMAT: &str = "swprintf wprintf fwprintf";
const BY_A_LIST: &str = "vprintf vfprintf vdprintf vsprintf vsnprintf vasprintf vswprintf vwprintf vfwprintf vsyslog vwarn vwarnx verr verrx";
pub const SHOWN: &str = "holds.shown";
/// They don't look at what lies behind their inputs: they only write there, give it back, or hand it to somebody who gets named. Or they copy it as it is, and who reads the copy finds the same.
/// `lsearch` copies as well, but nobody here follows where to, so it isn't one of them.
/// Everybody else who gets an address may give away what he has read there, in what he gives, writes, or asks the system for, and maybe those are the bytes of an address.
const LOOKS_AWAY: &str = "free realloc reallocarray munmap madvise mprotect msync freeaddrinfo freeifaddrs if_freenameindex globfree globfree64 iconv_close memset bzero explicit_bzero wmemset \
    memcpy mempcpy memmove bcopy posix_memalign pipe pipe2 socketpair arc4random_buf getrandom getentropy \
    qsort qsort_r bsearch lfind tsearch tfind tdelete twalk tdestroy pthread_once call_once pthread_create thrd_create atexit at_quick_exit on_exit __cxa_atexit __cxa_thread_atexit_impl \
    pthread_atfork pthread_key_create tss_create signal bsd_signal sysv_signal \
    fstat fstat64 getcwd getwd getgroups getresuid getresgid gettimeofday time times uname sysinfo getrlimit getrlimit64 getrusage clock_gettime clock_getres timespec_get timespec_getres ftime \
    pthread_join pthread_tryjoin_np thrd_join pthread_attr_getstack pthread_attr_getstacksize pthread_attr_getguardsize wait waitpid wait3 wait4 waitid";
/// What these write comes from elsewhere, and is never the address of one of their own inputs: numbers, texts, what the system says, room of their own. What lies behind their inputs is known to everybody
/// anyway, since they look at it. Whoever isn't in here keeps the words of the table, because he may put an input somewhere, as `strtol` does to say where the number ends, `tsearch` with its key,
/// `getpwnam_r` with its buffer, and `getopt_long` with the list that it sorts. **So in doubt, a function isn't in here.** `c.md` says for each kind why it is.
const ONLY_FROM_ELSEWHERE: &str = "__argz_stringify __stpcpy __stpncpy __xpg_basename __xpg_strerror_r accept accept4 adjtime adjtimex arc4random_buf argz_add argz_add_sep argz_append argz_create \
    argz_create_sep argz_insert argz_replace argz_stringify asctime_r asprintf bindresvport c16rtomb c32rtomb c8rtomb canonicalize canonicalizef canonicalizef32 canonicalizef32x canonicalizef64 \
    canonicalizef64x canonicalizel cfmakeraw cfsetispeed cfsetospeed cfsetspeed clock_adjtime clock_getres clock_gettime clock_nanosleep confstr copy_file_range ctermid ctime_r cuserid dirname \
    drand48_r ecvt ecvt_r epoll_pwait epoll_pwait2 epoll_wait erand48 erand48_r ether_aton_r ether_line ether_ntoa_r eventfd_read fcvt fcvt_r fegetenv fegetexceptflag fegetmode feholdexcept fgets \
    fgets_unlocked fgetws fgetws_unlocked fgetxattr flistxattr forkpty fread fread_unlocked frexp frexpf frexpf32 frexpf32x frexpf64 frexpf64x frexpl fstat fstat64 fstatat fstatat64 fstatfs \
    fstatfs64 fstatvfs fstatvfs64 ftime gcvt getaddrinfo getcpu getcwd getdents64 getdirentries getdirentries64 getdomainname getentropy getgrouplist getgroups gethostname getifaddrs \
    getipv4sourcefilter getitimer getloadavg getlogin_r getnameinfo getpeername getpw getrandom getresgid getresuid getrlimit getrlimit64 getrusage gets getsockname getsockopt getsourcefilter \
    gettimeofday getwd getxattr glob glob64 gmtime_r if_indextoname inet_aton inet_net_ntop inet_net_pton inet_neta inet_nsap_addr inet_nsap_ntoa inet_ntop inet_pton jrand48 jrand48_r lcong48_r \
    lgamma_r lgammaf32_r lgammaf32x_r lgammaf64_r lgammaf64x_r lgammaf_r lgammal_r lgetxattr listxattr llistxattr localtime_r lrand48_r lstat lstat64 madvise mbrtoc16 mbrtoc32 mbrtoc8 mbrtowc \
    mbstowcs mbtowc memfrob mkdtemp mkostemp mkostemp64 mkostemps mkostemps64 mkstemp mkstemp64 mkstemps mkstemps64 mktemp mktime mmap mmap64 modf modff modff32 modff32x modff64 modff64x modfl \
    mrand48_r mremap name_to_handle_at nanosleep nrand48 nrand48_r ntp_adjtime ntp_gettimex openpty pidfd_spawn pidfd_spawnp pipe pipe2 poll posix_spawn posix_spawnattr_getcgroup_np \
    posix_spawnattr_getflags posix_spawnattr_getpgroup posix_spawnattr_getschedparam posix_spawnattr_getschedpolicy posix_spawnp ppoll pread pread64 pselect pthread_attr_getdetachstate \
    pthread_attr_getguardsize pthread_attr_getinheritsched pthread_attr_getschedparam pthread_attr_getschedpolicy pthread_attr_getscope pthread_attr_getstacksize pthread_barrierattr_getpshared \
    pthread_clockjoin_np pthread_condattr_getclock pthread_condattr_getpshared pthread_create pthread_getcpuclockid pthread_getname_np pthread_getschedparam pthread_join pthread_mutex_getprioceiling \
    pthread_mutex_setprioceiling pthread_mutexattr_getprioceiling pthread_mutexattr_getprotocol pthread_mutexattr_getpshared pthread_mutexattr_getrobust pthread_mutexattr_gettype \
    pthread_rwlockattr_getkind_np pthread_rwlockattr_getpshared pthread_setcancelstate pthread_setcanceltype pthread_timedjoin_np pthread_tryjoin_np ptsname_r qecvt qecvt_r qfcvt qfcvt_r qgcvt \
    rand_r read readlink readlinkat realpath recv recvfrom regerror regexec remquo remquof remquof32 remquof32x remquof64 remquof64x remquol rresvport rresvport_af scandir scandir64 scandirat \
    scandirat64 sched_getparam sched_rr_get_interval seed48_r select sem_getvalue sendfile sendfile64 sendmmsg setitimer setpayload setpayloadf setpayloadf32 setpayloadf32x setpayloadf64 \
    setpayloadf64x setpayloadl setpayloadsig setpayloadsigf setpayloadsigf32 setpayloadsigf32x setpayloadsigf64 setpayloadsigf64x setpayloadsigl sigaction sigtimedwait sigwait sigwaitinfo sincos \
    sincosf sincosf32 sincosf32x sincosf64 sincosf64x sincosl socketpair splice stat stat64 statfs statfs64 statvfs statvfs64 statx strerror_r strfmon strfmon_l strfromd strfromf strfromf32 \
    strfromf32x strfromf64 strfromf64x strfroml strfry strftime strftime_l strptime strptime_l strxfrm strxfrm_l swab swprintf sysinfo tcgetattr thrd_create thrd_join thrd_sleep time timegm \
    timelocal timer_create timer_gettime timer_settime timerfd_gettime timerfd_settime times timespec_get timespec_getres tmpnam tmpnam_r tss_create ttyname_r uname vmsplice wait wait3 wait4 waitid \
    waitpid wcpcpy wcpncpy wcrtomb wcsftime wcsftime_l wcslcat wcslcpy wcstombs wcsxfrm wcsxfrm_l wctomb wordexp wordfree";

/// They also write where an address in there leads to, and `calls.rs` only says what comes into the inputs themselves. `envz_strip` moves its list within the room where it lies.
const DEEP: &str = "readv preadv preadv64 preadv2 preadv64v2 recvmsg recvmmsg iconv getline getdelim __getdelim argz_delete envz_add envz_merge envz_remove envz_strip";

/// Null is never allowed for these inputs. glibc 2.39 says so in its headers, older ones and other systems only in their manuals. Taken from what clang shows of those headers (`NonNullAttr`).
pub const NOT_NULL: &[(&[usize], &str)] = &[
    (&[0], "access adjtimex arc4random_buf at_quick_exit atexit atof atoi atol atoll basename bzero chdir chmod chown chroot clearerr clearerr_unlocked closedir creat creat64 dirfd \
        eaccess erand48 euidaccess fclose feof feof_unlocked ferror ferror_unlocked fgetc fgetc_unlocked fgetpos fgetpos64 fileno fprintf fscanf fseek fseeko fseeko64 fsetpos \
        fsetpos64 ftell ftello ftello64 ftime getc getc_unlocked getdomainname getenv gethostname getloadavg getlogin_r getpwnam gettimeofday getwd jrand48 lchown lcong48 lutimes \
        memchr memrchr memset mkdir mkdtemp mkfifo mknod mkostemp mkostemp64 mkostemps mkstemp mkstemp64 mkstemps mktemp nrand48 on_exit open open64 opendir pathconf pclose \
        posix_memalign posix_spawn_file_actions_adddup2 posix_spawn_file_actions_destroy posix_spawn_file_actions_init posix_spawnattr_destroy posix_spawnattr_init \
        posix_spawnattr_setflags posix_spawnattr_setpgroup pthread_attr_destroy pthread_attr_init pthread_attr_setdetachstate pthread_attr_setstacksize pthread_cond_broadcast \
        pthread_cond_destroy pthread_cond_init pthread_cond_signal pthread_condattr_destroy pthread_condattr_init pthread_condattr_setclock pthread_key_create \
        pthread_mutex_destroy pthread_mutex_init pthread_mutex_lock pthread_mutex_trylock pthread_mutex_unlock pthread_mutexattr_destroy pthread_mutexattr_init \
        pthread_mutexattr_settype pthread_rwlock_destroy pthread_rwlock_init pthread_rwlock_rdlock pthread_rwlock_tryrdlock pthread_rwlock_trywrlock pthread_rwlock_unlock \
        pthread_rwlock_wrlock putenv readdir readdir64 rewind rewinddir rmdir secure_getenv seed48 seekdir sem_destroy sem_init sem_post sem_trywait sem_wait setbuf setbuffer \
        sethostname setlinebuf setstate setvbuf sigaddset sigdelset sigemptyset sigfillset sigismember sigpending sigsuspend sigtimedwait sigwaitinfo strchr strchrnul strdup \
        strlen strndup strnlen strrchr strtod strtof strtol strtold strtoll strtoul strtoull telldir timespec_get truncate truncate64 unlink unsetenv utime utimes vfprintf \
        vfscanf"),
    (&[1], "clock_gettime clock_settime dlsym epoll_pwait epoll_pwait2 epoll_wait faccessat fchmodat fchownat fexecve fputc fputc_unlocked fputs fputs_unlocked fstat fstat64 fstatfs \
        fstatfs64 fstatvfs fstatvfs64 getrlimit getrlimit64 initstate mkdirat mkfifoat mknodat openat openat64 pthread_getattr_np pthread_setname_np ptsname_r putc putc_unlocked \
        setenv setrlimit setrlimit64 strerror_r strtok strxfrm ttyname_r ungetc unlinkat utimensat"),
    (&[2], "fgets fgets_unlocked freopen freopen64 getline"),
    (&[3], "fread fread_unlocked fwrite fwrite_unlocked getdelim"),
    (&[0, 1], "alphasort bcmp bcopy execl execle execlp execv execve execvp execvpe ftw ftw64 link lstat lstat64 memcmp memcpy memmove mempcpy nftw nftw64 posix_spawnattr_setsigdefault \
        posix_spawnattr_setsigmask pthread_attr_getguardsize pthread_attr_getstacksize pthread_cond_wait pthread_mutex_timedlock pthread_once readlink scandir scandir64 \
        sem_timedwait sigwait stat stat64 statfs statfs64 statvfs statvfs64 stpcpy stpncpy strcasecmp strcasestr strcat strcmp strcoll strcpy strcspn strlcat strlcpy strncasecmp \
        strncat strncmp strncpy strpbrk strsep strspn strstr symlink versionsort"),
    (&[0, 2], "memmem pthread_create symlinkat"),
    (&[0, 3], "qsort qsort_r"),
    (&[1, 2], "dlvsym fstatat fstatat64 getopt getopt_long getopt_long_only readlinkat strtok_r"),
    (&[1, 3], "linkat"),
    (&[1, 4], "posix_spawn posix_spawnp statx"),
    (&[0, 1, 2], "pthread_attr_getstack pthread_cond_timedwait readdir64_r readdir_r"),
    (&[0, 1, 4], "bsearch pidfd_spawnp"),
    (&[0, 2, 3], "strftime"),
    (&[1, 2, 4], "getpwuid_r"),
    (&[0, 1, 2, 4], "getpwnam_r"),
];


/// They change nothing that this program can see. Texts that they get are taken as right.
const ANSWERS: &str = "printf puts putchar putchar_unlocked perror fprintf dprintf syslog fputs fputs_unlocked fputc fputc_unlocked putc putc_unlocked \
    fwrite fwrite_unlocked fflush fflush_unlocked write pwrite pwrite64 send sendto \
    open open64 openat openat64 creat creat64 fopen fopen64 close fclose fileno feof ferror lseek lseek64 access unlink rename mkdir rmdir chdir system \
    getenv secure_getenv atoi atol atoll atof fnmatch strcasecmp strncasecmp strcoll strchrnul strstr strcasestr strspn strcspn strpbrk memrchr memmem \
    srand srandom srand48 getpid getppid getuid geteuid getgid getegid clock isatty isascii sched_getcpu getpagesize sysconf gettid \
    floor ceil trunc round rint nearbyint sqrt cbrt hypot fmod fma pow exp exp2 expm1 log log2 log10 log1p fabs fmin fmax fdim copysign \
    sin cos tan asin acos atan atan2 sinh cosh tanh asinh acosh atanh erf erfc tgamma difftime \
    floorf ceilf truncf roundf rintf nearbyintf sqrtf cbrtf hypotf fmodf fmaf powf expf exp2f expm1f logf log2f log10f log1pf fabsf fminf fmaxf fdimf copysignf \
    sinf cosf tanf asinf acosf atanf atan2f sinhf coshf tanhf asinhf acoshf atanhf erff erfcf tgammaf \
    llvm.stacksave llvm.stacksave.p0";


/// Is this a variable of the library?
pub fn is_variable(name: &str) -> bool {
    static ALL: OnceLock<FxHashSet<&str>> = OnceLock::new();
    let all = || claims().iter().filter(|one| one.1.needs != Needs::NOTHING && super::declared::letters(one.0).is_none()).map(|one| one.0).collect();
    ALL.get_or_init(all).contains(name)
}

/// All that each of them does by itself, whoever calls it. **Whoever takes this asks `later.rs` as well** what somebody in the project has handed over before: a stream's own functions, or a handler.
pub fn library() -> FxHashMap<Text, Outside> {
    let word = |words: &str| words.split_whitespace().fold(Needs::NOTHING, |all, one| all | Needs::word(one).expect("a word for a need"));
    let mut all: FxHashMap<Text, Outside> = claims().iter().map(|one| (one.0.into(), one.1.clone())).collect();
    // They only calculate, as long as they only get numbers and give one
    for name in super::declared::of(&["math.h", "complex.h", "tgmath.h", "stdbit.h"]).filter(|one| super::declared::is_only_numbers(one)) {
        all.entry(name.into()).or_insert_with(|| Outside { writes: Writes::Nothing, ..Outside::quiet() });
    }
    let mut put = |names: &str, one: Outside| names.split_whitespace().for_each(|name| _ = all.insert(name.into(), one.clone()));
    put(OWN, Outside { writes: Writes::Nothing, ..Outside::quiet() });
    put(OWN_ANSWERS, Outside { writes: Writes::Nothing, keeps: Leaves::Bytes, ..Outside::quiet() });
    put(OWN_WRITES, Outside::quiet());
    put("__holds_resize", Outside { writes: Writes::Nothing, has: Has::New, ..Outside::quiet() });
    put(super::calls::OTHERS, Outside { writes: Writes::Nothing, is_alone: false, ..Outside::quiet() });
    // Somebody sees this address, and may come back with it
    put(SHOWN, Outside { keeps: Leaves::Everything, writes: Writes::Nothing, does: Does::Nothing, ..Outside::quiet() });
    ASKS.iter().for_each(|one| put(one.1, Outside { needs: word(one.0), writes: Writes::Nothing, is_alone: false, ..Outside::quiet() }));
    for (names, why) in MOSTLY {
        names.split_whitespace().for_each(|name| {
            let needs = all.get(name).map_or(Needs::NOTHING, |one| one.needs);
            all.insert(name.into(), Outside { needs, ..Outside::open(*why) });
        });
    }
    let does = [
        (ANSWERS, Does::Answers),
        // `calls.rs` says what they write
        (super::calls::SCANS, Does::Answers),
        ("holds.either", Does::Answers),
        ("holds.ends exit _exit _Exit abort quick_exit err errx verr verrx", Does::Ends),
        ("__assert_fail __assert_perror_fail __assert __stack_chk_fail", Does::Crashes),
        // `later::settle` says when others do something in between
        ("holds.brings holds.numbers __holds_others llvm.stackrestore llvm.stackrestore.p0", Does::Nothing),
        ("malloc", Does::Room { size: 0, is_zero: false, may_fail: true }),
        ("free", Does::Frees(0)),
        ("__holds_resize", Does::Resizes { at: 0, size: 1, may_fail: true }),
        ("__holds_compare", Does::ComparesBytes),
    ];
    for (names, does) in does {
        names.split_whitespace().for_each(|name| all.get_mut(name).expect("a name from above").does = does.clone());
    }
    "fork vfork _Fork forkpty".split(' ').for_each(|name| all.get_mut(name).expect("a name from above").is_twice = true);
    let mut writes = |names: &str, writes: Writes| names.split_whitespace().for_each(|name| all.get_mut(name).expect("a name from above").writes = writes);
    writes("holds.numbers __holds_read", Writes::Numbers);
    writes("holds.brings", Writes::There);
    // With a `%n`, whoever prints writes as well, and nobody says where that goes
    [PRINTS, SAYS, BY_FORMAT, BY_A_LIST, "llvm.va_start llvm.va_start.p0"].iter().for_each(|names| writes(names, Writes::Anything));
    for (name, one) in all.iter_mut().filter(|one| one.1.open.is_none()) {
        // `r`, `i` and `w`: the headers say that it gets the address of something. Whoever looks there may give away what he has read, also in what he gives himself, and maybe those are the bytes
        // of an address: `strcmp` says for each bit of it whether it's set
        if one.keeps == Leaves::Nothing && super::declared::letters(name).is_some_and(|one| one.bytes().skip(1).any(|one| b"riw".contains(&one))) && !is_in(LOOKS_AWAY, name) {
            one.keeps = Leaves::Bytes;
        }
    }
    all
}

/// The lines of `CLAIMS`.
fn claims() -> &'static [(&'static str, Outside)] {
    static ALL: OnceLock<Vec<(&str, Outside)>> = OnceLock::new();
    ALL.get_or_init(|| CLAIMS.lines().filter(|one| !one.starts_with('#')).map(|line| claim(line).unwrap_or_else(|| panic!("`library.tsv`: nobody understands `{line}`"))).collect())
}

/// For a proof: does nobody else get a turn in there? Nothing for a name that isn't in the list.
pub fn is_alone(name: &str) -> Option<bool> {
    static ALL: OnceLock<FxHashMap<&str, bool>> = OnceLock::new();
    ALL.get_or_init(|| claims().iter().filter(|one| one.1.open.is_none()).map(|one| (one.0, one.1.runs_alone())).collect()).get(name).copied()
}

fn claim(line: &'static str) -> Option<(&'static str, Outside)> {
    let parts: Vec<&str> = line.split('\t').collect();
    let [name, calls, has, writes, keeps, is_alone, needs] = parts[..] else { return (parts.len() == 2 && parts[1] == "unasked").then(|| (parts[0], Outside::unasked())) };
    let (calls, runs) = calls.split_once(' ').unwrap_or((calls, "All"));
    let known = Outside {
        needs: if needs == "-" { Needs::NOTHING } else { needs.split(' ').map(Needs::word).try_fold(Needs::NOTHING, |all, one| Some(all | one?))? },
        calls: match calls { "Always" => Calls::Always, "Now" => Calls::Now, "Nobody" => Calls::Nobody, _ => return None },
        runs: self::runs(runs)?,
        has: match has { "Anything" => Has::Anything, "Inputs" => Has::Inputs, "New" => Has::New, "Empty" => Has::Empty, _ => return None },
        writes: match writes { "Anything" => Writes::Anything, "Typed" => Writes::Typed, "Nothing" => Writes::Nothing, _ => return None },
        keeps: match keeps { "Everything" => Leaves::Everything, "Bytes" => Leaves::Bytes, "BytesBehind" => Leaves::BytesBehind, "Nothing" => Leaves::Nothing, _ => return None },
        is_alone: match is_alone { "alone" => true, "others" => false, _ => return None },
        ..Outside::quiet()
    };
    Some((name, known))
}

/// `Inputs(2; Input(3))`: only the input with the number 2, and it gets the one with the number 3. `Behind(1,16; ..)`: what lies 16 bytes behind the input with the number 1. There are a few dozen of
/// these, and they stay as long as the program runs.
fn runs(text: &str) -> Option<Runs> {
    if text == "All" {
        return Some(Runs::All);
    }
    let (how, inside) = text.strip_suffix(')')?.split_once('(')?;
    let (which, gets) = inside.split_once(';')?;
    let numbers = |text: &str| text.split(',').map(|one| one.trim().parse::<u16>().ok()).collect::<Option<Vec<u16>>>();
    let which = numbers(which)?;
    let mut found = vec![];
    let mut rest = gets.trim();
    while !rest.is_empty() {
        let end = rest.find([',', '(']).unwrap_or(rest.len());
        let (word, mut further) = rest.split_at(end);
        let mut at = vec![];
        if let Some(inside) = further.strip_prefix('(') {
            let (first, behind) = inside.split_once(')')?;
            (at, further) = (numbers(first)?, behind);
        }
        found.push(match (word, &at[..]) {
            ("Number", []) => Gets::Number,
            ("Input", [one]) => Gets::Input(*one as u8),
            ("Behind", [one]) => Gets::Behind(*one as u8),
            ("Item", [list, size]) => Gets::Item(*list as u8, *size as u8),
            ("At", [one, off]) => Gets::At(*one as u8, *off),
            _ => return None,
        });
        rest = further.trim_start_matches(',').trim();
    }
    let gets = Vec::leak(found);
    match (how, &which[..]) {
        ("Inputs", all) => Some(Runs::Inputs(Vec::leak(all.iter().map(|one| *one as u8).collect()), gets)),
        ("Behind", [one, off]) => Some(Runs::Behind(*one as u8, *off, gets)),
        _ => None,
    }
}

/// The same for C's own reader. That one says next to each call what gets written into which input, and which addresses get printed (`calls.rs`), so nobody has to think of the worst there.
/// **Only what it really says may be taken off here.** Rust has no such reader, and goes by `library`.
pub fn beside_calls() -> FxHashMap<Text, Outside> {
    let mut all = library();
    for (name, one) in all.iter_mut().filter(|one| one.1.open.is_none()) {
        // What gets written through a list of inputs, or where an address leads that lies behind one, nobody says there
        let is_unsaid = [DEEP, super::calls::SCANS_A_LIST, BY_A_LIST].iter().any(|names| is_in(names, name));
        let is_said = super::declared::has_more(name) || super::declared::brought(name).iter().any(|one| one.0 != super::declared::GIVES);
        if matches!(one.writes, Writes::Anything | Writes::Typed) && is_said && !is_unsaid {
            // The reader says that something comes in there, but not that it may come out of another input, bit by bit: `posix_spawnattr_setsigmask`
            if one.writes == Writes::Anything && one.keeps == Leaves::Nothing && !is_in(LOOKS_AWAY, name) {
                one.keeps = Leaves::Bytes;
            }
            // Where an address may come in, it needn't be one from elsewhere
            let may_be_own = super::declared::brought(name).iter().any(|one| one.0 != super::declared::GIVES && one.1.is_none()) && !is_in(ONLY_FROM_ELSEWHERE, name);
            one.writes = if may_be_own { Writes::Typed } else { Writes::Nothing };
        }
        if is_in(PRINTS, name) || is_in(SAYS, name) {
            one.keeps = Leaves::Bytes;
        }
    }
    all
}

fn is_in(names: &str, name: &str) -> bool {
    names.split_whitespace().any(|one| one == name)
}

/// What some of them do with memory and numbers. `library.c` says it in C, and it only gets compiled when a proof wants to know.
struct Library {
    kept: PathBuf,
    unit: OnceLock<Option<Arc<Unit>>>,
}

const LIBRARY: &str = include_str!("library.c");

pub fn bodies(kept: &Path) -> Arc<dyn Bodies> {
    Arc::new(Library { kept: kept.into(), unit: OnceLock::new() })
}

/// The library for a project that has functions with these names itself. Then nobody may take the library's for them.
pub struct Without {
    library: Arc<dyn Bodies>,
    names: Vec<Text>,
    /// Other names of its functions, from `exact.rs`.
    exact: Vec<(Text, Text)>,
    unit: OnceLock<Arc<Unit>>,
}

impl Without {
    pub fn new(library: Arc<dyn Bodies>, exact: Vec<(Text, Text)>, names: impl Iterator<Item = Text>) -> Self {
        static WORDS: OnceLock<FxHashSet<&str>> = OnceLock::new();
        let words = WORDS.get_or_init(|| LIBRARY.split(|one: char| !one.is_alphanumeric() && one != '_').collect());
        let mut names: Vec<Text> = names.filter(|one| words.contains(&**one)).collect();
        names.sort_unstable();
        Without { library, names, exact, unit: OnceLock::new() }
    }
}

impl Bodies for Without {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        let name = self.exact.iter().find(|one| *one.0 == *name).map_or(name, |one| &*one.1);
        if self.names.iter().any(|one| **one == *name) {
            return None;
        }
        let whole = self.library.find(name)?;
        // Whoever fetches one function gets the names of all others with it. Only the library itself still calls its own ones.
        let hide = || {
            let mut unit = Unit::clone(&whole);
            unit.symbols.iter_mut().filter(|one| self.names.contains(&one.name)).for_each(|one| one.is_private = true);
            for (new, old) in &self.exact {
                let known = unit.symbols.iter().find(|one| one.name == *old && !one.is_private && one.is != Is::Elsewhere).cloned();
                unit.symbols.extend(known.map(|one| Symbol { name: new.clone(), ..one }));
            }
            Arc::new(unit)
        };
        Some(self.unit.get_or_init(hide).clone())
    }

    fn mark(&self) -> Option<u64> {
        self.library.mark()
    }

    /// Somebody may call `flock` in another way in `b.c`, and that's nothing that the proofs of `a.c` lean on.
    fn besides(&self) -> Option<Vec<(Text, u64)>> {
        let mark = |other: Option<&Text>, name: &Text| hash_bytes(format!("{other:?}{}", self.names.contains(name)).as_bytes());
        Some(self.names.iter().map(|one| (one.clone(), mark(None, one))).chain(self.exact.iter().map(|(new, old)| (new.clone(), mark(Some(old), old)))).collect())
    }
}

impl Bodies for Library {
    fn find(&self, name: &str) -> Option<Arc<Unit>> {
        let make = || {
            let ir = plain(LIBRARY, &self.kept)?;
            // As if it belonged to the project: whatever goes wrong in a library's own functions, the core lets pass
            let mut unit = crate::llvm::read(&ir, &Files::of(&self.kept));
            let stops = [("__holds_nobody_knows", super::calls::ODD), ("__holds_too_long", super::calls::TOO_LONG)];
            let stops = stops.map(|(name, why)| (unit.symbols.iter().position(|one| *one.name == *name), why));
            for step in unit.functions.iter_mut().flat_map(|one| &mut one.blocks).flat_map(|one| &mut one.steps) {
                if let What::Call { who: Who::Known(name), .. } = &step.what
                    && let Some((_, why)) = stops.iter().find(|one| one.0 == Some(name.at()))
                {
                    step.what = What::Unknown { to: None, kind: Kind::Nothing, why: (*why).into(), is_harmless: false };
                }
            }
            // Others get on wherever it may wait. Whether there are any, `later::settle` says
            let others = unit.symbol(super::calls::OTHERS);
            for one in unit.functions.iter_mut().filter(|one| matches!(&unit.symbols[one.symbol.at()], Symbol { name, is_private: false, .. } if !super::later::is_alone(name))) {
                let what = What::Call { to: None, kind: Kind::Nothing, who: Who::Known(others), args: vec![], if_crash: None };
                one.blocks[0].steps.insert(0, Step { place: one.place, what });
            }
            Some(Arc::new(unit))
        };
        let unit = self.unit.get_or_init(make).as_ref()?;
        super::names::defined(unit).any(|one| **one == *name).then(|| unit.clone())
    }

    fn mark(&self) -> Option<u64> {
        // If clang has failed, or there's none, it may be there the next time
        (!matches!(self.unit.get(), Some(None))).then(|| hash_bytes(LIBRARY.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_say_that_it_comes_from_elsewhere_who_get_asked() {
        let (all, brought) = (library(), super::super::declared::brought);
        let is_asked = |name: &str| {
            let writes = all.get(name).is_some_and(|one| one.open.is_none() && matches!(one.writes, Writes::Anything | Writes::Typed));
            writes && (brought(name).iter().any(|one| one.0 != super::super::declared::GIVES && one.1.is_none())) && ![DEEP, super::super::calls::SCANS_A_LIST, BY_A_LIST].iter().any(|names| is_in(names, name))
        };
        assert_eq!(ONLY_FROM_ELSEWHERE.split_whitespace().filter(|one| !is_asked(one)).collect::<Vec<_>>(), Vec::<&str>::new());
        let moves_or_sorts = "getopt getopt_long getopt_long_only getline getdelim argz_delete envz_add envz_merge envz_remove envz_strip strtol strtok_r strsep tsearch lsearch getpwnam_r readdir_r";
        assert_eq!(moves_or_sorts.split(' ').filter(|one| is_in(ONLY_FROM_ELSEWHERE, one)).collect::<Vec<_>>(), Vec::<&str>::new());
    }

    #[test]
    fn each_line_of_the_list_is_understood() {
        let all = claims();
        assert!(all.len() > 1500 && all.iter().filter(|one| one.1.is_unasked()).count() < 60);
        let of = |name: &str| all.iter().find(|one| one.0 == name).unwrap().1.clone();
        let (sort, thread, timer) = (of("qsort_r"), of("pthread_create"), of("timer_create"));
        assert_eq!((sort.calls, sort.runs), (Calls::Now, Runs::Inputs(&[3], &[Gets::Item(0, 2), Gets::Item(0, 2), Gets::Input(4)])));
        assert_eq!((thread.calls, thread.runs, thread.needs), (Calls::Always, Runs::Inputs(&[2], &[Gets::Input(3)]), Needs::word("threads").unwrap()));
        assert_eq!((timer.calls, timer.runs), (Calls::Always, Runs::Behind(1, 16, &[Gets::At(1, 0)])));
        assert_eq!((of("malloc").has, of("read").writes, of("putenv").keeps, of("strlen").is_alone, of("isatty").is_alone), (Has::Empty, Writes::Anything, Leaves::Everything, true, false));
        for bad in ["a\tNow\tInputs\tTyped\tNothing\talone", "a\tNow Inputs(1)\tInputs\tTyped\tNothing\talone\t-", "a\tNobody\tInputs\tTyped\tNothing\talone\tfire", "a\tSoon\tInputs\tTyped\tNothing\talone\t-"] {
            assert!(claim(bad).is_none(), "{bad}");
        }
    }
}
