//! What there is to compile, and how. Cargo knows that, so it runs once, in a folder of ours, and a script in the place of the compiler writes down what
//! it gets called with. After that, nobody needs cargo until something changes that it cares about.

use super::build::{sources_in, stamp};
use rustc_hash::FxHashSet;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::File;
use std::ops::Deref;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// One crate, and what cargo tells the compiler about it.
#[derive(Clone, Default, Debug)]
pub struct Call {
    pub name: String,
    /// Its name with cargo's mark behind it, such as `serde-0123456789abcdef`.
    pub stem: String,
    /// The compiler that cargo wants for it.
    pub rustc: PathBuf,
    pub source: PathBuf,
    /// Where the compiler runs.
    pub folder: PathBuf,
    pub package: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// It lies in somebody's folder, and not in a package that cargo has fetched.
    pub is_ours: bool,
    /// It's in the workspace, and not only needed by something that is.
    pub is_member: bool,
    /// Cargo runs it itself: a build script, a macro, or what one of these needs.
    pub is_linked: bool,
    /// The stems of the crates that it uses, and whether somebody uses it.
    pub uses: Vec<String>,
    pub is_used: bool,
}

impl Call {
    /// Does it write code for others, as a program of its own?
    pub fn is_macro(&self) -> bool {
        self.args.windows(2).any(|two| two == ["--crate-type", "proc-macro"])
    }
}

#[derive(Clone, Default)]
pub struct Plan {
    /// Files are named from here.
    pub base: PathBuf,
    pub rustc: PathBuf,
    pub sysroot: PathBuf,
    pub libdir: PathBuf,
    /// Each one behind those that it uses.
    pub calls: Vec<Call>,
    /// Libraries in C that belong to it.
    pub foreign: Vec<PathBuf>,
    /// What has to stay the same for this plan to stay right. See `mark`.
    pub marks: Vec<(String, u64)>,
    /// A script doesn't say what it depends on, so cargo has to look each time.
    pub always: bool,
    /// With `examples`, `tests` and `benches`.
    pub has_extra: bool,
    /// A crash ends the program at once in the release build, and it doesn't in a debug build.
    pub only_debug_unwinds: bool,
    /// The stems of macros that may write something else for a debug build.
    pub debug_macros: Vec<String>,
    /// Why cargo hasn't come to its end.
    pub trouble: Option<String>,
    /// The stems of those that are only here for the others to use, see `Plan::on_top_of`.
    pub known: FxHashSet<String>,
}

const SCRIPT: &str = r#"#!/bin/sh
rustc="$1"; shift
unset RUSTC_BOOTSTRAP
crate=""; emit=""; mark=""; folder=""; src=""; prev=""
for a in "$@"; do
    case "$prev" in
        --crate-name) crate="$a" ;;
        -C) case "$a" in extra-filename=*) mark="${a#extra-filename=}" ;; esac ;;
        --out-dir) case "$a" in */out) folder="${a%/out}" ;; esac ;;
    esac
    case "$a" in
        --emit=*) emit="${a#--emit=}" ;;
        -*) ;;
        *.rs) src="$a" ;;
    esac
    prev="$a"
done
if [ "${crate:-___}" = "___" ] || [ -z "$emit" ] || [ -z "$src" ]; then
    exec "$rustc" "$@"
fi
# Since 1.100, all build scripts have the same name, and only the folder's says which one it is
[ -n "$mark" ] || [ -z "$folder" ] || mark="-${folder##*/}"
# Only what cargo runs itself (build scripts, macros, and what they need) has to be there. `holds` compiles all the others, and cargo takes our word for
# it. Nothing comes out, so it asks for all of them every time
case "$emit" in *link*) into="$HOLDS_PLAN" ;; *) into="$HOLDS_PLAN/now" ;; esac
{ printf '%s\0%s\0' "$rustc" "$PWD"; for a in "$@"; do printf '%s\0' "$a"; done; } > "$into/$crate$mark.call"
# A shell forgets the variables that it has no name for, such as `CARGO_BIN_EXE_with-dash`
cat "/proc/$$/environ" > "$into/$crate$mark.env"
[ "$into" = "$HOLDS_PLAN" ] || exit 0
exec "$rustc" "$@"
"#;

pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |all, &one| (all ^ one as u64).wrapping_mul(0x100000001b3))
}

/// Which project a folder is for.
pub const OF: &str = "of";

const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How long ago that was written.
fn age(one: &Path) -> Option<Duration> {
    std::fs::metadata(one).ok()?.modified().ok()?.elapsed().ok()
}

/// A folder for this project. Nobody else throws away what's left of projects that are gone, or that nobody has worked on for a month.
pub fn begin_in(kept: &Path, root: &Path) {
    let all = kept.parent().map(std::fs::read_dir).into_iter().flatten().flatten().flatten().map(|one| one.path());
    for one in all.filter(|one| one != kept && one.file_name().is_some_and(|name| name.as_bytes().starts_with(b"rust-"))) {
        let is_gone = std::fs::read(one.join(OF)).is_ok_and(|root| !root.is_empty() && !Path::new(OsStr::from_bytes(&root)).try_exists().unwrap_or(true));
        // Without a name in it, somebody may have begun it just now
        if is_gone || [&one, &one.join(OF), &one.join("ir")].into_iter().filter_map(|one| age(one)).all(|one| one > MONTH) {
            throw_away(&one);
        }
    }
    let _ = std::fs::create_dir_all(kept).and_then(|_| std::fs::write(kept.join(OF), root.as_os_str().as_bytes()));
}

/// Waits until nobody else works in this folder. Two at the same time would take away from each other what they've just written.
pub fn lock(kept: &Path) -> Option<File> {
    loop {
        let file = File::open(kept.join(OF)).ok()?;
        file.lock().ok()?;
        // It may have begun anew in the meantime
        if file.metadata().ok()?.ino() == std::fs::metadata(kept.join(OF)).ok()?.ino() {
            return Some(file);
        }
    }
}

/// The folder where everything goes that's of use the next time.
pub struct Kept<'l> {
    pub folder: PathBuf,
    pub lock: &'l Option<File>,
}

impl Deref for Kept<'_> {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.folder
    }
}

impl Kept<'_> {
    /// For whoever writes there. If somebody stops this program, that one still goes on for a while, and nobody else may begin before it's done.
    pub fn held(&self) -> Stdio {
        self.lock.as_ref().and_then(|one| one.try_clone().ok()).map_or_else(Stdio::null, Stdio::from)
    }
}

/// All of it at once, in case that somebody begins there just now.
fn throw_away(kept: &Path) {
    let away = kept.with_extension("gone");
    let _ = std::fs::rename(kept, &away);
    let _ = std::fs::remove_dir_all(&away);
}

/// Another toolchain or other flags get a folder of their own.
pub fn hash_of_env() -> u64 {
    let others = [
        "RUST_LOG", "RUST_BACKTRACE", "RUST_LIB_BACKTRACE", "RUST_TEST_", "RUST_RECURSION_COUNT", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_PKG_",
        "CARGO_MANIFEST_", "CARGO_BIN_", "CARGO_CRATE_NAME", "CARGO_PRIMARY_PACKAGE", "CARGO_MAKEFLAGS", "CARGO_TERM_", "CARGO_TARGET_DIR", "CARGO_TARGET_TMPDIR",
    ];
    let counts = |name: &str| ["RUST", "CARGO_"].iter().any(|one| name.starts_with(one)) && !others.iter().any(|one| name.starts_with(one)) || ["CC", "CFLAGS", "PATH"].contains(&name);
    let all: BTreeSet<String> = std::env::vars().filter(|one| counts(&one.0)).map(|(name, value)| format!("{name}={value}\n")).collect();
    hash(all.into_iter().collect::<String>().as_bytes())
}

/// Cargo or the compiler. The ones in the PATH may be rustup's, and those would first get whatever the project's `rust-toolchain.toml` asks for, such as
/// the sources of the library, and bring the whole toolchain up to date for it. Asking changes nothing on this machine.
pub fn tool(program: impl AsRef<OsStr>, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(folder).env("RUSTUP_AUTO_INSTALL", "0");
    command
}

/// `what`: a program that doesn't start.
fn missing(what: &str, why: std::io::Error) -> String {
    if why.kind() == std::io::ErrorKind::NotFound { format!("there's no `{what}` in the PATH: `holds` needs Rust 1.85 or later, see https://rustup.rs") } else { format!("{what}: {why}") }
}

/// The compiler, where it lies, and where its library is. `rustc` in the PATH may be the one of rustup, which takes its time to find the real one.
fn toolchain(folder: &Path, rustc: &Path, target: Option<&str>) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let mut command = tool(rustc, folder);
    let out = command.args(["--print", "sysroot", "--print", "target-libdir"]).args(target.iter().flat_map(|one| ["--target", one])).output().map_err(|why| missing("rustc", why))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let [sysroot, libdir] = text.lines().collect::<Vec<_>>()[..] else { return Err(format!("rustc doesn't work: {}", String::from_utf8_lossy(&out.stderr).trim())) };
    let rustc = if rustc.is_absolute() { rustc.into() } else { Path::new(sysroot).join("bin/rustc") };
    Ok((rustc, sysroot.into(), libdir.into()))
}

impl Plan {
    /// `changed`: these files aren't the same as before, whatever their times say.
    pub fn is_right(&self, changed: &[PathBuf]) -> bool {
        let is_watched = |one: &PathBuf| self.marks.iter().any(|(what, _)| what.strip_prefix('+').map_or(one.as_os_str() == &**what, |all| one.starts_with(all)));
        let is_source = |one: &PathBuf| one.extension().is_some_and(|one| one == "rs") && !is_watched(one);
        self.trouble.is_none() && !self.always && changed.iter().all(is_source) && self.marks.iter().all(|(what, old)| mark(what) == *old)
    }

    /// The same crates as in the other plan get compiled just as they are there: with what its build scripts have said and written. Then everything that has
    /// a name in there means the same here. `None`: some of them aren't the same, because a test wants another feature.
    pub fn on_top_of(&self, other: &Plan) -> Option<Plan> {
        let mut new = Plan { known: other.calls.iter().map(|one| one.stem.clone()).collect(), ..self.clone() };
        for one in &other.calls {
            let here = new.calls.iter_mut().find(|here| here.stem == one.stem && here.source == one.source)?;
            *here = Call { is_used: here.is_used, ..one.clone() };
        }
        // Whatever else is made from one of these files would be another one of the same name
        let is_twice = |one: &Call| !new.known.contains(&one.stem) && other.calls.iter().any(|known| known.source == one.source);
        (!new.calls.iter().any(is_twice)).then_some(new)
    }

    pub fn of(root: &Path, kept: &Kept, has_extra: bool, changed: &[PathBuf]) -> Result<Plan, String> {
        if root.is_file() {
            return of_file(root);
        }
        if let Some(old) = Plan::saved(root, kept).filter(|one| one.is_right(changed) && (one.has_extra || !has_extra)) {
            return Ok(old);
        }
        // Crates that have another version now, or another toolchain, have left something, too. So it all begins anew from time to time
        if age(&kept.join(OF)) > Some(MONTH) {
            throw_away(kept);
            begin_in(kept, root);
        }
        let new = of_project(root, kept, has_extra)?;
        if new.trouble.is_none() {
            let all = json!({
                "rustc": new.rustc, "sysroot": new.sysroot, "libdir": new.libdir, "marks": new.marks, "always": new.always, "has_extra": has_extra,
                "only_debug_unwinds": new.only_debug_unwinds, "debug_macros": new.debug_macros, "stems": new.calls.iter().map(|one| &one.stem).collect::<Vec<_>>(),
            });
            let _ = std::fs::write(kept.join("plan.json"), all.to_string());
        }
        Ok(new)
    }

    fn saved(root: &Path, kept: &Path) -> Option<Plan> {
        let all: Value = serde_json::from_slice(&std::fs::read(kept.join("plan.json")).ok()?).ok()?;
        let path = |what: &str| all[what].as_str().map(PathBuf::from);
        let is = |what: &str| all[what].as_bool();
        let texts = |what: &str| Some(all[what].as_array()?.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>());
        let stems = texts("stems")?;
        let calls: Vec<Call> = calls(kept, |one| stems.iter().any(|stem| stem == one));
        let marks = all["marks"].as_array()?.iter().map(|one| Some((one[0].as_str()?.to_string(), one[1].as_u64()?))).collect::<Option<Vec<_>>>()?;
        (calls.len() == stems.len()).then_some(())?;
        Some(Plan {
            base: root.into(), rustc: path("rustc")?, sysroot: path("sysroot")?, libdir: path("libdir")?, foreign: foreign(root, kept, &calls), calls, marks,
            always: is("always")?, has_extra: is("has_extra")?, only_debug_unwinds: is("only_debug_unwinds")?, debug_macros: texts("debug_macros")?, trouble: None, known: FxHashSet::default(),
        })
    }
}

fn of_file(file: &Path) -> Result<Plan, String> {
    let base = file.parent().unwrap_or(Path::new("/")).to_path_buf();
    let version = std::thread::spawn({
        let base = base.clone();
        move || version_of("rustc", &base)
    });
    let found = toolchain(&base, Path::new("rustc"), None);
    version.join().unwrap_or(Ok((0, 0)))?;
    let (rustc, sysroot, libdir) = found?;
    let stem: String = file.file_stem().unwrap_or_default().to_string_lossy().chars().map(|one| if one.is_ascii_alphanumeric() { one } else { '_' }).collect();
    let name = if stem.starts_with(|one: char| one.is_ascii_alphabetic()) { stem } else { format!("lone_{stem}") };
    let args = ["--crate-name", &name, "--edition=2021", "--crate-type=lib", &file.display().to_string()].map(String::from).to_vec();
    let call = Call { stem: name.clone(), name, source: file.into(), folder: base.clone(), package: base.clone(), args, is_ours: true, is_member: true, ..Call::default() };
    let toolchains = toolchain_files(&base);
    let marks = toolchains.chain([rustc.display().to_string(), format!("?{}", file.display())]).map(|one| (mark(&one), one)).map(|one| (one.1, one.0)).collect();
    Ok(Plan { base, rustc, sysroot, libdir, calls: vec![call], marks, ..Plan::default() })
}

struct Ran {
    is_done: bool,
    error: String,
    /// The names of all files that belong to this build.
    files: String,
    /// Every source file that cargo has built an artifact for.
    sources: Vec<PathBuf>,
    /// What the build scripts have printed.
    said: Vec<String>,
}

struct How {
    release: bool,
    workspace: bool,
    extra: bool,
}

/// `manifest`: the project's own, or the one of `without_unused`.
fn run_cargo(manifest: &Path, root: &Path, kept: &Kept, how: &How) -> Result<Ran, String> {
    let (calls, target, script) = (kept.join("calls"), kept.join("target"), kept.join("wrap.sh"));
    let fail = |what: &Path, why: std::io::Error| format!("{}: {why}", what.display());
    let _ = std::fs::remove_dir_all(calls.join("now"));
    std::fs::create_dir_all(calls.join("now")).map_err(|why| fail(&calls, why))?;
    if std::fs::read_to_string(&script).ok().as_deref() != Some(SCRIPT) {
        std::fs::write(&script, SCRIPT).and_then(|_| std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))).map_err(|why| fail(&script, why))?;
    }
    let mut command = tool("cargo", root);
    command.args(["check", "--offline", "--message-format=json", "--keep-going", "--manifest-path"]).arg(manifest).arg("--target-dir").arg(&target);
    command.args(how.release.then_some("--release")).args(how.workspace.then_some("--workspace")).args(how.extra.then_some("--all-targets"));
    // Cargo writes a `Cargo.lock`, and nothing may change in the project. So it gets a copy
    let lock = kept.join("Cargo.lock");
    match root.ancestors().map(|one| one.join("Cargo.lock")).find(|one| one.is_file()) {
        Some(own) => drop(std::fs::copy(own, &lock)),
        None => drop(std::fs::remove_file(&lock)),
    }
    let (version, place) = (version_of("cargo", root)?, format!("resolver.lockfile-path={}", json!(lock)));
    if version >= (1, 97) {
        command.args(["--config", &place]);
    } else {
        // It could do that before, but only said so with this. No compiler gets to see it: the script takes it away, and -1 means the opposite.
        // 1.95 and 1.96 don't have the word for it any more, and without the `-Z` they only warn, and write into the project
        command.env("RUSTC_BOOTSTRAP", "1").args(["--config", "env.RUSTC_BOOTSTRAP.value=\"-1\"", "--config", "env.RUSTC_BOOTSTRAP.force=true"]);
        if version >= (1, 95) { command.args(["-Zlockfile-path", "--config", &place]) } else { command.args(["-Zunstable-options", "--lockfile-path"]).arg(&lock) };
    }
    command.envs([("RUSTC_WRAPPER", &script), ("HOLDS_PLAN", &calls), ("CARGO_BUILD_BUILD_DIR", &target)]).env("RUSTC_WORKSPACE_WRAPPER", "");
    let out = command.env("CARGO_TERM_COLOR", "never").env_remove("RUST_MIN_STACK").stdin(kept.held()).output().map_err(|why| missing("cargo", why))?;
    let mut ran = Ran { is_done: out.status.success(), error: String::new(), files: String::new(), sources: vec![], said: vec![] };
    for one in String::from_utf8_lossy(&out.stdout).lines().filter_map(|one| serde_json::from_str::<Value>(one).ok()) {
        match one["reason"].as_str() {
            // `run/stdout`: since 1.100
            Some("build-script-executed") => ran.said.extend(one["out_dir"].as_str().and_then(|one| Path::new(one).parent()).map(|one| ["output", "run/stdout"].iter().find_map(|name| std::fs::read_to_string(one.join(name)).ok()).unwrap_or_default())),
            Some("compiler-artifact") => {
                ran.files += &one["filenames"].to_string();
                if let Some(src) = one["target"]["src_path"].as_str() {
                    ran.sources.push(PathBuf::from(src));
                }
            }
            Some("compiler-message") if ran.error.is_empty() && one["message"]["level"] == "error" => ran.error = one["message"]["rendered"].as_str().unwrap_or("").into(),
            _ => {}
        }
    }
    if !ran.is_done && ran.error.is_empty() {
        ran.error = String::from_utf8_lossy(&out.stderr).trim().into();
    }
    Ok(ran)
}

/// Of cargo or the compiler. If it doesn't say one, whoever uses it hears why. Error: too old.
fn version_of(program: &str, folder: &Path) -> Result<(u32, u32), String> {
    let out = tool(program, folder).arg("--version").output();
    let text = out.map(|one| String::from_utf8_lossy(&one.stdout).into_owned()).unwrap_or_default();
    let mut parts = text.split([' ', '.']).skip(1).map_while(|one| one.parse().ok());
    let version = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    if version == (0, 0) || version >= (1, 85) { Ok(version) } else { Err(format!("`holds` needs Rust 1.85 or later, and this is {}", text.trim())) }
}

fn of_project(root: &Path, kept: &Kept, has_extra: bool) -> Result<Plan, String> {
    let manifest = root.join("Cargo.toml");
    let workspace = has_workspace(root);
    // Nearly always it's the usual one, and asking it takes as long as cargo does
    let usual = std::thread::spawn({
        let root = root.to_path_buf();
        move || toolchain(&root, Path::new("rustc"), None)
    });
    let mut how = How { release: true, workspace, extra: has_extra };
    let mut used = manifest.clone();
    let mut ran = run_cargo(&manifest, root, kept, &how)?;
    let is_missing = ["no matching package", "offline", "failed to select a version", "lock file"].iter().any(|one| ran.error.contains(one));
    if !ran.is_done && is_missing && let Some(other) = without_unused(root, kept) {
        used = other;
        let second = run_cargo(&used, root, kept, &how)?;
        if second.is_done || second.files.len() > ran.files.len() {
            ran = second;
        }
    }
    if ran.error.contains("offline") {
        let said = ran.error.lines().filter(|one| !one.contains("resolution failures") && !one.contains("retry without")).map(|one| format!("\n{one}"));
        ran.error = format!("`cargo fetch` has to run here first: this project uses something that isn't on this machine yet, and `holds` never loads anything from the network{}", said.collect::<String>());
    }
    let all = calls(kept, |stem| kept.join("calls/now").join(format!("{stem}.call")).is_file() || stem.rsplit_once('-').is_some_and(|one| ran.files.contains(one.1)));
    if all.is_empty() && !ran.is_done {
        return Err(if ran.error.is_empty() { "cargo can't plan this project".into() } else { ran.error });
    }
    let missing = missing_sources(&ran.sources, &all);
    if !missing.is_empty() && ran.error.is_empty() {
        ran.error = format!("cargo built `{}`, and `holds` couldn't find its call in the plan", missing[0].display());
        ran.is_done = false;
    }
    let rustc = all.iter().find(|one| !one.is_linked).or(all.first()).map_or("rustc".into(), |one| one.rustc.clone());
    let args = all.iter().filter(|one| !one.is_linked).flat_map(|one| std::iter::zip(&one.args, one.args.iter().skip(1)));
    let target = args.clone().find(|one| one.0 == "--target").map(|one| one.1.as_str());
    let (rustc, sysroot, libdir) = match usual.join().unwrap_or(Err("rustc doesn't work".into())) {
        Ok(usual) if target.is_none() && (rustc.as_os_str() == "rustc" || rustc == usual.0) => usual,
        _ => toolchain(root, &rustc, target)?,
    };
    let aborts = |all: &[Call]| all.iter().filter(|one| !one.is_linked).flat_map(|one| &one.args).any(|one| one.ends_with("panic=abort"));
    let mut plan = Plan { base: root.into(), rustc, sysroot, libdir, foreign: foreign(root, kept, &all), has_extra, trouble: (!ran.is_done).then_some(ran.error), ..Plan::default() };
    if aborts(&all) {
        // Only cargo knows whether a debug build does that, too. Its calls aren't needed for anything else
        let _ = std::fs::rename(kept.join("calls/now"), kept.join("calls/release"));
        how.release = false;
        run_cargo(&used, root, kept, &how)?;
        plan.only_debug_unwinds = !aborts(&calls(kept, |stem| kept.join("calls/now").join(format!("{stem}.call")).is_file()));
        let _ = std::fs::remove_dir_all(kept.join("calls/now"));
        let _ = std::fs::rename(kept.join("calls/release"), kept.join("calls/now"));
    }
    plan.calls = all;
    // Whatever a macro is made with may have written that word
    let mut has_debug: FxHashSet<&str> = FxHashSet::default();
    for one in &plan.calls {
        if one.uses.iter().any(|one| has_debug.contains(&**one)) || read_by_cargo(one).iter().any(|one| super::build::says_debug(one)) {
            has_debug.insert(&one.stem);
        }
    }
    plan.debug_macros = plan.calls.iter().filter(|one| one.is_macro() && has_debug.contains(&*one.stem)).map(|one| one.stem.clone()).collect();
    let mut watched = vec![];
    for text in &ran.said {
        plan.always |= !text.contains("rerun-if-");
        for one in text.lines().filter_map(|one| one.split_once("rerun-if-")).map(|one| one.1) {
            if let Some(path) = one.strip_prefix("changed=") {
                watched.extend(plan.calls.iter().filter(|one| one.is_ours).map(|one| format!("+{}", one.package.join(path).display())));
            } else if let Some(name) = one.strip_prefix("env-changed=") {
                watched.push(format!("${name}"));
            }
        }
    }
    let watched: BTreeSet<String> = watched.into_iter().chain(watched_of(&plan)).collect();
    plan.marks = watched.into_iter().map(|one| { let now = mark(&one); (one, now) }).collect();
    Ok(plan)
}

/// All that were written down, in the order in which they have to be compiled.
fn calls(kept: &Path, counts: impl Fn(&str) -> bool) -> Vec<Call> {
    let folder = kept.join("calls");
    let files = [folder.join("now"), folder].into_iter().flat_map(std::fs::read_dir).flatten().flatten().map(|one| one.path());
    let stem = |one: &Path| one.file_name().and_then(|one| one.to_str()).and_then(|one| one.strip_suffix(".call")).map(String::from);
    let mut all: Vec<Call> = files.filter_map(|one| Some((stem(&one).filter(|one| counts(one))?, one))).filter_map(|(stem, one)| call(&one, stem)).collect();
    // The tests in a file are left out, and a file with nothing but tests isn't one of these
    let is_built: FxHashSet<PathBuf> = all.iter().filter(|one| !one.args.contains(&"--test".into())).map(|one| one.source.clone()).collect();
    all.retain(|one| !one.args.contains(&"--test".into()) || !is_built.contains(&one.source));
    all.sort_by(|a, b| a.stem.cmp(&b.stem));
    let mut sorted: Vec<Call> = vec![];
    while !all.is_empty() {
        let is_ready = |one: &Call| !one.uses.iter().any(|dep| all.iter().any(|other| other.stem == *dep));
        let at = all.iter().position(is_ready).unwrap_or(0);
        sorted.push(all.remove(at));
    }
    let used: FxHashSet<String> = sorted.iter().flat_map(|one| one.uses.iter().cloned()).collect();
    sorted.iter_mut().for_each(|one| one.is_used = used.contains(&one.stem));
    sorted
}

/// The stem in `--extern serde=/../libserde-0123456789abcdef.rmeta`.
pub fn stem_of(extern_: &str) -> Option<&str> {
    let file = extern_.split_once('=')?.1.rsplit('/').next()?;
    let file = file.rsplit_once('.').map_or(file, |one| one.0);
    Some(file.strip_prefix("lib").unwrap_or(file))
}

fn call(path: &Path, stem: String) -> Option<Call> {
    let read = |path: &Path| Some(std::fs::read(path).ok()?.split(|one| *one == 0).map(|one| String::from_utf8_lossy(one).into_owned()).collect::<Vec<_>>());
    let mut parts = read(path)?.into_iter();
    let (rustc, mut folder) = (PathBuf::from(parts.next()?), PathBuf::from(parts.next()?));
    let mut args: Vec<String> = parts.collect();
    args.pop();
    // Cargo sets some, and so do build scripts
    let is_new = |name: &str, value: &str| {
        let is_own = ["HOLDS_PLAN", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "PWD", "OLDPWD", "SHLVL", "_", "CARGO_MAKEFLAGS", "MAKEFLAGS", "CARGO_BUILD_BUILD_DIR", "CARGO_TERM_COLOR", "RUSTUP_AUTO_INSTALL"].contains(&name);
        !is_own && std::env::var(name).ok().as_deref() != Some(value)
    };
    let mut env: Vec<(String, String)> = read(&path.with_extension("env"))?.iter().filter_map(|one| one.split_once('=')).filter(|one| is_new(one.0, one.1)).map(|one| (one.0.into(), one.1.into())).collect();
    let mut package = env.iter().find(|one| one.0 == "CARGO_MANIFEST_DIR").map_or(folder.clone(), |one| one.1.clone().into());
    // For a check, a newer cargo only says `placeholder:NAME` where the project's program would be. Nobody builds it, but whoever compiles the tests gets a path
    if let Some(target) = env.iter().find(|one| one.0 == "CARGO_TARGET_TMPDIR").and_then(|one| Some(Path::new(&one.1).parent()?.join("debug"))) {
        for (_, value) in env.iter_mut().filter(|one| one.0.starts_with("CARGO_BIN_EXE_")) {
            *value = value.strip_prefix("placeholder:").map_or(value.clone(), |name| target.join(name).display().to_string());
        }
    }
    // `without_unused` stood in for the real one
    if let Ok(real) = std::fs::read_to_string(package.join("instead-of")) {
        folder = if folder == package { real.clone().into() } else { folder };
        for (name, value) in env.iter_mut().filter(|one| one.0.starts_with("CARGO_MANIFEST_")) {
            *value = if name.ends_with("_PATH") { format!("{real}/Cargo.toml") } else { real.clone() };
        }
        package = real.into();
    }
    let behind = |what: &'static str| std::iter::zip(&args, args.iter().skip(1)).filter(move |one| one.0 == what).map(|one| one.1.as_str());
    Some(Call {
        name: behind("--crate-name").next()?.into(),
        source: folder.join(args.iter().find(|one| one.ends_with(".rs") && !one.starts_with('-'))?),
        is_linked: args.iter().any(|one| one.starts_with("--emit=") && one.contains("link")),
        uses: behind("--extern").filter_map(stem_of).map(String::from).collect(),
        is_ours: !is_fetched(&package),
        is_member: env.iter().any(|one| one.0 == "CARGO_PRIMARY_PACKAGE"),
        stem, rustc, folder, package, env, is_used: false,
        args,
    })
}

fn home_of_cargo() -> PathBuf {
    std::env::var_os("CARGO_HOME").map_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo"), PathBuf::from)
}

/// Nobody works on these: they come from a registry, from git, or from `cargo vendor`.
fn is_fetched(package: &Path) -> bool {
    ["registry", "git"].iter().any(|one| package.starts_with(home_of_cargo().join(one))) || package.join(".cargo-checksum.json").is_file()
}

/// A number that changes with the thing. `?PATH`: whether it's there. `+PATH`: that, and all that's below it. `$NAME`: a variable. `*PATH`: which folders in
/// there have a package.
fn mark(what: &str) -> u64 {
    let (first, rest) = what.split_at(what.len().min(1));
    match first {
        "?" => Path::new(rest).exists() as u64,
        "+" => stamp_of_all(Path::new(rest), 0),
        "$" => std::env::var(rest).map_or(0, |one| hash(one.as_bytes()) | 1),
        "*" => {
            let all = std::fs::read_dir(rest).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.join("Cargo.toml").is_file());
            hash(all.map(|one| one.display().to_string()).collect::<BTreeSet<_>>().into_iter().collect::<String>().as_bytes())
        }
        _ => stamp(Path::new(what)),
    }
}

/// Cargo goes through a folder like that, too, if a build script names one. `links`: how many lead here, because one can lead into the folder that it's in.
fn stamp_of_all(path: &Path, links: u32) -> u64 {
    let below = std::fs::read_dir(path).into_iter().filter(|_| links < 4).flatten().flatten();
    let is_link = |one: &std::fs::DirEntry| one.file_type().is_ok_and(|one| one.is_symlink());
    below.fold(stamp(path), |all, one| all.wrapping_add(hash(&stamp_of_all(&one.path(), links + is_link(&one) as u32).to_ne_bytes())))
}

fn toolchain_files(root: &Path) -> impl Iterator<Item = String> {
    let rustup = std::env::var_os("RUSTUP_HOME").map_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".rustup"), PathBuf::from);
    let above = root.ancestors().flat_map(|one| ["rust-toolchain", "rust-toolchain.toml"].map(|name| one.join(name))).collect::<Vec<_>>();
    above.into_iter().chain(["settings.toml", "toolchains"].map(|one| rustup.join(one))).map(|one| one.display().to_string())
}

fn watched_of(plan: &Plan) -> Vec<String> {
    let mut all: Vec<PathBuf> = vec![plan.rustc.clone()];
    all.extend(plan.base.ancestors().flat_map(|one| ["Cargo.toml", "Cargo.lock", ".cargo/config.toml", ".cargo/config"].map(|name| one.join(name))));
    all.extend(["config.toml", "config"].map(|one| home_of_cargo().join(one)));
    let mut found: Vec<String> = toolchain_files(&plan.base).collect();
    for call in plan.calls.iter().filter(|one| one.is_ours) {
        all.push(call.package.join("Cargo.toml"));
        found.push(format!("?{}", call.source.display()));
        // A new file here is a new thing to build
        found.extend(["src/lib.rs", "src/main.rs", "build.rs"].map(|one| format!("?{}", call.package.join(one).display())));
        for folder in ["src/bin", "examples", "tests", "benches"].into_iter().take(if plan.has_extra { 4 } else { 1 }).map(|one| call.package.join(one)) {
            found.extend(std::fs::read_dir(&folder).into_iter().flatten().flatten().filter(|one| one.path().is_dir()).map(|one| format!("?{}", one.path().join("main.rs").display())));
            all.push(folder);
        }
        found.extend(call.package.parent().filter(|one| one.starts_with(&plan.base)).map(|one| format!("*{}", one.display())));
        // Cargo has compiled this one, and only cargo knows when that has to happen again
        all.extend(read_by_cargo(call));
    }
    found.into_iter().chain(all.into_iter().map(|one| one.display().to_string())).collect()
}

/// The files of a crate that cargo has compiled itself.
fn read_by_cargo(call: &Call) -> Vec<PathBuf> {
    let folder = std::iter::zip(&call.args, call.args.iter().skip(1)).find(|one| call.is_linked && one.0 == "--out-dir");
    // The mark may only stand in the folder's name, see `SCRIPT`
    let lists = folder.iter().flat_map(|one| [&call.stem, &call.name].map(|name| call.folder.join(one.1).join(format!("{name}.d"))));
    lists.flat_map(|one| sources_in(&one, &call.folder)).collect()
}

/// Libraries that the project brings along itself: what's defined in there is no function of the system, whatever it's called.
fn foreign(root: &Path, kept: &Path, calls: &[Call]) -> Vec<PathBuf> {
    let (mut folders, mut names, mut files) = (BTreeSet::new(), FxHashSet::default(), BTreeSet::new());
    for call in calls {
        for (at, one) in call.args.iter().enumerate() {
            let one = if ["-L", "-l", "-C"].contains(&one.as_str()) { format!("{one}{}", call.args.get(at + 1).map_or("", String::as_str)) } else { one.clone() };
            if let Some(path) = one.strip_prefix("-L").filter(|one| !["dependency=", "crate="].iter().any(|kind| one.starts_with(kind))) {
                folders.insert(call.folder.join(path.split_once('=').map_or(path, |one| one.1)));
            } else if let Some(name) = one.strip_prefix("-l") {
                names.insert(name.rsplit('=').next().unwrap_or(name).split(':').next().unwrap_or(name).to_string());
            } else if let Some(args) = one.strip_prefix("-Clink-arg=") {
                files.extend(args.split_whitespace().map(|one| call.folder.join(one)).filter(|one| one.is_file()));
            }
        }
    }
    for folder in folders {
        let is_own = folder.starts_with(root) || folder.starts_with(kept);
        let is_named = |one: &PathBuf| one.file_name().and_then(|one| one.to_str()?.split('.').next()?.strip_prefix("lib")).is_some_and(|one| names.contains(one));
        files.extend(std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.is_file() && (is_own || is_named(one))));
    }
    files.into_iter().collect()
}

/// A manifest without what only tests need and without features that nobody uses. Packages from a registry often name things there that aren't on this
/// machine, and cargo wants to know everything about them.
fn without_unused(root: &Path, kept: &Path) -> Option<PathBuf> {
    let out = tool("cargo", root).args(["metadata", "--no-deps", "--offline", "--format-version", "1"]).output().ok()?;
    let said: Value = serde_json::from_slice(&out.stdout).ok()?;
    let manifest = std::fs::canonicalize(root.join("Cargo.toml")).ok()?;
    let [package] = &said["packages"].as_array()?[..] else { return None };
    if package["manifest_path"].as_str().and_then(|one| std::fs::canonicalize(one).ok()).as_ref() != Some(&manifest) {
        return None;
    }
    let features = package["features"].as_object()?;
    let mut on = vec!["default".to_string()];
    let mut at = 0;
    while at < on.len() {
        let more: Vec<String> = features.get(&on[at]).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(String::from).filter(|one| !on.contains(one)).collect();
        on.extend(more);
        at += 1;
    }
    // `dep:serde`, `serde/derive`, `serde?/derive`
    let crate_of = |word: &str| word.strip_prefix("dep:").unwrap_or(word).split('/').next().unwrap_or("").trim_end_matches('?').to_string();
    let name_of = |one: &Value| one["rename"].as_str().or(one["name"].as_str()).unwrap_or("").to_string();
    let is_needed = |one: &&Value| one["kind"] != "dev" && (one["optional"] != true || on.iter().any(|word| crate_of(word) == name_of(one)));
    let needed: Vec<&Value> = package["dependencies"].as_array()?.iter().filter(is_needed).collect();
    let is_gone = |word: &str| (word.starts_with("dep:") || word.contains('/') || !features.contains_key(word)) && !needed.iter().any(|one| name_of(one) == crate_of(word));
    let mut text = "[package]\nautobins = false\nautotests = false\nautoexamples = false\nautobenches = false\n".to_string();
    for name in ["name", "version", "edition", "authors", "description", "homepage", "repository", "license", "license_file", "readme", "rust_version", "links"] {
        if !package[name].is_null() {
            text += &format!("{} = {}\n", name.replace('_', "-"), package[name]);
        }
    }
    let mut parts = String::new();
    for target in package["targets"].as_array()? {
        let kinds: Vec<&str> = target["kind"].as_array()?.iter().filter_map(Value::as_str).collect();
        let head = match kinds.first()? {
            &"custom-build" => {
                text += &format!("build = {}\n", target["src_path"]);
                continue;
            }
            &"bin" => "[[bin]]",
            &"test" | &"example" | &"bench" => continue,
            _ => "[lib]",
        };
        let is_macro = if kinds.contains(&"proc-macro") { "proc-macro = true\n" } else { "" };
        parts += &format!("{head}\nname = {}\npath = {}\nedition = {}\n{is_macro}", target["name"], target["src_path"], target["edition"]);
    }
    text += &format!("{parts}[workspace]\n[features]\n");
    for (name, each) in features {
        let each: Vec<&Value> = each.as_array()?.iter().filter(|one| !is_gone(one.as_str().unwrap_or(""))).collect();
        text += &format!("{} = {}\n", json!(name), json!(each));
    }
    for one in needed {
        let target = one["target"].as_str().map_or(String::new(), |one| format!("target.{}.", json!(one)));
        let kind = if one["kind"] == "build" { "build-dependencies" } else { "dependencies" };
        let git = one["source"].as_str().and_then(|one| one.strip_prefix("git+")).map(|one| format!("git = {}", json!(one)));
        let place = git.unwrap_or_else(|| one["path"].as_str().map_or(format!("version = {}", one["req"]), |path| format!("path = {}", json!(path))));
        text += &format!(
            "[{target}{kind}.{}]\npackage = {}\n{place}\noptional = {}\ndefault-features = {}\nfeatures = {}\n",
            json!(name_of(one)), one["name"], one["optional"], one["uses_default_features"], one["features"]
        );
    }
    let mut is_profile = false;
    for line in std::fs::read_to_string(&manifest).unwrap_or_default().lines() {
        is_profile = if line.trim_start().starts_with('[') { line.trim_start().starts_with("[profile") } else { is_profile };
        text += &if is_profile { format!("{line}\n") } else { String::new() };
    }
    let folder = kept.join("instead");
    std::fs::create_dir_all(&folder).ok()?;
    std::fs::write(folder.join("Cargo.toml"), text).ok()?;
    std::fs::write(folder.join("instead-of"), root.to_str()?).ok()?;
    Some(folder.join("Cargo.toml"))
}

/// The folder with the workspace of this package, or its own. Cargo also counts the packages that a member uses by their path, and only the root says how
/// a release gets built.
pub fn workspace_of(package: &Path) -> PathBuf {
    let has = |folder: &Path, word: &str| std::fs::read_to_string(folder.join("Cargo.toml")).is_ok_and(|text| text.contains(word));
    // Asking takes some milliseconds
    if has_workspace(package) || !has(package, "workspace") && !package.ancestors().skip(1).any(|one| has(one, "workspace")) {
        return package.into();
    }
    static KNOWN: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let ask = || {
        let out = tool("cargo", package).args(["locate-project", "--workspace", "--message-format", "plain"]).output().ok()?;
        Path::new(String::from_utf8(out.stdout).ok()?.trim()).parent().filter(|one| one.is_absolute()).map(PathBuf::from)
    };
    known.entry(package.into()).or_insert_with(|| ask().unwrap_or(package.into())).clone()
}

fn has_workspace(package: &Path) -> bool {
    let is_it = |line: &str| line.trim().strip_prefix('[').is_some_and(|one| one.trim_start().strip_prefix("workspace").is_some_and(|one| one.trim_start().starts_with([']', '.'])));
    std::fs::read_to_string(package.join("Cargo.toml")).unwrap_or_default().lines().any(is_it)
}

/// All files of a project that could be Rust's.
pub fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect();
    all.sort();
    let is_near = |one: &PathBuf| one.is_dir() && !one.is_symlink() && !one.file_name().is_some_and(|one| one == "target" || one.to_string_lossy().starts_with('.'));
    let inner: Vec<PathBuf> = all.iter().filter(|one| is_near(one)).flat_map(|one| rust_files(one)).collect();
    all.retain(|one| one.is_file() && one.extension().is_some_and(|one| one == "rs"));
    all.into_iter().chain(inner).collect()
}

fn same_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| super::build::direct(path))
}

/// Source files that cargo reported as compiled artifacts, but that have no call in the plan.
fn missing_sources(reported: &[PathBuf], all: &[Call]) -> Vec<PathBuf> {
    let planned: FxHashSet<PathBuf> = all.iter().map(|one| same_path(&one.source)).collect();
    let mut missing: Vec<PathBuf> = reported.iter().filter(|one| !planned.contains(&same_path(one))).cloned().collect();
    missing.sort();
    missing.dedup();
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_cargo_call_is_noticed() {
        let reported = vec![PathBuf::from("/p/src/lib.rs"), PathBuf::from("/p/build.rs")];
        let lib = Call { source: PathBuf::from("/p/./src/lib.rs"), ..Call::default() };
        let build = Call { source: PathBuf::from("/p/build.rs"), ..Call::default() };
        assert!(missing_sources(&reported, &[lib.clone(), build]).is_empty());
        assert_eq!(missing_sources(&reported, &[lib]), vec![PathBuf::from("/p/build.rs")]);
    }
}
