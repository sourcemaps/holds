"""Everyday code with limits that are all true: what stays undecided, and why? "mistake" is wrong here, whatever it says.
usage: every.py COMMAND [NUMBER...]     It needs the whole part for Rust."""
import json, os, subprocess, sys, moment
command, pick = sys.argv[1], sys.argv[2:]
ALL = r'''a: &str|usize|a.len().min(9)|..=9
a: &str|usize|a.trim().len().min(9)|..=9
a: &str|usize|a.chars().count().min(9)|..=9
a: &str|usize|a.chars().filter(|c| c.is_ascii_digit()).count().min(9)|..=9
a: &str|usize|a.split(',').count().min(9)|..=9
a: &str|usize|a.lines().count().min(9)|..=9
a: &str|usize|a.find('x').unwrap_or(0).min(9)|..=9
a: &str|usize|a.bytes().filter(|b| *b == b' ').count().min(9)|..=9
a: &str|u8|a.parse::<u8>().unwrap_or(0) / 32|..=7
a: &str|u8|a.bytes().next().map_or(0, \|b\| b / 32)|..=7
a: &str|bool|a.is_empty() \|\| !a.is_empty()|true
a: &[u8]|u8|a.iter().copied().max().unwrap_or(0) / 32|..=7
a: &[u8]|u8|a.iter().map(\|x\| x % 7).max().unwrap_or(0)|..=6
a: &[u8]|u8|a.iter().map(\|x\| x % 7).min().unwrap_or(0)|..=6
a: &[u8]|u8|a.iter().fold(0, \|m, x\| if x % 9 > m { x % 9 } else { m })|..=8
a: &[u8]|usize|a.iter().filter(\|x\| **x > 3).count().min(5)|..=5
a: &[u8]|usize|a.iter().position(\|x\| *x == 3).map_or(0, \|i\| if i < a.len() { 1 } else { 9 })|..=1
a: &[u8]|u8|a.first().copied().unwrap_or(1).clamp(1, 12)|1..=12
a: &[u8]|u8|*a.iter().rev().find(\|x\| **x < 4).unwrap_or(&0)|..=3
a: &[u8]|u8|{ let mut m = 0; for x in a { if *x < 5 { m = *x; } } m }|..=4
a: &[u8]|u8|{ let mut m = 0; for (i, x) in a.iter().enumerate() { if i > 3 { break; } m = x % 5; } m }|..=4
a: &[u8]|u8|{ let mut n = 0; while n < a.len() && n < 7 { n += 1; } n as u8 }|..=7
a: &[u8]|u8|a.windows(2).map(\|w\| (w[0] > w[1]) as u8).max().unwrap_or(0)|..=1
a: &[u8]|u8|a.chunks(3).map(\|w\| w.len() as u8).max().unwrap_or(0)|..=3
a: &[u8]|usize|a.binary_search(&3).map_or(0, \|i\| (i < a.len()) as usize)|..=1
a: Vec<u8>|usize|{ let mut a = a; a.truncate(4); a.len() }|..=4
a: Vec<u8>|usize|{ let mut a = a; a.push(1); a.len().min(3) }|1..=3
a: Vec<u8>|usize|{ let mut a = a; a.retain(\|x\| *x > 3); a.len().min(3) }|..=3
a: Vec<u8>|u8|a.into_iter().map(\|x\| x / 100).max().unwrap_or(0)|..=2
a: Option<u8>|u8|a.map(\|x\| x / 100).unwrap_or(9)|..=9
a: Option<u8>|u8|a.filter(\|x\| *x < 9).or(Some(3)).unwrap()|..=8
a: Result<u8, String>|u8|a.unwrap_or_else(\|e\| e.len().min(3) as u8) / 100|..=2
a: u32|u32|a.isqrt()|..=65535
a: u32|u32|a.ilog2()|..=31
a: u32|u32|a.pow(0)|1
a: i32|i32|a.rem_euclid(7)|0..=6
a: i32|i32|a.signum()|-1..=1
a: i32|u32|a.unsigned_abs() / 1000000000|..=2
a: u8|usize|a.to_string().len()|1..=3
a: u16|usize|format!("{a}").len()|1..=5
a: u8|usize|format!("{:02x}", a).len()|2
a: u8|u8|match a.cmp(&9) { std::cmp::Ordering::Less => 1, std::cmp::Ordering::Equal => 2, _ => 3 }|1..=3
a: u8|u8|(1..=a % 13).product::<u8>().min(4)|..=4
a: u8|u32|(0..a as u32).sum::<u32>()|..=32385
a: u8|u8|(0..a).filter(\|x\| x % 50 == 7).count() as u8|..=5
a: f64|u8|if a > 0.0 { a.min(9.0) as u8 } else { 0 }|..=9
a: char|u32|a.to_digit(10).unwrap_or(0)|..=9
a: char|u8|a.len_utf8() as u8|1..=4
a: (u8, u8)|u8|a.0.max(a.1).min(9)|..=9
a: [u8; 4]|u8|a.iter().map(\|x\| x % 3).sum::<u8>()|..=8
a: [u8; 4]|u8|{ let mut a = a; a.sort(); if a[0] <= a[3] { 1 } else { 2 } }|1
a: &std::collections::BTreeMap<u8, u8>|u8|a.get(&3).copied().unwrap_or(0) / 100|..=2
a: &std::collections::HashMap<u8, u8>|u8|a.get(&3).copied().unwrap_or(0) / 100|..=2
a: &std::collections::HashMap<u8, u8>|usize|a.len().min(3)|..=3
a: &std::collections::HashSet<u8>|bool|a.contains(&3) \|\| true|true
a: std::time::Duration|u32|a.subsec_nanos()|..=999_999_999'''
lines, bodies = [], []
for number, one in enumerate(ALL.split("\n")):
    inputs, gives, *body, limit = one.replace("\\|", "\0").split("|")
    if not pick or str(number) in pick:
        lines.append(f"// holds: gives {limit}\npub fn f{number}({inputs}) -> {gives} {{ {'|'.join(body)} }}\n".replace("\0", "|"))
with moment.folder("every") as folder:
    open(folder + "/every.rs", "w").write("".join(lines))
    ran = subprocess.run([command, "check", folder + "/every.rs"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
count = {}
for said in map(json.loads, ran.stdout.splitlines()):
    first = next(iter(said.get("types", [])), {"verdict": "silent", "why": said.get("error")})
    count[first["verdict"]] = count.get(first["verdict"], 0) + 1
    if first["verdict"] != "ok":
        print(first["verdict"], first.get("why") or first.get("at"), "|", lines[(said.get("first") or 2) // 2 - 1].split("\n")[1])
print(count); sys.exit("mistake" in count or "silent" in count)
