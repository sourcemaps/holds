//! What the list for exactly this .NET says (`lang/lists.rs`), beside what `library.rs` has found in the code of its functions: which kinds these needs have, those that nobody had seen, and what a function needs where
//! nobody here could follow it to the end.
//!
//! **It takes nothing away.** What the code of .NET shows here, with the types of this very call, counts as before, and the list comes on top. Only where the search has given up in .NET's own code, the list's answer
//! takes its place, and only if nothing of the project or of a package can be in what the function gets. What the list says about whose code runs (`handed`) is for that alone: elsewhere, `library.rs` knows the types.

use super::here::Here;
use super::inputs::Given;
use super::library::{self, Library};
use super::meta::ASSEMBLY;
use super::world::{Key, Method, TYPED_REFERENCE, Ty, Whose, World, args_of};
use crate::core::form::{Is, Text, Unit};
use crate::core::words::Needs;
use crate::lang::lists::{self, Line, List};
use crate::lang::{Does, Outside};
use rustc_hash::FxHashMap;

/// Names stand in the list as a number in so many signs, `short` in `tests/lists/make.py`.
const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// `FSharp.Core` has a version of its own, and there are several builds of each one. This is the number (`Image::id`) of the one that was gone through for these lists: 10.1.405, the build for .NET 10.
const FSHARP_CORE: [u8; 16] = [0x8d, 0xb5, 0x1e, 0xe4, 0xa6, 0xe5, 0xb4, 0xb4, 0xdc, 0x2c, 0x4f, 0x4b, 0xa6, 0x37, 0xef, 0xa4];

/// The list, and whether it knows the `FSharp.Core` that runs here.
#[derive(Clone, Copy)]
pub struct Found {
    list: &'static List,
    has_fsharp: bool,
}

/// The list for the .NET whose files were read. Its version stands in the library itself (`10.0.16-servicing.26569.110+70751fcf..`), and not only in the name of a folder. `None`: there's no list for it, and then everything is as if there were none.
pub fn find(world: &mut World) -> Option<Found> {
    let core = world.all.first().cloned().filter(|_| world.is_dotnets(0))?;
    // Linux on x64, as it stands in the file. Elsewhere, .NET has other code in there
    if core.image.machine() != 0x8664 ^ 0x7B79 {
        return None;
    }
    let version = world.attribute(0, ASSEMBLY << 24 | 1, "System.Reflection.AssemblyInformationalVersionAttribute")?;
    let list = lists::of(["F#", "Microsoft.NETCore.App, FSharp.Core", finished(version.get(3..)?)?])?;
    #[cfg(test)]
    let Some(list) = tests::INSTEAD.get().unwrap_or(Some(list)) else { return None };
    let has_fsharp = world.all.iter().any(|one| one.name == "FSharp.Core" && one.image.id() == Some(&FSHARP_CORE));
    Some(Found { list, has_fsharp })
}

/// `10.0.16` of `10.0.16-servicing.26569.110+70751fcf..`. What came before it was finished (`10.0.0-rc.1`) is another one.
fn finished(text: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(text.split(|one| !one.is_ascii_graphic()).next()?).ok()?;
    let (version, rest) = text.split_at(text.find(['-', '+']).unwrap_or(text.len()));
    (rest.is_empty() || ["+", "-rtm.", "-servicing."].iter().any(|one| rest.starts_with(one))).then_some(version)
}

/// Adds to `all` what the list says about the functions of .NET that this unit names, and keeps it in `Library::listed`.
pub fn settle(library: &mut Library, unit: &Unit, all: &mut FxHashMap<Text, Outside>) {
    let Some(found) = library.shapes.world.list else { return };
    let mut more = vec![];
    for symbol in unit.symbols.iter().filter(|one| !matches!(one.is, Is::Global(_))) {
        let Some(line) = found.line(library, &symbol.name) else { continue };
        // Bodies that get fetched later look for their names in here as well
        if line.has_rules && without_inputs(&symbol.name).len() == symbol.name.len() && let Some(known) = all.get(&symbol.name) {
            more.push((format!("{}{SAID_ABOVE}", symbol.name).into(), known.clone()));
        }
        let needs = match all.get_mut(&symbol.name) {
            // What a crash needs on its way counts for nobody
            Some(known) if known.does == Does::Crashes => continue,
            Some(known) => {
                // The search has given up here. So the list may say that there's nothing else, but it's no proof that a promise is broken: if it knows a word that nobody has seen, it stays open
                if let Some(whole) = line.outside.filter(|one| known.needs.has(one.needs)) {
                    *known = whole;
                } else if without_inputs(&symbol.name).ends_with(library::BESIDE) {
                    known.open = line.why;
                } else if let Some(why) = line.why.as_deref().filter(|_| known.open.is_none()) {
                    let does = if matches!(known.does, Does::Answers | Does::Nothing) { Does::Anything } else { known.does.clone() };
                    *known = Outside { needs: known.needs, does, does_no_more: known.does_no_more, ..Outside::open(why) };
                }
                // Beside something open, only that counts which the code has shown, and the list says which kind it is. What it may need as well, such as the time zone for a date that `JsonSerializer` could
                // find in there, would make it `broken` without anybody knowing that
                let needs = if known.open.is_some() { line.needs.within(known.needs) } else { line.needs };
                known.needs = known.needs.and_listed(needs);
                needs
            }
            // It has a body here
            None if matches!(symbol.is, Is::Function(_)) => line.needs,
            // Nobody here can say what it does, so it's open
            None => continue,
        };
        if needs != Needs::NOTHING {
            library.listed.insert(symbol.name.clone(), needs);
        }
    }
    for (name, known) in more {
        all.entry(name).or_insert(known);
    }
}

/// Behind the name of a function: what's known about what it gets in this call (`Given::shown`), if that decides what it needs.
pub const BY_INPUT: &str = " that gets ";
/// The list adds nothing here: whoever gets there from the project has called another function of .NET, and that one's line has all of it.
pub const SAID_ABOVE: &str = " that gets what somebody has handed on";

/// The name without its inputs. It's the same function, and runs the same code.
pub fn without_inputs(name: &str) -> &str {
    name.split(BY_INPUT).next().unwrap_or(name)
}

/// Why nobody knows what this call needs.
fn why_open(world: &mut World, called: &Method, why: &str) -> Text {
    let (class, row) = (world.class_of(&called.of).map(|one| one.short().to_string()).unwrap_or_default(), world.row(called.key));
    format!("calls `{class}.{}`, and {why}", row.name).into()
}

const WHY: &str = "calls something that loads code or looks it up by a name, and nobody can say which";

/// What the list says about a call in a package.
#[derive(Default)]
pub struct Asked {
    pub needs: Needs,
    /// Why nobody can say all that it does.
    pub open: Option<Text>,
    /// Its inputs decide. Whether it matters that nobody knows one of them is only clear at the end, when everything else that it needs is known.
    pub by_inputs: Option<(Method, Line, Given)>,
}

impl Asked {
    /// What such a call needs for somebody who needs this anyway, and why that may be more.
    pub fn at_the_end(world: &mut World, (method, line, given): (Method, Line, Given), today: Needs) -> (Needs, Option<Text>) {
        let (needs, why) = given.needs(&line, today);
        (needs, why.map(|one| why_open(world, &method, &one)))
    }
}

/// What the list says about one name in a unit.
struct Said {
    needs: Needs,
    /// Why nobody can say all that it does.
    why: Option<Text>,
    /// The list's answer takes the place of today's.
    outside: Option<Outside>,
    /// Its inputs decide.
    has_rules: bool,
}

/// What somebody has already found out about this very call: these words don't matter there, and the list doesn't know that. Everything else that it says still counts.
fn settled(end: &str) -> Needs {
    let word = match end {
        library::EXACT | library::NO_TZ | library::AS_USUAL => "clock",
        library::ENDED => "waits",
        library::IN_MEMORY => "open",
        _ => return Needs::NOTHING,
    };
    Needs::word(word).unwrap_or_default()
}

impl Found {
    fn line(&self, library: &mut Library, name: &Text) -> Option<Said> {
        let front = without_inputs(name);
        let (mut plain, mut done, mut is_own) = (front, Needs::NOTHING, false);
        for end in [library::BELOW, library::NO_TZ, library::AS_USUAL, library::EXACT, library::IN_MEMORY, library::ENDED, library::PLAIN, library::NONE_TO_CALL, library::BESIDE] {
            if let Some(front) = plain.strip_suffix(end) {
                (plain, done, is_own) = (front, done | settled(end), is_own || end == library::PLAIN);
            }
        }
        let method = library.shapes.world.method(plain)?;
        // .NET asks for its own work, and the same comes out everywhere
        if is_own && front.len() == name.len() && library::is_own_work(&mut library.shapes.world, &method) {
            return None;
        }
        let (line, calls_nobody) = self.says(&mut library.shapes.world, &method)?;
        let world = &mut library.shapes.world;
        let given = match name.find(BY_INPUT).map(|at| &name[at..]) {
            Some(SAID_ABOVE) => return Some(Said { needs: Needs::NOTHING, why: None, outside: None, has_rules: true }),
            Some(one) => Some(world.given.get(&one[BY_INPUT.len()..]).cloned().unwrap_or(Given::to(world, None, &method, &line)?)),
            // Without a word about the inputs, somebody hands the function itself around, and nobody knows what it gets
            None => Given::to(world, None, &method, &line),
        };
        if let Some(given) = given {
            // If it needs that anyway, nobody has to know more
            let today = library.about(&front.strip_suffix(library::BESIDE).unwrap_or(front).into()).map_or(Needs::NOTHING, |one| one.needs) | done;
            let (needs, why) = given.needs(&line, today);
            return Some(Said { needs: needs.without(done), why: why.map(|one| why_open(&mut library.shapes.world, &method, &one)), outside: None, has_rules: line.is_by_argument() });
        }
        // Nothing of what it gets has code that somebody else has written, so nobody has to ask what becomes of it
        let is_whole = plain.len() == name.len() && library.not_followed.contains(name) && line.open.is_none() && calls_nobody && is_all_dotnets(library, &method);
        Some(Said { needs: line.needs.without(done), why: line.open.as_ref().map(|_| WHY.into()), outside: is_whole.then(|| Outside { code_is_open: false, ..line.outside() }), has_rules: false })
    }

    /// Its line, and whether that says that the function calls nobody of whom it's handed something. Behind the name, a `!` stands for that. Without it, no input behind the line only means that the list doesn't say.
    fn says(&self, world: &mut World, method: &Method) -> Option<(Line, bool)> {
        let (name, today) = (self.name(world, method.key)?, library::words_by_hand(world, method));
        match self.list.says(&name, today) {
            Some(line) => Some((line, false)),
            None => self.list.says(&format!("{name}!"), today).map(|line| (line.clone(), line.handed.is_empty())),
        }
    }

    /// Does what it needs depend on what it's handed?
    pub fn asks_inputs(&self, world: &mut World, called: &Method) -> bool {
        library::only_with_of(world, called).is_some() || self.has_rules(world, called)
    }

    pub fn has_rules(&self, world: &mut World, called: &Method) -> bool {
        self.says(world, called).is_some_and(|one| one.0.is_by_argument())
    }

    /// What's known about the inputs of this very call, and whether it may need anything then. `None`: they have no say in that.
    pub fn given(&self, world: &mut World, here: Option<(&Here, usize)>, called: &Method) -> Option<(Given, bool)> {
        let (line, _) = self.says(world, called)?;
        let given = Given::to(world, here, called, &line)?;
        let is_quiet = given.needs(&line, Needs::NOTHING) == (Needs::NOTHING, None);
        Some((given, !is_quiet))
    }

    /// The same for somebody who has written a package and calls this function.
    pub fn for_a_package(&self, world: &mut World, here: Option<(&Here, usize)>, method: &Method) -> Asked {
        let Some((line, _)) = self.says(world, method) else { return Asked::default() };
        let open = line.open.as_ref().map(|_| WHY.into());
        match Given::to(world, here, method, &line) {
            Some(given) => Asked { needs: given.needs(&line, Needs::NOTHING).0, open, by_inputs: Some((method.clone(), line, given)) },
            None => Asked { needs: line.needs, open, by_inputs: None },
        }
    }

    /// What this function is called in the list. None if it isn't one of those that were gone through.
    pub fn name(&self, world: &mut World, key: Key) -> Option<String> {
        let file = world.all[key.0 as usize].name.clone();
        if !(world.is_dotnets(key.0) || self.has_fsharp && file == "FSharp.Core") {
            return None;
        }
        let row = world.row(key);
        let class = world.class((key.0, row.class));
        let shown = |one: &Ty| if matches!(one, Ty::Lost(name) if **name == *TYPED_REFERENCE) { TYPED_REFERENCE.into() } else { world.shown(one) };
        let takes = row.sig.takes.iter().map(shown).collect::<Vec<_>>().join(",");
        Some(short(&format!("{file}!{}::{}`{}({takes}){}", class.name, row.name, row.sig.generic, shown(&row.sig.gives))))
    }
}

/// Is there nothing in what it gets, and in the types that it works with, that the project or a package has written or could have? And has nobody put anything into .NET's own places?
fn is_all_dotnets(library: &mut Library, method: &Method) -> bool {
    fn is_so(library: &mut Library, ty: &Ty) -> bool {
        match ty {
            Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) => is_so(library, one),
            Ty::Named(..) => library.shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System) && !library.shapes.has_ways(ty) && args_of(ty).iter().all(|one| is_so(library, one)),
            Ty::Plain(_) => !library.shapes.has_ways(ty),
            _ => false,
        }
    }
    let sig = library.shapes.world.signature(method);
    let this = sig.has_this.then(|| method.of.clone());
    library.shapes.world.hooks.is_empty() && sig.takes.iter().chain(&this).chain(args_of(&method.of)).chain(&*method.args).all(|one| is_so(library, one))
}

fn short(name: &str) -> String {
    let number = name.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |all, one| (all ^ one as u64).wrapping_mul(0x100_0000_01B3));
    (0..11).map(|at| SIGNS[(number >> (6 * at) & 63) as usize] as char).collect()
}

#[cfg(test)]
mod tests {
    use super::super::meta::METHOD;
    use super::super::project::Sdk;
    use super::super::Dotnet;
    use super::super::tests::{check_single_fs, csharp, fsproj, kept, test_kept};
    use super::*;
    use crate::core::answer::Answer;
    use crate::lang::Language;
    use rustc_hash::FxHashSet;
    use std::io::Write;

    #[test]
    fn a_name_has_the_same_number_on_both_sides() {
        // By `short` in `tests/lists/make.py`
        assert_eq!(short("System.Linq!System.Linq.Enumerable::ToList`1(System.Collections.Generic.IEnumerable`1<!!0>)System.Collections.Generic.List`1<!!0>"), "ALmSAfFdNYM");
    }

    thread_local! {
        /// For this test alone: no list, or another one in place of the right one.
        pub static INSTEAD: std::cell::Cell<Option<Option<&'static List>>> = const { std::cell::Cell::new(None) };
    }

    /// Elsewhere, there's nothing to see.
    fn has_list() -> bool {
        let here = Sdk::find().ok().and_then(|sdk| find(&mut World::new(sdk.runtime, vec![], vec![], Default::default()).ok()?));
        if here.is_none() {
            eprintln!("F#'s lists: SKIPPED, there's none for the .NET on this machine");
        }
        here.is_some()
    }

    /// The text of the list that counts here.
    fn text() -> &'static str {
        let sdk = Sdk::find().unwrap();
        let version = sdk.runtime.file_name().unwrap().to_string_lossy().into_owned();
        [include_str!("lists/dotnet-10.0.0.txt"), include_str!("lists/dotnet-10.0.16.txt")].into_iter().find(|one| one.lines().nth(1).unwrap().ends_with(&format!("\t{version}"))).unwrap()
    }

    /// The same with another line for this function.
    fn with_line(text: &str, function: &str, line: &str) -> String {
        let name = short(function);
        let found = text.lines().filter(|one| one.split('\t').next().unwrap().trim_end_matches('!') == name).count();
        assert_eq!(found, 1, "{function}");
        text.lines().map(|one| if one.split('\t').next().unwrap().trim_end_matches('!') == name { format!("{name}{line}\n") } else { format!("{one}\n") }).collect()
    }

    /// Asks with this list in place of the right one. None: as if there were no list for this version.
    fn with<T>(text: Option<String>, ask: impl FnOnce() -> T) -> T {
        INSTEAD.set(Some(text.map(|one| &*Box::leak(Box::new(List::read(Box::leak(one.into_boxed_str())).unwrap())))));
        let found = ask();
        INSTEAD.set(None);
        found
    }

    fn shown(one: &Answer) -> String {
        format!("{} | {}{}{}", one.needs.words().collect::<Vec<_>>().join(" "), one.needs.kinds().join(" "), if one.open.is_some() { " | open" } else { "" }, one.promise().map(|one| format!(" | {one}")).unwrap_or_default())
    }

    /// What it says about each of these functions, by their last lines.
    fn ask(tag: &str, all: &[&str]) -> Vec<String> {
        let mut last = HEAD.lines().count() as u32;
        let (look, answers) = check_single_fs(tag, &all.iter().fold(HEAD.to_string(), |code, one| code + one + "\n"));
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        all.iter().map(|code| {
            last += code.lines().count() as u32;
            answers.iter().filter(|one| one.last == last).map(shown).collect::<Vec<_>>().join("; ")
        }).collect()
    }

    const HEAD: &str = "module A\nopen System\nopen System.IO\nopen System.Threading\nopen System.Collections.Generic\n";

    fn are(tag: &str, all: &[(&str, &str)]) {
        let said = ask(tag, &all.iter().map(|one| one.0).collect::<Vec<_>>());
        let wrong: Vec<String> = std::iter::zip(all, said).filter(|one| one.0.1 != one.1).map(|((code, right), said)| format!("{code}\n    {said}\n    and not {right}")).collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    /// .NET with all of its libraries, and the list for it. `fsharp`: the `FSharp.Core` that a project gets.
    fn all_of_dotnet() -> (World, Found) {
        let sdk = Sdk::find().unwrap();
        let (core, why) = super::super::project::Core::Packed(vec!["net10.0".into()]).find(&sdk, &std::path::absolute(".cache/test-kept").unwrap(), &mut None);
        assert!(why.is_none(), "{why:?}");
        let mut read = FxHashMap::default();
        if let Some(what) = core.what {
            read.insert(core.path.clone(), std::sync::Arc::new(super::super::world::Assembly::new(super::super::meta::Image::read(what.to_vec()).unwrap(), Whose::System)));
        }
        let mut world = World::new(sdk.runtime.clone(), vec![(core.path, Whose::System)], vec![], read).unwrap();
        let names = super::super::project::dlls(&sdk.runtime).iter().map(|one| one.file_stem().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        names.iter().map(|one| &**one).chain(["FSharp.Core"]).for_each(|one| _ = world.find(one, "?"));
        let found = find(&mut world).unwrap();
        (world, found)
    }

    /// Each function that stands in the list, by the name that it gets here. `bool`: the one with a `!` behind it.
    fn all_listed(world: &mut World, found: &Found) -> Vec<(Key, String)> {
        let names: FxHashSet<&str> = found.list.names().map(|one| one.trim_end_matches('!')).collect();
        let keys: Vec<Key> = (0..world.all.len() as u32).flat_map(|file| (1..=world.all[file as usize].image.rows(METHOD)).map(move |row| (file, row))).collect::<Vec<_>>();
        keys.into_iter().filter_map(|key| Some((key, found.name(world, key).filter(|one| names.contains(&**one))?))).collect()
    }

    /// Each line of the list is about exactly one function of this .NET. So a name that's written another way here than there can't go unnoticed.
    #[test]
    fn each_line_has_its_function() {
        if !has_list() {
            return;
        }
        let (mut world, found) = all_of_dotnet();
        assert!(found.has_fsharp, "it's another FSharp.Core");
        let all = all_listed(&mut world, &found);
        let different: FxHashSet<&String> = all.iter().map(|one| &one.1).collect();
        assert_eq!((all.len(), different.len()), (found.list.names().count(), found.list.names().count()));
    }

    /// Whose code the library runs is seen by the types, and the list takes nothing away from that.
    #[test]
    fn whatever_the_library_calls_still_counts() {
        if !has_list() {
            return;
        }
        let text = include_str!("tests/listed.fs");
        let (look, all) = check_single_fs("listed-calls", text);
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let lines: Vec<&str> = text.lines().collect();
        let mut asked = 0;
        for (at, line) in lines.iter().enumerate().filter(|one| ["// LOUD", "// QUIET"].contains(one.1)) {
            let one = all.iter().find(|one| one.first as usize == at + 3).unwrap();
            assert_eq!(one.promise() == Some("kept"), *line == "// QUIET", "{}: {}", one.function, shown(one));
            asked += 1;
        }
        assert!(asked >= 30, "{asked}");
    }

    /// What somebody has put into .NET's own places counts for needs that only the list knows, too.
    #[test]
    fn another_console_counts_for_the_list_as_well() {
        if !has_list() {
            return;
        }
        let writer = "type Writer() =\n    inherit TextWriter()\n    override _.Encoding = Text.Encoding.UTF8\n    override _.Write(_: char) = File.WriteAllText(\"a\", \"b\")\nlet setup () = Console.SetOut(new Writer())";
        // `ReadKey` shows the key, and only the list says so
        let said = ask("listed-hooks", &[writer, "// holds: uses keyboard, prints\nlet a () = Console.ReadKey()", "// holds: uses files\nlet b (p: string) = File.ReadAllText p"]);
        assert!(said[1].ends_with("| open | open") && said[2] == "files | files(read) | kept", "{said:#?}");
        let said = ask("listed-no-hooks", &["// holds: uses keyboard, prints\nlet a () = Console.ReadKey()"]);
        assert_eq!(said, ["keyboard prints | keyboard prints(out) | kept"]);
    }

    /// One input says whether it does that. If nobody knows it, nobody knows the answer either, and that's said.
    #[test]
    fn the_input_that_decides() {
        if !has_list() {
            return;
        }
        are("listed-input", &[
            ("// holds: uses keyboard\nlet a1 () = Console.ReadKey true", "keyboard | keyboard | kept"),
            ("// holds: uses keyboard\nlet a2 () = Console.ReadKey false", "keyboard prints | keyboard prints(out) | broken"),
            ("// holds: uses keyboard\nlet a3 (quiet: bool) = Console.ReadKey quiet", "keyboard | keyboard | open | open"),
            ("// holds: uses files, clock\nlet b1 (p: string) = File.SetLastWriteTimeUtc(p, DateTime.UtcNow.AddDays 1.0)", "clock files | clock(time) files(look) files(write) | open | open"),
            ("// holds: uses files\nlet b2 (p: string) (q: string) = (let t = File.GetLastWriteTimeUtc q in File.SetLastWriteTimeUtc(p, t))", "files | files(look) files(write) | kept"),
            ("// holds: uses files\nlet b3 (p: string) (t: DateTime) = File.SetLastWriteTimeUtc(p, t)", "files | files(look) files(write) | open | open"),
            // Only a date shows the zone, and only by some forms
            ("// holds: uses nothing\nlet d1 (d: DateTime) = String.Format(\"{0:yyyy zzz}\", d)", "clock | clock(zone) | broken"),
            ("// holds: uses nothing\nlet d2 (d: DateTime) = String.Format(\"{0:yyyy}\", d)", " |  | kept"),
            ("// holds: uses nothing\nlet d3 (form: string) (n: int) = String.Format(form, n)", " |  | kept"),
            ("// holds: uses nothing\nlet g1 (form: string) = PrintfFormat<string -> string, unit, string, string, string>(form)", " |  | kept"),
            ("// holds: uses nothing\nlet g2 (d: DateTime) = $\"{d:``yyyy K``}\"", "clock | clock(zone) | broken"),
            ("// holds: uses nothing\nlet g3 () = Func<string, string>(Path.GetFullPath)", "folder | folder(read) | open"),
            // Whatever writer that is, and if it's one that the project has made
            ("// holds: uses prints\nlet d9 (n: int) = Console.Out.WriteLine(\"{0}\", n)", "prints | prints(out) | kept"),
            ("// holds: uses nothing\nlet e1 (d: DateTime) = (use one = new IO.StringWriter() in one.WriteLine(\"{0:yyyy}\", d); one.ToString())", "clock | clock(zone) | open"),
            ("// holds: uses nothing\nlet e2 (d: DateTime) = (use one = new IO.StringWriter() in one.WriteLine(\"{0:o}\", d); one.ToString())", "clock | clock(zone) | broken"),
            // Whoever allows all that it could need is open for now (row 222 in `the list of known faults`, for all languages)
            ("// holds: uses keyboard, prints\nlet a4 (quiet: bool) = Console.ReadKey quiet", "keyboard | keyboard | open | open"),
            ("// holds: uses clock\nlet h1 (d: DateTime) (form: string) = String.Format(form, d)", "clock | clock(zone) | open | open"),
            ("// holds: uses clock, prints\nlet h2 (d: DateTime) (form: string) = Console.WriteLine(form, d)", "clock prints | clock(zone) prints(out) | open | open"),
            // One of two forms, and nobody knows which. And none at all is one that somebody knows
            ("// holds: uses nothing\nlet f1 (d: DateTime) (b: bool) = String.Format((if b then \"{0:yyyy}\" else \"{0:o}\"), d)", "clock | clock(zone) | open | open"),
            ("// holds: uses nothing\nlet f2 (d: DateTime) = Xml.XmlConvert.ToString(d, (null: string))", "clock |  | broken"),
            ("// holds: uses nothing\nlet f3 (d: DateTime) (form: string) = Xml.XmlConvert.ToString(d, form)", "clock | clock(zone) | broken"),
            // Nobody knows what it gets there
            ("// holds: uses nothing\nlet e3 (all: string list) = all |> List.map (fun (one: string) -> IO.Path.GetFullPath one)", "folder | folder(read) | open"),
            // In there, F#'s own code hands the text on, and nobody knows it there
            ("// holds: uses nothing\nlet d4 (n: int) = sprintf \"%d\" n", " |  | kept"),
            ("// holds: uses nothing\nlet d5 (d: DateTime) (form: string) = String.Format(form, d)", "clock | clock(zone) | open | open"),
            ("// holds: uses files\nlet d6 (p: string) = File.Open(p, FileMode.Open, FileAccess.Read)", "files | files(read) | kept"),
            ("// holds: uses files\nlet d7 (p: string) (how: FileMode) = File.Open(p, how)", "files | files(read) files(write) | kept"),
            // It needs `folder` anyway, so nobody has to know more
            ("// holds: uses folder\nlet d8 (p: string) = Path.GetFullPath p", "folder | folder(read) | kept"),
            // A crash, and what it says on its way, isn't what the function does
            ("// holds: uses nothing\nlet b4 () = Diagnostics.Debug.Fail \"a\"", " |  | kept"),
            // F# asks how many processors there are, for its own work
            ("// holds: uses threads\nlet b5 (all: int[]) = Array.Parallel.map (fun one -> one + 1) all", "threads | threads(start) | kept"),
            ("// holds: uses computer\nlet c1 () = GC.GetTotalMemory false", "computer | process(look) | kept"),
            ("// holds: uses computer\nlet c2 () = GC.GetTotalMemory true", "computer waits | process(look) waits(others) | broken"),
        ]);
        // Whoever changes how a culture writes its dates changes that for all others in the program (`hooks.rs`), so these are on their own
        are("listed-culture", &[
            // This one has a body that's copied, and nothing else in there knows of the clock
            ("// holds: uses nothing\nlet h3 (o: Globalization.DateTimeFormatInfo) (form: string) = o.LongTimePattern <- form", " |  | open | open"),
            ("// holds: uses nothing\nlet h5 (o: Globalization.DateTimeFormatInfo) = o.LongTimePattern <- \"HH:mm zzz\"", "clock | clock(zone) | broken"),
        ]);
    }

    /// The search has given up in .NET's own code, and the list has been through there. That only helps where nothing of the project can be in it, and nothing was left out of its line.
    #[test]
    fn where_only_the_list_got_to_the_end() {
        if !has_list() {
            return;
        }
        are("listed-alone", &[
            ("// holds: uses files\nlet a () = DriveInfo(\"/\").TotalSize", "files | files(look) | kept"),
            ("// holds: uses nothing\nlet b () = DriveInfo(\"/\").TotalSize", "files | files(look) | broken"),
            // The list says `programs`, since a mutex with a name reaches them. Nobody has seen that here, so it's no reason to call it broken
            ("// holds: uses nothing\nlet i () = new Mutex()", " |  | open | open"),
            // Somebody's own class can be behind these
            ("// holds: uses nothing\nlet c (one: Security.Cryptography.HashAlgorithm) = one.HashSize", " |  | open | open"),
            // Which order comes out of it was left out of the line, so it doesn't speak for the function
            ("// holds: uses nothing\nlet d (all: Collections.Specialized.OrderedDictionary) = all.AsReadOnly().Count", " |  | open | open"),
            ("// holds: uses nothing\nlet h () = Text.Json.Nodes.JsonNode.op_Implicit true", " |  | open | open"),
            // It may need `clock`, if somebody has a local time in there. That's no reason to call it wrong
            ("// holds: uses nothing\nlet e () = Text.Json.JsonSerializer.Serialize 3", " |  | open | open"),
        ]);
        let hook = "type Mine() =\n    inherit Globalization.CultureInfo(\"de\")\nlet setup () = Globalization.CultureInfo.CurrentCulture <- Mine()";
        let said = ask("listed-alone-hooks", &[hook, "// holds: uses files\nlet a () = DriveInfo(\"/\").TotalSize"]);
        assert!(said[1].ends_with("| open | open"), "{said:?}");
    }

    /// Nobody gets a better answer by what's missing in a list: the needs, which inputs it calls, or that somebody has looked at those.
    #[test]
    fn an_empty_column_makes_nothing_better() {
        if !has_list() {
            return;
        }
        let code = [
            "// holds: uses nothing\nlet a () = Environment.SetEnvironmentVariable(\"a\", \"b\")", "// holds: uses nothing\nlet b () = AppContext.TryGetSwitch \"a\"", "// holds: uses files\nlet c () = DriveInfo(\"/\").TotalSize",
            "// holds: uses nothing\nlet d (all: List<int>) = all.Sort(fun a b -> a - b)", "// holds: uses nothing\nlet e () = Security.Cryptography.SHA256.Create().HashSize", "// holds: uses nothing\nlet f (by: int -> int) = List.map by [ 1 ]",
            "// holds: uses files\nlet g (p: string) = File.ReadAllText p", "// holds: uses waits\nlet h (all: Threading.SemaphoreSlim) = all.WaitAsync()",
        ];
        let rank = |one: &str| ["kept", "open", "broken"].iter().position(|two| one.ends_with(two)).unwrap();
        let whole = ask("listed-whole", &code);
        // What calls something now only says so no more, and nobody has looked any more
        let cut = |keep: &dyn Fn(&str, &str, &str) -> String| -> String { text().lines().map(|one| if one.starts_with('#') { format!("{one}\n") } else { let mut all = one.split('\t'); keep(all.next().unwrap(), all.next().unwrap(), all.next().unwrap_or("")) + "\n" }).collect() };
        let (no_inputs, not_looked) = (cut(&|name, needs, _| format!("{name}\t{needs}")), cut(&|name, needs, inputs| format!("{}\t{needs}\t{inputs}", name.trim_end_matches('!'))));
        for (what, text) in [("the inputs", no_inputs), ("who has looked", not_looked)] {
            let less = with(Some(text), || ask("listed-less", &code));
            for (at, (one, less)) in std::iter::zip(&whole, &less).enumerate() {
                assert!(rank(less) >= rank(one), "without {what}: {}\n{one}\n{less}", code[at]);
            }
        }
        // Without its needs, a line is no line, and nobody takes that for nothing
        let empty = cut(&|name, _, inputs| format!("{name}\t\t{inputs}"));
        assert!(std::panic::catch_unwind(|| with(Some(empty), || ask("listed-empty", &code))).is_err());
        INSTEAD.set(None);
    }

    /// For another .NET, everything is as it was before there were lists: no kinds, and only what the code shows.
    #[test]
    fn a_version_without_a_list() {
        if !has_list() {
            return;
        }
        let said = with(None, || ask("listed-none", &[
            "// holds: uses nothing\nlet a () = AppContext.TryGetSwitch \"a\"", "// holds: uses environment\nlet b () = Environment.SetEnvironmentVariable(\"a\", \"b\")", "// holds: uses keyboard\nlet c (quiet: bool) = Console.ReadKey quiet",
            "// holds: uses files\nlet d (p: string) (t: DateTime) = File.SetLastWriteTimeUtc(p, t)",
        ]));
        assert_eq!(said, [" |  | kept", "environment process |  | broken", "keyboard |  | kept", "files |  | kept"]);
        let version = |one: &str| finished(one.as_bytes()).map(str::to_string);
        assert_eq!(["10.0.16-servicing.26569.110+70751f", "10.0.0-rtm.25523.111+b0f34d", "10.0.16+70751f", "10.0.16"].map(version), ["10.0.16", "10.0.0", "10.0.16", "10.0.16"].map(|one| Some(one.to_string())));
        assert_eq!(["10.0.0-rc.1.25451.107+2db1f5", "10.0.0-preview.7", "11.0.0-alpha"].map(version), [None, None, None]);
    }

    /// Only the list knows that, and the body shows nothing of it. Whoever goes through the body in a proof may not forget it: these are F#'s own functions, and their code gets fetched for that.
    #[test]
    fn a_need_that_no_body_shows() {
        if !has_list() {
            return;
        }
        let of = "Microsoft.FSharp.Collections.FSharpList`1<!!0>";
        let functions = [
            (format!("FSharp.Core!Microsoft.FSharp.Collections.ListModule::Length`1({of})int"), "let f (l: int list) = List.length l"),
            (format!("FSharp.Core!Microsoft.FSharp.Collections.ListModule::IsEmpty`1({of})bool"), "let f (l: int list) = List.isEmpty l"),
            ("FSharp.Core!Microsoft.FSharp.Core.OptionModule::GetValue`1(Microsoft.FSharp.Core.FSharpOption`1<!!0>)!!0".to_string(), "let f () = Option.get (Some 3)"),
            ("FSharp.Core!Microsoft.FSharp.Core.StringModule::Length`0(string)int".to_string(), "let f () = String.length \"abc\""),
        ];
        for (name, code) in &functions {
            for (how, line) in [("uses nothing", "// holds: uses nothing"), ("and what it gives", "// holds: uses nothing\n// holds: gives 0..=2147483647")] {
                let code = format!("{line}\n{code}");
                let code = if how == "uses nothing" || !code.contains("isEmpty") { code } else { continue };
                assert!(with(Some(text().to_string()), || ask("listed-body", &[&code]))[0].ends_with("| kept"), "{code}");
                let said = with(Some(with_line(text(), name, "\tprints(out)")), || ask("listed-body", &[&code])).remove(0);
                assert!(said.starts_with("prints | prints(out)") && !said.ends_with("| kept"), "{code}: {said}");
                // If that goes by its inputs, its body still gets found
                let by_input = with_line(text(), name, "\t-\n\t1\t-\t*\t-\n\t1\t-\t?\t-");
                assert!(with(Some(by_input), || ask("listed-body", &[&code]))[0].ends_with("| kept"), "{code}");
            }
        }
    }

    /// What's known about the inputs stands behind everything else, so no other ending may look like it.
    #[test]
    fn endings_differ() {
        for end in [library::BELOW, library::NO_TZ, library::AS_USUAL, library::EXACT, library::IN_MEMORY, library::ENDED, library::PLAIN, library::NONE_TO_CALL, library::BESIDE] {
            assert_eq!(without_inputs(&format!("A::b(){end}{SAID_ABOVE}")), format!("A::b(){end}"));
        }
    }

    /// Only the step that really calls a function says what it gets. `Console.ReadKey()` calls another one of that name with `false`.
    #[test]
    fn another_call_says_nothing_about_inputs() {
        if !has_list() {
            return;
        }
        let (mut world, found) = all_of_dotnet();
        let wanted = ["System.Console!System.Console::ReadKey()System.ConsoleKeyInfo", "System.Console!System.Console::ReadKey(bool)System.ConsoleKeyInfo", "System.Private.CoreLib!System.Threading.Thread::Join(int)bool"];
        let all: Vec<Method> = all_listed(&mut world, &found).into_iter().map(|one| world.whole(one.0)).collect();
        let [from, called, joined] = wanted.map(|name| all.iter().find(|one| *world.symbol(one) == *name).unwrap().clone());
        let here = Here::new(&mut world, &from).unwrap();
        let at = here.code.ops.iter().position(|one| one.code == super::super::code::op::CALL).unwrap();
        let mut said = |at: usize, one: &Method| found.given(&mut world, Some((&here, at)), one).unwrap().0.shown();
        assert_eq!([said(at, &called), said(at - 1, &called), said(at, &joined)], ["0 or a date", "? or a date", "? or a date"]);
    }

    /// A package asks as the program does: what it calls is looked up in the list as well, and not only what the project itself calls.
    #[test]
    fn what_a_package_calls_counts_too() {
        if !has_list() {
            return;
        }
        let dir = test_kept("listed-package");
        csharp(&dir, "Acme.dll", r#"using System; using System.IO; public static class Acme {
            public static bool Switch() => AppContext.TryGetSwitch("a", out var on) && on;
            public static ConsoleKeyInfo Key() => Console.ReadKey(false);
            public static ConsoleKeyInfo Quiet() => Console.ReadKey(true);
            public static ConsoleKeyInfo Either(bool quiet) => Console.ReadKey(quiet);
            public static ConsoleKeyInfo AnyKey() => Console.ReadKey();
            public static object First() { foreach (System.Collections.DictionaryEntry one in Environment.GetEnvironmentVariables()) return one.Key; return null; }
            public static string Read(string path) => File.ReadAllText(path);
            public static int Plain(int n) => Math.Max(n, 3);
            public static long Now() => GC.GetTotalMemory(false);
            public static long Later() => GC.GetTotalMemory(true);
            public static long Perhaps(bool wait) => GC.GetTotalMemory(wait);
            public static string Shown(object one) => string.Format("{0:o}", one);
            public static int Day(string one, string form) => DateTime.ParseExact(one, form, null).Day;
            public static string Filled(string form, int n) => string.Format(form, n);
            public static string All(string form, params object[] all) => string.Format(form, all); }"#, "-optimize+");
        fsproj(&dir.join("App.fsproj"), r#"<Compile Include="App.fs" /><Reference Include="Acme"><HintPath>Acme.dll</HintPath></Reference>"#);
        let calls = [("nothing", "Switch ()", "environment"), ("keyboard", "Key ()", "prints"), ("keyboard", "Quiet ()", ""), ("keyboard", "Either true", "open"), ("keyboard", "AnyKey ()", "prints"), ("environment", "First ()", "random"), ("files", "Read \"a\"", ""), ("nothing", "Plain 3", ""),
            ("computer", "Now ()", ""), ("computer", "Later ()", "waits"), ("computer", "Perhaps true", "open"), ("nothing", "Shown(DateTime.MinValue)", "clock"), ("clock", "Day(\"a\", \"b\")", ""), ("nothing", "Filled(\"{0}\", 1)", ""), ("clock", "All(\"{0}\", 1)", "open")];
        let code: String = calls.iter().enumerate().map(|(at, (may, call, _))| format!("// holds: uses {may}\nlet f{at} () = Acme.{call}\n")).collect();
        std::fs::write(dir.join("App.fs"), format!("module App\nopen System\n{code}")).unwrap();
        let ask = || {
            let look = Dotnet.open(&dir, &kept()).look(&[], &[]);
            assert!(look.troubles.is_empty(), "{:?}", look.troubles);
            crate::core::check::answers(&look)
        };
        let all = ask();
        for (at, (_, call, more)) in calls.iter().enumerate() {
            let one = all.iter().find(|one| *one.function == *format!("f{at}")).unwrap();
            let is_right = match *more {
                "" => one.promise() == Some("kept"),
                "open" => one.promise() == Some("open"),
                word => one.promise() == Some("broken") && one.needs.has(Needs::word(word).unwrap()),
            };
            assert!(is_right, "{call}: {}", shown(one));
        }
        // And without a list, all of it as before. That somebody goes through a `Hashtable` is seen in the package, too
        INSTEAD.set(Some(None));
        let all = ask();
        INSTEAD.set(None);
        assert_eq!(all.iter().filter_map(Answer::promise).collect::<Vec<_>>(), ["kept", "kept", "kept", "kept", "kept", "open", "kept", "kept", "kept", "kept", "kept", "open", "kept", "kept", "kept"]);
    }

    /// The list knows one `FSharp.Core`. A script gets another one, the compiler's own, and of that one it says nothing. What it says about .NET counts there as well.
    #[test]
    fn another_core_library_has_no_lines() {
        if !has_list() {
            return;
        }
        let changed = with_line(text(), "FSharp.Core!Microsoft.FSharp.Collections.ListModule::Length`1(Microsoft.FSharp.Collections.FSharpList`1<!!0>)int", "\tprints(out)");
        let code = "// holds: uses nothing\nlet a (l: int list) = List.length l\n// holds: uses nothing\nlet b () = System.AppContext.TryGetSwitch \"a\"\n";
        let said = |name: &str, tag: &str| {
            let file = test_kept(tag).join(name);
            std::fs::write(&file, code).unwrap();
            let look = with(Some(changed.clone()), || Dotnet.open(&file, &kept()).look(std::slice::from_ref(&file), &[]));
            assert!(look.troubles.is_empty(), "{:?}", look.troubles);
            crate::core::check::answers(&look).iter().filter_map(Answer::promise).collect::<Vec<_>>()
        };
        assert_eq!(said("One.fs", "listed-core"), ["broken", "broken"]);
        assert_eq!(said("One.fsx", "listed-script"), ["kept", "broken"]);
    }

    /// Whose code a function runs is only a hint in the list, and `holds` finds that out by itself at each call. So here's a list that says of every function that it calls nobody, and functions of which one that somebody had gone through
    /// once forgot it. Each of them prints, and nobody may say that it needs nothing.
    #[test]
    fn whose_code_runs_is_only_a_hint() {
        if !has_list() {
            return;
        }
        let silent: String = text().lines().map(|one| if one.starts_with(['#', '\t']) { format!("{one}\n") } else { let mut all = one.split('\t'); format!("{}!\t{}\n", all.next().unwrap().trim_end_matches('!'), all.next().unwrap()) }).collect();
        for (tag, list) in [("hints", text().to_string()), ("hints-silent", silent)] {
            let (look, all) = with(Some(list), || check_single_fs(tag, include_str!("tests/hints.fs")));
            assert!(look.troubles.is_empty(), "{:?}", look.troubles);
            let asked: Vec<&Answer> = all.iter().filter(|one| one.promise().is_some()).collect();
            assert_eq!(asked.len(), 16);
            for one in asked {
                assert!(one.promise() != Some("kept") && one.needs.has(Needs::word("prints").unwrap()), "{}: {}", one.function, shown(one));
            }
        }
    }

    /// Not a test: writes down what both say about each public function. `TO=FILE PART=0/8`
    #[test]
    #[ignore]
    fn both_about_everything() {
        let (to, part) = (std::env::var("TO").unwrap(), std::env::var("PART").unwrap());
        let (part, parts) = part.split_once('/').unwrap();
        let (part, parts): (usize, usize) = (part.parse().unwrap(), parts.parse().unwrap());
        let (mut world, found) = all_of_dotnet();
        let all = all_listed(&mut world, &found);
        let mut library = Library::new(world);
        let mut out = std::io::BufWriter::new(std::fs::File::create(to).unwrap());
        for (key, _) in all.iter().skip(part).step_by(parts) {
            let whole = library.shapes.world.whole(*key);
            let symbol = library.shapes.world.symbol(&whole);
            let today = library.about(&symbol);
            let (line, calls_nobody) = found.says(&mut library.shapes.world, &whole).unwrap();
            let (needs, open, calls) = today.map_or(("-".into(), "missing".into(), "".into()), |one| (one.needs.words().collect::<Vec<_>>().join(" "), one.open.map_or("".into(), |one| one.to_string()), format!("{:?} {:?}", one.calls, one.does)));
            let (has_rule, by_input) = (library::has_rule(&mut library.shapes.world, &whole), line.is_by_argument());
            writeln!(out, "{symbol}\t{}\t{needs}\t{open}\t{calls}\t{}\t{}\t{}\t{:?}\t{}", if has_rule { "rule" } else { "walk" }, line.needs.words().collect::<Vec<_>>().join(" "), line.needs.kinds().join(" "), line.open.unwrap_or_default(), if calls_nobody { vec![] } else { [vec![-2], line.handed].concat() }, if by_input { "by input" } else { "" }).unwrap();
        }
        eprintln!("{} functions", all.len());
    }
}
