//! Which words of a compile line does clang get? A project says them, and a compiler does a lot more than compiling if somebody asks for it: it loads plugins
//! (`-fplugin=`), writes files anywhere (`-fproc-stat-report=`), and takes more words out of a file (`@words`, `--config=`). Each version has new ones, so a list
//! of what's forbidden is never complete.
//!
//! - What's in `MEANS` says what the code means, and clang gets it. It comes out in a form that nobody can take for anything else: in one word with its
//!   value, and with the whole path, so it never begins with `@` and never counts on the folder that clang runs in.
//! - What's in `IDLE` has no influence on that: warnings, debugging, where to write, how much to optimize. It's dropped.
//! - Some of those say it in a macro, and then whoever asks for that gets another program: `SAYS`.
//! - Who decides that is no name, but gcc and clang: `tests/c_left/tools/idle.py` has compiled with each option that they offer, and compared all macros and what they make of the code. A test does the same with clang.
//! - Everything else is dropped, too, and then nobody knows what the code means. `Options::left` names it, and whatever gets compiled like that is open.
//!   So whoever forgets a word here gets an answer less, and never a wrong one.
//!
//! The words of a `compile_commands.json` and of a `Makefile` both come through here, once: nobody else can make a `Word` or `Options`, and clang gets nothing
//! else from a project.

use crate::llvm::by_itself;
use std::path::{Path, PathBuf};

/// All that clang gets from a project, apart from its files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    words: Vec<String>,
    left: Vec<String>,
    /// From `SAYS`, one by one, and for which word. The last one counts.
    says: Vec<(&'static str, String)>,
    /// The project compiles it with another compiler than the one of this machine: `musl-gcc`, `aarch64-linux-gnu-gcc`, or one that lies somewhere else. That one may have another library, and nobody runs it here to ask.
    pub is_foreign: bool,
}

/// What `read` has made of it. Nobody has to look at it again, and nobody can: `-load` means something else behind `-Xclang`, and here that's no longer to be seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    /// As the project says it, in one word with its value: `-Iinc`.
    pub said: String,
    /// What clang gets: `-I/p/inc`. None: nobody here knows what it does to the code. Nothing: it only says something in a macro.
    means: Option<String>,
    says: &'static str,
}

impl Word {
    pub fn is_known(&self) -> bool {
        self.means.is_some()
    }

    /// Only by a macro, and by which ones.
    pub fn only_says(&self) -> Option<impl Iterator<Item = &'static str>> {
        (self.means.as_deref() == Some("")).then(|| self.says.split(' ').map(macro_of))
    }
}

/// `-D__PIC__=2`, `-U__PIC__`, `__PIC__`: the name.
pub fn macro_of(word: &str) -> &str {
    word.strip_prefix("-D").or(word.strip_prefix("-U")).unwrap_or(word).split('=').next().unwrap_or("")
}

fn left(said: &str) -> Word {
    Word { said: said.into(), means: None, says: "" }
}

/// `folder`: where the project says it.
fn means(said: String, folder: &Path) -> Word {
    let whole = whole(&said, folder);
    // A file in the place of a folder says which header is taken for which other one
    let is_map = PATHS.iter().any(|name| whole.strip_prefix(name).is_some_and(|path| Path::new(path.trim_start_matches('=')).is_file()));
    // Whatever stands behind a line break in there is a line of the program for clang
    if said.contains(['\n', '\r']) {
        return left(&said.escape_debug().to_string());
    }
    Word { means: (!is_map).then_some(whole), said, says: "" }
}

/// With a folder or a file behind them, in the same word or in the next one.
const PATHS: [&str; 7] = ["-isystem", "-iquote", "-idirafter", "-isysroot", "--sysroot", "-I", "-F"];
/// Files that come first. They can also lie in one of the folders.
const FIRST: [&str; 2] = ["-include", "-imacros"];

/// A `=` at the end: only with a plain value behind it, and that's no path. Each `-f..` and `-m..` stands for its `-fno-..` and `-mno-..` as well.
const MEANS: &str = "-ansi -undef -nostdinc -nostdlibinc -nobuiltininc -trigraphs -pthread -std= --target= \
    -fwrapv -ftrapv -fstrict-overflow -fshort-enums -fshort-wchar -fsigned-char -funsigned-char -fbuiltin -fhosted -ffreestanding -fms-extensions \
    -fms-compatibility -fms-compatibility-version= -fgnu89-inline -fasm -fasm-blocks -fgnu-keywords -fblocks -fopenmp -fopenmp= -fopenmp-simd -fopenmp-version= -fexceptions -fcommon \
    -fstrict-aliasing -fdelete-null-pointer-checks -ffast-math -funsafe-math-optimizations -fmath-errno -ffinite-math-only -fsigned-zeros -freciprocal-math \
    -fassociative-math -fapprox-func -ftrapping-math -frounding-math -fhonor-nans -fhonor-infinities -ffp-contract= -ffp-model= -ffp-exception-behavior= \
    -fexcess-precision= -ffp-eval-method= -fdenormal-fp-math= -fcx-limited-range -fcx-fortran-rules -fstrict-float-cast-overflow -fstrict-return -fstrict-enums \
    -fwritable-strings -fmerge-all-constants -fpascal-strings -fdollars-in-identifiers -fdigraphs -ftrigraphs -fpack-struct -fpack-struct= -fmax-type-align= \
    -flax-vector-conversions -flax-vector-conversions= -fdeclspec -ftrivial-auto-var-init= -fstrict-flex-arrays= -fvisibility= -fsemantic-interposition -fgnuc-version= \
    -ffinite-loops -fconstant-cfstrings \
    -m64 -m32 -mx32 -march= -mtune= -mcpu= -mabi= -mcmodel= -mfpu= -mfloat-abi= -mfpmath= -mmacosx-version-min= -mmacos-version-min= -mms-bitfields -malign-double \
    -mlong-double-64 -mlong-double-80 -mlong-double-128 -mrtd -mregparm= -msoft-float -mhard-float -mgeneral-regs-only -mstrict-align -mthumb -mlittle-endian -mbig-endian \
    -m80387 -masm= -mamx-* -mavx10.1-* -mevex512 -mavxneconvert -mavxvnniint8 -mavxvnniint16 -mtsxldtrk -muintr -mwidekl -mkl -mhreset -menqcmd -mcmpccxadd -mraoint -mprefetchi -mpconfig -minvpcid -mrdpru -msha512 -msm3 -msm4 \
    -mmmx -msse -msse2 -msse3 -mssse3 -msse4 -msse4.1 -msse4.2 -msse4a -mavx -mavx2 -mavx512* -mavxvnni -mavxifma -mfma -mfma4 -mf16c -mxop -mtbm -mlwp -mbmi -mbmi2 -mlzcnt -mpopcnt \
    -maes -mvaes -mpclmul -mvpclmulqdq -mgfni -msha -madx -mrdrnd -mrdseed -mrdpid -mmovbe -mmovdiri -mmovdir64b -mcx16 -mcrc32 -mcrc -mcrypto -msahf -mfsgsbase -mfxsr -mrtm \
    -mclflushopt -mclwb -mclzero -mcldemote -mprfchw -mpku -mptwrite -mserialize -msgx -mshstk -mwaitpkg -mwbnoinvd -mxsave -mxsavec -mxsaveopt -mxsaves -mmwaitx -m3dnow -m3dnowa -mx87 \
    -maltivec -mvsx -mcrypto -moutline-atomics -munaligned-access";

/// A `*` at the end: whatever begins like this, also with a value. Otherwise a `=` at the end is one with any value. `-f..` and `-m..` as above.
const IDLE: &str = "-c -S -E -w -v -H -Q -P -p -pg -s -M -MM -MD -MMD -MP -MG -MV -C -CC -pipe -pedantic -pedantic-errors --pedantic -emit-llvm --coverage -coverage \
    -g* -W* -l* -L* -T* -B* -R* -static* -shared* -nostdlib -nodefaultlibs -nostartfiles -rdynamic -pie -no-pie -nopie -no-pthread \
    -Qunused-arguments -Qn -Qy -time* -save-temps* --save-temps* -save-stats* --save-stats* -integrated-as -no-integrated-as -no-integrated-cpp -canonical-prefixes -no-canonical-prefixes \
    --param= --gcc-toolchain= --gcc-install-dir= --rtlib= -rtlib= --unwindlib= -unwindlib= --ld-path= -stdlib= -pthreads \
    -falign-* -fanalyzer* -fansi-escape-codes -fasynchronous-unwind-tables -faggressive-loop-optimizations -fallow-store-data-races -fauto-inc-dec -fauto-profile* -fbit-tests -fbranch-* -fbtr-* \
    -fcaller-saves -fcallgraph-info* -fcanon-prefix-map -fcanonical-system-headers -fcaret-diagnostics* -fcf-protection* -fchecking* -fcode-hoisting -fcolor-diagnostics -fcombine-stack-adjustments \
    -fcompare-elim -fconserve-stack -fcoverage-* -fcprop-* -fcrash-diagnostics* -fcrossjumping -fcse-* -fdata-sections -fdbg-cnt* -fdce -fdebug-* -fdefer-pop -fcs-profile-generate* -fdirectives-only -fdelayed-branch -fdelete-dead-exceptions -fdevirtualize* \
    -fdiagnostics-* -fdisable-* -fdse -fdump-* -fdwarf* -fearly-inlining -feliminate-* -femit-* -fenable-* -ferror-limit= -fexpensive-optimizations -fextended-identifiers -ffat-lto-objects \
    -ffile-prefix-map= -ffile-compilation-dir= -ffile-reproducible -ffold-simple-inlines -fforce-addr -fforward-propagate -ffunction-cse -ffunction-sections -fgcse* -fgnu-unique -fgraphite* -fguess-branch-probability -fhoist-* \
    -fident -fif-conversion* -findirect-inlining -finhibit-size-directive -finline* -fintegrated-as -fintegrated-cc1 -fipa-* -fira-* -fisolate-erroneous-paths-* -fivopts -fjump-tables -fkeep-* \
    -flifetime-dse* -flimit-function-alignment -flive-* -floop-* -flra-* -flto* -fmacro-backtrace-limit= -fmacro-prefix-map= -fmax-errors= -fmem-report* -fmerge-constants -fmerge-debug-strings -fmessage-length= \
    -fmodulo-sched* -fmove-loop-* -fmultiflags -fomit-frame-pointer -fopt-info* -foptimiz* -foptimize-* -fpartial-inlining -fpch-* -fpeel-loops -fpeephole* -fpic -fPIC -fpie -fPIE -fplt -fpredictive-commoning \
    -fprefetch-* -fprintf-return-value -fproc-stat-report* -fprofile* -frandom-seed* -frecord-command-line -frecord-gcc-switches -free -fregmove -frename-registers -freorder-* -freport-bug -frerun-* -freschedule-* \
    -freroll-loops -fsanitize* -fsave-optimization-record* -fsched* -fsection-anchors -fsel-sched-* -fselective-scheduling* -fshow-* -fshrink-wrap* -fsimd-cost-model= -fslp-vectorize -fspell-checking* -fsplit-* \
    -fssa-* -fstack-* -fstandalone-debug -fstdarg-opt -fstore-merging -fstrength-reduce -fstrict-volatile-bitfields -fsync-libcalls -fsyntax-only -ftabstop= -ftest-coverage -fthread-jumps -ftime-* -ftls-model= \
    -ftoplevel-reorder -ftracer -ftrack-macro-expansion* -ftrampolines -ftree-* -funit-at-a-time -funroll-* -funsafe-loop-optimizations -funswitch-loops -funwind-tables -funique-section-names -fuse-ld= -fuse-linker-plugin \
    -fuse-init-array -fvar-tracking* -fvariable-expansion-in-unroller -fvect-cost-model* -fvectorize -fverbose-asm -fversion-loops-for-strides -fvisibility-inlines-hidden* -fvpt -fweb -fwhole-program -fworking-directory \
    -fpatchable-function-entry= -fzero-call-used-regs= -fzero-initialized-in-bss -faddrsig -frtti -fthreadsafe-statics -fuse-cxa-atexit -ftemplate-depth* -fpermissive -fimplicit-templates -fenforce-eh-specs -fsized-deallocation \
    -mred-zone -mstackrealign -mpreferred-stack-boundary= -mincoming-stack-boundary= -mstack-alignment= -mindirect-branch* -mfunction-return= -mretpoline* -momit-leaf-frame-pointer -mtls-* -maccumulate-outgoing-args \
    -mskip-rax-setup -mrecord-mcount -mfentry -mnop-mcount -mharden-sls= -mcet-switch -mfp-ret-in-387 -mfancy-math-387 -mvzeroupper -mprefer-* -minline-* -mstringop-strategy= -mlarge-data-threshold= -mbranch-cost= -mrelax-* \
    -mbranch-protection= -mbranches-within-32B-boundaries -mpush-args -mfix-* -mlvi-* -mspeculative-load-hardening -mstack-protector-guard*";

/// What an option that changes nothing else says in a macro. It gets handed over if a file of the project asks for that macro: with `-fPIC`, `#if __PIC__ == 2` is another program. The first line that fits counts.
/// A name alone: gcc and clang say different things there, or one of them doesn't say it in a macro at all. Whoever asks for that has something that nobody here knows.
const SAYS: &[(&str, &str)] = &[
    ("-O0", "-U__OPTIMIZE__ -U__OPTIMIZE_SIZE__ -D__NO_INLINE__=1"),
    ("-Os -Oz", "-D__OPTIMIZE__=1 -D__OPTIMIZE_SIZE__=1 -U__NO_INLINE__"),
    ("-O*", "-D__OPTIMIZE__=1 -U__OPTIMIZE_SIZE__ -U__NO_INLINE__"),
    ("-fno-inline", "__NO_INLINE__"),
    ("-fPIC", "-D__PIC__=2 -D__pic__=2 -U__PIE__ -U__pie__"),
    ("-fpic", "-D__PIC__=1 -D__pic__=1 -U__PIE__ -U__pie__"),
    ("-fPIE", "-D__PIC__=2 -D__pic__=2 -D__PIE__=2 -D__pie__=2"),
    ("-fpie", "-D__PIC__=1 -D__pic__=1 -D__PIE__=1 -D__pie__=1"),
    ("-fno-PIC -fno-pic -fno-PIE -fno-pie", "-U__PIC__ -U__pic__ -U__PIE__ -U__pie__"),
    ("-fcf-protection -fcf-protection=full", "-D__CET__=3"),
    ("-fcf-protection=branch", "-D__CET__=1"),
    ("-fcf-protection=return", "-D__CET__=2"),
    ("-fcf-protection=none -fno-cf-protection", "-U__CET__"),
    ("-fcf-protection*", "__CET__"),
    ("-fno-stack-protector", "-U__SSP__ -U__SSP_STRONG__ -U__SSP_ALL__ -U__SSP_EXPLICIT__"),
    // Ubuntu's gcc protects the stack by itself, but not with the second one
    ("-fstack-protector* -nostdlib", "__SSP"),
    // Behind the macros: how those begin that each function calls then
    ("-fsanitize=* -fsanitize-coverage*", "__SANITIZE_ _sanitizer __asan_ __hwasan_ __tsan_ __msan_ __ubsan_ __sanitizer_"),
    ("-fprofile-* -fcs-profile-generate*", "__LLVM_INSTR_PROFILE __gcov_ __llvm_ mcount"),
    ("--coverage -coverage -ftest-coverage", "__gcov_ __llvm_"),
    ("-pg -p", "mcount __fentry__"),
    ("-fsplit-stack", "__morestack"),
    ("-fno-dwarf2-cfi-asm -fno-asynchronous-unwind-tables -fno-unwind-tables", "__GCC_HAVE_DWARF2_CFI_ASM"),
    ("-pthreads", "_REENTRANT"),
];

fn says(word: &str) -> &'static str {
    SAYS.iter().find(|one| is_in(one.0, word)).map_or("", |one| one.1)
}

/// These take the next word with them. `-MF a.d` and `-MFa.d` are the same.
const WITH_NEXT: [&str; 29] = [
    "-o", "-MF", "-MT", "-MQ", "-MJ", "-L", "-l", "-T", "-R", "-u", "-z", "-e", "-rpath", "-framework", "-Xassembler", "-fdebug-compilation-dir", "--param", "-dumpbase", "-dumpbase-ext", "-dumpdir", "-aux-info", "--serialize-diagnostics", "-serialize-diagnostics", "-install_name",
    "-current_version", "-compatibility_version", "-G", "-sectcreate", "-weak_framework",
];
/// The same words with long names, and with a `=` or the next word behind them.
const LONG: [(&str, &str); 6] = [("--include", "-include"), ("--imacros", "-imacros"), ("--output", "-o"), ("--define-macro", "-D"), ("--undefine-macro", "-U"), ("--include-directory", "-I")];
const JOINED: [&str; 5] = ["-o", "-MF", "-MT", "-MQ", "-MJ"];

/// What else gets compiled or linked.
const INPUTS: &str = "c h i s S sx o pico po a so obj lib lo la ld lds map def res rc d ii cc cpp cxx dll dylib tbd bc ll";

/// These lie in the folders of gcc or of a distribution, and say how to link, or that the code can lie anywhere.
const SPECS: &str = "redhat-hardened-cc1 redhat-hardened-ld redhat-hardened-ld-errors redhat-annobin-cc1 redhat-package-notes no-pie-compile.specs no-pie-link.specs pie-compile.specs pie-link.specs \
    nano.specs nosys.specs rdimon.specs";

fn is_in(all: &str, name: &str) -> bool {
    all.split_whitespace().any(|one| one == name || one.strip_suffix('*').is_some_and(|begin| name.starts_with(begin)))
}

/// `b.o`, `libz.so.1.3`
fn is_input(word: &str) -> bool {
    let without = word.trim_end_matches(|one: char| one.is_ascii_digit() || one == '.');
    let is_one = |word: &str| word.rsplit_once('.').is_some_and(|one| is_in(INPUTS, one.1));
    is_one(word) || without.ends_with(".so") && word[without.len()..].starts_with('.')
}

/// With `-Wl,--wrap=read`, whoever calls `read` gets to another function. That's a limit that we name: the answers are about the sources, with the files and the words that reach the compiler.
/// So whoever does that gets told. `text`: that of a build file.
pub fn swaps(text: &str) -> Option<&'static str> {
    let lines = text.lines().map(|one| one.split(" #").next().unwrap_or("")).filter(|one| !one.trim_start().starts_with('#'));
    let for_linker = lines.filter(|line| ["-Wl,", "-Xlinker", "LINKER:", "LD"].iter().any(|one| line.contains(one)));
    for_linker.flat_map(|one| one.split(|one: char| !one.is_alphanumeric() && !"-_".contains(one))).find_map(|one| match one {
        "--wrap" | "-wrap" => Some("--wrap"),
        "--defsym" | "-defsym" => Some("--defsym"),
        _ => None,
    })
}

/// Only a name or a number. A path could lead somewhere: `--target=../../x` makes clang look for `../../x.cfg`.
fn is_plain(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|one| one.is_ascii_alphanumeric() || "_.,+-:".contains(one)) && !value.contains("..")
}

/// `gcc`, `/opt/bin/arm-none-eabi-gcc-13`, `ccache`'s `clang`
pub fn is_compiler(word: &str) -> bool {
    let name = word.rsplit('/').next().unwrap_or(word);
    let plain = name.trim_end_matches(|one: char| one.is_ascii_digit() || one == '.').trim_end_matches('-');
    !word.starts_with(['-', '@']) && (matches!(name, "c89" | "c90" | "c99" | "c11" | "c17" | "c23") || matches!(plain.rsplit('-').next(), Some("cc" | "gcc" | "clang" | "icx" | "tcc")))
}

/// Does this command take a compiler that isn't this machine's own? `words`: with the compiler.
pub fn is_foreign(words: &[String]) -> bool {
    let clean = |one: &str| one.trim_start_matches(['@', '-', '+']).rsplit(')').next().unwrap_or("").to_string();
    let Some(at) = words.iter().position(|one| is_compiler(&clean(one))) else { return words.iter().any(|one| !one.starts_with(['-', '@', '$'])) };
    let word = clean(&words[at]);
    let (folder, name) = word.rsplit_once('/').unwrap_or(("", &word));
    let name = name.trim_end_matches(|one: char| one.is_ascii_digit() || one == '.').trim_end_matches('-');
    let (system, name) = name.rsplit_once('-').unwrap_or(("", name));
    let is_here = ["", "/bin", "/usr/bin", "/usr/local/bin", "/usr/lib/ccache"].contains(&folder) || folder.starts_with("/usr/lib/llvm-");
    let is_own = ["", "x86_64-linux-gnu", "x86_64-pc-linux-gnu", "x86_64-redhat-linux", "x86_64-suse-linux"].contains(&system) && matches!(name, "cc" | "gcc" | "clang" | "c" | "");
    // `zig cc`
    let has_other = words[..at].iter().any(|one| !is_in_front(one) && !one.contains(['=', '$']) && !one.starts_with('-') && one.chars().any(char::is_alphabetic));
    !is_here || !is_own || has_other
}

/// These stand in front of a compiler, and have options of their own.
fn is_in_front(word: &str) -> bool {
    matches!(word.rsplit('/').next(), Some("libtool" | "env" | "ccache" | "sccache" | "distcc" | "icecc" | "nice" | "time" | "timeout" | "scan-build"))
}

/// The words behind the compiler: in `env LANG=C ccache gcc -c a.c`, those behind `gcc`.
pub fn behind_compiler(words: &[String]) -> &[String] {
    let begin = words.iter().take_while(|one| *one != "-c" && *one != "-o").position(|one| is_compiler(one));
    // In `mine -DA -I cc -c a.c`, the compiler is one that nobody here knows
    let begin = begin.filter(|at| words[..*at].iter().any(|one| is_in_front(one)) || !words[..*at].iter().any(|one| one.starts_with(['-', '@']))).map(|one| one + 1);
    &words[begin.or_else(|| words.iter().position(|one| one.starts_with(['-', '@']))).unwrap_or(words.len())..]
}

/// What counts of these words, and what nobody knows. `words`: without the compiler. `folder`: where the project says them.
pub fn read(words: &[String], folder: &Path) -> Vec<Word> {
    // `-Wp,-DA,-DB`, `-Xpreprocessor -DA`, `-Xclang -include -Xclang all.h`: that's only another way to say it, and it's no way around this list.
    // But these words are for a part of the compiler, and that one has others: `-load` isn't a library there
    let (mut all, mut words): (Vec<(&str, bool)>, _) = (vec![], words.iter());
    while let Some(one) = words.next() {
        match one.strip_prefix("-Wp,").or(one.strip_prefix("-Xclang=")) {
            _ if matches!(&**one, "-Xpreprocessor" | "-Xclang") => all.extend(words.next().map(|one| (&**one, true))),
            Some(rest) => {
                // Here `-MD` has a file behind it
                let mut parts = rest.split(',').peekable();
                while let Some(part) = parts.next() {
                    all.push((part, true));
                    if matches!(part, "-MD" | "-MMD") {
                        parts.next_if(|one| !one.starts_with('-'));
                    }
                }
            }
            // `-o --` is a file with that name
            None if one == "--" && !all.last().is_some_and(|last| WITH_NEXT.contains(&last.0)) => break,
            // `--output=a.o` is the same as `-o a.o`, and `--output` with the next word is the one that people write. The other one stays open, as it has always been
            None => match LONG.iter().find_map(|(long, short)| Some((short, one.strip_prefix(long)?)).filter(|one| one.1.is_empty() || one.1.starts_with('=') && *one.0 != "-o")) {
                Some((short, value)) => all.extend([Some(*short), value.strip_prefix('=')].into_iter().flatten().map(|one| (one, false))),
                None => all.push((one, false)),
            },
        }
    }
    let (mut found, mut all, mut prefix) = (vec![], all.into_iter(), None::<String>);
    while let Some((one, is_for_a_part)) = all.next() {
        // A word that begins with `@` stands for all that the file has in it, also where a value should be
        let mut more = None;
        let mut next = || {
            let one = all.next().map(|one| one.0);
            more = one.filter(|one| one.starts_with('@'));
            one.filter(|one| !one.starts_with('@'))
        };
        let with_value = |names: &[&'static str]| names.iter().copied().find(|name| one.starts_with(name));
        if let Some(name) = with_value(&["-D", "-U"]).or(with_value(&FIRST)).or(with_value(&PATHS)) {
            let rest = &one[name.len()..];
            let (name, rest) = if name == "--sysroot" { ("--sysroot=", rest.strip_prefix('=').unwrap_or(rest)) } else { (name, rest) };
            // `-include-pch`, `-isystem-after` and `-I-` are other options
            match if rest.is_empty() { next() } else { Some(rest).filter(|one| !one.starts_with('-')) } {
                Some(value) => found.push(means(format!("{name}{value}"), folder)),
                None => found.push(left(more.unwrap_or(one))),
            }
            continue;
        }
        if let Some(name) = with_value(&["-iprefix", "-iwithprefixbefore", "-iwithprefix"]) {
            let value = Some(&one[name.len()..]).filter(|one| !one.is_empty()).or_else(&mut next);
            match (value, name, &prefix) {
                (Some(value), "-iprefix", _) => prefix = Some(value.into()),
                (Some(value), _, Some(begin)) => found.push(means(format!("{}{begin}{value}", if name.ends_with("before") { "-I" } else { "-idirafter" }), folder)),
                _ => found.push(left(more.unwrap_or(one))),
            }
            continue;
        }
        if WITH_NEXT.contains(&one) && (!is_for_a_part || one.starts_with("-M")) {
            next();
            found.extend(more.map(left));
            continue;
        }
        let fate = match one {
            "" => None,
            // The only one of its kind that allows other results
            "-Ofast" => Some(Word { says: says(one), ..means("-ffast-math".into(), folder) }),
            // gcc switches the other one on for it
            "-fnon-call-exceptions" => Some(means("-fexceptions".into(), folder)),
            "-fno-non-call-exceptions" => None,
            // As it is anyway. With `-funsigned-bitfields`, gcc makes another program, and clang doesn't know it
            "-fsigned-bitfields" | "-fno-unsigned-bitfields" => None,
            // On a Mac: for which processor. With several of them, each gets a program of its own
            "-arch" => next().filter(|one| one.replace("arm64", "aarch64") != std::env::consts::ARCH).map(|one| left(&format!("-arch {one}"))),
            "-Xlinker" => {
                next();
                None
            }
            // gcc looks for its own parts there, and also for headers
            _ if one.starts_with("-B") => {
                let value = Some(&one[2..]).filter(|one| !one.is_empty()).or_else(&mut next);
                value.filter(|one| folder.join(one).join("include").is_dir()).map(|one| left(&format!("-B{one}")))
            }
            "-target" | "--target" => Some(next().filter(|one| is_plain(one)).map_or(left(one), |next| means(format!("--target={next}"), folder))),
            // In a file with another ending
            "-x" | "-xc" | "-xnone" => match one.strip_prefix("-x").filter(|one| !one.is_empty()).or_else(|| next()) {
                Some("c" | "none") => None,
                other => Some(left(&format!("-x{}", other.unwrap_or("")))),
            },
            _ if !one.starts_with(['-', '@']) => (!is_input(one)).then(|| left(one)),
            _ => match fate_of(one) {
                Fate::Counts(one) => Some(means(one.into(), folder)),
                Fate::Idle => Some(says(one)).filter(|one| !one.is_empty() && !is_for_a_part).map(|says| Word { said: one.into(), means: Some("".into()), says }),
                Fate::Unknown => Some(left(one)),
            },
        };
        found.extend(more.map(left));
        // For the compiler itself, `-load` isn't `-l` with something behind it. Only these are the same there
        let is_same = || one.starts_with("-M") || one.starts_with("-W") && !one.contains(',') || matches!(one, "-w" | "-C" | "-CC" | "-P");
        found.extend(fate.or_else(|| (is_for_a_part && !is_same()).then(|| left(one))));
    }
    found
}

enum Fate<'a> {
    /// In the form that clang knows.
    Counts(&'a str),
    Idle,
    Unknown,
}

/// Of a word that stands for itself.
fn fate_of(word: &str) -> Fate<'_> {
    let word = if word.starts_with("--std=") || word.starts_with("--ansi") || word.starts_with("--trigraphs") { &word[1..] } else { word };
    // `-fno-wrapv` is as good as `-fwrapv`
    let plain = ["-f", "-m"].iter().find_map(|begin| Some(format!("{begin}{}", word.strip_prefix(begin)?.strip_prefix("no-")?))).unwrap_or(word.into());
    let (name, value) = plain.split_once('=').map_or((&*plain, None), |one| (one.0, Some(one.1)));
    let (with_sign, idle_if) = (format!("{name}="), |is_idle: bool| if is_idle { Fate::Idle } else { Fate::Unknown });
    let is_utf8 = |one: &str| one.eq_ignore_ascii_case("utf-8") || one.eq_ignore_ascii_case("utf8");
    // `-ObjC` is another language
    if let Some(much) = word.strip_prefix("-O") {
        return idle_if(much.bytes().all(|one| one.is_ascii_digit()) || matches!(much, "s" | "z" | "g"));
    }
    match value {
        // gcc says that it's for C++ and goes on without it
        Some(value) if name == "-std" && value.contains("++") => Fate::Idle,
        Some(value) if matches!(name, "-finput-charset" | "-fexec-charset") => idle_if(is_utf8(value)),
        Some(value) if matches!(name, "-specs" | "--specs") => idle_if(is_in(SPECS, value.rsplit('/').next().unwrap_or(""))),
        Some(value) if is_in(MEANS, &with_sign) => if is_plain(value) { Fate::Counts(word) } else { Fate::Unknown },
        None if is_in(MEANS, name) || name.strip_prefix("-fbuiltin-").is_some_and(|one| one.chars().all(|one| one.is_ascii_alphanumeric() || one == '_')) => Fate::Counts(word),
        _ if JOINED.iter().any(|one| name.starts_with(one)) => Fate::Idle,
        Some(_) => idle_if(is_in(IDLE, &with_sign)),
        None => idle_if(is_in(IDLE, name)),
    }
}

/// The same word with the whole path in it.
fn whole(word: &str, folder: &Path) -> String {
    let name = FIRST.iter().chain(&PATHS).find(|one| word.starts_with(**one)).copied();
    let Some(name) = name else { return word.into() };
    let name = if name == "--sysroot" { "--sysroot=" } else { name };
    let value = &word[name.len()..];
    let path = if value == "." { folder.to_path_buf() } else { folder.join(value) };
    match path.to_str() {
        // `=` stands for the sysroot
        _ if value.starts_with('=') => word.into(),
        // If it isn't there, clang looks for it in the other folders. It may have a name that looks like an option
        _ if FIRST.contains(&name) && !path.is_file() => if value.starts_with(['-', '@']) { format!("{name}./{value}") } else { word.into() },
        Some(path) => format!("{name}{path}"),
        None => word.into(),
    }
}

impl FromIterator<Word> for Options {
    fn from_iter<T: IntoIterator<Item = Word>>(words: T) -> Options {
        let mut found = Options::default();
        for one in words {
            found.says.extend(one.says.split(' ').filter(|one| !one.is_empty()).map(|says| (says, one.said.clone())));
            match one.means {
                Some(one) if one.is_empty() => {}
                Some(one) => found.words.push(one),
                // Said twice, it means no more
                None if found.left.contains(&one.said) => {}
                None => found.left.push(one.said),
            }
        }
        // `-I=/x` lies in the sysroot, and that one may come last. As in `means`: no file in the place of a folder
        let roots: Vec<String> = found.words.iter().filter_map(|one| one.strip_prefix("--sysroot=").or(one.strip_prefix("-isysroot"))).map(String::from).collect();
        let is_map = |one: &String| {
            let path = PATHS.iter().find_map(|name| one.strip_prefix(name)?.strip_prefix('='));
            path.is_some_and(|path| roots.iter().any(|root| Path::new(&format!("{root}{path}")).is_file()))
        };
        let maps: Vec<String> = found.words.extract_if(.., |one| is_map(one)).collect();
        found.left.extend(maps);
        found
    }
}

impl Options {
    pub fn of(words: &[String], folder: &Path) -> Options {
        read(words, folder).into_iter().collect()
    }

    pub fn foreign(self, is_foreign: bool) -> Options {
        Options { is_foreign, ..self }
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// As clang gets them. If it heard `-include all.h` itself, it would rather take an `all.h.pch` that lies beside it, and that can have anything in it.
    pub fn for_clang(&self) -> impl Iterator<Item = &str> {
        self.words.iter().flat_map(|one| match one.strip_prefix("-include") {
            Some(file) => vec!["-Xclang", "-include", "-Xclang", file],
            None => vec![&**one],
        })
    }

    /// What its words only say in a macro, and which word that is.
    pub fn says(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.says.iter().map(|one| (one.0, &*one.1))
    }

    /// Does each function call something at its beginning because of them?
    pub fn watched(&self) -> bool {
        self.says.iter().any(|one| by_itself::watches(one.0)) || self.words.iter().any(|one| one == "-ftrapv")
    }

    /// What nobody here knows. Without these words, the code may mean something else.
    pub fn left(&self) -> &[String] {
        &self.left
    }

    pub fn has(&self, word: &str) -> bool {
        self.words.iter().any(|one| one == word)
    }

    /// Which of these two comes last in all of them?
    pub fn last<'a>(mut all: impl DoubleEndedIterator<Item = &'a Options>, yes: &str, no: &str) -> Option<bool> {
        all.rfind(|one| one.has(yes) || one.has(no))?.words.iter().rev().find_map(|one| (one == yes).then_some(true).or((one == no).then_some(false)))
    }

    /// What stands behind each `-D` or `-I`.
    pub fn behind<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.words.iter().filter_map(move |one| one.strip_prefix(name))
    }

    /// Where it looks for headers, in this order.
    pub fn folders(&self) -> impl Iterator<Item = PathBuf> {
        ["-iquote", "-I", "-isystem", "-idirafter"].into_iter().flat_map(|one| self.behind(one)).map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn of(words: &str) -> (String, String) {
        let found = Options::of(&super::super::build::split(words), Path::new("/p"));
        (found.words().join(" "), found.left().join(" "))
    }

    #[test]
    fn what_counts() {
        for (words, right) in [
            ("-Iinc -I ../more -isystem /opt/x -iquote q -idirafter=/x -DA -D B=1 -UC -U D --sysroot=sdk --sysroot sdk", "-I/p/inc -I/p/../more -isystem/opt/x -iquote/p/q -idirafter=/x -DA -DB=1 -UC -UD --sysroot=/p/sdk --sysroot=/p/sdk"),
            ("-O2 -g3 -Wall -Werror=format -c -o a.o a.c -MD -MF a.d -MTa.o -MQ a.o -fPIC -pipe -lm -L. -Wl,-z,now -Wa,-x", ""),
            ("-std=gnu11 --std=c99 -ansi -Ofast -fno-strict-aliasing -fwrapv -fno-builtin -fno-builtin-malloc -msse4.2 -mno-avx512f -march=x86-64-v3", "-std=gnu11 -std=c99 -ansi -ffast-math -fno-strict-aliasing -fwrapv -fno-builtin -fno-builtin-malloc -msse4.2 -mno-avx512f -march=x86-64-v3"),
            ("-Wp,-D_FORTIFY_SOURCE=2,-UX -Wp,-MMD,a.d -Wp,-MD,a.d,-DY -Wp,-w -Xpreprocessor -fopenmp -Xclang -include -Xclang all.h -Xclang=-DZ", "-D_FORTIFY_SOURCE=2 -UX -DY -fopenmp -includeall.h -DZ"),
            ("-x c a.c b.o -xc -xnone -std=c++17 -target x86_64-linux-gnu -fexec-charset=UTF-8 -specs=/usr/lib/rpm/redhat/redhat-hardened-cc1 -- -DNOT", "--target=x86_64-linux-gnu"),
            // Only about warnings, about what gets printed, and about where things lie
            ("-Wp,-Wall,-Wundef -Wp,-C -Wp,-P -Xclang -Wall -Xpreprocessor -w -ffile-compilation-dir=. -fdebug-compilation-dir . -fdebug-compilation-dir=. -R lib -Rpass=x -Llib -pthreads -fcs-profile-generate -stdlib=libc++ -fno-use-cxa-atexit -ftemplate-depth=256 -fdirectives-only -fsigned-bitfields", ""),
            ("--include all.h --output b.o --define-macro X --undefine-macro=Y --imacros=m.h", "-includeall.h -DX -UY -imacrosm.h"),
            ("-iprefix /x/ -iwithprefix y -iwithprefixbefore z -fnon-call-exceptions libz.so.1 libz.so.1.3.1 b.pico b.po -Wl,-rpath,. -Xlinker -z -Xlinker now -Wl,--wrap=read -Xlinker --wrap=read", "-idirafter/x/y -I/x/z -fexceptions"),
            ("-include@x -include -pch -I@x -D@x -isystem@x --sysroot=@x", "-include./@x -include./-pch -I/p/@x -D@x -isystem/p/@x --sysroot=/p/@x"),
        ] {
            assert_eq!(of(words), (right.into(), "".into()), "{words}");
        }
    }

    #[test]
    fn what_nobody_knows() {
        for word in [
            "@words", "--config=a.cfg", "-fplugin=./a.so", "-fpass-plugin=a.so", "-fplugin-arg-a-b", "-Xclang=-load", "-Wp,-load", "-Wp,@words", "-Xarch_host", "-mllvm", "-mllvm=-stats", "-ivfsoverlay", "-include-pch", "-isystem-after", "-I-", "--target=../x", "--target=a/b", "-march=../x",
            "-finstrument-functions", "-fmodules", "-fmodules-cache-path=x", "-resource-dir", "-wrapper", "-specs=./mine", "-working-directory=x", "-xc++", "-fsingle-precision-constant", "-fexec-charset=latin1", "-ccc-install-dir", "-ccc-gcc-name", "/DX", "&&", "-something-new", "--config-user-dir=.", "-ObjC", "-ObjC++", "-Ox", "-O@x", "-funsigned-bitfields", "-Wp,-O2", "-Wp,-g", "-Xclang=-O2", "-iwithprefix=x", "a.so.b", "-arch=other", "-fbuiltin-a=b", "-index-store-path", "-dependency-file", "-module-dependency-dir",
        ] {
            let found = of(word);
            assert_eq!((found.0.as_str(), found.1.is_empty()), ("", false), "{word}");
        }
        assert_eq!(of("-o -- -something-new -- -DA").1, "-something-new");
        assert_eq!(of("-Xclang -load -Xclang ./a.so -Xpreprocessor -plugin").1, "-load ./a.so -plugin");
        assert_eq!(of("-Xarch_host -fplugin=a.so -DA"), ("-DA".into(), "-Xarch_host -fplugin=a.so".into()));
        for words in ["-I @x", "-D @x", "-include @x", "-o @x", "-MF @x", "-x @x", "-Xlinker @x", "-Xclang -include -Xclang @x", "-target @x", "--sysroot @x"] {
            let found = of(words);
            assert!(found.0.is_empty() && found.1.split(' ').any(|one| one == "@x"), "{words}: {found:?}");
        }
    }

    /// Whatever isn't handed over either changes no macro at all, or it's in `SAYS` with just that. `tests/c_left/tools/idle.py` also asks gcc, and compares the code.
    #[test]
    fn what_idle_words_say() {
        let macros = |words: &[&str]| {
            let ran = Command::new("clang").args(["-O1", "-E", "-dM", "-xc", "/dev/null"]).args(words).output().unwrap();
            let line = |line: &str| line.strip_prefix("#define ").map(|one| one.split_once(' ').unwrap_or((one, ""))).map(|one| (one.0.to_string(), one.1.to_string()));
            ran.status.success().then(|| String::from_utf8_lossy(&ran.stdout).lines().filter_map(line).collect::<std::collections::BTreeMap<_, _>>())
        };
        let usual = macros(&[]).unwrap();
        let plain = IDLE.split_whitespace().chain(SAYS.iter().flat_map(|one| one.0.split(' '))).map(|one| one.trim_end_matches('*'));
        // These write files, or ask for something else than the macros
        let writes = ["-M", "-MM", "-MD", "-MMD", "-E", "-S", "-c", "-save-temps", "--save-temps", "-save-stats", "--save-stats"];
        let all: Vec<String> = plain.filter(|one| !one.ends_with('=') && !writes.contains(one))
            .flat_map(|one| [Some(one.to_string()), ["-f", "-m"].iter().find_map(|begin| Some(format!("{begin}no-{}", one.strip_prefix(begin)?)))]).flatten()
            .chain(["-O2", "-O3", "-Og", "-O", "-fsanitize=address", "-fsanitize=thread", "-fstack-protector-strong", "-fstack-protector-all", "-fprofile-instr-generate"].map(String::from)).collect();
        let wrong = crate::core::check::in_parallel(&all, |word| {
            let now = macros(&[word])?;
            let said: Vec<&str> = says(word).split(' ').filter(|one| !one.is_empty()).collect();
            // One way: each change is said. The other one: what's said with its value is what clang has then
            let changed = usual.keys().chain(now.keys()).filter(|name| usual.get(*name) != now.get(*name)).filter(|name| !said.iter().any(|one| name.starts_with(macro_of(one))));
            let odd = said.iter().filter(|one| one.starts_with('-')).filter(|one| now.get(macro_of(one)).map(|one| &**one) != one.strip_prefix("-D").and_then(|one| one.split_once('=')).map(|one| one.1));
            let all: Vec<String> = changed.cloned().chain(odd.map(|one| one.to_string())).collect();
            (!all.is_empty()).then(|| format!("{word}: {}", all.join(" ")))
        });
        assert!(usual.len() > 200 && all.len() > 400, "{} {}", usual.len(), all.len());
        assert_eq!(wrong.into_iter().flatten().collect::<Vec<_>>(), Vec::<String>::new());
    }

    #[test]
    fn where_the_words_begin() {
        let of = |text: &str| behind_compiler(&super::super::build::split(text)).join(" ");
        for text in ["gcc -DA a.c", "ccache /usr/bin/clang-18 -DA a.c", "env X=-DY arm-none-eabi-gcc-13.2 -DA a.c", "libtool --tag=CC --mode=compile gcc -DA a.c", "/bin/sh ../libtool --mode=compile gcc -DA a.c", "unknown -DA a.c", "x-cc -DA a.c", "c11 -DA a.c", "/usr/bin/c99 -DA a.c"] {
            assert_eq!(of(text), "-DA a.c", "{text}");
        }
        assert_eq!(of("other @a -DA -c gcc"), "@a -DA -c gcc");
        assert_eq!(of("other -DA @a -I cc -c a.c"), "-DA @a -I cc -c a.c");
    }

    /// Each word that goes through is one that clang knows, and nothing comes of it but the code: no file, and no other program.
    #[test]
    fn clang_knows_what_counts() {
        let folder = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
        std::fs::write(folder.0.join("a.c"), "int f(int a) { return a; }\n").unwrap();
        let clang = |words: &[String]| {
            let ran = Command::new("clang").current_dir(&folder.0).args(["-Qunused-arguments", "-c", "-o", "/dev/null"]).args(words).arg("a.c").output().unwrap();
            String::from_utf8_lossy(&ran.stderr).into_owned()
        };
        let values = |name: &str| match name {
            "-std=" => "c11",
            "--target=" => "x86_64-linux-gnu",
            "-fopenmp=" => "libomp",
            "-fopenmp-version=" => "45",
            "-fms-compatibility-version=" => "19",
            "-ffp-contract=" => "off",
            "-ffp-model=" => "strict",
            "-ffp-exception-behavior=" => "strict",
            "-fexcess-precision=" => "standard",
            "-ffp-eval-method=" => "source",
            "-fdenormal-fp-math=" => "ieee",
            "-flax-vector-conversions=" => "none",
            "-ftrivial-auto-var-init=" => "zero",
            "-fvisibility=" => "hidden",
            "-fgnuc-version=" => "4.2",
            // And not `native`: clang warns about what some processors can and can't do together, and then it hangs on the machine whether this is red
            "-march=" | "-mcpu=" => "x86-64",
            "-mtune=" => "generic",
            "-mabi=" => "sysv",
            "-mcmodel=" => "large",
            "-mfpmath=" => "sse",
            "-masm=" => "intel",
            _ => "4",
        };
        // For other machines than this one
        let is_elsewhere = |one: &str| matches!(one, "-mfpu=" | "-mfloat-abi=" | "-mstrict-align" | "-mthumb" | "-mcrc" | "-mcrypto" | "-maltivec" | "-mvsx" | "-moutline-atomics" | "-munaligned-access" | "-mlittle-endian" | "-mbig-endian" | "-mmacosx-version-min=" | "-mmacos-version-min=" | "-mms-bitfields");
        let all = MEANS.split_whitespace().filter(|one| !one.ends_with('*') && !is_elsewhere(one)).flat_map(|one| {
            let word = one.to_string() + if one.ends_with('=') { values(one) } else { "" };
            let other = ["-f", "-m"].iter().find_map(|begin| Some(format!("{begin}no-{}", word.strip_prefix(begin)?))).filter(|one| !one.contains('='));
            [Some(word), other].into_iter().flatten()
        });
        let all: Vec<String> = all.collect();
        // What it doesn't know is an error, and then nothing is known about the file. What it knows and passes over would be worse, so that makes it open
        let strange = crate::core::check::in_parallel(&all, |one| {
            let said = clang(std::slice::from_ref(one));
            let is_odd = |line: &&str| line.contains("unknown argument") || line.contains("warning") && !["overriding", "deprecated"].iter().any(|one| line.contains(one));
            said.lines().find(is_odd).filter(|_| super::super::build::passed_over(&said).is_none()).map(|said| format!("{one}: {said}"))
        });
        let strange: Vec<String> = strange.into_iter().flatten().collect();
        // Most of them have a `-fno-`, but not all. And each version has some that the others don't
        let is_usual = super::super::clang::find().unwrap().version == 18;
        assert!(strange.iter().all(|one| (one.contains("no-") || !is_usual) && !one.contains("warning")), "{strange:#?}");
        // And now all that clang has, also what a project could say with a file or a program of its own behind it
        let offered = Command::new("clang").arg("--autocomplete=-").output().unwrap();
        let offered = String::from_utf8_lossy(&offered.stdout).into_owned();
        let names: Vec<&str> = offered.lines().filter_map(|one| one.split_whitespace().next()).collect();
        assert!(names.len() > 1000, "{}", names.len());
        std::fs::write(folder.0.join("run"), "#!/bin/sh\ntouch RAN\n").unwrap();
        std::fs::set_permissions(folder.0.join("run"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let run = folder.0.join("run").display().to_string();
        let ways = names.iter().flat_map(|name| [vec![name.to_string()], vec![format!("{name}out")], vec![format!("{name}={run}")], vec![format!("{name}{run}")], vec![name.to_string(), "./run".into()], vec!["-Xclang".into(), name.to_string(), "-Xclang".into(), "out".into()]]);
        let through: std::collections::BTreeSet<Vec<String>> = ways.map(|one| Options::of(&one, &folder.0).for_clang().map(String::from).collect()).filter(|one: &Vec<_>| !one.is_empty()).collect();
        assert!(through.len() > 100, "{}", through.len());
        crate::core::check::in_parallel(&through.into_iter().collect::<Vec<_>>(), |one| clang(one));
        let mut left: Vec<_> = std::fs::read_dir(&folder.0).unwrap().flatten().map(|one| one.file_name()).collect();
        left.sort();
        assert_eq!(left, ["a.c", "run"]);
    }
}
