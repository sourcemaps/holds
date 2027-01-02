//! Which files belong to a project and with which options they're compiled, and the compiler, which also says where everything stands in them.
//! Nothing gets fetched, and no target of a project runs.

use super::*;
use rustc_hash::FxHasher;
use serde_json::{Value, json};
use std::hash::Hasher;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub struct Sdk {
    pub dotnet: PathBuf,
    /// The compiler, with a `FSharp.Core.dll` of its own.
    pub fsharp: PathBuf,
    /// The package that a build takes `FSharp.Core.dll` out of.
    pub packed: Option<PathBuf>,
    /// What programs get compiled against, and what they run with.
    pub refs: PathBuf,
    pub runtime: PathBuf,
    /// So long MSBuild may take for one answer, and how often it had none by then, for all that somebody looks at with this one.
    pub seconds: u64,
    pub late: Arc<AtomicUsize>,
    /// The folder for what's kept, if somebody has found it already.
    pub kept: Option<PathBuf>,
}

/// A project that the compiler or MSBuild never gets through with can be anybody's mistake. But whoever has a hundred of them gets no answer before tomorrow,
/// so after this many nobody tries the others.
pub const MOST_LATE: usize = 2;

impl Sdk {
    pub fn find() -> Result<Sdk, String> {
        let on_path = std::env::var_os("PATH").and_then(|all| std::env::split_paths(&all).filter(|one| one.is_absolute()).find_map(|one| Some(one.join(DOTNET).canonicalize().ok()?.parent()?.to_path_buf())));
        let named = std::env::var_os("DOTNET_ROOT").map(PathBuf::from);
        let on_path = on_path.filter(|one| named.as_ref().is_none_or(|named| real(named) != *one));
        Self::among(named.into_iter().chain(on_path).collect())
    }

    /// The first folder with an SDK of `TRIED`, also if there's a newer one beside it. `Worker.fs` is written for the F# compiler of that one, and the older ones have other names in it.
    pub fn among(roots: Vec<PathBuf>) -> Result<Sdk, String> {
        let all: Vec<(&PathBuf, PathBuf)> = roots.iter().filter_map(|one| Some((one, newest_sdk(one)?))).collect();
        let Some((root, sdk)) = all.iter().find(|one| is_tried(&one.1)) else {
            let there = all.iter().map(|one| format!("in {} there's only {}", one.0.display(), one.1.file_name().unwrap_or_default().to_string_lossy())).collect::<Vec<_>>().join(", and ");
            let there = if there.is_empty() { "there's none: neither `DOTNET_ROOT` nor the path leads to one".into() } else { there };
            return Err(format!("F# needs the .NET SDK {TRIED} or any of its updates here, also for projects with an older `TargetFramework`. This version of `holds` has only been tried with .NET {TRIED}, and {there}. It's at https://dotnet.microsoft.com/download"));
        };
        let missing = |what: &str| format!("the .NET SDK in {} has no {what}", root.display());
        let refs = newest(&root.join("packs/Microsoft.NETCore.App.Ref"), is_tried).and_then(|one| newest(&one.join("ref"), |_| true)).ok_or_else(|| missing("packs/Microsoft.NETCore.App.Ref"))?;
        let runtime = newest(&root.join("shared/Microsoft.NETCore.App"), |one| is_tried(one) && one.join("System.Private.CoreLib.dll").is_file()).ok_or_else(|| missing("shared/Microsoft.NETCore.App"))?;
        let fsharp = sdk.join("FSharp");
        let packed = newest(&fsharp.join("library-packs"), |one| one.file_name().is_some_and(|one| one.to_string_lossy().starts_with("FSharp.Core.")) && one.extension().is_some_and(|one| one == "nupkg"));
        Ok(Sdk { dotnet: root.join(DOTNET), fsharp, packed, refs, runtime, seconds: 40, late: Arc::default(), kept: None })
    }

    /// What's there to compile against, and what runs then.
    pub fn framework(&self, name: &str) -> Option<(Vec<PathBuf>, Vec<PathBuf>)> {
        let root = self.dotnet.parent().filter(|_| name.chars().all(|one| one.is_alphanumeric() || one == '.') && !name.contains(".."))?;
        let refs = newest(&root.join(format!("packs/{name}.Ref")), is_tried).and_then(|one| newest(&one.join("ref"), |_| true))?;
        Some((dlls(&refs), dlls(&newest(&root.join("shared").join(name), is_tried)?)))
    }

    /// The number of the .NET that programs run with, such as 10.
    fn version(&self) -> u32 {
        numbers(&self.runtime).first().copied().unwrap_or(0)
    }

    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.dotnet);
        command.env("DOTNET_CLI_TELEMETRY_OPTOUT", "1").env("DOTNET_NOLOGO", "1").env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1").env("DOTNET_CLI_UI_LANGUAGE", "en");
        // It never runs long enough to win back what it costs to watch itself, and one heap for each processor takes a third longer to begin with
        command.env("DOTNET_TieredPGO", "0").env("DOTNET_GCHeapCount", "4");
        // Whoever gets stopped would leave the ways in for a debugger behind in the temporary folder
        command.env("DOTNET_EnableDiagnostics", "0");
        command
    }
}

const DOTNET: &str = if cfg!(windows) { "dotnet.exe" } else { "dotnet" };
/// The rules for .NET's functions were written for this one. If a function does more in a newer one, nobody here would notice.
const TRIED: u32 = 10;

/// `10.0.405` as its numbers, so that 10 comes after 9.
fn numbers(path: &Path) -> Vec<u32> {
    path.file_name().unwrap_or_default().to_string_lossy().split(|one: char| !one.is_ascii_digit()).filter_map(|one| one.parse().ok()).collect()
}

fn is_tried(folder: &Path) -> bool {
    numbers(folder).first() == Some(&TRIED)
}

/// The newest one that has been tried, or else the newest of all, so that somebody can say what's there.
fn newest_sdk(root: &Path) -> Option<PathBuf> {
    let has_fsharp = |one: &Path| one.join("FSharp/fsc.dll").is_file();
    newest(&root.join("sdk"), |one| is_tried(one) && has_fsharp(one)).or_else(|| newest(&root.join("sdk"), has_fsharp))
}

fn newest(folder: &Path, is_good: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|one| one.path()).filter(|one| is_good(one)).max_by_key(|one| numbers(one))
}

pub fn dlls(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.extension().is_some_and(|one| one == "dll")).collect();
    all.sort();
    all
}

pub fn trouble(file: impl Into<Text>, line: u32, what: impl Into<String>) -> Trouble {
    Trouble { file: file.into(), line, what: what.into(), is_note: false }
}

/// A link counts if what it leads to is in there as well: nobody here goes looking for projects outside of the folder that somebody asked about.
pub fn project_files(folder: &Path) -> Vec<PathBuf> {
    // What's no ordinary file is for whoever reads it to tell
    let is_in = |one: &Path| one.exists() && !one.is_dir() && (!one.is_symlink() || real(one).starts_with(real(folder)));
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.extension().is_some_and(|one| one == "fsproj") && is_in(one)).collect();
    all.sort();
    all
}

#[derive(Default, Debug)]
pub struct Plan {
    /// What gets compiled, in this order.
    pub files: Vec<PathBuf>,
    /// Source files that nobody can read, and why. All those behind the first one only get read: what they mean can depend on it.
    pub unread: Vec<(PathBuf, String)>,
    pub behind: Vec<PathBuf>,
    pub args: Vec<String>,
    pub core: Core,
    /// What it's compiled against, besides that one and .NET itself.
    pub others: Vec<PathBuf>,
    /// What runs instead of those with the same names, or is only there when it runs.
    pub runs: Vec<PathBuf>,
    /// What comes with .NET and only counts for who asks for it, such as ASP.NET.
    pub extras: Vec<PathBuf>,
    pub troubles: Vec<Trouble>,
    /// The project file, or the script.
    pub file: PathBuf,
    /// What others call it, for `InternalsVisibleTo`.
    pub name: String,
    /// What it's built for, such as `net8.0`, and whether the project says several.
    pub target: String,
    pub has_several: bool,
    /// Built as `dotnet build -c Release` does it, and not as `dotnet build`.
    pub is_release: bool,
    /// This target can't really be built here, so an error may only come from that.
    pub is_foreign: bool,
    /// Whom the project file itself calls a friend.
    pub friends: Vec<String>,
    /// The other projects that it leans on: their places in `Plans::all`. They get compiled one by one, as a build does it.
    pub leans: Vec<usize>,
    /// The ones that it runs with. They can be built for something else than those that it gets compiled against.
    pub meets: Vec<usize>,
    /// The files of all those that it leans on, and of those that they lean on.
    pub leaned: Vec<PathBuf>,
    /// It says itself how another project gets built for it, and nobody here does it in that way. So who knows what that one does there.
    pub odd: Option<String>,
    /// A build compiles something for it that nobody here knows, and that can do anything. Why.
    pub hidden: Option<String>,
    /// It's only there so that another one can be compiled. A program brings another build of it along.
    pub is_only_read: bool,
    /// Projects and libraries in F# of which another build runs than the one that it gets compiled against. In `Release`, small functions get copied out of
    /// that one, so nobody can say which of the two bodies runs.
    pub blurred: Vec<String>,
    /// Which one of `Plans::sets` it runs with, and who brings that along if it's there for several.
    pub set: usize,
    pub whose: Option<String>,
}

/// Which `FSharp.Core` a project gets. The one beside the compiler is made for any .NET, so it lacks what only newer ones can do: with that one, `use` in a `task` closes nothing
/// that wants to be closed with a `DisposeAsync`, and a project that does this has errors that no build shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Core {
    /// The compiler's own. A script runs with that one.
    #[default]
    Own,
    /// The one that the SDK gives to every project, out of a package with one for each of several frameworks: those that fit, and the best one first.
    Packed(Vec<String>),
    /// What `dotnet restore` has found for it.
    File(PathBuf),
}

/// What of .NET a compiler only calls where a constant is set. `handover/dotnet/conditional.fs` lists it.
const CONDITIONAL: [(&str, &[&str]); 4] = [("Debug", &["DEBUG"]), ("Contract", &["DEBUG", "CONTRACTS_FULL"]), ("Trace", &["TRACE"]), ("TraceSource", &["TRACE"])];

impl Plan {
    /// Nothing in it can tell the two apart, so it's the same thing again.
    fn is_like(&self, other: &Plan) -> bool {
        let split = |one: &Plan| -> (FxHashSet<String>, Vec<String>) {
            let (constants, others) = one.args.iter().cloned().partition::<Vec<_>, _>(|one| one.starts_with("--define:"));
            (constants.iter().filter_map(|one| one.split_once(':')).map(|one| one.1.to_string()).collect(), others)
        };
        let ((mine, args), (its, its_args)) = (split(self), split(other));
        let is_same = (&self.file, &self.files, &self.name, &self.friends) == (&other.file, &other.files, &other.name, &other.friends) && args == its_args;
        let has_same = [(&self.others, &other.others), (&self.runs, &other.runs), (&self.extras, &other.extras)].iter().all(|(mine, its)| mine.len() == its.len() && std::iter::zip(*mine, *its).all(|one| is_same_file(one.0, one.1)));
        is_same && has_same && !self.asks_for(&mine.symmetric_difference(&its).map(|one| &**one).collect())
    }

    /// Is there an `#if` with one of these constants, or something that only gets called where one is set?
    fn asks_for(&self, constants: &FxHashSet<&str>) -> bool {
        if constants.is_empty() {
            return false;
        }
        let Ok(texts) = self.files.iter().map(|one| contents(one)).collect::<Result<Vec<_>, _>>() else { return true };
        let texts: Vec<_> = texts.iter().map(|one| String::from_utf8_lossy(one)).collect();
        let words = |text: &str, is_it: &dyn Fn(&str) -> bool| text.split(|one: char| !one.is_alphanumeric() && one != '_').any(is_it);
        let has = |is_it: &dyn Fn(&str) -> bool| texts.iter().any(|one| words(one, is_it));
        let in_line = |one: &str| one.starts_with("#if") || one.starts_with("#elif");
        // Which constant an attribute names can be put together somewhere else, so nobody looks for that
        let is_conditional = |one: &str| one == "Conditional" || one == "ConditionalAttribute";
        texts.iter().any(|one| one.lines().map(str::trim_start).filter(|one| in_line(one)).any(|one| words(one, &|one| constants.contains(one))))
            || has(&is_conditional)
            || self.leaned.iter().any(|one| contents(one).map_or(true, |one| words(&String::from_utf8_lossy(&one), &is_conditional)))
            || has(&|one| one == "Diagnostics") && CONDITIONAL.iter().any(|(class, all)| all.iter().any(|one| constants.contains(one)) && has(&|one| one == *class))
            || self.others.iter().any(|one| conditions(one).iter().any(|one| constants.contains(&**one)))
    }

    /// The compiler takes 5 seconds for each million bytes of zeros, and a file with a hole in it says that it has any number of those.
    fn without_unread(mut self) -> Plan {
        let Some(at) = self.files.iter().position(|one| why_unread(one).is_some()) else { return self };
        let (unread, behind) = self.files.split_off(at).into_iter().partition(|one| why_unread(one).is_some());
        self.behind = behind;
        self.unread = unread.into_iter().filter_map(|one: PathBuf| Some((one.clone(), why_unread(&one)?))).collect();
        self.args.iter_mut().filter(|one| **one == "--target:exe").for_each(|one| *one = "--target:library".into());
        self
    }

    /// All its source files, also those that nobody compiles now.
    pub fn sources(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.iter().chain(self.unread.iter().map(|one| &one.0)).chain(&self.behind)
    }

    /// How it's built, if that's not the only way.
    pub fn way(&self) -> String {
        let target = if self.has_several { format!(" for {}", self.target) } else { String::new() };
        let whose = self.whose.as_ref().map(|one| format!(" with the packages of {one}")).unwrap_or_default();
        target + if self.is_release { " in Release" } else { "" } + &whose
    }

    pub fn shown(&self) -> String {
        self.name.clone() + &self.way()
    }

    /// The libraries that are there when it runs, by their names.
    fn brings(&self) -> FxHashMap<String, PathBuf> {
        self.others.iter().chain(&self.runs).map(|one| (one.file_stem().unwrap_or_default().to_string_lossy().into_owned(), one.clone())).collect()
    }
}

fn is_same_file(one: &Path, other: &Path) -> bool {
    one == other || one.file_name() == other.file_name() && bytes(one).ok().is_some_and(|one| bytes(other).is_ok_and(|other| one == other))
}

fn has_words(file: &Path, words: &[u8]) -> bool {
    bytes(file).is_ok_and(|one| one.windows(words.len()).any(|one| one == words))
}

/// The constants without which nobody calls one of the functions that a library has for others.
fn conditions(file: &Path) -> Vec<String> {
    const NAME: &[u8] = b"ConditionalAttribute";
    let Some(all) = Some(file).filter(|one| has_words(one, NAME)).and_then(|one| library(one).ok()) else { return vec![] };
    let mut found = vec![];
    for row in 1..=all.rows(meta::ATTRIBUTE) {
        let (on, by) = (all.cell(meta::ATTRIBUTE, row, 0), all.cell(meta::ATTRIBUTE, row, 1));
        let class = if by >> 24 == meta::MEMBER_REF { all.cell(meta::MEMBER_REF, by & 0xFF_FFFF, 0) } else { 0 };
        let is_it = class >> 24 == meta::TYPE_REF && all.name(meta::TYPE_REF, class & 0xFF_FFFF, 1).as_bytes() == NAME;
        // Private ones are its own business, but one that's `internal` can be for friends too
        if is_it && on >> 24 == meta::METHOD && all.cell(meta::METHOD, on & 0xFF_FFFF, 2) & 7 >= 3 && let [1, 0, long, rest @ ..] = all.blob(meta::ATTRIBUTE, row, 2) {
            found.extend(rest.get(..*long as usize).map(|one| String::from_utf8_lossy(one).into_owned()));
        }
    }
    found
}

/// What a project file says, as MSBuild would answer it.
#[derive(Default, Debug, Clone)]
struct Said {
    /// All that it's built for. This is what it says for the first one.
    targets: Vec<String>,
    is_release: bool,
    values: Vec<(String, String)>,
    files: Vec<PathBuf>,
    dlls: Vec<PathBuf>,
    projects: Vec<PathBuf>,
    /// Those of them in F#, where they really lie. `with_leans` looks for them.
    leans: Vec<PathBuf>,
    /// See `Plan::odd` and `Plan::hidden`.
    odd: Option<String>,
    hidden: Option<String>,
    /// What a build runs before the compiler, and nobody runs it here.
    runs: Vec<String>,
    packages: Vec<String>,
    /// Such as `Microsoft.AspNetCore.App`.
    frameworks: Vec<String>,
    friends: Vec<String>,
}

impl Said {
    fn value(&self, name: &str) -> &str {
        self.values.iter().rev().find(|one| one.0 == name).map_or("", |one| &one.1)
    }

    fn with_leans(mut self) -> Arc<Said> {
        self.leans = self.projects.iter().filter(|one| one.extension().is_some_and(|one| one == "fsproj")).filter_map(|one| one.canonicalize().ok()).collect();
        Arc::new(self)
    }

    fn is_program(&self) -> bool {
        ["Exe", "WinExe"].iter().any(|one| one.eq_ignore_ascii_case(self.value("OutputType")))
    }
}

/// What only scripts have.
pub const INTERACTIVE: &str = "FSharp.Compiler.Interactive.Settings.dll";

/// Everything that has to be compiled for a project.
#[derive(Default, Debug)]
pub struct Plans {
    pub folder: PathBuf,
    /// Each project behind those that it leans on.
    pub all: Vec<Plan>,
    /// So many of them are what this folder is about. The others are only there because they compile some of the same files.
    pub many: usize,
    pub troubles: Vec<Trouble>,
    /// Nobody else uses any of it.
    pub is_program: bool,
    /// Libraries that run together, by their names. Two builds can have different ones of the same name, and those stay apart.
    pub sets: Vec<FxHashMap<String, PathBuf>>,
}

/// Mostly, that's one project with those that it leans on. But a file can also belong to several ones, and each makes something of its own out of it.
pub fn plan(root: &Path, sdk: &Sdk) -> Result<Plans, Trouble> {
    if !root.is_dir() {
        let is_script = root.extension().is_some_and(|one| one == "fsx");
        let kind = if is_script { "--target:library" } else { "--target:lone" };
        let names = if is_script { &["INTERACTIVE"][..] } else { &["DEBUG", "TRACE"] };
        let args = [kind.to_string()].into_iter().chain(names.iter().map(|one| format!("--define:{one}"))).collect();
        // `fsi.CommandLineArgs`
        let others = Some(sdk.fsharp.join(INTERACTIVE)).filter(|one| is_script && one.exists()).into_iter().collect();
        let folder = PathBuf::from(root.parent().unwrap_or(root));
        let core = if is_script { Core::Own } else { Core::Packed(Target { kind: Kind::Net, version: vec![sdk.version(), 0], platform: String::new() }.cores(sdk)) };
        let make = |args, others, is_release| Plan { files: vec![root.into()], args, core: core.clone(), others, file: root.into(), name: "program".into(), is_release, ..Plan::default() }.without_unread();
        let mut all = vec![make(args, others, false)];
        let release = make(vec![kind.into(), "--define:RELEASE".into(), "--define:TRACE".into()], vec![], true);
        all.extend(Some(release).filter(|one| !is_script && !one.is_like(&all[0])));
        return Ok(Plans { folder, many: all.len(), all, troubles: vec![], is_program: is_script, sets: vec![] });
    }
    let mut plans = Plans { folder: root.into(), is_program: true, ..Plans::default() };
    let mut firsts = project_files(root);
    let mut leads: Vec<usize> = vec![];
    let mut at = 0;
    'projects: while at < firsts.len() || plans.many == 0 {
        let Some(file) = firsts.get(at).cloned() else {
            plans.many = plans.all.len();
            let files: FxHashSet<PathBuf> = plans.all.iter().flat_map(Plan::sources).map(|one| real(one)).collect();
            let known: Vec<PathBuf> = plans.all.iter().map(|one| real(&one.file)).collect();
            let (linking, not_asked) = links::linking(root, &files, Some(sdk));
            firsts.extend(linking.into_iter().filter(|one| !known.contains(&real(one))));
            plans.troubles.extend(not_asked.map(|why| Trouble { is_note: true, ..trouble("", 0, why) }));
            if firsts.is_empty() {
                return Err(trouble("", 0, format!("{}: there's no .fsproj", root.display())));
            }
            if plans.many == 0 {
                plans.many = usize::MAX;
            }
            continue;
        };
        at += 1;
        let failed = |what: String| trouble(shown(&file, root), 0, what);
        // One that nobody can read only takes its own answers along. It can use any of the others
        let left_out = |plans: &mut Plans, why: Trouble| {
            plans.is_program = false;
            plans.troubles.push(Trouble { is_note: plans.many != 0, ..why });
        };
        let (targets, ways) = match ways(&file, sdk) {
            Ok(both) => both,
            Err(why) => {
                left_out(&mut plans, failed(why));
                continue;
            }
        };
        for (at, said) in ways.into_iter().enumerate() {
            let (target, is_release) = (&targets[at % targets.len()], said.is_release);
            plans.is_program &= said.is_program();
            let lead = match plans.add(root, sdk, &file, said) {
                Ok(lead) => lead,
                Err(why) => {
                    left_out(&mut plans, why);
                    continue 'projects;
                }
            };
            if !leads.contains(&lead) {
                plans.all[lead].is_foreign = at > 0 && Target::read(target).is_none_or(|one| one.kind != Kind::Net || !one.platform.is_empty() || one.version[0] > sdk.version());
                leads.push(lead);
            }
            if !is_release && Target::read(target).is_some_and(|one| one.kind == Kind::Framework) {
                let what = format!("for {target}, nobody here looks at what the .NET Framework of Windows does. What .NET {} does counts instead", sdk.version());
                plans.troubles.push(Trouble { is_note: true, ..failed(what) });
            }
        }
    }
    plans.many = plans.many.min(plans.all.len());
    if plans.all.is_empty() {
        let why = plans.troubles.into_iter().next().unwrap_or_else(|| trouble("", 0, "nobody could read any project"));
        return Err(Trouble { is_note: false, ..why });
    }
    Ok(plans)
}

/// All targets of a project, and what it says for each: first those in `Debug`, then the same ones in `Release`. Something in there can be different in `Release`,
/// and only MSBuild knows. So it gets asked for everything, and what's the same counts once.
fn ways(file: &Path, sdk: &Sdk) -> Result<(Vec<String>, Vec<Said>), String> {
    let nobody = || Err("nobody could read it".into());
    let (first, release) = std::thread::scope(|all| {
        let release = all.spawn(|| read(file, sdk, true));
        (read(file, sdk, false), release.join().unwrap_or_else(|_| nobody()))
    });
    let (first, release) = (first?, release?);
    let targets = first.targets.clone();
    let others: Vec<(&String, bool)> = [false, true].iter().flat_map(|is_release| targets.iter().skip(1).map(|one| (one, *is_release))).collect();
    let others = at_once(&others, EACH, |one| ask(file, "", sdk, Some(one.0), one.1));
    let mut all: Vec<Said> = others.into_iter().map(|one| one.unwrap_or_else(nobody)).collect::<Result<_, _>>()?;
    all.insert(targets.len() - 1, release);
    all.insert(0, first);
    Ok((targets, all))
}

/// So many questions go to MSBuild at the same time. Each one is a program with 60 MB or more, and a project can have as many targets as it likes, and lean on as many others.
fn most_at_once() -> usize {
    std::thread::available_parallelism().map_or(2, |one| one.get()).clamp(2, 8)
}

/// Whoever asks about a project wants its values, and its files as MSBuild has put them together.
const EACH: usize = 2;

/// Asks about all of them, a few at a time. `each`: how many programs one question starts that run at the same time.
pub fn at_once<T: Sync, R: Send>(all: &[T], each: usize, ask: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let some = || {
        let one = || {
            let at = next.fetch_add(1, Ordering::Relaxed);
            Some((at, ask(all.get(at)?)))
        };
        std::iter::from_fn(one).collect::<Vec<_>>()
    };
    let mut found: Vec<Option<R>> = all.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let busy: Vec<_> = (0..(most_at_once() / each).min(all.len())).map(|_| scope.spawn(some)).collect();
        busy.into_iter().flat_map(|one| one.join().unwrap_or_default()).for_each(|(at, what)| found[at] = Some(what));
    });
    found
}

impl Plans {
    /// Adds a project with all that it leans on, and says where it is.
    fn add(&mut self, root: &Path, sdk: &Sdk, file: &Path, said: Said) -> Result<usize, Trouble> {
        let all = gather(file, said, sdk).map_err(|one| trouble(shown(file, root), 0, one))?;
        let mut plans = vec![];
        for one in &all {
            let mut plan = one_plan(root, sdk, &one.file, &one.said, &one.leans.iter().map(|at| &all[*at]).collect::<Vec<_>>())?;
            plan.is_only_read = one.is_only_read;
            plans.push(plan);
        }
        let set = self.set_for(plans.last().map(Plan::brings).unwrap_or_default());
        let lead = plans.last().map(Plan::shown).unwrap_or_default();
        let mut places: Vec<usize> = vec![];
        for (mut plan, one) in plans.into_iter().zip(&all) {
            let placed = |all: &[usize]| {
                let mut all: Vec<usize> = all.iter().map(|at| places[*at]).collect();
                all.sort();
                all.dedup();
                all
            };
            (plan.leans, plan.meets, plan.set) = (placed(&one.leans), placed(&one.meets), set);
            plan.leaned = plan.leans.iter().map(|at| &self.all[*at]).flat_map(|one| one.sources().chain(&one.leaned)).cloned().collect();
            plan.leaned.sort();
            plan.leaned.dedup();
            plan.odd = one.said.odd.clone().or_else(|| plan.hidden.clone()).or_else(|| plan.leans.iter().chain(&plan.meets).find_map(|at| self.all[*at].odd.clone()));
            if !plan.is_only_read {
                let others = plan.leans.iter().filter(|one| !plan.meets.contains(one)).map(|one| self.all[*one].name.clone());
                let differs = |name: &str, path: &Path| self.sets[set].get(name).is_some_and(|runs| !is_same_file(runs, path)) && has_words(path, b"FSharpInterfaceDataVersionAttribute");
                let libraries = plan.brings();
                plan.blurred = others.chain(libraries.iter().filter(|one| differs(one.0, one.1)).map(|one| one.0.clone())).collect();
                plan.blurred.sort();
                let shown = shown(&plan.file, root);
                plan.troubles.extend(plan.blurred.iter().map(|name| Trouble { is_note: true, ..trouble(shown.clone(), 0, format!("it gets compiled against another build of {name} than the one that runs, so what it calls there stays open")) }));
            }
            let is_same = |other: &Plan| (&other.blurred, &other.odd) == (&plan.blurred, &plan.odd) && (&other.leans, &other.meets, other.set, other.is_only_read) == (&plan.leans, &plan.meets, plan.set, plan.is_only_read) && real(&other.file) == real(&one.file);
            if let Some(at) = self.all.iter().position(|other| is_same(other) && ((&other.target, other.is_release) == (&plan.target, plan.is_release) || plan.is_like(other))) {
                places.push(at);
                continue;
            }
            if self.all.iter().any(|other| other.file == plan.file && other.way() == plan.way()) {
                plan.whose = Some(lead.clone());
            }
            let is_new = |one: &Trouble| self.troubles.iter().all(|other| other.what != one.what);
            let new: Vec<Trouble> = std::mem::take(&mut plan.troubles).into_iter().filter(is_new).collect();
            self.troubles.extend(new);
            places.push(self.all.len());
            self.all.push(plan);
        }
        Ok(places[places.len() - 1])
    }

    /// The set that these libraries belong to: the first one that has no other file under one of their names.
    fn set_for(&mut self, own: FxHashMap<String, PathBuf>) -> usize {
        let fits = |one: &FxHashMap<String, PathBuf>| own.iter().all(|(name, path)| one.get(name).is_none_or(|other| is_same_file(path, other)));
        let at = self.sets.iter().position(fits).unwrap_or(self.sets.len());
        if at == self.sets.len() {
            self.sets.push(FxHashMap::default());
        }
        for (name, path) in own {
            self.sets[at].entry(name).or_insert(path);
        }
        at
    }
}

/// What something is built for: `net8.0`, `net8.0-windows`, `netstandard2.0`, `net48`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Framework,
    Standard,
    Net,
}

pub struct Target {
    kind: Kind,
    version: Vec<u32>,
    platform: String,
}

impl Target {
    pub fn read(text: &str) -> Option<Target> {
        let text = text.trim().to_lowercase();
        let (text, platform) = text.split_once('-').unwrap_or((&text, ""));
        // No .NET has such a number, and somebody here counts up to it
        let dotted = |one: &str| one.split('.').map(|one| one.parse().ok().filter(|one| *one < 1000)).collect::<Option<Vec<u32>>>().filter(|one| one.len() > 1);
        let (kind, version) = if let Some(rest) = text.strip_prefix("netstandard") {
            (Kind::Standard, dotted(rest)?)
        } else if let Some(rest) = text.strip_prefix("netcoreapp") {
            (Kind::Net, dotted(rest)?)
        } else {
            let rest = text.strip_prefix("net")?;
            let digits = || rest.chars().map(|one| one.to_digit(10)).collect::<Option<Vec<u32>>>().filter(|one| one.len() > 1);
            dotted(rest).map(|one| (Kind::Net, one)).or_else(|| Some((Kind::Framework, digits()?)))?
        };
        Some(Target { kind, version, platform: platform.into() })
    }

    /// The constants that a build sets for it, as `Microsoft.NET.Sdk.BeforeCommon.targets` does.
    pub fn constants(&self) -> Vec<String> {
        let known: &[&str] = match self.kind {
            Kind::Framework => &["2.0", "3.0", "3.5", "4.0", "4.5", "4.5.1", "4.5.2", "4.6", "4.6.1", "4.6.2", "4.7", "4.7.1", "4.7.2", "4.8", "4.8.1"],
            Kind::Standard => &["1.0", "1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "2.0", "2.1"],
            Kind::Net => &["1.0", "1.1", "2.0", "2.1", "2.2", "3.0", "3.1"],
        };
        let is_new = self.kind == Kind::Net && self.version[0] >= 5;
        let (whole, name, between) = match self.kind {
            Kind::Framework => ("NETFRAMEWORK", "NET", ""),
            Kind::Standard => ("NETSTANDARD", "NETSTANDARD", "_"),
            Kind::Net => ("NETCOREAPP", if is_new { "NET" } else { "NETCOREAPP" }, "_"),
        };
        let own = self.version.iter().map(u32::to_string).collect::<Vec<_>>().join(between);
        let mut all = vec![whole.to_string(), format!("{name}{own}")];
        let numbers = |one: &str| one.split('.').filter_map(|one| one.parse().ok()).collect::<Vec<u32>>();
        all.extend(known.iter().filter(|one| numbers(one) <= self.version).map(|one| format!("{}{}_OR_GREATER", if is_new { "NETCOREAPP" } else { name }, one.replace('.', between))));
        if is_new {
            all.push("NET".into());
            all.extend((5..=self.version[0]).map(|one| format!("NET{one}_0_OR_GREATER")));
        }
        let platform: String = self.platform.chars().take_while(|one| one.is_ascii_alphabetic()).collect::<String>().to_uppercase();
        if is_new && !platform.is_empty() {
            let version = self.platform[platform.len()..].replace('.', "_");
            let version = if version.is_empty() && platform == "WINDOWS" { "7_0".into() } else { version };
            all.extend([platform.clone(), format!("{platform}{version}")]);
            all.extend((platform == "WINDOWS").then(|| "WINDOWS7_0_OR_GREATER".into()));
        }
        all
    }

    /// The folders in the package of `FSharp.Core` that fit, the best one first. It has had one for a single .NET only since 10.
    fn cores(&self, sdk: &Sdk) -> Vec<String> {
        let (is_net, version) = (self.kind == Kind::Net, self.version[0]);
        let own = (10..=version.min(sdk.version())).rev().filter(|_| is_net).map(|one| format!("net{one}.0"));
        let is_new = is_net && version >= 3 || self.kind == Kind::Standard && self.version >= vec![2, 1];
        own.chain(is_new.then(|| "netstandard2.1".into())).chain(["netstandard2.0".into()]).collect()
    }

    /// `windows10.0.19041` as its name and its version.
    fn platform(&self) -> (&str, Vec<u32>) {
        let (name, version) = self.platform.split_at(self.platform.find(|one: char| !one.is_ascii_alphabetic()).unwrap_or(self.platform.len()));
        (name, version.split('.').filter_map(|one| one.parse().ok()).collect())
    }

    /// Which of these a project for this target gets if it leans on one that's built for all of them. NuGet has the same rules: `tests/nearest.txt`.
    pub fn best<'a>(&self, all: &'a [String]) -> Option<&'a String> {
        let known = all.iter().filter_map(|one| Some((Target::read(one)?, one)));
        let standard: &[u32] = match (self.kind, &self.version[..]) {
            (Kind::Standard, own) => own,
            (Kind::Net, [1, ..]) => &[1, 6],
            (Kind::Net, [2, ..]) => &[2, 0],
            (Kind::Net, _) => &[2, 1],
            (Kind::Framework, own) => {
                let all: [(&[u32], &[u32]); 5] = [(&[4, 6, 1], &[2, 0]), (&[4, 6], &[1, 3]), (&[4, 5, 1], &[1, 2]), (&[4, 5], &[1, 1]), (&[], &[])];
                all.iter().find(|one| own >= one.0).map_or(&[], |one| one.1)
            }
        };
        let (own, version) = self.platform();
        let is_there = |(name, wanted): (&str, Vec<u32>)| name.is_empty() || name == own && wanted <= version;
        let fits = |one: &Target| if one.kind == self.kind { one.version <= self.version && is_there(one.platform()) } else { one.kind == Kind::Standard && one.version[..] <= *standard };
        known.filter(|one| fits(&one.0)).max_by_key(|one| (one.0.kind != Kind::Standard, one.0.version.clone(), !one.0.platform.is_empty(), one.0.platform().1)).map(|one| one.1)
    }
}

pub fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.into())
}

/// All files that it compiles for any target, in `Debug` or in `Release`.
pub fn compiled(file: &Path, sdk: &Sdk) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = vec![];
    for is_release in [false, true] {
        let Ok(first) = read(file, sdk, is_release) else { continue };
        let others = first.targets.iter().skip(1).filter_map(|one| ask(file, "", sdk, Some(one), is_release).ok());
        found.extend(others.flat_map(|one| one.files));
        found.extend(first.files);
    }
    found
}

fn read(file: &Path, sdk: &Sdk, is_release: bool) -> Result<Said, String> {
    let text = String::from_utf8(contents(file).map_err(|one| one.to_string())?).map_err(|one| one.to_string())?;
    let folder = file.parent().unwrap_or(file);
    let Some(said) = plain(&text, file, is_release) else { return ask(file, &text, sdk, None, is_release) };
    Ok(match switches(folder) {
        // Without a target of its own, only .NET's own ones can be asked for
        Ok((_, runs)) => Said { runs, ..said },
        Err(why) => Said { odd: Some(why), ..said },
    })
}

/// These only change what MSBuild says, how many of it run, and whether it restores first.
const SWITCHES: [&str; 32] = [
    "nologo", "v", "verbosity", "m", "maxcpucount", "nr", "nodereuse", "clp", "consoleloggerparameters", "tl", "terminallogger", "tlp", "terminalloggerparameters", "ll", "livelogger", "bl", "binarylogger", "noconlog", "noconsolelogger", "fl", "filelogger", "flp",
    "fileloggerparameters", "ds", "detailedsummary", "err", "warnaserror", "nowarn", "low", "lowpriority", "r", "restore",
];

/// A build also takes switches out of these files. They can say what runs, so nobody here hands them to MSBuild, but they can also set what a project is built with. So each has to
/// be one that somebody here knows. Which targets they ask for, and what else they run.
fn switches(folder: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let above = folder.ancestors().map(|one| one.join("Directory.Build.rsp")).find(|one| one.exists());
    let (mut asked, mut runs) = (vec![], vec![]);
    for file in above.into_iter().chain(Some(folder.join("MSBuild.rsp")).filter(|one| one.exists())) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let text = contents(&file).map(|one| String::from_utf8_lossy(&one).to_lowercase()).map_err(|_| format!("nobody can read {}", file.display()))?;
        for one in text.lines().filter(|one| !one.trim_start().starts_with('#')).flat_map(str::split_whitespace).map(|one| one.trim_matches('"')) {
            let (switch, value) = one.split_once(':').unwrap_or((one, ""));
            match switch.strip_prefix(['-', '/']).map(|one| one.trim_start_matches('-').trim_end_matches(|one: char| one.is_ascii_digit())) {
                Some("t" | "target") if !value.contains(['%', '$', '@']) => asked.extend(value.split([';', ',']).map(String::from)),
                Some("l" | "logger" | "dl" | "distributedlogger") => runs.push(format!("the logger that {name} names")),
                Some(one) if SWITCHES.contains(&one) => {}
                _ => return Err(format!("{name} sets what it's built with, and nobody here reads that")),
            }
        }
    }
    Ok((asked, runs))
}

/// A project with what it says, among all those that belong together.
struct Other {
    file: PathBuf,
    said: Arc<Said>,
    /// Which ones before it it gets compiled against: each as it's built for this one's own target.
    leans: Vec<usize>,
    /// And which ones it runs with: each as it's built for the target of the program.
    meets: Vec<usize>,
    is_only_read: bool,
}

/// All F# projects that this one leans on, each behind those that it needs itself, and it's the last one. They get compiled as well, so that every line and
/// every body in them is known, and nobody has to build anything.
fn gather(file: &Path, first: Said, sdk: &Sdk) -> Result<Vec<Other>, String> {
    let mut all = Gather { sdk, is_release: first.is_release, firsts: FxHashMap::default(), known: FxHashMap::default(), all: vec![], places: FxHashMap::default(), open: vec![], is_deep: false };
    let first = first.with_leans();
    all.read(&first);
    let target = first.value("TargetFramework").to_string();
    all.place(file, first, &target, true);
    if all.is_deep { Err(format!("more than {DEEPEST} projects lean on each other in a row here")) } else { Ok(all.all) }
}

/// So many projects in a row that each need the next one.
const DEEPEST: usize = 200;

struct Gather<'a> {
    sdk: &'a Sdk,
    is_release: bool,
    /// What each file says for its first target, and for all others that somebody needs.
    firsts: FxHashMap<PathBuf, Option<Arc<Said>>>,
    known: FxHashMap<(PathBuf, String), Option<Arc<Said>>>,
    all: Vec<Other>,
    /// Where each one is in `all`, by its target. It can be there twice: for somebody who runs it, and for somebody who only gets compiled against it.
    places: FxHashMap<(PathBuf, String), Vec<usize>>,
    /// Those that wait for what they lean on. A real build has no circles.
    open: Vec<PathBuf>,
    is_deep: bool,
}

impl Gather<'_> {
    /// Reads everything that `said` leads to: for the target of the program, and for that of each project in between.
    fn read(&mut self, said: &Said) {
        let own = |said: &Said| said.value("TargetFramework").to_string();
        let mut seen: FxHashSet<(PathBuf, String)> = FxHashSet::default();
        let mut todo: Vec<(PathBuf, String)> = said.leans.iter().map(|one| (one.clone(), own(said))).collect();
        while !todo.is_empty() {
            todo.retain(|one| seen.insert(one.clone()));
            let mut new: Vec<PathBuf> = todo.iter().map(|one| one.0.clone()).filter(|one| !self.firsts.contains_key(one)).collect();
            new.sort();
            new.dedup();
            let read = at_once(&new, EACH, |one| read(one, self.sdk, self.is_release).ok().map(Said::with_leans));
            self.firsts.extend(new.into_iter().zip(read.into_iter().map(Option::flatten)));
            let mut new: Vec<(PathBuf, String)> = todo.iter().filter_map(|one| Some((one.0.clone(), self.best(&one.0, &one.1)?))).filter(|one| !self.known.contains_key(one)).collect();
            new.sort();
            new.dedup();
            let read = at_once(&new, EACH, |one| ask(&one.0, "", self.sdk, Some(&one.1), self.is_release).ok().map(Said::with_leans));
            self.known.extend(new.into_iter().zip(read.into_iter().map(Option::flatten)));
            let mut next = vec![];
            for (file, target) in todo {
                let Some(said) = self.said(&file, &target) else { continue };
                let mut both = vec![target, own(&said)];
                both.dedup();
                next.extend(said.leans.iter().flat_map(|one| both.iter().map(move |two| (one.clone(), two.clone()))));
            }
            todo = next;
        }
    }

    /// Of several targets, the one that somebody gets who needs it for this one, if it isn't the first.
    fn best(&self, file: &Path, target: &str) -> Option<String> {
        let first = self.firsts.get(file)?.as_ref()?;
        Target::read(target)?.best(&first.targets).filter(|one| **one != first.targets[0]).cloned()
    }

    fn said(&self, file: &Path, target: &str) -> Option<Arc<Said>> {
        match self.best(file, target) {
            Some(best) => self.known.get(&(file.to_path_buf(), best))?.clone(),
            None => self.firsts.get(file)?.clone(),
        }.filter(|one| !one.files.is_empty())
    }

    /// Where all those are that somebody gets with this one if they need it for this target.
    fn closure(&mut self, said: &Said, target: &str, runs: bool) -> Vec<usize> {
        let (mut seen, mut found) = (FxHashSet::default(), vec![]);
        let mut todo: Vec<PathBuf> = said.leans.iter().rev().cloned().collect();
        while let Some(file) = todo.pop().filter(|_| !self.is_deep) {
            if !seen.insert(file.clone()) {
                continue;
            }
            let Some(said) = self.said(&file, target) else { continue };
            todo.extend(said.leans.iter().rev().cloned());
            found.extend(self.place(&file, said, target, runs));
        }
        found.sort();
        found.dedup();
        found
    }

    /// Adds it behind all that it leans on, unless it's there. `target`: what the program is built for, or whoever gets compiled against it.
    fn place(&mut self, file: &Path, said: Arc<Said>, target: &str, runs: bool) -> Option<usize> {
        let key = (file.to_path_buf(), said.value("TargetFramework").to_string());
        if let Some(at) = self.places.get(&key).into_iter().flatten().find(|one| !runs || !self.all[**one].is_only_read) {
            return Some(*at);
        }
        self.is_deep |= self.open.len() >= DEEPEST;
        if self.is_deep || self.open.iter().any(|one| one == file) {
            return None;
        }
        self.open.push(file.into());
        let meets = if runs { self.closure(&said, target, true) } else { vec![] };
        let leans = if runs && key.1 == target { meets.clone() } else { self.closure(&said, &key.1, false) };
        self.open.pop();
        self.all.push(Other { file: file.into(), said, meets, leans, is_only_read: !runs });
        self.places.entry(key).or_default().push(self.all.len() - 1);
        Some(self.all.len() - 1)
    }
}

fn one_plan(root: &Path, sdk: &Sdk, file: &Path, said: &Said, others: &[&Other]) -> Result<Plan, Trouble> {
    let failed = |what: String| trouble(shown(file, root), 0, what);
    let name = Some(said.value("AssemblyName")).filter(|one| !one.is_empty()).map_or_else(|| file.file_stem().unwrap_or_default().to_string_lossy().into_owned(), String::from);
    let core = Core::Packed(Target::read(said.value("TargetFramework")).map(|one| one.cores(sdk)).unwrap_or_else(|| vec!["netstandard2.0".into()]));
    let mut plan = Plan { files: said.files.clone(), file: file.into(), core, name, hidden: said.hidden.clone(), friends: said.friends.clone(), target: said.value("TargetFramework").into(), has_several: said.targets.len() > 1, is_release: said.is_release, ..Plan::default() };
    plan.args.push(if said.is_program() { "--target:exe" } else { "--target:library" }.into());
    let mut names: Vec<String> = said.value("DefineConstants").split(';').map(|one| one.trim().to_string()).filter(|one| !one.is_empty()).collect();
    // Those that a target sets, and targets don't run here
    let target = said.value("TargetFramework");
    let is_on = |name: &str| said.value(name).eq_ignore_ascii_case("true");
    names.retain(|one| one != "TRACE" || !is_on("DisableDiagnosticTracing"));
    names.extend(Target::read(target).iter().filter(|_| !is_on("DisableImplicitFrameworkDefines")).flat_map(Target::constants));
    plan.args.extend(names.into_iter().map(|one| format!("--define:{one}")));
    plan.args.extend(Some(said.value("LangVersion")).filter(|one| !one.is_empty()).map(|one| format!("--langversion:{one}")));
    // The targets of F# know no other words for that
    plan.args.extend(["enable", "disable"].iter().zip(["--checknulls+", "--checknulls-"]).filter(|one| said.value("Nullable").eq_ignore_ascii_case(one.0)).map(|one| one.1.to_string()));
    let is_checked = said.value("CheckForOverflowUnderflow").eq_ignore_ascii_case("true");
    plan.args.extend(is_checked.then(|| "--checked+".to_string()));
    plan.args.extend(said.value("OtherFlags").split_whitespace().filter(|one| counts(one)).map(|one| one.replace("-d:", "--define:")));
    for one in plan.files.iter().filter(|one| !one.exists()) {
        plan.troubles.push(failed(format!("{} isn't there", shown(one, root))));
    }
    if said.files.is_empty() {
        return Err(failed("it has no files to compile".into()));
    }
    let note = |what: String| Trouble { is_note: true, ..failed(what) };
    if let Some(first) = said.runs.first() {
        let others = match said.runs.len() { 1 => String::new(), many => format!(" and {} more", many - 1) };
        plan.troubles.push(note(format!("a build runs {first}{others} before it compiles this, and nobody runs that here. So what's said here is about the sources as they lie here now")));
    }
    // This one comes first: of a package that several have, it's its version that really runs
    let all = || [(file.parent().unwrap_or(root), said)].into_iter().chain(others.iter().map(|one| (one.file.parent().unwrap_or(root), &*one.said)));
    let is_here = |one: &Path| one.canonicalize().is_ok_and(|one| others.iter().any(|other| other.file == one));
    for one in all().flat_map(|one| &one.1.projects).filter(|one| !is_here(one)) {
        let stem = one.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let built = newest_below(&one.with_file_name("bin"), &format!("{stem}.dll"));
        let what = if built.is_some() { "is looked at as it was built the last time" } else { "hasn't been built, so nothing of it is known here" };
        // In F#, its functions may have lines, and then nobody checks whether the calls fit
        let is_note = one.extension().is_none_or(|one| one != "fsproj");
        let more = if is_note { "What's in it stays open" } else { "Nobody here can read its project file, so no call into it gets checked" };
        plan.troubles.push(Trouble { is_note, ..failed(format!("the project {stem} {what}. {more}")) });
        plan.others.extend(built);
    }
    let mut frameworks: Vec<String> = vec![];
    for (folder, one) in all() {
        plan.others.extend(one.dlls.clone());
        let named = Some(one.value("ProjectAssetsFile")).filter(|one| !one.is_empty()).unwrap_or("obj/project.assets.json");
        let (missing, wanted) = packages(&one.packages, one.value("TargetFramework"), one.value("RuntimeIdentifier"), &folder.join(named.replace('\\', "/")), &mut plan);
        plan.troubles.extend(missing.into_iter().map(note));
        frameworks.extend(one.frameworks.iter().cloned().chain(wanted).filter(|one| one != "Microsoft.NETCore.App"));
    }
    frameworks.sort();
    frameworks.dedup();
    for one in frameworks {
        match sdk.framework(&one) {
            Some((refs, runtime)) => {
                plan.args.extend(refs.iter().map(|one| format!("-r:{}", one.display())));
                plan.extras.extend(runtime);
            }
            None => plan.troubles.push(note(format!("{one} isn't there beside this .NET SDK, and nothing gets fetched"))),
        }
    }
    let own: Vec<PathBuf> = dlls(&sdk.runtime).into_iter().chain(plan.extras.iter().cloned()).collect();
    for all in [&mut plan.others, &mut plan.runs] {
        let mut seen = std::collections::HashSet::new();
        all.retain(|one| seen.insert(one.file_name().map(|one| one.to_owned())));
        all.retain(|one| own.iter().find(|own| own.file_name() == one.file_name()).is_none_or(|own| is_newer(one, own)));
    }
    let Plan { args, others, .. } = &mut plan;
    args.retain(|one| !one.strip_prefix("-r:").is_some_and(|one| has_name_of(others, Path::new(one))));
    Ok(plan.without_unread())
}

fn has_name_of(all: &[PathBuf], file: &Path) -> bool {
    all.iter().any(|one| one.file_name() == file.file_name())
}

/// Of a library that's called like one of .NET's own, the newer one gets compiled against, and it's the one that runs. If they're the same, it's .NET's own.
fn is_newer(one: &Path, own: &Path) -> bool {
    let version = |file: &Path| library(file).map(|one| (one.version(), file_version(&one)));
    // Nobody who can't be read goes unsaid
    !version(one).is_ok_and(|one| version(own).is_ok_and(|own| one <= own))
}

/// What stands in `AssemblyFileVersion`.
fn file_version(image: &meta::Image) -> Vec<u32> {
    let is_it = |&one: &u32| {
        let made_by = image.cell(meta::ATTRIBUTE, one, 1);
        let class = if made_by >> 24 == meta::MEMBER_REF { image.cell(meta::MEMBER_REF, made_by & 0xFF_FFFF, 0) } else { 0 };
        class >> 24 == meta::TYPE_REF && image.name(meta::TYPE_REF, class & 0xFF_FFFF, 1) == "AssemblyFileVersionAttribute"
    };
    let Some(one) = image.find(meta::ATTRIBUTE, 0, meta::ASSEMBLY << 24 | 1).find(is_it) else { return vec![] };
    // Two bytes come before the text, and one that says how long it is
    let text = image.blob(meta::ATTRIBUTE, one, 2).get(3..).unwrap_or_default();
    String::from_utf8_lossy(text).split('.').map(|one| one.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).take(4).collect()
}

/// Without `..`, as MSBuild and the compiler write it.
fn straight(path: &Path) -> PathBuf {
    let mut whole = PathBuf::new();
    for one in path.components() {
        match one {
            std::path::Component::ParentDir => _ = whole.pop(),
            std::path::Component::CurDir => {}
            _ => whole.push(one),
        }
    }
    whole
}

/// If the file has nothing in it that depends on anything else, this is all that there is to it. Asking MSBuild takes half a second.
fn plain(text: &str, file: &Path, is_release: bool) -> Option<Said> {
    let root = file.parent().unwrap_or(file);
    let says_nothing = |one: &Path| contents(one).is_ok_and(|one| targets::is_empty(&String::from_utf8_lossy(&one)));
    let is_alone = beside(file).iter().filter(|one| one.exists() && !one.ends_with(ABOVE[3])).all(|one| says_nothing(one));
    if !is_alone || ["$(", "@(", "%(", "*", "&", "<![", "Condition"].iter().any(|one| text.contains(one)) {
        return None;
    }
    let mut said = Said { values: vec![("DefineConstants".into(), if is_release { "TRACE;RELEASE" } else { "TRACE;DEBUG" }.into())], is_release, ..Said::default() };
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->")? + 3..];
            continue;
        }
        let end = rest.find('>')?;
        let tag = rest[1..end].trim_end_matches('/').trim();
        rest = &rest[end + 1..];
        let (name, mut more) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let mut attributes = vec![];
        while let Some((key, value)) = more.split_once('=') {
            let quote = value.trim_start().chars().next()?;
            let (value, left) = value.trim_start()[1..].split_once(quote).filter(|_| quote == '"' || quote == '\'')?;
            attributes.push((key.trim(), value));
            more = left;
        }
        let include: Vec<PathBuf> = attributes.iter().filter(|one| one.0 == "Include").flat_map(|one| one.1.split(';')).map(|one| straight(&root.join(one.trim().replace('\\', "/")))).collect();
        let is_plain = matches!(attributes[..], [("Include", _)]);
        match name {
            "Project" if attributes == [("Sdk", "Microsoft.NET.Sdk")] => {}
            "?xml" | "/Project" | "PropertyGroup" | "ItemGroup" => {}
            "Compile" if is_plain => said.files.extend(include),
            "ProjectReference" if is_plain => said.projects.extend(include),
            "PackageReference" if !include.is_empty() => said.packages.extend(attributes.iter().filter(|one| one.0 == "Include").map(|one| one.1.to_string())),
            "None" | "Content" if !include.is_empty() => {}
            "EmbeddedResource" if is_plain => {}
            "TargetFramework" | "OutputType" | "RootNamespace" | "AssemblyName" | "Version" | "Authors" | "Description" | "IsPackable" | "GenerateDocumentationFile" | "TreatWarningsAsErrors" | "WarningLevel" => {
                said.values.push((name.into(), rest.split('<').next()?.trim().into()));
            }
            _ if name.starts_with('/') => {}
            _ => return None,
        }
    }
    said.targets.push(said.value("TargetFramework").into());
    (!said.targets[0].is_empty()).then_some(said)
}

/// Reading a project takes a quarter of a second. But it can name a pipe, a pattern over the whole disk, or values that double each other.
fn said_in_time(command: &mut Command, sdk: &Sdk) -> Result<[String; 2], String> {
    use std::io::{Read, copy, sink};
    const MOST: u64 = 64 << 20;
    if sdk.late.load(Ordering::Relaxed) >= MOST_LATE {
        return Err(format!("nobody has asked MSBuild, since it had no answer for {MOST_LATE} others here"));
    }
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|one| one.to_string())?;
    let (out, mut errors) = (child.stdout.take().ok_or("no way out")?, child.stderr.take().ok_or("no way out")?);
    let (tell, told) = std::sync::mpsc::channel();
    // Another program may keep these open for as long as it likes
    crate::threads::let_run(move || {
        // Each needs its own reader: one that nobody empties would hold up the other
        let wrong = crate::threads::start(move || {
            let mut all = vec![];
            _ = (&mut errors).take(MOST).read_to_end(&mut all).and_then(|_| copy(&mut errors, &mut sink()));
            all
        });
        let mut all = vec![];
        _ = out.take(MOST).read_to_end(&mut all);
        _ = tell.send(if all.len() as u64 == MOST { None } else { Some([all, wrong.join().unwrap_or_default()]) });
    });
    let all = told.recv_timeout(std::time::Duration::from_secs(sdk.seconds));
    _ = child.kill();
    _ = child.wait();
    let all = all.map_err(|_| {
        sdk.late.fetch_add(1, Ordering::Relaxed);
        format!("MSBuild had no answer after {} seconds", sdk.seconds)
    })?;
    all.map(|one| one.map(|one| String::from_utf8_lossy(&one).into_owned())).ok_or_else(|| "what MSBuild says about it is longer than 64 MB".into())
}

/// Which of the compiler's options change what the code means, and go along.
fn counts(flag: &str) -> bool {
    ["--checked+", "--checked-", "--checked"].contains(&flag) || ["--define:", "-d:", "--langversion:", "--disableLanguageFeature:"].iter().any(|one| flag.starts_with(one))
}

/// These only change what it says, how quick it is, or what it writes beside the program.
const LEFT_OUT: [&str; 26] = [
    "--warnon", "--warn:", "--nowarn", "--warnaserror", "--test:", "--optimize", "--crossoptimize", "--deterministic", "--debug", "-g", "-O", "--tailcalls", "--doc:", "--times", "--keyfile:", "--publicsign", "--delaysign", "--pathmap:",
    "--embed", "--sourcelink:", "--parallelcompilation", "--utf8output", "--fullpaths", "--flaterrors", "--consolecolors", "--simpleresolution",
];

/// These are looked for in the folder of the project and in all folders above it. The last one only says which SDK somebody wants.
const ABOVE: [&str; 4] = ["Directory.Build.props", "Directory.Build.targets", "Directory.Packages.props", "global.json"];

/// What MSBuild reads besides the project, whether the project names it or not. It opens whatever has one of these names, and it would wait for a pipe.
fn beside(file: &Path) -> Vec<PathBuf> {
    let (folder, name) = (file.parent().unwrap_or(file), file.file_name().unwrap_or_default().to_string_lossy());
    // What `dotnet restore` writes, as `$(MSBuildProjectFile).*.props`
    let is_made = |one: &str| one.strip_prefix(&*name).is_some_and(|one| one.starts_with('.') && (one.ends_with(".props") || one.ends_with(".targets")));
    let made = std::fs::read_dir(folder.join("obj")).into_iter().flatten().flatten().filter(|one| is_made(&one.file_name().to_string_lossy())).map(|one| one.path());
    folder.ancestors().flat_map(|one| ABOVE.map(|name| one.join(name))).chain([folder.join(format!("{name}.user"))]).chain(made).filter(|one| !one.is_dir()).collect()
}

const MOST_TARGETS: usize = 50;

/// What MSBuild has said, with the files that it hangs on and a number for what's in them. Whoever edits a source file asks again each time, and that changes nothing of it.
type Known = (PathBuf, PathBuf, Option<String>, bool, Vec<PathBuf>, u64, Said);
static ASKED: Mutex<Vec<Known>> = Mutex::new(vec![]);
const MOST_KNOWN: usize = 1000;

/// What MSBuild says about a project, unless it has said it already and none of the files that it named has changed.
fn ask(file: &Path, text: &str, sdk: &Sdk, target: Option<&str>, is_release: bool) -> Result<Said, String> {
    // Those that aren't there yet count too
    let others = || beside(file).into_iter().chain(file.ancestors().skip(1).map(|one| one.join("Directory.Build.rsp"))).chain([file.with_file_name("MSBuild.rsp")]);
    let all = |named: &[PathBuf]| named.iter().cloned().chain(others()).collect::<Vec<_>>();
    let is_it = |one: &Known| one.0 == file && one.1 == sdk.fsharp && one.2.as_deref() == target && one.3 == is_release;
    let known = ASKED.lock().unwrap_or_else(|one| one.into_inner()).iter().find(|one| is_it(one)).cloned();
    if let Some(known) = known.filter(|one| one.5 == mark(&[], &all(&one.4))) {
        return Ok(known.6);
    }
    let begun = std::time::SystemTime::now();
    let (said, named) = ask_now(file, text, sdk, target, is_release)?;
    let mut known = ASKED.lock().unwrap_or_else(|one| one.into_inner());
    known.retain(|one| !is_it(one));
    if known.len() >= MOST_KNOWN {
        known.clear();
    }
    if let Some(named) = named {
        let files = all(&named);
        // Who knows what MSBuild has seen of a file that somebody was writing just then
        let is_old = |one: &PathBuf| !one.exists() || one.metadata().and_then(|one| one.modified()).is_ok_and(|one| one < begun);
        if files.iter().all(is_old) {
            known.push((file.into(), sdk.fsharp.clone(), target.map(String::from), is_release, named, mark(&[], &files), said.clone()));
        }
    }
    Ok(said)
}

/// A project can ask for a temporary file, or for a folder of this person "and make it if it isn't there". MSBuild does that while it only reads. So it gets a place of its own for the
/// one, and a home folder that only has links in it for the other. This goes afterwards, and what MSBuild says gets the real names back.
struct Home {
    place: Passing,
    /// The setting, what it's called in there, and where it really is.
    folders: Vec<(&'static str, PathBuf, PathBuf)>,
    found: Option<crate::kept::Kept>,
}

impl Drop for Home {
    fn drop(&mut self) {
        self.found.iter().for_each(crate::kept::Kept::end);
    }
}

impl Home {
    fn new(sdk: &Sdk) -> Result<Home, String> {
        let found = if sdk.kept.is_some() { None } else { Some(crate::kept::Kept::find()?) };
        let place = Passing::new(sdk.kept.as_ref().or(found.as_ref().map(|one| &one.folder)).ok_or("there's no folder for what's kept")?);
        let home = std::env::home_dir().filter(|one| one.is_absolute());
        let mut folders = vec![];
        for (key, name, other) in [("HOME", "home", ""), ("XDG_CONFIG_HOME", "config", ".config"), ("XDG_DATA_HOME", "data", ".local/share")] {
            let named = std::env::var_os(key).map(PathBuf::from).filter(|one| one.is_absolute());
            let really = named.or_else(|| Some(home.as_ref()?.join(other))).unwrap_or_else(|| place.0.join("none"));
            folders.push((key, place.0.join(name), really));
        }
        let made = || -> std::io::Result<()> {
            std::fs::create_dir_all(place.0.join("temporary"))?;
            for (_, own, really) in &folders {
                std::fs::create_dir_all(own)?;
                // This file can name folders that lie anywhere
                for one in std::fs::read_dir(really).into_iter().flatten().flatten().filter(|one| one.file_name() != "user-dirs.dirs") {
                    std::os::unix::fs::symlink(one.path(), own.join(one.file_name()))?;
                }
            }
            Ok(())
        };
        made().map_err(|one| format!("there's no place for what MSBuild writes: {one}"))?;
        Ok(Home { place, folders, found })
    }

    fn give(&self, command: &mut Command) {
        command.env("TMPDIR", self.place.0.join("temporary"));
        self.folders.iter().for_each(|one| _ = command.env(one.0, &one.1));
    }

    fn real_text(&self, text: &str) -> String {
        self.folders.iter().fold(text.to_string(), |text, one| text.replace(&*one.1.to_string_lossy(), &one.2.to_string_lossy()))
    }

    fn real_names(&self, all: &mut Value) {
        match all {
            Value::String(one) => *one = self.real_text(one),
            Value::Array(all) => all.iter_mut().for_each(|one| self.real_names(one)),
            Value::Object(all) => all.values_mut().for_each(|one| self.real_names(one)),
            _ => {}
        }
    }
}

/// MSBuild says what's in a project, without running anything of it: it only gets asked for values, so no target runs, and with that no task either. The second answer names the files
/// that the first one hangs on, if there's nothing else.
fn ask_now(file: &Path, text: &str, sdk: &Sdk, target: Option<&str>, is_release: bool) -> Result<(Said, Option<Vec<PathBuf>>), String> {
    if let Some((other, why)) = beside(file).into_iter().find_map(|one| why_unread(&one).map(|why| (one, why))) {
        return Err(format!("{} can't be read: {why}", shown(&other, file.parent().unwrap_or(file))));
    }
    let is_known = |one: &str| one.starts_with("Microsoft.NET.Sdk") && !one.contains('/');
    if text.contains("<Sdk") || text.split("Sdk=\"").skip(1).any(|one| !is_known(one.split('"').next().unwrap_or(""))) {
        return Err("it needs another SDK than Microsoft.NET.Sdk, and that one could come from the network".into());
    }
    let home = Home::new(sdk)?;
    let asked = |what: &[String]| {
        let mut command = sdk.command();
        home.give(&mut command);
        // `dotnet msbuild` would run the SDK that a `global.json` around here names, and that can be a program in this very folder. It would also write into
        // `~/.dotnet`, even a certificate, if nobody has used it before. `-noAutoResponse`: a `Directory.Build.rsp` could name targets to run, or a logger to load
        let own = sdk.fsharp.parent().unwrap_or(&sdk.fsharp);
        command.env("MSBuildSDKsPath", own.join("Sdks")).env("MSBuildExtensionsPath", own.join("")).env("DOTNET_HOST_PATH", &sdk.dotnet);
        command.env("MSBUILDDISABLENUGETSDKRESOLVER", "1").env_remove("MSBUILDENABLEALLPROPERTYFUNCTIONS");
        command.current_dir(own).arg("exec").arg(own.join("MSBuild.dll")).arg(file).args(["-nologo", "-noAutoResponse"]).args(what);
        command.args(target.map(|one| format!("-p:TargetFramework={one}"))).args(is_release.then_some("-p:Configuration=Release"));
        // All of those that run at the same time together
        let most = (crate::alone::most_memory() / most_at_once()).min(2 << 30);
        said_in_time(command.env("DOTNET_GCHeapHardLimit", format!("{most:#x}")), sdk)
    };
    let values = [format!("-getItem:{}", targets::ITEMS.join(",")), format!("-getProperty:{}", targets::PROPERTIES.join(","))];
    let (said, whole) = std::thread::scope(|scope| {
        let whole = scope.spawn(|| asked(&["-preprocess".into()]));
        (asked(&values), whole.join().unwrap_or_else(|_| Err("nobody could read it".into())))
    });
    let [said, wrong] = said?;
    let mut all: Value = serde_json::from_str(&said).map_err(|_| home.real_text(said.lines().chain(wrong.lines()).find(|one| one.contains("error")).unwrap_or("MSBuild can't read it").trim()))?;
    home.real_names(&mut all);
    let text = |one: &Value, key: &str| one[key].as_str().unwrap_or("").to_string();
    let mut targets: Vec<String> = text(&all["Properties"], "TargetFrameworks").split(';').map(str::trim).filter(|one| !one.is_empty()).map(String::from).collect();
    // The one that this SDK is made for comes first
    targets.sort_by_key(|one| Target::read(one).map(|one| (one.kind == Kind::Net && one.platform.is_empty() && one.version[0] <= sdk.version(), one.kind, one.version)));
    targets.reverse();
    targets.dedup();
    if targets.len() > MOST_TARGETS {
        return Err(format!("it gets built for {} targets, and nobody here looks at more than {MOST_TARGETS}", targets.len()));
    }
    if let (None, Some(first)) = (target, targets.first()) {
        return ask_now(file, "", sdk, Some(first), is_release);
    }
    if targets.is_empty() {
        targets.push(text(&all["Properties"], "TargetFramework"));
    }
    let items = |name: &str| all["Items"][name].as_array().cloned().unwrap_or_default();
    let folder = file.parent().unwrap_or(file);
    let paths = |name: &str, key: &str| items(name).iter().map(|one| text(one, key)).filter(|one| !one.is_empty()).map(|one| folder.join(one.replace('\\', "/"))).collect();
    // What only the other one's file says counts for each build of it. These say how it gets built for this one
    const OWN_WAY: [&str; 7] = ["SetTargetFramework", "SetConfiguration", "SetPlatform", "Properties", "AdditionalProperties", "UndefineProperties", "GlobalPropertiesToRemove"];
    let odd = items("ProjectReference").iter().filter(|one| !text(one, "ReferenceOutputAssembly").eq_ignore_ascii_case("false")).find_map(|one| {
        let how = OWN_WAY.iter().find(|how| !text(one, how).trim().is_empty())?;
        Some(format!("{} gets built in a way of its own here (`{how}`), and nobody here does that", text(one, "Filename")))
    });
    let flags = text(&all["Properties"], "OtherFlags");
    // As the target `FSharpSourceCodeCompileOrder` puts them in a row
    let in_order = [("Compile", "CompileFirst"), ("CompileBefore", ""), ("Compile", "CompileBefore"), ("Compile", ""), ("Compile", "CompileAfter"), ("CompileAfter", ""), ("Compile", "CompileLast")];
    let is_there = |kind: &str, one: &Value, order: &str| kind != "Compile" || text(one, "CompileOrder").eq_ignore_ascii_case(order);
    let ordered = |more: &[(String, PathBuf)]| -> Vec<PathBuf> {
        let of = |(kind, order): &(&str, &str)| {
            let said = items(kind).into_iter().filter(|one| is_there(kind, one, order)).map(|one| folder.join(text(&one, "FullPath").replace('\\', "/")));
            said.chain(more.iter().filter(|one| one.0 == *kind && order.is_empty()).map(|one| one.1.clone())).collect::<Vec<_>>()
        };
        in_order.iter().flat_map(of).collect()
    };
    let dlls: Vec<PathBuf> = paths("Reference", "HintPath");
    let (asked, mut runs, strange) = switches(folder).map_or_else(|why| (vec![], vec![], Some(why)), |one| (one.0, one.1, None));
    let names: Vec<String> = ordered(&[]).iter().chain(&dlls).filter_map(|one| Some(one.file_name()?.to_string_lossy().into_owned())).collect();
    let compiles: Vec<String> = items("Compile").iter().map(|one| text(one, "Identity")).collect();
    let value = |name: &str| text(&all["Properties"], name);
    let given = targets::Given { value: &value, compiles: &compiles, files: &names, asked: &asked, shown: &|one| shown(one, folder) };
    let dotnet = real(sdk.dotnet.parent().unwrap_or(&sdk.dotnet));
    let more = whole.and_then(|one| targets::of(&home.real_text(&one[0]), &dotnet, &given));
    // These make source files out of something else, and no target runs here
    let gives_code = |one: &Value| text(one, "GenerateSource").eq_ignore_ascii_case("true") || ["StronglyTypedFileName", "StronglyTypedLanguage"].iter().any(|key| !text(one, key).is_empty());
    let made = || items("EmbeddedText").into_iter().chain(items("EmbeddedResource").into_iter().filter(gives_code)).next();
    let hidden = made().map(|one| format!("a build makes source code out of {}", text(&one, "Identity"))).or_else(|| more.as_ref().err().cloned()).map(|one| format!("{one}, and nobody here does that"));
    let mut more = more.unwrap_or_default();
    let hidden = hidden.or(more.woven.take());
    runs.extend(more.runs);
    // `dotnet restore` may not have been here yet, and where it writes, only the project says
    let restored = Path::new(&value("ProjectAssetsFile").replace('\\', "/")).to_path_buf();
    let others = ["props", "targets"].map(|one| folder.join(restored.with_file_name(format!("{}.nuget.g.{one}", file.file_name().unwrap_or_default().to_string_lossy()))));
    let named = more.named.map(|one| one.into_iter().chain(others).collect());
    let said = Said {
        hidden,
        runs,
        targets,
        odd: odd.or(strange).or_else(|| flags.split_whitespace().find(|one| !counts(one) && !LEFT_OUT.iter().any(|known| one.starts_with(known))).map(|one| format!("nobody here knows what `{one}` in OtherFlags does"))),
        is_release,
        values: all["Properties"].as_object().into_iter().flatten().map(|one| (one.0.clone(), one.1.as_str().unwrap_or("").into())).collect(),
        files: ordered(&more.adds),
        dlls,
        projects: paths("ProjectReference", "FullPath"),
        leans: vec![],
        packages: items("PackageReference").iter().map(|one| text(one, "Identity")).collect(),
        frameworks: items("FrameworkReference").iter().map(|one| text(one, "Identity")).collect(),
        friends: items("InternalsVisibleTo").iter().map(|one| [text(one, "Identity"), text(one, "Key")]).map(|one| if one[1].is_empty() { one[0].clone() } else { one.join(", PublicKey=") }).collect(),
    };
    Ok((said, named))
}

/// Where `dotnet restore` has put the packages. What it hasn't fetched is told, and which frameworks they want. `is_for`: the machine that the project names, such as `linux-x64`.
/// `assets`: what it has written down about that. It lies in `obj`, unless the project says something else.
fn packages(named: &[String], target: &str, is_for: &str, assets: &Path, plan: &mut Plan) -> (Vec<String>, Vec<String>) {
    let named: Vec<&String> = named.iter().filter(|one| !["FSharp.Core", "NETStandard.Library", "Microsoft.NETFramework.ReferenceAssemblies"].iter().any(|own| one.eq_ignore_ascii_case(own))).collect();
    if named.is_empty() && matches!(plan.core, Core::File(_)) {
        return (vec![], vec![]);
    }
    let all: Value = contents(assets).ok().and_then(|one| serde_json::from_slice(&one).ok()).unwrap_or_default();
    let folders: Vec<&String> = all["packageFolders"].as_object().into_iter().flatten().map(|one| one.0).collect();
    let cpu = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let machine: &[&str] = if cfg!(windows) { &["win"] } else if cfg!(target_os = "macos") { &["osx", "unix"] } else { &["linux", "unix"] };
    let machine: Vec<String> = [format!("{}-{cpu}", machine[0])].into_iter().chain(machine.iter().map(|one| one.to_string())).collect();
    let (mut has, mut frameworks) = (vec![], vec![]);
    // Each target has its own, under its short name or its long one
    let is_it = |name: &str| name == target || match name.split_once(",Version=v") {
        Some((kind, version)) => {
            let kind = match kind { ".NETStandard" => Kind::Standard, ".NETFramework" => Kind::Framework, _ => Kind::Net };
            Target::read(target).is_some_and(|one| one.kind == kind && one.version.iter().map(u32::to_string).collect::<Vec<_>>().join(".") == version)
        }
        // `net8.0-windows` stands there as `net8.0-windows7.0`
        None => Target::read(name).zip(Target::read(target)).is_some_and(|(one, own)| (one.kind, &one.version, one.platform().0) == (own.kind, &own.version, own.platform().0)),
    };
    let all_targets = all["targets"].as_object();
    // Behind that, there can be a machine: `net8.0/linux-x64`. That has the same in it, and no files for other machines
    let find = |is_whole: bool| all_targets?.iter().find(|one| is_it(if is_whole { one.0 } else { one.0.split('/').next().unwrap_or("") }));
    let its = if is_for.is_empty() {
        find(true).or_else(|| find(false)).or_else(|| all_targets?.iter().next())
    } else {
        // A build takes these files and no others, and without them there's none
        all_targets.and_then(|all| all.iter().find(|one| one.0.split_once('/').is_some_and(|(name, machine)| is_it(name) && machine.eq_ignore_ascii_case(is_for))))
    };
    let its = its.map(|one| one.1);
    for (id, one) in its.and_then(Value::as_object).into_iter().flatten().filter(|one| one.1["type"] == "package") {
        let name = id.split('/').next().unwrap_or(id);
        let at = all["libraries"][id]["path"].as_str().unwrap_or("");
        has.push(name.to_lowercase());
        frameworks.extend(one["frameworkReferences"].as_array().into_iter().flatten().filter_map(|one| Some(one.as_str()?.to_string())));
        let files = |kind: &str, on: Option<&String>| -> Vec<PathBuf> {
            let all = one[kind].as_object().into_iter().flatten().filter(|one| one.0.ends_with(".dll") && on.is_none_or(|on| one.1["rid"] == **on && one.1["assetType"] == "runtime"));
            all.filter_map(|one| folders.iter().map(|folder| Path::new(folder).join(at).join(one.0)).find(|one| one.is_file())).collect()
        };
        if name == "FSharp.Core" {
            // The project comes first, and what it has counts for all that it leans on
            if let Some(one) = files("compile", None).pop().filter(|_| !matches!(plan.core, Core::File(_))) {
                plan.core = Core::File(one);
            }
            continue;
        }
        plan.others.extend(files("compile", None));
        plan.runs.extend(machine.iter().flat_map(|one| files("runtimeTargets", Some(one))).chain(files("runtime", None)));
    }
    let missing = named.iter().filter(|one| !has.contains(&one.to_lowercase())).map(|one| format!("the package {one} isn't here, and nothing gets fetched. `dotnet restore` does that")).collect();
    (missing, frameworks)
}

fn newest_below(folder: &Path, name: &str) -> Option<PathBuf> {
    let (mut todo, mut found) = (vec![folder.to_path_buf()], vec![]);
    while let Some(folder) = todo.pop() {
        for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            // A link to a folder can lead back to where it lies
            if one.file_type().is_ok_and(|one| one.is_dir()) { todo.push(one.path()) } else if one.file_name() == name { found.push(one.path()) }
        }
    }
    found.into_iter().max_by_key(|one| one.metadata().and_then(|one| one.modified()).ok())
}

pub fn shown(file: &Path, root: &Path) -> String {
    file.strip_prefix(root).unwrap_or(file).display().to_string()
}

/// What's in a text, always in UTF-8. A project can have a pipe or a device where a file should be, and those have no end.
pub fn contents(file: &Path) -> std::io::Result<Vec<u8>> {
    as_utf8(walk::read(file)?)
}

/// .NET reads a text in UTF-16 as well, if it says so at the beginning, and that's what older tools on Windows write. In anything else with a zero in it, nobody
/// here would find a word.
pub fn as_utf8(bytes: Vec<u8>) -> std::io::Result<Vec<u8>> {
    let pairs = |of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|one| of([one[0], one[1]])).collect::<Vec<_>>()).into_bytes();
    let text = match bytes[..] {
        [0xFF, 0xFE, ..] => pairs(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => pairs(u16::from_be_bytes),
        _ => bytes,
    };
    if text.contains(&0) { Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "it isn't a text in UTF-8 or UTF-16")) } else { Ok(text) }
}

/// The same for a library, and those can be bigger.
pub fn bytes(file: &Path) -> std::io::Result<Vec<u8>> {
    walk::read_up_to(file, 256 << 20)
}

/// What a library says, or why nobody can read it.
pub fn library(file: &Path) -> Result<meta::Image, String> {
    bytes(file).map_err(|one| one.to_string()).and_then(meta::Image::read)
}

/// One that isn't there is for the compiler to tell.
fn why_no_library(file: &Path) -> Option<String> {
    library(file).err().filter(|_| file.exists())
}

/// The same for a source file.
pub fn why_unread(file: &Path) -> Option<String> {
    const MOST: u64 = 16 << 20;
    let about = std::fs::metadata(file).ok()?;
    if !about.is_file() { Some("it isn't an ordinary file".into()) } else { (about.len() > MOST).then(|| format!("it has more than {} MB", MOST >> 20)) }
}

/// A number for all of this. The files are in it with what they say, not with their times.
pub fn mark(parts: &[&[u8]], files: &[PathBuf]) -> u64 {
    let mut all = FxHasher::default();
    let mut add = |one: &[u8]| {
        all.write_usize(one.len());
        all.write(one);
    };
    parts.iter().for_each(|one| add(one));
    for one in files {
        add(one.as_os_str().as_encoded_bytes());
        add(&bytes(one).unwrap_or_else(|one| one.to_string().into()));
    }
    all.finish()
}

/// What the compiler has said and made, and a number for everything that it has read.
pub struct Built {
    pub mark: u64,
    pub said: Value,
    pub program: Vec<u8>,
    pub pdb: Vec<u8>,
}

impl Built {
    /// Nobody knows what's in this project. The others keep their answers.
    pub fn failed(why: String) -> Built {
        Built { mark: 0, said: json!({ "files": [], "errors": [["", 0, why]] }), program: vec![], pdb: vec![] }
    }

    /// All of it is in one file, because others may check the same project right now.
    pub fn read(file: &Path) -> Option<Built> {
        let [said, program, pdb] = <[Vec<u8>; 3]>::try_from(kept_parts(file)?).ok()?;
        let [mark, said]: [Value; 2] = serde_json::from_slice(&said).ok()?;
        Some(Built { mark: mark.as_u64()?, said, program, pdb })
    }

    pub fn keep(&self, root: &Path, kept: &Path, file: &Path) -> std::io::Result<()> {
        keep_parts(root, kept, file, &[json!([self.mark, self.said]).to_string().as_bytes(), &self.program, &self.pdb])
    }
}

/// How each file in the cache begins: what it's for, how long its parts are, and the sum of all that.
fn first_line(of: &str, parts: &[&[u8]]) -> Vec<u8> {
    let sizes: Vec<usize> = parts.iter().map(|one| one.len()).collect();
    (json!({ "of": of, "parts": sizes, "sum": format!("{:016x}", crate::core::saved::mark((of, parts))) }).to_string() + "\n").into()
}

fn keep_parts(of: &Path, kept: &Path, file: &Path, parts: &[&[u8]]) -> std::io::Result<()> {
    let (all, place) = (file.parent().unwrap_or(kept), Passing::new(kept));
    if !file.exists() {
        throw_away_old(all);
    }
    let part = place.0.join("part");
    std::fs::write(&part, [first_line(&of.to_string_lossy(), parts), parts.concat()].concat())?;
    std::fs::create_dir_all(all)?;
    std::fs::rename(part, file)
}

/// One letter can change, the disk can be full, or somebody copies half of the folder. Then it's as if nothing was there, and it gets made anew.
fn kept_parts(file: &Path) -> Option<Vec<Vec<u8>>> {
    let all = std::fs::read(file).ok()?;
    let (first, mut rest) = all.split_at(all.iter().position(|one| *one == b'\n')? + 1);
    let said: Value = serde_json::from_slice(first).ok()?;
    let mut parts = vec![];
    for size in said["parts"].as_array()? {
        let (one, more) = rest.split_at_checked(size.as_u64()? as usize)?;
        parts.push(one);
        rest = more;
    }
    let is_whole = rest.is_empty() && first_line(said["of"].as_str()?, &parts) == first;
    is_whole.then(|| parts.into_iter().map(Vec::from).collect())
}

/// Nobody else throws away what's left of projects that are gone, or that nobody has compiled for a month. Whoever comes back waits a moment longer once.
/// The folder can also have files in it that somebody else has put there.
fn throw_away_old(all: &Path) {
    let is_ours = |name: &str| name.len() == 16 && name.bytes().all(|one| one.is_ascii_hexdigit());
    for one in std::fs::read_dir(all).into_iter().flatten().flatten().filter(|one| one.file_type().is_ok_and(|one| one.is_file()) && one.file_name().to_str().is_some_and(is_ours)) {
        let mut first = vec![];
        _ = std::fs::File::open(one.path()).and_then(|one| BufReader::new(std::io::Read::take(one, 1 << 16)).read_until(b'\n', &mut first));
        let Some(of) = serde_json::from_slice::<Value>(&first).ok().and_then(|one| Some(one["of"].as_str().filter(|_| one["sum"].is_string())?.to_string())) else { continue };
        let is_old = one.metadata().and_then(|one| one.modified()).is_ok_and(|one| one.elapsed().is_ok_and(|one| one.as_secs() > 30 * 24 * 60 * 60));
        if is_old || !Path::new(&of).try_exists().unwrap_or(true) {
            _ = std::fs::remove_file(one.path());
        }
    }
}

pub const WORKER: &str = include_str!("Worker.fs");

const CORE: &str = "FSharp.Core.dll";

/// The `FSharp.Core` that a project gets.
#[derive(Clone, Debug)]
pub struct FSharpCore {
    /// Where it lies, or where it would: one out of a package has no file of its own.
    pub path: PathBuf,
    pub what: Option<Arc<Vec<u8>>>,
}

impl Core {
    /// The library itself, and why it isn't the one that the project wants.
    pub fn find(&self, sdk: &Sdk, kept: &Path, compiler: &mut Option<Compiler>) -> (FSharpCore, Option<String>) {
        let own = FSharpCore { path: sdk.fsharp.join(CORE), what: None };
        match (self, &sdk.packed) {
            (Core::File(path), _) => match why_no_library(path) {
                None => (FSharpCore { path: path.clone(), what: None }, None),
                Some(why) => (own, Some(format!("the {CORE} that it gets built with can't be read: {why}. The compiler's own one counts instead"))),
            },
            (Core::Packed(names), Some(package)) => {
                let id = mark(&[package.as_os_str().as_encoded_bytes(), names.join(" ").as_bytes()], &[]);
                let file = kept.join(format!("dotnet/{id:016x}"));
                let known = kept_parts(&file).and_then(|one| <[Vec<u8>; 1]>::try_from(one).ok()).map(|[one]| Ok(one));
                let found = known.unwrap_or_else(|| {
                    if compiler.is_none() {
                        *compiler = Some(Compiler::start(sdk, kept, Compiler::SECONDS)?);
                    }
                    let Some(asked) = compiler else { return Err("nobody is there to ask".into()) };
                    let names: Vec<String> = names.iter().map(|one| format!("lib/{one}/{CORE}")).collect();
                    asked.unpack(package, &names).inspect(|one| _ = keep_parts(package, kept, &file, &[one]))
                });
                match found {
                    Ok(what) => (FSharpCore { path: kept.join(format!("dotnet/{id:016x}.packed/{CORE}")), what: Some(Arc::new(what)) }, None),
                    Err(why) => (own, Some(format!("{} can't be unpacked: {why}. The compiler's own {CORE} counts instead", package.display()))),
                }
            }
            _ => (own, None),
        }
    }
}

const FRIENDS: &str = "friends of this project.fs";
/// What the compiler shall do now. It runs in the folder where this lies.
const REQUEST: &str = "what to do.args";

/// Every file that gets a name out of a project is made here. An `AssemblyName` can be any text, also a path that leads somewhere else.
fn own_file(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let mut parts = Path::new(name).components();
    let is_plain = matches!((parts.next(), parts.next()), (Some(std::path::Component::Normal(one)), None) if one == name);
    if is_plain && !name.contains(['/', '\\', ':']) && !name.contains(char::is_control) { Ok(folder.join(name)) } else { Err(format!("{name:?} can't be the name of a file")) }
}

/// The compiler. It stays there for the next question.
pub struct Compiler {
    child: Child,
    ask: ChildStdin,
    answer: BufReader<ChildStdout>,
    /// What was in the libraries that it has read, as a number, and why it got one of them not at all.
    read: FxHashMap<PathBuf, (u64, Option<String>)>,
    /// Where it writes.
    place: Passing,
    /// The other projects that it has got so far, each in a folder of its own.
    made: Vec<PathBuf>,
}

impl Drop for Compiler {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Compiler {
    /// So many seconds of work are enough for each project that isn't large.
    pub const SECONDS: u32 = 300;

    pub fn start(sdk: &Sdk, kept: &Path, seconds: u32) -> Result<Compiler, String> {
        let file = kept.join(format!("dotnet/{:016x}", mark(&[WORKER.as_bytes(), sdk.fsharp.as_os_str().as_encoded_bytes()], &[sdk.fsharp.join("fsc.deps.json")])));
        let place = Passing::new(kept);
        let own = place.0.join("worker");
        let made = match kept_parts(&file).map(<[Vec<u8>; 1]>::try_from) {
            Some(Ok([known])) => std::fs::create_dir_all(&own).map(|()| known).map_err(|one| one.to_string()),
            _ => Self::make(sdk, &own).inspect(|one| _ = keep_parts(&sdk.fsharp, kept, &file, &[one])),
        };
        // It runs where nobody else writes, so it stays what it is
        let worker = own.join("Worker.dll");
        let is_there = made.and_then(|one| std::fs::write(&worker, one).and_then(|()| std::fs::copy(sdk.fsharp.join("fsc.runtimeconfig.json"), own.join("Worker.runtimeconfig.json"))).map_err(|one| one.to_string()));
        is_there.map_err(|one| format!("the part that asks the F# compiler can't be compiled: {one}"))?;
        let mut command = sdk.command();
        command.arg("exec").arg("--additionalprobingpath").arg(&sdk.fsharp).arg("--depsfile").arg(sdk.fsharp.join("fsc.deps.json")).arg(&worker).arg(seconds.to_string()).current_dir(&place.0);
        command.env("DOTNET_GCHeapHardLimit", format!("{:#x}", crate::alone::most_memory()));
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|one| format!("{}: {one}", sdk.dotnet.display()))?;
        let (ask, answer) = (child.stdin.take().ok_or("no way in")?, BufReader::new(child.stdout.take().ok_or("no way out")?));
        Ok(Compiler { child, ask, answer, read: FxHashMap::default(), place, made: vec![] })
    }

    fn make(sdk: &Sdk, folder: &Path) -> Result<Vec<u8>, String> {
        std::fs::create_dir_all(folder).map_err(|one| one.to_string())?;
        std::fs::write(folder.join("Worker.fs"), WORKER).map_err(|one| one.to_string())?;
        let mut args = sdk_args(sdk, &sdk.fsharp.join(CORE));
        args.extend(["--target:exe".into(), "--optimize-".into(), "-r:".to_string() + &sdk.fsharp.join("FSharp.Compiler.Service.dll").display().to_string(), "-o:Worker.dll".into(), "Worker.fs".into()]);
        std::fs::write(folder.join("args.rsp"), args.join("\n")).map_err(|one| one.to_string())?;
        let out = sdk.command().arg(sdk.fsharp.join("fsc.dll")).arg("@args.rsp").current_dir(folder).stdin(Stdio::null()).output().map_err(|one| one.to_string())?;
        std::fs::read(folder.join("Worker.dll")).map_err(|_| String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).trim().to_string())
    }

    /// Takes the first one of these files that's there out of a package.
    fn unpack(&mut self, package: &Path, names: &[String]) -> Result<Vec<u8>, String> {
        let (request, to) = (self.place.0.join(REQUEST), self.place.0.join("unpacked"));
        _ = std::fs::remove_file(&to);
        let args = ["--unpack".to_string(), package.display().to_string(), to.display().to_string()];
        std::fs::write(request, args.iter().chain(names).cloned().collect::<Vec<_>>().join("\0")).and_then(|()| writeln!(self.ask, "{REQUEST}")).and_then(|()| self.ask.flush()).map_err(|one| one.to_string())?;
        let mut line = String::new();
        self.answer.read_line(&mut line).map_err(|one| one.to_string())?;
        std::fs::read(to).map_err(|_| serde_json::from_str::<Value>(&line).ok().and_then(|one| Some(one["errors"][0][2].as_str()?.to_string())).unwrap_or_else(|| "nobody knows why".into()))
    }

    /// Compiles the files and says what's in them. The number for what it has read isn't there yet.
    /// `core`: see `Plan::core`. `seen`: the other projects that it leans on, with the names of their files.
    pub fn compile(&mut self, sdk: &Sdk, plan: &Plan, core: &FSharpCore, seen: &[(String, &[u8])]) -> Result<Built, String> {
        let [program, pdb] = [".dll", ".pdb"].map(|one| own_file(&self.place.0, &(plan.name.clone() + one)));
        let (program, pdb) = (program?, pdb?);
        _ = std::fs::remove_file(&program);
        // The compiler keeps what it has read, so something else needs another place
        let mut kept = |name: &str, what: &[u8]| {
            let folder = self.place.0.join(format!("{:016x}", mark(&[what], &[])));
            let file = own_file(&folder, name)?;
            if !file.exists() {
                std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, what)).map_err(|one| format!("{}: {one}", file.display()))?;
                self.made.push(file.clone());
            }
            Ok::<_, String>(file.display().to_string())
        };
        let core = match &core.what {
            Some(what) => PathBuf::from(kept(CORE, what)?),
            None => core.path.clone(),
        };
        let mut args = sdk_args(sdk, &core);
        args.retain(|one| !one.strip_prefix("-r:").is_some_and(|one| one != core.as_os_str() && has_name_of(&plan.others, Path::new(one))));
        args.extend(["--optimize-", "--crossoptimize-", "--tailcalls-", "--debug:portable", "--deterministic+", "--nowarn:988", "--ignorelinedirectives"].map(String::from));
        args.extend(plan.args.iter().cloned());
        let (mut has_changed, mut unread) = (false, vec![]);
        for one in &plan.others {
            let mark = mark(&[], std::slice::from_ref(one));
            let before = self.read.get(one);
            has_changed |= before.is_some_and(|before| before.0 != mark);
            let why = match before.filter(|one| one.0 == mark) {
                Some(known) => known.1.clone(),
                None => why_no_library(one),
            };
            // The compiler believes whatever stands in there. It can die of it, or never end
            match &why {
                Some(why) => unread.push(json!([one.display().to_string(), why])),
                None => args.push(format!("-r:{}", one.display())),
            }
            self.read.insert(one.clone(), (mark, why));
        }
        for (name, what) in seen {
            args.push(format!("-r:{}", kept(name, what)?));
        }
        args.push(format!("-o:{}", program.display()));
        // The SDK makes such a file, too
        if !plan.friends.is_empty() {
            let all: String = plan.friends.iter().map(|one| format!("[<assembly: System.Runtime.CompilerServices.InternalsVisibleTo {one:?}>]\n")).collect();
            args.push(kept(FRIENDS, format!("namespace FSharp\n{all}do ()\n").as_bytes())?);
        }
        args.extend(plan.files.iter().map(|one| one.display().to_string()));
        args.extend(plan.behind.iter().map(|one| format!("--read:{}", one.display())));
        // Names of files and texts out of a project can have line breaks in them, and nothing can have a zero
        if let Some(one) = args.iter().find(|one| one.contains('\0')) {
            return Err(format!("nobody can hand {one:?} to the compiler"));
        }
        std::fs::write(self.place.0.join(REQUEST), args.join("\0")).map_err(|one| format!("{REQUEST}: {one}"))?;
        // `serve` stays there for days, and each edit makes another one
        for name in seen.iter().map(|one| &one.0) {
            let all: Vec<PathBuf> = self.made.iter().filter(|one| one.ends_with(name)).cloned().collect();
            for old in all.iter().rev().skip(8).filter(|one| !args.iter().any(|arg| arg.strip_prefix("-r:").is_some_and(|arg| Path::new(arg) == **one))) {
                _ = std::fs::remove_dir_all(old.parent().unwrap_or(old));
                self.made.retain(|one| one != old);
            }
        }
        let mut said = Built::failed(String::new()).said;
        let (ask, answer) = (&mut self.ask, &mut self.answer);
        // If nobody listens any more, there's no answer either
        let mut tell = |what: String| _ = writeln!(ask, "{what}").and_then(|_| ask.flush());
        tell(format!("{}{REQUEST}", if has_changed { "\n" } else { "" }));
        loop {
            let mut line = String::new();
            let is_read = answer.read_line(&mut line).is_ok();
            // It tells what's in the files before it compiles them, so that's known even then
            let mut part: Value = Some(&line).filter(|_| is_read).and_then(|one| serde_json::from_str(one).ok()).unwrap_or_else(|| json!({ "stopped": "the F# compiler has stopped without an answer" }));
            if let Some(why) = part["stopped"].as_str() {
                said["errors"] = json!([["", 0, why]]);
                said["stopped"] = true.into();
                break;
            }
            let asked = |part: &Value, kind: &str| part[kind].as_array().map(|all| all.iter().map(|one| PathBuf::from(one.as_str().unwrap_or(""))).collect::<Vec<_>>());
            if let Some(all) = asked(&part, "can read texts") {
                tell(all.iter().map(|one| why_unread(one).unwrap_or_default()).collect::<Vec<_>>().join("\0"));
                continue;
            }
            if let Some(all) = asked(&part, "can read libraries") {
                tell(all.iter().map(|one| why_no_library(one).unwrap_or_default()).collect::<Vec<_>>().join("\0"));
                continue;
            }
            let is_last = part["errors"].is_array();
            part.as_object_mut().into_iter().flat_map(std::mem::take).for_each(|(key, value)| said[key] = value);
            if is_last {
                break;
            }
        }
        said["unread"] = unread.into();
        said["files"].as_array_mut().into_iter().for_each(|all| all.retain(|one| !one["file"].as_str().is_some_and(|one| Path::new(one).ends_with(FRIENDS))));
        let [program, pdb] = [program, pdb].map(|one| std::fs::read(one).unwrap_or_default());
        Ok(Built { mark: 0, said, program, pdb })
    }
}

fn sdk_args(sdk: &Sdk, core: &Path) -> Vec<String> {
    let mut args: Vec<String> = ["--nologo", "--noframework", "--targetprofile:netcore", "--nocopyfsharpcore"].map(String::from).into();
    args.push(format!("-r:{}", core.display()));
    args.extend(dlls(&sdk.refs).iter().map(|one| format!("-r:{}", one.display())));
    args
}

/// Everything that the compiler reads and that isn't in `Plan::files` or `Plan::others`.
pub fn sdk_mark(sdk: &Sdk) -> String {
    format!("{} {} {} {}", sdk.fsharp.display(), sdk.refs.display(), sdk.runtime.display(), sdk.version())
}
