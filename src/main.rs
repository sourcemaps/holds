#![allow(dead_code, unused_imports, reason = "some of it is only for languages that are not in this version yet")]
//! `holds check [FILE|FOLDER]...` and `holds serve PROJECT`. `shown::HELP` has the rest.

mod alone;
mod asked;
#[cfg(target_os = "linux")]
mod below;
mod core;
mod kept;
mod lang;
mod llvm;
mod prover;
mod shown;
mod threads;
mod times;

use crate::core::answer::{BROKEN, FINE, trouble_json};
use crate::core::check::Clock;
use crate::core::saved::Saved;
use asked::{Asked, Commented, Limits, One, Place, is_unreadable, plain_root, projects_of, whole, worse};
use kept::Kept;
use lang::{Project, Trouble};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use shown::{Shown, for_people};
use std::io::{IsTerminal, Read, Seek, Write};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: holds check [FILE|FOLDER]...  or  holds serve PROJECT, and `holds --help` says more";

fn main() {
    let (flags, args): (Vec<PathBuf>, Vec<PathBuf>) = std::env::args_os().skip(1).map(PathBuf::from).partition(|one| one.to_str().is_some_and(|one| one.starts_with('-') && one.len() > 1));
    #[cfg(target_os = "linux")]
    if flags.is_empty() && args == [PathBuf::from(below::LAST)] {
        return below::end_all();
    }
    let has = |name: &str| flags.iter().any(|one| one.as_os_str() == name);
    if let Some(strange) = flags.iter().find(|one| !["--all", "--json", "--text", "--help", "-h", "--version", "-V"].iter().any(|known| one.as_os_str() == *known)) {
        complain(&format!("holds: nobody here knows `{}`. {USAGE}", strange.display()));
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
            let here = [PathBuf::from(".")];
            lang::ask_once();
            with_kept(|kept, done| check(if files.is_empty() { &here } else { files }, look, kept, done))
        }
        Some((Some("get-prover"), [])) => prover::fetch(),
        Some((Some("serve"), [project])) => with_kept(|kept, told| serve(project, kept, told)),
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

/// For people who wait at a terminal. Everything that says a name or a path goes through here.
fn complain(text: &str) {
    eprintln!("{}", for_people(text));
}

/// Does the work in a process of its own, with the folder for what's kept and a file for what was said already, see `nameless`.
fn with_kept(work: impl Fn(&Path, Option<&File>) -> i32) -> i32 {
    let kept = match Kept::find() {
        Ok(kept) => kept,
        Err(why) => {
            complain(&why);
            return BROKEN;
        }
    };
    let told = nameless(&kept.folder);
    let number = alone::guarded(|| work(&kept.folder, told.as_ref()));
    kept.end();
    #[cfg(target_os = "linux")]
    below::end_as_told();
    number
}

/// The same file, in a project that's opened where it really is. Otherwise its files could have two names.
fn moved(file: &Path, from: &Path, to: &Path) -> PathBuf {
    file.strip_prefix(from).map_or(file.into(), |rest| if rest.as_os_str().is_empty() { to.into() } else { to.join(rest) })
}

/// `look` is for people: whether they want to see everything, and in colors. `done`: what's known about the first projects, if a process before this
/// one broke down over a later one. For each of them, there are all of its answers, and then a line with how bad it is.
fn check(files: &[PathBuf], look: Option<(bool, bool)>, kept: &Path, mut done: Option<&File>) -> i32 {
    let mut shown = look.map(|(is_all, is_colored)| Shown::new(is_all, is_colored));
    let languages = lang::all();
    let mut projects: BTreeMap<Place, Asked> = BTreeMap::new();
    let mut number = FINE;
    let mut saved = Saved::open(kept.into());
    // It all goes out at once, in one order
    let mut lines = String::new();
    // Two projects can have read the same file, such as a lone `lib.rs` and the `lost.rs` that it names. Nobody needs to hear the same twice
    let mut before = HashSet::new();
    let mut show = |line: &str| match &mut shown {
        _ if !before.insert(line.to_string()) => {}
        Some(shown) => shown.add(line),
        None => lines += &format!("{line}\n"),
    };
    let (mut commented, mut limits, mut only) = (Commented::default(), Limits::default(), None);
    for file in files {
        let file = whole(file);
        if file.is_dir() {
            let folder = file.canonicalize().unwrap_or(file);
            let mut there = Commented::default();
            let known = projects_of(&folder, &languages, &mut there, &[]);
            commented.add(there);
            if known.is_none() {
                complain(&format!("{}: there's no project here that anybody here knows", folder.display()));
                number = BROKEN;
            }
            for (one, new) in known.into_iter().flatten() {
                let asked = projects.entry(one).or_default();
                asked.files.extend(new.files);
                asked.folders.extend(new.folders);
            }
            only = (files.len() == 1).then_some(folder);
            continue;
        }
        let Some(at) = languages.iter().position(|one| one.has(&file)) else {
            complain(&format!("{}: nobody here knows this language", file.display()));
            number = BROKEN;
            continue;
        };
        if let Some(why) = is_unreadable(&file).or_else(|| (!file.is_file()).then_some("there's no such file")) {
            complain(&format!("{}: {why}", file.display()));
            number = BROKEN;
            continue;
        }
        let root = languages[at].project_of(&file).unwrap_or(file.clone());
        let real = root.canonicalize().ok().filter(|one| one.is_dir()).unwrap_or(root.clone());
        projects.entry((at, real.clone())).or_default().files.push(moved(&file, &root, &real));
    }
    let is_one = projects.len() < 2;
    let plain = only.as_ref().map(|one| plain_root(one, projects.keys()));
    let mut old = String::new();
    let _ = done.as_mut().map(|one| one.rewind().and_then(|()| one.read_to_string(&mut old)));
    // It may have broken down in the middle of writing
    let (mut count, mut known, mut size) = (0, vec![], 0);
    for line in old.split_inclusive('\n') {
        known.push(line.trim_end());
        if let Ok(one) = line.trim_end().parse() {
            known.pop();
            if let (Some(text), Some(place)) = (known.pop(), projects.keys().nth(count)) {
                limits.read(place.clone(), text);
            }
            known.drain(..).for_each(&mut show);
            (number, count) = (worse(number, one), count + 1);
            size = line.as_ptr() as usize + line.len() - old.as_ptr() as usize;
        }
    }
    let _ = done.as_mut().map(|one| one.set_len(size as u64).and_then(|()| one.seek(std::io::SeekFrom::Start(size as u64))));
    let (many, mut helpless) = (projects.len(), HashSet::new());
    for (at, (place, asked)) in projects.into_iter().enumerate().skip(count) {
        let (language, root) = (&*languages[place.0], &place.1);
        if !is_one && std::io::stderr().is_terminal() {
            eprint!("\r\x1b[K{} of {many}: {}", at + 1, for_people(&root.display().to_string()));
        }
        // Nothing named means the whole project
        let named = if asked.folders.is_empty() || root.is_file() { asked.files.clone() } else { vec![] };
        let mut project = language.open(root, kept);
        let one = One { project: &mut *project, language, place: &place, saved: &mut saved, named: &named, changed: &[], helpless: &mut helpless, commented: &mut commented, limits: &mut limits };
        let base = one.base();
        let said = one.answers(asked, None);
        saved.round();
        let is_plain = plain.as_ref().map_or(is_one, |one| one.as_ref() == Some(root));
        let new: Vec<String> = said.lines.into_iter().map(|one| if is_plain { one.1 } else { in_project(&base, &one.1) }).collect();
        new.iter().for_each(|one| show(one));
        number = worse(number, said.number);
        let text = new.iter().map(|one| format!("{one}\n")).collect::<String>() + &format!("{}\n{}\n", limits.text(&place), said.number);
        if done.as_mut().is_some_and(|one| one.write_all(text.as_bytes()).is_ok()) {
            alone::is_further();
        }
    }
    for (base, line, new) in limits.rest(&languages, &mut commented) {
        show(&in_project(&base, &line));
        number = worse(number, new);
    }
    if !is_one && std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K");
    }
    let _ = std::io::stdout().write_all(shown.map_or(lines, |mut one| one.text(number)).as_bytes());
    number
}

/// A file that nobody else can open, and that's gone when this program ends.
fn nameless(folder: &Path) -> Option<File> {
    let path = folder.join(format!("told-{}", std::process::id()));
    // From one with the same number that got killed in between
    let _ = std::fs::remove_file(&path);
    let file = File::options().read(true).write(true).create_new(true).open(&path).ok()?;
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
    // The same line out of two projects gets said once, as in `check`, and taken back once
    let mut before = HashSet::new();
    let new: Vec<String> = new.into_iter().filter(|one| before.insert(one.clone())).collect();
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
    let text: String = old.iter().map(|one| format!("{one}\n")).collect();
    let _ = told.as_mut().map(|one| one.set_len(0).and_then(|()| one.rewind()).and_then(|()| one.write_all(text.as_bytes())));
    true
}

/// With each round, `serve` looks at so many other projects below the one that it's here for. It would take too long with all of them, but then it says so.
const MOST_OTHERS: usize = 20;
/// So many of these stay open. Each may have a compiler of its own running.
const MOST_OPEN: usize = 4;

/// What `check` says of this folder, and then whatever changes in that whenever somebody has written a file and says its name. `told`: what the other side
/// knows, if the process before this one broke down.
fn serve(project: &Path, kept: &Path, mut told: Option<&File>) -> i32 {
    #[cfg(target_os = "linux")]
    below::is_for_reader();
    let given = whole(project);
    let root = given.canonicalize().unwrap_or(given.clone());
    let languages = lang::all();
    let mut open: BTreeMap<Place, Box<dyn Project>> = BTreeMap::new();
    let (mut commented, mut saved) = (Commented::default(), Saved::open(kept.into()));
    let mut old = String::new();
    let _ = told.as_mut().map(|one| one.rewind().and_then(|()| one.read_to_string(&mut old)));
    // Only what's whole: that process may have ended in the middle of a line, and nobody has ever got half of an answer
    let mut old: Vec<String> = old.lines().filter(|one| serde_json::from_str::<serde_json::Value>(one).is_ok_and(|one| one.is_object())).map(String::from).collect();
    // Only at the beginning. Later on, somebody may be about to put another folder there
    if old.is_empty() && !given.is_dir() {
        let why = if given.exists() { "this is a file, and `holds serve` takes the folder of a project. `holds check` takes files as well" } else { "there's no such folder" };
        complain(&format!("{}: {why}", given.display()));
        return BROKEN;
    }
    let mut changed: Vec<PathBuf> = vec![];
    // One before this broke down when it had nothing to do. Then nobody is waiting for these answers
    let mut is_quiet = alone::before().is_quiet;
    loop {
        if changed.iter().any(|one| !one.is_file() || !commented.has_seen(one)) {
            languages.iter().for_each(|one| one.forget());
        }
        let (mut new, mut helpless): (Vec<String>, _) = (vec![], HashSet::new());
        let mut clock = Clock::new();
        // A language may come and go as well
        let all = projects_of(&root, &languages, &mut commented, &changed);
        clock.say("which files have a line");
        if all.is_none() && old.is_empty() && changed.is_empty() {
            complain(&format!("{}: nobody here knows a language of this project", root.display()));
            return BROKEN;
        }
        let all = all.unwrap_or_default();
        open.retain(|one, _| all.contains_key(one));
        let plain = plain_root(&root, all.keys());
        let mut limits = Limits::default();
        // Those that the folder belongs to come first, and they stay open: somebody works on them
        let (own, mut others): (Vec<_>, Vec<_>) = all.into_iter().partition(|one| root.starts_with(&one.0.1));
        let many_own = own.len();
        let rest = others.split_off(others.len().min(MOST_OTHERS));
        for (at, (place, asked)) in own.into_iter().chain(others).enumerate() {
            let is_own = at < many_own;
            if at == many_own && !is_quiet {
                tell(&mut old, new.clone(), &mut told, false);
            }
            let mut project = open.remove(&place).unwrap_or_else(|| languages[place.0].open(&place.1, kept));
            let named = if place.1.is_file() { asked.files.clone() } else { vec![] };
            let language = &*languages[place.0];
            let one = One { project: &mut *project, language, place: &place, saved: &mut saved, named: &named, changed: &changed, helpless: &mut helpless, commented: &mut commented, limits: &mut limits };
            let base = one.base();
            let shown = |line: String| if plain.as_ref() == Some(&place.1) { from_folder(&base, &root, line) } else { in_project(&base, &line) };
            // Whoever waits for these gets what's quick at once
            let mut early = |new: Vec<String>| _ = tell(&mut old, new.into_iter().map(shown).collect(), &mut told, false);
            let said = one.answers(asked, (is_own && !is_quiet).then_some(&mut early as &mut dyn FnMut(Vec<String>)));
            new.extend(said.lines.into_iter().map(|one| shown(one.1)));
            if (is_own || at - many_own < MOST_OPEN) && !said.is_hopeless {
                open.insert(place, project);
            }
        }
        for ((_, place), asked) in rest {
            let base = if place.is_dir() { &*place } else { place.parent().unwrap_or(&place) };
            for file in asked.files {
                let what = format!("this file wasn't read: it belongs to another project, and there are more than {MOST_OTHERS} of those in here. `holds check` reads them all");
                let file = file.strip_prefix(base).unwrap_or(&file).display().to_string();
                new.push(in_project(base, &trouble_json(&Trouble { file: file.into(), line: 0, what, is_note: false })));
            }
        }
        new.extend(limits.rest(&languages, &mut commented).into_iter().map(|one| in_project(&one.0, &one.1)));
        saved.round();
        if !std::mem::take(&mut is_quiet) && !tell(&mut old, new, &mut told, true) {
            return FINE;
        }
        alone::waiting(true);
        let Some(line) = next_line() else { return FINE };
        alone::waiting(false);
        changed = vec![moved(&whole(&given.join(line)), &given, &root)];
    }
}

/// With several projects, a file's name alone doesn't say which one it is.
fn in_project(base: &Path, line: &str) -> String {
    format!(r#"{{"project": {}, {}"#, serde_json::Value::from(base.display().to_string()), &line[1..])
}

/// Whoever serves one package of several puts its folder in front of each name, so a file in there is named from there on. One beside it says where its name begins.
fn from_folder(base: &Path, folder: &Path, line: String) -> String {
    let Some(inside) = folder.strip_prefix(base).ok().filter(|one| !one.as_os_str().is_empty()) else { return line };
    let inside = serde_json::Value::from(format!("{}/", inside.display())).to_string();
    line.strip_prefix(r#"{"file": "#).and_then(|one| one.strip_prefix(inside.trim_end_matches('"'))).map_or_else(|| in_project(base, &line), |one| format!(r#"{{"file": "{one}"#))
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
