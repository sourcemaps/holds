//! `holds check [FILE|FOLDER]...` and `holds serve PROJECT`. `shown::HELP` has the rest.

mod alone;
mod core;
mod lang;
mod llvm;
mod prover;
mod shown;

use crate::core::answer::{Answer, BROKEN, FINE, OPEN, WRONG, loose_json, trouble_json};
use crate::core::check::{Clock, answers_with};
use crate::core::lines::may_be_in;
use crate::core::saved::Saved;
use lang::{Language, Look, Project, Trouble};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use shown::Shown;
use std::io::{IsTerminal, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};

const USAGE: &str = "usage: holds check [FILE|FOLDER]...  or  holds serve PROJECT, and `holds --help` says more";

fn main() {
    let (flags, args): (Vec<PathBuf>, Vec<PathBuf>) = std::env::args_os().skip(1).map(PathBuf::from).partition(|one| one.to_str().is_some_and(|one| one.starts_with('-') && one.len() > 1));
    let has = |name: &str| flags.iter().any(|one| one.as_os_str() == name);
    if let Some(strange) = flags.iter().find(|one| !["--all", "--json", "--text", "--help", "-h", "--version", "-V"].iter().any(|known| one.as_os_str() == *known)) {
        eprintln!("holds: nobody here knows `{}`. {USAGE}", strange.display());
        std::process::exit(BROKEN);
    }
    let is_terminal = std::io::stdout().is_terminal();
    // Other programs get JSON lines, as they can't do much with text
    let is_text = !has("--json") && (has("--text") || has("--all") || is_terminal);
    let look = is_text.then(|| (has("--all"), is_terminal && std::env::var_os("NO_COLOR").is_none()));
    let number = match args.split_first().map(|one| (one.0.to_str(), one.1)) {
        _ if has("--help") || has("-h") => say(shown::HELP),
        _ if has("--version") || has("-V") => say(env!("CARGO_PKG_VERSION")),
        Some((Some("help"), _)) => say(shown::HELP),
        Some((Some("version"), _)) => say(env!("CARGO_PKG_VERSION")),
        Some((Some("check"), files)) => {
            let (here, done) = ([PathBuf::from(".")], nameless(&kept()));
            alone::guarded(|| check(if files.is_empty() { &here } else { files }, look, done.as_ref()))
        }
        Some((Some("get-prover"), [])) => prover::fetch(),
        Some((Some("serve"), [project])) => {
            let told = nameless(&kept());
            alone::guarded(|| serve(project, told.as_ref()))
        }
        _ => {
            eprintln!("{USAGE}");
            BROKEN
        }
    };
    std::process::exit(number);
}

/// Whoever reads this may have gone away already, and that's fine.
fn say(text: &str) -> i32 {
    let _ = writeln!(std::io::stdout(), "{text}");
    FINE
}

/// The folder for everything that's kept between two calls.
fn kept() -> PathBuf {
    std::env::var_os("HOLDS_CACHE").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("HOME").map_or("/tmp".into(), PathBuf::from).join(".cache/holds"))
}

/// The whole path, without `..`. If a link makes that another file, then where it really is.
fn whole(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or(path.into());
    let mut plain = PathBuf::new();
    for part in path.components() {
        if part == Component::ParentDir { _ = plain.pop() } else { plain.push(part) }
    }
    if plain == path || plain.canonicalize().ok() == path.canonicalize().ok() { plain } else { path.canonicalize().unwrap_or(path) }
}

/// The same file, in a project that's opened where it really is. Otherwise its files could have two names.
fn moved(file: &Path, from: &Path, to: &Path) -> PathBuf {
    file.strip_prefix(from).map_or(file.into(), |rest| if rest.as_os_str().is_empty() { to.into() } else { to.join(rest) })
}

fn worse(old: i32, new: i32) -> i32 {
    if old == BROKEN || new == BROKEN { BROKEN } else if old == WRONG || new == WRONG { WRONG } else { old.max(new) }
}

/// The answers of a look as lines, by their files, and how bad it is.
struct Said {
    lines: Vec<(String, String)>,
    number: i32,
}

/// `early` gets the lines that are known before the others.
fn said(look: &Look, saved: &mut Saved, is_asked: impl Fn(&str) -> bool, early: Option<&mut dyn FnMut(Vec<String>)>) -> Said {
    let mut found = Said { lines: vec![], number: FINE };
    for one in look.troubles.iter().filter(|one| is_asked(&one.file) || !one.is_note && one.line == 0) {
        found.lines.push((one.file.to_string(), trouble_json(one)));
        found.number = worse(found.number, if one.is_note { FINE } else { BROKEN });
    }
    let mut early = early.map(|early| move |all: Vec<Answer>| early(all.iter().flat_map(Answer::lines).collect()));
    let early = early.as_mut().map(|one| one as &mut dyn FnMut(Vec<Answer>));
    for one in answers_with(look, saved, early).iter().filter(|one| is_asked(&one.file)) {
        found.lines.extend(one.lines().into_iter().map(|line| (one.file.clone(), line)));
        found.number = worse(found.number, one.exit_number());
    }
    for one in look.loose.iter().filter(|one| is_asked(&one.file)) {
        found.lines.push((one.file.to_string(), loose_json(one)));
        found.number = worse(found.number, OPEN);
    }
    found
}

/// What somebody asked about in one project.
#[derive(Default)]
struct Asked {
    files: Vec<PathBuf>,
    /// Everything below these
    folders: Vec<PathBuf>,
}

/// The files below a folder that have a `holds:` in them. Not in hidden folders, nor where tools put what they make.
fn commented(folder: &Path, languages: &[Box<dyn Language>], found: &mut Vec<(usize, PathBuf)>) {
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().collect();
    all.sort_by_key(|one| one.file_name());
    for one in all {
        let (path, name) = (one.path(), one.file_name());
        // Links aren't followed: what's behind them has its own place, and they could go round in circles
        let Ok(kind) = one.file_type() else { continue };
        if kind.is_dir() {
            let is_made = name == "node_modules" || path.join("CACHEDIR.TAG").is_file();
            if !is_made && !name.as_encoded_bytes().starts_with(b".") {
                commented(&path, languages, found);
            }
        } else if let Some(at) = languages.iter().position(|one| one.has(&path)).filter(|_| kind.is_file()) {
            if std::fs::read(&path).is_ok_and(|text| may_be_in(&String::from_utf8_lossy(&text))) {
                found.push((at, path));
            }
        }
    }
}

/// `look` is for people: whether they want to see everything, and in colors. `done`: what's known about the first projects, if a process before this
/// one broke down over a later one. For each of them, there are all of its answers, and then a line with how bad it is.
fn check(files: &[PathBuf], look: Option<(bool, bool)>, mut done: Option<&File>) -> i32 {
    let mut shown = look.map(|(is_all, is_colored)| Shown::new(is_all, is_colored));
    let languages = lang::all();
    let mut projects: BTreeMap<(usize, PathBuf), Asked> = BTreeMap::new();
    let mut number = FINE;
    let mut saved = Saved::open(kept());
    // It all goes out at once, in one order
    let mut lines = String::new();
    let mut show = |line: &str| match &mut shown {
        Some(shown) => shown.add(line),
        None => lines += &format!("{line}\n"),
    };
    for file in files {
        let file = whole(file);
        if file.is_dir() {
            let folder = file.canonicalize().unwrap_or(file);
            let real = |root: PathBuf| root.canonicalize().unwrap_or(root);
            // Any name will do: only the folder decides
            let around = languages.iter().enumerate().filter_map(|(at, one)| Some((at, real(one.project_of(&folder.join("_"))?))));
            let mut known: BTreeMap<(usize, PathBuf), Vec<PathBuf>> = around.map(|one| (one, vec![])).collect();
            let mut found = vec![];
            commented(&folder, &languages, &mut found);
            for (at, file) in found {
                let root = languages[at].project_of(&file).map_or(file.clone(), real);
                known.entry((at, root)).or_default().push(file);
            }
            if known.is_empty() {
                eprintln!("{}: there's no project here that anybody here knows", folder.display());
                number = BROKEN;
            }
            for (one, files) in known {
                let asked = projects.entry(one).or_default();
                asked.files.extend(files);
                asked.folders.push(folder.clone());
            }
            continue;
        }
        let Some(at) = languages.iter().position(|one| one.has(&file)) else {
            eprintln!("{}: nobody here knows this language", file.display());
            number = BROKEN;
            continue;
        };
        if !file.is_file() {
            eprintln!("{}: there's no such file", file.display());
            number = BROKEN;
            continue;
        }
        let root = languages[at].project_of(&file).unwrap_or(file.clone());
        let real = root.canonicalize().ok().filter(|one| one.is_dir()).unwrap_or(root.clone());
        projects.entry((at, real.clone())).or_default().files.push(moved(&file, &root, &real));
    }
    let is_one = projects.len() < 2;
    let mut old = String::new();
    let _ = done.as_mut().map(|one| one.rewind().and_then(|()| one.read_to_string(&mut old)));
    // It may have broken down in the middle of writing
    let (mut count, mut known, mut size) = (0, vec![], 0);
    for line in old.split_inclusive('\n') {
        known.push(line.trim_end());
        if let Ok(one) = line.trim_end().parse() {
            known.pop();
            known.drain(..).for_each(&mut show);
            (number, count) = (worse(number, one), count + 1);
            size = line.as_ptr() as usize + line.len() - old.as_ptr() as usize;
        }
    }
    let _ = done.as_mut().map(|one| one.set_len(size as u64).and_then(|()| one.seek(std::io::SeekFrom::Start(size as u64))));
    let many = projects.len();
    for (at, ((language, root), Asked { files, folders })) in projects.into_iter().enumerate().skip(count) {
        let mut clock = Clock::new();
        if !is_one && std::io::stderr().is_terminal() {
            eprint!("\r\x1b[K{} of {many}: {}", at + 1, root.display());
        }
        // Nothing named means the whole project
        let named = if folders.is_empty() || root.is_file() { &files[..] } else { &[] };
        let mut project = open(&*languages[language], &root);
        let look = if alone::before().is_hopeless { hopeless(named) } else { project.look(named, &[]) };
        clock.say("the language part");
        let base = if root.is_dir() { root.clone() } else { root.parent().map(Path::to_path_buf).unwrap_or_default() };
        // Which of the files that somebody asked about is this? A language part may know it under another path
        let real: Vec<Option<PathBuf>> = files.iter().map(|one| one.canonicalize().ok()).collect();
        let known = RefCell::new(BTreeMap::new());
        let asked = |file: &str| {
            let find = || files.iter().position(|one| *one == base.join(file)).or_else(|| base.join(file).canonicalize().ok().and_then(|file| real.iter().position(|one| one.as_ref() == Some(&file))));
            *known.borrow_mut().entry(file.to_string()).or_insert_with(find)
        };
        let is_below = |file: &str| folders.iter().any(|one| *one == root || whole(&base.join(file)).starts_with(one));
        let mut said = said(&look, &mut saved, |file| asked(file).is_some() || is_below(file), None);
        // A file that nobody has read is no file without functions
        let unread = |look: &Look, lines: &[(String, String)]| -> Vec<PathBuf> {
            let seen: Vec<usize> = look.sources.iter().map(|one| &*one.file).chain(lines.iter().map(|one| &*one.0)).filter_map(&asked).collect();
            files.iter().enumerate().filter(|one| !seen.contains(&one.0)).map(|one| one.1.clone()).collect()
        };
        let mut left = unread(&look, &said.lines);
        drop(look);
        // The whole project may be without what only its tests need. That gets read if somebody asks for it by name
        if named.is_empty() && !left.is_empty() && !alone::before().is_hopeless {
            let look = project.look(&left, &[]);
            let is_left = |file: &str| asked(file).is_some_and(|at| left.contains(&files[at]));
            let more = self::said(&look, &mut saved, is_left, None);
            let is_new: Vec<_> = more.lines.into_iter().filter(|one| !said.lines.contains(one)).collect();
            said.lines.extend(is_new);
            said.number = worse(said.number, more.number);
            left = unread(&look, &said.lines).into_iter().filter(|one| left.contains(one)).collect();
        }
        for file in &left {
            let file = file.strip_prefix(&base).unwrap_or(file).display().to_string();
            let trouble = Trouble { file: file.as_str().into(), line: 0, what: "this file wasn't read: it belongs to nothing that gets built here".into(), is_note: false };
            said.lines.push((file, trouble_json(&trouble)));
            said.number = BROKEN;
        }
        // With several projects, a file's name alone doesn't say which one it is
        let named = |line: String| if is_one { line } else { format!(r#"{{"project": {}, {}"#, serde_json::Value::from(base.display().to_string()), &line[1..]) };
        let new: Vec<String> = said.lines.into_iter().map(|one| named(one.1)).collect();
        new.iter().for_each(|one| show(one));
        number = worse(number, said.number);
        if done.as_mut().is_some_and(|one| one.write_all((new.iter().map(|one| format!("{one}\n")).collect::<String>() + &format!("{}\n", said.number)).as_bytes()).is_ok()) {
            alone::is_further();
        }
    }
    if !is_one && std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K");
    }
    let _ = std::io::stdout().write_all(shown.map_or(lines, |mut one| one.text(number)).as_bytes());
    number
}

fn open(language: &dyn Language, root: &Path) -> Box<dyn Project> {
    language.open(root, &kept())
}

/// Instead of what a language part finds out, if this program breaks down over it.
fn hopeless(files: &[PathBuf]) -> Look {
    let trouble = |file: String| Trouble { file: file.into(), line: 0, what: "this program broke down while it read the project, and that's its own fault".into(), is_note: false };
    let files = if files.is_empty() { vec![String::new()] } else { files.iter().map(|one| one.display().to_string()).collect() };
    Look { troubles: files.into_iter().map(trouble).collect(), ..Look::default() }
}

/// A file that nobody else can open, and that's gone when this program ends.
fn nameless(folder: &Path) -> Option<File> {
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join(format!("told-{}", std::process::id()));
    let file = File::options().read(true).write(true).create(true).truncate(true).open(&path).ok()?;
    std::fs::remove_file(path).ok()?;
    Some(file)
}

/// What an answer is about: a function in its file, or the whole line if it's about none. In a JSON text, no `"` stands without a `\` before it.
fn about(line: &str) -> &str {
    line.find(r#", "first": "#).map_or(line.trim_end_matches('}'), |end| &line[..end])
}

/// What has to be said to somebody who knows the old answers: first what's gone, then what's new.
fn news(old: &[String], new: &[String]) -> String {
    let (known, there): (HashSet<&String>, HashSet<&str>) = (old.iter().collect(), new.iter().map(|one| about(one)).collect());
    let gone = old.iter().map(|one| about(one)).filter(|one| !there.contains(one)).map(|one| format!("{one}, \"gone\": true}}\n"));
    gone.chain(new.iter().filter(|one| !known.contains(one)).map(|one| format!("{one}\n"))).collect()
}

/// Says what's new, and remembers it. If it isn't everything yet, nobody knows what's gone. False: nobody listens any more.
fn tell(old: &mut Vec<String>, new: Vec<String>, told: &mut Option<&File>, is_all: bool) -> bool {
    let mut out = std::io::stdout().lock();
    let text = if is_all {
        news(old, &new) + "{\"done\": true}\n"
    } else {
        let there: HashSet<&str> = new.iter().map(|one| about(one)).collect();
        let (known, others): (Vec<String>, Vec<String>) = old.drain(..).partition(|one| there.contains(about(one)));
        *old = others;
        news(&[], &new.iter().filter(|one| !known.contains(one)).cloned().collect::<Vec<_>>())
    };
    if out.write_all(text.as_bytes()).and_then(|()| out.flush()).is_err() {
        return false;
    }
    if is_all { *old = new } else { old.extend(new) }
    let _ = told.as_mut().map(|one| one.set_len(0).and_then(|()| one.rewind()).and_then(|()| one.write_all((old.join("\n") + "\n").as_bytes())));
    true
}

/// All answers, and then those that change whenever somebody has written a file and says its name. `told`: what the other side knows, if the
/// process before this one broke down.
fn serve(project: &Path, mut told: Option<&File>) -> i32 {
    let given = whole(project);
    let root = given.canonicalize().unwrap_or(given.clone());
    let languages = lang::all();
    let mut open: Vec<Box<dyn Project>> = languages.iter().filter(|one| one.is_in(&root)).map(|one| self::open(&**one, &root)).collect();
    if open.is_empty() {
        eprintln!("{}: nobody here knows a language of this project", root.display());
        return BROKEN;
    }
    let mut saved: Vec<Saved> = open.iter().map(|_| Saved::open(kept())).collect();
    let mut old = String::new();
    let _ = told.as_mut().map(|one| one.rewind().and_then(|()| one.read_to_string(&mut old)));
    let mut old: Vec<String> = old.lines().map(String::from).collect();
    let mut changed: Vec<PathBuf> = vec![];
    // One before this broke down when it had nothing to do. Then nobody is waiting for these answers
    let mut is_quiet = alone::before().is_quiet;
    let mut is_hopeless = alone::before().is_hopeless;
    loop {
        let mut new = vec![];
        for (one, saved) in std::iter::zip(&mut open, &mut saved) {
            let mut clock = Clock::new();
            let look = if is_hopeless { hopeless(&[]) } else { one.look(&[], &changed) };
            clock.say("the language part");
            // Whoever waits for these gets what's quick at once
            let mut early = |new: Vec<String>| _ = tell(&mut old, new, &mut told, false);
            let early = (!is_quiet).then_some(&mut early as &mut dyn FnMut(Vec<String>));
            new.extend(said(&look, saved, |_| true, early).lines.into_iter().map(|one| one.1));
        }
        is_hopeless = false; // after a change it may go better
        if !std::mem::take(&mut is_quiet) && !tell(&mut old, new, &mut told, true) {
            return FINE;
        }
        alone::waiting(true);
        let Some(line) = next_line() else { return FINE };
        alone::waiting(false);
        changed = vec![moved(&whole(&given.join(line)), &given, &root)];
    }
}

/// Byte by byte: what's read too early would be lost if this process broke down.
fn next_line() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut line = vec![];
    let mut input = std::mem::ManuallyDrop::new(unsafe { <File as std::os::fd::FromRawFd>::from_raw_fd(0) });
    loop {
        let mut byte = [0];
        match input.read(&mut byte) {
            Ok(1) if byte[0] != b'\n' => line.push(byte[0]),
            Ok(0) if line.is_empty() => return None,
            Err(one) if one.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
            Ok(_) => return Some(std::ffi::OsString::from_vec(line).into()),
        }
    }
}
