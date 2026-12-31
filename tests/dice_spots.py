"""A line of ours at any place at all: `/* holds: 1..=3 */` between two words, or `// holds: ..` in a line of its own. Whoever writes one has to hear about it: that it counts, or that it belongs to nothing.
Only at an input it's quiet while nobody calls the function.   usage: dice_spots.py HOLDS [places, 80] [seed]"""
import glob, json, os, random, re, subprocess, sys, moment, concurrent.futures as cf
holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 80
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
TEXT = """use std::fmt::Debug;
pub type Num = u8;
#[derive(Clone, Debug)]
pub struct Shelf<T: Debug> { pub month: u8, all: Vec<T> }
pub enum Kind { A(u8), B { x: u8 }, C = 3 }
pub trait Has { const N: u8; type Of; fn get(&self, at: u8) -> u8; fn more(&self) -> u8 { self.get(1) } }
impl<T: Debug> Has for Shelf<T> { const N: u8 = 3; type Of = T; fn get(&self, at: u8) -> u8 { self.month + at } }
impl<T> Shelf<T> where T: Debug {
    pub const MOST: u8 = 4;
    #[inline]
    pub fn new(month: u8, all: Vec<T>) -> Self { Shelf { month, all } }
    pub fn sum(&self, by: impl Fn(&T) -> u8) -> u8 { self.all.iter().map(|x| by(x)).sum() }
}
pub static TABLE: [fn(u8) -> u8; 2] = [|x| x, plain];
pub fn plain(x: u8) -> u8 {
    let y: u8 = if x > 3 { x } else { 1 };
    match y { 1 => 2, n @ 2..=9 => n, _ => 0 }
}
pub async fn later(x: Num) -> Num { std::future::ready(x).await }
pub extern "C" fn out(x: u8) -> u8 { unsafe { *(&raw const x) } }
macro_rules! make { ($n:ident, $t:ty) => { pub fn $n(x: $t) -> $t { x } } }
make!(made, u8);
pub mod deep { pub(crate) fn inner<'a>(x: &'a u8, (a, b): (u8, u8)) -> &'a u8 { let _ = (a, b); x } }
pub fn uses() -> u8 { *deep::inner(&3, (1, 2)) + made(3) + plain(4) + Shelf::new(3, vec![1u8]).more() }
"""
TOKEN = re.compile(r'"[^"]*"|\'\w+|\w+|&&|::|->|=>|\.\.=|[^\s\w]')


def asked(text, folder):
    os.makedirs(folder, exist_ok=True); open(folder + "/a.rs", "w").write(text)
    ran = subprocess.run([holds, "check", "--json", folder + "/a.rs"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
    return [json.loads(line) for line in ran.stdout.splitlines()], ran.returncode


def one(work):
    number, at, line, end = work; folder = f"{top}/{number}"
    text = TEXT[:at] + (f"\n{line}\n" if line.startswith("//") else f" {line} ") + TEXT[at:]; here = text[:text.index("holds:")].count("\n") + 1
    said, code = asked(text, folder); mine = [one for one in said if one.get("line") == here or any(each["line"] == here for each in one.get("types", [])) or one.get("promise")]
    before, behind = TEXT[:at].rstrip(), TEXT[at:].lstrip(); start = max(before.rfind(" fn "), before.rfind("\nfn ")); depth = before[start:].count("(") - before[start:].count(")") if start >= 0 else 0
    is_input = start >= 0 and "{" not in before[start:] and ";" not in before[start:] and depth > 0 or "holds: x is" in line and re.match(r"(\(crate\) )?(#\[inline\]\s*)?(pub(\(crate\))? )?(async |extern \"C\" )?fn ", behind) is not None
    if mine or code not in (0, 1, 2, 3): return code, None if mine else f"code {code}"
    changed = json.dumps([{k: v for k, v in one.items() if k not in ("first", "last", "file")} for one in said]) if said else ""
    if is_input: return "input", None
    return "silent", f"line {here}: {before[-60:]!r} {line} {behind[:50]!r}"


with moment.folder("spots") as top:
    places = [found.start() for found in TOKEN.finditer(TEXT)] + [len(TEXT)]; lines = ["/* holds: 1..=3 */", "// holds: 1..=3", "// holds: gives 1..=3", "// holds: uses nothing", "/* holds: x is 1..=3 */", "// holds: x is 1..=3", "/// holds: 1..=3", "/* holds: only when x > 1 */"]
    work = [(number, pick.choice(places), pick.choice(lines), 0) for number in range(count)]
    with cf.ThreadPoolExecutor(4) as pool: found = list(pool.map(one, work))
wrong = [one[1] for one in found if one[1]]
print("\n".join(wrong[:12])); print(f"seed {seed}: {count} places, {len(wrong)} WRONG, {sum(one[0] == 'input' for one in found)} at inputs"); sys.exit(bool(wrong))
