//! MSBuild says what's in a project before any target runs. What can still change until the compiler gets it? Only what a target does, and .NET's own targets stand in files that come with it.
//! So nobody has to remember which of its thousands of names matter: this goes backwards from what the task `Fsc` gets, through every property, item, condition and task that leads into it.
//! Whatever isn't met on the way can't change what gets compiled, in the very SDK that's here. `what_reaches_the_compiler_in_a_real_build` asks real builds whether that's so.

use super::project::contents;
use super::targets::{self, Tag};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// How far the value of a property or an item gets while a build runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leads {
    Nowhere,
    /// Only to the libraries that it's compiled against. `packages` finds those in what `dotnet restore` has written.
    ToLibraries,
    ToCompiler,
}

/// What `Fsc` gets and what changes nothing of what the code means: which errors there are, what gets written beside the program, and what it's called.
/// Whatever isn't on this list counts, so an input that a newer SDK brings along does as well.
const MEANS_NOTHING: [&str; 44] = [
    "BaseAddress", "ChecksumAlgorithm", "CompressMetadata", "DebugSymbols", "DebugType", "DelaySign", "Deterministic", "DisabledWarnings", "DocumentationFile", "Embed", "EmbedAllSources", "GenerateInterfaceFile", "HighEntropyVA", "KeyFile", "LCID", "NoFramework",
    "NoInterfaceData", "NoOptimizationData", "Optimize", "OutputAssembly", "OutputRefAssembly", "ParallelCompilation", "PathMap", "PdbFile", "Prefer32Bit", "PreferredUILang", "ProvideCommandLineArgs", "PublicSign", "Resources", "SourceLink", "SubsystemVersion", "Tailcalls",
    "TreatWarningsAsErrors", "UseStandardResourceNames", "Utf8Output", "VersionFile", "VisualStudioStyleErrors", "WarningLevel", "WarningsAsErrors", "WarningsNotAsErrors", "WarnOn", "Win32IconFile", "Win32ManifestFile", "Win32ResourceFile",
];
/// `judge` looks at this one.
const PLATFORM: &str = "Platform";
const LIBRARIES: [&str; 3] = ["References", "ReferencePath", "CompilerTools"];

/// What .NET's own targets do to these on the way, and who does the same here. Everything else that one of them does to what the compiler gets counts as unknown.
const DONE_HERE: [(&str, &str); 7] = [
    // `made` in `ask_now` looks for what these two begin with
    ("@compile", "generatefsharptextresources"), ("@compile", "coreresgen"),
    // `ordered` in `ask_now`
    ("@compile", "fsharpsourcecodecompileorder"),
    // The same files once more, with something written behind their names, or without one that's there twice. A real build refuses that
    ("@compile", "checkforduplicateitems"), ("@compile", "defaultcopytopublishdirectorymetadata"),
    // A file with nothing in it but attributes of the program. Whom it calls a friend, `InternalsVisibleTo` says
    ("@compile", "coregenerateassemblyinfo"), ("@compile", "generatetargetframeworkmonikerattribute"),
];
/// Without one of these, nobody here knows what a build does. `Target::constants` does what the last three do.
const NEEDED: [&str; 5] = ["corecompile", "fsharpsourcecodecompileorder", "generatetargetframeworkdefineconstants", "generatenetcompatibledefineconstants", "addimplicitdefineconstants"];

/// These say which errors a task reports, and not what it finds out.
const ABOUT_ERRORS: [&str; 6] = ["ContinueOnError", "TreatWarningsAsErrors", "WarningsAsErrors", "WarningsNotAsErrors", "NoWarn", "MoreInformationLink"];
/// What gets copied to where the program lies. Whoever puts something else in there has another program.
const PROGRAM: &str = "@intermediateassembly";
/// Behind these, or in front of some of them, the program is finished, or it's no build at all.
const NO_BUILD: [&str; 13] = ["pack", "publish", "generatenuspec", "prepareforpublish", "_getpackagefiles", "computefilestopublish", "clean", "rebuild", "vstest", "run", "restore", "_publishbuildalternative", "_publishnobuildalternative"];

/// A property as `$name` and an item as `@name`, in small letters.
type Names = FxHashSet<String>;

/// What .NET's own files say, as far as anybody has to know it.
#[derive(Default)]
pub struct Reach {
    leads: FxHashMap<String, Leads>,
    /// All names that stand somewhere in there.
    asked: Names,
    /// Properties that decide which targets run while something gets built.
    orders: Names,
    pub targets: FxHashSet<String>,
    /// Those that have a part in what gets compiled, or that call one that has.
    needed: FxHashSet<String>,
    pub tasks: FxHashSet<String>,
}

impl Reach {
    /// Whoever writes a target of his own under this name takes something away from the compiler.
    pub fn is_needed(&self, target: &str) -> bool {
        self.needed.contains(target)
    }


    pub fn leads(&self, name: &str) -> Leads {
        self.leads.get(name).copied().unwrap_or(Leads::Nowhere)
    }

    pub fn is_asked(&self, name: &str) -> bool {
        self.asked.contains(name)
    }

    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.asked.iter()
    }

    pub fn is_order(&self, name: &str) -> bool {
        self.orders.contains(name)
    }

    /// The same files say the same each time, and every project here has nearly all of them.
    pub fn of(files: &[PathBuf]) -> Result<Arc<Reach>, String> {
        static KNOWN: Mutex<Vec<(u64, Arc<Reach>)>> = Mutex::new(vec![]);
        // Beside this one lies what MSBuild takes its own tasks from, and no project names it
        let tasks = files.iter().filter(|one| one.file_name().is_some_and(|one| one == "Microsoft.Common.CurrentVersion.targets")).map(|one| one.with_file_name("Microsoft.Common.tasks"));
        let all: Vec<PathBuf> = files.iter().cloned().chain(tasks).collect();
        let about = |one: &PathBuf| std::fs::metadata(one).ok().map(|one| (one.len(), one.modified().ok()));
        let mark = super::project::mark(&[format!("{:?}", all.iter().map(|one| (one, about(one))).collect::<Vec<_>>()).as_bytes()], &[]);
        if let Some(known) = KNOWN.lock().unwrap_or_else(|one| one.into_inner()).iter().find(|one| one.0 == mark) {
            return Ok(known.1.clone());
        }
        let read = |one: &PathBuf| contents(one).ok().and_then(|one| String::from_utf8(one).ok()).and_then(|one| targets::read(&one)).ok_or_else(|| format!("nobody here can read {}", one.display()));
        let tags = all.iter().map(|one| Ok((one.to_string_lossy().replace('\\', "/").to_lowercase(), read(one)?))).collect::<Result<Vec<_>, String>>()?;
        let left = left(&all, &tags);
        let found = Arc::new(Self::read(&tags, &left)?);
        let mut known = KNOWN.lock().unwrap_or_else(|one| one.into_inner());
        if known.len() >= 50 {
            known.clear();
        }
        known.push((mark, found.clone()));
        Ok(found)
    }

    /// Each file with its path, in small letters. `left`: what isn't read here.
    pub fn read(files: &[(String, Tag)], left: &[Left]) -> Result<Reach, String> {
        let mut all = Flow::default();
        let gates = gates(files);
        for (name, tag) in files {
            all.visit(&tag.inside, gates.get(name).unwrap_or(&Names::default()), None);
        }
        if NEEDED.iter().any(|one| !all.targets.contains_key(*one)) || !all.tasks.contains("exec") || all.compiler.is_empty() {
            return Err("nobody can tell what .NET's own files do".into());
        }
        let calls = all.calls();
        let first = |is_it: bool| -> Names { all.compiler.iter().filter(|one| is_in(&LIBRARIES, &one.0) == is_it && !is_in(&MEANS_NOTHING, &one.0) && one.0 != PLATFORM).flat_map(|one| one.1.iter().cloned()).collect() };
        let mut ends = [(Leads::ToCompiler, first(false)), (Leads::ToLibraries, first(true))];
        let mut leads: FxHashMap<String, Leads> = FxHashMap::default();
        let sure = all.sure();
        loop {
            let before = ends.each_ref().map(|one| one.1.len());
            for (to, first) in &mut ends {
                all.behind(first).into_iter().for_each(|name| _ = leads.entry(name).and_modify(|one| *one = (*to).max(*one)).or_insert(*to));
                // Whoever decides that one of these targets runs only has to decide it for somebody who calls it
                first.extend(all.deciders(&calls, &sure, &|name| leads.get(name).is_some_and(|one| *one >= *to)));
            }
            for one in left {
                let missed = all.misses(one, &sure, &leads);
                ends.iter_mut().filter(|one| one.0 == missed).for_each(|end| end.1.extend(one.asks.iter().cloned()));
            }
            if ends.each_ref().map(|one| one.1.len()) == before {
                break;
            }
        }
        leads.insert(PROGRAM.into(), Leads::ToCompiler);
        let orders = Flow::orders(&calls);
        let mut needed: FxHashSet<String> = NEEDED.iter().copied().chain(DONE_HERE.iter().map(|one| one.1)).map(String::from).collect();
        needed.extend(all.does.iter().filter(|one| one.1.iter().any(|one| leads.contains_key(one))).map(|one| one.0.clone()));
        let more = callers(&calls, &mut needed.iter().map(|one| one.as_str()).collect());
        needed.extend(more);
        let asked = all.into.iter().flat_map(|(to, from)| from.iter().flat_map(|one| &one.1).chain([to])).chain(all.compiler.iter().flat_map(|one| &one.1)).chain(all.mentioned.iter()).cloned().collect();
        Ok(Reach { leads, asked, orders, needed, targets: all.targets.into_keys().collect(), tasks: all.tasks })
    }
}

/// All targets that call one of these, in one step or in several.
fn callers<'a>(calls: &'a [Calls], have: &mut FxHashSet<&'a str>) -> Vec<String> {
    let mut found = vec![];
    loop {
        let new: Vec<&str> = calls.iter().filter(|one| !have.contains(one.name.as_str()) && one.calls.iter().any(|one| have.contains(one.as_str()))).map(|one| one.name.as_str()).collect();
        if new.is_empty() {
            return found;
        }
        found.extend(new.iter().map(|one| one.to_string()));
        have.extend(new);
    }
}

fn is_in(all: &[&str], one: &str) -> bool {
    all.iter().any(|two| two.eq_ignore_ascii_case(one))
}

/// All properties and items that a text asks for. `%(Compile.Link)` asks for an item as well, and what has no dot behind it is about the one that's meant anyway.
fn names(text: &str) -> impl Iterator<Item = String> {
    text.match_indices(['$', '@', '%']).filter_map(|(at, kind)| {
        let rest = text[at + 1..].strip_prefix('(')?.trim_start();
        let name = targets::name_in(rest);
        let is_one = !name.is_empty() && (kind != "%" || rest[name.len()..].trim_start().starts_with('.'));
        // `@(Mine->'x')`: the arrow's first half looks as if it belonged to the name
        is_one.then(|| format!("{}{}", if kind == "$" { '$' } else { '@' }, name.trim_end_matches('-').to_lowercase()))
    })
}

/// One of .NET's own files that some project gets and this one doesn't, such as its SourceLink where a project brings its own.
pub struct Left {
    /// What has decided that.
    asks: Names,
    /// What stands in there, and in all that it would have brought along. `None`: nobody knows.
    has: Option<Vec<Tag>>,
}

/// Every import in a file, with all that decides whether it counts.
fn imports(file: &Tag) -> Vec<(&Tag, Names)> {
    let (mut found, mut todo): (Vec<(&Tag, Names)>, Vec<(&Tag, Names)>) = (vec![], file.inside.iter().map(|one| (one, Names::default())).collect());
    while let Some((one, before)) = todo.pop() {
        let own: Names = before.into_iter().chain(names(one.said("Condition"))).collect();
        match &*one.name {
            "Import" => found.push((one, own)),
            "ImportGroup" | "Choose" | "When" | "Otherwise" => todo.extend(one.inside.iter().map(|one| (one, own.clone()))),
            _ => {}
        }
    }
    found
}

/// Where an import leads, as seen from its own file. Most of them say so, and without a slash behind it.
fn beside(import: &Tag) -> String {
    let named = import.said("Project").replace('\\', "/");
    named.strip_prefix("$(MSBuildThisFileDirectory)").unwrap_or(&named).to_string()
}

/// The name of the file that an import is about. `None`: the name itself is a value. MSBuild has said then which file that is, and if it's none of .NET's it gets read as one of the project's.
/// What belongs to another SDK is only there if somebody has installed that.
fn name_of(import: &Tag) -> Option<String> {
    let name = beside(import).rsplit('/').next().unwrap_or("").to_lowercase();
    (!name.is_empty() && !name.contains(['$', '*']) && import.said("Sdk").is_empty()).then_some(name)
}

/// All files that an import can mean, with any folder in the place of one that's a value. `None`: nobody can tell.
fn places(from: &Path, import: &Tag) -> Option<Vec<PathBuf>> {
    let named = beside(import);
    let mut all = vec![from.parent().filter(|_| !named.starts_with(['$', '/']))?.to_path_buf()];
    for part in named.split('/') {
        let inside = |one: PathBuf| std::fs::read_dir(one).into_iter().flatten().flatten().map(|one| one.path()).filter(|one| one.is_dir());
        all = if part.contains('$') { all.into_iter().flat_map(inside).collect() } else { all.into_iter().map(|one| one.join(part)).collect() };
    }
    Some(all.into_iter().filter(|one| one.is_file()).collect())
}

fn left(paths: &[PathBuf], files: &[(String, Tag)]) -> Vec<Left> {
    let there: FxHashSet<&str> = files.iter().filter_map(|one| one.0.rsplit('/').next()).collect();
    let whole = |mut todo: Vec<PathBuf>| -> Option<Vec<Tag>> {
        let (mut seen, mut found): (FxHashSet<PathBuf>, Vec<Tag>) = (FxHashSet::default(), vec![]);
        while let Some(path) = todo.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let tag = contents(&path).ok().and_then(|one| String::from_utf8(one).ok()).and_then(|one| targets::read(&one)).filter(|_| seen.len() < 100)?;
            for (one, _) in imports(&tag) {
                if name_of(one).is_none_or(|one| !there.contains(&*one)) {
                    todo.extend(places(&path, one)?);
                }
            }
            found.push(tag);
        }
        Some(found)
    };
    let mut found = vec![];
    for (path, (_, tag)) in std::iter::zip(paths, files) {
        for (one, asks) in imports(tag).into_iter().filter(|one| name_of(one.0).is_some_and(|one| !there.contains(&*one))) {
            found.push(Left { asks, has: places(path, one).and_then(whole) });
        }
    }
    found
}

/// What decides whether a file is read at all: the conditions of whoever imports it, and of whoever imports that one.
fn gates(files: &[(String, Tag)]) -> FxHashMap<String, Names> {
    let mut gates: FxHashMap<String, Names> = FxHashMap::default();
    let mut imports: Vec<(&str, Vec<&str>, Names)> = vec![];
    let named = |name: &str, sdk: &str| -> Vec<&str> {
        let is_it = |file: &str| file.strip_suffix(name).is_some_and(|one| one.is_empty() || one.ends_with('/')) && (sdk.is_empty() || file.contains(&format!("/{sdk}/")));
        files.iter().map(|one| &*one.0).filter(|one| !name.is_empty() && is_it(one)).collect()
    };
    for (file, tag) in files {
        for (one, own) in self::imports(tag) {
            // Many of them are called `Sdk.props`, each in an SDK of its own
            let name = beside(one).rsplit('/').next().unwrap_or("").to_lowercase();
            imports.push((file, named(&name, &one.said("Sdk").split('/').next().unwrap_or("").to_lowercase()), own));
        }
    }
    loop {
        let before: usize = gates.values().map(|one| one.len()).sum();
        for (from, all, own) in &imports {
            let more: Names = gates.get(*from).into_iter().flatten().chain(own).cloned().collect();
            all.iter().for_each(|to| gates.entry(to.to_string()).or_default().extend(more.iter().cloned()));
        }
        if gates.values().map(|one| one.len()).sum::<usize>() == before {
            return gates;
        }
    }
}

/// Which names go into which others.
#[derive(Default)]
struct Flow {
    /// For each name, all that it gets its value from, each with the target that does that. `None`: that's before any target runs.
    into: FxHashMap<String, Vec<(Option<String>, Names)>>,
    /// What the compiler gets, by the names of its inputs.
    compiler: Vec<(String, Names)>,
    /// What each target says about which ones run before it or behind it, and what it calls.
    targets: FxHashMap<String, Order>,
    /// The names that each target gives a value to.
    does: FxHashMap<String, Names>,
    /// What the properties in there can be, and whether that hangs on anything.
    values: FxHashMap<String, Vec<(String, bool)>>,
    mentioned: Names,
    tasks: FxHashSet<String>,
}

#[derive(Default)]
struct Order {
    /// Whoever runs this one runs these as well.
    calls: Vec<String>,
    /// And this one runs with each of these.
    with: Vec<String>,
    /// What its condition asks for.
    when: Names,
}

/// The same with the names of the targets, and all names that were asked for on the way there.
struct Calls<'a> {
    name: &'a String,
    calls: FxHashSet<String>,
    with: FxHashSet<String>,
    asks: Names,
}

impl Flow {
    /// `when`: all that decides whether somebody gets here. `target`: whose inside this is.
    fn visit(&mut self, all: &[Tag], when: &Names, target: Option<&str>) {
        let also = |tag: &Tag| -> Names { when.iter().cloned().chain(names(tag.said("Condition"))).collect() };
        for tag in all {
            let here = also(tag);
            match &*tag.name {
                "PropertyGroup" => {
                    for one in &tag.inside {
                        let name = format!("${}", one.name.to_lowercase());
                        self.values.entry(name.clone()).or_default().push((one.text.clone(), !here.is_empty() || !one.said("Condition").is_empty()));
                        self.add(name, here.iter().cloned().chain(names(&one.text)).chain(names(one.said("Condition"))), target);
                    }
                }
                "ItemGroup" | "ItemDefinitionGroup" => {
                    for one in &tag.inside {
                        let said = one.said.iter().chain(one.inside.iter().flat_map(|one| &one.said)).flat_map(|one| names(&one.1));
                        self.add(format!("@{}", one.name.to_lowercase()), here.iter().cloned().chain(said).chain(one.inside.iter().flat_map(|one| names(&one.text))), target);
                    }
                }
                "Choose" | "When" | "Otherwise" | "ImportGroup" => self.visit(&tag.inside, &here, target),
                "Import" | "Sdk" | "ProjectExtensions" => self.mentioned.extend(tag.said.iter().flat_map(|one| names(&one.1))),
                "UsingTask" if target.is_none() => _ = self.tasks.insert(targets::last(tag.said("TaskName"))),
                "Target" if target.is_none() => {
                    let name = tag.said("Name").trim().to_lowercase();
                    let order = self.targets.entry(name.clone()).or_default();
                    order.calls.push(tag.said("DependsOnTargets").into());
                    order.when.extend(here.iter().cloned());
                    order.with.extend(["BeforeTargets", "AfterTargets"].map(|one| tag.said(one).to_string()));
                    self.mentioned.extend(tag.said.iter().flat_map(|one| names(&one.1)));
                    self.visit(&tag.inside, &here, Some(&name));
                }
                _ => {
                    let Some(name) = target else { continue };
                    let inputs: Vec<&(String, String)> = tag.said.iter().filter(|one| one.0 != "Condition" && !is_in(&ABOUT_ERRORS, &one.0)).collect();
                    let gets: Names = here.iter().cloned().chain(inputs.iter().flat_map(|one| names(&one.1))).collect();
                    self.mentioned.extend(tag.said.iter().flat_map(|one| names(&one.1)));
                    for out in &tag.inside {
                        let to = [("PropertyName", '$'), ("ItemName", '@')].map(|(key, kind)| (out.input(key).trim().to_lowercase(), kind));
                        for (one, kind) in to.into_iter().filter(|one| !one.0.is_empty()) {
                            self.add(format!("{kind}{one}"), gets.iter().cloned().chain(names(out.said("Condition"))), target);
                        }
                    }
                    match &*targets::last(&tag.name) {
                        "fsc" if name == "corecompile" => {
                            self.compiler.extend(inputs.iter().map(|one| (one.0.clone(), names(&one.1).collect())));
                            // Files in other languages don't go to the compiler. That's what its condition is about
                            self.compiler.push(("Condition".into(), here.into_iter().filter(|one| one != "@_corecompileresourceinputs").collect()));
                        }
                        kind @ ("calltarget" | "msbuild" | "onerror") => {
                            let calls = tag.input(if kind == "onerror" { "ExecuteTargets" } else { "Targets" }).to_string();
                            self.targets.entry(name.into()).or_default().calls.push(calls);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn add(&mut self, to: String, from: impl Iterator<Item = String>, target: Option<&str>) {
        if let Some(one) = target {
            self.does.entry(one.into()).or_default().insert(to.clone());
        }
        if target.is_none_or(|one| !DONE_HERE.contains(&(&to, one))) {
            self.into.entry(to).or_default().push((target.map(String::from), from.collect()));
        }
    }

    /// All names that decide what these are at the moment when the compiler gets them. What MSBuild has said about one of them has everything in it that came before.
    fn behind(&self, first: &Names) -> Names {
        let from = |one: &String, runs: bool| self.into.get(one).into_iter().flatten().filter(move |one| one.0.is_some() == runs).flat_map(|one| &one.1).cloned().collect::<Vec<_>>();
        let (mut seen, mut todo): (Names, Vec<String>) = (Names::default(), first.iter().cloned().collect());
        while let Some(one) = todo.pop() {
            if seen.insert(one.clone()) {
                todo.extend(from(&one, true));
            }
        }
        // The values that they have by then come from before. Nobody has to follow what MSBuild gets asked for anyway
        let is_known = |one: &str| is_in(if one.starts_with('$') { &targets::PROPERTIES } else { &targets::ITEMS }, &one[1..]);
        todo.extend(seen.iter().filter(|one| !is_known(one)).flat_map(|one| from(one, false)).collect::<Vec<_>>());
        while let Some(one) = todo.pop() {
            if seen.insert(one.clone()) && !is_known(&one) {
                todo.extend(from(&one, false));
            }
        }
        seen
    }

    /// The targets that somebody gets to before the compiler in every build, whatever a project says: in MSBuild's own order, from `Build` on. Each one's own condition counts for what it
    /// does, and not here. But one with a condition may not call anybody.
    fn sure(&self) -> FxHashSet<&str> {
        // All that it calls in any case, or that run with it
        let mut hooks: FxHashMap<String, [Vec<&str>; 2]> = FxHashMap::default();
        for (name, one) in &self.targets {
            for (at, text) in one.with.iter().enumerate() {
                self.always(text, 0).into_iter().for_each(|whom| hooks.entry(whom).or_default()[at % 2].push(name));
            }
        }
        let (mut seen, mut todo) = (FxHashSet::default(), vec![("build".to_string(), false)]);
        // `true`: all that comes before it is done
        while let Some((name, is_ready)) = todo.pop() {
            let Some((name, one)) = self.targets.get_key_value(&name) else { continue };
            let with = |at: usize| hooks.get(name).map(|one| one[at].iter().rev().map(|one| (one.to_string(), false)).collect::<Vec<_>>()).unwrap_or_default();
            if is_ready {
                if name == "corecompile" {
                    break;
                }
                todo.extend(with(1));
            } else if seen.insert(name.as_str()) {
                todo.push((name.clone(), true));
                todo.extend(with(0));
                // `Build` only asks whether there's such a configuration, and otherwise there's no program
                if one.when.is_empty() || name == "build" {
                    todo.extend(self.always(one.calls.first().map_or("", |one| one), 0).into_iter().rev().map(|one| (one, false)));
                }
            }
        }
        seen
    }

    /// The names in such a list that are there in any case. Whoever writes a new list into a property without the old one in it takes that one away.
    fn always(&self, text: &str, deep: usize) -> Vec<String> {
        let mut found = vec![];
        for one in text.split(';').map(|one| one.trim().to_lowercase()).filter(|one| !one.is_empty()) {
            let Some(name) = one.strip_prefix("$(").and_then(|one| one.strip_suffix(')')).map(|one| format!("${one}")).filter(|_| deep < 20) else {
                found.extend(Some(one).filter(|one| !one.contains(['$', '@', '%'])));
                continue;
            };
            let itself = format!("$({})", &name[1..]);
            let (more, new): (Vec<_>, Vec<_>) = self.values.get(&name).into_iter().flatten().partition(|one| one.0.to_lowercase().contains(&itself));
            let without = |text: &str| self.always(&text.to_lowercase().replace(&itself, ""), deep + 1);
            let mut all = new.iter().map(|one| without(&one.0));
            let first = all.next().unwrap_or_default();
            let others: Vec<Vec<String>> = all.collect();
            found.extend(first.into_iter().filter(|one| others.iter().all(|other| other.contains(one))));
            found.extend(more.iter().filter(|one| !one.1).flat_map(|one| without(&one.0)));
        }
        found
    }

    /// How far one of the files that aren't read here would have got. Whoever has left it out has changed that much.
    fn misses(&self, one: &Left, sure: &FxHashSet<&str>, leads: &FxHashMap<String, Leads>) -> Leads {
        let Some(all) = &one.has else { return Leads::ToCompiler };
        let mut its = Flow::default();
        all.iter().for_each(|one| its.visit(&one.inside, &Names::default(), None));
        if !its.compiler.is_empty() {
            return Leads::ToCompiler;
        }
        let of = |one: &String| if one == PROGRAM { Leads::ToCompiler } else { leads.get(one).copied().unwrap_or(Leads::Nowhere) };
        let does = |target: &String| if NEEDED.contains(&target.as_str()) { Leads::ToCompiler } else { self.does.get(target).into_iter().flatten().map(of).max().unwrap_or(Leads::Nowhere) };
        let calls = its.calls();
        let called = calls.iter().flat_map(|one| &one.calls).filter(|one| !sure.contains(one.as_str()));
        its.into.keys().chain(its.does.values().flatten()).map(of).chain(its.targets.keys().chain(called).map(does)).max().unwrap_or(Leads::Nowhere)
    }

    /// For each target with a part in it that doesn't run in any case: what the conditions ask for of all those that call it, in one step or in several.
    fn deciders(&self, calls: &[Calls], sure: &FxHashSet<&str>, counts: &dyn Fn(&str) -> bool) -> Names {
        let does = |target: &str| NEEDED.contains(&target) || self.does.get(target).is_some_and(|one| one.iter().any(|to| counts(to) && !DONE_HERE.contains(&(to, target))));
        let mut todo: Vec<&str> = self.targets.keys().map(|one| &**one).filter(|one| does(one) && !sure.contains(one)).collect();
        let (mut seen, mut found): (FxHashSet<&str>, Names) = (todo.iter().copied().collect(), Names::default());
        while let Some(name) = todo.pop() {
            for one in calls.iter().filter(|one| one.calls.contains(name)) {
                found.extend(self.targets[one.name].when.iter().cloned());
                todo.extend(Some(one.name.as_str()).filter(|one| !sure.contains(one) && seen.insert(one)));
            }
            // It runs with somebody, so it hangs on whether that one gets a turn
            for one in calls.iter().filter(|one| one.name == name).flat_map(|one| &one.with).filter_map(|one| self.targets.get_key_value(one)) {
                todo.extend(Some(one.0.as_str()).filter(|one| !sure.contains(one) && seen.insert(one)));
            }
        }
        found
    }

    fn calls(&self) -> Vec<Calls<'_>> {
        let filled = |text: &str| -> (FxHashSet<String>, Names) {
            let (mut found, mut asked, mut todo) = (FxHashSet::default(), Names::default(), vec![text.to_string()]);
            while let Some(one) = todo.pop() {
                found.extend(one.split(';').map(|one| one.trim().to_lowercase()).filter(|one| !one.is_empty() && !one.contains(['$', '@', '%'])));
                let new: Vec<String> = names(&one).filter(|one| asked.insert(one.clone())).collect();
                todo.extend(new.iter().filter_map(|one| self.values.get(one)).flatten().map(|one| one.0.clone()));
            }
            (found, asked)
        };
        self.targets.iter().map(|(name, one)| {
            let ((calls, asks), (with, others)) = (filled(&one.calls.join(";")), filled(&one.with.join(";")));
            Calls { name, calls, with, asks: asks.into_iter().chain(others).collect() }
        }).collect()
    }

    /// The properties that say which targets run, as long as it's about a target that runs when something gets built.
    fn orders(all: &[Calls]) -> Names {
        let mut run: FxHashSet<&str> = ["build"].into_iter().collect();
        loop {
            let before = run.len();
            for one in all.iter().filter(|one| !NO_BUILD.contains(&one.name.as_str())) {
                if run.contains(one.name.as_str()) || one.with.iter().any(|one| run.contains(one.as_str())) {
                    run.insert(one.name);
                    run.extend(one.calls.iter().map(|one| one.as_str()).filter(|one| !NO_BUILD.contains(one)));
                }
            }
            if run.len() == before {
                break;
            }
        }
        all.iter().filter(|one| run.contains(one.name.as_str())).flat_map(|one| one.asks.iter().cloned()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Reach {
        const NEEDS: &str = r#"<UsingTask TaskName="Exec" /><Target Name="GenerateTargetFrameworkDefineConstants" /><Target Name="GenerateNETCompatibleDefineConstants" /><Target Name="AddImplicitDefineConstants" /><Target Name="FSharpSourceCodeCompileOrder" />"#;
        Reach::read(&[("a.targets".into(), targets::read(&format!("<Project>{NEEDS}{text}</Project>")).unwrap())], &[]).unwrap()
    }

    /// A project can keep .NET's own files out. That only counts if one of them would have had a part in it, or if nobody can read it.
    #[test]
    fn what_was_left_out() {
        let dir = std::env::temp_dir().join(format!("holds-left-out-{}", std::process::id()));
        let write = |name: &str, text: &str| {
            std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            std::fs::write(dir.join(name), format!("<Project>{text}</Project>")).unwrap();
        };
        let sets = |name: &str| format!("<Target Name='T' BeforeTargets='CoreCompile'><PropertyGroup><{name}>1</{name}></PropertyGroup></Target>");
        write("own/names.targets", &sets("SourceLink"));
        write("own/sets.targets", &sets("DefineConstants"));
        write("own/further.targets", "<Import Project='../$(Which)/deep.targets' />");
        write("one/deep.targets", &sets("Title"));
        write("two/deep.targets", &sets("Nullable"));
        write("own/finds.targets", &sets("Folder"));
        write("own/calls.targets", "<Target Name='T' BeforeTargets='Build' DependsOnTargets='Sometimes' />");
        write("own/broken.targets", "<");
        write("own/other.targets", "<Import Project='$(Somewhere)/x.targets' />");
        for (name, wanted) in [("names", Leads::Nowhere), ("nobody", Leads::Nowhere), ("finds", Leads::ToLibraries), ("sets", Leads::ToCompiler), ("further", Leads::ToCompiler), ("calls", Leads::ToCompiler), ("broken", Leads::ToCompiler), ("other", Leads::ToCompiler)] {
            let text = format!(r#"<UsingTask TaskName="Exec" /><PropertyGroup><Keep Condition="$(Mine)">1</Keep></PropertyGroup><Import Project="$(MSBuildThisFileDirectory){name}.targets" Condition="$(Keep)" /><Target Name="GenerateTargetFrameworkDefineConstants" /><Target Name="GenerateNETCompatibleDefineConstants" /><Target Name="AddImplicitDefineConstants" />
                <Target Name="FSharpSourceCodeCompileOrder" /><Target Name="Sometimes"><PropertyGroup><Nullable>1</Nullable></PropertyGroup></Target><Target Name="CoreCompile"><Fsc Sources="@(Compile)" DefineConstants="$(DefineConstants)" Nullable="$(Nullable)" SourceLink="$(SourceLink)" References="$(Folder)" /></Target>"#);
            // What `of` has read once, it knows by its name, size and time
            let first = format!("own/first-{name}.targets");
            write(&first, &text);
            assert_eq!(Reach::of(&[dir.join(first)]).unwrap().leads("$mine"), wanted, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_a_name_leads() {
        let all = of(r#"<PropertyGroup><Way Condition="'$(Switch)' == 'on'">$([System.String]::Copy('$(Else)').Trim())</Way><Language>F#</Language></PropertyGroup>
            <Choose><When Condition="'$(Chosen)' == ''"><PropertyGroup><Way>x</Way></PropertyGroup></When></Choose><ItemGroup><Kinds Include="a" Size="$(Size)"><More Condition="$(Inner)">1</More></Kinds></ItemGroup>
            <Target Name="Set" Condition="'$(Whether)' != ''"><PropertyGroup><DefineConstants>$(DefineConstants);$(Way)</DefineConstants></PropertyGroup><Own In="%(Kinds.Identity)" NoWarn="$(Quiet)" Condition="$(If)"><Output TaskParameter="A" PropertyName="Nullable" Condition="$(Then)" /></Own></Target>
            <Target Name="CoreCompile"><Fsc Sources="@(Compile->'%(FullPath)')" DefineConstants="$(DefineConstants)" Nullable="$(Nullable)" References="@(ReferencePath)" NoWarn="$(Quiet)" WarningsAsErrors="$(Errors)" Novel="$( Novel )" /></Target>
            <Target Name="First" Condition="$(Before)" DependsOnTargets="Second" /><Target Name="Second" Condition="$(Between)"><CallTarget Targets="Set" /></Target><Target Name="Third" Condition="$(Apart)" DependsOnTargets="Pack" />
            <Target Name="Find"><Look At="$(Folder)"><Output TaskParameter="A" ItemName="ReferencePath" /></Look></Target><Target Name="Pack"><Look At="$(Version)"><Output TaskParameter="A" ItemName="Packed" /></Look></Target>"#);
        for one in ["$way", "$switch", "$else", "$chosen", "$whether", "@kinds", "$size", "$inner", "$if", "$then", "$novel", "$before", "$between", "@compile", "$nullable", "$defineconstants", "@intermediateassembly"] {
            assert_eq!(all.leads(one), Leads::ToCompiler, "{one}");
        }
        assert!(all.leads("$folder") == Leads::ToLibraries && all.leads("@referencepath") == Leads::ToLibraries);
        for one in ["$quiet", "$errors", "$version", "@packed", "$never", "$apart"] {
            assert_eq!(all.leads(one), Leads::Nowhere, "{one}");
        }
        assert!(all.is_asked("$version") && all.is_asked("$errors") && !all.is_asked("$never"));
    }

    /// A file that's only read if somebody wants it, and whoever wants it is asked in the file before.
    #[test]
    fn what_decides_which_files_count() {
        let first = r#"<Project><UsingTask TaskName="Exec" /><Target Name="GenerateTargetFrameworkDefineConstants" /><Target Name="GenerateNETCompatibleDefineConstants" /><Target Name="AddImplicitDefineConstants" /><Target Name="FSharpSourceCodeCompileOrder" />
            <Target Name="CoreCompile"><Fsc Sources="@(Compile)" /></Target><ImportGroup Condition="'$(Outer)' != ''"><Import Project="$(Here)/Two.targets" Condition="$(Wanted)" /></ImportGroup></Project>"#;
        let files = [("one.targets", first), ("two.targets", r#"<Project><Import Project="three.targets" Condition="$(Again)" /></Project>"#), ("three.targets", r#"<Project><Target Name="T"><ItemGroup><Compile Include="x.fs" /></ItemGroup></Target></Project>"#)];
        let all = Reach::read(&files.map(|one| (one.0.to_string(), targets::read(one.1).unwrap())), &[]).unwrap();
        for one in ["$outer", "$wanted", "$again"] {
            assert_eq!(all.leads(one), Leads::ToCompiler, "{one}");
        }
    }

    #[test]
    fn which_targets_run_in_a_build() {
        let all = of(r#"<PropertyGroup><BuildDependsOn>CoreBuild;$(More)</BuildDependsOn><More>$(EvenMore)</More></PropertyGroup><Target Name="Build" DependsOnTargets="$(BuildDependsOn)" /><Target Name="CoreBuild"><CallTarget Targets="$(Called)" /></Target>
            <Target Name="CoreCompile" AfterTargets="CoreBuild"><Fsc Sources="@(Compile)" /><CallTarget Targets="$(Triggered)" /></Target><Target Name="Hook" BeforeTargets="$(Whom);CoreCompile" DependsOnTargets="$(Hooked)" /><Target Name="Pack" AfterTargets="Build" DependsOnTargets="$(PackDependsOn)" />"#);
        for one in ["$builddependson", "$more", "$evenmore", "$called", "$triggered", "$whom", "$hooked"] {
            assert!(all.is_order(one), "{one}");
        }
        assert!(!all.is_order("$packdependson") && !all.is_order("@compile"));
    }

    /// Who decides that one of them runs, if it doesn't run in any case.
    #[test]
    fn who_decides_whether_a_target_runs() {
        let of = |hook: &str, first: &str| of(&format!(r#"<PropertyGroup><FirstDependsOn>{first}</FirstDependsOn><FirstDependsOn Condition="$(Odd)">$(FirstDependsOn);Else</FirstDependsOn></PropertyGroup><Target Name="Build" DependsOnTargets="First;CoreCompile;Last" /><Target Name="First" DependsOnTargets="$(FirstDependsOn)" />
            <Target Name="Sets" {hook}><PropertyGroup><Way>1</Way></PropertyGroup></Target><Target Name="Else" /><Target Name="Maybe" Condition="$(Wish)" DependsOnTargets="Sets" BeforeTargets="CoreCompile" /><Target Name="Last" DependsOnTargets="Sets" /><Target Name="Hooked" Condition="$(Hook)" BeforeTargets="CoreCompile" />
            <Target Name="CoreCompile"><Fsc Sources="@(Compile)" Nullable="$(Way)" /></Target>"#)).leads("$wish");
        // `Last` comes too late, and `Else` is only there sometimes
        for (hook, first, wanted) in [("", "", Leads::ToCompiler), ("", "Sets", Leads::Nowhere), ("BeforeTargets='First'", "", Leads::Nowhere), ("AfterTargets='CoreCompile'", "", Leads::ToCompiler), ("AfterTargets='Else'", "", Leads::ToCompiler), ("AfterTargets='Else'", "Else", Leads::Nowhere), ("BeforeTargets='Hooked'", "", Leads::Nowhere)] {
            assert_eq!(of(hook, first), wanted, "{hook} {first}");
        }
    }

    /// Packages bring targets along that have the same name as one of .NET's.
    #[test]
    fn which_targets_nobody_may_replace() {
        let all = of(r#"<PropertyGroup><CallsDependsOn>Sets</CallsDependsOn></PropertyGroup><Target Name="Sets"><PropertyGroup><Way>1</Way></PropertyGroup></Target><Target Name="Calls" DependsOnTargets="$(CallsDependsOn)" /><Target Name="CallsIt"><CallTarget Targets="Calls" /></Target>
            <Target Name="Names"><PropertyGroup><Title>1</Title></PropertyGroup></Target><Target Name="Empty" BeforeTargets="Sets" /><Target Name="CoreCompile" DependsOnTargets="Names"><Fsc Sources="@(Compile)" Nullable="$(Way)" PathMap="$(Title)" /></Target>"#);
        for (name, wanted) in [("sets", true), ("calls", true), ("callsit", true), ("corecompile", true), ("addimplicitdefineconstants", true), ("names", false), ("empty", false), ("nobody", false)] {
            assert_eq!(all.is_needed(name), wanted, "{name}");
        }
    }
}
