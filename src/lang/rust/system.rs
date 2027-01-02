//! What the system's own functions are for. The only list here that's written by hand: everything that a program gets from outside, or does to it,
//! goes through one of these.

use crate::core::words::Needs;

/// Each word with the names of the system that stand for it. Some stand for several. How the system gets there is part of
/// the word: `localtime` reads a file about the time zone, but that's only `clock`.
const TABLE: &[(&str, &str)] = &[
    ("clock", "clock_gettime gettimeofday time timespec_get ftime localtime_r localtime mktime tzset clock times \
        ctime ctime_r timelocal clock_getres clock_settime settimeofday adjtimex llvm.x86.rdtsc llvm.x86.rdtscp llvm.readcyclecounter llvm.readsteadycounter"),
    ("random", "getrandom getentropy arc4random arc4random_uniform arc4random_buf rand random rand_r lrand48 drand48 mrand48 erand48 mkstemp mkstemps mkostemp mkostemps mkdtemp tempnam tmpnam \
        llvm.x86.rdrand.16 llvm.x86.rdrand.32 llvm.x86.rdrand.64 llvm.x86.rdseed.16 llvm.x86.rdseed.32 llvm.x86.rdseed.64"),
    ("environment", "getenv secure_getenv environ tempnam"),
    ("arguments", ""),
    ("folder", "getcwd get_current_dir_name realpath chdir fchdir"),
    ("user", "getuid geteuid getgid getegid getpwuid_r getpwnam_r getpwuid getpwnam getgrgid getgrnam getgrgid_r getgrnam_r getgroups getlogin getlogin_r"),
    ("files", "open open64 openat openat64 fopen fopen64 mmap mmap64 pread64 pread preadv \
        stat stat64 lstat lstat64 fstat fstat64 fstatat fstatat64 statx access faccessat eaccess statfs statfs64 fstatfs fstatfs64 statvfs statvfs64 \
        opendir fdopendir readdir readdir_r readdir64 readdir64_r scandir readlink readlinkat realpath getxattr lgetxattr fgetxattr listxattr llistxattr flistxattr \
        flock inotify_init1 inotify_add_watch \
        creat creat64 unlink unlinkat rename renameat renameat2 mkdir mkdirat rmdir symlink symlinkat link linkat chmod fchmod fchmodat \
        chown fchown lchown fchownat truncate truncate64 ftruncate ftruncate64 fsync fdatasync sync syncfs utimensat futimens utimes futimes lutimes \
        copy_file_range sendfile sendfile64 fallocate posix_fallocate mkfifo mkfifoat mknod mknodat chroot pwrite64 pwrite pwritev setxattr \
        lsetxattr fsetxattr removexattr lremovexattr fremovexattr mkstemp mkstemps mkostemp mkostemps mkdtemp tempnam tmpnam mount umount umount2 remove \
        rewinddir seekdir telldir fstatvfs fstatvfs64 utime futimesat"),
    ("network", "getaddrinfo gethostbyname gethostbyaddr getnameinfo connect accept accept4 recv recvfrom recvmsg recvmmsg getpeername getsockname getsockopt \
        getifaddrs if_nametoindex send sendto sendmsg sendmmsg bind listen shutdown setsockopt socket socketpair"),
    ("programs", "waitpid waitid wait wait3 wait4 pclose execvpe execle fexecve posix_spawnp posix_spawn pidfd_spawnp execvp execve execv execl execlp system popen fork vfork kill killpg \
        pthread_kill setsid setpgid"),
    ("threads", "pthread_create pthread_join thrd_create thrd_join"),
    ("computer", "gethostname uname sched_getaffinity get_nprocs getpid getppid gettid getrlimit getrlimit64 sysinfo getloadavg"),
    ("terminal", "isatty tcgetattr tcsetattr ttyname ttyname_r"),
    ("keyboard", "getchar scanf __isoc99_scanf __isoc23_scanf"),
    ("prints", "printf puts putchar perror vprintf __printf_chk"),
    ("process", "setenv unsetenv putenv clearenv setuid setgid setgroups prctl sigaction signal sigaltstack sigprocmask pthread_sigmask \
        pthread_setname_np raise srand srandom umask setrlimit setrlimit64 nice setpriority"),
    ("exit", "exit _exit _Exit abort quick_exit"),
    ("waits", "clock_nanosleep nanosleep sleep usleep pause thrd_sleep epoll_wait epoll_pwait sigwait sigwaitinfo sigtimedwait sigsuspend \
        pthread_join thrd_join pthread_cond_wait pthread_cond_timedwait cnd_wait cnd_timedwait pthread_mutex_timedlock mtx_timedlock pthread_barrier_wait sem_wait sem_timedwait \
        waitpid waitid wait wait3 wait4 system pclose"),
    ("open", "read readv fcntl fcntl64 ioctl poll ppoll select pselect lseek lseek64 preadv2 splice fscanf __isoc99_fscanf fread fgets fgetc getc getline ungetc \
        write writev pwritev2 fwrite fprintf fputs fputc putc __fprintf_chk vfprintf fflush fclose"),
];

/// They only stand next to others that are listed, or nobody outside notices them.
const QUIET: &str = "freeaddrinfo gai_strerror closedir dirfd pthread_detach sched_yield fdopen close pipe pipe2 dup \
    malloc calloc realloc free posix_memalign aligned_alloc munmap mprotect madvise qsort bsearch abs labs atoi atol atof snprintf sprintf sscanf \
    memcpy mempcpy memmove memset memcmp memchr memrchr memmem bcmp strlen strnlen strcmp strncmp strcpy strncpy stpcpy strcat strncat strchr strrchr strstr \
    strdup strndup strspn strcspn strpbrk strtok strtok_r strcasecmp strncasecmp strtol strtoul strtoll strtoull strtod strtof toupper tolower \
    __errno_location strerror strerror_r __xpg_strerror_r sigaddset sigemptyset sigfillset sigdelset sigismember \
    __dso_handle __cxa_atexit __cxa_thread_atexit_impl atexit pthread_equal pthread_self pthread_once \
    pthread_attr_init pthread_attr_destroy pthread_attr_getstack pthread_attr_setstacksize pthread_attr_getstacksize pthread_attr_setdetachstate \
    pthread_attr_getguardsize pthread_getattr_np pthread_key_create pthread_key_delete pthread_setspecific pthread_getspecific \
    pthread_mutex_init pthread_mutex_destroy pthread_mutex_lock pthread_mutex_trylock pthread_mutex_unlock pthread_mutexattr_init \
    pthread_mutexattr_destroy pthread_mutexattr_settype pthread_cond_init pthread_cond_destroy pthread_cond_signal \
    pthread_cond_broadcast pthread_condattr_init pthread_condattr_destroy pthread_condattr_setclock pthread_rwlock_init pthread_rwlock_destroy \
    pthread_rwlock_rdlock pthread_rwlock_tryrdlock pthread_rwlock_wrlock pthread_rwlock_trywrlock pthread_rwlock_unlock \
    posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_setflags posix_spawnattr_setpgroup posix_spawnattr_setsigdefault \
    posix_spawnattr_setsigmask posix_spawn_file_actions_init posix_spawn_file_actions_destroy posix_spawn_file_actions_adddup2 \
    _Unwind_Backtrace _Unwind_DeleteException _Unwind_FindEnclosingFunction _Unwind_GetCFA _Unwind_GetDataRelBase _Unwind_GetIP _Unwind_GetIPInfo \
    _Unwind_GetLanguageSpecificData _Unwind_GetRegionStart _Unwind_GetTextRelBase _Unwind_RaiseException _Unwind_Resume _Unwind_SetGR _Unwind_SetIP \
    floor ceil trunc round rint nearbyint sqrt fmod fma pow exp exp2 expm1 log log2 log10 log1p sin cos tan asin acos atan atan2 sinh cosh tanh asinh \
    acosh atanh hypot cbrt fabs fdim lgamma_r tgamma ldexp frexp erf erfc gmtime gmtime_r timegm \
    floorf ceilf truncf roundf rintf nearbyintf sqrtf fmodf fmaf powf expf exp2f expm1f logf log2f log10f log1pf sinf cosf tanf asinf acosf atanf atan2f \
    sinhf coshf tanhf asinhf acoshf atanhf hypotf cbrtf fabsf fdimf lgammaf_r tgammaf ldexpf frexpf erff erfcf";

/// Rust's library only asks them for things of its own: how big a page is, or which functions this system has. Somebody else can ask for anything.
const QUIET_IN_STD: &str = "__tls_get_addr __ehdr_start _DYNAMIC __res_init clock_getres pidfd_getpid dup2 dup3 getauxval sysconf getpagesize gnu_get_libc_version dl_iterate_phdr dlsym";

/// Who asks the system? `read` and `write` say nothing about what is open. For Rust's library, that follows from the part that calls them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Asker {
    #[default]
    Anybody,
    Terminal,
    Programs,
    Network,
    Files,
}

/// What a function of the system means for whoever calls it. None if nobody here has a word for it.
pub fn need(name: &str, asker: Asker, is_std: bool) -> Option<Needs> {
    if is_std && name == "syscall" {
        // The newest of the system: a signal for a program, `statx`, or what a lock does. `kind_of` names those that wait
        return match asker {
            Asker::Programs => Needs::word("programs"),
            Asker::Files => Needs::word("files"),
            _ => Some(Needs::NOTHING),
        };
    }
    let has = |names: &str| names.split_whitespace().any(|one| one == name);
    let words: Vec<&str> = TABLE.iter().filter(|(_, names)| has(names)).map(|one| one.0).collect();
    if words.is_empty() {
        // Machine intrinsics not in TABLE (such as `llvm.x86.sse2.pause`, `llvm.prefetch`, `llvm.assume`) have no outside effects.
        return (has(QUIET) || name.starts_with("llvm.") || is_std && has(QUIET_IN_STD)).then_some(Needs::NOTHING);
    }
    if words != ["open"] {
        return words.into_iter().map(Needs::word).try_fold(Needs::NOTHING, |all, one| Some(all | one?));
    }
    let (comes, goes) = match asker {
        Asker::Anybody => ("open", "open"),
        Asker::Terminal => ("keyboard", "prints"),
        Asker::Programs => ("programs", "programs"),
        Asker::Network => ("network", "network"),
        Asker::Files => ("files", "files"),
    };
    match name {
        "write" | "writev" | "pwritev2" => Needs::word(goes),
        "read" | "readv" | "preadv2" => Needs::word(comes),
        "poll" | "ppoll" | "select" | "pselect" if asker == Asker::Anybody => Some(Needs::OPEN | Needs::word("waits")?),
        _ if asker == Asker::Terminal => Some(Needs::NOTHING),
        _ => Needs::word(comes),
    }
}
