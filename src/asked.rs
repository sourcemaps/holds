//! What somebody asks about, and everything there is to say to that. `check` and `serve` both come through here, so neither of them can be silent where
//! the other one says something.

use crate::alone;
use crate::core::answer::{Answer, BROKEN, FINE, OPEN, WRONG, loose_json, trouble_json};
use crate::core::check::{Clock, answers_with};
use crate::core::lines::{may_be_in, words_in};
use crate::core::saved::{Saved, mark};
use crate::core::form::Text;
use crate::lang::{Language, Listed, Look, Loose, On, Project, Trouble, plain};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

const NOBODYS: &str = "this file wasn't read: it belongs to nothing that gets built here";
/// Nobody writes a source file that's longer. Without an end to it, the memory would be full.
const MOST_BYTES: u64 = 64 << 20;

/// Why nobody should even begin to read this. All links are followed here. None as well if there's nothing at all.
pub fn is_unreadable(file: &Path) -> Option<&'static str> {
    let about = std::fs::metadata(file).ok().filter(|one| !one.is_dir())?;
    if !about.is_file() { Some("it's no ordinary file, and reading it may never end") } else { (about.len() > MOST_BYTES).then_some("it's longer than 64 MB") }
}

fn text_of(file: &Path) -> String {
    let text = if is_unreadable(file).is_some() { None } else { std::fs::read(file).ok() };
    String::from_utf8_lossy(&text.unwrap_or_default()).into_owned()
}

/// The whole path, without `..`. If a link makes that another file, then where it really is.
pub fn whole(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or(path.into());
    let mut plain = PathBuf::new();
    for part in path.components() {
        if part == Component::ParentDir { _ = plain.pop() } else { plain.push(part) }
    }
    if plain == path || plain.canonicalize().ok() == path.canonicalize().ok() { plain } else { path.canonicalize().unwrap_or(path) }
}

pub fn worse(old: i32, new: i32) -> i32 {
    if old == BROKEN || new == BROKEN { BROKEN } else if old == WRONG || new == WRONG { WRONG } else { old.max(new) }
}

/// Which language it is, and the folder of the project, or a lone file.
pub type Place = (usize, PathBuf);

/// What somebody asked about in one project.
#[derive(Default)]
pub struct Asked {
    pub files: Vec<PathBuf>,
    /// Everything below these
    pub folders: Vec<PathBuf>,
}

/// The files below a folder that have a `holds:` in them, and what's known about each file from the last time.
#[derive(Default)]
pub struct Commented {
    known: HashMap<PathBuf, Known>,
    /// What looks like a source file and doesn't get read, with the reason.
    unread: BTreeMap<PathBuf, &'static str>,
    /// Where these files name something of `Limits`, and what was looked for in what kind of words.
    naming: HashMap<PathBuf, (Stamp, u64, Places)>,
}

#[derive(Clone)]
struct Known {
    stamp: Stamp,
    has_line: bool,
    /// The folder around it that a build has made, if there's one below the folder that somebody asks about.
    made: Option<Rc<Path>>,
}

/// Names and their lines.
type Places = Vec<(Text, u32)>;

/// The size, and when it has changed, also if somebody has set another time.
type Stamp = (u64, Option<SystemTime>, i64, i64, u64);

impl Commented {
    /// `changed`: whatever their times say.
    pub fn find(&mut self, folder: &Path, languages: &[Box<dyn Language>], changed: &[PathBuf]) -> Vec<(usize, PathBuf)> {
        let old = std::mem::take(&mut self.known);
        self.unread.clear();
        let mut found = vec![];
        let is_known = |path: &Path, stamp: &Stamp| old.get(path).filter(|one| one.stamp == *stamp && !changed.iter().any(|one| one == path)).map(|one| one.has_line);
        self.below(folder, &Below { top: folder, languages, old: &is_known }, None, &mut found);
        self.naming.retain(|path, one| self.known.get(path).is_some_and(|known| known.stamp == one.0) && !changed.contains(path));
        found
    }

    /// For somebody who asks about several folders.
    pub fn add(&mut self, other: Commented) {
        self.known.extend(other.known);
        self.unread.extend(other.unread);
    }

    /// Where does this file say one of these names? Not in its comments and texts. `is_alone`: it only counts what such a file may have from another one.
    fn places(&mut self, file: &Path, names: &Names, language: &dyn Language, is_alone: bool) -> Places {
        let Some(stamp) = self.known.get(file).map(|one| one.stamp) else { return vec![] };
        let mut hasher = DefaultHasher::new();
        (names, is_alone).hash(&mut hasher);
        let mark = hasher.finish();
        if let Some(old) = self.naming.get(file).filter(|one| (one.0, one.1) == (stamp, mark)) {
            return old.2.clone();
        }
        let code = plain::code_of(&text_of(file), &language.notation());
        let all = if is_alone { language.borrows(&code) } else { words_in(&code).map(|one| (one.0.into(), one.1)).collect() };
        let there: HashSet<&str> = all.iter().map(|one| &*one.0).collect();
        // `half` is a word like any other, but `Shelf` and `half` in one file is no chance
        let meant: HashSet<&str> = names.iter().filter(|one| one.iter().all(|one| there.contains(&**one))).filter_map(|one| one.last()).map(|one| &**one).collect();
        let mut found: Places = all.iter().filter(|one| meant.contains(&*one.0)).cloned().collect();
        found.dedup();
        self.naming.insert(file.into(), (stamp, mark, found.clone()));
        found
    }

    /// Is this a source file that was there the last time?
    pub fn has_seen(&self, file: &Path) -> bool {
        self.known.contains_key(file)
    }

    /// Does any file below the folder belong to this project? If they all have a project of their own further below, this one has nothing to say about them.
    fn has_one_of(&self, root: &Path, language: &dyn Language) -> bool {
        // Each one gets asked about: a project can name one of two files that lie side by side, or one that lies in another project's folder
        self.known.keys().filter(|one| language.has(one)).any(|one| language.project_of(one).is_some_and(|one| one == root || real(one) == root))
    }

    /// A line for everything that somebody could think was read, each with the folder that its names begin from, and how bad it is. `seen`: what was read.
    fn unread_lines(&self, seen: &dyn Fn(&Path) -> bool) -> Vec<(PathBuf, String, i32)> {
        let split = |one: &Path| (one.parent().unwrap_or(one).to_path_buf(), Text::from(&*one.file_name().unwrap_or_default().to_string_lossy()));
        let mut lines = vec![];
        // A build may well take such a link along, and then its language has read it
        for (path, why) in self.unread.iter().filter(|one| !seen(one.0)) {
            let (base, file) = split(path);
            lines.push((base, loose_json(&Loose { file, line: 0, name: None, what: "isn't read".into(), why: (*why).into() }), OPEN));
        }
        let mut made: BTreeMap<&Rc<Path>, usize> = BTreeMap::new();
        for (path, one) in self.known.iter().filter(|one| one.1.has_line) {
            if let Some(folder) = one.made.as_ref().filter(|_| !seen(path)) {
                *made.entry(folder).or_default() += 1;
            }
        }
        for (folder, count) in made {
            let (base, file) = split(folder);
            let what = format!("a build makes this folder, so nobody has read the {count} {} in there that {} a `holds:`", if count == 1 { "file" } else { "files" }, if count == 1 { "has" } else { "have" });
            lines.push((base, trouble_json(&Trouble { file, line: 0, what, is_note: true }), FINE));
        }
        lines
    }

    /// Not in hidden folders, nor where tools put what they make.
    fn below(&mut self, folder: &Path, how: &Below, made: Option<&Rc<Path>>, found: &mut Vec<(usize, PathBuf)>) {
        use std::os::unix::fs::MetadataExt;
        let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().collect();
        all.sort_by_key(|one| one.file_name());
        for one in all {
            let (path, name) = (one.path(), one.file_name());
            // Links aren't followed: what's behind them has its own place, and they could go round in circles
            let Ok(kind) = one.file_type() else { continue };
            if kind.is_dir() {
                let is_hidden = name == "node_modules" || name.as_encoded_bytes().starts_with(b".") || path.join("CACHEDIR.TAG").is_file();
                if !is_hidden {
                    let new = (made.is_none() && plain::is_made(&path)).then(|| Rc::from(&*path));
                    self.below(&path, how, made.or(new.as_ref()), found);
                }
            } else if let Some(at) = how.languages.iter().position(|one| one.has(&path)) {
                // A link to a file is followed, as long as it stays in the project
                let Ok(about) = std::fs::metadata(&path) else { continue };
                if about.is_dir() {
                    continue;
                }
                let leads_out = || kind.is_symlink() && !how.is_inside(&path, &*how.languages[at]);
                if let Some(why) = is_unreadable(&path).or_else(|| leads_out().then_some("it's a link to a file outside of this project")) {
                    self.unread.insert(path, why);
                    continue;
                }
                let stamp = (about.len(), about.modified().ok(), about.ctime(), about.ctime_nsec(), about.ino());
                let has_line = (how.old)(&path, &stamp).unwrap_or_else(|| may_be_in(&text_of(&path)));
                self.known.insert(path.clone(), Known { stamp, has_line, made: made.cloned() });
                if has_line && made.is_none() {
                    found.push((at, path));
                }
            }
        }
    }
}

/// What stays the same while somebody looks through a folder.
struct Below<'a> {
    top: &'a Path,
    languages: &'a [Box<dyn Language>],
    /// Whether a file has a line, if it's still as it was the last time.
    old: &'a dyn Fn(&Path, &Stamp) -> Option<bool>,
}

impl Below<'_> {
    /// Does this link stay below the folder, or at least in the project that it lies in?
    fn is_inside(&self, link: &Path, language: &dyn Language) -> bool {
        let Ok(to) = link.canonicalize() else { return false };
        to.starts_with(self.top) || language.project_of(link).is_some_and(|one| to.starts_with(real(one)))
    }
}

fn real(root: PathBuf) -> PathBuf {
    root.canonicalize().unwrap_or(root)
}

/// The words of a name: `Shelf` and `half` for `Shelf::half`.
type Names = BTreeSet<Vec<String>>;

/// The functions whose inputs have limits. Whoever calls one of them has to be looked at, whether there's a `holds:` in that file or not.
fn limited(functions: &[Listed]) -> Names {
    let has_limits = |one: &&Listed| one.limits.iter().any(|one| matches!(one.on, On::Input(_)));
    let words = |one: &Listed| words_in(one.name.split('(').next().unwrap_or("")).map(|one| one.0.to_string()).collect::<Vec<_>>();
    functions.iter().filter(has_limits).map(words).filter(|one| !one.is_empty()).collect()
}

/// What's known by now about the projects that somebody asks about at once: which functions have limits, and which files have been read together with those.
#[derive(Default)]
pub struct Limits {
    all: BTreeMap<Place, (Names, HashSet<PathBuf>)>,
}

impl Limits {
    /// One line, for a process that begins where this one has broken down.
    pub fn text(&self, place: &Place) -> String {
        self.all.get(place).map_or(String::new(), |one| serde_json::json!([one.0, one.1]).to_string())
    }

    pub fn read(&mut self, place: Place, text: &str) {
        if let Ok(one) = serde_json::from_str(text) {
            self.all.insert(place, one);
        }
    }

    /// What's left to say when all projects are through. Each line comes with the folder that its file lies in, and with how bad it is.
    /// Files that belong to no project get read alone. So if one of them names a function with limits that stands elsewhere, nobody has looked at that.
    pub fn rest(&self, languages: &[Box<dyn Language>], commented: &mut Commented) -> Vec<(PathBuf, String, i32)> {
        let mut lines = commented.unread_lines(&|file| self.all.values().any(|one| one.1.contains(file)));
        let mut files: Vec<PathBuf> = commented.known.iter().filter(|one| one.1.made.is_none()).map(|one| one.0.clone()).collect();
        files.sort();
        for (at, language) in languages.iter().enumerate() {
            let all: Vec<_> = self.all.iter().filter(|one| one.0.0 == at && !one.1.0.is_empty()).map(|one| one.1).collect();
            let names: Names = all.iter().flat_map(|one| one.0.iter().cloned()).collect();
            if names.is_empty() {
                continue;
            }
            for file in files.iter().filter(|one| language.has(one)) {
                let mut places = commented.places(file, &names, &**language, true);
                // Whoever has read the two together has said what there is to say
                places.retain(|name| !all.iter().any(|one| one.1.contains(file) && one.0.iter().any(|one| one.last().is_some_and(|one| **one == *name.0))));
                if places.is_empty() || language.project_of(file).is_some() {
                    continue;
                }
                let (base, name) = (file.parent().unwrap_or(file), file.file_name().unwrap_or_default().to_string_lossy());
                lines.push((base.to_path_buf(), loose_json(&nobodys(&name, &places, "this file belongs to no project, so nobody looks at the two together")), OPEN));
            }
        }
        lines
    }
}

/// Everything that a file calls that nobody has read, in one line: it's about the file, and whoever reads that one finds all of it. A language that finds such
/// a file by itself says it with this too.
pub fn nobodys(file: &str, places: &[(Text, u32)], why: &str) -> Loose {
    const MOST: usize = 3;
    let mut names: Vec<&str> = vec![];
    places.iter().for_each(|one| if !names.contains(&&*one.0) { names.push(&one.0) });
    let more = if names.len() > MOST { format!(" and {} more", names.len() - MOST) } else { String::new() };
    names.truncate(MOST);
    Loose { file: file.into(), line: places.first().map_or(0, |one| one.1), name: None, what: format!("calls {}{more}", names.join(", ")), why: why.into() }
}

/// The project whose lines don't have to say which one they're from: the folder that somebody asks about, or the one that it belongs to, if there's no other.
pub fn plain_root<'a>(folder: &Path, roots: impl Iterator<Item = &'a Place>) -> Option<PathBuf> {
    let all: BTreeSet<&PathBuf> = roots.map(|one| &one.1).collect();
    let is_only = all.len() == 1;
    all.into_iter().find(|one| *one == folder || is_only && folder.starts_with(one)).cloned()
}

/// Every project that has something to say about this folder, and what it's asked. Nobody else decides that: `check` and `serve` would say different things.
/// - The one that the folder belongs to, one for each language. That's its own one, or a bigger one around it, such as the workspace of a package: whatever is
///   in there can be about the rest of it. But if none of the files in the folder belongs to it, it has nothing to say about them, unless the folder is the project.
///   If several languages have a project here, one of them builds it, and the others are only a bit of it, such as the C that a `build.rs` compiles. Those count
///   if any of their files in the folder has a `holds:`. Whoever wants to hear about them without that names one of them, or a folder that has nothing else in it.
/// - Those further below, and files that stand alone, if there's a `holds:` in them.
///
/// Each of them only gets asked about what's in this folder. `None`: nobody here knows such a folder. One in a project that just has no source files is fine.
pub fn projects_of(folder: &Path, languages: &[Box<dyn Language>], commented: &mut Commented, changed: &[PathBuf]) -> Option<BTreeMap<Place, Asked>> {
    let found = commented.find(folder, languages, changed);
    let mut all: BTreeMap<Place, Asked> = BTreeMap::new();
    let mut is_known = !found.is_empty();
    // Any name will do: only the folder decides
    let around = |one: &dyn Language| one.project_of(&folder.join("_")).map(real);
    for (at, one) in languages.iter().enumerate() {
        // Most languages have nothing in here, and it can take them long to find out whose folder it is
        let has_files = commented.known.keys().any(|file| one.has(file));
        if has_files || one.is_in(folder) {
            let root = around(&**one);
            is_known |= root.is_some();
            all.extend(root.filter(|root| root == folder || commented.has_one_of(root, &**one)).map(|root| ((at, root), Asked::default())));
        }
    }
    is_known = is_known || languages.iter().any(|one| around(&**one).is_some());
    // One of them builds all of this, and how it builds the rest stands in a `build.rs` that nobody here reads. Rust does, wherever it is
    let how_many = |at: usize| (languages[at].has(Path::new("any.rs")), commented.known.keys().filter(|file| languages[at].has(file)).count());
    let builds = all.keys().map(|one| one.0).max_by_key(|at| how_many(*at));
    all.retain(|one, _| Some(one.0) == builds || found.iter().any(|file| file.0 == one.0));
    for (at, file) in found {
        let root = languages[at].project_of(&file).map_or(file.clone(), real);
        all.entry((at, root)).or_default().files.push(file);
    }
    all.values_mut().for_each(|one| one.folders.push(folder.into()));
    is_known.then_some(all)
}

/// The answers of a look as lines, by their files, and how bad it is.
pub struct Said {
    pub lines: Vec<(String, String)>,
    pub number: i32,
    /// Nothing of this project works, and maybe that's no fault of its own: the compiler is missing. If that comes later, whoever looks again has to begin anew.
    pub is_hopeless: bool,
}

/// Who wants to hear what's known before the rest.
pub type Early<'a> = Option<&'a mut dyn FnMut(Vec<String>)>;

/// `is_told`: whether the functions of an asked file count as well.
fn said(look: &Look, saved: &mut Saved, helpless: &mut HashSet<String>, is_asked: &dyn Fn(&str) -> bool, is_told: &dyn Fn(&str) -> bool, early: Early) -> Said {
    let mut found = Said { lines: vec![], number: FINE, is_hopeless: look.is_helpless || look.troubles.iter().any(|one| one.file.is_empty() && !one.is_note) };
    for one in look.troubles.iter().filter(|one| is_asked(&one.file) || !one.is_note && one.line == 0) {
        if !look.is_helpless || helpless.insert(one.what.clone()) {
            found.lines.push((one.file.to_string(), trouble_json(one)));
        }
        found.number = worse(found.number, if one.is_note { FINE } else { BROKEN });
    }
    for one in look.units.iter().filter_map(|one| one.unread.as_ref()) {
        let trouble = Trouble { file: one.file.clone(), line: 0, what: one.why.to_string(), is_note: false };
        found.lines.push((one.file.to_string(), trouble_json(&trouble)));
        found.number = BROKEN;
    }
    let told = |all: Vec<Answer>| all.into_iter().filter(|one| is_told(&one.file)).collect::<Vec<_>>();
    let mut early = early.map(|early| move |all| early(told(all).iter().flat_map(Answer::lines).collect()));
    let early = early.as_mut().map(|one| one as &mut dyn FnMut(Vec<Answer>));
    for one in &told(answers_with(look, saved, early)) {
        found.lines.extend(one.lines().into_iter().map(|line| (one.file.clone(), line)));
        found.number = worse(found.number, one.exit_number());
    }
    for one in look.loose.iter().filter(|one| is_told(&one.file)) {
        found.lines.push((one.file.to_string(), loose_json(one)));
        found.number = worse(found.number, OPEN);
    }
    found
}

/// One project, and how to ask about it.
pub struct One<'a> {
    pub project: &'a mut dyn Project,
    pub language: &'a dyn Language,
    pub place: &'a Place,
    pub saved: &'a mut Saved,
    /// Empty means the whole project.
    pub named: &'a [PathBuf],
    pub changed: &'a [PathBuf],
    /// What was already said about others, since somebody has asked, whose language doesn't work here either. See `Look::is_helpless`.
    pub helpless: &'a mut HashSet<String>,
    pub commented: &'a mut Commented,
    pub limits: &'a mut Limits,
}

impl One<'_> {
    /// The folder that the names of its files begin from.
    pub fn base(&self) -> PathBuf {
        let root = &self.place.1;
        if root.is_dir() { root.clone() } else { root.parent().map(Path::to_path_buf).unwrap_or_default() }
    }

    /// Everything that there is to say, and each of these files gets an answer. `early` gets what's known before the rest.
    pub fn answers(mut self, asked: Asked, mut early: Early) -> Said {
        let mut clock = Clock::new();
        let (base, root) = (self.base(), &*self.place.1);
        // Which of the files that somebody asked about is this? A language part may know it under another path
        let real: HashSet<PathBuf> = if asked.folders.iter().any(|one| one == root) { HashSet::new() } else { asked.files.iter().filter_map(|one| one.canonicalize().ok()).collect() };
        let is_asked = remembered(|file: &str| {
            let path = base.join(file);
            asked.folders.iter().any(|one| one == root || whole(&path).starts_with(one)) || asked.files.contains(&path) || path.canonicalize().is_ok_and(|one| real.contains(&one))
        });
        // A build may take files along that lie outside of the folder. They get read, but nobody has asked about what's in there. Only an error counts: it's why
        // nothing works. That's how F# does it. The others still tell about them, such as Rust about a package beside the folder
        let tells_all = !self.language.has(Path::new("any.fs"));
        let folders: Vec<PathBuf> = asked.folders.iter().cloned().chain(asked.folders.iter().filter_map(|one| one.canonicalize().ok())).collect();
        let is_in = |path: &Path| folders.iter().any(|one| path.starts_with(one));
        // A link in the folder can lead out of it as well
        let is_told = remembered(|file: &str| {
            let path = base.join(file);
            is_asked(file) && (tells_all || !is_in(root) || is_in(&path.canonicalize().unwrap_or_else(|_| whole(&path))) || asked.files.contains(&path))
        });
        let look = self.look(self.named, self.changed, 1);
        clock.say("the language part");
        let is_hopeless = look.is_err();
        let look = look.unwrap_or_else(|one| one);
        let mut said = said(&look, self.saved, self.helpless, &is_asked, &is_told, early.as_mut().map(|one| &mut **one as &mut dyn FnMut(Vec<String>)));
        // A file that nobody has read is no file without functions
        let mut seen: HashSet<PathBuf> = look.sources.iter().map(|one| &*one.file).chain(said.lines.iter().map(|one| &*one.0)).map(|one| base.join(one)).collect();
        let mut names = limited(&look.functions);
        // Nobody has asked about what's in those, and nobody would know that their promises went unchecked: one line names each of them
        let outside: BTreeSet<&Text> = look.sources.iter().map(|one| &one.file).filter(|one| is_asked(one) && !is_told(one)).collect();
        for file in outside {
            let path = whole(&base.join(&**file));
            let many = text_of(&path).lines().filter(|one| may_be_in(one)).count();
            if many > 0 {
                let (lines, them) = if many == 1 { ("line", "it") } else { ("lines", "them") };
                let what = format!("{many} `holds:` {lines}, and nobody has checked {them} here: this file lies outside of the folder that was asked about. `holds check {}` does", path.canonicalize().unwrap_or(path).display());
                said.lines.push((file.to_string(), trouble_json(&Trouble { file: file.clone(), line: 0, what, is_note: true })));
            }
        }
        drop(look);
        let mut left = unread(asked.files.clone(), &seen);
        let mut why = NOBODYS;
        // The whole project may be without what only its tests need. That gets read if somebody asks for it by name
        if is_hopeless {
            why = "this file wasn't read, because nothing of this project was";
        } else if self.named.is_empty() && !left.is_empty() {
            if let Some(early) = &mut early {
                early(said.lines.iter().map(|one| one.1.clone()).collect());
            }
            let real: HashSet<PathBuf> = left.iter().filter_map(|one| one.canonicalize().ok()).collect();
            let is_left = remembered(|file: &str| left.contains(&base.join(file)) || base.join(file).canonicalize().is_ok_and(|one| real.contains(&one)));
            let look = self.look(&left, self.changed, 2);
            clock.say("the language part, asked by name");
            if look.is_err() {
                why = "this file wasn't read: this program broke down over it, and that's its own fault";
            }
            let look = look.unwrap_or_else(|_| Look::default());
            names.append(&mut limited(&look.functions));
            // Most of the time, nobody knows these files the second time either. Then there's no use in going through all the rest again
            let lost = look.units.iter().filter_map(|one| one.unread.as_ref()).map(|one| &one.file);
            let files = look.sources.iter().map(|one| &one.file).chain(look.functions.iter().map(|one| &one.file)).chain(look.units.iter().flat_map(|one| &one.files)).chain(lost);
            if files.chain(look.loose.iter().map(|one| &one.file)).any(|one| is_left(one)) || look.troubles.iter().any(|one| is_left(&one.file) || one.line == 0 && !one.is_note) {
                let before: HashSet<&String> = said.lines.iter().map(|one| &one.1).collect();
                let more = self::said(&look, self.saved, self.helpless, &is_left, &is_left, None);
                let new: Vec<_> = more.lines.into_iter().filter(|one| !before.contains(&one.1)).collect();
                seen.extend(look.sources.iter().map(|one| &*one.file).chain(new.iter().map(|one| &*one.0)).map(|one| base.join(one)));
                said.lines.extend(new);
                said.number = worse(said.number, more.number);
            }
            drop((look, is_left));
            left = unread(left, &seen);
        }
        for file in &left {
            let file = file.strip_prefix(&base).unwrap_or(file).display().to_string();
            let trouble = Trouble { file: file.as_str().into(), line: 0, what: why.into(), is_note: false };
            said.lines.push((file, trouble_json(&trouble)));
            said.number = BROKEN;
        }
        if !said.is_hopeless && self.named.is_empty() && !names.is_empty() {
            let callers = self.callers(&names, &seen, &asked);
            if !callers.is_empty() {
                if let Some(early) = &mut early {
                    early(said.lines.iter().map(|one| one.1.clone()).collect());
                }
                self.ask_callers(&callers, &mut said);
                clock.say("files without a line that call something with limits");
                seen.extend(callers.into_iter().map(|one| one.0));
            }
        }
        self.limits.all.insert(self.place.clone(), (names, seen));
        // A file in two parts of a project can have the same mistake in both
        let mut before = HashSet::new();
        said.lines.retain(|one| before.insert(one.1.clone()));
        said
    }

    /// Files of this project that nobody has read, although they name a function with limits, and where they do that.
    fn callers(&mut self, names: &Names, seen: &HashSet<PathBuf>, asked: &Asked) -> Vec<(PathBuf, Places)> {
        let (language, root) = (self.language, &self.place.1);
        let is_asked = |one: &PathBuf| asked.folders.iter().any(|folder| one.starts_with(folder));
        let mut files: Vec<PathBuf> = self.commented.known.iter().filter(|one| !one.1.has_line && one.1.made.is_none() && one.0.starts_with(root) && language.has(one.0) && is_asked(one.0) && !seen.contains(one.0)).map(|one| one.0.clone()).collect();
        files.sort();
        let mut found = vec![];
        for file in files {
            let places = self.commented.places(&file, names, language, false);
            let is_ours = || language.project_of(&file).is_some_and(|one| one.canonicalize().unwrap_or(one) == *root);
            if !places.is_empty() && is_ours() && !unread(vec![file.clone()], seen).is_empty() {
                found.push((file, places));
            }
        }
        found
    }

    /// They get asked about by name, apart from those with a `holds:`, because one of them that doesn't compile could spoil the others. If nobody can read one, only
    /// its calls count: nobody has said that this file is to be checked.
    fn ask_callers(&mut self, callers: &[(PathBuf, Places)], said: &mut Said) {
        let base = self.base();
        let files: Vec<PathBuf> = callers.iter().map(|one| one.0.clone()).collect();
        let look = self.look(&files, self.changed, 3);
        let mut why: HashMap<&PathBuf, Text> = HashMap::new();
        let mut read: HashSet<PathBuf> = HashSet::new();
        let mut look = match look {
            Ok(look) => {
                let real: HashMap<PathBuf, &PathBuf> = files.iter().flat_map(|one| [Some((one.clone(), one)), one.canonicalize().ok().map(|real| (real, one))]).flatten().collect();
                let which = |file: &str| real.get(&base.join(file)).or_else(|| real.get(&base.join(file).canonicalize().ok()?)).copied();
                read.extend(look.sources.iter().map(|one| &one.file).chain(look.functions.iter().map(|one| &one.file)).filter_map(|one| which(one)).cloned());
                let unread = look.units.iter().filter_map(|one| one.unread.as_ref()).map(|one| (&one.file, &*one.why));
                for (file, what) in look.troubles.iter().filter(|one| !one.is_note).map(|one| (&one.file, &*one.what)).chain(unread) {
                    if let Some(file) = which(file) {
                        why.entry(file).or_insert_with(|| format!("this file can't be read: {what}").into());
                    }
                }
                look
            }
            Err(_) => Look::default(),
        };
        read.retain(|one| !why.contains_key(one));
        let is_read = remembered(|file: &str| read.contains(&base.join(file)) || base.join(file).canonicalize().is_ok_and(|one| read.contains(&one)));
        look.troubles.retain(|one| one.is_note && is_read(&one.file));
        look.units.retain(|one| one.unread.is_none());
        if !read.is_empty() {
            let more = self::said(&look, self.saved, self.helpless, &is_read, &is_read, None);
            said.lines.extend(more.lines);
            said.number = worse(said.number, more.number);
        }
        for (file, places) in callers.iter().filter(|one| !read.contains(&one.0)) {
            let name = file.strip_prefix(&base).unwrap_or(file).display().to_string();
            let why = why.get(file).map_or(NOBODYS, |one| one);
            said.lines.push((name.clone(), loose_json(&nobodys(&name, places, why))));
            said.number = worse(said.number, OPEN);
        }
    }

    /// `Err`: this program breaks down over it. `turn`: the first look at a project, or a later one that asks for something by name.
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf], turn: u8) -> Result<Look, Look> {
        let root = &self.place.1;
        let mut hasher = DefaultHasher::new();
        (root, turn).hash(&mut hasher);
        if let Some(is_too_big) = alone::reads(hasher.finish()) {
            return Err(hopeless(&self.base(), named, is_too_big));
        }
        #[cfg(debug_assertions)]
        {
            alone::break_down(if turn > 1 { "reading again" } else { "reading" });
            alone::break_down(&format!("reading {}", root.file_name().unwrap_or_default().to_string_lossy()));
        }
        let look = self.project.look(named, changed);
        // A later look asks for other builds of the same functions, so it has a place of its own. One that isn't a project's first look is about the same names
        self.saved.is_about(mark((self.place.0, root, turn)));
        Ok(look)
    }
}

/// The same question comes for each function of a file.
fn remembered(ask: impl Fn(&str) -> bool) -> impl Fn(&str) -> bool {
    let known: RefCell<HashMap<String, bool>> = RefCell::default();
    move |file| {
        let old = known.borrow().get(file).copied();
        old.unwrap_or_else(|| *known.borrow_mut().entry(file.into()).or_insert_with(|| ask(file)))
    }
}

/// Those that nobody has read, as long as they're there.
fn unread(files: Vec<PathBuf>, seen: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut left: Vec<PathBuf> = files.into_iter().filter(|one| !seen.contains(one) && one.is_file()).collect();
    if !left.is_empty() {
        // A language part may know it under another path
        let real: HashSet<PathBuf> = seen.iter().filter_map(|one| one.canonicalize().ok()).collect();
        left.retain(|one| one.canonicalize().map_or(true, |one| !real.contains(&one)));
    }
    left
}

/// Instead of what a language part finds out, if this program breaks down over it.
fn hopeless(base: &Path, files: &[PathBuf], is_too_big: bool) -> Look {
    let what = if is_too_big {
        format!("this project takes more than {:.1} GB of memory, and that's the most this program allows itself here. `HOLDS_MEMORY=32` allows 32 GB", alone::most_memory() as f64 / (1u64 << 30) as f64)
    } else {
        "this program broke down while it read the project, and that's its own fault".into()
    };
    let trouble = |file: String| Trouble { file: file.into(), line: 0, what: what.clone(), is_note: false };
    let files = if files.is_empty() { vec![String::new()] } else { files.iter().map(|one| one.strip_prefix(base).unwrap_or(one).display().to_string()).collect() };
    Look { troubles: files.into_iter().map(trouble).collect(), ..Look::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::form::{Unit, Unread};
    use crate::lang::{Fits, Limit, Passing, Source};
    use std::sync::Arc;

    /// Every folder is a project, and `look` gives what the test wants.
    struct Fake;

    impl Language for Fake {
        // With `.fs` as well, so that it says nothing about what lies outside of the folder
        fn has(&self, file: &Path) -> bool {
            file.extension().is_some_and(|one| one == "fake" || one == "fs")
        }

        fn is_in(&self, _: &Path) -> bool {
            true
        }

        fn project_of(&self, file: &Path) -> Option<PathBuf> {
            file.parent().map(Path::to_path_buf)
        }

        fn notation(&self) -> plain::Notation {
            crate::lang::all()[0].notation()
        }

        fn open(&self, _: &Path, _: &Path) -> Box<dyn Project> {
            unreachable!()
        }
    }

    /// Has nothing in there, and takes long to say whose a file is.
    struct Slow;

    impl Language for Slow {
        fn has(&self, _: &Path) -> bool {
            false
        }

        fn is_in(&self, _: &Path) -> bool {
            false
        }

        fn project_of(&self, _: &Path) -> Option<PathBuf> {
            panic!("this would come with every edit")
        }

        fn notation(&self) -> plain::Notation {
            crate::lang::all()[0].notation()
        }

        fn open(&self, _: &Path, _: &Path) -> Box<dyn Project> {
            unreachable!()
        }
    }

    /// Gives this for the whole project and that for files by name, and remembers what it was told.
    struct Told<F: Fn(&[PathBuf]) -> Look>(F, Vec<(Vec<PathBuf>, Vec<PathBuf>)>);

    impl<F: Fn(&[PathBuf]) -> Look + Send> Project for Told<F> {
        fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look {
            self.1.push((named.into(), changed.into()));
            self.0(named)
        }
    }

    /// All lines about a folder with these files.
    fn said(files: &[(&str, &str)], look: impl Fn(&[PathBuf]) -> Look + Send) -> (Vec<String>, i32, Vec<(Vec<PathBuf>, Vec<PathBuf>)>) {
        let folder = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let root = folder.0.canonicalize().unwrap();
        files.iter().for_each(|one| std::fs::write(root.join(one.0), one.1).unwrap());
        let languages: Vec<Box<dyn Language>> = vec![Box::new(Slow), Box::new(Fake)];
        let (mut commented, mut limits) = (Commented::default(), Limits::default());
        let (place, asked) = projects_of(&root, &languages, &mut commented, &[]).unwrap().pop_first().unwrap();
        let mut project = Told(look, vec![]);
        let changed = [root.join("changed.fake")];
        let one = One { project: &mut project, language: &Fake, place: &place, saved: &mut Saved::default(), named: &[], changed: &changed, helpless: &mut HashSet::new(), commented: &mut commented, limits: &mut limits };
        let said = one.answers(asked, None);
        let short = |all: Vec<PathBuf>| all.into_iter().map(|one| one.strip_prefix(&root).unwrap().to_path_buf()).collect();
        (said.lines.into_iter().map(|one| one.1).collect(), said.number, project.1.into_iter().map(|one| (short(one.0), short(one.1))).collect())
    }

    /// A name of a file means nothing if nobody says where it begins.
    #[test]
    fn whose_lines_say_where_they_are_from() {
        let plain = |roots: &[&str]| plain_root(Path::new("/a/b"), roots.iter().map(|one| (0, PathBuf::from(one))).collect::<Vec<Place>>().iter());
        let is = |one: &str| Some(PathBuf::from(one));
        assert_eq!([plain(&["/a/b"]), plain(&["/a/b", "/a", "/a/b/c"]), plain(&["/a"]), plain(&["/a", "/a/b/c"]), plain(&["/a/b/c"])], [is("/a/b"), is("/a/b"), is("/a"), None, None]);
    }

    /// Somebody has changed a file, and only a look by name gets to it: that look has to hear about it, whatever the file's time says.
    #[test]
    fn each_look_hears_what_has_changed() {
        let (lines, number, told) = said(&[("a.fake", "holds: one"), ("b.fake", "nothing")], |_| Look::default());
        assert!(lines.len() == 1 && lines[0].contains("a.fake") && lines[0].contains(NOBODYS) && number == BROKEN, "{lines:?}");
        let changed = vec![PathBuf::from("changed.fake")];
        assert_eq!(told, [(vec![], changed.clone()), (vec!["a.fake".into()], changed)]);
    }

    /// If nobody can read it, there's a reason, also if the unit has nothing else in it than that.
    #[test]
    fn why_a_file_by_name_is_unread() {
        let look = |named: &[PathBuf]| match named {
            [] => Look::default(),
            _ => Look { units: vec![Arc::new(Unit { unread: Some(Unread { file: "a.fake".into(), why: "line 7 is odd".into() }), ..Unit::default() })], ..Look::default() },
        };
        let (lines, number, _) = said(&[("a.fake", "holds: one")], look);
        assert!(lines.len() == 1 && lines[0].contains("line 7 is odd") && number == BROKEN, "{lines:?}");
    }

    /// The limit stands in a file that's only read when somebody asks for it by name, and then its callers count as well.
    #[test]
    fn a_limit_that_a_second_look_finds() {
        let half = || Listed { file: "a.fake".into(), name: "half".into(), limits: vec![Limit { line: 1, on: On::Input(0), what: "n is 1..=9".into(), fits: Fits::Unknown("so".into()) }], hidden: Some("so".into()), ..Listed::default() };
        let look = |named: &[PathBuf]| Look { functions: if named.iter().any(|one| one.ends_with("a.fake")) { vec![half()] } else { vec![] }, ..Look::default() };
        let (_, _, told) = said(&[("a.fake", "holds: n is 1..=9"), ("b.fake", "half(3)"), ("c.fake", "other(3)")], look);
        assert_eq!(told.into_iter().map(|one| one.0).collect::<Vec<_>>(), [vec![], vec![PathBuf::from("a.fake")], vec![PathBuf::from("b.fake")]]);
    }

    #[test]
    fn a_file_gets_one_line() {
        let places = |all: &[(&str, u32)]| all.iter().map(|one| (one.0.into(), one.1)).collect::<Places>();
        let what = |all: &[(&str, u32)]| nobodys("f", &places(all), "").what;
        assert_eq!([what(&[("a", 1), ("b", 1), ("a", 2)]), what(&[("a", 1), ("b", 1), ("a", 2), ("c", 3)]), what(&[("d", 1), ("b", 1), ("a", 2), ("c", 3), ("e", 3)])], ["calls a, b", "calls a, b, c", "calls d, b, a and 2 more"]);
    }

    /// Without a `holds:`, a file only counts if it names a function with a limit, by all words of its name.
    #[test]
    fn who_calls_something_with_a_limit() {
        let half = || Listed { file: "a.fake".into(), name: "Shelf::half".into(), limits: vec![Limit { line: 1, on: On::Input(0), what: "n is 1..=9".into(), fits: Fits::Unknown("so".into()) }], hidden: Some("so".into()), ..Listed::default() };
        let look = |_: &[PathBuf]| Look { functions: vec![half()], ..Look::default() };
        let files = [("a.fake", "holds: n is 1..=9"), ("b.fake", "Shelf\n  half(3) // half\nhalf"), ("c.fake", "half(3)"), ("d.fake", "// Shelf half"), ("e.fake", "f(\"http://\", Shelf.half(3))")];
        let (lines, number, told) = said(&files, look);
        let calls: Vec<&str> = lines.iter().filter(|one| one.contains("calls half")).map(|one| &one[..one.find(", \"what\"").unwrap()]).collect();
        let line = |file: &str, line: u32| format!(r#"{{"file": "{file}", "function": null, "line": {line}"#);
        assert_eq!(calls, [line("b.fake", 2), line("e.fake", 1)]);
        assert_eq!((number, told[1..].iter().map(|one| one.0.len()).collect::<Vec<_>>()), (OPEN, vec![2]));
    }

    /// A build takes files along from outside of the folder. Nobody has asked about what's in there, but an error there is why nothing works.
    #[test]
    fn what_lies_outside() {
        let file = |name: &str| Text::from(name);
        let look = |_: &[PathBuf]| Look {
            functions: ["a.fake", "../out.fake", "/out.fake", "inner/../../out.fake"].map(|one| Listed { file: file(one), name: format!("in {one}"), hidden: Some("so".into()), ..Listed::default() }).into(),
            loose: ["a.fake", "../out.fake"].map(|one| Loose { file: file(one), line: 1, name: None, what: format!("loose in {one}"), why: "so".into() }).into(),
            troubles: ["a.fake", "../out.fake"].map(|one| Trouble { file: file(one), line: 7, what: format!("wrong in {one}"), is_note: false }).into(),
            sources: vec![Arc::new(Source { file: file("a.fake"), ..Source::default() })],
            ..Look::default()
        };
        let (lines, _, _) = said(&[("a.fake", "holds: one")], look);
        let has = |what: &str| lines.iter().any(|one| one.contains(&format!("{what}\"")));
        assert!(["in a.fake", "loose in a.fake", "wrong in a.fake", "wrong in ../out.fake"].iter().all(|one| has(one)) && lines.len() == 4, "{lines:?}");
    }

    /// If such a file has promises, one line says that nobody has checked them, and it's no error.
    #[test]
    fn a_file_from_outside_gets_named() {
        let beside = Passing::new(&std::env::temp_dir().join("holds-tests"));
        let [promises, quiet] = [("promises.fake", "// holds: one\nx\n// holds: two\n"), ("quiet.fake", "x\n")].map(|(name, text)| {
            let path = beside.0.join(name);
            std::fs::write(&path, text).unwrap();
            Text::from(path.to_str().unwrap())
        });
        let look = |_: &[PathBuf]| Look {
            sources: ["a.fake".into(), promises.clone(), quiet.clone()].map(|file| Arc::new(Source { file, ..Source::default() })).into(),
            ..Look::default()
        };
        let (lines, number, _) = said(&[("a.fake", "holds: one")], look);
        assert!(lines.len() == 1 && lines[0].contains("promises.fake") && lines[0].contains("2 `holds:` lines, and nobody has checked them here") && number == FINE, "{lines:?}");
    }
}
