"""Random programs whose functions reach the outside through all the ways that Rust has: drops, operators, iterators, closures, objects, formatting,
statics, threads, macros. What each one uses is known, because it's built that way.   usage: dice_needs.py "COMMAND" [functions, 120] [seed]"""
import collections, json, os, random, re, shlex, subprocess, sys, moment
command, count, seed = shlex.split(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 120, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
USES = {"files": ["std::fs::read(\"a\").is_ok()", "std::path::Path::new(\"a\").exists()", "std::fs::File::open(\"a\").is_ok()"], "clock": ["std::time::Instant::now().elapsed().as_secs() > 1", "std::time::SystemTime::now() > std::time::UNIX_EPOCH"],
        "environment": ["std::env::var(\"A\").is_ok()"], "arguments": ["std::env::args().count() > 1"], "programs": ["std::process::Command::new(\"a\").status().is_ok()"], "network": ["std::net::TcpStream::connect(\"a:1\").is_ok()"], "waits": ["{ std::thread::sleep(std::time::Duration::from_millis(1)); true }"], None: ["true", "std::hint::black_box(3) > 2", "\"abc\".len() > 2", "vec![3, 1].iter().max().is_some()"]}
# each way: what stands outside of the function, and an expression in it that's a bool. F: how the other one is called, N: the number of this place
WAYS = {
    "plain": ("", "F()"), "early": ("", "{ if x > 7 { return F(); } false }"), "loop": ("", "(0..x).any(|_| F())"), "while": ("", "{ let mut n = 0; while n < x && F() { n += 1; } n > 3 }"),
    "method": ("struct SN; impl SN { fn go(&self) -> bool { F() } }", "SN.go()"), "trait": ("trait TN { fn go(&self) -> bool; } impl TN for u8 { fn go(&self) -> bool { F() } }", "TN::go(&x)"),
    "default": ("trait TN { fn go(&self) -> bool { F() } } impl TN for u8 {}", "TN::go(&x)"), "generic": ("trait TN { fn go() -> bool; } struct SN; impl TN for SN { fn go() -> bool { F() } } fn gN<T: TN>() -> bool { T::go() }", "gN::<SN>()"),
    "drop": ("struct SN; impl Drop for SN { fn drop(&mut self) { F(); } }", "{ let _s = SN; x > 1 }"), "drop inside": ("struct SN; impl Drop for SN { fn drop(&mut self) { F(); } }", "{ let v = vec![Some(Box::new(SN))]; v.len() > 1 }"),
    "drop later": ("struct SN(u8); impl Drop for SN { fn drop(&mut self) { F(); } } fn mN(x: u8) -> SN { SN(x) }", "{ mN(x); x > 1 }"), "drop of a parameter": ("struct SN(u8); impl Drop for SN { fn drop(&mut self) { F(); } } fn mN(_s: SN) -> bool { true }", "mN(SN(x))"),
    "assigned": ("struct SN(u8); impl Drop for SN { fn drop(&mut self) { F(); } }", "{ let mut s = SN(x); s = SN(1); std::mem::forget(s); x > 1 }"),
    "add": ("struct SN; impl std::ops::Add for SN { type Output = bool; fn add(self, _: SN) -> bool { F() } }", "(SN + SN)"), "index": ("struct SN; impl std::ops::Index<u8> for SN { type Output = bool; fn index(&self, _: u8) -> &bool { if F() { &true } else { &false } } }", "SN[x]"),
    "deref": ("struct SN(String); impl std::ops::Deref for SN { type Target = String; fn deref(&self) -> &String { F(); &self.0 } }", "SN(String::new()).is_empty()"), "not": ("struct SN; impl std::ops::Not for SN { type Output = bool; fn not(self) -> bool { F() } }", "!SN"),
    "equal": ("struct SN; impl PartialEq for SN { fn eq(&self, _: &SN) -> bool { F() } }", "(SN == SN)"), "contains": ("struct SN; impl PartialEq for SN { fn eq(&self, _: &SN) -> bool { F() } }", "vec![SN].contains(&SN)"),
    "derived": ("#[derive(PartialEq)] struct ON(SN); struct SN; impl PartialEq for SN { fn eq(&self, _: &SN) -> bool { F() } }", "(ON(SN) == ON(SN))"), "clone": ("#[derive(Clone)] struct ON { s: SN } struct SN; impl Clone for SN { fn clone(&self) -> SN { F(); SN } }", "{ let o = ON { s: SN }; let _p = o.clone(); x > 1 }"),
    "sorted": ("#[derive(PartialEq, Eq, PartialOrd)] struct SN(u8); impl Ord for SN { fn cmp(&self, o: &SN) -> std::cmp::Ordering { F(); self.0.cmp(&o.0) } }", "{ let mut v = vec![SN(x), SN(1), SN(3)]; v.sort_by(|a, b| a.cmp(b)); v[0].0 > 1 }"),
    "hashed": ("#[derive(PartialEq, Eq)] struct SN(u8); impl std::hash::Hash for SN { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { F(); self.0.hash(h) } }", "{ let mut m = std::collections::BTreeMap::new(); m.insert(1, 2); let mut h = std::collections::hash_map::DefaultHasher::new(); std::hash::Hash::hash(&SN(x), &mut h); m.len() > 1 }"),
    "shown": ("struct SN; impl std::fmt::Display for SN { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { F(); f.write_str(\"a\") } }", "(format!(\"{} {x}\", SN).len() > 3)"), "to_string": ("struct SN; impl std::fmt::Display for SN { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { F(); f.write_str(\"a\") } }", "(SN.to_string().len() > 3)"),
    "debug": ("#[derive(Debug)] struct ON(SN); struct SN; impl std::fmt::Debug for SN { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { F(); f.write_str(\"a\") } }", "(format!(\"{:?}\", ON(SN)).len() > 3)"),
    "from": ("struct SN; impl From<u8> for SN { fn from(_: u8) -> SN { F(); SN } }", "{ let _s: SN = x.into(); true }"), "question mark": ("struct SN; impl From<u8> for SN { fn from(_: u8) -> SN { F(); SN } } fn mN(x: u8) -> Result<u8, SN> { let r: Result<u8, u8> = if x > 3 { Err(x) } else { Ok(1) }; Ok(r?) }", "mN(x).is_ok()"),
    "iterator": ("struct SN(u8); impl Iterator for SN { type Item = u8; fn next(&mut self) -> Option<u8> { F(); self.0 = self.0.checked_sub(1)?; Some(self.0) } }", "{ let mut n = 0; for _i in SN(x) { n += 1; } n > 3 }"), "chain": ("struct SN(u8); impl Iterator for SN { type Item = u8; fn next(&mut self) -> Option<u8> { F(); self.0 = self.0.checked_sub(1)?; Some(self.0) } }", "(SN(x).filter(|n| n % 2 == 0).map(|n| n as u32).sum::<u32>() > 3)"),
    "map": ("", "(vec![1, 2].iter().map(|n| if F() { *n } else { 0 }).sum::<u8>() > x)"), "closure": ("", "{ let f = |n: u8| n > 3 && F(); f(x) }"), "handed": ("fn mN(f: impl Fn() -> bool) -> bool { f() }", "mN(|| F())"), "handed by name": ("fn mN(f: impl Fn() -> bool) -> bool { f() }", "mN(F)"),
    "or else": ("", "Some(x > 3).unwrap_or_else(|| F())"), "pointer": ("", "{ let f: fn() -> bool = F; std::hint::black_box(f)() }"), "table": ("static TN: [fn() -> bool; 2] = [F, F];", "TN[(x % 2) as usize]()"), "boxed": ("", "{ let f: Box<dyn Fn() -> bool> = Box::new(|| F()); f() }"),
    "object": ("trait TN { fn go(&self) -> bool; } struct SN; impl TN for SN { fn go(&self) -> bool { F() } }", "{ let t: Box<dyn TN> = Box::new(SN); t.go() }"), "object handed": ("trait TN { fn go(&self) -> bool; } struct SN; impl TN for SN { fn go(&self) -> bool { F() } } fn mN(t: &dyn TN) -> bool { t.go() }", "mN(&SN)"),
    "stored": ("struct SN<T: Fn() -> bool> { f: T } impl<T: Fn() -> bool> SN<T> { fn go(&self) -> bool { (self.f)() } }", "SN { f: || F() }.go()"), "macro": ("macro_rules! mN { ($e:expr) => { $e && F() }; }", "mN!(x > 3)"), "nested": ("", "{ fn inner() -> bool { F() } inner() }"),
    "thread": ("", "std::thread::spawn(|| F()).join().is_ok()"), "scope": ("", "std::thread::scope(|s| s.spawn(|| F()).join().is_ok())"), "lazy": ("static LN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| F());", "*LN"), "once": ("static LN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();", "*LN.get_or_init(|| F())"),
    "thread local": ("thread_local! { static LN: bool = F(); }", "LN.with(|l| *l)"), "caught": ("", "std::panic::catch_unwind(|| F()).is_ok()"), "constant generic": ("struct SN<const M: u8>; impl<const M: u8> SN<M> { fn go() -> bool { M > 2 && F() } }", "SN::<3>::go()"), "module": ("mod mN { pub(super) fn go() -> bool { super::F() } }", "mN::go()"),
    "associated": ("trait TN { const GO: fn() -> bool; } impl TN for u8 { const GO: fn() -> bool = F; }", "(<u8 as TN>::GO)()"), "recursive": ("fn rN(n: u8) -> bool { if n == 0 { F() } else { sN(n - 1) } } fn sN(n: u8) -> bool { n > 200 || rN(n / 2) }", "rN(x)"), "awaited": ("async fn aN() -> bool { F() }", "{ let mut a = Box::pin(async { aN().await }); let w = std::task::Waker::noop(); std::future::Future::poll(a.as_mut(), &mut std::task::Context::from_waker(w)).is_ready() }"),
    "borrowed": ("struct SN; impl AsRef<str> for SN { fn as_ref(&self) -> &str { F(); \"a\" } } fn mN<T: AsRef<str>>(t: T) -> usize { t.as_ref().len() }", "(mN(SN) > 3)"), "written": ("struct SN; impl std::fmt::Write for SN { fn write_str(&mut self, _: &str) -> std::fmt::Result { F(); Ok(()) } }", "{ use std::fmt::Write; write!(SN, \"{x}\").is_ok() }"),
}
def named(text, n): return re.sub(r"\b([a-zA-Z])N\b", rf"\g<1>{n}", re.sub(r"\bF\b", f"c{n}", text))
out, places, needs, way_of = [], 0, [], []
for i in range(count):
    kinds, parts, mine = pick.sample(list(WAYS), pick.choice([1, 1, 2])), [], set()
    for kind in kinds:
        places += 1; outside, inside = WAYS[kind]
        if kind in ("thread", "scope"): mine |= {"threads", "waits"}  # the way itself needs that
        if i and pick.random() < .7: j = pick.randrange(max(0, i - 15), i); mine |= needs[j]; called = f"f{j}(3)"
        else: word = pick.choice(list(USES)); mine |= {word} - {None} | ({"waits"} if word == "programs" else set()); called = pick.choice(USES[word])
        out.append(f"fn c{places}() -> bool {{ {called} }} {named(outside, places)}"); parts.append(f"({named(inside, places)})")
    out.append(f"pub fn f{i}(x: u8) -> bool {{ {' ^ '.join(parts)} }}"); needs.append(mine); way_of.append(kinds)
text = "#![allow(unused, dropping_references)]\n" + "\n".join(out) + "\n"
with moment.folder("random") as top:
    path = top + "/lib.rs"; open(path, "w").write(text)
    if keep := os.environ.get("KEEP"): open(keep, "w").write(text)
    ran = subprocess.run([*command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); said = {one["function"]: one for one in map(json.loads, ran.stdout.splitlines())}
    if any("error" in one for one in said.values()): sys.exit(ran.stdout[:3000] + subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata", "-o", top + "/x", path], capture_output=True, text=True).stderr[:3000])
wrong, tally, opened = [], collections.Counter(), collections.Counter()
for i in range(count):
    one = said.get(f"f{i}")
    if not one: wrong.append(f"MISSING f{i}"); continue
    less, more = needs[i] - set(one["needs"]), set(one["needs"]) - needs[i]
    tally["open" if one["open"] else "closed"] += 1; tally["right"] += not less and not more; tally["a word too many"] += bool(more)
    if one["open"]: opened[(one["open"], way_of[i][0])] += len(way_of[i]) == 1
    if less and not one["open"]: wrong.append(f"WRONG f{i} {way_of[i]}: {one['needs']}, but it uses {sorted(needs[i])}")
    if less and one["open"]: tally["less, but open"] += 1
    if more and "why" in sys.argv: print(f"f{i} {way_of[i]}: {sorted(more)} too many")
print("\n".join(wrong[:10])); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); "why" in sys.argv and print(opened.most_common(12)); sys.exit(bool(wrong))
