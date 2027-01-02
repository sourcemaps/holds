//! The language part for F#. What it knows of .NET itself is in parts of its own, for C# to use as well.

mod code;
mod dates;
mod hash;
mod here;
mod hooks;
mod inputs;
mod library;
mod links;
mod listed;
mod made;
mod lower;
mod meta;
mod outsiders;
mod patterns;
mod project;
mod reach;
mod shape;
mod source;
mod targets;
mod world;

use super::*;
use crate::core::check::Clock;
use crate::core::form::SymId;
use crate::core::lines::words_in;
use hooks::{Unknown, Words};
use library::{Fetched, Library};
use meta::Image;
use project::{Built, Compiler, FSharpCore, Plan, Plans, Sdk, mark, shown, trouble};
use serde_json::Value;
use rustc_hash::{FxHashMap, FxHashSet};
use source::Compiled;
use std::sync::Mutex;
use world::{Assembly, Whose, World};

pub struct Dotnet;

impl Language for Dotnet {
    fn has(&self, file: &Path) -> bool {
        file.extension().is_some_and(|one| one == "fs" || one == "fsi" || one == "fsx")
    }

    fn is_in(&self, folder: &Path) -> bool {
        !project::project_files(folder).is_empty() || links::is_linked(folder)
    }

    fn project_of(&self, file: &Path) -> Option<PathBuf> {
        let is_script = file.extension().is_some_and(|one| one == "fsx");
        links::belongs_to(file).filter(|one| !is_script && self.is_in(one))
    }

    fn notation(&self) -> plain::Notation {
        use plain::{Inside, Notation};
        Notation { comment: ("(*", "*)"), is_nested: true, texts: &[("\"\"\"", Inside::Raw), ("\"", Inside::Lines)], has_primes: true, goes_on: false }
    }

    fn borrows(&self, text: &str) -> Vec<(Text, u32)> {
        if text.contains("#load") { words_in(text).map(|one| (one.0.into(), one.1)).collect() } else { vec![] }
    }

    fn forget(&self) {
        links::forget_linked();
    }

    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project> {
        let [root, kept] = [root, kept].map(|one| std::path::absolute(one).unwrap_or_else(|_| one.into()));
        Box::new(Dotnets { root, kept, compiler: None, read: FxHashMap::default(), last: None })
    }
}

/// One of the projects, as the compiler has made it.
struct Piece {
    built: Built,
    is_fine: bool,
    /// Another one that it leans on doesn't compile.
    is_alone: bool,
}

struct Dotnets {
    root: PathBuf,
    kept: PathBuf,
    compiler: Option<Compiler>,
    /// The files of .NET itself that were read before.
    read: FxHashMap<PathBuf, Arc<Assembly>>,
    /// The last answer, and the number for everything that has led to it.
    last: Option<(u64, Look)>,
}

impl Project for Dotnets {
    fn look(&mut self, named: &[PathBuf], _: &[PathBuf]) -> Look {
        self.try_look().unwrap_or_else(|one| {
            // Why nothing was read is said once, and not again for each file
            let sources = named.iter().map(|one| Arc::new(Source { file: one.display().to_string().into(), ..Source::default() })).collect();
            Look { troubles: vec![one], is_helpless: Sdk::find().is_err(), sources, ..Look::default() }
        })
    }
}

impl Dotnets {
    fn try_look(&mut self) -> Result<Look, Trouble> {
        let mut clock = Clock::new();
        let failed = |what: String| trouble("", 0, what);
        let sdk = Sdk { kept: Some(self.kept.clone()), ..Sdk::find().map_err(failed)? };
        let plan = project::plan(&self.root, &sdk)?;
        clock.say("  .NET: the project file");
        let mut all: Vec<Piece> = vec![];
        // Most projects get the same one
        let mut known: FxHashMap<&project::Core, FSharpCore> = FxHashMap::default();
        let (mut cores, mut not_found) = (vec![], vec![]);
        for one in &plan.all {
            let core = known.entry(&one.core).or_insert_with(|| {
                let (found, why) = one.core.find(&sdk, &self.kept, &mut self.compiler);
                not_found.extend(why.map(|why| Trouble { is_note: true, ..trouble(shown(&one.file, &plan.folder), 0, why) }));
                found
            });
            cores.push(core.clone());
        }
        let mut late = 0;
        for (one, core) in plan.all.iter().zip(&cores) {
            let seen = one.leans.iter().map(|at| (format!("{}.dll", plan.all[*at].name), &*all[*at].built.program)).collect::<Vec<_>>();
            let built = if late < project::MOST_LATE {
                self.build(&sdk, one, core, &seen).map_err(failed)?
            } else {
                Built::failed(format!("nobody has compiled it, since the F# compiler never got through with {late} others here"))
            };
            late += (built.said["stopped"] == true) as usize;
            // Without those that it leans on, or only with a part of one, whatever the compiler says is about something else
            let is_alone = one.leans.iter().any(|at| !all[*at].is_fine || !plan.all[*at].unread.is_empty());
            let is_fine = !is_alone && !one.files.is_empty() && built.said["errors"].as_array().is_some_and(Vec::is_empty);
            all.push(Piece { is_fine, is_alone, built });
        }
        clock.say("  .NET: compiled");
        // What the project file says wrong doesn't have to be anything that the compiler has read
        let marks: Vec<u8> = all.iter().flat_map(|one| one.built.mark.to_le_bytes()).collect();
        // All of the plan is in it, so nobody has to think of it when something new stands there
        let now = mark(&[&marks, format!("{plan:?}").as_bytes()], &[]);
        if let Some((_, last)) = self.last.as_ref().filter(|one| one.0 == now) {
            return Ok(Look { troubles: last.troubles.clone(), units: last.units.clone(), outside: last.outside.clone(), listed: last.listed.clone(), own: None, bodies: last.bodies.clone(), functions: last.functions.clone(), loose: last.loose.clone(), sources: last.sources.clone(), ..*last });
        }
        let mut look = Look { shown: Some(library::shown_name), numbers_stay_numbers: true, others_write_any_time: true, is_safe: true, troubles: plan.troubles.iter().chain(&not_found).cloned().collect(), ..Look::default() };
        let ours: FxHashSet<&PathBuf> = plan.all[..plan.many].iter().filter(|one| !one.is_only_read).flat_map(Plan::sources).collect();
        let is_ours = |at: usize, file: &Path| !plan.all[at].is_only_read && (at < plan.many || ours.contains(&file.to_path_buf()));
        let errors = |one: &(usize, &Piece)| one.1.built.said["errors"].as_array().into_iter().flatten().map(|error| (one.0, error.clone())).collect::<Vec<_>>();
        // The compiler says some of them twice, and so do two builds of the same project
        let add = |look: &mut Look, new: Trouble| {
            if !look.troubles.iter().any(|old| (&old.file, old.line, &old.what) == (&new.file, new.line, &new.what)) {
                look.troubles.push(new);
            }
        };
        for (at, one) in all.iter().enumerate().filter(|one| !one.1.is_alone).flat_map(|one| errors(&one)) {
            // What's no file's fault is that of the whole project, and only of this one
            let file = one[0].as_str().filter(|one| !one.is_empty()).map_or(&*plan.all[at].file, Path::new);
            if is_ours(at, file) && !plan.all[at].is_foreign {
                add(&mut look, trouble(shown(file, &plan.folder), one[1].as_u64().unwrap_or(0) as u32, one[2].as_str().unwrap_or("").replace('\n', " ")));
            }
        }
        for (at, one) in plan.all.iter().enumerate() {
            for (file, why) in one.unread.iter().filter(|one| is_ours(at, &one.0)) {
                add(&mut look, trouble(shown(file, &plan.folder), 0, format!("this file wasn't read: {why}")));
            }
        }
        let mut files: Vec<source::File> = vec![];
        let mut parts = vec![];
        for (at, one) in all.iter().enumerate() {
            let read = |one: &Value| source::read(one, &shown(Path::new(one["file"].as_str().unwrap_or("")), &plan.folder));
            files.extend(one.built.said["files"].as_array().into_iter().flatten().filter(|one| is_ours(at, Path::new(one["file"].as_str().unwrap_or("")))).map(read));
            parts.resize(files.len(), at);
        }
        // One file in several projects is there once for each
        let mut builds: Vec<Option<Text>> = vec![];
        for (at, one) in files.iter().enumerate() {
            let first = files[..at].iter().position(|other| other.source.file == one.source.file).map(|one| &plan.all[parts[one]]);
            let here = &plan.all[parts[at]];
            builds.push(first.map(|first| if first.file == here.file { here.way().trim().into() } else { format!("in {}", here.shown()).into() }));
        }
        source::name_patterns(&mut files);
        // Only what none of them reads
        let unread: Vec<(Text, Vec<Loose>)> = files.iter_mut().map(|one| (one.source.file.clone(), std::mem::take(&mut one.unread))).collect();
        for (at, (file, lines)) in unread.iter().enumerate().filter(|one| unread[..one.0].iter().all(|other| other.0 != one.1.0)) {
            let others = || unread[at + 1..].iter().filter(|one| one.0 == *file);
            look.loose.extend(lines.iter().filter(|one| others().all(|other| other.1.iter().any(|other| other.line == one.line))).cloned());
        }
        let is_fine: Vec<bool> = all.iter().map(|one| one.is_fine).collect();
        // Why nobody has looked at one that's only there because of its target, or because it compiles the same files
        let not_seen = |at: usize| {
            let (one, first) = (&plan.all[at], all[at].built.said["errors"].as_array().and_then(|one| one.first()));
            let error = first.map(|one| format!("{}:{} {}", shown(Path::new(one[0].as_str().unwrap_or("")), &plan.folder), one[1], one[2].as_str().unwrap_or("").replace('\n', " ")));
            let why = error.map(|one| format!("it doesn't compile here: {one}")).unwrap_or_else(|| "something that it leans on doesn't compile here".into());
            format!("nobody has looked at {}, because {why}", one.shown())
        };
        let not_seen: Vec<Option<String>> = (0..all.len()).map(|at| Some(at).filter(|at| !is_fine[*at] && (*at >= plan.many || plan.all[*at].is_foreign)).map(not_seen)).collect();
        for (one, why) in plan.all.iter().zip(&not_seen).take(plan.many) {
            look.troubles.extend(why.as_ref().map(|why| Trouble { is_note: true, ..trouble(shown(&one.file, &plan.folder), 0, why.clone()) }));
        }
        let mut unread: Vec<(usize, PathBuf, String)> = vec![];
        for (at, one) in all.iter().enumerate() {
            let text = |one: &Value| one.as_str().unwrap_or("").to_string();
            unread.extend(one.built.said["unread"].as_array().into_iter().flatten().map(|one| (at, text(&one[0]).into(), text(&one[1]))));
        }
        // What the SDK has is known by its name, and what somebody has restored only by what's in it
        let restored: Vec<PathBuf> = plan.all.iter().filter_map(|one| if let project::Core::File(one) = &one.core { Some(one.clone()) } else { None }).collect();
        let core_mark = mark(&[cores.iter().map(|one| one.path.display().to_string()).collect::<Vec<_>>().join("\n").as_bytes()], &restored).to_le_bytes();
        let mut compiled = if is_fine.contains(&true) { Some(self.lower(&sdk, &plan, all, cores).map_err(failed)?) } else { None };
        clock.say("  .NET: read what was compiled");
        unread.extend(compiled.iter().flat_map(|one| one.2.shapes.world.unread.iter().map(|one| (0, one.0.clone(), one.1.clone()))));
        let mut told = FxHashSet::default();
        for (at, file, why) in unread.into_iter().filter(|one| told.insert(one.1.clone())) {
            let what = format!("{} can't be read: {why}. What's in it stays open", file.file_name().unwrap_or_default().to_string_lossy());
            add(&mut look, Trouble { is_note: true, ..trouble(shown(&plan.all[at].file, &plan.folder), 0, what) });
        }
        if let Some((unit, ..)) = &mut compiled {
            let ours: FxHashSet<Text> = ours.iter().map(|one| shown(one, &plan.folder).into()).collect();
            let files = &unit.files;
            unit.functions.iter_mut().for_each(|one| one.is_ours &= one.place.line == 0 || files.get(one.place.file as usize).is_none_or(|one| ours.contains(one)));
        }
        let first = look.troubles.iter().find(|one| !one.is_note && one.line > 0).map(|one| (one.file.clone(), format!("the project doesn't compile right now: {}:{} {}", one.file, one.line, one.what)));
        // That gets called wherever anything goes wrong, also where the project itself says so
        let watches = compiled.as_ref().and_then(|one| one.2.shapes.world.hooks.get(&hooks::Hook::Errors)).map(|whose| {
            const WHY: &str = "somebody wants to be called whenever something goes wrong (`FirstChanceException`), and nobody here follows what that does then";
            if whose.is_empty() { WHY.to_string() } else { format!("{whose}, and maybe {WHY}") }
        });
        for ((mut one, at), build) in files.into_iter().zip(parts).zip(builds) {
            let before = look.functions.len();
            look.sources.push(Arc::new(std::mem::take(&mut one.source)));
            one.source.file = look.sources[look.sources.len() - 1].file.clone();
            look.troubles.append(&mut one.troubles);
            look.loose.append(&mut one.loose);
            let cut = plan.all[at].unread.first().filter(|_| plan.all[at].behind.iter().any(|one| shown(one, &plan.folder) == *look.sources[look.sources.len() - 1].file));
            look.functions.extend(match &mut compiled {
                _ if cut.is_some() => one.without_code(&format!("nobody can read {}, which stands before this file in the project", cut.map(|one| shown(&one.0, &plan.folder)).unwrap_or_default())),
                _ if watches.is_some() => one.without_code(watches.as_deref().unwrap_or("")),
                _ if plan.all[at].odd.is_some() => one.without_code(plan.all[at].odd.as_deref().unwrap_or("")),
                Some((unit, all, ..)) if is_fine[at] => one.listed(unit, &all[at]),
                _ if not_seen[at].is_some() => one.without_code(not_seen[at].as_deref().unwrap_or("")),
                // Whoever only asks about this file doesn't get to see what's wrong in another one
                _ => one.without_code(first.as_ref().filter(|first| first.0 != look.sources[look.sources.len() - 1].file).map_or("the project doesn't compile right now", |first| &first.1)),
            });
            look.functions[before..].iter_mut().for_each(|one| one.build = build.clone());
        }
        // Why nobody has read these is said already
        for (at, one) in plan.all.iter().enumerate() {
            for file in one.sources().filter(|one| is_ours(at, one)).map(|one| shown(one, &plan.folder)) {
                if !look.sources.iter().any(|one| *one.file == *file) {
                    look.sources.push(Arc::new(Source { file: file.into(), ..Source::default() }));
                }
            }
        }
        if let Some((mut unit, made, mut library, finished)) = compiled {
            (look.is_safe, look.numbers_stay_numbers) = (!library.shapes.is_wild, !library.shapes.is_wild);
            look.outside = Arc::new(library.outside(&unit));
            look.listed = Arc::new(std::mem::take(&mut library.listed));
            unit.assumed.extend(library.about_finished(finished));
            library.harmless = lower::harmless_tables(&mut unit, &look.outside, &library.asks_ways);
            lower::mute(&mut unit, &library.harmless);
            let bodies_mark = mark(&[project::sdk_mark(&sdk).as_bytes(), &core_mark, library.shapes.closed_holders.join(",").as_bytes(), library.harmless.join(",").as_bytes(), format!("{:?}", (&library.shapes.world.hooks, &library.shapes.world.unread)).as_bytes(), &[look.is_safe as u8]], &[]);
            lower::drop_harmless_starts(&mut unit, &made.concat(), &look.outside, &library.asks_ways);
            look.bodies = Some(Arc::new(Fetched::new(library, bodies_mark)));
            look.units = vec![Arc::new(unit)];
        }
        clock.say("  .NET: what its library does");
        self.last = Some((now, Look { troubles: look.troubles.clone(), units: look.units.clone(), outside: look.outside.clone(), listed: look.listed.clone(), own: None, bodies: look.bodies.clone(), functions: look.functions.clone(), loose: look.loose.clone(), sources: look.sources.clone(), ..look }));
        Ok(look)
    }

    /// Compiles it, unless it's what was compiled the last time. What goes wrong with this project is part of the answer: the others can be fine all the same.
    fn build(&mut self, sdk: &Sdk, plan: &Plan, core: &FSharpCore, seen: &[(String, &[u8])]) -> Result<Built, String> {
        let exe = std::env::current_exe().ok().and_then(|one| std::fs::metadata(one).ok()).map(|one| format!("{}:{:?}", one.len(), one.modified().ok())).unwrap_or_default();
        let unread: Vec<String> = plan.unread.iter().map(|one| format!("{} {}", one.0.display(), one.1)).collect();
        let names = [&[plan.name.clone(), core.path.display().to_string()], &*plan.friends, &*unread, &seen.iter().map(|one| format!("{} {:016x}", one.0, mark(&[one.1], &[]))).collect::<Vec<_>>()].concat().join("\0");
        let mark_of = |said: &Value| {
            let more = said["read"].as_array().into_iter().flatten().filter_map(|one| Some(PathBuf::from(one.as_str()?)));
            let own = if let project::Core::File(one) = &plan.core { Some(one) } else { None };
            let files: Vec<PathBuf> = plan.files.iter().chain(&plan.behind).chain(&plan.others).chain(&plan.runs).chain(own).cloned().chain(more).collect();
            mark(&[exe.as_bytes(), project::sdk_mark(sdk).as_bytes(), project::WORKER.as_bytes(), plan.args.join("\0").as_bytes(), names.as_bytes()], &files)
        };
        let file = self.kept.join(format!("dotnet/{:016x}", mark(&[plan.file.as_os_str().as_encoded_bytes(), plan.target.as_bytes(), &[plan.is_release as u8]], &[])));
        if let Some(known) = Built::read(&file).filter(|one| one.mark == mark_of(&one.said)) {
            return Ok(known);
        }
        // Somebody may write into a file while the compiler reads them
        for _ in 0..3 {
            let compiler = match &mut self.compiler {
                Some(one) => one,
                None => self.compiler.insert(Compiler::start(sdk, &self.kept, Compiler::SECONDS)?),
            };
            let before = mark_of(&Value::Null);
            let mut built = compiler.compile(sdk, plan, core, seen).unwrap_or_else(Built::failed);
            if built.said["stopped"] == true {
                self.compiler = None;
                return Ok(built);
            }
            if before == mark_of(&Value::Null) {
                built.mark = mark_of(&built.said);
                // Which file a script has looked for in vain, nobody says, so it gets asked again
                if self.root.extension().is_none_or(|one| one != "fsx") || built.said["errors"].as_array().is_some_and(Vec::is_empty) {
                    _ = built.keep(&plan.file, &self.kept, &file);
                }
                return Ok(built);
            }
        }
        Ok(Built::failed("the files change all the time".into()))
    }

    /// The code of the project that isn't compiled now. It may run together with what is.
    fn unknown(&self, plan: &Plans, all: &[Piece]) -> Vec<Unknown> {
        let texts = |one: &Plan| one.sources().map(|one| project::contents(one).ok()).collect::<Option<Vec<_>>>();
        let mut unknown = vec![];
        // What a build does for somebody who only compiles the same files runs in his program, and not in this one. There, his own build of these files is open
        let hidden = |at: usize| plan.all[at].hidden.as_ref().filter(|_| at < plan.many);
        for (at, one) in plan.all.iter().enumerate().filter(|one| !all[one.0].is_fine || !one.1.unread.is_empty() || hidden(one.0).is_some()) {
            let whose = match (one.unread.first(), hidden(at)) {
                (Some((file, _)), _) => format!("nobody can read {}", shown(file, &plan.folder)),
                (None, Some(why)) => why.clone(),
                _ => format!("{} doesn't compile right now", shown(&one.file, &plan.folder)),
            };
            let around: Vec<Vec<u8>> = plan.all.iter().enumerate().filter(|other| other.0 != at).filter_map(|one| texts(one.1)).flatten().collect();
            unknown.push(Unknown { whose, words: texts(one).filter(|_| one.unread.is_empty() && hidden(at).is_none()).map(|texts| Words::of_sources(&texts, &around)) });
        }
        unknown
    }

    /// Only one `FSharp.Core` can run: the newest, and the one for the newest .NET, since that has all that the others have.
    fn core_that_runs(&mut self, cores: Vec<FSharpCore>) -> Result<PathBuf, String> {
        let mut best: Option<((Vec<u32>, usize), PathBuf)> = None;
        for one in cores {
            if best.as_ref().is_some_and(|best| best.1 == one.path) {
                continue;
            }
            let read = match self.read.get(&one.path) {
                Some(known) => known.clone(),
                None => {
                    let image = match one.what { Some(what) => Image::read(what.to_vec()), None => project::library(&one.path) };
                    Arc::new(Assembly::new(image.map_err(|why| format!("{}: {why}", one.path.display()))?, Whose::System))
                }
            };
            let how_new = (read.image.version(), read.image.rows(meta::METHOD) as usize);
            self.read.insert(one.path.clone(), read);
            if best.as_ref().is_none_or(|best| best.0 < how_new) {
                best = Some((how_new, one.path));
            }
        }
        best.map(|one| one.1).ok_or_else(|| "there's no project".into())
    }

    /// The functions come apart by the projects that they're from.
    fn lower(&mut self, sdk: &Sdk, plan: &Plans, all: Vec<Piece>, cores: Vec<FSharpCore>) -> Result<(Unit, Vec<Vec<Compiled>>, Library, Vec<(SymId, (Text, u8), Text)>), String> {
        let read = |one: Vec<u8>| Image::read(one).map_err(|one| format!("nobody can read what the F# compiler has made: {one}"));
        let fsharp = self.core_that_runs(cores.into_iter().zip(&all).filter(|one| one.1.is_fine).map(|one| one.0).collect())?;
        // A script names its libraries itself
        let named = all.iter().flat_map(|one| one.built.said["libraries"].as_array()).flatten().filter_map(|one| one.as_str()).map(PathBuf::from);
        // A lone file has no sets
        let lone = plan.all.iter().filter(|_| plan.sets.is_empty()).flat_map(|one| &one.others).cloned();
        let files = lone.chain(named).filter(|one| *one != fsharp).map(|one| if one.ends_with(project::INTERACTIVE) { (one, Whose::System) } else { (one, Whose::Other) });
        let files = files.chain(plan.all.iter().flat_map(|one| &one.extras).cloned().chain([fsharp.clone()]).map(|one| (one, Whose::System))).collect();
        let sets = plan.sets.iter().map(|one| one.iter().filter(|one| *one.1 != fsharp).map(|one| (one.0.clone(), one.1.clone())).collect()).collect();
        let mut world = World::new(sdk.runtime.clone(), files, sets, std::mem::take(&mut self.read))?;
        let mut unknown = self.unknown(plan, &all);
        let is_program = plan.troubles.is_empty()
            && unknown.is_empty()
            && all.iter().all(|one| one.is_fine)
            && (plan.is_program || all.iter().all(|one| one.built.said["exe"] == true));
        let names = |what: &str| -> FxHashSet<String> { all.iter().flat_map(|one| one.built.said["files"].as_array()).flatten().flat_map(|one| one[what].as_array()).flatten().filter_map(|one| Some(one.as_str()?.into())).collect() };
        let mut nullable = names("nullable");
        if names("aliases").iter().any(|one| nullable.contains(one)) {
            nullable.insert("*".into());
        }
        let (mut own, mut compiled): (Vec<Option<u32>>, _) = (vec![], vec![]);
        for (one, plan) in all.into_iter().zip(&plan.all) {
            compiled.push(vec![]);
            if !one.is_fine || plan.is_only_read {
                own.push(None);
                continue;
            }
            let mut program = Assembly::new(read(one.built.program)?, Whose::Ours);
            // Several projects can make the same out of other files. Whoever leans on one of them means that one
            program.others = world.names_in(plan.set);
            program.others.extend(plan.meets.iter().filter_map(|at| Some((world.all[own[*at]? as usize].image.name(meta::ASSEMBLY, 1, 4).to_string(), world.all[own[*at]? as usize].name.clone()))));
            // Nobody finds that, so it's open
            program.others.extend(plan.blurred.iter().map(|one| (one.clone(), format!("another build of {one}"))));
            while own.iter().flatten().any(|at: &u32| world.all[*at as usize].name == program.name) {
                program.name += "'";
            }
            own.push(Some(world.add(program, Some(read(one.built.pdb)?))));
        }
        // What other names a library written in F# has for types, only F#'s compiler can read
        let is_fsharp = |world: &mut World, at: u32| world.all[at as usize].whose == Whose::Other && world.attribute(at, meta::ASSEMBLY << 24 | 1, "Microsoft.FSharp.Core.FSharpInterfaceDataVersionAttribute").is_some();
        let known = ["string", "obj", "exn", "list", "option", "array", "seq"];
        let libraries = world.not_from_dotnet();
        for (file, _) in &world.unread {
            let whose = format!("nobody can read {}", file.file_name().unwrap_or_default().to_string_lossy());
            unknown.push(Unknown { whose, words: project::bytes(file).ok().map(|one| Words::of_library(&one)) });
        }
        let is_closed = is_program && world.unread.is_empty();
        if nullable.iter().any(|one| !known.contains(&&**one)) && (!world.unread.is_empty() || libraries.into_iter().any(|at| is_fsharp(&mut world, at))) {
            nullable.insert("*".into());
        }
        world.hooks = hooks::find(&mut world, &own.iter().flatten().copied().collect::<Vec<_>>(), &unknown);
        nullable.extend(world.hooks.contains_key(&hooks::Hook::Unmade).then(|| "*".into()));
        world.list = listed::find(&mut world);
        let mut library = Library::new(world);
        (library.shapes.is_closed, library.shapes.nullable) = (is_closed, nullable);
        library.shapes.scan_closed_holders(&unknown);
        let (unit, made) = lower::project(&mut library.shapes, &own.iter().flatten().copied().collect::<Vec<_>>(), &|file| shown(Path::new(file), &plan.folder).into());
        let world = &mut library.shapes.world;
        let documents = world.documents();
        let symbols: FxHashMap<&str, SymId> = std::iter::zip(unit.symbols.iter().map(|one| &*one.name), (0..).map(SymId::new)).collect();
        let mut calls: FxHashMap<world::Key, Vec<(Text, u8)>> = FxHashMap::default();
        for (from, to, what) in std::mem::take(&mut library.shapes.finished_calls) {
            calls.entry(from).or_default().push((to, what));
        }
        let mut finished = vec![];
        for one in &made {
            let whose = outsiders::whose_input(world, &one.method);
            finished.extend(calls.get(&one.method.key).into_iter().flatten().map(|to| (symbols[&*one.symbol], to.clone(), whose.clone())));
        }
        for one in made {
            let Some(part) = own.iter().position(|part| *part == Some(one.method.key.0)) else { continue };
            let (row, lines) = (world.row(one.method.key), world.lines(one.method.key));
            let class = world.class((one.method.key.0, row.class)).name.to_string();
            let (file, lines) = match lines.first() {
                Some((document, _)) => (documents.get(document as usize - 1).map(|one| shown(Path::new(one), &plan.folder)).unwrap_or_default().into(), lines.0.iter().map(|one| one.2).filter(|one| *one > 0).collect()),
                None if *row.name == *".ctor" && !class.contains('@') => ("".into(), vec![]),
                // Nothing is left of it, since all that it calls only gets called in `Debug`
                None if !class.contains('@') && world.code(one.method.key).is_some_and(|one| one.ops.iter().all(|one| matches!(one.code, code::op::NOP | code::op::RET))) => ("".into(), vec![]),
                None => continue,
            };
            let is_open = |world: &mut World, ty| world.class_of(ty).is_some_and(|one| one.generic > 0);
            compiled[part].push(Compiled {
                symbol: one.symbol,
                lazy_starts: one.lazy_starts,
                class,
                name: row.name.to_string(),
                file,
                lines,
                is_generic: row.sig.generic > 0 || is_open(world, &one.method.of),
                gives: one.gives,
            });
        }
        compiled.iter_mut().for_each(|one: &mut Vec<Compiled>| one.sort_by(|a, b| a.symbol.cmp(&b.symbol)));
        self.read = world.read.iter().filter(|one| one.0.starts_with(&sdk.runtime) || *one.0 == fsharp).map(|one| (one.0.clone(), one.1.clone())).collect();
        Ok((unit, compiled, library, finished))
    }
}

#[cfg(test)]
mod tests;
