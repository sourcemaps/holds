//! Does a build compile what MSBuild says about a project, and nothing else? No target runs here, and one can change which files and options the compiler gets. So a project counts
//! only if everything that goes into it is something that somebody here understands: each target, each property and item that .NET's own files ask for, and each tag. For all else
//! there's a reason why nobody knows what gets compiled. Three reviews in a row had found another dangerous tag while there was a list of those.
//! A program that only runs before the compiler is no such reason: the answers are for the sources as they lie here, and a note says so.

use super::project::contents;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// What MSBuild gets asked for, so whatever a project says about these is in its answer.
pub const ITEMS: [&str; 10] = ["Compile", "CompileBefore", "CompileAfter", "EmbeddedText", "EmbeddedResource", "Reference", "ProjectReference", "PackageReference", "FrameworkReference", "InternalsVisibleTo"];
/// The last ones only decide whether there's a file with the beginning of a test program.
pub const PROPERTIES: [&str; 18] = [
    "OutputType", "DefineConstants", "OtherFlags", "CheckForOverflowUnderflow", "LangVersion", "Nullable", "TargetFramework", "TargetFrameworks", "AssemblyName", "Language", "GeneratedProgramFile", "GenerateProgramFile",
    "NuGetPackageRoot", "SuppressTfmSupportBuildErrors", "UseWinUI", "UseUwpTools", "RuntimeIdentifier", "PlatformTarget",
];

/// .NET's own files ask for these too, and what the code means doesn't hang on them: they say what a package is called, which warnings there are, and where things get written.
const HARMLESS: [&str; 105] = [
    "AllowUnsafeBlocks", "AppendTargetFrameworkToOutputPath", "AssemblyOriginatorKeyFile", "AssemblyVersion", "Authors", "BaseOutputPath", "CentralPackageTransitivePinningEnabled", "Company", "ConcurrentGarbageCollection",
    "Configuration", "Configurations", "ContinuePackingAfterGeneratingNuspec", "ContinuousIntegrationBuild", "CopyLocalLockFileAssemblies", "Copyright", "DebugSymbols", "DebugType", "DefaultItemExcludes", "DelaySign", "Description", "Deterministic", "DisableImplicitFSharpCoreReference", "DisableImplicitSystemValueTupleReference",
    "DocumentationFile", "EmbedAllSources", "EmbedUntrackedSources", "EnableDefaultCompileItems", "ErrorReport", "FileVersion", "GenerateDocumentationFile", "GeneratePackageOnBuild", "ImplicitUsings", "IncludeBuildOutput",
    "IncludeSource", "IncludeSymbols", "InformationalVersion", "InvariantGlobalization", "IsPackable", "IsPublishable", "IsTestingPlatformApplication", "IsTestProject", "ManagePackageVersionsCentrally", "MSBuildAllProjects", "MSBuildSupportsHashing",
    "NeutralLanguage", "NoWarn", "NuGetAudit", "NuGetAuditLevel", "NuGetAuditMode", "NuGetPackageRoot", "Optimize", "OtherWarnings", "OutDir", "OutputPath", "PackageIcon", "PackageId", "PackageLicenseExpression",
    "PackageLicenseFile", "PackageOutputPath", "PackageProjectUrl", "PackageReadmeFile", "PackageReleaseNotes", "PackageTags", "PackageVersion", "PackAsTool", "Platforms", "PostBuildEvent", "Product", "PublicSign",
    "PublishAot", "PublishReadyToRun", "PublishRepositoryUrl", "PublishSingleFile", "PublishTrimmed", "RepositoryBranch", "RepositoryCommit", "RepositoryType", "RepositoryUrl", "RestoreLockedMode",
    "RestorePackagesWithLockFile", "RestoreSources", "RestoreSuccess", "RestoreTool", "RollForward", "RootNamespace", "RuntimeIdentifiers", "SatelliteResourceLanguages", "SelfContained", "ServerGarbageCollection",
    "SignAssembly", "SuppressTfmSupportBuildWarnings", "SymbolPackageFormat", "Tailcalls", "TieredPGO", "Title", "ToolCommandName", "TreatWarningsAsErrors", "UseAppHost", "UserSecretsId", "Version", "VersionPrefix",
    "VersionSuffix", "VSTestTestAdapterPath", "WarningLevel", "WarnOn",
];
const HARMLESS_ITEMS: [&str; 14] = [
    "AssemblyAttribute", "AssemblyMetadata", "Content", "DotNetCliToolReference", "FileWrites", "Folder", "GlobalPackageReference", "None", "PackageDownload", "PackageVersion", "ProjectCapability", "Service", "SourceRoot", "Using",
];

/// Behind these, the program is finished and lies where it's meant to. Tried with real builds, for each of `Build`, `Rebuild`, `Pack` and `Publish`. `Clean` isn't among them: `Rebuild`
/// begins with it. `VSTest` isn't either: it builds first, and only then it tests.
const AFTER: [&str; 10] = ["AfterBuild", "AfterRebuild", "Build", "ComputeFilesToPublish", "GenerateNuspec", "Pack", "PostBuildEvent", "PrepareForPublish", "Publish", "Rebuild"];
/// `Build` itself does nothing: what it needs has run when somebody gets his turn in front of it.
const BEFORE: [&str; 6] = ["Build", "GenerateNuspec", "Pack", "PrepareForPublish", "Publish", "_GetPackageFiles"];
/// Only a restore has these. It reads the project once more for itself, and what it leaves behind lies in `obj`.
const RESTORE: [&str; 4] = ["CollectPackageReferences", "_GenerateDotnetCliToolReferenceSpecs", "_GenerateProjectRestoreGraphPerFramework", "_GenerateRestoreGraphWalkPerFramework"];
/// .NET has these only so that a project can write its own.
const HOOKS: [&str; 10] = ["AfterBuild", "AfterClean", "AfterCompile", "AfterPublish", "AfterRebuild", "BeforeBuild", "BeforeClean", "BeforeCompile", "BeforePublish", "BeforeRebuild"];

/// The tasks of MSBuild that write a file, and which of their inputs say what it's called. The first one that's there counts.
const WRITES: [(&str, &[&str]); 7] = [
    ("WriteLinesToFile", &["File"]), ("Copy", &["DestinationFiles", "SourceFiles"]), ("Move", &["DestinationFiles", "SourceFiles"]), ("DownloadFile", &["DestinationFileName"]), ("WriteCodeFragment", &["OutputFile"]), ("XmlPoke", &["XmlInputPath"]), ("Unzip", &[]),
];
/// These write nothing that somebody could compile, and run nothing. What they find out goes into an `<Output>`.
const QUIET: [&str; 19] = [
    "Message", "Warning", "Error", "OnError", "CallTarget", "MakeDir", "RemoveDir", "Delete", "Touch", "ReadLinesFromFile", "GetFileHash", "VerifyFileHash", "Hash", "ConvertToAbsolutePath", "CombinePath", "RemoveDuplicates", "CreateItem", "CreateProperty", "XmlPeek",
];
const COMPILERS: [&str; 3] = ["Fsc", "Csc", "Vbc"];

fn is_in(all: &[&str], one: &str) -> bool {
    all.iter().any(|two| two.eq_ignore_ascii_case(one))
}

/// What MSBuild has said about a project, before anybody looks at its targets.
pub struct Given<'a> {
    /// The value of one of `PROPERTIES`.
    pub value: &'a dyn Fn(&str) -> String,
    /// What goes by `Compile`, as the project names it.
    pub compiles: &'a [String],
    /// The names of all files that the compiler gets, without their folders.
    pub files: &'a [String],
    /// Which targets somebody asks for besides, in a `Directory.Build.rsp`.
    pub asked: &'a [String],
    pub shown: &'a dyn Fn(&Path) -> String,
}

/// What a build does besides.
#[derive(Default, Debug, PartialEq)]
pub struct More {
    /// Files that a target adds to the project, each with the name of its item.
    pub adds: Vec<(String, PathBuf)>,
    /// What runs before the compiler, and nobody runs it here.
    pub runs: Vec<String>,
    /// The files of the project and its packages. As long as none of them changes, MSBuild would say the same again. `None`: it may say something else even then, such as for a pattern.
    pub named: Option<Vec<PathBuf>>,
}

/// `whole`: what MSBuild writes with `-preprocess`, which reads a project and runs nothing. `dotnet`: where .NET lies. `Err`: why nobody knows what a build compiles.
pub fn of(whole: &str, dotnet: &Path, given: &Given) -> Result<More, String> {
    let files = files_in(whole).ok_or("nobody can tell which files belong to the project")?;
    let (its, own): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|one| one.starts_with(dotnet));
    let packages = PathBuf::from((given.value)("NuGetPackageRoot"));
    let packed = packages.canonicalize().ok().filter(|_| packages.is_absolute());
    let mut all = vec![];
    for file in &own {
        let package = packed.as_ref().and_then(|one| file.strip_prefix(one).ok()?.iter().next());
        let name = package.map_or_else(|| (given.shown)(file), |one| format!("the package {}", one.to_string_lossy()));
        let tag = contents(file).ok().and_then(|one| String::from_utf8(one).ok()).and_then(|one| read(&one)).ok_or_else(|| format!("nobody here can read {name}"))?;
        all.push((name, tag));
    }
    let is_lasting = own.iter().zip(&all).all(|(file, one)| is_lasting(&one.1, file, &packages));
    Ok(More { named: is_lasting.then_some(own), ..judge(Asks::of(&its), &all, given)? })
}

/// Does a file say the same as long as it stays as it is? What's in a package stays, and so does whatever it looks for beside itself.
fn is_lasting(tag: &Tag, file: &Path, packages: &Path) -> bool {
    const SAME: [&str; 6] = ["[System.Version]::", "[System.String]::", "[MSBuild]::EnsureTrailingSlash(", "[MSBuild]::Version", "[MSBuild]::ValueOrDefault(", "[MSBuild]::IsOSPlatform("];
    const ITSELF: &str = "$(MSBuildThisFileDirectory)";
    let is_packed = packages.is_absolute() && packages.canonicalize().is_ok_and(|one| file.starts_with(one));
    let is_there = |one: &str| {
        let Some((path, _)) = one.strip_prefix('\'').and_then(|one| one.split_once('\'')) else { return false };
        is_packed && path.starts_with(ITSELF) || path.strip_prefix("$(NuGetPackageRoot)").is_some_and(|one| !one.contains("$(") && packages.join(one.replace('\\', "/")).is_file())
    };
    let is_same = |text: &str| {
        let calls = text.split("$(").skip(1).map(str::trim_start).filter(|one| one.starts_with('[')).all(|one| SAME.iter().any(|same| one.starts_with(same)));
        calls && text.to_lowercase().match_indices("exists(").all(|one| text.get(one.0 + 7..).is_some_and(is_there))
    };
    let is_pattern = |key: &str, text: &str| ["Include", "Exclude", "Remove", "Update", "Project"].contains(&key) && text.split(';').any(|one| one.contains(['*', '?']) && !(is_packed && one.trim().starts_with(ITSELF)));
    let is_fine = tag.said.iter().all(|one| is_same(&one.1) && !is_pattern(&one.0, &one.1) && one.0 != "GenerateSource") && is_same(&tag.text) && tag.name != "GenerateSource";
    is_fine && tag.inside.iter().filter(|one| one.name != "Target").all(|one| is_lasting(one, file, packages))
}

fn judge(asks: Asks, all: &[(String, Tag)], given: &Given) -> Result<More, String> {
    // MSBuild's own tasks stand in a file that no project names
    if !asks.tasks.contains("exec") || !asks.targets.contains("corecompile") {
        return Err("nobody can tell what .NET's own files do".into());
    }
    // .NET works it out from the `RuntimeIdentifier` if no project says it
    let platform = (given.value)("PlatformTarget");
    if !["", "AnyCPU", "x64", "ARM64"].iter().any(|one| one.eq_ignore_ascii_case(&platform)) {
        return Err(format!("the program is made for `{platform}`, where an address isn't as long as on this machine"));
    }
    let named = given.asked.iter().map(|one| one.to_lowercase()).collect();
    let mut found = Found { asks, given, why: None, targets: vec![], named, first: FxHashSet::default(), values: FxHashMap::default(), items: FxHashMap::default(), outs: FxHashSet::default(), more: More::default() };
    all.iter().for_each(|(file, one)| found.project(file, one));
    found.targets();
    found.why.map_or(Ok(found.more), Err)
}

/// Is this a file as `dotnet restore` writes it for a project without packages? Then there's nothing in it that anybody has to know.
pub fn is_empty(text: &str) -> bool {
    const ITS: [&str; 7] = ["RestoreSuccess", "RestoreTool", "ProjectAssetsFile", "NuGetPackageRoot", "NuGetPackageFolders", "NuGetProjectStyle", "NuGetToolVersion"];
    let is_plain = |one: &Tag| match &*one.name {
        "PropertyGroup" => one.inside.iter().all(|one| ITS.contains(&&*one.name) && (one.name != "ProjectAssetsFile" || is_its_own(one))),
        "ItemGroup" => one.inside.iter().all(|one| one.name == "SourceRoot"),
        _ => false,
    };
    read(text).is_some_and(|one| one.name == "Project" && one.said("InitialTargets").is_empty() && one.inside.iter().all(is_plain))
}

/// Each file that counts, as it stands in front of what's in it and behind that. What somebody has written in a comment can look the same. So these are only names of files, and nobody
/// believes what lies between two of them. `None`: it isn't written as MSBuild does it, such as with a line break in the name of a file.
fn files_in(whole: &str) -> Option<Vec<PathBuf>> {
    let lines: Vec<&str> = whole.lines().collect();
    let is_rule = |at: usize| lines.get(at).is_some_and(|one| one.len() > 100 && one.bytes().all(|one| one == b'='));
    let (mut seen, mut found) = (FxHashSet::default(), vec![]);
    for at in (3..lines.len()).filter(|at| lines[*at].trim() == "-->" && is_rule(at - 1)) {
        let (last, before) = (lines[at - 2], lines[at - 3]);
        if last.trim() == "</Import>" && is_rule(at - 3) {
            continue;
        }
        let path = Path::new(last);
        if !(path.is_absolute() && path.is_file() && (before.is_empty() || is_rule(at - 3))) {
            return None;
        }
        if seen.insert(last) {
            found.push(path.canonicalize().ok()?);
        }
    }
    (!found.is_empty()).then_some(found)
}

/// The names that .NET's own files ask for, all in small letters.
#[derive(Default)]
struct Asks {
    properties: FxHashSet<String>,
    items: FxHashSet<String>,
    targets: FxHashSet<String>,
    tasks: FxHashSet<String>,
}

impl Asks {
    fn of(files: &[PathBuf]) -> Asks {
        let mut all = Asks::default();
        // Beside this one lies what it takes its tasks from
        let tasks = files.iter().filter(|one| one.file_name().is_some_and(|one| one == "Microsoft.Common.CurrentVersion.targets")).map(|one| one.with_file_name("Microsoft.Common.tasks"));
        for text in files.iter().cloned().chain(tasks).filter_map(|one| contents(&one).ok()) {
            all.read(&String::from_utf8_lossy(&text));
        }
        all
    }

    fn read(&mut self, text: &str) {
        let names = |open: &str| -> Vec<String> { text.split(open).skip(1).map(|one| name_in(one.trim_start()).to_lowercase()).collect() };
        self.properties.extend(names("$("));
        // `%(Compile.Link)` asks for an item as well, and what has no dot behind it does no harm
        self.items.extend(names("@(").into_iter().chain(names("%(")));
        let named = |tag: &str, key: &str| -> Vec<String> {
            let value = |one: &str| {
                let head = one.split_once('>').map_or(one, |one| one.0);
                let at = head.match_indices(key).map(|one| one.0).find(|at| head[..*at].ends_with(char::is_whitespace))?;
                Some(head[at + key.len()..].trim_start().strip_prefix('=')?.trim_start().split(['"', '\'']).nth(1)?.trim().to_lowercase())
            };
            text.split(tag).skip(1).filter_map(value).collect()
        };
        self.targets.extend(named("<Target", "Name"));
        self.tasks.extend(named("<UsingTask", "TaskName").iter().map(|one| last(one)));
    }
}

/// The name that a text begins with.
fn name_in(text: &str) -> &str {
    &text[..text.find(|one: char| !(one.is_ascii_alphanumeric() || matches!(one, '_' | '-'))).unwrap_or(text.len())]
}

/// `FSharp.Build.Fsc` and `Fsc` are the same one.
fn last(name: &str) -> String {
    name.rsplit('.').next().unwrap_or(name).trim().to_lowercase()
}

fn names(text: &str) -> impl Iterator<Item = String> {
    text.split(';').map(|one| unescaped(one.trim()).to_lowercase()).filter(|one| !one.is_empty())
}

/// What nobody here knows stands for anything.
const ANY: char = '\0';
const MOST_VALUES: usize = 200;

struct Found<'a> {
    asks: Asks,
    given: &'a Given<'a>,
    why: Option<String>,
    targets: Vec<(&'a str, &'a Tag)>,
    /// The targets that somebody names outside of all targets, and those of them that run before all others.
    named: FxHashSet<String>,
    first: FxHashSet<String>,
    /// All that the project's files ever say about a property or an item, and what they get from a task.
    values: FxHashMap<String, Vec<&'a str>>,
    items: FxHashMap<String, Vec<&'a str>>,
    outs: FxHashSet<String>,
    more: More,
}

impl<'a> Found<'a> {
    fn is(&mut self, file: &str, what: &str) {
        self.why.get_or_insert_with(|| format!("{what} in {file} may change what gets compiled"));
    }

    fn project(&mut self, file: &'a str, project: &'a Tag) {
        if project.name != "Project" {
            return self.is(file, &format!("`{}`", project.name));
        }
        self.first.extend(names(project.said("InitialTargets")));
        self.named.extend(names(project.said("InitialTargets")).chain(names(project.said("DefaultTargets"))).filter(|one| one != "build"));
        let mut todo: Vec<&'a Tag> = project.inside.iter().collect();
        while let Some(one) = todo.pop() {
            match &*one.name {
                "Target" => {
                    self.targets.push((file, one));
                    self.note(&one.inside);
                }
                "PropertyGroup" => {
                    self.note(std::slice::from_ref(one));
                    for one in &one.inside {
                        if !self.adds_targets(one) && !self.is_harmless(&one.name) && !is_in(&PROPERTIES, &one.name) && !is_its_own(one) {
                            self.is(file, &format!("the property {}", one.name));
                        }
                    }
                }
                "ItemGroup" | "ItemDefinitionGroup" => {
                    self.note(std::slice::from_ref(one));
                    if let Some(one) = one.inside.iter().find(|one| !is_in(&ITEMS, &one.name) && !self.is_harmless_item(&one.name)) {
                        self.is(file, &format!("the item {}", one.name));
                    }
                }
                "UsingTask" if !self.asks.tasks.contains(&last(one.said("TaskName"))) || is_microsofts(one) => {}
                "Choose" | "When" | "Otherwise" | "ImportGroup" => todo.extend(&one.inside),
                // MSBuild has read what they lead to, and it's among the files
                "Import" | "Sdk" | "ProjectExtensions" => {}
                other => self.is(file, &format!("`{other}`")),
            }
        }
    }

    /// Remembers what gets said about properties and items, whatever the conditions say.
    fn note(&mut self, all: &'a [Tag]) {
        for one in all {
            for inner in &one.inside {
                match &*one.name {
                    "PropertyGroup" => self.values.entry(inner.name.to_lowercase()).or_default().push(&inner.text),
                    "ItemGroup" | "ItemDefinitionGroup" => self.items.entry(inner.name.to_lowercase()).or_default().push(inner.said("Include")),
                    _ => self.outs.extend(["ItemName", "PropertyName"].iter().map(|key| inner.said(key).trim().to_lowercase()).filter(|one| !one.is_empty())),
                }
            }
        }
    }

    /// Does it only add to a list of targets? `$(CompileDependsOn);Mine` goes on with all that was there before.
    fn adds_targets(&mut self, one: &Tag) -> bool {
        let (name, itself) = (one.name.to_lowercase(), format!("$({})", one.name).to_lowercase());
        if !name.ends_with("dependson") && !name.starts_with("targetsfortfmspecific") {
            return false;
        }
        let all: Vec<String> = names(&one.text).collect();
        self.named.extend(all.iter().filter(|one| **one != itself).cloned());
        all.contains(&itself)
    }

    /// .NET's own files don't ask for it, or only to say something about the finished program.
    fn is_harmless(&self, name: &str) -> bool {
        // MSBuild itself asks for some that begin like this, and no file shows that
        let is_asked = self.asks.properties.contains(&name.to_lowercase()) || name.to_lowercase().starts_with("msbuild");
        !is_asked || is_in(&HARMLESS, name)
    }

    fn is_harmless_item(&self, name: &str) -> bool {
        !self.asks.items.contains(&name.to_lowercase()) || is_in(&HARMLESS_ITEMS, name)
    }

    /// The value of a property that MSBuild has been asked for. If a target changes one of them, nobody here knows the project, so it stays as it is.
    fn known(&self, what: &str) -> Option<String> {
        if what.eq_ignore_ascii_case("$(MSBuildProjectExtension)") {
            return Some(".fsproj".into());
        }
        let name = what.strip_prefix("$(")?.strip_suffix(')')?;
        PROPERTIES.iter().find(|one| one.eq_ignore_ascii_case(name.trim())).map(|one| (self.given.value)(one))
    }

    /// What a condition inside of a target comes to, or on one. In front of all targets, a project doesn't even know its language yet.
    fn holds(&self, one: &Tag) -> Option<bool> {
        is_true(one.said("Condition"), &|one| self.known(one))
    }

    /// The targets that may run before the compiler.
    fn early(&self, all: &[(&'a str, &'a Tag)]) -> FxHashSet<String> {
        let mut early: FxHashSet<String> = FxHashSet::default();
        let own: FxHashSet<String> = all.iter().map(|one| one.1.said("Name").trim().to_lowercase()).collect();
        let is_done = |one: &str| ["afterbuild", "afterrebuild"].contains(&one);
        let goes_by = |one: &String, late: &[&str], early: &FxHashSet<String>| if own.contains(one) && !self.asks.targets.contains(one) { early.contains(one) } else { !is_in(late, one) && !is_in(&RESTORE, one) };
        // Of `$(Mine)`, nobody here says what it stands for
        let mut named: Vec<String> = self.named.iter().flat_map(|one| self.filled(one)).flat_map(|one| names(&one).collect::<Vec<_>>()).collect();
        loop {
            let before = early.len();
            for (_, one) in all {
                let name = one.said("Name").trim().to_lowercase();
                if early.contains(&name) || self.holds(one) == Some(false) {
                    continue;
                }
                let is_named = named.iter().any(|two| *two == name || two.contains(ANY)) || self.asks.targets.contains(&name) && !is_done(&name);
                if is_named || names(one.said("BeforeTargets")).any(|one| goes_by(&one, &BEFORE, &early)) || names(one.said("AfterTargets")).any(|one| goes_by(&one, &AFTER, &early)) {
                    let mut calls = vec![one.said("DependsOnTargets")];
                    let mut todo: Vec<&Tag> = one.inside.iter().collect();
                    while let Some(one) = todo.pop() {
                        calls.push(match &*last(&one.name) { "calltarget" | "msbuild" => one.input("Targets"), "onerror" => one.input("ExecuteTargets"), _ => "" });
                        todo.extend(&one.inside);
                    }
                    named.extend(calls.into_iter().flat_map(|one| self.filled(one)).flat_map(|one| names(&one).collect::<Vec<_>>()));
                    early.insert(name);
                }
            }
            if early.len() == before {
                return early;
            }
        }
    }

    fn targets(&mut self) {
        let all = std::mem::take(&mut self.targets);
        for (file, one) in &all {
            let name = one.said("Name").trim();
            // Whatever its condition says, .NET's own one is gone
            if name.contains(['$', '@', '%']) || self.asks.targets.contains(&name.to_lowercase()) && !is_in(&HOOKS, name) {
                self.is(file, &format!("a target of its own in the place of {name}"));
            }
        }
        let early = self.early(&all);
        for (file, one) in all {
            let name = one.said("Name").trim().to_lowercase();
            if early.contains(&name) && self.holds(one) != Some(false) {
                self.target(file, one, self.first.contains(&name) && self.holds(one) == Some(true));
            }
        }
    }

    /// What one does that may run before the compiler. `is_sure`: it does run, and before all others.
    fn target(&mut self, file: &str, target: &'a Tag, is_sure: bool) {
        let whose = target.said("Name");
        if self.names_file(target.said("Outputs")) {
            self.is(file, &format!("the target {whose}"));
        }
        // What's in its own lists, as far as somebody can tell
        let mut lists: FxHashMap<String, Vec<String>> = FxHashMap::default();
        for one in target.inside.iter().filter(|one| self.holds(one) != Some(false)).collect::<Vec<_>>() {
            match &*one.name {
                "PropertyGroup" => {
                    if let Some(one) = one.inside.iter().find(|one| is_in(&PROPERTIES, &one.name) || !self.is_harmless(&one.name)) {
                        self.is(file, &format!("the property {} of the target {whose}", one.name));
                    }
                }
                "ItemGroup" => {
                    for item in &one.inside {
                        let taken = self.taken(item, &lists).filter(|_| self.holds(one) == Some(true));
                        if !is_in(&ITEMS, &item.name) && self.is_harmless_item(&item.name) {
                            let name = item.name.to_lowercase();
                            // Whoever fills it in two places has to look at both
                            if let Some(taken) = taken.filter(|_| self.items.get(&name).is_some_and(|one| one.len() == 1) && !self.outs.contains(&name)) {
                                lists.insert(name, taken);
                            }
                            continue;
                        }
                        let paths = taken.filter(|_| is_sure && SOURCES.contains(&&*item.name)).and_then(|one| one.iter().map(|one| Some(PathBuf::from(one)).filter(|one| one.is_absolute() && one.is_file())).collect::<Option<Vec<_>>>());
                        match paths {
                            // In which order two targets add theirs, nobody here says
                            Some(paths) if paths.is_empty() || self.more.adds.is_empty() && paths.len() == 1 => self.more.adds.extend(paths.into_iter().map(|one| (item.name.clone(), one))),
                            _ => self.is(file, &format!("the item {} of the target {whose}", item.name)),
                        }
                    }
                }
                _ => self.task(file, whose, one),
            }
        }
    }

    /// What an item in a target takes up. `None`: nobody here can tell.
    fn taken(&self, item: &Tag, lists: &FxHashMap<String, Vec<String>>) -> Option<Vec<String>> {
        if !item.inside.is_empty() || item.said.iter().any(|one| one.0 != "Include" && one.0 != "Condition") {
            return None;
        }
        let of = |name: &str| if name == "compile" { Some(self.given.compiles) } else { lists.get(name).map(|one| &**one) };
        let counted = |what: &str| Some(of(&what.strip_prefix("@(")?.strip_suffix("->count())")?.trim().to_lowercase())?.len().to_string());
        let what = item.said("Include").trim();
        let all: Vec<String> = match what.strip_prefix("@(").and_then(|one| one.strip_suffix(')')) {
            Some(name) => of(&name.trim().to_lowercase())?.to_vec(),
            None => vec![fill(what, &|one| self.known(one)).filter(|one| !one.is_empty() && !one.contains(['*', '?', ';', '%']))?],
        };
        let mut taken = vec![];
        for one in all {
            let known = |what: &str| if what.eq_ignore_ascii_case("%(identity)") { Some(one.clone()) } else { counted(&what.to_lowercase()).or_else(|| self.known(what)) };
            if is_true(item.said("Condition"), &known)? {
                taken.push(one);
            }
        }
        Some(taken)
    }

    fn task(&mut self, file: &str, whose: &str, one: &Tag) {
        let (name, kind) = (&one.name, last(&one.name));
        let what = format!("`{name}` of the target {whose}");
        for out in &one.inside {
            let (item, property) = (out.said("ItemName").trim(), out.said("PropertyName").trim());
            let is_fine = |name: &str, its: &[&str], is_harmless: bool| name.is_empty() || !is_in(its, name) && is_harmless && !name.contains(['$', '@', '%']);
            if !is_fine(item, &ITEMS, self.is_harmless_item(item)) || !is_fine(property, &PROPERTIES, self.is_harmless(property)) {
                return self.is(file, &what);
            }
        }
        if let Some((_, keys)) = WRITES.iter().find(|one| one.0.eq_ignore_ascii_case(&kind)) {
            let to = keys.iter().map(|key| one.input(key)).find(|one| !one.is_empty());
            if to.is_none_or(|one| self.may_be_file(one)) {
                return self.is(file, &what);
            }
        } else if is_in(&QUIET, &kind) || kind == "msbuild" && self.only_asks(one) {
            return;
        } else if is_in(&COMPILERS, &kind) || one.said.iter().any(|one| self.names_file(&one.1)) {
            return self.is(file, &what);
        }
        let what = format!("{what} in {file}");
        if !self.more.runs.contains(&what) {
            self.more.runs.push(what);
        }
    }

    /// A project can ask another one, or itself, for a target. What that one runs gets looked at, or it's .NET's own one.
    fn only_asks(&self, one: &Tag) -> bool {
        let is_plain = one.input("Properties").split(';').all(|one| one.trim().is_empty() || one.trim().to_lowercase().starts_with("targetframework="));
        let all: Vec<String> = self.filled(one.input("Targets")).iter().flat_map(|one| names(one).collect::<Vec<_>>()).collect();
        let is_absent = |name: &str| one.input("SkipNonexistentTargets").eq_ignore_ascii_case("true") && !name.contains(ANY);
        is_plain && one.input("RemoveProperties").is_empty() && !all.is_empty() && all.iter().all(|one| self.asks.targets.contains(one) || is_absent(one))
    }

    /// With all values that its properties and items can have, and `ANY` for what nobody knows.
    fn filled(&self, text: &str) -> Vec<String> {
        let (mut todo, mut found, mut steps) = (vec![(text.to_string(), 0)], vec![], 0);
        while let Some((one, deep)) = todo.pop() {
            steps += 1;
            if steps > 1000 || found.len() > MOST_VALUES || one.len() > 10_000 {
                return vec![ANY.into()];
            }
            let Some((at, end)) = next_in(&one) else {
                found.push(one);
                continue;
            };
            let (before, what, after) = (&one[..at], &one[at..end], &one[end..]);
            let name = what[2..].trim_end_matches(')').trim().to_lowercase();
            let said = match what.as_bytes()[0] {
                _ if deep > 20 || name != name_in(&name) || self.outs.contains(&name) => None,
                b'$' if self.known(what).is_some() => None,
                b'$' if !self.asks.properties.contains(&name) && !name.starts_with("msbuild") => self.values.get(&name),
                b'@' if !self.asks.items.contains(&name) => self.items.get(&name),
                _ => None,
            };
            match said {
                Some(all) => todo.extend(all.iter().map(|one| (format!("{before}{one}{after}"), deep + 1))),
                None => todo.push((format!("{before}{}{after}", self.known(what).filter(|one| next_in(one).is_none()).unwrap_or(ANY.into())), deep)),
            }
        }
        found
    }

    /// Can this be the name of a file that the compiler gets? Only the name counts, and not the folder.
    fn may_be_file(&self, named: &str) -> bool {
        let all = self.filled(named);
        all.iter().flat_map(|one| one.split(';')).any(|one| {
            let one = unescaped(one.trim()).replace(['*', '?'], &ANY.to_string());
            let name = one.rsplit(['/', '\\']).next().unwrap_or("");
            self.given.files.iter().any(|file| is_like(&name.to_lowercase(), &file.to_lowercase()))
        })
    }

    /// Does one of them stand in this command, or whatever it is?
    fn names_file(&self, text: &str) -> bool {
        let is_end = |one: char| one.is_whitespace() || one == ANY || "/\\;,=<>|&()\"'`".contains(one);
        self.filled(text).iter().any(|one| unescaped(one).split(is_end).any(|one| self.given.files.iter().any(|file| file.eq_ignore_ascii_case(one))))
    }
}

/// What a source file goes by.
const SOURCES: [&str; 3] = ["Compile", "CompileBefore", "CompileAfter"];

/// What `dotnet restore` writes. Packages get looked up in just this file.
fn is_its_own(one: &Tag) -> bool {
    one.name == "ProjectAssetsFile" && one.text.trim() == "$(MSBuildThisFileDirectory)project.assets.json"
}

/// Names a task of MSBuild, out of MSBuild itself. Older packages do that.
fn is_microsofts(one: &Tag) -> bool {
    one.said("AssemblyFile").is_empty() && one.said("TaskFactory").is_empty() && one.said("AssemblyName").split(',').next().is_some_and(|one| one.trim() == "Microsoft.Build.Tasks.Core") && one.said("TaskName").trim().starts_with("Microsoft.Build.Tasks.")
}

/// Is it this name, with any text in the place of each `ANY`?
fn is_like(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split(ANY);
    let Some(mut left) = name.strip_prefix(parts.next().unwrap_or("")) else { return false };
    let mut rest: Vec<&str> = parts.collect();
    let Some(ends) = rest.pop() else { return left.is_empty() };
    for one in rest {
        let Some(at) = left.find(one) else { return false };
        left = &left[at + one.len()..];
    }
    left.ends_with(ends)
}

/// `%2E` is a dot to MSBuild.
fn unescaped(text: &str) -> String {
    let mut parts = text.split('%');
    let mut all = parts.next().unwrap_or("").to_string();
    for one in parts {
        match one.get(..2).and_then(|one| u8::from_str_radix(one, 16).ok()).filter(u8::is_ascii) {
            Some(byte) => all.extend([char::from(byte).to_string().as_str(), &one[2..]]),
            None => all.extend(["%", one]),
        }
    }
    all
}

/// The next `$(..)`, `@(..)` or `%(..)` in a text, from its first character to behind its last one. Without an end, it goes on to the end of the text.
fn next_in(text: &str) -> Option<(usize, usize)> {
    let at = (0..text.len()).find(|at| ["$(", "@(", "%("].iter().any(|open| text.as_bytes()[*at..].starts_with(open.as_bytes())))?;
    let mut deep = 0;
    for (more, one) in text.as_bytes()[at..].iter().enumerate() {
        deep += (*one == b'(') as i32 - (*one == b')') as i32;
        if deep == 0 && *one == b')' {
            return Some((at, at + more + 1));
        }
    }
    Some((at, text.len()))
}

/// A text with everything in it that `known` has a value for. `None`: there's something else in it.
fn fill(text: &str, known: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let (mut all, mut left) = (String::new(), text);
    while let Some((at, end)) = next_in(left) {
        all += &left[..at];
        all += &known(&left[at..end])?;
        left = &left[end..];
    }
    Some(all + left)
}

/// What a condition comes to. `None`: nobody here knows.
fn is_true(condition: &str, known: &dyn Fn(&str) -> Option<String>) -> Option<bool> {
    let mut left = condition.trim();
    if left.is_empty() {
        return Some(true);
    }
    if left.len() > 1000 {
        return None;
    }
    any_of(&mut left, 0, known).filter(|_| left.trim().is_empty()).and_then(|one| one)
}

/// `Some(None)`: it's written as it should be, but nobody knows what it comes to.
fn any_of(left: &mut &str, deep: usize, known: &dyn Fn(&str) -> Option<String>) -> Option<Option<bool>> {
    let mut all = all_of(left, deep, known)?;
    while skip(left, "or") {
        let one = all_of(left, deep, known)?;
        all = if all == Some(true) || one == Some(true) { Some(true) } else { all.and(one) };
    }
    Some(all)
}

fn all_of(left: &mut &str, deep: usize, known: &dyn Fn(&str) -> Option<String>) -> Option<Option<bool>> {
    let mut all = single(left, deep, known)?;
    while skip(left, "and") {
        let one = single(left, deep, known)?;
        all = if all == Some(false) || one == Some(false) { Some(false) } else { all.and(one) };
    }
    Some(all)
}

fn single(left: &mut &str, deep: usize, known: &dyn Fn(&str) -> Option<String>) -> Option<Option<bool>> {
    if deep > 20 {
        return None;
    }
    if skip(left, "!") {
        // `!'a' == 'b'` means something else in MSBuild
        return left.trim_start().starts_with(['(', '!']).then(|| single(left, deep + 1, known))?.map(|one| one.map(|one| !one));
    }
    if skip(left, "(") {
        let one = any_of(left, deep + 1, known)?;
        return skip(left, ")").then_some(one);
    }
    let one = value(left)?;
    let is_same = if skip(left, "==") { true } else if skip(left, "!=") { false } else { return None };
    let other = value(left)?;
    Some(fill(one, known).zip(fill(other, known)).and_then(|both| same(&both.0, &both.1)).map(|one| one == is_same))
}

/// Whether two values are the same to MSBuild. `1.0` and `1` are, and so are `true` and `on`, and nobody here goes into that.
fn same(one: &str, other: &str) -> Option<bool> {
    if one.eq_ignore_ascii_case(other) {
        return (!one.contains('%')).then_some(true);
    }
    let is_number = |one: &str| one.starts_with(|one: char| one.is_ascii_digit() || matches!(one, '+' | '-' | '.') || one.is_whitespace());
    let is_word = |one: &str| ["true", "false", "on", "off", "yes", "no"].contains(&&*one.trim().trim_start_matches('!').to_lowercase());
    let digits = |one: &str| one.parse::<u32>().ok().filter(|_| one.bytes().all(|one| one.is_ascii_digit()));
    match (digits(one), digits(other)) {
        (Some(one), Some(other)) => Some(one == other),
        _ if one.contains('%') || other.contains('%') || is_number(one) && is_number(other) || is_word(one) && is_word(other) => None,
        _ => Some(false),
    }
}

fn skip(left: &mut &str, what: &str) -> bool {
    let now = left.trim_start();
    let Some(begin) = now.get(..what.len()).filter(|one| one.eq_ignore_ascii_case(what)) else { return false };
    let rest = &now[begin.len()..];
    if what.chars().all(char::is_alphabetic) && rest.starts_with(|one: char| one.is_alphanumeric()) {
        return false;
    }
    *left = rest;
    true
}

/// Something between two `'`, a whole number, or what stands for a value by itself, such as `@(Mine->Count())`.
fn value<'a>(left: &mut &'a str) -> Option<&'a str> {
    let now = left.trim_start();
    let (one, rest) = match now.strip_prefix('\'') {
        Some(rest) => rest.split_once('\'')?,
        None if now.starts_with(|one: char| one.is_ascii_digit()) => now.split_at(now.find(|one: char| !one.is_ascii_digit()).unwrap_or(now.len())),
        None => next_in(now).filter(|one| one.0 == 0).map(|one| now.split_at(one.1))?,
    };
    *left = rest;
    Some(one)
}

/// One of a project file, with what's in it.
#[derive(Default, Debug)]
struct Tag {
    name: String,
    said: Vec<(String, String)>,
    text: String,
    inside: Vec<Tag>,
}

impl Tag {
    fn said(&self, key: &str) -> &str {
        self.said.iter().find(|one| one.0 == key).map_or("", |one| &one.1)
    }

    /// The inputs of a task count in any spelling, and everything else only in this one.
    fn input(&self, key: &str) -> &str {
        self.said.iter().find(|one| one.0.eq_ignore_ascii_case(key)).map_or("", |one| &one.1)
    }
}

/// Nobody writes more into one another. Without an end, a file could make one that nobody can throw away again.
const DEEPEST: usize = 50;

/// The first tag of a file, with everything in it. `None`: it isn't written as XML has to be, or there's something in it that nobody here reads, such as a `<!DOCTYPE`.
fn read(text: &str) -> Option<Tag> {
    let mut left = text.trim_start_matches('\u{FEFF}');
    let (mut open, mut first): (Vec<Tag>, Option<Tag>) = (vec![], None);
    while let Some((before, rest)) = left.split_once('<') {
        match open.last_mut() {
            Some(one) => one.text += &meant(before)?,
            None if !before.trim().is_empty() => return None,
            None => {}
        }
        if let Some(rest) = rest.strip_prefix("!--") {
            left = rest.split_once("-->")?.1;
        } else if let Some(rest) = rest.strip_prefix("![CDATA[") {
            let (inside, rest) = rest.split_once("]]>")?;
            open.last_mut()?.text += inside;
            left = rest;
        } else if let Some(rest) = rest.strip_prefix('?') {
            left = rest.split_once("?>")?.1;
        } else if let Some(rest) = rest.strip_prefix('/') {
            let (name, rest) = rest.split_once('>')?;
            let done = open.pop().filter(|one| one.name == name.trim_end())?;
            put(done, &mut open, &mut first)?;
            left = rest;
        } else {
            let (one, is_done, rest) = begin(rest)?;
            left = rest;
            if is_done { put(one, &mut open, &mut first)? } else { open.push(one) }
            if open.len() > DEEPEST {
                return None;
            }
        }
    }
    first.filter(|_| open.is_empty() && left.trim().is_empty())
}

fn put(done: Tag, open: &mut [Tag], first: &mut Option<Tag>) -> Option<()> {
    match open.last_mut() {
        Some(one) => one.inside.push(done),
        None if first.is_some() => return None,
        None => *first = Some(done),
    }
    Some(())
}

/// A tag from behind its `<`, whether it ends right there, and what comes after it. A `>` can stand in a value.
fn begin(text: &str) -> Option<(Tag, bool, &str)> {
    let end = text.find(|one: char| one.is_whitespace() || one == '>' || one == '/')?;
    let is_name = |one: &str| !one.is_empty() && one.chars().all(|one| one.is_alphanumeric() || matches!(one, '_' | '-' | '.'));
    let mut one = Tag { name: Some(&text[..end]).filter(|one| is_name(one))?.into(), ..Tag::default() };
    let mut left = &text[end..];
    loop {
        left = left.trim_start();
        if let Some(rest) = left.strip_prefix("/>") {
            return Some((one, true, rest));
        }
        if let Some(rest) = left.strip_prefix('>') {
            return Some((one, false, rest));
        }
        let (key, rest) = left.split_once('=')?;
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|one| matches!(one, '"' | '\''))?;
        let (value, rest) = rest[1..].split_once(quote)?;
        let key = key.trim_end();
        if value.contains('<') || !is_name(&key.replace(':', "")) || one.said.iter().any(|one| one.0 == key) {
            return None;
        }
        one.said.push((key.into(), meant(value)?));
        left = rest;
    }
}

/// With `&lt;` and its kind as what they stand for.
fn meant(text: &str) -> Option<String> {
    let mut parts = text.split('&');
    let mut all = parts.next().unwrap_or("").to_string();
    for one in parts {
        let (name, rest) = one.split_once(';')?;
        let number = |one: &str| one.strip_prefix('x').map_or_else(|| one.parse().ok(), |one| u32::from_str_radix(one, 16).ok()).and_then(char::from_u32);
        all.push(match name { "lt" => '<', "gt" => '>', "amp" => '&', "quot" => '"', "apos" => '\'', _ => number(name.strip_prefix('#')?)? });
        all += rest;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_condition_comes_to() {
        let known = |one: &str| match &*one.to_lowercase() { "$(language)" => Some("F#".to_string()), "$(none)" => Some(String::new()), "$(yes)" => Some("true".into()), "@(mine->count())" => Some("0".into()), _ => None };
        for (text, wanted) in [
            ("", Some(true)), ("'$(Language)' == 'C#'", Some(false)), ("'$(Language)' != 'F#'", Some(false)), (" '$(language)'=='f#' ", Some(true)), ("!('$(Language)' == 'C#')", Some(true)), ("!(!('$(Language)' == 'C#'))", Some(false)),
            ("'$(Language)' == 'VB' or '$(Language)' == 'C#'", Some(false)), ("'$(Language)' == 'C#' and '$(X)' == '1'", Some(false)), ("'$(Language)' == 'C#' or '$(X)' == '1'", None), ("'$(Language)' == 'C#' or true", None),
            ("!'$(Language)' == 'C#'", None), ("'$(X)' == ''", None), ("'$(None)' == ''", Some(true)), ("'$(None)' != 'true'", Some(true)), ("'$(Yes)' == 'true' AND '$(None)' != 'true'", Some(true)), ("'$(Yes)' == 'on'", None),
            ("'$(Language)' == 'C#' '", None), ("'1.0' == '1'", None), ("'2' == '1'", Some(false)), ("('$(Language)' == 'C#'", None), ("'$(Language)' == 'C#' orr '$(X)' == ''", None), ("'$(Language)$(X)' == 'C#'", None),
            ("'$(Language)$(None)' == 'F#'", Some(true)), ("Exists('a.b')", None), ("@(Mine->Count()) == 0", Some(true)), ("@(Mine->Count()) > 0", None), ("@(Other->Count()) == 0", None), ("'%46#' == 'F#'", None), ("$(Yes)", None),
        ] {
            assert_eq!(is_true(text, &known), wanted, "{text}");
        }
        assert_eq!(is_true(&"!".repeat(900), &known), None);
    }

    #[test]
    fn what_stands_in_a_project_file() {
        let one = read("\u{FEFF}<?xml version=\"1.0\"?>\n<!-- <A> -->\n<Project A='1 > 0'>\n<B C=\"&lt;&#65;&#x42;&amp;\"/><D>x<![CDATA[<y>]]>&gt;</D>\n</Project>\n").unwrap();
        assert_eq!((one.name.as_str(), one.said("A"), one.inside[0].said("C"), one.inside[1].text.as_str(), one.inside.len()), ("Project", "1 > 0", "<AB&", "x<y>>", 2));
        for text in ["", "<A>", "<A></B>", "<A B=1/>", "<A B='1' B='2'/>", "<A/><B/>", "x<A/>", "<A/>x", "<!DOCTYPE a><A/>", "<A>&x;</A>", "<A B='<'/>", "<A", "<A B='/>", "<A><!-- </A>"] {
            assert!(read(text).is_none(), "{text}");
        }
        assert!(read(&("<A>".repeat(40) + &"</A>".repeat(40))).is_some() && read(&"<A>".repeat(100_000)).is_none());
    }

    /// As .NET's own files would say it, in short.
    const ITS: &str = "<UsingTask TaskName=\"Microsoft.Build.Tasks.Exec\" /><UsingTask TaskName=\"Microsoft.Build.Tasks.Copy\" /><Target Name=\"CoreCompile\" /><Target Name=\"BeforeBuild\" /><Target Name=\"AfterBuild\" /><Target Name=\"Clean\" /><Target Name=\"Build\" />
        $(CompileDependsOn) $(FscToolPath) $(DefineConstants) $(Version) $(OutputPath) @(Compile) @(CompileAfter) @(FscCompilerTools) @(None)";

    fn says(project: &str, rest: &[&str]) -> Result<More, String> {
        let mut asks = Asks::default();
        asks.read(ITS);
        let all: Vec<(String, Tag)> = [project].iter().chain(rest).enumerate().map(|(at, one)| (["P.fsproj", "More.targets"][at].to_string(), read(one).unwrap())).collect();
        let value = |one: &str| match one { "Language" => "F#", "GeneratedProgramFile" => "/", "AssemblyName" => "P", _ => "" }.to_string();
        judge(asks, &all, &Given { value: &value, compiles: &["src/A.fs".into()], files: &["A.fs".into()], asked: &["asked".into()], shown: &|one| one.display().to_string() })
    }

    #[test]
    fn what_reaches_the_compiler() {
        let early = |inside: &str| format!("<Project><Target Name='Mine' BeforeTargets='CoreCompile'>{inside}</Target></Project>");
        let set = |more: &str, name: &str| format!("<Project><PropertyGroup><CompileDependsOn>{more}</CompileDependsOn></PropertyGroup><Target Name='{name}'><ItemGroup><Compile Include='B.fs'/></ItemGroup></Target></Project>");
        for project in [
            "<A/>".to_string(), "<Project><B/></Project>".into(), "<Project><PropertyGroup><FscToolPath>x</FscToolPath></PropertyGroup></Project>".into(), "<Project><ItemGroup><FscCompilerTools Include='x'/></ItemGroup></Project>".into(),
            "<Project><PropertyGroup><MSBuildMine>x</MSBuildMine></PropertyGroup></Project>".into(), "<Project><UsingTask TaskName='My.Exec' AssemblyFile='a.dll'/></Project>".into(),
            early("<ItemGroup><Compile Include='B.fs'/></ItemGroup>"), early("<ItemGroup><compile Include='B.fs'/></ItemGroup>"), early("<PropertyGroup><DefineConstants>B</DefineConstants></PropertyGroup>"), early("<PropertyGroup><FscToolPath>B</FscToolPath></PropertyGroup>"),
            early("<Own><Output TaskParameter='A' PropertyName='DefineConstants'/></Own>"), early("<Own><Output TaskParameter='A' ItemName='Compile'/></Own>"), early("<Own><Output TaskParameter='A' ItemName='$(What)'/></Own>"), early("<CreateItem Include='B.fs'><Output TaskParameter='Include' ItemName='compileafter'/></CreateItem>"),
            // A file that gets compiled, whatever it's called by
            early("<WriteLinesToFile File='src/A.fs'/>"), early("<WriteLinesToFile file='x\\a.FS'/>"), early("<WriteLinesToFile File='$(Where)'/>"), early("<WriteLinesToFile File='src/%41.fs'/>"), early("<WriteLinesToFile File='@(Compile)'/>"), early("<WriteLinesToFile/>"),
            early("<PropertyGroup><Where>x/$(Name)</Where><Name>A.fs</Name></PropertyGroup><WriteLinesToFile File='$(Where)'/>"), early("<ItemGroup><Which Include='gen/*.fs'/></ItemGroup><Copy SourceFiles='@(Which)' DestinationFolder='src'/>"),
            early("<Own><Output TaskParameter='A' PropertyName='Name'/></Own><PropertyGroup><Name>b</Name></PropertyGroup><WriteLinesToFile File='$(Name)'/>"), early("<Copy SourceFiles='b.txt' DestinationFiles='src/A.fs'/>"), early("<Unzip SourceFiles='b.zip' DestinationFolder='c'/>"),
            early("<Exec Command='fantomas &quot;src/A.fs&quot;'/>"), early("<Exec Command='gen >$(Where)A.fs'/>"), early("<Fsc Sources='B.fs'/>"),
            "<Project><Target Name='Mine' BeforeTargets='CoreCompile' Outputs='$(Where)A.fs'><Exec Command='gen'/></Target></Project>".into(),
            // Whoever replaces one of .NET's own ones does it even where its condition says no
            "<Project><Target Name='CoreCompile' Condition=\"'$(Language)' == 'C#'\"/></Project>".into(), "<Project><Target Name='Core%43ompile'/></Project>".into(),
            // All the ways to get a turn
            set("Mine", "Other"), set("$(CompileDependsOn);Mine", "Mine"), set("$(CompileDependsOn);$(More)", "Mine"), set("$(CompileDependsOn);%4dine", "Mine"), set("$(CompileDependsOn)", "BeforeBuild"), set("$(CompileDependsOn)", "Asked"),
            early("<ItemGroup><Compile Include='B.fs'/></ItemGroup>").replace("CoreCompile", "Clean"), early("<ItemGroup><Compile Include='B.fs'/></ItemGroup>").replace("CoreCompile", "$(When)"), early("<CallTarget targets='Two'/>").replace("</Project>", "<Target Name='Two'><ItemGroup><Compile Include='B.fs'/></ItemGroup></Target></Project>"),
            early("").replace("<Target ", "<Target DependsOnTargets='Two' ").replace("</Project>", "<Target Name='Two' AfterTargets='Build'><Fsc/></Target></Project>"), early("").replace("</Project>", "<Target Name='Two' AfterTargets='Mine'><Fsc/></Target></Project>"),
            "<Project InitialTargets='Two'><Target Name='Two'><Fsc/></Target></Project>".into(), "<Project DefaultTargets='Two;Build'><Target Name='Two'><Fsc/></Target></Project>".into(),
        ] {
            let found = says(&project, &[]);
            assert!(found.as_ref().is_err_and(|one| one.ends_with("in P.fsproj may change what gets compiled")), "{project}: {found:?}");
        }
        let own = "`Own` of the target Mine in P.fsproj";
        for (project, runs) in [
            ("<Project/>".to_string(), &[][..]), (early("<Message Text='A.fs'/><Error/><PropertyGroup><Mine>1</Mine><Version>1</Version></PropertyGroup><ItemGroup><Mine Include='src/A.fs'/></ItemGroup>"), &[]),
            (early("<Own A='b'><Output TaskParameter='A' PropertyName='Version'/></Own>"), &[own]), (early("<Own A='$(Where)B.fs $(Which)'/><My.Own/><Own/>"), &[own, "`My.Own` of the target Mine in P.fsproj"]),
            (early("<WriteLinesToFile File='$(OutputPath)x_$(AssemblyName)'/>"), &["`WriteLinesToFile` of the target Mine in P.fsproj"]), (early("<Copy SourceFiles='@(Which)' DestinationFolder='src'/><ItemGroup><Which Include='a/**/*.so;b.txt'/></ItemGroup>"), &["`Copy` of the target Mine in P.fsproj"]),
            (early("<Fsc/>").replace("CoreCompile", "Build"), &[]), (early("<Fsc/>").replace("BeforeTargets='CoreCompile'", "AfterTargets='Publish;Build'"), &[]), (early("<Fsc/>").replace("BeforeTargets='CoreCompile'", ""), &[]), (early("<Fsc/>").replace("CoreCompile", "CollectPackageReferences"), &[]),
            (early("<Fsc/>").replace("<Target ", "<Target Condition=\"'$(Language)' == 'C#'\" "), &[]), (early("<MSBuild Projects='@(Other)' Targets='Build' Properties='TargetFramework=x'/>"), &[]), (early("<MSBuild Projects='@(Other)' Targets='Two'/>"), &["`MSBuild` of the target Mine in P.fsproj"]),
            ("<Project><PropertyGroup><CompileDependsOn>$(CompileDependsOn);Two</CompileDependsOn></PropertyGroup><Target Name='Two'><Own/></Target><Target Name='AfterBuild'><Fsc/></Target></Project>".into(), &["`Own` of the target Two in P.fsproj"]),
            ("<Project><Import Project='x'/><UsingTask TaskName='My.Own' AssemblyFile='a.dll'/><UsingTask TaskName='Microsoft.Build.Tasks.Exec' AssemblyName='Microsoft.Build.Tasks.Core, Version=15.1.0.0'/><Choose><When Condition='1'><PropertyGroup><Mine/></PropertyGroup></When></Choose></Project>".into(), &[]),
        ] {
            let found = says(&project, &[]);
            assert_eq!(found.as_ref().map(|one| one.runs.iter().map(String::as_str).collect()), Ok(runs.to_vec()), "{project}");
        }
        assert!(says("<Project/>", &["<Project><Target Name='BeforeBuild'><Fsc/></Target></Project>"]).is_err_and(|one| one == "`Fsc` of the target BeforeBuild in More.targets may change what gets compiled"));
    }

    /// What `Microsoft.NET.Test.Sdk` does: one more file, unless the project has one of that name.
    #[test]
    fn a_target_that_adds_a_file() {
        let file = std::env::current_exe().unwrap();
        let add = |first: &str, name: &str, more: &str| {
            let project = format!("<Project InitialTargets='{first}'><Target Name='Add' BeforeTargets='CoreCompile' Condition=\"'$(Language)' != 'C#'\"><ItemGroup><Has Include='@(Compile)' Condition=\"'%(Identity)' == '{name}'\"/><CompileAfter Include='{}' Condition='@(Has->Count()) == 0'/></ItemGroup></Target>{more}</Project>", file.display());
            says(&project, &[]).map(|one| one.adds)
        };
        assert_eq!(add("Add", "Program.fs", ""), Ok(vec![("CompileAfter".into(), file.clone())]));
        assert_eq!(add("Add", "src/A.fs", ""), Ok(vec![]));
        // It may run later, somebody else fills that list as well, or adds a file too
        for (first, more) in [("", ""), ("Add", "<ItemGroup><Has Include='x'/></ItemGroup>"), ("Add", "<Target Name='Two' BeforeTargets='CoreCompile'><Own><Output TaskParameter='A' ItemName='Has'/></Own></Target>")] {
            assert!(add(first, "Program.fs", more).is_err(), "{first} {more}");
        }
    }

    #[test]
    fn what_says_the_same_tomorrow() {
        let of = |inside: &str| is_lasting(&read(&format!("<Project>{inside}</Project>")).unwrap(), Path::new("/p/P.fsproj"), Path::new(""));
        for text in ["<ItemGroup><Compile Include='A.fs'/></ItemGroup>", "<PropertyGroup Condition=\"'$(A)' == ''\"><B>$([System.Version]::Parse('1.0'))*</B></PropertyGroup>", "<Target Name='A'><ItemGroup><C Include='*.fs' Condition=\"Exists('a')\"/></ItemGroup></Target>"] {
            assert!(of(text), "{text}");
        }
        for text in ["<ItemGroup><Compile Include='A.fs;*.fs'/></ItemGroup>", "<A Condition=\"exists('a')\"/>", "<PropertyGroup><B>$( [System.DateTime]::Now)</B></PropertyGroup>", "<PropertyGroup><B>$([System.IO.File]::ReadAllText('a'))</B></PropertyGroup>", "<Import Project='a?.props'/>"] {
            assert!(!of(text), "{text}");
        }
    }
}
