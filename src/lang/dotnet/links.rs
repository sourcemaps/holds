//! Which projects elsewhere compile files of a folder. Nobody asks MSBuild about each one around: what their files say is enough for nearly all of them.

use super::project::{MOST_LATE, Sdk, as_utf8, at_once, compiled, project_files, real};
use super::*;
use crate::lang::{plain, walk};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The files that somebody asks about: those that lie in this folder, and `files`.
struct Wanted<'a> {
    root: &'a Path,
    files: &'a FxHashSet<PathBuf>,
}

impl Wanted<'_> {
    fn has(&self, path: &Path) -> bool {
        self.files.contains(path) || path.starts_with(self.root) && belongs_to(path).as_deref() == Some(self.root)
    }

    /// Of a pattern, only the folder is known.
    fn has_some_below(&self, folder: &Path, goes_out: bool) -> bool {
        folder.starts_with(self.root) || goes_out && (self.root.starts_with(folder) || self.files.iter().any(|one| one.starts_with(folder)))
    }
}

/// Nobody waits longer than this for projects that he hasn't asked about.
const MOST_SECONDS: u64 = 100;

/// And nobody looks into more folders than these for them.
const MOST_FOLDERS: usize = 5000;

/// Projects around that make something out of files in here, though they lie elsewhere, or out of one of `files`. And what nobody has looked at, because all that took too long.
/// `around`: what lies below, and what belongs to the same repository or solution. Whoever has neither hasn't said that his neighbours have anything to do with him, and they can be
/// anybody's.
pub fn linking(root: &Path, files: &FxHashSet<PathBuf>, sdk: Option<&Sdk>) -> (Vec<PathBuf>, Option<String>) {
    let has_solution = |one: &&Path| std::fs::read_dir(one).into_iter().flatten().flatten().any(|one| Path::new(&one.file_name()).extension().is_some_and(|one| one == "sln" || one == "slnx"));
    let top = root.ancestors().find(|one| plain::is_repository(one)).or_else(|| root.ancestors().filter(has_solution).last()).unwrap_or(root);
    let (begun, not_asked) = (std::time::Instant::now(), AtomicUsize::new(0));
    let late = || sdk.map_or(0, |one| one.late.load(Ordering::Relaxed));
    let before = late();
    let is_late = || {
        let is_it = begun.elapsed().as_secs() >= MOST_SECONDS || late() >= MOST_LATE;
        not_asked.fetch_add(is_it as usize, Ordering::Relaxed);
        is_it
    };
    let (mut found, mut asked, mut left) = (vec![], vec![], MOST_FOLDERS);
    let (wanted, mut texts) = (Wanted { root, files }, FxHashMap::default());
    // The nearest ones first: whoever compiles a file of this one mostly lies beside it
    for (ring, inner) in root.ancestors().zip([None].into_iter().chain(root.ancestors().map(Some))).take_while(|one| one.0.starts_with(top)) {
        let mut todo = std::collections::VecDeque::from([ring.to_path_buf()]);
        while let Some(folder) = todo.pop_front().filter(|_| left > 0) {
            left -= 1;
            for one in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = one.path();
                if one.file_type().is_ok_and(|one| one.is_dir()) {
                    if inner != Some(&*path) && !one.file_name().as_encoded_bytes().starts_with(b".") && !plain::is_made(&path) {
                        todo.push_back(path);
                    }
                } else if path.extension().is_some_and(|one| one == "fsproj") && folder != root && one.file_type().is_ok_and(|one| one.is_file()) && !is_late() {
                    match links_into(&path, &wanted, &mut texts) {
                        Some(true) => found.push(path),
                        None => asked.push(path),
                        Some(false) => {}
                    }
                }
            }
        }
    }
    if let Some(sdk) = sdk {
        let all = at_once(&asked, 1, |one| !is_late() && compiled(one, sdk).iter().any(|one| wanted.has(&real(one))));
        found.extend(asked.into_iter().zip(all).filter(|one| one.1.unwrap_or(true)).map(|one| one.0));
    }
    found.sort();
    let not_asked = not_asked.into_inner() + late() - before;
    let unseen = if left == 0 { Some(format!("nobody knows whether a project around compiles files of this one as well: there are more than {MOST_FOLDERS} folders in {}", top.display())) } else { None };
    (found, unseen.or_else(|| (not_asked > 0).then(|| format!("nobody knows whether {not_asked} of the projects around compile files of this one as well: asking all of them takes too long"))))
}

/// What the files of a project say, as far as text goes.
struct Texts<'a> {
    project: &'a Path,
    /// All values that a property gets anywhere, whatever the conditions say.
    values: FxHashMap<String, Vec<String>>,
    compiles: Vec<String>,
    /// It imports something, and nobody can tell from the text what that is.
    is_unsure: bool,
    seen: Vec<PathBuf>,
}

/// No path and no value in a project is that long, and no file of a project that big. Of whatever goes beyond that, only MSBuild knows what it means.
const MOST_IN_TEXT: usize = 10_000;
const MOST_IN_FILE: u64 = 1 << 20;
const MOST_VALUES: usize = 200;
const MOST_FILES: usize = 200;

/// Does it compile one of these files? `None`: only MSBuild knows.
fn links_into(file: &Path, wanted: &Wanted, texts: &mut FxHashMap<PathBuf, Arc<str>>) -> Option<bool> {
    let folder = file.parent().unwrap_or(file);
    let all = Texts::of(file, texts);
    let mut is_unsure = all.is_unsure;
    for one in all.compiles.iter().flat_map(|one| all.filled(one)).flat_map(|one| one.split(';').map(str::to_string).collect::<Vec<_>>()) {
        let one = one.trim().replace('\\', "/");
        if one.is_empty() {
        } else if ["$(", "@(", "%("].iter().any(|open| one.contains(open)) {
            is_unsure = true;
        } else {
            // In front of the first `*` or `?` there can be the beginning of a name as well, and then only some of what's in that folder is meant
            let known = one.split(['*', '?']).next().unwrap_or("");
            let (below, begins) = if known == one { (known, "") } else { known.rsplit_once('/').map_or(("", known), |both| (&known[..both.0.len() + 1], both.1)) };
            let Ok(path) = folder.join(below).canonicalize() else { continue };
            if !if known == one { wanted.has(&path) } else { wanted.has_some_below(&path, one.contains("..")) } {
            } else if begins.is_empty() && !one.contains('?') {
                return Some(true);
            } else {
                is_unsure = true;
            }
        }
    }
    (!is_unsure).then_some(false)
}

/// What a source file goes by. The names tell where a build puts it.
const SOURCES: [&str; 3] = ["Compile", "CompileBefore", "CompileAfter"];

impl Texts<'_> {
    fn of<'a>(file: &'a Path, texts: &mut FxHashMap<PathBuf, Arc<str>>) -> Texts<'a> {
        let folder = file.parent().unwrap_or(file);
        let mut all = Texts { project: file, values: FxHashMap::default(), compiles: vec![], is_unsure: false, seen: vec![] };
        let beside = |name: &str| folder.ancestors().map(|one| one.join(name)).filter(|one| one.is_file()).collect::<Vec<_>>();
        // What an import is called can stand further down
        for _ in 0..3 {
            all.seen.clear();
            (all.compiles, all.is_unsure) = (vec![], false);
            for one in beside("Directory.Build.props").into_iter().rev().chain([file.to_path_buf()]).chain(beside("Directory.Build.targets")) {
                all.read(&one, texts);
            }
        }
        all
    }

    fn read(&mut self, file: &Path, texts: &mut FxHashMap<PathBuf, Arc<str>>) {
        if self.seen.iter().any(|one| one == file) {
            return;
        }
        self.seen.push(file.into());
        let text = texts.entry(file.into()).or_insert_with(|| {
            let text = walk::read_up_to(file, MOST_IN_FILE).and_then(as_utf8).unwrap_or_else(|_| TOO_MUCH.into());
            without_comments(&String::from_utf8_lossy(&text)).into()
        }).clone();
        if self.seen.len() > MOST_FILES || *text == *TOO_MUCH {
            self.is_unsure = true;
            return;
        }
        let shown = |one: Option<&Path>| one.map(|one| one.display().to_string()).unwrap_or_default();
        // These mean something else in each file
        let text = text.replace("$(MSBuildThisFileDirectory)", &format!("{}/", shown(file.parent()))).replace("$(MSBuildProjectDirectory)", &shown(self.project.parent()));
        let text = text.replace("$(MSBuildProjectName)", &self.project.file_stem().unwrap_or_default().to_string_lossy());
        let is_source = |name: &str| SOURCES.iter().any(|one| one.eq_ignore_ascii_case(name));
        for tag in text.split('<').skip(1) {
            let Some((head, inside)) = tag.split_once('>') else { continue };
            let name = head.split(|one: char| one.is_whitespace() || one == '/').next().unwrap_or("");
            let all = if is_source(name) || name == "Import" { attributes(head) } else { Some(vec![]) };
            // A `>` can stand in a condition, and who knows what else
            self.is_unsure |= all.is_none();
            let said = |key: &str| all.iter().flatten().find(|one| one.0 == key).map(|one| one.1.to_string());
            match name {
                one if is_source(one) => self.compiles.extend(said("Include")),
                "Import" => {
                    for one in said("Project").map(|one| self.filled(&one)).unwrap_or_default() {
                        if one.contains("$(") {
                            self.is_unsure |= !head.contains("Sdk=");
                        } else {
                            match imported(file.parent().unwrap_or(file), &one.replace('\\', "/")) {
                                Some(all) => all.iter().for_each(|one| self.read(one, texts)),
                                None => self.is_unsure = true,
                            }
                        }
                    }
                }
                "" => {}
                _ => {
                    let value = inside.trim().to_string();
                    let all = self.values.entry(name.to_lowercase()).or_default();
                    if all.len() >= MOST_VALUES || value.len() > MOST_IN_TEXT {
                        self.is_unsure = true;
                    } else if !value.is_empty() && !all.contains(&value) {
                        all.push(value);
                    }
                }
            }
        }
    }

    /// With all values that its properties can have. What nobody knows stays as it is, and so does everything if that's too much: each of them can double another one.
    fn filled(&self, text: &str) -> Vec<String> {
        let (mut todo, mut found, mut steps) = (vec![text.to_string()], vec![], 0);
        while let Some(one) = todo.pop() {
            steps += 1;
            if steps > 1000 || found.len() > MOST_VALUES || one.len() > MOST_IN_TEXT {
                return vec![text.into()];
            }
            let known = |(before, rest): (&str, &str)| {
                let (name, after) = rest.split_once(')')?;
                // `<A>$(A);more</A>` begins with nothing
                let values = self.values.get(&name.trim().to_lowercase())?.iter().map(|one| one.replace(&format!("$({name})"), ""));
                Some(values.map(|one| format!("{before}{one}{after}")).collect::<Vec<_>>())
            };
            match one.split_once("$(").and_then(known) {
                Some(all) => todo.extend(all.into_iter().rev()),
                None => found.push(one),
            }
        }
        found
    }
}

/// The files that an import names, and a `*` can stand for any part of a name. `None`: it stands in the name of a folder, and nobody here looks there.
fn imported(folder: &Path, named: &str) -> Option<Vec<PathBuf>> {
    let (below, name) = named.split_at(named.rfind('/').map_or(0, |one| one + 1));
    let (folder, is_any) = (folder.join(below), |one: char| matches!(one, '*' | '?'));
    if below.contains(is_any) {
        return None;
    }
    let (Some((begins, _)), Some((_, ends))) = (name.split_once(is_any), name.rsplit_once(is_any)) else {
        return Some(Some(real(&folder.join(name))).filter(|one| one.is_file()).into_iter().collect());
    };
    let has_it = |one: &str| one.len() >= begins.len() + ends.len() && one.starts_with(begins) && one.ends_with(ends);
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter(|one| one.file_name().to_str().is_none_or(has_it)).map(|one| real(&one.path())).filter(|one| one.is_file()).collect();
    all.sort();
    Some(all)
}

/// Instead of what's in a file that nobody here reads.
const TOO_MUCH: &str = "$(TooMuch)";

/// Whatever stands behind the name of a tag, each with its value. `None`: it's written in a way that nobody here reads.
fn attributes(head: &str) -> Option<Vec<(&str, &str)>> {
    let mut found = vec![];
    let mut rest = head.split_once(char::is_whitespace).map_or("", |one| one.1).trim();
    while !rest.trim_end_matches('/').is_empty() {
        let (key, value) = rest.split_once('=')?;
        let value = value.trim_start();
        let quote = value.chars().next().filter(|one| matches!(one, '"' | '\''))?;
        let (value, left) = value[1..].split_once(quote)?;
        found.push((key.trim(), value));
        rest = left.trim();
    }
    Some(found)
}

fn without_comments(text: &str) -> String {
    let mut parts = text.split("<!--");
    let first = parts.next().unwrap_or("").to_string();
    first + &parts.map(|one| one.split_once("-->").map_or("", |one| one.1)).collect::<String>()
}

/// The folder of the project that has this file. A lone file with projects elsewhere that compile it has its own folder.
pub fn belongs_to(file: &Path) -> Option<PathBuf> {
    let folder = file.parent()?;
    file.ancestors().skip(1).find(|one| !project_files(one).is_empty()).or(Some(folder)).map(Path::to_path_buf)
}

/// A folder can have hundreds of lone files, and each one asks. Finding out means reading every project near it.
static LINKED: Mutex<Vec<(PathBuf, bool)>> = Mutex::new(vec![]);

pub fn forget_linked() {
    LINKED.lock().unwrap_or_else(|one| one.into_inner()).clear();
}

/// Is this a folder of files that only projects elsewhere compile?
pub fn is_linked(folder: &Path) -> bool {
    let Ok(folder) = std::path::absolute(folder) else { return false };
    let mut known = LINKED.lock().unwrap_or_else(|one| one.into_inner());
    if let Some(one) = known.iter().find(|one| one.0 == folder) {
        return one.1;
    }
    let is_it = folder.ancestors().all(|one| project_files(one).is_empty()) && !linking(&folder, &FxHashSet::default(), Sdk::find().ok().as_ref()).0.is_empty();
    known.push((folder, is_it));
    is_it
}
