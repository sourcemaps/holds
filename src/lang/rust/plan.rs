//! What there is to compile, and how. Cargo knows that, so it runs once, in a folder of ours, and a script in the place of the compiler writes down what
//! it gets called with. After that, nobody needs cargo until something changes that it cares about.

use super::build::{may_say, sources_in, stamp, text_of};
use super::settings::{self, Settings};
use super::watch::{Watched, size_of, tool};
use crate::lang::walk;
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
use std::time::{Duration, SystemTime};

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

    /// Does nothing else ever get to what's in there? Then it's a program of its own: a `main`, an example or a test.
    pub fn is_program(&self) -> bool {
        self.args.iter().any(|one| one == "--test") || self.args.windows(2).any(|two| two == ["--crate-type", "bin"]) || self.args.iter().any(|one| one == "--crate-type=bin")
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
    /// Variables that the project's settings have for the compiler, and that it doesn't get here. Who reads one of them would become something else.
    pub left_out: Vec<String>,
    /// The stems of macros that look at variables whose names they get from others.
    pub asking_macros: Vec<String>,
    /// Why cargo hasn't come to its end.
    pub trouble: Option<String>,
    /// The stems of those that are only here for the others to use, see `Plan::on_top_of`.
    pub known: FxHashSet<String>,
}

/// Everything that cargo hands to a compiler goes through here, also what it only runs to ask something. `@name` is a file with more options for the
/// compiler, wherever it stands, and `-name` is an option. So neither gets through as a name, and what isn't an ordinary file isn't a source.
/// Build scripts and macros have this program from cargo as well. What those ask the compiler is their own, and it gets its real answer.
const SCRIPT: &str = r#"#!/bin/sh
rustc="$1"; shift
unset RUSTC_BOOTSTRAP
# Not out of a variable: the project's `.cargo/config.toml` can set each of them
plan="${0%/*}/calls"
# Nobody hears what cargo says about a program that doesn't work, and so it's written down
refuse() { printf '%s\0%s\0' "$1" "$2" >> "$plan/refused"; echo "holds: $2" >&2; exit 1; }
crate=""; src=""; has=""; held=""
for a in "$@"; do
    shift
    # What `run_cargo` forbids cargo, cargo forbids the compiler, and that one doesn't know the word if it's no nightly
    case "$a" in -Zallow-features=*) continue ;; esac
    if [ -n "$has" ]; then
        [ "$held" != --crate-name ] || crate="${crate:-$a}"
        # Right before this, cargo puts the source, whatever that's called
        case "$a" in --error-format=*)
            if [ -z "$src" ] && [ -n "$crate" ] && [ "$crate" = "${CARGO_CRATE_NAME:-}" ] && { [ "$held" = "${held#-}" ] || [ -e "$held" ]; }; then
                case "$held" in [-@]*) held="./$held" ;; esac
                src="$held"
            fi ;;
        esac
        set -- "$@" "$held"
    fi
    has=1; held="$a"
done
set -- "$@" "$held"
# Cargo says twice which crate it compiles, and it calls it `___` if it only asks for something. It's the only one that does
case "$crate" in "${CARGO_CRATE_NAME:-___}" | ___) ;; *) exec "$rustc" "$@" ;; esac
emit=""; mark=""; folder=""; prev=""
for a in "$@"; do
    case "$prev" in
        -C) case "$a" in extra-filename=*) mark="${a#extra-filename=}" ;; esac ;;
        --out-dir) case "$a" in */out) folder="${a%/out}" ;; esac ;;
    esac
    case "$a" in @*) refuse name "$a" ;; --emit=*) emit="${a#--emit=}" ;; esac
    prev="$a"
done
if [ "$crate" = "___" ] || [ -z "$emit" ]; then
    exec "$rustc" "$@"
fi
[ -n "$src" ] || for a in "$@"; do case "$a" in -*) ;; *.rs) src="$a" ;; esac; done
[ -n "$src" ] || refuse source "$crate"
case "$src" in *"
"*) refuse name "$src" ;; esac
[ ! -e "$src" ] || [ -f "$src" ] || refuse file "$src"
# Since 1.100, all build scripts have the same name, and only the folder's says which one it is
[ -n "$mark" ] || [ -z "$folder" ] || mark="-${folder##*/}"
# A name can be anything, such as `../../x`. The compiler says what's wrong with that one, and nothing gets written anywhere else
case "$crate$mark" in */*) exec "$rustc" "$@" ;; esac
# Only what cargo runs itself (build scripts, macros, and what they need) has to be there. `holds` compiles all the others, and cargo takes our word for
# it. Nothing comes out, so it asks for all of them every time
case "$emit" in *link*) into="$plan" ;; *) into="$plan/now" ;; esac
{ printf '%s\0%s\0%s\0' "$rustc" "$PWD" "$src" && for a in "$@"; do printf '%s\0' "$a" || exit 1; done; } > "$into/$crate$mark.call" || exit 1
# A shell forgets the variables that it has no name for, such as `CARGO_BIN_EXE_with-dash`
PATH="/usr/bin:/bin:$PATH" cat "/proc/$$/environ" > "$into/$crate$mark.env" || [ ! -e "/proc/$$/environ" ] || exit 1
[ "$into" = "$plan" ] || exit 0
exec "$rustc" "$@"
"#;

pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |all, &one| (all ^ one as u64).wrapping_mul(0x100000001b3))
}

/// Which project a folder is for.
pub const OF: &str = "of";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// In the folder of a project: which program has made it, as `mark` and a path. Another one has a folder of its own.
const BY: &str = "by";
/// Cargo's folder may become so many times as big as it was at the beginning, and a bit. Cargo itself never throws anything away in there.
const MOST_GROWN: u64 = 2;
const A_BIT: u64 = 200 << 20;

/// How long ago that was written.
fn age(one: &Path) -> Option<Duration> {
    std::fs::metadata(one).ok()?.modified().ok()?.elapsed().ok()
}

/// A folder for this project. Nobody else throws away what's left of projects that are gone, or that nobody has worked on for a month.
pub fn begin_in(kept: &Path, root: &Path) {
    let all = kept.parent().map(std::fs::read_dir).into_iter().flatten().flatten().flatten().map(|one| one.path());
    // `HOLDS_CACHE` can be any folder, and somebody's `rust-book` in there isn't ours
    let is_ours = |name: &str| name.strip_prefix("rust-").map(|one| one.strip_suffix(".gone").unwrap_or(one)).is_some_and(|one| one.len() == 16 && one.bytes().all(|one| one.is_ascii_hexdigit()));
    for one in all.filter(|one| one != kept && !one.is_symlink() && one.file_name().and_then(OsStr::to_str).is_some_and(is_ours)) {
        let is_gone = walk::read(&one.join(OF)).is_ok_and(|root| !root.is_empty() && !Path::new(OsStr::from_bytes(&root)).try_exists().unwrap_or(true));
        // Without a name in it, somebody may have begun it just now
        // That program isn't there any more, so nobody ever comes back to what it has left. But one that still runs holds on to its folder
        let by = text_of(&one.join(BY)).and_then(|by| by.split_once(' ').map(|(old, path)| old.parse() != Ok(mark(path)))).unwrap_or(false);
        let is_held = || File::open(one.join(OF)).is_ok_and(|one| one.try_lock().is_err());
        if is_gone || by && !is_held() || [&one, &one.join(OF), &one.join("ir")].into_iter().filter_map(|one| age(one)).all(|one| one > MONTH) {
            throw_away(&one);
        }
    }
    // What the compiler gets called with has all variables in it, and some of them may be secret
    let for_us = || std::fs::set_permissions(kept, std::fs::Permissions::from_mode(0o700));
    let _ = std::fs::create_dir_all(kept).and_then(|_| for_us()).and_then(|_| std::fs::write(kept.join(OF), root.as_os_str().as_bytes()));
    if let Ok(program) = std::env::current_exe() {
        let program = program.display().to_string();
        let _ = std::fs::write(kept.join(BY), format!("{} {program}", mark(&program)));
    }
}

/// Cargo is about to run. If its folder has become much bigger than it was after the first time, there's mostly old versions in there, and it begins anew.
fn clear_target(kept: &Path) {
    let (target, file) = (kept.join("target"), kept.join("target-size"));
    let (now, first) = (size_of(&[&target]), text_of(&file).and_then(|one| one.parse::<u64>().ok()));
    if first.is_some_and(|first| now > first.saturating_mul(MOST_GROWN) + A_BIT) {
        // Without these, cargo takes what it has made for old as well, and then nobody writes down the calls
        [target, kept.join("calls")].iter().for_each(|one| _ = std::fs::remove_dir_all(one));
        let _ = std::fs::remove_file(&file);
    }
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
    /// The builds of crates that this look needed, as they're called in `ir`. See `tidy`.
    pub used: Mutex<FxHashSet<String>>,
}

impl Deref for Kept<'_> {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.folder
    }
}

impl Kept<'_> {
    /// Throws away what this look has no use for any more: crates that had another version or other features a while ago, and the copy of one that had lines. But not what's from today, since somebody may go back and forth between
    /// two branches.
    pub fn tidy(&self) {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let stems: FxHashSet<&str> = used.iter().map(|one| one.split('+').next().unwrap_or(one)).collect();
        for folder in ["ir", "inc", "copy", "made", "made+debug"] {
            for one in std::fs::read_dir(self.join(folder)).into_iter().flatten().flatten().map(|one| one.path()) {
                // `serde-0123456789abcdef+debug.key`, and `libserde-0123456789abcdef.rmeta` for others
                let name = one.file_name().unwrap_or_default().to_string_lossy();
                let name = name.split('.').next().unwrap_or("");
                let is_used = match folder {
                    "ir" | "inc" => used.contains(name) || name.split_once('+').is_none() && stems.contains(name) && one.extension().is_some_and(|one| one == "about" || one == "cfg" || one == "origins"),
                    "copy" => used.contains(&format!("{name}+lines")),
                    _ => stems.contains(name.strip_prefix("lib").unwrap_or(name)),
                };
                if !is_used && age(&one) > Some(DAY) {
                    let _ = if one.is_dir() && !one.is_symlink() { std::fs::remove_dir_all(&one) } else { std::fs::remove_file(&one) };
                }
            }
        }
    }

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

/// Cargo, in a place where it only sees what the project may say: `None` if there are no settings.
fn cargo(root: &Path, settings: Option<&(Settings, String)>) -> Command {
    let Some((_, toolchain)) = settings else { return tool("cargo", root) };
    let mut command = tool("cargo", Path::new("/"));
    command.env("RUSTUP_TOOLCHAIN", toolchain);
    command
}

/// What rustup calls it, or where it lies.
fn name_of_toolchain(sysroot: &Path) -> String {
    let is_rustups = sysroot.parent().and_then(Path::file_name).is_some_and(|one| one == "toolchains");
    sysroot.file_name().filter(|_| is_rustups).unwrap_or(sysroot.as_os_str()).to_string_lossy().into_owned()
}

/// `what`: a program that doesn't start.
fn missing(what: &str, why: std::io::Error) -> String {
    if why.kind() == std::io::ErrorKind::NotFound { format!("there's no `{what}` in the PATH: `holds` needs Rust 1.85 or later, see https://rustup.rs") } else { format!("{what}: {why}") }
}

/// Where the library lies that a project without any settings gets.
#[cfg(test)]
pub fn libdir_here() -> Option<PathBuf> {
    toolchain(&std::env::temp_dir(), Path::new("rustc"), None).ok().map(|one| one.2)
}

/// The compiler, where it lies, and where its library is. `rustc` in the PATH may be the one of rustup, which takes its time to find the real one.
fn toolchain(folder: &Path, rustc: &Path, target: Option<&str>) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let mut command = tool(rustc, folder);
    let command = command.args(["--print", "sysroot", "--print", "target-libdir"]).args(target.iter().flat_map(|one| ["--target", one]));
    let out = Watched::default().output(command).map_err(|why| missing("rustc", why))?;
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
        if let Some(why) = settings::strange_toolchain(if root.is_file() { root.parent().unwrap_or(root) } else { root }) {
            return Err(why);
        }
        if root.is_file() {
            return of_file(root);
        }
        let (saved, own) = (Plan::saved(root, kept), kept.join("plan.json"));
        // Nothing has run since this was written. So if the calls are different ones now, they're damaged, and cargo wouldn't make each of them again
        let is_damaged = own.is_file() && !saved.as_ref().is_some_and(|one| one.marks.iter().all(|(what, old)| !Path::new(what).starts_with(&**kept) || mark(what) == *old));
        if let Some(old) = saved.filter(|one| one.is_right(changed) && (one.has_extra || !has_extra)) {
            return Ok(old);
        }
        // Crates that have another version now, or another toolchain, have left something, too. So it all begins anew from time to time
        if is_damaged || age(&kept.join(OF)) > Some(MONTH) {
            throw_away(kept);
            begin_in(kept, root);
        }
        let _ = std::fs::remove_file(&own);
        clear_target(kept);
        let new = of_project(root, kept, has_extra)?;
        if new.trouble.is_none() && !kept.join("target-size").is_file() {
            let _ = std::fs::write(kept.join("target-size"), size_of(&[&kept.join("target")]).to_string());
        }
        if new.trouble.is_none() {
            let all = json!({
                "rustc": new.rustc, "sysroot": new.sysroot, "libdir": new.libdir, "marks": new.marks, "always": new.always, "has_extra": has_extra,
                "only_debug_unwinds": new.only_debug_unwinds, "debug_macros": new.debug_macros, "left_out": new.left_out, "asking_macros": new.asking_macros, "stems": new.calls.iter().map(|one| &one.stem).collect::<Vec<_>>(),
            });
            let _ = std::fs::write(own, all.to_string());
        }
        Ok(new)
    }

    fn saved(root: &Path, kept: &Path) -> Option<Plan> {
        let all: Value = serde_json::from_slice(&walk::read(&kept.join("plan.json")).ok()?).ok()?;
        let path = |what: &str| all[what].as_str().map(PathBuf::from);
        let is = |what: &str| all[what].as_bool();
        let texts = |what: &str| Some(all[what].as_array()?.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>());
        let stems = texts("stems")?;
        let calls: Vec<Call> = calls(kept, |one| stems.iter().any(|stem| stem == one));
        let marks = all["marks"].as_array()?.iter().map(|one| Some((one[0].as_str()?.to_string(), one[1].as_u64()?))).collect::<Option<Vec<_>>>()?;
        (calls.len() == stems.len()).then_some(())?;
        Some(Plan {
            base: root.into(), rustc: path("rustc")?, sysroot: path("sysroot")?, libdir: path("libdir")?, foreign: foreign(root, kept, &calls), calls, marks,
            always: is("always")?, has_extra: is("has_extra")?, only_debug_unwinds: is("only_debug_unwinds")?, debug_macros: texts("debug_macros")?,
            left_out: texts("left_out")?, asking_macros: texts("asking_macros")?, trouble: None, known: FxHashSet::default(),
        })
    }
}

fn of_file(file: &Path) -> Result<Plan, String> {
    let base = file.parent().unwrap_or(Path::new("/")).to_path_buf();
    let version = crate::threads::start({
        let base = base.clone();
        move || version_of("rustc", &base)
    });
    let found = toolchain(&base, Path::new("rustc"), None);
    version.join().unwrap_or(Ok(((0, 0), false)))?;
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
fn run_cargo(manifest: &Path, root: &Path, kept: &Kept, how: &How, settings: Option<&(Settings, String)>) -> Result<Ran, String> {
    let (calls, target, script) = (kept.join("calls"), kept.join("target"), kept.join("wrap.sh"));
    let fail = |what: &Path, why: std::io::Error| format!("{}: {why}", what.display());
    let _ = std::fs::remove_dir_all(calls.join("now"));
    let _ = std::fs::remove_file(calls.join("refused"));
    std::fs::create_dir_all(calls.join("now")).map_err(|why| fail(&calls, why))?;
    if walk::read(&script).ok().as_deref() != Some(SCRIPT.as_bytes()) {
        std::fs::write(&script, SCRIPT).and_then(|_| std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))).map_err(|why| fail(&script, why))?;
    }
    let mut command = cargo(root, settings);
    command.args(["check", "--offline", "--message-format=json", "--keep-going", "--manifest-path"]).arg(manifest).arg("--target-dir").arg(&target);
    command.args(how.release.then_some("--release")).args(how.workspace.then_some("--workspace")).args(how.extra.then_some("--all-targets"));
    // Cargo writes a `Cargo.lock`, and nothing may change in the project. So it gets a copy
    let lock = kept.join("Cargo.lock");
    match root.ancestors().map(|one| one.join("Cargo.lock")).find(|one| one.exists()) {
        Some(own) => walk::read(&own).and_then(|text| std::fs::write(&lock, text)).map_err(|why| fail(&own, why))?,
        None => drop(std::fs::remove_file(&lock)),
    }
    for one in settings.iter().flat_map(|one| &one.0.files) {
        command.arg("--config").arg(one);
    }
    let ((version, is_nightly), place) = (version_of("cargo", root)?, format!("resolver.lockfile-path={}", json!(lock)));
    // With a nightly, or for a user who says that it counts as one, a manifest can unlock more words for itself, and some of them bring options along for the
    // compiler, such as `rustflags` in a profile. Cargo knows what stands in there
    let mut allowed: Vec<&str> = if is_nightly || std::env::var_os("RUSTC_BOOTSTRAP").is_some_and(|one| one == "1") { settings::FEATURES.to_vec() } else { vec![] };
    if version >= (1, 97) {
        command.args(["--config", &place]);
    } else {
        // It could do that before, but only said so with this. No compiler gets to see it: the script takes it away, and -1 means the opposite.
        // 1.95 and 1.96 don't have the word for it any more, and without the `-Z` they only warn, and write into the project
        command.env("RUSTC_BOOTSTRAP", "1").args(["--config", "env.RUSTC_BOOTSTRAP.value=\"-1\"", "--config", "env.RUSTC_BOOTSTRAP.force=true"]);
        // No manifest may use the rest of what that unlocks
        allowed.extend(["unstable-options", "lockfile-path"]);
        if version >= (1, 95) { command.args(["-Zlockfile-path", "--config", &place]) } else { command.args(["-Zunstable-options", "--lockfile-path"]).arg(&lock) };
    }
    command.args((!allowed.is_empty()).then(|| format!("-Zallow-features={}", allowed.join(","))));
    // No variable: a build script that starts a cargo of its own would hand it on, and that one would wait for the folder that this one has locked
    command.args(["--config", &format!("build.build-dir={}", json!(target))]);
    command.env("RUSTC_WRAPPER", &script).env("RUSTC_WORKSPACE_WRAPPER", "");
    let out = Watched::of_cargo().output(command.env("CARGO_TERM_COLOR", "never").env_remove("RUST_MIN_STACK").stdin(kept.held())).map_err(|why| missing("cargo", why))?;
    let mut ran = Ran { is_done: out.status.success(), error: String::new(), files: String::new(), sources: vec![], said: vec![] };
    for one in String::from_utf8_lossy(&out.stdout).lines().filter_map(|one| serde_json::from_str::<Value>(one).ok()) {
        match one["reason"].as_str() {
            // `run/stdout`: since 1.100
            Some("build-script-executed") => ran.said.extend(one["out_dir"].as_str().and_then(|one| Path::new(one).parent()).map(|one| ["output", "run/stdout"].iter().find_map(|name| text_of(&one.join(name))).unwrap_or_default())),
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
    if let Some(why) = refused(&calls.join("refused")) {
        (ran.is_done, ran.error) = (false, why);
    }
    if !ran.is_done && ran.error.is_empty() {
        // `Blocking waiting for file lock on package cache` only says that another cargo runs as well. The next time it isn't there
        let said = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = said.lines().filter(|one| !one.trim_start().starts_with("Blocking waiting for file lock")).collect();
        // Before the error, it says what it's working on
        let from = lines.iter().position(|one| one.starts_with("error")).unwrap_or(0);
        ran.error = lines[from..].join("\n").trim().into();
    }
    Ok(ran)
}

/// What `SCRIPT` didn't give to the compiler.
fn refused(file: &Path) -> Option<String> {
    let text = text_of(file)?;
    let (kind, name) = text.split_once('\0')?;
    let name = name.split('\0').next().unwrap_or("");
    Some(match kind {
        "file" => format!("`{name}` isn't an ordinary file"),
        "source" => format!("cargo doesn't say what `{name}` is made from"),
        _ => format!("`holds` doesn't give {name:?} to the compiler: a name with a line break or with `@` in front could mean something else there"),
    })
}

/// Of cargo or the compiler, and whether that's a nightly. If it doesn't say one, whoever uses it hears why. Error: too old.
fn version_of(program: &str, folder: &Path) -> Result<((u32, u32), bool), String> {
    let out = Watched::default().output(tool(program, folder).arg("--version"));
    let text = out.map(|one| String::from_utf8_lossy(&one.stdout).into_owned()).unwrap_or_default();
    let mut parts = text.split([' ', '.']).skip(1).map_while(|one| one.parse().ok());
    let version = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    let is_nightly = ["-nightly", "-dev"].iter().any(|one| text.contains(one));
    if version == (0, 0) || version >= (1, 85) { Ok((version, is_nightly)) } else { Err(format!("`holds` needs Rust 1.85 or later, and this is {}", text.trim())) }
}

fn of_project(root: &Path, kept: &Kept, has_extra: bool) -> Result<Plan, String> {
    let manifest = root.join("Cargo.toml");
    settings::strange_files(root)?;
    let workspace = has_workspace(root);
    let mut name = String::new();
    let of_toolchain = || {
        name = name_of_toolchain(&toolchain(root, Path::new("rustc"), None)?.1);
        Ok(name.clone())
    };
    let settings = settings::of(root, kept, of_toolchain)?.map(|one| (one, name));
    let settings = settings.as_ref();
    // Nearly always it's the usual one, and asking it takes as long as cargo does
    let usual = crate::threads::start({
        let root = root.to_path_buf();
        move || toolchain(&root, Path::new("rustc"), None)
    });
    let mut how = How { release: true, workspace, extra: has_extra };
    let mut used = manifest.clone();
    let mut ran = run_cargo(&manifest, root, kept, &how, settings)?;
    let is_missing = ["no matching package", "offline", "failed to select a version", "lock file"].iter().any(|one| ran.error.contains(one));
    if !ran.is_done && is_missing && let Some(other) = without_unused(root, kept, settings) {
        used = other;
        let second = run_cargo(&used, root, kept, &how, settings)?;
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
    let (left_out, has_more) = settings.map_or((vec![], false), |one| (one.0.left_out.clone(), one.0.has_more));
    // A build script or a macro can read it in any way while it runs. Build scripts tell cargo about it, also if they've put the name together: `cc` does that
    // with `CFLAGS_x86_64-unknown-linux-gnu`. What others read, the compiler says when it has compiled them, see `How::run`
    let told = |name: &str| ran.said.iter().flat_map(|one| one.lines()).any(|one| one.split_once("rerun-if-env-changed=").is_some_and(|one| one.1 == name));
    for name in &left_out {
        let reads = |call: &&Call| read_by_cargo(call).iter().any(|one| says(one, &format!("\"{name}\"")) || call.is_ours && says(one, "env::vars"));
        if let Some(by) = all.iter().find(reads).map(|one| &*one.name).or(told(name).then_some("build.rs")) {
            return Err(reads_left_out(name, by));
        }
    }
    let missing = missing_sources(&ran.sources, &all);
    if !missing.is_empty() && ran.error.is_empty() {
        ran.error = format!("cargo built `{}`, and `holds` couldn't find its call in the plan", missing[0].display());
        ran.is_done = false;
    }
    let rustc = all.iter().find(|one| !one.is_linked).or(all.first()).map_or("rustc".into(), |one| one.rustc.clone());
    let args = all.iter().filter(|one| !one.is_linked).flat_map(|one| std::iter::zip(&one.args, one.args.iter().skip(1)));
    let target = args.clone().find(|one| one.0 == "--target").map(|one| one.1.as_str());
    if let Some(one) = args.clone().filter(|one| one.0 == "--target").find(|one| settings.is_some_and(|all| all.0.no_targets.contains(one.1))) {
        return Err(format!("`.cargo/config.toml` sets `target.{}`, and this gets built for a target of that name. `holds` doesn't let a project do that, and without it the code could mean something else", one.1));
    }
    let (rustc, sysroot, libdir) = match usual.join().unwrap_or(Err("rustc doesn't work".into())) {
        Ok(usual) if target.is_none() && (rustc.as_os_str() == "rustc" || rustc == usual.0) => usual,
        _ => toolchain(root, &rustc, target)?,
    };
    let aborts = |all: &[Call]| all.iter().filter(|one| !one.is_linked).flat_map(|one| &one.args).any(|one| one.ends_with("panic=abort"));
    let mut plan = Plan { base: root.into(), rustc, sysroot, libdir, foreign: foreign(root, kept, &all), always: has_more, has_extra, left_out, trouble: (!ran.is_done).then_some(ran.error), ..Plan::default() };
    if aborts(&all) {
        // Only cargo knows whether a debug build does that, too. Its calls aren't needed for anything else
        let _ = std::fs::rename(kept.join("calls/now"), kept.join("calls/release"));
        how.release = false;
        run_cargo(&used, root, kept, &how, settings)?;
        plan.only_debug_unwinds = !aborts(&calls(kept, |stem| kept.join("calls/now").join(format!("{stem}.call")).is_file()));
        let _ = std::fs::remove_dir_all(kept.join("calls/now"));
        let _ = std::fs::rename(kept.join("calls/release"), kept.join("calls/now"));
    }
    plan.calls = all;
    plan.debug_macros = macros_with(&plan.calls, super::build::says_debug);
    if !plan.left_out.is_empty() {
        plan.asking_macros = macros_with(&plan.calls, asks_for_any);
    }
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
    let ours = plan.calls.iter().flat_map(|one| ["now/", ""].map(|folder| kept.join("calls").join(format!("{folder}{}.call", one.stem)))).filter(|one| one.is_file()).flat_map(|one| [one.with_extension("env"), one]);
    let watched: BTreeSet<String> = watched.into_iter().chain(watched_of(&plan)).chain(ours.map(|one| one.display().to_string())).collect();
    plan.marks = watched.into_iter().map(|one| { let now = mark(&one); (one, now) }).collect();
    Ok(plan)
}

/// The stems of the macros that are made from such a file, or with something that is.
fn macros_with(calls: &[Call], is_such: impl Fn(&Path) -> bool) -> Vec<String> {
    let mut found: FxHashSet<&str> = FxHashSet::default();
    for one in calls {
        if one.uses.iter().any(|one| found.contains(&**one)) || read_by_cargo(one).iter().any(|one| is_such(one)) {
            found.insert(&one.stem);
        }
    }
    calls.iter().filter(|one| one.is_macro() && found.contains(&*one.stem)).map(|one| one.stem.clone()).collect()
}

impl Plan {
    /// Does this crate get to a macro that looks at variables whose names it gets from others? Another crate may have handed the macro on.
    pub fn uses_asking(&self, call: &Call) -> bool {
        let mut all: FxHashSet<&str> = self.asking_macros.iter().map(String::as_str).collect();
        for one in &self.calls {
            let is_user = one.uses.iter().any(|one| all.contains(&**one));
            if std::ptr::eq(one, call) || one.stem == call.stem {
                return is_user;
            }
            all.extend(is_user.then_some(&*one.stem));
        }
        false
    }
}

/// Why there's no answer about this crate.
pub fn reads_left_out(name: &str, by: &str) -> String {
    format!("`.cargo/config.toml` sets `{name}`, and `{by}` reads that while it's compiled. `holds` doesn't let a project set variables for the compiler")
}

fn says(file: &Path, text: &str) -> bool {
    may_say(file, |one| memchr::memmem::find(one, text.as_bytes()).is_some())
}

/// This file without the one place where `clap_derive` looks at a variable by a name that it gets from others. `None`: it isn't that file, or something about it is different.
///
/// The name only comes from three calls in the same file, and there it's written out: `Method::from_env(attr.name.clone(), "CARGO_PKG_VERSION")`. So whoever looks for the name of a variable finds it there
/// (`says`). Read in 4.5.40, 4.6.4 and 4.6.9. It goes by the text and not by the name of the crate, since anybody can call theirs like that. If a later version does it another way, it's again somebody who may
/// ask for any.
fn rest_of_clap(text: &str) -> Option<String> {
    const ASKS: &str = "\n    fn from_env(ident: Ident, env_var: &str) -> Result<Option<Self>, syn::Error> {\n        let mut lit = match env::var(env_var) {\n";
    const CALLS: &str = "from_env(attr.name.clone(), \"";
    // That shows the name, or puts it into an `env!` in the code that it makes. The compiler says itself that it has read that one
    const SHOWS: [&str; 2] = ["`{env_var}`", "LitStr::new(env_var, ident.span())"];
    let is_written_out = |call: &str| call.split_once('"').is_some_and(|(name, rest)| name.bytes().all(|one| one.is_ascii_uppercase() || one == b'_') && rest.starts_with(')'));
    // It's private. So if nothing of this module stands anywhere else, all calls are in here
    let is_alone = !["mod ", "include", "macro_rules"].iter().any(|one| text.contains(one));
    let has_all = text.matches(ASKS).count() == 1 && text.matches("from_env").count() == text.matches(CALLS).count() + 1;
    (is_alone && has_all && text.split(CALLS).skip(1).all(is_written_out)).then(|| SHOWS.iter().fold(text.replace(ASKS, "\n"), |rest, one| rest.replace(one, "")))
}

/// Does somebody look at a variable here whose name doesn't stand there? `env::var(name)`, `.map(env::var_os)`, `env::{self, var}`: everything but `env::var("NAME")`.
/// In C that's `getenv`, and the system has all of them in `environ`.
fn asks_for_any(file: &Path) -> bool {
    let after = |bytes: &[u8], what: &str, asks: &dyn Fn(&[u8]) -> bool| memchr::memmem::find_iter(bytes, what).any(|at| asks(&bytes[at + what.len()..]));
    let has_no_name = |rest: &[u8]| match rest {
        [one, ..] if one.is_ascii_alphanumeric() || *one == b'_' => false,
        _ => rest.trim_ascii_start().strip_prefix(b"(").map_or(!rest.is_empty(), |rest| !rest.trim_ascii_start().starts_with(b"\"")),
    };
    let brings_one = |rest: &[u8]| rest.split(|one| *one == b'}').next().unwrap_or(rest).split(|one| b"{, \n".contains(one)).any(|one| one == b"*" || one == b"as" || one.starts_with(b"var"));
    may_say(file, |bytes| {
        let rest = rest_of_clap(&String::from_utf8_lossy(bytes));
        let bytes = rest.as_ref().map_or(bytes, String::as_bytes);
        ["env::var", "env::var_os", "env::vars", "env::vars_os", "env::*", "env as", "env_var", "getenv", "environ"].iter().any(|what| after(bytes, what, &has_no_name)) || after(bytes, "env::{", &brings_one)
    })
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
    let read = |path: &Path| Some(walk::read(path).ok()?.split(|one| *one == 0).map(|one| String::from_utf8_lossy(one).into_owned()).collect::<Vec<_>>());
    let mut parts = read(path)?.into_iter();
    let (rustc, mut folder, source) = (PathBuf::from(parts.next()?), PathBuf::from(parts.next()?), parts.next()?);
    let mut args: Vec<String> = parts.collect();
    args.pop();
    // Cargo sets some, and so do build scripts
    let is_new = |name: &str, value: &str| {
        let is_own = ["RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "PWD", "OLDPWD", "SHLVL", "_", "CARGO_MAKEFLAGS", "MAKEFLAGS", "CARGO_BUILD_BUILD_DIR", "CARGO_TERM_COLOR", "RUSTUP_AUTO_INSTALL", "RUSTC_ICE"].contains(&name);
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
    // `without_unused` stood in for the real one. Anybody can call a file like that, but only ours lies beside the calls
    if path.starts_with(package.with_file_name("calls")) && let Some(real) = text_of(&package.join("instead-of")) {
        folder = if folder == package { real.clone().into() } else { folder };
        for (name, value) in env.iter_mut().filter(|one| one.0.starts_with("CARGO_MANIFEST_")) {
            *value = if name.ends_with("_PATH") { format!("{real}/Cargo.toml") } else { real.clone() };
        }
        package = real.into();
    }
    let behind = |what: &'static str| std::iter::zip(&args, args.iter().skip(1)).filter(move |one| one.0 == what).map(|one| one.1.as_str());
    Some(Call {
        name: behind("--crate-name").next()?.into(),
        // `SCRIPT` has put that in front of a name that could be something else
        source: folder.join(source.strip_prefix("./").unwrap_or(&source)),
        is_linked: args.iter().any(|one| one.starts_with("--emit=") && one.contains("link")),
        uses: behind("--extern").filter_map(stem_of).map(String::from).collect(),
        is_ours: !is_fetched(&package),
        is_member: env.iter().any(|one| one.0 == "CARGO_PRIMARY_PACKAGE"),
        stem, rustc, folder, package, env, is_used: false,
        args,
    })
}

pub fn home_of_cargo() -> PathBuf {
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
        "+" => stamp_of_all(Path::new(rest)),
        "$" => std::env::var(rest).map_or(0, |one| hash(one.as_bytes()) | 1),
        "*" => {
            let all = std::fs::read_dir(rest).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.join("Cargo.toml").is_file());
            hash(all.map(|one| one.display().to_string()).collect::<BTreeSet<_>>().into_iter().collect::<String>().as_bytes())
        }
        _ => stamp(Path::new(what)),
    }
}

/// Cargo goes through a folder like that, too, if a build script names one. A link can lead into the folder that it's in, so each one counts only once.
fn stamp_of_all(path: &Path) -> u64 {
    let (mut seen, mut todo, mut sum) = (FxHashSet::default(), vec![path.to_path_buf()], 0u64);
    while let Some(path) = todo.pop() {
        sum = sum.wrapping_add(hash(&stamp(&path).to_ne_bytes()));
        let is_new = std::fs::metadata(&path).is_ok_and(|one| one.is_dir() && seen.insert((one.dev(), one.ino())));
        todo.extend(std::fs::read_dir(&path).into_iter().filter(|_| is_new).flatten().flatten().map(|one| one.path()));
        // With `/`, nobody would ever come to an end. Then it's never the same, and cargo has to say whether something has to be done
        if seen.len() + todo.len() > 200_000 {
            return SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |one| one.as_nanos() as u64);
        }
    }
    sum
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
fn without_unused(root: &Path, kept: &Path, settings: Option<&(Settings, String)>) -> Option<PathBuf> {
    let mut command = cargo(root, settings);
    let out = Watched::default().output(command.args(["metadata", "--no-deps", "--offline", "--format-version", "1", "--manifest-path"]).arg(root.join("Cargo.toml"))).ok()?;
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
    text += &profiles_in(&text_of(&manifest)?)?;
    let folder = kept.join("instead");
    std::fs::create_dir_all(&folder).ok()?;
    std::fs::write(folder.join("Cargo.toml"), text).ok()?;
    std::fs::write(folder.join("instead-of"), root.to_str()?).ok()?;
    Some(folder.join("Cargo.toml"))
}

/// What a manifest says about how a release gets built, and cargo doesn't tell that. Nothing: it stands there in a way that nobody here knows.
fn profiles_in(manifest: &str) -> Option<String> {
    let is_profile = |line: &str| line.trim_start_matches(['[', ' ', '\t', '"', '\'']).strip_prefix("profile").is_some_and(|one| one.starts_with(['.', ']', ' ', '\t', '=', '"', '\'']));
    let (mut found, mut is_one, mut is_top, mut text) = (String::new(), false, true, None);
    for line in manifest.lines() {
        // A `[profile.release]` in the middle of a long description is none
        if text.is_none() && line.trim_start().starts_with('[') {
            (is_one, is_top) = (is_profile(line), false);
        } else if text.is_none() && is_top && is_profile(line) {
            return None;
        }
        text = open_behind(line, text);
        found.extend(is_one.then_some([line, "\n"]).into_iter().flatten());
    }
    Some(found)
}

/// The quotes of a text in TOML that goes on in the next line. `open`: those of the one that this line begins in.
fn open_behind(line: &str, mut open: Option<&'static str>) -> Option<&'static str> {
    let mut rest = line;
    while let Some(one) = rest.chars().next() {
        let begins = || ["\"\"\"", "'''", "\"", "'"].into_iter().find(|quotes| rest.starts_with(quotes));
        match open {
            // The last ones close it, and one or two before that belong to the text
            Some(quotes) if rest.starts_with(quotes) => (open, rest) = (None, if quotes.len() == 3 { rest.trim_start_matches(one) } else { &rest[1..] }),
            Some(quotes) if one == '\\' && quotes.starts_with('"') => rest = rest[1..].strip_prefix(|_: char| true).unwrap_or(""),
            None if one == '#' => break,
            None if begins().is_some() => {
                open = begins();
                rest = &rest[open.map_or(0, str::len)..];
            }
            _ => rest = &rest[one.len_utf8()..],
        }
    }
    open.filter(|one| one.len() == 3)
}

/// What cargo has said about each package.
static WORKSPACES: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());

pub fn forget_workspaces() {
    WORKSPACES.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// The folder with the workspace of this package, or its own. Cargo also counts the packages that a member uses by their path, and only the root says how
/// a release gets built.
pub fn workspace_of(package: &Path) -> PathBuf {
    let has = |folder: &Path, word: &str| manifest_of(folder).contains(word);
    // Asking takes some milliseconds
    if has_workspace(package) || !has(package, "workspace") && !package.ancestors().skip(1).any(|one| has(one, "workspace")) {
        return package.into();
    }
    let mut known = WORKSPACES.lock().unwrap_or_else(PoisonError::into_inner);
    let ask = || {
        if settings::is_strange(package) {
            return None;
        }
        let out = Watched::default().output(tool("cargo", package).args(["locate-project", "--workspace", "--message-format", "plain"])).ok()?;
        Path::new(String::from_utf8(out.stdout).ok()?.trim()).parent().filter(|one| one.is_absolute()).map(PathBuf::from)
    };
    known.entry(package.into()).or_insert_with(|| ask().unwrap_or(package.into())).clone()
}

pub fn manifest_of(package: &Path) -> String {
    text_of(&package.join("Cargo.toml")).unwrap_or_default()
}

fn has_workspace(package: &Path) -> bool {
    let is_it = |line: &str| line.trim().strip_prefix('[').is_some_and(|one| one.trim_start().strip_prefix("workspace").is_some_and(|one| one.trim_start().starts_with([']', '.'])));
    manifest_of(package).lines().any(is_it)
}

/// All files of a project that could be Rust's, without those that only a link out of it has. If something gets built from one of these, the compiler says so.
pub fn rust_files(folder: &Path) -> Vec<PathBuf> {
    // A package can have a link into another one of the same project
    let project = folder.ancestors().filter(|one| one.join("Cargo.toml").is_file()).last().unwrap_or(folder);
    let project = std::fs::canonicalize(project).unwrap_or(project.into());
    let is_inside = |one: &PathBuf| !one.is_symlink() || std::fs::canonicalize(one).is_ok_and(|one| one.starts_with(&project));
    let mut all = rust_files_in(folder);
    all.retain(is_inside);
    all
}

fn rust_files_in(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).collect();
    all.sort();
    let is_near = |one: &PathBuf| one.is_dir() && !one.is_symlink() && !one.file_name().is_some_and(|one| one == "target" || one.to_string_lossy().starts_with('.'));
    let inner: Vec<PathBuf> = all.iter().filter(|one| is_near(one)).flat_map(|one| rust_files_in(one)).collect();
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
    use crate::lang::Passing;

    #[test]
    fn a_missing_cargo_call_is_noticed() {
        let reported = vec![PathBuf::from("/p/src/lib.rs"), PathBuf::from("/p/build.rs")];
        let lib = Call { source: PathBuf::from("/p/./src/lib.rs"), ..Call::default() };
        let build = Call { source: PathBuf::from("/p/build.rs"), ..Call::default() };
        assert!(missing_sources(&reported, &[lib.clone(), build]).is_empty());
        assert_eq!(missing_sources(&reported, &[lib]), vec![PathBuf::from("/p/build.rs")]);
    }

    /// What gets through to the compiler, whatever cargo puts in front of it. The last word is the one that could be something else.
    #[test]
    fn no_name_is_an_option_for_the_compiler() {
        let made = Passing::new(&std::env::temp_dir().join("holds-tests"));
        // One folder further in, so that what gets written beside it goes as well
        let at = made.0.canonicalize().unwrap().join("in");
        std::fs::create_dir_all(at.join("calls/now")).unwrap();
        for (file, text) in [("wrap.sh", SCRIPT), ("rustc", "#!/bin/sh\nprintf '%s\\0' \"$@\" > \"${0%/*}/got\"\n")] {
            std::fs::write(at.join(file), text).unwrap();
            std::fs::set_permissions(at.join(file), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let files = ["a.rs", "@a.rs", "-a.rs", "-", "-V", "--test", "@a", "a b", "a\nb.rs", "x.rs"];
        files.iter().for_each(|one| std::fs::write(at.join(one), "").unwrap());
        assert!(Command::new("mkfifo").arg(at.join("pipe")).status().unwrap().success());
        // `who`: the crate that cargo compiles, as it says that itself. Nothing: it doesn't compile any
        let run_for = |who: &str, args: &[&str]| {
            for one in ["got", "calls/refused", "calls/one-1.call", "calls/now/one-1.call"] {
                let _ = std::fs::remove_file(at.join(one));
            }
            let is_done = tool(at.join("wrap.sh"), &at).arg(at.join("rustc")).args(args).env("CARGO_CRATE_NAME", who).stderr(Stdio::null()).status().unwrap().success();
            let all = |file: &str| text_of(&at.join(file)).map(|one| one.split_terminator('\0').map(String::from).collect::<Vec<_>>());
            (is_done, all("got"), all("calls/now/one-1.call").or(all("calls/one-1.call")), refused(&at.join("calls/refused")))
        };
        let run = |args: &[&str]| run_for(args.iter().skip_while(|one| **one != "--crate-name").nth(1).filter(|one| **one != "___").unwrap_or(&""), args);
        let (rustc, folder) = (at.join("rustc").display().to_string(), at.display().to_string());
        // As cargo does it: for a library that only `holds` compiles, and for a macro, where the compiler runs now
        for kind in ["metadata", "link"] {
            for (source, wanted) in files.iter().filter(|one| !one.contains('\n')).map(|one| (*one, if one.starts_with(['-', '@']) { format!("./{one}") } else { one.to_string() })) {
                let emit = format!("--emit=dep-info,{kind}");
                let args = ["--crate-name", "one", source, "--error-format=json", &emit, "-C", "extra-filename=-1", "--cfg", "feature=\"a @b\""];
                let (is_done, got, call, no) = run(&args);
                let args: Vec<String> = args.iter().map(|one| if *one == source { wanted.clone() } else { one.to_string() }).collect();
                let wanted = [vec![rustc.clone(), folder.clone(), wanted], args.clone()].concat();
                assert!(is_done && no.is_none() && call.as_ref() == Some(&wanted) && got == (kind == "link").then_some(args), "{source}: {got:?} {call:?} {no:?}");
            }
        }
        let about = ["--emit=metadata", "-C", "extra-filename=-1"];
        for (args, why) in [
            (vec!["--crate-name", "one", "a\nb.rs", "--error-format=json"], "a\\nb.rs"), (vec!["--crate-name", "one", "pipe", "--error-format=json"], "pipe` isn't an ordinary file"), (vec!["--crate-name", "one", "--edition", "--error-format=json"], "doesn't say what `one`"),
            (vec!["--crate-name", "one", "a.rs", "--error-format=json", "--cfg", "@a"], "\"@a\""), (vec!["--crate-name", "one", "a.rs", "--error-format=json", "@a", "--test"], "\"@a\""), (vec!["--crate-name", "@a", "a.rs", "--error-format=json"], "\"@a\""),
            (vec!["@a", "--crate-name", "one", "a.rs", "--error-format=json"], "\"@a\""), (vec!["--crate-name", "___", "--print=cfg", "@a"], "\"@a\""), (vec!["--crate-name", "___", "@a", "--error-format=json", "@a"], "\"@a\""),
            // Cargo says the name first. Another one further back is somebody else's
            (vec!["--crate-name", "one", "a.rs", "--error-format=json", "--cfg", "--crate-name", "--cfg", "@a"], "\"@a\""),
        ] {
            let (is_done, got, call, no) = run(&[&args[..], &about].concat());
            assert!(!is_done && got.is_none() && call.is_none() && no.as_ref().is_some_and(|no| no.contains(why)), "{args:?}: {got:?} {call:?} {no:?}");
        }
        // It only asks for something, or the name leads out of the folder, and nothing may be written there
        for args in [&["-vV"][..], &["-", "--crate-name", "___", "--print=file-names"], &["--crate-name", "../one", "a.rs", "--error-format=json", "--emit=link"], &["--crate-name", "../../one", "a.rs", "--error-format=json", "--emit=metadata"], &["--crate-name", "one", "a b"]] {
            let (is_done, got, call, no) = run(args);
            assert!(is_done && call.is_none() && no.is_none() && got.is_some_and(|got| got == args), "{args:?}");
        }
        // Build scripts and macros have this program from cargo, too. What they ask the compiler gets its real answer, whatever it looks like
        for args in [
            &["--crate-name", "one", "--crate-type=lib", "--out-dir", ".", "--emit=llvm-ir", "-"][..], &["--crate-name", "one", "--emit=metadata", "a.rs"], &["--crate-name", "one", "-", "--error-format=json", "--emit=link"],
            &["--crate-name", "one", "pipe", "--emit=metadata", "-C", "extra-filename=-1"], &["@a", "--crate-name", "one", "--emit=metadata"], &["@a"],
            &["@a", "--error-format=json"], &["-", "--error-format=json", "--emit=metadata"],
        ] {
            for who in ["", "two"] {
                let (is_done, got, call, no) = run_for(who, args);
                assert!(is_done && call.is_none() && no.is_none() && got.as_ref().is_some_and(|got| got == args), "{who} {args:?}: {got:?} {call:?} {no:?}");
            }
        }
        assert!(["calls/one.call", "calls/now/one.call", "one.call", "../one.call"].iter().all(|one| !at.join(one).exists()));
        let (_, got, ..) = run(&["-Zallow-features=more", "-vV"]);
        assert_eq!(got, Some(vec!["-vV".to_string()]));
    }

    #[test]
    fn only_real_profiles_count() {
        let all = "[package]\ndescription = \"\"\"\n[profile.release]\npanic = \"abort\"\n\"\"\"\"\n[profile.release] # \"\"\"\nlto = true\n[lib]\nname = \"'''\"\n[profile.dev]\nopt-level = 1\n";
        assert_eq!(profiles_in(all).as_deref(), Some("[profile.release] # \"\"\"\nlto = true\n[profile.dev]\nopt-level = 1\n"));
        for none in [
            "a = \"\"\" '''\n[profile.release]\n''' \\\"\"\"\n[profile.dev]\n\"\"\"\n", "a = '''\n[profile.release]\n\\\"\"\"\n[profile.dev]\n'''\n", "a = '\\' # '\nb = \"\"\"\"\"\"\nc = \"\"\"\"\"\n[profile]\n\"\"\"\n", "profiles = 1\n[profile-x]\n",
            "a = \"\"\"x\"\"\"\" # \"\"\"\nb = \"\\\"\"\nc = \"\"\"\n[profile.x]\n\"\"\"\n",
        ] {
            assert_eq!(profiles_in(none).as_deref(), Some(""), "{none}");
        }
        for ours in ["[ profile . release ]\npanic = \"abort\"\n", "  [\"profile\".release]\n", "[profile]\nrelease.lto = true\n"] {
            assert_eq!(profiles_in(ours).as_deref(), Some(ours));
        }
        // Here it's whatever comes first, and then nobody gets an answer
        assert_eq!([profiles_in("profile.release.lto = true\n[package]\n"), profiles_in("\"profile\" = { release = { lto = true } }\n")], [None, None]);
        assert_eq!(profiles_in("[package]\nprofile.release.lto = true\n").as_deref(), Some(""));
    }

    #[test]
    fn who_looks_at_any_variable_is_noticed() {
        let made = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let asks = |text: &str| {
            std::fs::write(made.0.join("a.rs"), text).unwrap();
            asks_for_any(&made.0.join("a.rs"))
        };
        for text in ["std::env::var(name)", "env::var_os (\n  &name)", "all.map(env::var)", "all.map(std::env::var_os);", "tracked::env_var(name)", "env::var(format!(\"{a}\"))", "use std::env::{self, var};",
            "use std::{fmt, env::{\n    current_dir,\n    var_os as of,\n}};", "use std::env::var as of;", "use std::env::*;", "use std::env as e;", "use std::{env::{self as e}};", "getenv(name.as_ptr())", "fn getenv(name: *const c_char)", "read(\"/proc/self/environ\")", "env::vars().find(is_its)", "env::var::<&str>(name)"] {
            assert!(asks(text), "{text}");
        }
        for text in ["env::var(\"A\")", "env::var_os( \"A\" )", "std::env::vars_of(x)", "", "env::var", "use std::env::{self, current_dir, VarError}; env::var(\"A\")", "use std::env;", "env::args()", "// the environment"] {
            assert!(!asks(text), "{text}");
        }
    }

    /// `clap_derive` has the name in a variable, and it only gets there from calls that have it written out. Everybody with `clap` and `[env]` in cargo's settings got no answer because of that.
    #[test]
    fn clap_only_asks_for_what_stands_there() {
        let made = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let asks = |text: &str| {
            std::fs::write(made.0.join("a.rs"), text).unwrap();
            asks_for_any(&made.0.join("a.rs"))
        };
        let clap = r#"use std::env;
impl Item {
    fn push(&mut self) {
        Method::from_env(attr.name.clone(), "CARGO_PKG_DESCRIPTION")?;
        if let Some(method) = Method::from_env(attr.name.clone(), "CARGO_PKG_VERSION")? {}
    }
}
impl Method {
    fn from_env(ident: Ident, env_var: &str) -> Result<Option<Self>, syn::Error> {
        let mut lit = match env::var(env_var) {
            Ok(val) => LitStr::new(&val, ident.span()),
            Err(_) => abort!(ident, "{note}", note = format_args!("`{env_var}` environment variable is not set")),
        };
        let env_var_lit = LitStr::new(env_var, ident.span());
        Ok(Some(Self::new(ident, quote!({ let _ = ::core::env!(#env_var_lit); #lit }))))
    }
}
"#;
        assert!(!asks(clap));
        let second = "Method::from_env(attr.name.clone(), \"CARGO_PKG_VERSION\")?";
        for (old, new) in [
            // Somebody hands in a name that isn't written out
            (second, "Method::from_env(attr.name.clone(), &attr.text)?"), (second, "Method::from_env(attr.name.clone(), \"A\".max(&attr.text))?"), (second, "attr.all().map(Method::from_env)"), (second, "Method::from_env(name, \"A\")?"),
            // Others may call it
            ("    fn from_env", "    pub(crate) fn from_env"), ("use std::env;", "use std::env;\nmod more;"), ("use std::env;", "use std::env;\ninclude!(\"more.rs\");"),
            // It looks at more than that
            ("use std::env;", "use std::env;\nfn more(name: &str) { env::var(name); }"), ("let env_var_lit", "env::var_os(ident); let env_var_lit"), ("let env_var_lit", "tracked::env_var(ident); let env_var_lit"),
            ("match env::var(env_var)", "match env::var(env_var.to_uppercase())"),
        ] {
            assert!(clap.contains(old) && asks(&clap.replace(old, new)), "{new}");
        }
    }
}

/// What a look has used stays, and what's from today. Everything else goes, and nothing that isn't there for a crate.
#[test]
fn what_no_build_uses_goes_after_a_day() {
    let top = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
    let all = [
        ("ir/a-1/pieces", true), ("ir/a-1.key", true), ("ir/a-1.about", true), ("ir/a-1+debug.key", false), ("ir/b-2+lines.key", true), ("ir/b-2.cfg", true), ("ir/b-2.key", false), ("ir/b-2/args", false), ("ir/old-3/pieces", false), ("ir/old-3.about", false),
        ("made/liba-1.rmeta", true), ("made/libold-3.rmeta", false), ("made+debug/libb-2.rmeta", true), ("inc/b-2+lines/x", true), ("inc/b-2/x", false), ("copy/b-2/src/lib.rs", true), ("copy/a-1/src/lib.rs", false), ("target/old-3", true), ("ir/new-4.key", true),
    ];
    for (file, _) in all {
        let file = top.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "").unwrap();
    }
    for file in ["ir", "inc", "copy", "made", "made+debug"].iter().flat_map(|one| std::fs::read_dir(top.0.join(one)).unwrap()).map(|one| one.unwrap().path()).filter(|one| !one.ends_with("new-4.key")) {
        File::open(file).unwrap().set_modified(SystemTime::now() - DAY - Duration::from_secs(60)).unwrap();
    }
    Kept { folder: top.0.clone(), lock: &None, used: Mutex::new(["a-1", "b-2+lines"].map(String::from).into_iter().collect()) }.tidy();
    for (file, stays) in all {
        assert_eq!(top.0.join(file).exists(), stays, "{file}");
    }
}
