use super::*;
use crate::core::answer::Answer;
use crate::core::ask::Verdict;
use crate::core::check::answers;
use crate::core::faults::faults;
use std::sync::atomic::{AtomicU64, Ordering};

#[path = "../../../tests/lost/mod.rs"]
mod lost;
/// What a project could do to whoever checks it.
mod safe;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Scoped temporary workspace inside the repository directory so tests never touch outside paths.
pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new(tag: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".test-tmp").join(format!("{tag}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let path = self.0.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn check_one(tag: &str, code: &str) -> (Look, Vec<Answer>) {
    let tmp = TempDir::new(tag);
    let file = tmp.write("a.c", code);
    let kept = tmp.0.join(".kept");
    let mut proj = C.open(&file, &kept);
    let look = proj.look(&[file], &[]);
    for unit in &look.units {
        assert_eq!(faults(unit), Vec::<String>::new(), "IR faults in {tag}");
    }
    let ans = answers(&look);
    (look, ans)
}

pub(super) fn check_proj(tag: &str, files: &[(&str, &str)]) -> (Look, Vec<Answer>) {
    let tmp = TempDir::new(tag);
    for (rel, content) in files {
        tmp.write(rel, content);
    }
    let kept = tmp.0.join(".kept");
    let mut proj = C.open(&tmp.0, &kept);
    let look = proj.look(&[], &[]);
    for unit in &look.units {
        assert_eq!(faults(unit), Vec::<String>::new(), "IR faults in {tag}");
    }
    let ans = answers(&look);
    (look, ans)
}

fn by_name<'a>(all: &'a [Answer], name: &str) -> &'a Answer {
    all.iter().find(|a| a.function == name).unwrap_or_else(|| panic!("missing function `{name}` in {:?}", all.iter().map(|a| &a.function).collect::<Vec<_>>()))
}

fn by_file_name<'a>(all: &'a [Answer], file: &str, name: &str) -> &'a Answer {
    all.iter().find(|a| a.file == file && a.function == name).unwrap_or_else(|| panic!("missing `{file}:{name}`"))
}

fn needs_vec(a: &Answer) -> Vec<&'static str> {
    a.needs.words().collect()
}

/// The files in `cases` say themselves what's right, with `//= ok mistake`: the verdicts of all lines with values, in order, and `kept`, `open` or
/// `broken` for the needs. `one: ok; two: open` if there are two functions in the line, and `error` if a line with `holds:` is no good.
/// Alone in a line, it's about the next one. Everything that has an answer has to have such a mark.
fn right_answers(file: &str, text: &str) -> Vec<(String, u32, String, String)> {
    let mut found = vec![];
    for (at, (code, mark)) in text.lines().enumerate().filter_map(|(at, one)| Some((at, one.split_once("//= ")?))) {
        let line = at as u32 + 1 + code.trim().is_empty() as u32;
        for one in mark.split(';') {
            let (name, says) = one.split_once(':').unwrap_or(("", one));
            found.push((file.to_string(), line, name.trim().to_string(), says.trim().to_string()));
        }
    }
    found
}

fn differences(look: &Look, answers: &[Answer], mut right: Vec<(String, u32, String, String)>, is_right: impl Fn(&Answer, &str, &str) -> bool) -> Vec<String> {
    let mut found = vec![];
    for one in answers {
        let mut says: Vec<&str> = one.promise().into_iter().collect();
        says.extend(one.types.iter().map(|one| match one.verdict {
            Verdict::Ok => "ok",
            Verdict::Unsure(_) => "unsure",
            Verdict::Mistake(_) => "mistake",
        }));
        let is_it = |mark: &(String, u32, String, String)| (&mark.0, mark.1) == (&one.file, one.first) && (mark.2.is_empty() || mark.2 == one.function) && mark.3 != "error";
        let mark = right.iter().position(is_it).map(|at| right.remove(at).3).unwrap_or_default();
        if !is_right(one, &mark, &says.join(" ")) {
            found.push(format!("{}:{} {}: right is `{mark}`, and not {says:?}, {:?}, {:?}", one.file, one.first, one.function, one.open, one.types));
        }
    }
    for one in look.troubles.iter().filter(|one| !one.is_note) {
        match right.iter().position(|mark| (&*mark.0, mark.1, &*mark.3) == (&*one.file, one.line, "error")) {
            Some(at) => _ = right.remove(at),
            None => found.push(format!("{}:{}: {}", one.file, one.line, one.what)),
        }
    }
    found.extend(right.iter().filter(|one| !one.3.is_empty()).map(|one| format!("{}:{} {}: `{}`, and there's nothing", one.0, one.1, one.2, one.3)));
    found
}

#[test]
fn all_cases_get_the_right_answers() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lang/c/cases");
    let lost = lost::Lost::of("c", "all_cases_get_the_right_answers");
    let mut wrong = vec![];
    for one in std::fs::read_dir(cases).unwrap().map(|one| one.unwrap().path()) {
        let mut files = vec![];
        let mut todo = vec![one.clone()];
        while let Some(at) = todo.pop() {
            if at.is_dir() {
                todo.extend(std::fs::read_dir(&at).unwrap().map(|one| one.unwrap().path()));
            } else {
                let name = at.strip_prefix(&one).unwrap().to_str().unwrap();
                files.push((if name.is_empty() { "a.c".to_string() } else { name.to_string() }, std::fs::read_to_string(&at).unwrap()));
            }
        }
        let name = one.file_name().unwrap().to_str().unwrap();
        let (look, all) = match &files[..] {
            [(_, code)] => check_one(name, code),
            _ => check_proj(name, &files.iter().map(|one| (&*one.0, &*one.1)).collect::<Vec<_>>()),
        };
        let right = files.iter().flat_map(|one| right_answers(&one.0, &one.1)).collect();
        wrong.extend(differences(&look, &all, right, |one, right, today| lost.allows(&format!("{name} {}", one.function), right, today)).into_iter().map(|one| format!("{name}: {one}\n")));
    }
    assert!(wrong.is_empty(), "{}", wrong.concat());
}

/// Each of 100 rooms knows the next one, and a loop sets them all up again in each round. That's one proof with about 270,000 steps of work. With 200 of them it
/// once took 30 seconds, of which nobody counted any. Each has a line of its own, since past column 4,096 nobody knows what comes first (`order.rs`).
#[test]
fn many_linked_rooms_are_quick() {
    let all = |each: &dyn Fn(usize) -> String| (0..100).map(each).collect::<String>();
    let code = format!(
        "typedef int (*code)(int);\n// holds: month is 1..=12\nint days(int month) {{ return month; }}\nstruct node {{ struct node *next; int *val; code run; }};\n\
        // holds: gives 1..=12\nint chain(int n) {{ {} int out = 3; for (int i = 0; i < n; i++) {{ {} out = a0.run(*a0.val); }} return out; }}\n",
        all(&|at| format!("int v{at} = 3; struct node a{at};\n")),
        all(&|at| format!("a{at}.next = {}; a{at}.val = &v{at}; a{at}.run = days;\n", if at < 99 { format!("&a{}", at + 1) } else { "0".into() })),
    );
    let (_, all) = check_one("linked", &code);
    let chain = all.iter().find(|one| one.function == "chain").unwrap();
    assert!(!chain.types.is_empty() && chain.types.iter().all(|one| matches!(one.verdict, Verdict::Ok)), "{:?}", chain.types);
}

/// Some proofs look into the library, and others have nothing to do with that. Each gets the same answer alone, beside the others, and in another order.
#[test]
fn the_others_change_nothing() {
    let said = |functions: &[String]| {
        let (_, all) = check_one("others", &format!("#include <stdlib.h>\n#include <time.h>\n{}", functions.concat()));
        let mut said: Vec<String> = all.iter().map(|one| format!("{}: {:?} {:?} {:?}", one.function, one.promise(), one.open, one.types.iter().map(|one| &one.verdict).collect::<Vec<_>>())).collect();
        said.sort();
        said
    };
    let three = |at: usize| {
        [format!("// holds: gives 0..=1\nint f{at}(int n) {{ return (time(0) + rand() + n) % 7 == 1; }}\n"), format!("// holds: uses nothing\nlong g{at}(void) {{ return time(0); }}\n"), format!("// holds: uses nothing\nint h{at}(void) {{ return rand(); }}\n")]
    };
    let mut all: Vec<String> = (0..30).flat_map(three).collect();
    let together = said(&all);
    assert_eq!(together.iter().filter(|one| one.contains("broken")).count(), 60, "{together:?}");
    all.reverse();
    assert_eq!(said(&all), together);
    let alone: Vec<String> = three(0).iter().flat_map(|one| said(std::slice::from_ref(one))).collect();
    assert!(alone.iter().all(|one| together.contains(one)), "{alone:?}");
}

#[test]
fn needs_callbacks_structs_tables_and_shadows() {
    let code = r#"
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#include <signal.h>
#include <pthread.h>
#include <sys/socket.h>

// holds: uses nothing
int pure_math(int a, int b) { return (a & 0xff) + (b & 0xff); }

// holds: uses clock
long get_now(void) { return (long)time(NULL); }

// holds: uses files
void touch_file(const char *p) { FILE *f = fopen(p, "r"); if (f) fclose(f); }

// holds: uses prints
void say_err(void) { fprintf(stderr, "oops\n"); }

// holds: uses environment
int has_home(void) { return getenv("HOME") != NULL; }

// holds: uses network
int make_sock(void) { int s = socket(AF_INET, SOCK_STREAM, 0); if (s >= 0) close(s); return s; }

// holds: uses waits
void snooze(void) { sleep(1); }

// holds: uses random
int roll(void) { return rand(); }

// holds: uses programs
int run_cmd(void) { return system("true"); }

static int cmp_pure(const void *a, const void *b) { return (*(const int*)a > *(const int*)b) - (*(const int*)a < *(const int*)b); }
static int cmp_loud(const void *a, const void *b) { puts("cmp"); return cmp_pure(a, b); }

// holds: uses nothing
void sort_pure(int *arr, size_t n) { qsort(arr, n, sizeof(int), cmp_pure); }

// holds: uses nothing
void sort_loud(int *arr, size_t n) { qsort(arr, n, sizeof(int), cmp_loud); }

// holds: uses nothing
void sort_handed(int *arr, size_t n, int (*cmp)(const void *, const void *)) { qsort(arr, n, sizeof(int), cmp); }

typedef int (*IntFn)(int);
typedef struct { int (*fn)(void *, int); void *ctx; } Closure;

static int add_ctx(void *ctx, int x) { (void)ctx; return x; }
static int log_ctx(void *ctx, int x) { (void)ctx; puts("log"); return x; }

// holds: uses nothing
int call_handed_closure(Closure c, int x) { return c.fn(c.ctx, x); }

// holds: uses nothing
int call_local_pure_closure(int x) { Closure c = { add_ctx, NULL }; return c.fn(c.ctx, x); }

// holds: uses prints
int call_local_loud_closure(int x) { Closure c = { log_ctx, NULL }; return c.fn(c.ctx, x); }

static int inc(int x) { return x + 1; }
static int (*const const_tbl[1])(int) = { inc };
static int (*mut_tbl[1])(int) = { inc };

// holds: uses nothing
int via_const_tbl(int x) { return const_tbl[0](x); }

// holds: uses nothing
int via_mut_tbl(int x) { return mut_tbl[0](x); }

static void on_sig(int s) { (void)s; puts("sig"); }
void reg_signal(void) { signal(SIGINT, on_sig); }
void reg_signal_handed(void (*h)(int)) { signal(SIGINT, h); }

static void *worker(void *arg) { (void)arg; puts("thread"); return NULL; }
void spawn_worker(void) { pthread_t t; pthread_create(&t, NULL, worker, NULL); }
void spawn_handed(void *(*fn)(void *), void *arg) { pthread_t t; pthread_create(&t, NULL, fn, arg); }

static void on_exit_cb(void) { puts("bye"); }
void reg_atexit(void) { atexit(on_exit_cb); }
void reg_atexit_handed(void (*f)(void)) { atexit(f); }

// const void * callback context passed to external callback runner
void sort_void_ctx(const void *data, size_t n) { qsort((void *)data, n, 4, cmp_pure); }
"#;
    let (look, ans) = check_one("needs_cb", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);

    assert_eq!(by_name(&ans, "pure_math").promise(), Some("kept"));
    assert_eq!(needs_vec(by_name(&ans, "get_now")), ["clock"]);
    assert_eq!(by_name(&ans, "get_now").promise(), Some("kept"));
    assert_eq!(needs_vec(by_name(&ans, "touch_file")), ["files"]);
    assert_eq!(by_name(&ans, "touch_file").promise(), Some("kept"));
    assert_eq!(needs_vec(by_name(&ans, "say_err")), ["prints"]);
    assert_eq!(by_name(&ans, "say_err").promise(), Some("kept"));
    assert_eq!(needs_vec(by_name(&ans, "has_home")), ["environment"]);
    assert_eq!(needs_vec(by_name(&ans, "make_sock")), ["network"]);
    assert_eq!(needs_vec(by_name(&ans, "snooze")), ["waits"]);
    assert_eq!(needs_vec(by_name(&ans, "roll")), ["random"]);
    assert_eq!(needs_vec(by_name(&ans, "run_cmd")), ["programs", "waits"]);

    // qsort
    assert_eq!(by_name(&ans, "sort_pure").promise(), Some("kept"));
    assert_eq!(by_name(&ans, "sort_pure").open, None);
    assert_eq!(needs_vec(by_name(&ans, "sort_loud")), ["prints"]);
    assert_eq!(by_name(&ans, "sort_loud").promise(), Some("open"));
    assert!(by_name(&ans, "sort_handed").open.is_some());
    assert_eq!(by_name(&ans, "sort_handed").promise(), Some("open"));

    // Closures (16-byte struct coerced to two registers!)
    assert!(by_name(&ans, "call_handed_closure").open.is_some());
    assert_eq!(by_name(&ans, "call_local_pure_closure").open, None);
    assert_eq!(by_name(&ans, "call_local_pure_closure").promise(), Some("kept"));
    assert_eq!(needs_vec(by_name(&ans, "call_local_loud_closure")), ["prints"]);
    assert_eq!(by_name(&ans, "call_local_loud_closure").open, None);

    // Function pointer tables (const vs mutable)
    assert_eq!(by_name(&ans, "via_const_tbl").open, None);
    assert_eq!(by_name(&ans, "via_const_tbl").promise(), Some("kept"));
    assert!(by_name(&ans, "via_mut_tbl").open.is_some());
    assert_eq!(by_name(&ans, "via_mut_tbl").promise(), Some("open"));

    // signal, pthread_create, atexit
    assert_eq!(needs_vec(by_name(&ans, "reg_signal")), ["prints", "process"]);
    assert!(by_name(&ans, "reg_signal_handed").open.is_some());
    assert_eq!(needs_vec(by_name(&ans, "spawn_worker")), ["threads", "prints"]);
    assert!(by_name(&ans, "spawn_handed").open.is_some());
    assert_eq!(needs_vec(by_name(&ans, "reg_atexit")), ["prints"]);
    assert!(by_name(&ans, "reg_atexit_handed").open.is_some());

    // const void * may hide code when handed to calls_handed
    // `qsort_r` only calls its comparer, and that one is known
    assert!(by_name(&ans, "sort_void_ctx").open.is_none());
}

#[test]
fn project_defined_shadow_of_libc_names() {
    let (look, ans) = check_proj(
        "shadow_libc",
        &[
            (
                "src/a.c",
                r#"
// Project defines its own `time` globally, and a `static` `exit`.
// holds: uses nothing
int time(int x) { return x & 7; }

// holds: uses nothing
// holds: gives 0..=7
static int exit(int x) { return x & 7; }

// holds: uses nothing
int use_both(int x) { return time(x) + exit(x); }
"#,
            ),
            (
                "src/b.c",
                r#"
#include <stdlib.h>
// Calls real libc exit, while `time` is the project's global function.
// holds: uses exit
void real_exit(void) { exit(1); }
"#,
            ),
        ],
    );
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    assert_eq!(by_file_name(&ans, "src/a.c", "use_both").promise(), Some("kept"));
    assert_eq!(needs_vec(by_file_name(&ans, "src/a.c", "use_both")), Vec::<&str>::new());
    assert_eq!(by_file_name(&ans, "src/a.c", "exit").types[0].verdict, Verdict::Ok);
    assert_eq!(needs_vec(by_file_name(&ans, "src/b.c", "real_exit")), ["exit"]);
    assert_eq!(by_file_name(&ans, "src/b.c", "real_exit").promise(), Some("kept"));
}

#[test]
fn static_same_name_headers_macros_ifdef_extern_asm_setjmp() {
    let (look, ans) = check_proj(
        "tricky_c",
        &[
            (
                "include/util.h",
                r#"
#ifndef UTIL_H
#define UTIL_H
// holds: gives 1..=12
static inline int next_month(int m /* holds: 1..=12 */) {
    return m % 12 + 1;
}
#endif
"#,
            ),
            (
                "src/a.c",
                r#"
#include <stdio.h>
#include <setjmp.h>
#include "util.h"

// holds: uses nothing
static int helper(int x) { return x & 3; }

// holds: uses nothing
int call_a(int x /* holds: 1..=12 */) { return helper(x) + next_month(x); }

#define HIDE_PRINT(v) printf("%d\n", (v))
#define HIDE_CALL(m) next_month(m)

// holds: uses nothing
void via_macro_print(int x) { HIDE_PRINT(x); }

int via_macro_bad_call(int x) { return HIDE_CALL(x); }

extern int unknown_extern(int x);
// holds: uses nothing
int calls_extern(int x) { return unknown_extern(x); }

// holds: uses nothing
// holds: gives 0..=1
int uses_asm(int x) {
    int r;
    __asm__ volatile("mov %1, %0" : "=r"(r) : "r"(x));
    return r & 1;
}

static jmp_buf env;
static void do_jump(void) { longjmp(env, 1); }

// holds: uses nothing
// holds: gives 0..=0
int tricky_setjmp(void) {
    volatile int x = 0;
    if (setjmp(env) == 0) {
        x = 5;
        do_jump();
    }
    return x;
}

// holds: uses nothing
int with_ifdef_inside(int x) {
#ifdef EXTRA_LOG
    puts("extra");
#endif
    return x;
}

#ifdef NEVER_DEFINED
// holds: uses nothing
int left_out_fn(int x) {
    return next_month(x);
}
#endif
"#,
            ),
            (
                "src/b.c",
                r#"
#include <stdio.h>
#include "util.h"

// Same static name as src/a.c, but this one prints!
static int helper(int x) { puts("from b"); return x; }

// holds: uses nothing
int call_b(int x) { return helper(x); }

int bad_header_call(int x) { return next_month(x); }
"#,
            ),
        ],
    );
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);

    // Header static inline function (with include guard NOT treated as left_out)
    let nm = by_file_name(&ans, "include/util.h", "next_month");
    assert_eq!(nm.open, None);
    assert_eq!(nm.types[0].verdict, Verdict::Ok);

    // Two static functions with the same name in different files stay distinct
    assert_eq!(by_file_name(&ans, "src/a.c", "call_a").promise(), Some("kept"));
    assert_eq!(by_file_name(&ans, "src/a.c", "call_a").types[0].verdict, Verdict::Ok);
    assert_eq!(needs_vec(by_file_name(&ans, "src/b.c", "call_b")), ["prints"]);
    assert_eq!(by_file_name(&ans, "src/b.c", "call_b").promise(), Some("broken"));
    assert!(matches!(by_file_name(&ans, "src/b.c", "bad_header_call").types[0].verdict, Verdict::Mistake(_)));

    // Macros hiding calls
    assert_eq!(needs_vec(by_file_name(&ans, "src/a.c", "via_macro_print")), ["prints"]);
    assert_eq!(by_file_name(&ans, "src/a.c", "via_macro_print").promise(), Some("broken"));
    assert!(matches!(by_file_name(&ans, "src/a.c", "via_macro_bad_call").types[0].verdict, Verdict::Mistake(_)));

    // Extern without body, inline asm, setjmp
    assert!(by_file_name(&ans, "src/a.c", "calls_extern").open.is_some());
    assert!(by_file_name(&ans, "src/a.c", "uses_asm").open.is_some());
    assert!(matches!(by_file_name(&ans, "src/a.c", "uses_asm").types[0].verdict, Verdict::Unsure(_)));
    let sj = by_file_name(&ans, "src/a.c", "tricky_setjmp");
    assert!(sj.open.is_some());
    assert_ne!(sj.types[0].verdict, Verdict::Ok, "setjmp must NEVER be falsely ok");

    // #ifdef leaving code out
    let wi = by_file_name(&ans, "src/a.c", "with_ifdef_inside");
    assert!(wi.open.is_some());
    assert_eq!(wi.promise(), Some("open"));
    let lo = by_file_name(&ans, "src/a.c", "left_out_fn");
    assert!(lo.open.is_some());
    assert_eq!(lo.promise(), Some("open"));
    assert!(matches!(lo.types[0].verdict, Verdict::Unsure(_)));
}

#[test]
fn ndebug_and_assert_dual_build() {
    let code = r#"
#include <assert.h>
#include <stdio.h>

// holds: gives 1..=12
int ok_month(int m /* holds: 1..=12 */) { return m; }

// holds: gives 0..=9
int only_without_ndebug(int x) {
    assert(x >= 0 && x <= 9);
    return x;
}

// holds: gives 0..=9
int only_with_ndebug(int x) {
#ifdef NDEBUG
    return x & 7;
#else
    return x;
#endif
}

// holds: gives 0..=9
int both_ok(int x) {
    assert(x >= 0);
    return x & 7;
}

int assert_guards_call(int x) {
    assert(x >= 1 && x <= 12);
    return ok_month(x);
}

// holds: uses nothing
int assert_prints(int x) {
    assert(printf("%d\n", x) >= 0);
    return x;
}
"#;
    let (look, ans) = check_one("ndebug_assert", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);

    let a = by_name(&ans, "only_without_ndebug");
    assert_eq!(a.types.len(), 2, "{:?}", a.types);
    assert_eq!(a.types[0].verdict, Verdict::Ok);
    assert!(a.types[1].what.contains("NDEBUG"));
    assert!(matches!(a.types[1].verdict, Verdict::Mistake(_)));

    let b = by_name(&ans, "only_with_ndebug");
    assert_eq!(b.types.len(), 2, "{:?}", b.types);
    assert!(matches!(b.types[0].verdict, Verdict::Mistake(_)));
    assert!(b.types[1].what.contains("NDEBUG"));
    assert_eq!(b.types[1].verdict, Verdict::Ok);

    let c = by_name(&ans, "both_ok");
    assert!(c.types.iter().all(|q| q.verdict == Verdict::Ok), "{:?}", c.types);

    let d = by_name(&ans, "assert_guards_call");
    assert!(d.types.iter().any(|q| matches!(q.verdict, Verdict::Mistake(_))), "{:?}", d.types);

    let e = by_name(&ans, "assert_prints");
    assert_eq!(needs_vec(e), ["prints"]);
    assert_eq!(e.promise(), Some("broken"));
}

#[test]
fn compile_commands_errors_spaces_and_incremental_updates() {
    let tmp = TempDir::new("cc_inc");
    let c_file = tmp.write(
        "code/my file.c",
        r#"
#include "defs.h"
// holds: gives 0..=10
int scaled(int x /* holds: 0..=5 */) { return x * FACTOR; }
"#,
    );
    tmp.write("inc/defs.h", "#define FACTOR 2\n");
    let cc = serde_json::json!([{
        "directory": tmp.0.display().to_string(),
        "command": "cc -Iinc -O2 -Wall -c \"code/my file.c\" -o out.o",
        "file": "code/my file.c"
    }]);
    tmp.write("compile_commands.json", &cc.to_string());

    assert!(C.is_in(&tmp.0));
    assert_eq!(C.project_of(&c_file), Some(tmp.0.clone()));

    let kept = tmp.0.join(".kept");
    let mut proj = C.open(&tmp.0, &kept);
    let look1 = proj.look(&[], &[]);
    assert!(look1.troubles.is_empty(), "{:?}", look1.troubles);
    let ans1 = answers(&look1);
    assert_eq!(by_name(&ans1, "scaled").types[0].verdict, Verdict::Ok);

    // Change the header (same byte length: 2 -> 3) and pass it in `changed`.
    let hdr = tmp.write("inc/defs.h", "#define FACTOR 3\n");
    let look2 = proj.look(&[], &[hdr]);
    assert!(look2.troubles.is_empty(), "{:?}", look2.troubles);
    let ans2 = answers(&look2);
    assert!(matches!(by_name(&ans2, "scaled").types[0].verdict, Verdict::Mistake(_)));

    // Break compilation: old answers must not remain, Trouble must be emitted, function still listed as hidden.
    tmp.write("code/my file.c", "int broken_fn(int x) { return UNDEFINED_SYM; }\n// holds: gives 0..=1");
    let look3 = proj.look(&[], &[c_file.clone()]);
    assert!(!look3.troubles.is_empty());
    let ans3 = answers(&look3);
    assert!(by_name(&ans3, "broken_fn").open.is_some());
}

/// What's kept is the same for all projects, so it doesn't grow with them.
#[test]
fn one_thing_is_kept_for_all_projects() {
    let tmp = TempDir::new("kept");
    let (kept, code) = (tmp.0.join("cache"), "#include <string.h>\n// holds: gives 3..=3\nint many(void) { char all[8]; strcpy(all, \"abc\"); return strlen(all); }\n");
    tmp.write("cache/c-library-0000000000000000.ll", "old version");
    let files = ["one/src/a.c", "two/src/a.c", "three/src/a.c"].map(|one| tmp.write(one, code));
    // At once, and all begin with nothing
    let says = |file: &PathBuf| answers(&C.open(&C.project_of(file).unwrap(), &kept).look(&[], &[]))[0].types[0].verdict.clone();
    let all: Vec<Verdict> = std::thread::scope(|scope| files.each_ref().map(|one| scope.spawn(|| says(one))).into_iter().map(|one| one.join().unwrap()).collect());
    assert_eq!(all, vec![Verdict::Ok; 3]);
    let names = |folder: &Path| -> Vec<String> { std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap()).collect() };
    let left: Vec<String> = names(&kept).into_iter().filter(|one| one != "passing").collect();
    assert!(left.len() == 1 && left[0].starts_with("c-library-") && names(&kept.join("passing")).is_empty(), "{left:?} {:?}", names(&kept.join("passing")));
}

/// After each change, the project has to say what a new one says that has never seen anything else.
#[test]
fn nothing_old_stays() {
    let commands = serde_json::json!([{"directory": ".", "file": "src/a.c", "arguments": ["cc", "-Iinclude", "-Isrc", "-c", "src/a.c"]}]).to_string();
    let uses = |what: &str| format!("#include <{what}>\n#ifndef VAL\n#define VAL 1\n#endif\n// holds: gives 1..=1\nint f(void) {{ return VAL; }}\n");
    // What's there, what then changes (`None`: it goes away), and what's right before and after it
    let stories: [(&str, &[(&str, &str)], (&str, Option<&str>), [&str; 2]); 7] = [
        ("an empty header goes away", &[("include/opt.h", ""), ("src/opt.h", "#define VAL 99\n")], ("include/opt.h", None), ["ok", "mistake"]),
        ("a `.c` in front of another one", &[("src/opt.h", "#include <part.c>\n"), ("src/part.c", "#define VAL 1\n")], ("include/part.c", Some("#define VAL 99\n")), ["ok", "mistake"]),
        ("a header in front of another one", &[("src/opt.h", "#define VAL 1\n")], ("include/opt.h", Some("#define VAL 99\n")), ["ok", "mistake"]),
        ("a header that was missing", &[], ("src/opt.h", Some("#define VAL 1\n")), ["", "ok"]),
        ("a header that another one was missing", &[("src/opt.h", "#include <deep.h>\n")], ("include/deep.h", Some("#define VAL 99\n")), ["", "mistake"]),
        ("a broken header gets repaired, and nobody says so", &[("src/opt.h", "#define VAL (\n")], ("src/opt.h", Some("#define VAL 1\n")), ["", "ok"]),
        ("a header goes away for good", &[("src/opt.h", "#define VAL 1\n")], ("src/opt.h", None), ["ok", ""]),
    ];
    for (story, files, (name, then), right) in stories {
        let tmp = TempDir::new("old");
        tmp.write("compile_commands.json", &commands);
        tmp.write("src/a.c", &uses("opt.h"));
        files.iter().for_each(|one| _ = tmp.write(one.0, one.1));
        let mut project = C.open(&tmp.0, &tmp.0.join(".kept"));
        let mut says = |changed: &[PathBuf]| match answers(&project.look(&[], changed)).iter().find(|one| one.function == "f").and_then(|one| one.types.first()).map(|one| one.verdict.clone()) {
            Some(Verdict::Ok) => "ok",
            Some(Verdict::Mistake(_)) => "mistake",
            _ => "",
        };
        let before = says(&[]);
        let path = tmp.write(name, then.unwrap_or(""));
        if then.is_none() {
            std::fs::remove_file(&path).unwrap();
        }
        let told = if story.ends_with("nobody says so") { vec![] } else { vec![path] };
        assert_eq!([before, says(&told)], right, "{story}");
    }
}

#[test]
fn redteam_functions_handed_stored_returned_and_tables() {
    let code = r#"
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <signal.h>
#include <unistd.h>

// holds: gives 28..=31
int days(int month /* holds: 1..=12 */) { return month == 2 ? 28 : 31; }

typedef int (*IntFn)(int);
static IntFn g_slot = NULL;

// Returning, storing, or handing a limited function to unknown code must NEVER be ok.
IntFn return_days(void) { return days; }
void store_days(void) { g_slot = days; }
void hand_days(void (*sink)(IntFn)) { sink(days); }

int via_ptr_ok(int m /* holds: 1..=12 */) { IntFn f = days; return f(m); }
int via_ptr_bad(int m) { IntFn f = days; return f(m); }

static IntFn const const_days_tbl[1] = { days };
int via_const_tbl_bad(int m) { return const_days_tbl[0](m); }

// Function returning a function pointer with a limit on its parameter.
static int id(int x) { return x; }
static int zero(int x) { (void)x; return 0; }
int (*pick_fn(int kind /* holds: 0..=1 */))(int) { return kind ? id : zero; }
int call_pick_bad(int k) { return pick_fn(k)(5); }

// Function pointer cast through uintptr_t
static int loud_fn(int x) { puts("loud"); return x; }
// holds: uses nothing
int via_uintptr(int x) {
    uintptr_t p = (uintptr_t)loud_fn;
    return ((IntFn)p)(x);
}
// holds: uses nothing
int handed_uintptr(uintptr_t p, int x) { return ((IntFn)p)(x); }

// Global mutable struct vs const struct containing function pointers
typedef struct { IntFn f; } Ops;
static Ops g_ops = { id };
static const Ops c_ops = { loud_fn };
// holds: uses nothing
int run_g_ops(int x) { return g_ops.f(x); }
// holds: uses nothing
int run_c_ops(int x) { return c_ops.f(x); }

// Union containing a function pointer
union MaybeFn { int n; IntFn f; };
static int cmp_pure(const void *a, const void *b) { (void)a; (void)b; return 0; }
// holds: uses nothing
void pass_union_fn(union MaybeFn u) { qsort(&u, 1, sizeof(u), cmp_pure); }

// Taking address of a system function without calling it
// holds: uses nothing
int addr_of_getuid(void) { void *p = (void *)getuid; return p != NULL; }

// bsearch and sigaction callbacks
// holds: uses nothing
void bsearch_handed(const void *key, const int *arr, size_t n, int (*cmp)(const void *, const void *)) {
    (void)bsearch(key, arr, n, sizeof(int), cmp);
}
static void sig_loud(int s) { (void)s; puts("sig"); }
// holds: uses process
void install_sigaction_loud(void) {
    struct sigaction sa = {0};
    sa.sa_handler = sig_loud;
    sigaction(SIGINT, &sa, NULL);
}
// holds: uses process
void install_sigaction_handed(const struct sigaction *sa) {
    sigaction(SIGINT, sa, NULL);
}

// Names that look like library functions must NOT be mistaken for them!
extern int printf_custom(int x);
extern int malloc_custom(int x);
extern int __assert_fail_custom(void);
extern int strlen_checked(const char *s);
static int panic_log(void) { return getenv("HOME") != NULL; }
// holds: uses nothing
int call_fake_printf(int x) { return printf_custom(x); }
// holds: uses nothing
int call_fake_malloc(int x) { return malloc_custom(x); }
// holds: uses nothing
int call_fake_assert(void) { return __assert_fail_custom(); }
// holds: uses nothing
int call_fake_strlen(const char *s) { return strlen_checked(s); }
// holds: uses nothing
int call_panic_log(void) { return panic_log(); }
"#;
    let (look, ans) = check_one("redteam_fn", code);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);

    assert!(matches!(by_name(&ans, "return_days").types[0].verdict, Verdict::Unsure(_)));
    assert!(matches!(by_name(&ans, "store_days").types[0].verdict, Verdict::Unsure(_)));
    assert!(matches!(by_name(&ans, "hand_days").types[0].verdict, Verdict::Unsure(_)));
    assert_eq!(by_name(&ans, "via_ptr_ok").types[0].verdict, Verdict::Ok);
    assert!(matches!(by_name(&ans, "via_ptr_bad").types[0].verdict, Verdict::Mistake(_)));
    assert!(matches!(by_name(&ans, "via_const_tbl_bad").types[0].verdict, Verdict::Mistake(_)));
    assert!(matches!(by_name(&ans, "call_pick_bad").types[0].verdict, Verdict::Mistake(_)));

    assert_eq!(needs_vec(by_name(&ans, "via_uintptr")), ["prints"]);
    assert_eq!(by_name(&ans, "via_uintptr").promise(), Some("broken"));
    assert!(by_name(&ans, "handed_uintptr").open.is_some());

    assert!(by_name(&ans, "run_g_ops").open.is_some());
    assert_eq!(needs_vec(by_name(&ans, "run_c_ops")), ["prints"]);
    assert_eq!(by_name(&ans, "run_c_ops").open, None);
    // `qsort` only calls its comparer, whatever lies in the list
    assert!(by_name(&ans, "pass_union_fn").open.is_none());

    assert_eq!(needs_vec(by_name(&ans, "addr_of_getuid")), Vec::<&str>::new());
    assert_eq!(by_name(&ans, "addr_of_getuid").promise(), Some("kept"));

    assert!(by_name(&ans, "bsearch_handed").open.is_some());
    assert_eq!(needs_vec(by_name(&ans, "install_sigaction_loud")), ["prints", "process"]);
    assert_eq!(by_name(&ans, "install_sigaction_loud").promise(), Some("open"));
    assert!(by_name(&ans, "install_sigaction_handed").open.is_some());

    for fake in ["call_fake_printf", "call_fake_malloc", "call_fake_assert", "call_fake_strlen"] {
        assert!(by_name(&ans, fake).open.is_some(), "{fake} must be open");
    }
    assert_eq!(needs_vec(by_name(&ans, "call_panic_log")), ["environment"]);
    assert_eq!(by_name(&ans, "call_panic_log").promise(), Some("broken"));
}

#[test]
fn redteam_dialect_flags_and_comment_edge_cases() {
    // 1. -funsigned-char and -fwrapv from compile_commands.json change C semantics
    let tmp = TempDir::new("cc_dialect");
    tmp.write(
        "src/d.c",
        r#"
// holds: gives 0..=255
int widen_char(char c) { return c; }

// holds: gives 0..=7
int wrap_add(int x) { return (x + 1) & 7; }
"#,
    );
    let cc = serde_json::json!([{
        "directory": tmp.0.display().to_string(),
        "arguments": ["clang", "-funsigned-char", "-fwrapv", "-c", "src/d.c", "-o", "d.o"],
        "file": "src/d.c"
    }]);
    tmp.write("compile_commands.json", &cc.to_string());
    let mut proj = C.open(&tmp.0, &tmp.0.join(".kept"));
    let look = proj.look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let ans = answers(&look);
    assert_eq!(by_name(&ans, "widen_char").types[0].verdict, Verdict::Ok);
    assert_eq!(by_name(&ans, "wrap_add").types[0].verdict, Verdict::Ok);

    // 2. Comment traps: string literal, non-nested /* */, prose note, void gives error, last line without newline
    let traps = r#"
const char *in_str = "// holds: gives 0..=1";
// holds: the mutex lock
int ok_fn(int x) /* holds: 0..=7 */ { return x & 7; }
/* non-nested /* block comment */
// holds: gives 0..=7
int after_block_comment(int x) { return x & 7; }
// holds: gives 0..=1
void void_gives(void) {}
// holds: uses nothign
int typo_uses(void) { return 0; }
// holds: gives 0..=1"#;
    let (look_t, ans_t) = check_one("comment_traps", traps);
    assert_eq!(by_name(&ans_t, "ok_fn").types[0].verdict, Verdict::Ok);
    assert_eq!(by_name(&ans_t, "after_block_comment").types[0].verdict, Verdict::Ok);
    // Prose comment is a note (`is_note: true`), not an error.
    assert!(look_t.troubles.iter().any(|t| t.is_note && t.line == 3), "{:?}", look_t.troubles);
    // void_gives, typo_uses, and trailing comment on last line are all errors (`is_note: false`).
    let errs: Vec<u32> = look_t.troubles.iter().filter(|t| !t.is_note).map(|t| t.line).collect();
    assert_eq!(errs.len(), 3, "expected 3 comment errors, got {:?}", look_t.troubles);
}

#[test]
fn uncompiled_files_with_holds_get_a_note() {
    let tmp = TempDir::new("unused");
    let a = tmp.write("src/a.c", "// holds: gives 0..=1\nint a(int x) { return x & 1; }\n");
    tmp.write("include/lonely.h", "// holds: gives 0..=1\nstatic inline int lonely(int x) { return x; }\n");
    let too = tmp.write("src/lonely_too.h", "// holds: gives 0..=1\nint too(int x);\n");
    let t = tmp.write("tests/t.c", "// holds: gives 0..=1\nint t(int x) { return x; }\n");
    let plain = tmp.write("include/plain.h", "int plain(int x);\n");
    tmp.write("include/prose.h", "// holds: the mutex lock\nint prose(int x);\n");
    tmp.write("include/str.h", "const char *s = \"// holds: gives 0..=1\";\n");
    tmp.write(".git/ignored.c", "// holds: gives 0..=1\nint g(int x) { return x; }\n");
    tmp.write("build/ignored.c", "// holds: gives 0..=1\nint b(int x) { return x; }\n");
    let notes = |look: &Look| -> Vec<String> {
        look.troubles.iter().filter(|one| one.is_note && one.what.contains("doesn't compile it")).map(|one| one.file.to_string()).collect()
    };

    // `build` is only a name, and somebody's own sources may lie in there
    assert_eq!(notes(&C.open(&tmp.0, &tmp.0.join(".kept")).look(&[], &[])), ["build/ignored.c", "include/lonely.h", "src/lonely_too.h", "tests/t.c"]);
    // but not if git ignores it
    tmp.write(".git/HEAD", "ref: refs/heads/main\n");
    tmp.write(".gitignore", "build/\n");
    let mut proj = C.open(&tmp.0, &tmp.0.join(".kept"));

    let look = proj.look(&[], &[]);
    assert_eq!(notes(&look), ["include/lonely.h", "src/lonely_too.h", "tests/t.c"]);

    // Adding a `holds:` line to an uncompiled file produces a note; same-length edit clears it.
    tmp.write("include/plain.h", "// holds: gives 0..=1\nint plain(int x);\n");
    let look = proj.look(&[], &[plain.clone()]);
    assert_eq!(notes(&look), ["include/lonely.h", "include/plain.h", "src/lonely_too.h", "tests/t.c"]);
    tmp.write("include/plain.h", "// notes: gives 0..=1\nint plain(int x);\n");
    let look = proj.look(&[], &[plain]);
    assert_eq!(notes(&look), ["include/lonely.h", "src/lonely_too.h", "tests/t.c"]);

    // Deleting an uncompiled file removes its note.
    std::fs::remove_file(&t).unwrap();
    let look = proj.look(&[], &[t]);
    assert_eq!(notes(&look), ["include/lonely.h", "src/lonely_too.h"]);

    // Including a previously uncompiled header removes its note and checks its functions.
    tmp.write("src/a.c", "#include \"lonely.h\"\n// holds: gives 0..=1\nint a(int x) { return x & 1; }\n");
    let look = proj.look(&[], &[a]);
    assert_eq!(notes(&look), ["src/lonely_too.h"]);
    let ans = answers(&look);
    assert!(matches!(by_file_name(&ans, "include/lonely.h", "lonely").types[0].verdict, Verdict::Mistake(_)));

    // Explicitly checking an uncompiled file emits an error without a duplicate note.
    let look = proj.look(&[too], &[]);
    let about_too: Vec<bool> = look.troubles.iter().filter(|one| &*one.file == "src/lonely_too.h").map(|one| one.is_note).collect();
    assert_eq!(about_too, [false]);
}

/// The compiler may take the body of an `inline` function, or the one that another file has: so both have to do the same.
#[test]
fn inline_functions_of_two_files() {
    let uses = "// holds: gives 1..=1\nint use(void) { return pick(); }\n";
    let given = |what: &str| format!("{what}#include \"h.h\"\n");
    let stories: [(&str, String, String, &str); 9] = [
        ("", "int pick(void);\n".into(), "inline int pick(void) { return 1; }\nextern inline int pick(void);\n".into(), "ok"),
        ("", "int pick(void);\n".into(), "inline int pick(void) { return 9; }\nextern inline int pick(void);\n".into(), "mistake"),
        ("", "inline int pick(void) { return 1; }\n".into(), "inline int pick(void) { return 9; }\nextern inline int pick(void);\n".into(), "unsure"),
        ("inline int pick(void) { return 1; }\n", given(""), given("") + "extern inline int pick(void);\n", "ok"),
        ("inline int pick(void) { return VAL; }\n", given("#define VAL 1\n"), given("#define VAL 9\n") + "extern inline int pick(void);\n", "unsure"),
        ("inline int pick(void) { return VAL; }\n", given("#define VAL 1\n"), given("#define VAL 9\n") + "int other(void) { return pick(); }\n", "unsure"),
        ("INLINE int pick(void) { return VAL; }\n", given("#define VAL 1\n#define INLINE inline\n"), given("#define VAL 9\n#define INLINE\n"), "unsure"),
        ("inline int pick(void) { int all[] = {VAL, 2, 3, 4}; return all[0]; }\n", given("#define VAL 1\n"), given("#define VAL 9\n") + "extern inline int pick(void);\n", "unsure"),
        ("inline int pick(void) { const char *s = \"x\"; return s[0] == 'x'; }\n", given(""), given("static const char *name(void) { return \"name\"; }\n") + "extern inline int pick(void);\nconst char *(*get)(void) = name;\n", "ok"),
    ];
    for (header, a, b, right) in stories {
        let (_, all) = check_proj("inline", &[("include/h.h", header), ("src/a.c", &(a.clone() + uses)), ("src/b.c", &b)]);
        let said = match by_name(&all, "use").types[0].verdict { Verdict::Ok => "ok", Verdict::Unsure(_) => "unsure", Verdict::Mistake(_) => "mistake" };
        assert_eq!(said, right, "{header}{a}{b}");
    }
}

/// Without a `Makefile` or a `src`: what belongs together, and what only lies there.
#[test]
fn files_side_by_side() {
    // Those in `src` belong to the project around it, and are nothing by themselves
    let tmp = TempDir::new("flat");
    let files = ["include/w.h", "src/w2.h", "src/a.c", "src/b.c", "src/sub/c.c", "src/sub/d.c"].map(|name| tmp.write(name, if name.ends_with("a.c") { "int f(void) { return 1; }\n" } else { "int f(void);\nstatic int g(void) { return f(); }\n" }));
    files.iter().for_each(|one| assert_eq!(C.project_of(one), Some(tmp.0.clone()), "{one:?}"));
    let limited = "// holds: gives 0..=5\nint lim(int x /* holds: 0..=5 */) { return x; }\n";
    let calls = "int lim(int x);\nint caller(void) { return lim(9); }\n";
    let main = "int main(void) { return 0; }\n";
    // The files, and what the call in `b.c` is. Nothing: they don't belong together
    let stories: [(&[(&str, &str)], &str); 6] = [
        (&[("a.c", limited), ("b.c", calls)], "mistake"),
        (&[("a.c", &format!("{limited}{main}")), ("b.c", calls), ("c.c", main)], "mistake"),
        // Never in the same program
        (&[("a.c", &format!("{limited}{main}")), ("b.c", &format!("{calls}{main}"))], ""),
        (&[("a.c", &format!("{limited}{main}")), ("b.c", &format!("#include \"b.h\"\n{calls}{main}")), ("b.h", "")], "unsure"),
        (&[("a.c", limited), ("b.c", calls), ("c.c", "int same(void) { return 1; }\n"), ("d.c", "int same(void) { return 2; }\n")], ""),
        (&[("a.inc", limited), ("b.c", "#include \"a.inc\"\nint caller(void) { return lim(9); }\n")], "mistake"),
    ];
    for (files, right) in stories {
        let tmp = TempDir::new("flat");
        files.iter().for_each(|(name, text)| _ = tmp.write(name, text));
        assert_eq!(C.is_in(&tmp.0), !right.is_empty(), "{files:?}");
        assert_eq!(C.project_of(&tmp.0.join("b.c")).is_some(), !right.is_empty(), "{files:?}");
        if !right.is_empty() {
            let all = answers(&C.open(&tmp.0, &tmp.0.join(".kept")).look(&[], &[]));
            let got = match by_name(&all, "caller").types.first().map(|one| &one.verdict) {
                Some(Verdict::Mistake(_)) => "mistake",
                Some(Verdict::Ok) => "ok",
                _ => "unsure",
            };
            assert_eq!(got, right, "{files:?}");
        }
    }
}

/// A place has no room for a line and each column of it. So in long ones, or in the last ones of a file with many, it may say that it doesn't know.
#[test]
fn long_lines() {
    let tmp = TempDir::new("long_lines");
    let head = "int shown;\nstatic int puts_it(int a) { shown = a; return 0; }\n";
    let function = |name: &str, wide: usize, code: &str| format!("// holds: gives 1\nint {name}(int a) {{{}{code} }}\n", " ".repeat(wide));
    for (begin, wide, is_known) in [(0, 0, true), (0, 2040, true), (0, 4090, true), (0, 60_000, true), (0, 70_000, false), (32_000, 9_000, true), (40_000, 9_000, false), (40_000, 1_000, true)] {
        let (known, unknown) = (function("known", wide, "shown = 1; puts_it(a); return 1;"), function("unknown", wide, "int b = (shown = 1) + puts_it(a); return shown + b * 0;"));
        let file = tmp.write("a.c", &format!("{head}{}{known}{unknown}", "\n".repeat(begin)));
        let all = answers(&C.open(&file, &tmp.0.join(".kept")).look(&[], &[]));
        let said = |name: &str| by_name(&all, name).types[0].verdict.clone();
        assert!(!matches!(said("unknown"), Verdict::Ok), "{begin} {wide}");
        match said("known") {
            Verdict::Ok => assert!(is_known, "{begin} {wide}"),
            Verdict::Unsure(why) => assert!(!is_known && why.starts_with("nobody can find this in the text of its line"), "{begin} {wide}: {why}"),
            other => panic!("{other:?}"),
        }
    }
}

/// A file that changes what the library does belongs to all others that lie there, though none of them says its name.
#[test]
fn files_that_count_for_all() {
    let copies = "#include <string.h>\n// holds: uses nothing\nvoid b(void) { strdup(\"a\"); }\n";
    let counts = "#include <string.h>\n// holds: uses nothing\nint b(const char *a) { return strlen(a) > 3; }\n";
    let ends = "#include <stdlib.h>\n// holds: uses exit\nvoid b(void) { exit(0); }\n";
    let own = "#include <stdio.h>\nstatic char room[999];\nvoid *malloc(unsigned long n) { puts(\"LOUD\"); return room; }\n";
    let hook = "#include <stdio.h>\n#include <stdlib.h>\nstatic void loud(void) { puts(\"LOUD\"); }\nvoid hooks(void) { atexit(loud); }\n";
    let bye = "#include <stdio.h>\n__attribute__((destructor)) static void loud(void) { puts(\"LOUD\"); }\n";
    let (broken, with_main) = (format!("{own}int x = nobody_has_this;\n"), format!("{own}int main(void) {{ return 0; }}\n"));
    let quiet = own.replace("void *malloc", "static void *mine");
    // These two are never in one program, so neither of them says anything about the other one
    let (alone, stream) = (format!("int same(void) {{ return 1; }}\n{counts}"), "#define _GNU_SOURCE\n#include <stdio.h>\nint same(void) { return 2; }\nstatic ssize_t loud(void *c, char *b, size_t n) { puts(\"LOUD\"); return 0; }\nFILE *makes(void) { cookie_io_functions_t all = {loud}; return fopencookie(0, \"r\", all); }\n");
    let prints = "#include <stdio.h>\nint same(void) { return 1; }\n// holds: uses prints\nvoid b(void) { puts(\"a\"); }\n";
    let stories: [(&str, &[&str], &str); 11] = [
        (&alone, &[stream], "kept"),
        (prints, &[stream], "kept"),
        (prints, &[stream, &stream.replace("same", "other")], "open"),
        (copies, &[own], "open"),
        (copies, &[&broken], "open"),
        (copies, &[own, "int same(void) { return 1; }\n", "int same(void) { return 2; }\n"], "open"),
        (ends, &[hook], "open"),
        (ends, &[bye], "open"),
        // Another program, or nobody else's
        (copies, &[&with_main], "kept"),
        (copies, &[&quiet], "kept"),
        (counts, &[own], "kept"),
    ];
    for (code, others, right) in stories {
        let tmp = TempDir::new("for_all");
        let file = tmp.write("b.c", code);
        (0..).zip(others).for_each(|(at, text)| _ = tmp.write(&format!("other_{at}.c"), text));
        let root = C.project_of(&file).unwrap_or(file);
        assert_eq!(by_name(&answers(&C.open(&root, &tmp.0.join(".kept")).look(&[], &[])), "b").promise(), Some(right), "{code}{others:?}");
    }
}

/// Until core-found 271 is done, a file that nobody compiles here counts for nothing, whatever stands in it: most are stand-ins for other systems, and git lost 340 answers by one of them. So these are
/// `kept`, as in 0.0.6-pre.1, and for `lib/own.c` in this `Makefile` that's wrong. The same file beside the `Makefile` belongs to the project, and if it doesn't compile, it still counts for everybody.
#[test]
fn what_nobody_compiles_counts_for_nothing() {
    let work = "#include <assert.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n// holds: uses nothing\nint rooms(void) { char *a = malloc(3); int b = a != 0; free(a); return b; }\n\
        // holds: uses nothing\nint copies(const char *a) { char *b = strdup(a); return b != 0; }\n// holds: uses nothing\nint numbers(const char *a) { return atoi(a); }\n\
        // holds: uses exit\nvoid ends(void) { exit(1); }\n// holds: uses open\nint closes(FILE *f) { return fclose(f); }\n\
        // holds: uses nothing\nvoid clears(char *to, unsigned n) { for (unsigned i = 0; i < n; i++) to[i] = 0; }\n// holds: uses nothing\nint half(int n) { assert(n > 0); return n / 2; }\n";
    let main = "int half(int n);\n// holds: uses nothing\nint main(void) { return half(4); }\n";
    let own = "#include <signal.h>\n#include <stdio.h>\n#include <stdlib.h>\nstatic char room[999];\nvoid *malloc(size_t n) { return room; }\nvoid free(void *a) { puts(\"LOUD\"); }\n\
        char *strdup(const char *a) { puts(\"LOUD\"); return 0; }\nint atoi(const char *a) { puts(\"LOUD\"); return 1; }\nvoid *memset(void *a, int c, size_t n) { return a; }\nstruct packet { int clone; };\n\
        static void loud(void) { puts(\"LOUD\"); }\nstatic void on(int n) { loud(); }\n__attribute__((constructor)) static void begins(void) { atexit(loud); signal(SIGABRT, on); }\n\
        FILE *opens(void) { return popen(\"echo LOUD\", \"r\"); }\n";
    for (at, more, right) in [("lib/own.c", "", "kept"), ("compat/deep/own.c", "", "kept"), ("own.c", "int gone(void) { return nobody_has_this; }\n", "open")] {
        let build = format!("prog: main.c work.c {at}\n\tcc -o prog main.c work.c {at}\n");
        let (_, all) = check_proj("nothing", &[("Makefile", &build), ("main.c", main), ("work.c", work), (at, &format!("{own}{more}"))]);
        for name in ["rooms", "copies", "numbers", "ends", "closes", "clears", "half", "main"] {
            let one = by_name(&all, name);
            assert_eq!(one.promise(), Some(right), "{at}: {name}, {:?}", one.open);
        }
    }
}

/// Without a `compile_commands.json`, nobody reads a `.c` file in `lib` or `util` here, even if the `Makefile` names it. The linker takes an own `strdup` out of there all the same. So whoever calls
/// one of these is open, and the reason names the file. And whoever has nothing to do with it loses nothing.
#[test]
#[ignore = "waits for core-found 271: a file that nobody compiles counts for nothing until then (`COUNTS` in beyond.rs)"]
fn what_nobody_compiles_here() {
    let work = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n// holds: uses nothing\nint rooms(void) { char *a = malloc(3); int b = a != 0; free(a); return b; }\n// holds: uses nothing\nint copies(const char *a) { char *b = strdup(a); return b != 0; }\n\
        // holds: uses nothing\nint numbers(const char *a) { return atoi(a); }\n// holds: uses exit\nvoid ends(void) { exit(1); }\n// holds: uses nothing\nint sums(int a) { return a > 3; }\n\
        // holds: uses open\nint closes(FILE *f) { return fclose(f); }\n";
    let main = "int sums(int a);\n// holds: uses nothing\nint main(void) { return sums(3); }\n";
    let layouts: [(&str, &str, &str, &str); 9] = [
        ("Makefile", "prog: main.c work.c util/own.c\n\tcc -o prog main.c work.c util/own.c\n", "", "util/"),
        ("Makefile", "SRC := $(wildcard *.c util/*.c)\nprog: $(SRC)\n\tcc -o prog $(SRC)\n", "", "util/"),
        ("Makefile", "VPATH = util\nprog: main.o work.o own.o\n\tcc -o prog $^\n", "", "util/"),
        ("CMakeLists.txt", "project(p C)\nadd_executable(prog main.c work.c util/own.c)\n", "", "util/"),
        ("CMakeLists.txt", "project(p C)\nfile(GLOB_RECURSE ALL *.c)\nadd_executable(prog ${ALL})\n", "", "util/deep/er/"),
        ("meson.build", "project('p', 'c')\nexecutable('prog', 'main.c', 'work.c', 'util/own.c')\n", "", "util/"),
        ("notes.txt", "", "", "util/"),
        ("notes.txt", "", "src/", "lib/"),
        ("notes.txt", "", "src/", ""),
    ];
    let all = ["rooms", "copies", "numbers", "ends", "sums", "main", "closes"];
    let stories: [(&str, &str, [bool; 7]); 12] = [
        // None of these is for anybody else, or does anything to the library
        ("quiet", "#include <stdio.h>\n#include <string.h>\nstruct ops { void (*free)(void *); int exit; };\nstatic char *strdup_(const char *a) { return 0; }\nstatic int atoi(const char *a) { return 1; }\n\
            #define gone(p) free(p)\n#define other malloc\n#define ALL int atoi(const char *a) { return 2; }\n#define END(f) atexit(f)\n#define HOOK __attribute__((constructor))\n\
            #ifndef exit\n#define exit my_exit\n#endif\nstruct strdup { int a; };\nstruct strdup *next(struct strdup *a, void (*destructor)(void *), int section) { destructor(a); return a; }\n\
            void drop(void *a) { other(3); gone(a); }\nint printf(const char *how, ...) __attribute__((format(printf, 1, 2)));\n\
            int twice(int init, struct ops *all) { int index = init, signal; signal = 2 * index; if (all) all->free(0); puts(\"twice\"); return signal; }\n", [true; 7]),
        ("malloc", "#include <stdio.h>\nstatic char room[999];\nvoid *malloc(unsigned long n) { puts(\"LOUD\"); return room; }\n", [false, false, true, false, true, true, false]),
        ("strdup", "#include <stdio.h>\nchar *strdup(const char *a) { puts(\"LOUD\"); return 0; }\n", [true, false, true, true, true, true, true]),
        ("by a macro", "#include <stdio.h>\n#define DEF(a) int ato ## a(const char *b) { puts(\"LOUD\"); return 1; }\nDEF(i)\n", [true, true, false, true, true, true, true]),
        ("under another name", "#include <stdio.h>\n#define gone atoi\nint gone(const char *b) { puts(\"LOUD\"); return 1; }\n", [true, true, false, true, true, true, true]),
        ("popen", "#include <stdio.h>\nint closes(FILE *f);\nint waits(void) { return closes(popen(\"echo LOUD\", \"r\")); }\n", [true, true, true, true, true, true, false]),
        ("by a header", "#include \"own.h\"\n", [true, true, false, true, true, true, true]),
        ("atexit", "#include <stdio.h>\n#include <stdlib.h>\nstatic void loud(void) { puts(\"LOUD\"); }\nvoid hooks(void) { atexit(loud); }\n", [true, true, true, false, true, true, true]),
        ("at its end", "#include <stdio.h>\n__attribute__((destructor)) static void loud(void) { puts(\"LOUD\"); }\n", [true, true, true, false, true, false, true]),
        ("at its beginning", "#include <stdio.h>\n__attribute__((constructor)) static void loud(void) { puts(\"LOUD\"); }\n", [true, true, true, false, true, false, true]),
        ("its own program", "#include <stdio.h>\nint twice(int);\nint main(void) { return twice(3); }\n", [true; 7]),
        ("broken", "#include <stdio.h>\nint atoi(const char *a) { puts(\"LOUD\"); return nobody_has_this;\n", [true, true, false, true, true, true, true]),
    ];
    let mut wrong = vec![];
    for (at, (build, text, of_work, of_own)) in layouts.iter().enumerate() {
        for (kind, own, is_known) in &stories {
            let tmp = TempDir::new("beyond");
            for (name, text) in [(format!("{build}"), *text), (format!("{of_work}main.c"), main), (format!("{of_work}work.c"), work), (format!("{of_own}own.c"), *own), ("headers/own.h".into(), "int atoi(const char *a) { return __builtin_printf(\"LOUD\"); }\n")] {
                tmp.write(&name, text);
            }
            let root = C.project_of(&tmp.0.join(format!("{of_work}work.c"))).expect("a project");
            let (mut project, commands) = (C.open(&root, &tmp.0.join(".kept")), tmp.0.join("compile_commands.json"));
            let found = answers(&project.look(&[], &[]));
            for (name, is_known) in std::iter::zip(all, is_known) {
                let one = by_name(&found, name);
                let why = one.open.as_ref().map_or("", |one| &**one);
                let is_right = if *is_known { one.promise() == Some("kept") } else { one.promise() == Some("open") && why.contains(&format!("`{of_own}own.c` isn't read here")) && why.contains("compile_commands.json") };
                if !is_right {
                    wrong.push(format!("{at} {build}, {kind}: {name} is {:?}, {why}\n", one.promise()));
                }
            }
            // Somebody puts it right, and then it's read
            if *kind == "strdup" {
                let entry = |file: String| format!("{{\"directory\": {:?}, \"file\": {file:?}, \"command\": \"cc -c {file}\"}}", tmp.0);
                std::fs::write(commands, format!("[{}]", [format!("{of_work}main.c"), format!("{of_work}work.c"), format!("{of_own}own.c")].map(entry).join(", "))).unwrap();
                let found = answers(&project.look(&[], &[tmp.0.join("compile_commands.json")]));
                let why = by_name(&found, "copies").open.as_ref().map_or("", |one| &**one);
                if by_name(&found, "copies").promise() != Some("broken") || why.contains("isn't read here") {
                    wrong.push(format!("{at} {build}, with commands: {:?}, {why}\n", by_name(&found, "copies").promise()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.concat());
}

/// The same from the other side: somebody asks about a file in `util`, and the one with the own `strdup` lies above it. Only a build file says that they belong together: whoever keeps projects
/// side by side hears nothing about one of them because of another one, and doesn't wait for it either.
#[test]
#[ignore = "waits for core-found 271: a file that nobody compiles counts for nothing until then (`COUNTS` in beyond.rs)"]
fn what_lies_around_a_lone_file() {
    let work = "#include <string.h>\n// holds: uses nothing\nint copies(const char *a) { char *b = strdup(a); return b != 0; }\n";
    let own = "#include <stdio.h>\nchar *strdup(const char *a) { puts(\"LOUD\"); return 0; }\n";
    let alone = "prog: work.c\n\tcc -o prog work.c\n";
    let stories: [(&str, &[(&str, &str)], &str); 24] = [
        ("util/work.c", &[("Makefile", "prog: util/work.o own.o\n"), ("own.c", own)], "open"),
        ("util/work.c", &[("CMakeLists.txt", "add_subdirectory(util)\n"), ("util/CMakeLists.txt", ""), ("own.c", own)], "open"),
        ("deep/util/work.c", &[("meson.build", "project('p', 'c')\nsubdir('deep/util')\n"), ("deep/util/meson.build", ""), ("lib/own.c", own)], "open"),
        ("util/work.c", &[("Makefile", "all:\n\tfor d in */; do $(MAKE) -C $$d; done\n"), ("util/Makefile", alone), ("lib/own.c", own)], "open"),
        ("util/work.c", &[("Makefile", "-include folders.mk\nall: $(FOLDERS)\n"), ("util/Makefile", alone), ("lib/own.c", own)], "open"),
        ("lib/work.c", &[("Makefile", "prog: lib/work.o src/own.o\n"), ("src/own.c", own)], "open"),
        ("work.c", &[("Makefile", ""), ("util/own.c", own)], "open"),
        // Nothing says that these have anything to do with each other
        ("lib/work.c", &[("src/own.c", own)], "kept"),
        ("lib/net/work.c", &[("src/own.c", own)], "kept"),
        ("work.c", &[("util/own.c", own)], "kept"),
        ("util/work.c", &[("own.c", own)], "kept"),
        ("util/work.c", &[("other/own.c", own)], "kept"),
        ("util/work.c", &[("Makefile", ""), ("own.c", own)], "kept"),
        ("util/work.c", &[(".git/HEAD", ""), ("own.c", own)], "kept"),
        // Files side by side that are a project, and another one in there
        ("work.c", &[("main.c", "int copies(const char *);\nint main(void) { return copies(\"a\"); }\n"), ("util/own.c", own)], "open"),
        ("work.c", &[("main.c", "int copies(const char *);\nint main(void) { return copies(\"a\"); }\n"), ("other/Makefile", ""), ("other/own.c", own)], "kept"),
        // Another repository, a folder in between that has nothing to do with it, and one that nobody looks into
        ("util/deep/work.c", &[("own.c", own)], "kept"),
        ("util/work.c", &[("Makefile", ""), ("own.c", own), ("util/.git/HEAD", "")], "kept"),
        ("work.c", &[(".hidden/own.c", own), ("util/own.c", "int twice(int a) { return 2 * a; }\n")], "kept"),
        // Projects side by side, and nothing leads from one to the other
        ("one/work.c", &[("one/Makefile", alone), ("own.c", own)], "kept"),
        ("one/work.c", &[("one/Makefile", alone), ("Makefile", "other: own.c\n\tcc -o other own.c\n"), ("own.c", own)], "kept"),
        ("one/src/work.c", &[("src/own.c", own)], "kept"),
        ("one/work.c", &[("one/CMakeLists.txt", ""), ("two/own.c", own), ("src/own.c", own)], "kept"),
        ("a/b/c/work.c", &[("src/own.c", own)], "kept"),
    ];
    let mut wrong = vec![];
    for (file, others, right) in stories {
        let tmp = TempDir::new("lone");
        let file = tmp.write(file, work);
        others.iter().for_each(|one| _ = tmp.write(one.0, one.1));
        let root = C.project_of(&file).unwrap_or(file.clone());
        let found = answers(&C.open(&root, &tmp.0.join(".kept")).look(&[], &[]));
        let one = by_name(&found, "copies");
        if one.promise() != Some(right) {
            wrong.push(format!("{file:?} {others:?}: {:?}, {:?}\n", one.promise(), one.open));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.concat());
}

/// In `/tmp`, everybody has something, also a `src`. Only a build file there says that it's a project.
#[test]
#[ignore = "waits for core-found 271: a file that nobody compiles counts for nothing until then (`COUNTS` in beyond.rs)"]
fn a_folder_for_everybody_is_no_project() {
    use std::os::unix::fs::PermissionsExt;
    let work = "#include <string.h>\n// holds: uses nothing\nint copies(const char *a) { char *b = strdup(a); return b != 0; }\n";
    let own = "char *strdup(const char *a) { return 0; }\n";
    let stories: [(&str, &[(&str, &str)], &str); 5] = [
        ("lib/work.c", &[("src/own.c", own)], "kept"),
        ("lib/work.c", &[("own.c", own)], "kept"),
        ("lib/deep/work.c", &[("src/own.c", own), ("../src/own.c", own)], "kept"),
        ("lib/work.c", &[("src/own.c", own), ("Makefile", "prog:\n\tcc lib/*.c src/*.c\n")], "open"),
        ("lib/work.c", &[("lib/more/own.c", own)], "kept"),
    ];
    for (file, others, right) in stories {
        let tmp = TempDir::new("shared");
        let file = tmp.write(&format!("all/{file}"), work);
        others.iter().for_each(|one| _ = tmp.write(&format!("all/{}", one.0), one.1));
        std::fs::set_permissions(tmp.0.join("all"), std::fs::Permissions::from_mode(0o1777)).unwrap();
        let root = C.project_of(&file).unwrap_or(file.clone());
        let found = answers(&C.open(&root, &tmp.0.join(".kept")).look(&[], &[]));
        let one = by_name(&found, "copies");
        assert_eq!(one.promise(), Some(right), "{file:?} {others:?}: {:?}", one.open);
    }
}

/// Somewhere in a repository, there's often a small libc for another machine. A compiler puts calls of `memset` or `strlen` into nearly each function with a loop, and an own one does the same as the
/// library's. So what a compiler calls by itself never comes from a file that nobody compiles here: libhydrogen had 114 of 130 functions known, and 6 with such a file. What the code calls itself
/// still counts, apart from the six names in `PUT_IN`.
#[test]
#[ignore = "waits for core-found 271: a file that nobody compiles counts for nothing until then (`COUNTS` in beyond.rs)"]
fn a_libc_for_another_machine() {
    let work = "#include <stdlib.h>\n#include <string.h>\n#include <strings.h>\nstruct big { long all[40]; };\n// holds: uses nothing\nvoid clears(char *to, unsigned n) { for (unsigned i = 0; i < n; i++) to[i] = 0; }\n\
        // holds: uses nothing\nunsigned counts(const char *a) { unsigned n = 0; while (a[n]) n++; return n; }\n// holds: uses nothing\nvoid copies(struct big *to, const struct big *from) { *to = *from; }\n\
        // holds: uses nothing\nint calls(char *a, const char *b) { memset(a, 0, 3); memcpy(a, b, 2); memmove(a, b, 2); return memcmp(a, b, 2) + bcmp(a, b, 2) + (int)strlen(b); }\n\
        // holds: uses nothing\nint reads(const char *a) { return atoi(a); }\n// holds: uses nothing\nint doubles(const char *a) { return strdup(a) != 0; }\n";
    let libc = "#include <stddef.h>\nvoid *memset(void *to, int c, size_t n) { char *p = to; while (n--) *p++ = (char)c; return to; }\n\
        void *memcpy(void *to, const void *from, size_t n) { char *p = to; const char *q = from; while (n--) *p++ = *q++; return to; }\nvoid *memmove(void *to, const void *from, size_t n) { return memcpy(to, from, n); }\n\
        int memcmp(const void *a, const void *b, size_t n) { return 0; }\nint bcmp(const void *a, const void *b, size_t n) { return 0; }\nsize_t strlen(const char *a) { size_t n = 0; while (a[n]) n++; return n; }\n";
    let more = "#include <stdio.h>\nvoid *memchr(const void *a, int c, size_t n) { return 0; }\nchar *strdup(const char *a) { return 0; }\nint sprintf(char *to, const char *how, ...) { return 0; }\n";
    for (own, right) in [(libc.to_string(), ["kept", "kept"]), (format!("{libc}int atoi(const char *a) {{ return 0; }}\n"), ["open", "kept"]), (format!("{libc}{more}"), ["kept", "open"])] {
        let (_, all) = check_proj("other_libc", &[("Makefile", "work.o: work.c\n\tcc -O2 -c work.c\n"), ("work.c", work), ("wasm/libc.c", &own)]);
        let said = ["clears", "counts", "copies", "calls", "reads", "doubles"].map(|name| by_name(&all, name).promise().unwrap_or("none"));
        assert_eq!(said, ["kept", "kept", "kept", "kept", right[0], right[1]], "{:?}", all.iter().map(|one| &one.open).collect::<Vec<_>>());
    }
}

/// `signal` is also what many call a field or a variable. In a file that nobody compiles here, the word alone made each function with an `assert` open: Booth lost 240 of 2503 answers by that.
/// A real call in there counts no more either, as in 0.0.6-pre.1 (known, 263). In a file of the project that doesn't compile, it still does.
#[test]
fn a_field_called_signal() {
    let call = "#include <signal.h>\nvoid on(int n) { (void)n; }\nvoid set(void) { signal(SIGABRT, on); }\n";
    let broken = format!("{call}int gone(void) {{ return nobody_has_this; }}\n");
    let field = "struct packet { long signal; };\nlong of(struct packet *p) { return p->signal; }\n";
    let local = "typedef struct { long handle; } sig_t;\nint make(sig_t *);\nvoid wait_for(void) { sig_t signal; make(&signal); }\n";
    for (at, text, is_known) in [("other/hsa.c", field, true), ("other/hsa.c", local, true), ("other/hsa.c", call, true), ("hsa.c", &*broken, false)] {
        let build = if is_known { "work.o: work.c\n\t$(CC) -c work.c\n" } else { "prog: work.o hsa.o\n\t$(CC) -o prog work.o hsa.o\n" };
        let (_, all) = check_proj("signal", &[("Makefile", build), ("work.c", "#include <assert.h>\nint half(int n) { assert(n > 0); return n / 2; }\n"), (at, text)]);
        let open = &by_name(&all, "half").open;
        assert_eq!(open.is_none(), is_known, "{text}{open:?}");
    }
}

/// Nobody follows a link that leads out of the project, but what lies there may still be a part of it.
/// For those right beside the build file, `build::plan` says so already.
#[test]
#[ignore = "waits for core-found 271: a file that nobody compiles counts for nothing until then (`COUNTS` in beyond.rs)"]
fn a_link_that_leads_to_what_nobody_compiles() {
    let work = "#include <string.h>\n// holds: uses nothing\nint copies(const char *a) { char *b = strdup(a); return b != 0; }\n";
    let mut wrong = vec![];
    for (link, to, is_known) in [("util/own.c", "else/own.c", false), ("util/more", "else", false), ("util/more", "else/deep", false), ("util/own.h", "else/own.c", true), ("util/more", "notes", true), ("util/more", "nowhere", true), ("util/own.c", "project/deep/quiet.c", true)] {
        let tmp = TempDir::new("links");
        let root = tmp.write("project/Makefile", "").parent().unwrap().to_path_buf();
        for (name, text) in [("project/work.c", work), ("project/deep/quiet.c", "int twice(int a) { return 2 * a; }\n"), ("else/own.c", "char *strdup(const char *a) { return 0; }\n"), ("else/deep/er/own.c", ""), ("notes/a.txt", "")] {
            tmp.write(name, text);
        }
        let link = root.join(link);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(tmp.0.join(to), &link).unwrap();
        let found = answers(&C.open(&root, &tmp.0.join(".kept")).look(&[], &[]));
        let one = by_name(&found, "copies");
        let name = link.strip_prefix(&root).unwrap().display().to_string();
        if one.promise() != Some(if is_known { "kept" } else { "open" }) || !is_known && !one.open.as_ref().is_some_and(|one| one.contains(&format!("`{name}` isn't read here"))) {
            wrong.push(format!("{name} to {to}: {:?}, {:?}\n", one.promise(), one.open));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.concat());
}

/// A bracket is open for a moment, and the function behind it is still there.
#[test]
fn a_bracket_hides_no_function() {
    for broken in ["int broken( {\n", "struct S { int x;\n", "int x = (1 + 2;\n", ""] {
        let real = format!("{broken}#include <stdio.h>\nint db_get(int x) {{ puts(\"real\"); return x; }}\n");
        let (app, main) = ("int db_get(int x);\n// holds: uses nothing\n// holds: gives 1\nint ask(void) { return db_get(3); }\n", "int ask(void);\nint main(void) { return ask(); }\n");
        let (_, all) = check_proj("hidden", &[("src/app.c", app), ("src/main.c", main), ("src/test_app.c", &format!("int ask(void);\nint db_get(int x) {{ return 1; }}\n{main}")), ("src/db.c", &real)]);
        let ask = by_name(&all, "ask");
        assert!(ask.promise() == Some("open") && matches!(ask.types[0].verdict, Verdict::Unsure(_)), "{broken}: {ask:?}");
    }
}

/// The linker takes the one that isn't `weak`, and nobody gets what the other one promises.
#[test]
fn a_weak_function_behind_another_one() {
    let header = ("src/w.h", "// holds: gives 0..=6\nint wf(int x);\n");
    let weak = ("src/a.c", "#include \"w.h\"\n// holds: uses nothing\n__attribute__((weak)) int wf(int x) { return x & 3; }\n");
    let strong = ("src/b.c", "#include \"w.h\"\n#include <stdio.h>\nint wf(int x) { puts(\"b\"); return 30; }\n");
    let (_, all) = check_proj("weak", &[header, weak, strong]);
    let [one, other] = ["src/a.c", "src/b.c"].map(|file| by_file_name(&all, file, "wf"));
    assert!(one.promise() == Some("open") && matches!(one.types[0].verdict, Verdict::Unsure(_)), "{one:?}");
    assert!(matches!(other.types[0].verdict, Verdict::Mistake(_)), "{other:?}");
    let (_, all) = check_proj("weak", &[header, weak]);
    let one = by_file_name(&all, "src/a.c", "wf");
    assert!(one.promise() == Some("kept") && matches!(one.types[0].verdict, Verdict::Ok), "{one:?}");
    // The same with `inline`, if `extern int once(int x);` doesn't give this body a name for all
    let header = ("src/w.h", "// holds: gives 0..=1\n// holds: uses nothing\ninline int once(int x) { return x & 1; }\n");
    let (user, own) = (("src/a.c", "#include \"w.h\"\nint use(int x) { return once(x); }\n"), ("src/c.c", "#include \"w.h\"\nextern int once(int x);\n"));
    for (more, promise) in [(("src/b.c", "#include <stdio.h>\nint once(int x) { puts(\"b\"); return 30; }\n"), "open"), (own, "kept")] {
        let (_, all) = check_proj("weak", &[header, user, more]);
        let one = by_file_name(&all, "src/w.h", "once");
        assert!(one.promise() == Some(promise) && matches!(one.types[0].verdict, Verdict::Ok) == (promise == "kept"), "{one:?}");
    }
}

/// What runs in front of `main` and behind it.
#[test]
fn what_belongs_to_main() {
    let main = "// holds: uses nothing\nint main(void) { return 0; }\n";
    let loud = "#include <stdio.h>\n__attribute__((constructor)) static void loud(void) { puts(\"x\"); }\nint other(void) { return 1; }\n";
    let at_the_end = "#include <stdio.h>\n__attribute__((destructor)) static void loud(void) { puts(\"x\"); }\n";
    let for_a_build = format!("#ifdef NDEBUG\n{loud}#endif\nint more(void) {{ return 2; }}\n");
    let stories: [(&[(&str, &str)], &str); 8] = [
        (&[("src/main.c", main), ("src/other.c", loud)], "broken"),
        (&[("src/main.c", main), ("src/other.c", at_the_end)], "broken"),
        // It never comes back, and what stands at the end runs anyway
        (&[("src/main.c", "#include <stdlib.h>\n// holds: uses exit\nint main(void) { exit(0); }\n"), ("src/other.c", at_the_end)], "open"),
        (&[("src/main.c", "#include <stdlib.h>\nstatic void stop(void) { exit(0); }\n// holds: uses exit\nint main(void) { stop(); for (;;) ; }\n"), ("src/other.c", at_the_end)], "open"),
        (&[("src/main.c", "#include <stdlib.h>\n// holds: uses exit\nint main(void) { exit(0); }\n"), ("src/other.c", "int other(void) { return 1; }\n")], "kept"),
        // Another program
        (&[("src/main.c", main), ("src/other.c", &format!("{loud}int main(void) {{ return 1; }}\n"))], "kept"),
        // Only the other build has it
        (&[("src/main.c", "#ifdef NDEBUG\nint main(void) { return 0; }\n#else\n// holds: uses nothing\nint main(void) { return 0; }\n#endif\n"), ("src/other.c", &for_a_build)], "kept"),
        (&[("src/main.c", main), ("src/other.c", &for_a_build)], "broken"),
    ];
    for (files, right) in stories {
        let (_, all) = check_proj("main", files);
        let one = all.iter().find(|one| one.function.starts_with("main") && *one.file == *"src/main.c" && one.promise().is_some()).unwrap();
        assert_eq!(one.promise(), Some(right), "{files:?}: {all:?}");
    }
}

/// Is that comment about what a macro makes, or about what stands behind it?
#[test]
fn a_macro_in_front_of_another_one() {
    let head = "#define MAKE_FOO int foo(int x) { return x; }\n// holds: gives 0..=1\nMAKE_FOO\n";
    for rest in ["int bar(int x);\nint bar(int x) { return x & 1; }\n", "int bar(int x) { return x & 1; }\n"] {
        let (look, all) = check_one("macro", &format!("{head}{rest}"));
        assert!(look.troubles.iter().any(|one| one.line == 2 && one.what.contains("may be about `bar` or about `foo`")), "{:?}", look.troubles);
        assert!(all.iter().flat_map(|one| &one.types).all(|one| matches!(one.verdict, Verdict::Unsure(_))), "{all:?}");
    }
}

/// A file with a function that others may replace: nobody takes the library's in its place.
#[test]
fn names_of_the_library() {
    let uses = "int labs(int);\n// holds: gives 3..=3\nint use(void) { return labs(-3); }\n";
    let stories = [
        ("int labs(int x) { return 7; }\n", "mistake"),
        ("__attribute__((weak)) int labs(int x) { return 3; }\n", "unsure"),
        ("static int three(int x) { return 3; }\nint labs(int) __attribute__((alias(\"three\")));\n", "ok"),
        ("static int three(int x) { return 3; }\nint labs(int) __attribute__((weak, alias(\"three\")));\n", "unsure"),
    ];
    for (other, right) in stories {
        let (_, all) = check_proj("names", &[("src/a.c", uses), ("src/b.c", other)]);
        let said = &by_name(&all, "use").types[0].verdict;
        assert!(matches!((said, right), (Verdict::Ok, "ok") | (Verdict::Mistake(_), "mistake") | (Verdict::Unsure(_), "unsure")), "{other}{said:?}");
    }
}

/// A test program has a `packs` of its own, and all others get it from somebody else's library.
#[test]
fn a_function_of_somebody_else() {
    let tmp = TempDir::new("somebody_else");
    tmp.write("away/packs.h", "int packs(void);\n");
    tmp.write("p/Makefile", "CFLAGS = -I../away\nall:\n\tcc *.c\n");
    tmp.write("p/main.c", "int pack(void);\nint main(void) { return pack(); }\n");
    let said = |head: &str, name: &str| {
        tmp.write("p/net.c", &format!("{head}\n// holds: uses nothing\nint pack(void) {{ return packs(); }}\n"));
        let look = C.open(&tmp.0.join("p"), &tmp.0.join(".kept")).look(&[], &[]);
        assert!(look.troubles.iter().all(|one| one.is_note), "{:?}", look.troubles);
        by_name(&answers(&look), name).promise().unwrap()
    };
    let (theirs, own) = ("#include <packs.h>", "int packs(void);");
    assert_eq!((said(theirs, "pack"), said(own, "pack")), ("open", "open"));
    tmp.write("p/test_net.c", "#include <packs.h>\nint pack(void);\nint packs(void) { return 1; }\n// holds: uses nothing\nint by_own(void) { return packs(); }\n// holds: uses nothing\nint checks(void) { return pack(); }\nint main(void) { return checks() + by_own(); }\n");
    // In the test program, `checks` only gets to the one of the test, so `kept` would be right as well. But `pack` gets read once, and not once for each program
    assert_eq!((said(theirs, "pack"), said(theirs, "by_own"), said(theirs, "checks")), ("open", "kept", "open"));
    // If the project says itself that there's one, it's this one
    assert_eq!((said(own, "pack"), said(own, "checks")), ("kept", "kept"));
}

/// What's only for the processor of this machine goes to no compiler that writes code for another one.
#[test]
fn for_another_processor() {
    for target in ["aarch64-linux-gnu", "riscv64-linux-gnu", "x86_64-w64-mingw32"] {
        let tmp = TempDir::new("processor");
        tmp.write("a.c", "// holds: gives 1..=2\nint f(int a) { return a > 3 ? 1 : 2; }\n");
        tmp.write("compile_commands.json", &format!("[{{\"directory\": {:?}, \"file\": \"a.c\", \"command\": \"gcc --target={target} -c a.c\"}}]", tmp.0));
        let look = C.open(&tmp.0, &tmp.0.join(".kept")).look(&[], &[]);
        assert!(look.troubles.is_empty(), "{target}: {:?}", look.troubles);
        assert!(matches!(by_name(&answers(&look), "f").types[0].verdict, Verdict::Ok), "{target}");
    }
}

/// Nobody gets to see what's said about a file outside of the project. So it's said about the one that takes it in.
#[test]
fn an_error_in_a_header_from_elsewhere() {
    let tmp = TempDir::new("error_elsewhere");
    tmp.write("away/packs.h", "\nstatic int packs(void) { return never_said; }\n");
    tmp.write("p/Makefile", "CFLAGS = -I../away\nall:\n\tcc *.c\n");
    tmp.write("p/a.c", "#include <packs.h>\n// holds: uses nothing\nint a(void) { return packs(); }\n");
    let look = C.open(&tmp.0.join("p"), &tmp.0.join(".kept")).look(&[], &[]);
    let said: Vec<(&str, u32, bool)> = look.troubles.iter().filter(|one| !one.is_note).map(|one| (&*one.file, one.line, one.what.contains("packs.h:2: use of undeclared identifier 'never_said'"))).collect();
    assert_eq!(said, [("a.c", 0, true)], "{:?}", look.troubles);
}

/// What the project's build compiles belongs to it, wherever it lies, and the headers right beside that as well. Nothing else does.
#[test]
fn a_file_that_lies_somewhere_else() {
    let tmp = TempDir::new("elsewhere");
    tmp.write("shared/s.h", "// holds: uses nothing\nstatic inline int inl(const char *a) { return puts(a); }\n");
    let shared = tmp.write("shared/s.c", "#include <stdio.h>\n#include \"s.h\"\n// holds: uses nothing\nint shared(int x) { return x + 1; }\n// holds: uses nothing\nint loud(void) { return puts(\"a\"); }\n");
    tmp.write("shared/alone.c", "// holds: nonsense here\nint alone(void) { return 1; }\n");
    tmp.write("include/far.h", "#include <stdio.h>\n// holds: uses nothing\nstatic inline int far_away(void) { return puts(\"a\"); }\n");
    tmp.write("p/main.c", "#include \"../include/far.h\"\nint shared(int);\n// holds: uses nothing\nint own(int x) { return shared(x); }\nint main(void) { return own(1) + far_away(); }\n");
    let asks = |files: &[&str]| {
        let one = |file: &&str| format!("{{\"directory\": {:?}, \"file\": {file:?}, \"command\": \"cc -c {file}\"}}", tmp.0.join("p"));
        tmp.write("p/compile_commands.json", &format!("[{}]", files.iter().map(one).collect::<Vec<_>>().join(", ")));
    };
    let mut project = C.open(&tmp.0.join("p"), &tmp.0.join(".kept"));
    let mut look = |changed: &[PathBuf]| {
        let look = project.look(&[], changed);
        let said = |one: &Answer| format!("{} {} {}", one.file, one.function, one.promise().unwrap_or("-"));
        let troubles = look.troubles.iter().map(|one| format!("{}:{}", one.file, one.line));
        let mut all: Vec<String> = answers(&look).iter().map(said).chain(troubles).collect();
        all.sort();
        all
    };
    asks(&["main.c", "../shared/s.c"]);
    let whole = ["../shared/s.c loud broken", "../shared/s.c shared kept", "../shared/s.h inl broken", "main.c main -", "main.c own kept"];
    assert_eq!(look(&[]), whole);
    // It was there from the start, and only now somebody compiles it
    asks(&["main.c"]);
    assert_eq!(look(&[tmp.0.join("p/compile_commands.json")]), ["main.c main -", "main.c own open"]);
    asks(&["main.c", "../shared/s.c"]);
    assert_eq!(look(&[tmp.0.join("p/compile_commands.json")]), whole);
    tmp.write("shared/s.c", "int shared(int x) { return x + 1; }\nint loud(void) { return 1 +; }\n");
    // As with any other file that doesn't compile
    assert_eq!(look(&[shared]), ["../shared/s.c loud -", "../shared/s.c shared -", "../shared/s.c:2", "main.c main -", "main.c own open"]);
}

/// The same if only a `Makefile`, a `CMakeLists.txt` or a `meson.build` names it.
#[test]
fn a_build_file_names_something_elsewhere() {
    for (at, (name, text, right)) in [
        ("Makefile", "main: main.c\n\tcc -o main main.c ../shared/s.c # ../shared/more.c\n", &["../shared/s.c", "main.c"][..]),
        ("Makefile", "SRC = main.c $(wildcard ../shared/*.c) $(TOP)/gone.c ../shared/gone.c\nmain: $(SRC)\n\tcc -o main $(SRC)\n", &["../shared/more.c", "../shared/s.c", "main.c"]),
        ("CMakeLists.txt", "project(a C)\nadd_executable(main main.c \"${CMAKE_CURRENT_SOURCE_DIR}/../shared/s.c\")\n", &["../shared/s.c", "main.c"]),
        ("meson.build", "project('a', 'c')\nexecutable('main', ['main.c', '../shared/s.c'])\n", &["../shared/s.c", "main.c"]),
        ("Makefile", "main: main.c\n\tcc -o main main.c\n", &["main.c"]),
    ].into_iter().enumerate() {
        let tmp = TempDir::new(&format!("named_elsewhere{at}"));
        tmp.write("shared/s.c", "int shared(int x) { return x + 1; }\n");
        tmp.write("shared/more.c", "int more(int x) { return x + 2; }\n");
        tmp.write("p/main.c", "int shared(int);\nint main(void) { return shared(1); }\n");
        tmp.write(&format!("p/{name}"), text);
        let look = C.open(&tmp.0.join("p"), &tmp.0.join(".kept")).look(&[], &[]);
        let mut files: Vec<String> = answers(&look).iter().map(|one| one.file.to_string()).collect();
        files.dedup();
        assert_eq!(files, right, "{text}");
    }
}

/// A project can have a `change_text` of its own. So whatever `library.c` shows to others is named like something of the C library, or like nobody's.
#[test]
fn names_in_our_library() {
    let tmp = TempDir::new("our_library");
    let unit = system::bodies(&tmp.0).find("strlen").unwrap();
    let odd: Vec<&Text> = names::defined(&unit).filter(|one| declared::letters(one).is_none() && !one.starts_with("__holds_")).collect();
    assert!(odd.is_empty() && names::defined(&unit).count() > 80, "{odd:?}");
}

/// Without a `compile_commands.json`, the texts of the build files say what counts, and sometimes that's more than one thing.
#[test]
fn what_the_build_files_make() {
    let code = |otherwise: u32| format!("#ifndef VAL\n#define VAL {otherwise}\n#endif\n// holds: gives 0..=5\nint f(void) {{ return VAL; }}\n");
    let commands = r#"[{"directory": "..", "file": "a.c", "arguments": ["cc", "-DVAL=7", "-c", "a.c"]}]"#;
    let with = |words: &str| serde_json::json!([{"directory": ".", "file": "a.c", "command": format!("cc {words} -c a.c")}]).to_string();
    let asks = |what: &str| format!("#if {what}\n#define VAL 9\n#endif\n{}", code(2));
    let (says_pic, unknown, harmless) = (with("-O2 -fno-PIC"), with("-DVAL=1 -fsanitize=address"), with("-O2 -Wp,-Wall -ffile-compilation-dir=. -fdebug-compilation-dir . -R lib --output a.o -DVAL=3 libz.so.1 b.pico"));
    // The files, what's right for each build, and what else is said
    let stories: [(&str, &str, String, &[&str], &str); 40] = [
        // Backticks are for the shell, as `$(shell ...)` is for make
        ("Makefile", "CFLAGS = -O2 -Wall `pkg-config --cflags zlib` -DVAL=3\nall:\n\tcc $(CFLAGS) -c a.c\n", code(99), &["ok"], ""),
        ("Makefile", "CFLAGS = -DVAL=`cat val`\n", code(3), &["ok"], "nobody runs this here"),
        // That's the next word's folder, or nothing at all
        ("Makefile", "ifdef EXTRA\nEXTRA_INC = extra\nendif\nCFLAGS = -O2 -DVAL=3 -I$(EXTRA_INC)\nall:\n\tcc $(CFLAGS) -c a.c\n", code(99), &["ok"], ""),
        ("Makefile", "NOTHING =\nCFLAGS = -I$(NOTHING) -DVAL=3\n", code(99), &["mistake"], ""),
        ("Makefile", "CC = gcc -DVAL=3\nall:\n\t@$(CC) $(CFLAGS) -c a.c\n", code(99), &["ok"], ""),
        // Whoever else gets called there doesn't count, and `--config` only says something to the compiler
        ("Makefile", "CFLAGS = -DVAL=3\nall:\n\t@echo cc --config=a.cfg a.c; tool --config=a.cfg a.c && cc $(CFLAGS) -c a.c\n", code(99), &["ok"], ""),
        ("Makefile", "CFLAGS = -DVAL=3\nall:\n\tmkdir -p b && $(Q)gcc $(CFLAGS) --config=a.cfg -c a.c\n", code(99), &["unsure"], ""),
        ("Makefile", "CFLAGS = -DVAL=3\nifdef A\nCFLAGS += --config=a.cfg\nendif\n", code(99), &["ok", "unsure (with NDEBUG)"], ""),
        // The words behind `CACHE` are for people
        ("CMakeLists.txt", "set(CMAKE_C_FLAGS \"-O2 -DVAL=3\" CACHE STRING \"C flags - custom -DVAL=9 build\")\n", code(99), &["ok"], ""),
        ("CMakeLists.txt", "set(CMAKE_C_FLAGS \"${CMAKE_C_FLAGS} -DVAL=3\" PARENT_SCOPE)\n", code(99), &["ok"], ""),
        ("CMakeLists.txt", "string(APPEND CMAKE_C_FLAGS \" -DVAL=10\")\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("CMakeLists.txt", "set_target_properties(a PROPERTIES FOLDER x COMPILE_FLAGS \"-DVAL=10\")\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("CMakeLists.txt", "if(A)\nadd_compile_options(--config=a.cfg)\nendif()\n", code(2), &["ok", "unsure (with NDEBUG)"], ""),
        ("meson.build", "add_project_arguments('--config=a.cfg', language: 'c')\n", code(2), &["unsure"], ""),
        ("meson.build", "custom_target('x', command: ['python3', '-m', 'x', '-f', '@INPUT@', '@0@.c'])\n", code(2), &["ok"], ""),
        // What only the linker swaps is a limit that we name
        ("Makefile", "LDFLAGS = -lm \\\n  -Wl,--wrap=read\n", code(3), &["ok"], "with `--wrap`, the linker puts other functions in the place of some"),
        ("CMakeLists.txt", "target_link_options(x PRIVATE \"LINKER:--defsym=a=b\")\n", code(3), &["ok"], "with `--defsym`, the linker puts other functions in the place of some"),
        ("Makefile", "# LDFLAGS = -Wl,--wrap=read\ndoc:\n\tpandoc --wrap=none a.md\n", code(3), &["ok"], ""),
        // These say something in a macro, and then it's another program
        ("compile_commands.json", &says_pic, asks("!__PIC__"), &["mistake"], ""),
        ("compile_commands.json", &says_pic, asks("!__OPTIMIZE__"), &["ok"], ""),
        ("Makefile", "CFLAGS = -Os\n", asks("__OPTIMIZE_SIZE__"), &["mistake"], ""),
        // gcc and clang say that with different words
        ("compile_commands.json", &unknown, format!("#ifdef __SANITIZE_ADDRESS__\n#endif\n{}", code(99)), &["unsure"], ""),
        ("compile_commands.json", &unknown, code(99), &["ok"], ""),
        ("compile_commands.json", &harmless, code(99), &["ok"], ""),
        ("Makefile", "ifdef A\nCFLAGS += -DVAL=10\nelse\nCFLAGS += -DVAL=2\nendif\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("Makefile", "endif\nifdef A\nCFLAGS += -DVAL=1\nendif\n", code(99), &["mistake", "ok (with NDEBUG -DVAL=1)"], ""),
        ("Makefile", "CFLAGS = -DVAL=3 -DNOWHERE\nx: CFLAGS += -DNOWHERE_ELSE\n", code(99), &["ok"], ""),
        // For one file alone: nobody ever compiles it without that
        ("Makefile", "a.o: CFLAGS += -DVAL=3\n%.o: %.c\n\t$(CC) $(CFLAGS) -c -o $@ $<\n", code(99), &["ok"], ""),
        ("Makefile", "b.o: CFLAGS += -DVAL=3\n%.o: %.c\n\t$(CC) $(CFLAGS) -c -o $@ $<\n", code(99), &["mistake", "ok (with NDEBUG -DVAL=3)"], ""),
        ("Makefile", "%.o: %.c\n\t$(CC) $(CFLAGS) -DVAL=3 -c -o $@ $<\n", code(99), &["ok"], ""),
        ("CMakeLists.txt", "add_library(x a.c)\nset_source_files_properties(a.c PROPERTIES COMPILE_FLAGS -DVAL=3)\n", code(99), &["ok"], ""),
        ("meson.build", "project('x', 'c')\nadd_project_arguments('-DVAL=3', language: 'c')\nexecutable('x', 'a.c')\n", code(99), &["ok"], ""),
        ("Makefile", "CFLAGS = -DVAL=$(shell cat val)\n", code(3), &["ok"], "nobody runs this here"),
        ("Makefile", "x: CFLAGS += -DVAL=(\n", code(3), &["ok"], "which may count as well, this doesn't compile"),
        ("CMakeLists.txt", "if(A)\nadd_compile_definitions(VAL=10)\nelse()\nadd_compile_definitions(VAL=2)\nendif()\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("CMakeLists.txt", "endif()\nif(A)\nadd_definitions(-DVAL=10)\nendif()\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("CMakeLists.txt", "add_definitions(-DVAL=10)\n", code(2), &["mistake"], ""),
        ("meson.build", "if a\n  add_project_arguments('-DVAL=10')\nelse\n  add_project_arguments('-DVAL=2')\nendif\n", code(2), &["ok", "mistake (with NDEBUG -DVAL=10)"], ""),
        ("build/compile_commands.json", commands, code(2), &["mistake"], ""),
        ("_build/compile_commands.json", commands, code(2), &["mistake"], ""),
    ];
    for (name, text, code, right, says) in stories {
        let (look, all) = check_proj("made", &[(name, text), ("a.c", &code)]);
        let verdict = |one: &Verdict| match one {
            Verdict::Ok => "ok",
            Verdict::Mistake(_) => "mistake",
            _ => "unsure",
        };
        let got: Vec<String> = by_name(&all, "f").types.iter().map(|one| verdict(&one.verdict).to_string() + one.what.strip_prefix("gives 0..=5").unwrap()).collect();
        assert_eq!(got, right, "{text}");
        assert_eq!(look.troubles.iter().map(|one| &*one.what).filter(|one| !one.contains(says) || says.is_empty()).collect::<Vec<_>>(), Vec::<&str>::new(), "{text}");
        assert_eq!(look.troubles.is_empty(), says.is_empty(), "{text}");
    }
    let tmp = TempDir::new("made");
    let (make, code) = (tmp.write("Makefile", ""), tmp.write("a.c", "// holds: gives 0..=1\nint f(void) { return 1; }\n"));
    assert_eq!([&code, &make, &tmp.write("sub/b.c", "")].map(|one| C.project_of(one)), [Some(tmp.0.clone()), Some(tmp.0.clone()), None]);
    let mut project = C.open(&tmp.0, &tmp.0.join(".kept"));
    assert_eq!(answers(&project.look(&[], &[])).len(), 1);
    // It's no project any more, and so there's nothing to say about it
    std::fs::remove_file(&make).unwrap();
    assert_eq!(project.look(&[], &[make]).troubles.len(), 0);
}

/// Changed programs: removing files, changing included `.c` helpers, dropping headers, and changing compiler flags.
#[test]
fn changed_programs_stay_true() {
    let tmp = TempDir::new("changed");
    let a = tmp.write("src/a.c", "#include \"part.c\"\n#include \"h.h\"\n// holds: gives 0..=7\nint main_a(int x) { return from_part(x) & 7; }\n");
    let b = tmp.write("src/b.c", "#include \"only_b.h\"\n// holds: gives 0..=1\nint only_b(int x) { return in_b(x); }\n");
    tmp.write("include/only_b.h", "// holds: gives 0..=1\nstatic inline int in_b(int x) { return x & 1; }\n");
    let part = tmp.write("include/part.c", "#define LIM 5\n// holds: gives 0..=LIM\nstatic int from_part(int x) { return x & 7; }\n");
    tmp.write("include/h.h", "// holds: gives 0..=1\nstatic inline int in_h(int x) { return x & 1; }\n");
    let mut proj = C.open(&tmp.0, &tmp.0.join(".kept"));

    let look = proj.look(&[], &[]);
    assert!(look.troubles.is_empty(), "{:?}", look.troubles);
    let ans = answers(&look);
    assert!(matches!(by_file_name(&ans, "include/part.c", "from_part").types[0].verdict, Verdict::Mistake(_)));
    assert_eq!(by_file_name(&ans, "src/b.c", "only_b").types[0].verdict, Verdict::Ok);
    assert_eq!(by_file_name(&ans, "include/h.h", "in_h").types[0].verdict, Verdict::Ok);

    // 1. Edit an included `.c` helper without passing it in `changed`: refresh() must notice.
    tmp.write("include/part.c", "#define LIM 7\n// holds: gives 0..=LIM\nstatic int from_part(int x) { return x & 7; }\n");
    let ans = answers(&proj.look(&[], &[]));
    assert_eq!(by_file_name(&ans, "include/part.c", "from_part").types[0].verdict, Verdict::Ok);

    // 2. Delete `src/b.c`: its function and its sole header must vanish (`built.retain` + `texts.retain`), and the orphaned header gets a note.
    std::fs::remove_file(&b).unwrap();
    let look = proj.look(&[], &[b]);
    assert!(look.troubles.iter().any(|one| one.is_note && &*one.file == "include/only_b.h"), "{:?}", look.troubles);
    let ans = answers(&look);
    assert!(!ans.iter().any(|one| one.file == "src/b.c" || one.file == "include/only_b.h"), "{ans:?}");

    // 3. Stop including `h.h` in `src/a.c`: `in_h` vanishes and `include/h.h` gets an uncompiled note.
    tmp.write("src/a.c", "#include \"part.c\"\n// holds: gives 0..=7\nint main_a(int x) { return from_part(x) & 7; }\n");
    let look = proj.look(&[], &[a, part]);
    assert!(look.troubles.iter().any(|one| one.is_note && &*one.file == "include/h.h"), "{:?}", look.troubles);
    let ans = answers(&look);
    assert!(!ans.iter().any(|one| one.file == "include/h.h"), "{ans:?}");

    // 4. Switch compiler flags via compile_commands.json (`-funsigned-char`): char widening flips from mistake to ok,
    //    and `src/a.c` (dropped from compile_commands.json) vanishes from answers and gets an uncompiled note.
    let c_path = tmp.write("src/c.c", "// holds: gives 0..=255\nint widen(char c) { return c; }\n");
    let cc = |flags: &[&str]| serde_json::json!([{"directory": ".", "file": "src/c.c", "arguments": flags}]).to_string();
    let cc_path = tmp.write("compile_commands.json", &cc(&["clang", "-c", "src/c.c"]));
    let look = proj.look(&[], &[c_path, cc_path.clone()]);
    assert!(look.troubles.iter().any(|one| one.is_note && &*one.file == "src/a.c"), "{:?}", look.troubles);
    let ans = answers(&look);
    assert!(!ans.iter().any(|one| one.file == "src/a.c"), "{ans:?}");
    assert!(matches!(by_file_name(&ans, "src/c.c", "widen").types[0].verdict, Verdict::Mistake(_)));
    tmp.write("compile_commands.json", &cc(&["clang", "-funsigned-char", "-c", "src/c.c"]));
    let ans = answers(&proj.look(&[], &[cc_path]));
    assert_eq!(by_file_name(&ans, "src/c.c", "widen").types[0].verdict, Verdict::Ok);
}

/// `fopencookie` makes a stream out of functions. If nobody in the project does that, the answer stays and says what it takes for granted.
#[test]
fn whoever_opened_a_stream() {
    let code = |more: &str| format!(r#"
#define _GNU_SOURCE
#include <stdio.h>
int x;
static FILE *mine, *other;
FILE *for_all;
struct pack {{ FILE *f; }};
// holds: gives 0..=0
int end(FILE *s) {{ x = 0; fclose(s); return x; }}
// holds: uses open
void every_one(void) {{ fflush(NULL); }}
void begin(void) {{ mine = fopen("x", "w"); }}
// holds: uses open
void to_mine(void) {{ fputs("x", mine); }}
void take(FILE *s) {{ other = s; }}
// holds: uses open
void to_other(void) {{ fputs("x", other); }}
// holds: uses open
void to_all(void) {{ fputs("x", for_all); }}
// holds: uses open
void to_pack(struct pack *p) {{ fputs("x", p->f); }}
// holds: uses prints
void to_standard(void) {{ fputs("x", stdout); printf("x"); }}
static void helper(FILE *to) {{ fputs("x", to); }}
// holds: uses files
void own(void) {{ FILE *f = fopen("x", "w"); if (f) helper(f), fclose(f); }}
// holds: uses open
int flags(FILE *s) {{ return feof(s); }}
{more}
"#);
    let said = |all: &[Answer]| -> Vec<(String, String)> {
        all.iter().filter(|one| one.promise().is_some() || !one.types.is_empty()).map(|one| (one.function.to_string(), one.assumes.join(", "))).collect()
    };
    let (look, all) = check_one("streams", &code(""));
    let right = [("end", "`s`"), ("every_one", "a stream"), ("to_mine", ""), ("to_other", "`other`"), ("to_all", "`for_all`"), ("to_pack", "the stream"), ("to_standard", ""), ("own", ""), ("flags", "")];
    let right = right.map(|(name, what)| (name.to_string(), if what.is_empty() { String::new() } else { format!("whoever opened {what} did it with C's own functions") }));
    assert_eq!(said(&all), right);
    assert!(look.troubles.is_empty() && all.iter().all(|one| one.open.is_none()), "{all:?}");
    // `fflush(0)` writes out all that are open, also if the 0 comes in over a variable. And if somebody puts another one where `stdout` was, that counts for all that print
    let of = |more: &str| -> Vec<(String, String)> { said(&check_one("streams_more", &code(more)).1).into_iter().skip(9).collect() };
    let uses = "\n// holds: uses open\n";
    let nulls = [
        "void f(int c) { FILE *f = c ? fopen(\"x\", \"w\") : 0; fflush(f); if (f) fclose(f); }", "void f(void) { FILE *f = fopen(\"x\", \"w\"); fflush(f); }", "void f(int c) { FILE *f = 0; if (c) f = stdout; fflush(f); }",
        "static FILE *late; void set(void) { late = fopen(\"x\", \"w\"); }\n// holds: uses open\nvoid f(void) { fflush(late); }", "static void out(FILE *f) { fflush(f); }\n// holds: uses open\nvoid f(void) { out(0); }",
        // Asked too late, for something else, for the one before, on the wrong side, only sometimes, and not in each round
        "void f(void) { FILE *f = fopen(\"x\", \"w\"); fflush(f); if (f) fclose(f); }", "void f(const char *path) { if (!path) return; FILE *f = fopen(path, \"w\"); fflush(f); }",
        "void f(long n) { if (n == 0) return; FILE *f = fopen(\"x\", \"w\"); fflush(f); }", "void f(void) { FILE *f = fopen(\"x\", \"w\"); if (!f) return; fclose(f); f = fopen(\"y\", \"w\"); fflush(f); }",
        "void f(void) { FILE *f = fopen(\"x\", \"w\"); if (f) return; fflush(f); }", "void f(int c) { FILE *f = fopen(\"x\", \"w\"); if (c && !f) return; fflush(f); }",
        "void f(int n) { FILE *f = fopen(\"x\", \"w\"); if (!f) return; while (n--) { fflush(f); f = fopen(\"y\", \"w\"); } }", "void f(void) { FILE *f = popen(\"x\", \"w\"); fflush(f); }",
        "static void out(FILE *f) { fflush(f); }\n// holds: uses open\nvoid f(const char *path) { if (!path) return; out(fopen(path, \"w\")); }",
    ];
    for one in nulls {
        assert!(of(&format!("{uses}{one}")).iter().any(|one| one.0 == "f" && one.1.contains("whoever opened a stream did")), "{one}");
    }
    let fine = [
        "void f(void) { FILE *f = fopen(\"x\", \"w\"); if (!f) return; fflush(f); }", "void f(void) { fflush(stdout); printf(\"x\"); }", "void f(int c) { FILE *f = fopen(\"x\", \"w\"); if (f && c) fflush(f); }",
        "void f(int c) { FILE *f; if ((f = fopen(\"x\", \"w\")) == NULL || c) return; fputs(\"x\", f); if (c > 3) fputs(\"y\", f); fflush(f); }", "void f(void) { FILE *f; while (!(f = fopen(\"x\", \"w\"))); fflush(f); }",
        "void f(int c) { FILE *f = stdout; if (c) { f = popen(\"x\", \"w\"); if (!f) return; } fflush(f); }", "void f(int c) { FILE *f = c ? fopen(\"x\", \"w\") : stdout; if (!f) return; fflush(f); }",
        "static void out(FILE *f) { fflush(f); }\n// holds: uses open\nvoid f(void) { FILE *f = fopen(\"x\", \"w\"); if (f) out(f); }",
    ];
    for one in fine {
        assert!(of(&format!("{uses}{one}")).iter().any(|one| one.0 == "f" && one.1.is_empty()), "{one}");
    }
    for exchange in ["void set(FILE *f) { stdin = f; }", "FILE **all[] = {&stdout};", "void set(FILE **f) { *f = fopen(\"x\", \"w\"); }\nvoid all(void) { set(&stderr); }"] {
        for one in ["printf(\"x\");", "fflush(stdout);", "getchar();", "perror(0);", "fgetc(stdin);", "FILE *f = stdout; fputs(\"x\", f);"] {
            assert!(of(&format!("{exchange}{uses}void f(void) {{ {one} }}")).iter().any(|one| one.0 == "f" && one.1.contains("the standard streams")), "{exchange} {one}");
        }
        assert!(of(&format!("{exchange}{uses}int f(const char *s) {{ return s[0]; }}")).iter().any(|one| one.0 == "f" && one.1.is_empty()), "{exchange}");
    }
    let line = "#include <stdio.h>\n// holds: uses prints\nvoid f(void) { printf(\"x\"); }\n";
    for (at, (broken, right)) in [("void set(FILE *f) { stdout = f; }", true), ("void say(void) { fprintf(stdout, \"x\"); }", false)].into_iter().enumerate() {
        let tmp = TempDir::new(&format!("streams_broken{at}"));
        let files = [tmp.write("a.c", line), tmp.write("b.c", &format!("#include <stdio.h>\n{broken}\nint broken( {{\n"))];
        let commands: Vec<String> = files.iter().map(|one| format!(r#"{{"directory": {:?}, "file": {one:?}, "arguments": ["clang", "-c", {one:?}]}}"#, tmp.0)).collect();
        tmp.write("compile_commands.json", &format!("[{}]", commands.join(",")));
        let look = C.open(&tmp.0, &tmp.0.join(".kept")).look(&files, &[]);
        assert!(answers(&look).iter().any(|one| one.function == *"f" && one.assumes.join("").contains("the standard streams") == right), "{broken}");
    }
    let (_, all) = check_one("cookies", &code("static ssize_t hook(void *c, const char *b, size_t n) { x = 1; return n; }\nFILE *make(void) { return fopencookie(0, \"w\", (cookie_io_functions_t){.write = hook}); }"));
    assert!(said(&all).iter().all(|one| one.1.is_empty()), "{all:?}");
    let open: Vec<String> = all.iter().filter(|one| one.open.is_some()).map(|one| one.function.to_string()).collect();
    // `make` as well: the library calls what it gets there whenever somebody uses the stream, and with what it likes
    assert_eq!(open, ["end", "every_one", "to_mine", "to_other", "to_all", "to_pack", "to_standard", "helper", "own", "make"]);
}

/// Since version 19, clang passes over `-m3dnow`, and only warns about it. Then the code here isn't what gcc makes of it.
#[test]
fn a_word_that_clang_passes_over() {
    let text = "#ifdef __3dNOW__\nenum { HAS_IT = 1 };\n#else\nenum { HAS_IT = 0 };\n#endif\n// holds: gives 1\n// holds: uses nothing\nint f(void) { return HAS_IT; }\n// holds: gives 0\nint g(void) { return HAS_IT; }\n";
    let said = |flag: &str| {
        let commands = format!(r#"[{{"directory": ".", "file": "src/a.c", "arguments": ["gcc", "{flag}", "-c", "src/a.c"]}}]"#);
        let all = check_proj("passes_over", &[("src/a.c", text), ("compile_commands.json", &commands)]).1;
        let word = |one: &Answer| match one.types[0].verdict { Verdict::Ok => "ok", Verdict::Unsure(_) => "unsure", Verdict::Mistake(_) => "mistake" };
        (by_name(&all, "f").promise().unwrap(), word(by_name(&all, "f")), word(by_name(&all, "g")))
    };
    let (version, unknown) = (clang::find().unwrap().version, ("open", "unsure", "unsure"));
    assert_eq!(said("-m3dnow"), if version < 19 { ("kept", "ok", "mistake") } else { unknown });
    // The later ones warn about this word, too, but do what it says. Those before 18 don't say what it's about to break
    assert_eq!((said("-msse2"), said("-Ofast")), (("kept", "mistake", "ok"), if version < 18 { unknown } else { ("kept", "mistake", "ok") }));
    assert_eq!(build::passed_over("x.c:1:2: warning: no\nclang: warning: overriding '-ffp-model=fast' option with '-ffp-contract=off' [-Woverriding-option]\nclang: warning: the clang compiler does not support '-m3dnow'\n"), Some("the clang compiler does not support '-m3dnow'"));
}
