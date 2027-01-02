//! What clang writes, in the words of clang 18. Everything else here reads those. Each later one says some things in another way, and has new words: one that
//! nobody here knows could change what a line means, and whoever reads on would skip it without noticing. So a file with such a word counts as not read.

use super::build::clean;
use super::kinds::parts;
use crate::lang::walk;
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// All words that may stand outside of texts, names and the compiler's notes (`!7 = ..`). Each one is either read by `llvm`, or makes no difference for
/// what a program does: where its code lies, how it calls, and what an optimizer may count on that the program itself can't break.
const KNOWN: &str = "
    source_filename target datalayout triple module asm type opaque define declare attributes comdat any exactmatch largest nodeduplicate samesize
    uselistorder uselistorder_bb target_features target_cpu
    private internal available_externally linkonce linkonce_odr weak weak_odr common appending extern_weak external dso_local dso_preemptable default hidden
    protected dllimport dllexport thread_local localdynamic initialexec localexec unnamed_addr local_unnamed_addr externally_initialized global constant alias
    ifunc section partition align addrspace gc prefix prologue personality code_model no_sanitize_address no_sanitize_hwaddress sanitize_memtag
    sanitize_address_dyninit
    cc ccc fastcc coldcc tailcc preserve_mostcc preserve_allcc preserve_nonecc x86_stdcallcc x86_fastcallcc x86_thiscallcc x86_vectorcallcc x86_regcallcc
    x86_intrcc win64cc x86_64_sysvcc
    void half bfloat float double x86_fp80 fp128 ppc_fp128 x86_mmx x86_amx token metadata label ptr x vscale
    true false null none undef poison zeroinitializer splat blockaddress dso_local_equivalent no_cfi c inf qnan nan snan
    ret br switch indirectbr callbr invoke resume unreachable fneg add fadd sub fsub mul fmul udiv sdiv fdiv urem srem frem shl lshr ashr and or xor
    extractelement insertelement shufflevector extractvalue insertvalue alloca load store fence cmpxchg atomicrmw getelementptr trunc zext sext fptrunc fpext
    fptoui fptosi uitofp sitofp ptrtoint inttoptr bitcast addrspacecast ptrtoaddr icmp fcmp phi select freeze call va_arg landingpad cleanup catch filter
    tail musttail notail to unwind
    nuw nsw exact disjoint nneg samesign inbounds nusw inrange nnan ninf nsz arcp contract afn reassoc fast volatile atomic syncscope unordered monotonic
    acquire release acq_rel seq_cst xchg nand max min umax umin fmax fmin fmaximum fminimum uinc_wrap udec_wrap usub_cond usub_sat
    eq ne ugt uge ult ule sgt sge slt sle oeq ogt oge olt ole one ord ueq une uno
    sideeffect alignstack inteldialect
    allocalign allockind allocptr allocsize alwaysinline argmemonly builtin byref byval captures cold convergent coro_elide_safe dead_on_return dead_on_unwind
    dereferenceable dereferenceable_or_null disable_sanitizer_instrumentation elementtype fn_ret_thunk_extern hot hybrid_patchable immarg inaccessiblememonly
    inaccessiblemem_or_argmemonly inalloca initializes inlinehint inreg jumptable memory minsize mustprogress naked nest noalias nobuiltin nocallback nocapture
    nocf_check nocreateundeforpoison nodivergencesource noduplicate nofree noimplicitfloat noinline nomerge nonlazybind nonnull noprofile norecurse noredzone
    noreturn nosanitize_bounds nosanitize_coverage nosync noundef nounwind null_pointer_is_valid nofpclass noext optdebug optforfuzzing optnone optsize
    preallocated presplitcoroutine range readnone readonly returned returns_twice safestack sanitize_address sanitize_alloc_token sanitize_hwaddress
    sanitize_memory sanitize_numerical_stability sanitize_realtime sanitize_realtime_blocking sanitize_thread sanitize_type shadowcallstack signext skipprofile
    speculatable speculative_load_hardening sret ssp sspreq sspstrong strictfp swiftasync swifterror swiftself uwtable sync async vscale_range willreturn
    writable writeonly zeroext denormal_fpenv
    read write readwrite argmem inaccessiblemem errnomem target_mem0 target_mem1
    address address_is_null provenance read_provenance
    ninf pinf norm nnorm pnorm nsub psub zero nzero pzero all ieee preservesign positivezero dynamic";

/// Since this version, clang says by itself that an `int` at an odd place in a variable may lie there like that (`*(int *)(text + 1)`). Those before ask whether it does, but not at `*(int *)&text[1]`.
const KNOWS_PLACES: u32 = 22;

/// The same text with the words of clang 18, and the lines where nobody knows whether something may lie at its place. An error is the first line with something in it that nobody here knows, and what that is.
#[allow(clippy::type_complexity)]
pub fn plain<'a>(ir: &'a str, version: u32, casts: &Casts) -> Result<(Cow<'a, str>, Vec<(PathBuf, u32)>), String> {
    let (mut all, mut from, mut at, mut is_asm) = (String::new(), 0, 0, false);
    let mut near = (version >= KNOWS_PLACES || !casts.all.is_empty()).then(|| Near::new(ir, casts, version >= KNOWS_PLACES));
    while at < ir.len() {
        let end = memchr::memchr(b'\n', &ir.as_bytes()[at..]).map_or(ir.len(), |one| at + one + 1);
        let line = &ir[at..end];
        // Notes that the compiler makes for a debugger, and what an optimizer may leave out at any time
        if !line.starts_with('!') {
            if let Some(word) = unknown(line) {
                return Err(format!("`{word}` in `{}`", line.trim().chars().take(100).collect::<String>()));
            }
            is_asm = line.starts_with("module asm(") || is_asm && line.starts_with(' ');
            let asks = near.as_mut().and_then(|one| one.asks(line));
            let new = older(line, is_asm).or_else(|| in_steps(line, at));
            if asks.is_some() || new.is_some() {
                all += &ir[from..at];
                all += &asks.unwrap_or_default();
                all += new.as_deref().unwrap_or(line);
                from = end;
            }
        }
        at = end;
    }
    let doubts = near.as_mut().map(|one| std::mem::take(&mut one.doubts)).unwrap_or_default();
    if from == 0 {
        return Ok((ir.into(), doubts));
    }
    all += &ir[from..];
    if near.is_some_and(|one| one.asked > 0) {
        all += "declare void @llvm.assume(i1)\n";
    }
    Ok((all.into(), doubts))
}

/// How clang 18 would have written this line, if that's another way. `is_asm`: it belongs to `module asm(target_cpu: ..`.
fn older(line: &str, is_asm: bool) -> Option<String> {
    if is_asm {
        // Each text stands in a line of its own behind it
        return Some(if line.starts_with(' ') { format!("module asm {}", line.trim_start()) } else { String::new() });
    }
    let mut new = match line.split_once(" = private global ") {
        // What `(long[]){1, 2, 3}` gets copied from. C has no name for it, but only since version 17, clang says that nobody writes to it
        Some((name, what)) if name.starts_with("@constinit") => format!("{name} = private constant {what}").into(),
        _ => Cow::from(line),
    };
    // `getelementptr inbounds nuw i8, ptr %p`: that it doesn't go around the end of all memory, clang 18 doesn't say
    const STEP: &str = "getelementptr ";
    if line.contains(" nuw ") && line.contains(STEP) || line.contains("getelementptr nusw ") {
        let mut parts = line.split(STEP);
        let first = parts.next().unwrap_or("").to_string();
        new = parts.fold(first, |all, one| {
            let (is_inside, rest) = one.strip_prefix("inbounds ").map_or((false, one), |rest| (true, rest));
            let rest = rest.strip_prefix("nusw ").unwrap_or(rest);
            all + STEP + if is_inside { "inbounds " } else { "" } + rest.strip_prefix("nuw ").unwrap_or(rest)
        }).into();
    }
    // `@llvm.is.fpclass.f64(double %x, /* (nan) */ i32 3)`
    while let Some((before, rest)) = remark(&new) {
        new = format!("{before}{}", rest.trim_start()).into();
    }
    // `fcmp oeq double %3, +inf`, `float +nan(0x1)`
    let mut from = 0;
    while let Some(at) = new[from..].find(['+', '-']).map(|at| from + at) {
        from = at + 1;
        if let Some((value, rest)) = odd_decimal(&new[..at], &new[at..]) {
            let begin = format!("{}{value}", &new[..at]);
            from = begin.len();
            new = (begin + rest).into();
        }
    }
    if let Cow::Owned(new) = new { Some(new) } else { None }
}

/// `br i1 icmp eq (i64 and (i64 ptrtoint (ptr .. to i64), i64 3), i64 0), label %yes, label %no`: does a fixed place in a global lie at a multiple of 4? Up to
/// version 17, that's one long number, and since then it's made in steps. `at`: a number that no other line has.
fn in_steps(line: &str, at: usize) -> Option<String> {
    let (number, rest) = line.strip_prefix("  br i1 icmp eq (i64 and (i64 ")?.split_once("), i64 0), label ")?;
    let (place, mask) = number.rsplit_once(", i64 ").filter(|one| one.0.matches('"').count() % 2 == 0 && one.1.bytes().all(|one| one.is_ascii_digit()))?;
    let notes = rest.splitn(3, ", ").nth(2).map_or(String::new(), |one| format!(", {}", one.trim_end()));
    Some(format!("  %holds.{at}.d = and i64 {place}, {mask}{notes}\n  %holds.{at}.e = icmp eq i64 %holds.{at}.d, 0{notes}\n  br i1 %holds.{at}.e, label {rest}"))
}

/// `+inf`, `-qnan`, `+nan(0x1)`, `+snan(0x5)`: the same as the number that it's made of, and what stands behind it. Decimals with other sizes than 32 and 64
/// bits are nothing that anybody here can read, but the sign in `1.5e+30` would look like the beginning of something else.
fn odd_decimal<'a>(before: &str, text: &'a str) -> Option<(String, &'a str)> {
    // `bfloat ` ends with `float `, so what counts is where it ends, and then the longest
    let ty = ["double ", "float ", "x86_fp80 ", "fp128 ", "half ", "bfloat "].into_iter().filter_map(|one| Some((before.rfind(one)? + one.len(), one.len(), one))).max()?.2;
    let is_ours = matches!(ty, "double " | "float ");
    if !is_ours && text.starts_with('+') && before.ends_with('e') && text[1..].starts_with(|one: char| one.is_ascii_digit()) {
        return Some((String::new(), &text[1..]));
    }
    let rest = &text[1..];
    let end = rest.find(|one: char| !one.is_ascii_alphabetic()).unwrap_or(rest.len());
    let (word, mut rest) = rest.split_at(end);
    let begin: u64 = match word {
        "inf" => 0x7ff << 52,
        "nan" | "qnan" => 0x7ff8 << 48,
        "snan" => 0x7ff << 52,
        _ => return None,
    };
    let mut more = 0;
    if let Some((inside, behind)) = rest.strip_prefix("(0x").and_then(|one| one.split_once(')')) {
        (more, rest) = (u64::from_str_radix(inside, 16).unwrap_or(1), behind);
    }
    let bits = begin | more << if ty == "float " { 29 } else { 0 } | (text.starts_with('-') as u64) << 63;
    Some((if is_ours { format!("0x{bits:016X}") } else { format!("0xK{bits:016X}") }, rest))
}

/// `(int *)(text + 1)`: an address that may not fit what it's used for now. clang warns about exactly those (`-Wcast-align`), and not if the new type says itself that it may lie anywhere.
pub struct Cast {
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
}

/// All of these in what gets compiled.
pub struct Casts<'a> {
    pub all: Vec<Cast>,
    pub text: &'a dyn Fn(&Path) -> Option<String>,
}

impl Casts<'_> {
    pub const NONE: Casts<'static> = Casts { all: vec![], text: &|_| None };
}

/// A line and a column.
type At = (u32, u32);

/// How an address came about.
#[derive(Clone, Copy, Default)]
struct Way<'a> {
    /// What lies there, or nothing if nobody knows.
    there: &'a str,
    /// Somewhere on the way, somebody has said that it's something else.
    is_cast: bool,
    /// The address before that, and the note that says where this step stands.
    from: &'a str,
    note: &'a str,
}

/// How each address in the function came about whose lines go by.
struct Near<'a> {
    ir: &'a str,
    casts: &'a Casts<'a>,
    /// Nobody else says anything about it.
    counts_alone: bool,
    types: FxHashMap<&'a str, &'a str>,
    globals: FxHashMap<&'a str, &'a str>,
    known: FxHashMap<&'a str, Way<'a>>,
    /// The compiler's notes about places. Hardly any file needs them.
    notes: Option<FxHashMap<&'a str, &'a str>>,
    texts: FxHashMap<PathBuf, Option<String>>,
    doubts: Vec<(PathBuf, u32)>,
    asked: usize,
}

impl<'a> Near<'a> {
    fn new(ir: &'a str, casts: &'a Casts<'a>, counts_alone: bool) -> Near<'a> {
        Near { ir, casts, counts_alone, types: FxHashMap::default(), globals: FxHashMap::default(), known: FxHashMap::default(), notes: None, texts: FxHashMap::default(), doubts: vec![], asked: 0 }
    }

    /// The question that an older clang has in front of this line, and a newer one doesn't: is the place a multiple of 4? If it isn't, that's undefined.
    fn asks(&mut self, line: &'a str) -> Option<String> {
        let line = line.trim_end();
        if line.starts_with("define ") {
            self.known.clear();
        }
        let (to, what) = line.trim_start().split_once(" = ").filter(|one| one.0.starts_with(['%', '@'])).unwrap_or(("", line.trim_start()));
        if line.starts_with('%') {
            self.types.insert(to, what.strip_prefix("type ")?);
            return None;
        } else if line.starts_with('@') {
            self.globals.insert(to, ahead(what.split_once("global ").or(what.split_once("constant "))?.1));
            return None;
        }
        let (word, rest) = what.split_once(' ')?;
        match word {
            "alloca" => _ = self.known.insert(to, Way { there: parts(rest)[0], ..Way::default() }),
            "getelementptr" => {
                let way = Way { note: note(line), ..self.further(rest)? };
                self.known.insert(to, way);
            }
            // Whatever the program itself reads or writes there has a kind. What hasn't is clang's own: `f(date)` hands over a struct in two numbers
            "load" | "store" if line.contains(", !tbaa !") => {
                let all = parts(rest.trim_start_matches("atomic ").trim_start_matches("volatile "));
                let (ty, address) = (ahead(all[0]), all.get(1)?.strip_prefix("ptr ")?);
                let (align, wants) = (align(line)?, wants(ty)?);
                // A `_BitInt(100)` only wants 8
                if align >= wants || align == 8 && ty == "i128" || !self.is_forced(line, address, ty) {
                    return None;
                }
                self.asked += 1;
                let (at, place) = (self.asked, Some(note(line)).filter(|one| !one.is_empty()).map_or(String::new(), |one| format!(", !dbg {one}")));
                let address = if address.starts_with('%') { address.split(' ').next()? } else { address };
                return Some(format!(
                    "  %holds.{at}.a = ptrtoint ptr {address} to i64{place}\n  %holds.{at}.b = and i64 %holds.{at}.a, {}{place}\n  %holds.{at}.c = icmp eq i64 %holds.{at}.b, 0{place}\n  call void @llvm.assume(i1 %holds.{at}.c){place}\n",
                    wants - 1
                ));
            }
            _ => {}
        }
        None
    }

    fn way(&self, address: &'a str) -> Way<'a> {
        match address.strip_prefix("getelementptr ") {
            Some(rest) => self.further(rest).unwrap_or_default(),
            None => {
                let name = address.split(' ').next().unwrap_or("");
                self.known.get(name).copied().unwrap_or_else(|| Way { there: self.globals.get(name).copied().unwrap_or(""), ..Way::default() })
            }
        }
    }

    /// `getelementptr` and this.
    fn further(&self, rest: &'a str) -> Option<Way<'a>> {
        let (ty, from, which) = step(rest)?;
        let before = self.way(from);
        let there = which.iter().skip(1).try_fold(ty, |ty, one| self.part(ty, one)).unwrap_or("");
        Some(Way { there, is_cast: before.is_cast || !before.there.is_empty() && before.there != ty, from, note: "" })
    }

    /// The part with this number (`i32 1`).
    fn part(&self, ty: &'a str, which: &str) -> Option<&'a str> {
        let ty = if ty.starts_with('%') { self.types.get(ty)? } else { ty };
        match ty.strip_prefix('[').and_then(|one| one.strip_suffix(']')) {
            Some(all) => Some(all.split_once(" x ")?.1),
            None => {
                let all = ty.strip_prefix('<').and_then(|one| one.strip_suffix('>')).unwrap_or(ty);
                parts(all.strip_prefix('{')?.strip_suffix('}')?.trim()).get(which.split(' ').nth(1)?.parse::<usize>().ok()?).copied()
            }
        }
    }

    /// Does this line read or write through such a cast? In the line itself, `packed` looks the same as a mistake, so what counts is where both of them stand. If that's not enough, nobody knows, and `doubts` has the line.
    fn is_forced(&mut self, line: &'a str, address: &'a str, ty: &str) -> bool {
        let mut notes = vec![note(line)];
        let (mut at, mut left) = (address, 50);
        while let Some(way) = self.known.get(at.split(' ').next().unwrap_or("")).filter(|one| !one.from.is_empty() && left > 0) {
            notes.push(way.note);
            (at, left) = (way.from, left - 1);
        }
        let places: Vec<(PathBuf, At)> = notes.into_iter().filter_map(|one| self.place(one)).collect();
        let way = self.way(address);
        let is_other = !way.there.is_empty() && way.there != ty;
        let (mut is_near, casts) = (places.is_empty() && !self.casts.all.is_empty(), self.casts);
        for (file, at) in &places {
            for cast in casts.all.iter().filter(|one| one.file == *file) {
                let text = self.texts.entry(file.clone()).or_insert_with(|| (casts.text)(file)).as_deref().unwrap_or("");
                match distance(text, *at, (cast.line, cast.column)) {
                    Distance::None => return true,
                    // The same macro may also read through `packed`
                    Distance::InMacro if is_other => return true,
                    Distance::InMacro | Distance::Near => is_near = true,
                    Distance::Far => {}
                }
            }
        }
        if self.counts_alone && (is_other || way.is_cast) && is_near {
            self.doubts.extend(places.into_iter().next().map(|(file, at)| (file, at.0)));
        }
        false
    }

    /// Where `!21` is.
    fn place(&mut self, note: &str) -> Option<(PathBuf, At)> {
        let notes = self.notes.get_or_insert_with(|| {
            let all = self.ir.lines().filter(|one| one.starts_with('!')).filter_map(|one| one.split_once(" = "));
            all.filter(|one| ["!DILocation(", "!DILexicalBlock", "!DISubprogram(", "!DIFile("].iter().any(|kind| one.1.trim_start_matches("distinct ").starts_with(kind))).collect()
        });
        let part = |text: &'a str, name: &str| text.split_once(name).map(|one| one.1.split([',', ')']).next().unwrap_or(""));
        let here = *notes.get(note)?;
        let at = (part(here, "(line: ")?.parse().ok()?, part(here, ", column: ").and_then(|one| one.parse().ok()).unwrap_or(0));
        let file = *notes.get(part(notes.get(part(here, "scope: ")?)?, "file: ")?)?;
        let word = |name: &str| file.split_once(name).and_then(|one| one.1.split_once('"')).map(|one| walk::name_in(one.0));
        Some((clean(&Path::new(&word("directory: \"").unwrap_or_default()).join(word("filename: \"")?)), at))
    }
}

/// How far is it from something that's read or written to a cast?
#[derive(Debug, PartialEq)]
enum Distance {
    /// It's the very thing that gets read: `*(int *)x`, `((int *)x)[1]`, `*(int *)x = 1`.
    None,
    /// A macro has only one place for everything in it.
    InMacro,
    /// Both stand in the same expression, or nobody can tell.
    Near,
    Far,
}

fn distance(text: &str, at: At, cast: At) -> Distance {
    if at == cast {
        return Distance::InMacro;
    }
    let place = |(line, column): At| {
        let mut before = text.split_inclusive('\n').scan(0, |all, one| Some((std::mem::replace(all, *all + one.len()), one.len())));
        let (begin, length) = before.nth((line as usize).checked_sub(1)?)?;
        (column > 0 && column as usize <= length).then(|| begin + column as usize - 1)
    };
    let (Some(from), Some(to)) = (place(at), place(cast)) else { return Distance::Near };
    let ends = |one: char| matches!(one, ';' | '{' | '}');
    let opens = |one: &str| one.chars().all(|one| one == '(' || one == '*' || one.is_whitespace());
    let Some(between) = text.get(from.min(to)..from.max(to)) else { return Distance::Near };
    if from < to && opens(between) {
        return Distance::None;
    } else if between.contains(ends) {
        return Distance::Far;
    }
    // `*(int *)x += 1` stands where the sign does
    let sign = text[from.max(to)..].trim_start_matches(['+', '-', '*', '/', '%', '&', '|', '^', '<', '>']);
    let is_first = || text[..to].rsplit(ends).next().is_some_and(opens);
    if to < from && sign.starts_with('=') && !sign.starts_with("==") && is_first() { Distance::None } else { Distance::Near }
}

/// `%0 = load i32, ptr %x, align 1, !dbg !21, !tbaa !7`: the number behind `!dbg`.
fn note(line: &str) -> &str {
    line.split_once(", !dbg ").map_or("", |one| one.1.split(',').next().unwrap_or(""))
}

/// The place of something with this type has to be a multiple of this.
fn wants(ty: &str) -> Option<u64> {
    match ty {
        "half" | "bfloat" => Some(2),
        "float" => Some(4),
        "double" | "ptr" => Some(8),
        "x86_fp80" | "fp128" => Some(16),
        _ => match ty.strip_prefix('<').and_then(|one| one.strip_suffix('>')).and_then(|one| one.split_once(" x ")) {
            Some((count, one)) => wants(one).and_then(|one| count.trim().parse::<u64>().ok()?.checked_mul(one)?.checked_next_power_of_two()),
            None => ty.strip_prefix('i').and_then(|one| one.parse::<u64>().ok()).map(|one| one.div_ceil(8).next_power_of_two().min(16)),
        },
    }
}

/// `i32 %x`, `<4 x float> %x`: the type in front.
fn ahead(text: &str) -> &str {
    let mut depth = 0;
    let end = text.bytes().position(|one| {
        depth += matches!(one, b'<' | b'[' | b'{') as i32 - matches!(one, b'>' | b']' | b'}') as i32;
        one == b' ' && depth == 0
    });
    &text[..end.unwrap_or(text.len())]
}

/// The number behind the last `align`.
fn align(line: &str) -> Option<u64> {
    let rest = line.rsplit_once(", align ")?.1;
    rest[..rest.find(|one: char| !one.is_ascii_digit()).unwrap_or(rest.len())].parse().ok()
}

/// `inbounds nuw %struct.a, ptr %p, i32 0, i32 1` or the same in brackets: the type, where it begins, and which part.
fn step(text: &str) -> Option<(&str, &str, Vec<&str>)> {
    let text = ["inbounds ", "nusw ", "nuw "].iter().fold(text, |text, one| text.strip_prefix(one).unwrap_or(text));
    let all = parts(text.strip_prefix('(').unwrap_or(text));
    Some((all.first()?, all.get(1)?.strip_prefix("ptr ")?, all[2..].iter().copied().take_while(|one| one.starts_with('i')).collect()))
}

/// What stands in front of `/* .. */` and behind it, if there's one outside of texts.
fn remark(line: &str) -> Option<(&str, &str)> {
    let (begin, mut from) = (line.find("/*")?, 0);
    while let Some(at) = line[from..].find('"').map(|at| from + at).filter(|at| *at < begin) {
        from = at + 1 + line[at + 1..].find('"')? + 1;
    }
    let end = from.max(begin);
    (end == begin).then(|| Some((&line[..begin], line[begin..].split_once("*/")?.1)))?
}

/// The first word in this line that isn't known.
fn unknown(line: &str) -> Option<&str> {
    static WORDS: LazyLock<FxHashSet<&[u8]>> = LazyLock::new(|| KNOWN.split_whitespace().map(str::as_bytes).collect());
    let text = line.as_bytes();
    let is_name = |one: &u8| one.is_ascii_alphanumeric() || matches!(one, b'_' | b'.' | b'$' | b'-') || *one >= 128;
    let over = |from: usize| from + text[from..].iter().take_while(|one| is_name(one)).count();
    // A text begins at this place. Inside of it, a quote is written as `\22`
    let behind = |from: usize| memchr::memchr(b'"', &text[from + 1..]).map_or(text.len(), |one| from + one + 2);
    if text.first().is_some_and(|one| is_name(one) || *one == b'"') {
        // `for.cond:    ; preds = %entry` is a place in a function
        let end = if text[0] == b'"' { behind(0) } else { over(0) };
        if text.get(end) == Some(&b':') {
            return None;
        }
    }
    let mut at = 0;
    while let Some(&one) = text.get(at) {
        match one {
            b'"' => at = behind(at),
            // The name of something: `%x`, `@f`, `!dbg`, `#5`, `$group`
            b'%' | b'@' | b'!' | b'#' | b'$' => at = if text.get(at + 1) == Some(&b'"') { behind(at + 1) } else { over(at + 1) },
            b';' => return None,
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let end = over(at);
                let word = &text[at..end];
                // `i32`, and `f0x3DCCCCCD`
                let is_number = |rest: &[u8], is_one: fn(&u8) -> bool| !rest.is_empty() && rest.iter().all(is_one);
                let is_known = WORDS.contains(word) || word.strip_prefix(b"i").is_some_and(|one| is_number(one, u8::is_ascii_digit)) || word.strip_prefix(b"f0x").is_some_and(|one| is_number(one, u8::is_ascii_hexdigit));
                if !is_known {
                    return Some(&line[at..end]);
                }
                at = end;
            }
            // `-1`, `1.5e+00`, `0xK3FFF8000000000000000`, but in `+inf` the word counts
            b'0'..=b'9' => at = over(at),
            _ => at += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(ir: &str, version: u32) -> Result<Cow<'_, str>, String> {
        super::plain(ir, version, &Casts::NONE).map(|one| one.0)
    }

    #[test]
    fn later_ones_say_it_in_another_way() {
        let of = |line: &str| plain(line, 23).map(Cow::into_owned);
        let same = "  %0 = getelementptr inbounds %struct.a, ptr %p, i32 0, i32 1, !dbg !5\n";
        assert!(matches!(plain(same, 23), Ok(Cow::Borrowed(_))));
        assert_eq!(of("  %0 = getelementptr inbounds nuw %struct.a, ptr %p, i32 0, i32 1, !dbg !5\n").as_deref(), Ok(same));
        assert_eq!(of("  store i32 1, ptr getelementptr inbounds nuw (i8, ptr getelementptr nusw nuw (i8, ptr @a, i64 4), i64 4), align 4").as_deref(), Ok("  store i32 1, ptr getelementptr inbounds (i8, ptr getelementptr (i8, ptr @a, i64 4), i64 4), align 4"));
        assert_eq!(of("  %1 = add nuw i32 %a, 1").as_deref(), Ok("  %1 = add nuw i32 %a, 1"));
        assert_eq!(of("  %2 = call i1 @llvm.is.fpclass.f64(double %1, /* (nan) */ i32 3), !dbg !9").as_deref(), Ok("  %2 = call i1 @llvm.is.fpclass.f64(double %1, i32 3), !dbg !9"));
        assert_eq!(of("@a = constant [5 x i8] c\"/* */\"").as_deref(), Ok("@a = constant [5 x i8] c\"/* */\""));
        assert_eq!(
            of("module asm(target_features: \"+sse\", target_cpu: \"x86-64\")\n    \".globl other\"\n    \"/* x */\"\n\ndefine i32 @f() {\n  ret i32 1\n}\n").as_deref(),
            Ok("module asm \".globl other\"\nmodule asm \"/* x */\"\n\ndefine i32 @f() {\n  ret i32 1\n}\n")
        );
        for (new, old) in [
            ("double +qnan, double -qnan, double +nan(0x1), double +snan(0x1), double -snan(0x5), double +inf, double -inf, double 1.5e+30", "double 0x7FF8000000000000, double 0xFFF8000000000000, double 0x7FF8000000000001, double 0x7FF0000000000001, double 0xFFF0000000000005, double 0x7FF0000000000000, double 0xFFF0000000000000, double 1.5e+30"),
            ("float +nan(0x1), float -snan(0x5), float -inf, float -1.5e+30", "float 0x7FF8000020000000, float 0xFFF00000A0000000, float 0xFFF0000000000000, float -1.5e+30"),
            ("  %1 = fcmp olt double %0, -inf, !dbg !5", "  %1 = fcmp olt double %0, 0xFFF0000000000000, !dbg !5"),
            ("x86_fp80 1.5e+30, x86_fp80 1.5e-30", "x86_fp80 1.5e30, x86_fp80 1.5e-30"), ("  store bfloat 1.500000e+00, ptr %h, align 2", "  store bfloat 1.500000e00, ptr %h, align 2"),
        ] {
            assert_eq!(of(new).as_deref(), Ok(old));
        }
    }

    #[test]
    fn a_question_in_one_number_becomes_steps() {
        let place = "ptrtoint (ptr getelementptr inbounds ([3 x i32], ptr @table, i64 0, i64 1) to i64)";
        let line = |place: &str| format!("  br i1 icmp eq (i64 and (i64 {place}, i64 3), i64 0), label %cont, label %trap, !dbg !21, !nosanitize !9\n");
        let steps = "  %holds.4.d = and i64 PLACE, 3, !dbg !21, !nosanitize !9\n  %holds.4.e = icmp eq i64 %holds.4.d, 0, !dbg !21, !nosanitize !9\n  br i1 %holds.4.e, label %cont, label %trap, !dbg !21, !nosanitize !9\n";
        for place in [place, "ptrtoint (ptr getelementptr inbounds (%struct.s, ptr @\"gr\\C3\\B6\\C3\\9Fe\", i32 0, i32 1) to i64)"] {
            assert_eq!(plain(&format!("a:\n\n{}", line(place)), 17).as_deref(), Ok(&*format!("a:\n\n{}", steps.replace("PLACE", place))));
        }
        // A name can have anything in it
        let odd = line("ptrtoint (ptr @\"x, i64 3), i64 0), label %cont\" to i64)");
        assert!(matches!(plain(&odd, 17), Ok(Cow::Borrowed(_))));
    }

    #[test]
    fn a_list_without_a_name_is_constant() {
        let old = "@constinit.1 = private global [2 x i64] [i64 1, i64 2], align 8\n";
        assert_eq!(plain(old, 16).as_deref(), Ok(&*old.replace("global", "constant")));
        // and this one is somebody's
        assert!(matches!(plain("@constinit = internal global i32 1, align 4\n", 16), Ok(Cow::Borrowed(_))));
    }

    /// What gets asked for in `lines`, and the lines where nobody knows. `>` in the source is where the line stands that reads or writes, `^` is a cast that clang warns about. Neither of them is a part of it, so `->` has only its first half here.
    fn odd(version: u32, source: &str, lines: &str) -> (usize, usize) {
        let at = |sign: char| source.find(sign).map(|at| {
            let before = source[..at].replace(['>', '^'], "");
            (before.matches('\n').count() as u32 + 1, before.rsplit('\n').next().unwrap().len() as u32 + 1)
        });
        let ((line, column), text) = (at('>').unwrap(), source.replace(['>', '^'], ""));
        let casts = Casts { all: at('^').map(|(line, column)| Cast { file: "/p/a.c".into(), line, column }).into_iter().collect(), text: &|one| (one == Path::new("/p/a.c")).then(|| text.clone()) };
        let types = "%struct.p = type <{ i8, i32 }>\n%struct.o = type { %struct.p, i32 }\n@g = global [8 x i8] zeroinitializer, align 1\n@p = global %struct.o zeroinitializer, align 1\n";
        let notes = format!("!21 = !DILocation(line: {line}, column: {column}, scope: !11)\n!11 = distinct !DILexicalBlock(scope: !10, file: !1, line: 1)\n!10 = distinct !DISubprogram(name: \"f\", scope: !9, file: !9, line: 1)\n!1 = !DIFile(filename: \"b/../a.c\", directory: \"/p\")\n!9 = !DIFile(filename: \"other.c\", directory: \"/p\")\n");
        let ir = format!("{types}define i32 @f(ptr %q) {{\n{lines}\n}}\n{notes}");
        let (new, doubts) = super::plain(&ir, version, &casts).unwrap();
        assert!(doubts.iter().all(|one| *one == ("/p/a.c".into(), line)), "{doubts:?}");
        (new.matches("@llvm.assume(i1 %").count(), doubts.len())
    }

    #[test]
    fn an_odd_place_is_asked_for() {
        const B: &str = "  %b = alloca [8 x i8], align 1\n  %x = getelementptr inbounds i8, ptr %b, i64 1, !dbg !21\n";
        let load = |what: &str| format!("{B}  %0 = load {what}, !dbg !21, !tbaa !7");
        let forced = "return >*^(int *)(b + 1);";
        for (what, right) in [
            ("i32, ptr %x, align 1", 1), ("i32, ptr %x, align 4", 0), ("i8, ptr %x, align 1", 0), ("i32, ptr getelementptr inbounds (i8, ptr @g, i64 1), align 1", 1), ("<4 x float>, ptr %x, align 8", 1), ("<2 x i8>, ptr %x, align 2", 0),
            ("i128, ptr %x, align 8", 0), ("x86_fp80, ptr %x, align 8", 1), ("half, ptr %x, align 1", 1), ("atomic i32, ptr %x unordered, align 1", 1), ("volatile double, ptr %x, align 4", 1),
        ] {
            // Before version 22, clang says so as well if nobody has taken an address by `&`
            assert_eq!([22, 18].map(|version| odd(version, forced, &load(what))), [(right, 0); 2], "{what}");
        }
        assert_eq!(odd(22, forced, &format!("{B}  store i32 4, ptr %x, align 2, !dbg !21, !tbaa !7")), (1, 0));
        // clang's own
        assert_eq!(odd(22, forced, &format!("{B}  %0 = load i32, ptr %x, align 1, !dbg !21")), (0, 0));
        // In a struct with something packed in it
        assert_eq!(odd(22, forced, "  %o = alloca %struct.o, align 4\n  %x = getelementptr inbounds i8, ptr %o, i64 1, !dbg !21\n  %0 = load i32, ptr %x, align 1, !dbg !21, !tbaa !7"), (1, 0));
        // Only a step on the way there stands beside the cast
        let store = "  %b = alloca [8 x i8], align 1\n  %x = getelementptr inbounds i8, ptr %b, i64 1, !dbg !21\n  store i32 1, ptr %x, align 1, !dbg !5, !tbaa !7";
        assert_eq!(odd(22, ">*^(int *)(b + 1) += 1;", store), (1, 0));
    }

    #[test]
    fn where_a_cast_stands() {
        let lines = "  %0 = load i32, ptr getelementptr inbounds (i8, ptr @g, i64 1), align 1, !dbg !21, !tbaa !7";
        for (source, right) in [
            (">*^(int *)(g + 1)", (1, 0)), (">(^(int *)(g + 1))[1]", (1, 0)), (">*((^(int *)(g + 1)) + 1)", (1, 0)), ("x = >*\n  ^(int *)\n(g + 1)", (1, 0)),
            // Who says so in the type, also in front of the one that doesn't
            (">*(any_int *)(g + 1)", (0, 0)), ("((struct p *)(g + 1))->>v", (0, 0)), ("a = *^(int *)c; b = >*(any_int *)(g + 1);", (0, 0)), ("a(*^(int *)c); } int f(void) { return >*(any_int *)(g + 1);", (0, 0)),
            // Written to, and that stands where the sign does
            ("*^(int *)(g + 1) >= 1;", (1, 0)), ("x;\n *^(int *)(g + 1) >+= 1;", (1, 0)), ("*^(int *)(g + 1) ><<= 1;", (1, 0)), ("if (y) *^(int *)(g + 1) >= 1;", (0, 1)), ("*^(int *)c = >*(any_int *)(g + 1);", (0, 1)), ("*^(int *)c >== x", (0, 1)),
            // Nobody can tell which one it is
            ("*^(int *)c + ((struct p *)(g + 1))->>v", (0, 1)), ("(*^(struct q *)(g + 1)).>v", (0, 1)), (">*(any_int *)^(int *)(g + 1)", (0, 1)), ("f(>*(any_int *)(g + 1), *^(int *)c)", (0, 1)),
        ] {
            assert_eq!(odd(22, source, lines), right, "{source}");
            // Those before only need to hear about the sure ones
            assert_eq!(odd(18, source, lines), (right.0, 0), "{source}");
        }
        // It all comes out of one macro
        let casts = Casts { all: vec![Cast { file: "/p/a.c".into(), line: 3, column: 9 }], text: &|_| None };
        let ir = format!("@g = global [8 x i8] zeroinitializer, align 1\ndefine i32 @f() {{\n{lines}\n}}\n!21 = !DILocation(line: 3, column: 9, scope: !10)\n!10 = distinct !DISubprogram(name: \"f\", file: !1)\n!1 = !DIFile(filename: \"/p/a.c\", directory: \"/q\")\n");
        assert!(super::plain(&ir, 22, &casts).is_ok_and(|one| one.0.contains("@llvm.assume(i1 %holds.1.c)") && one.1.is_empty()));
        assert_eq!(super::plain(&ir.replace("line: 3,", "line: 4,"), 22, &casts).unwrap().1, [("/p/a.c".into(), 4)]);
        // or through a struct that may be packed
        let ir = ir.replace("getelementptr inbounds (i8, ptr @g, i64 1)", "getelementptr inbounds ({ i32 }, ptr getelementptr inbounds (i8, ptr @g, i64 1), i32 0, i32 0)");
        assert!(super::plain(&ir, 22, &casts).is_ok_and(|one| !one.0.contains("@llvm.assume") && one.1 == [("/p/a.c".into(), 3)]));
    }

    /// Even if such a cast stands in the same expression, a part of a struct gets read as what it is.
    #[test]
    fn not_every_odd_place_comes_from_a_cast() {
        let of_struct = "  %p = alloca %struct.p, align 1\n  %x = getelementptr inbounds %struct.p, ptr %p, i32 0, i32 1, !dbg !21\n  %0 = load i32, ptr %x, align 1, !dbg !21, !tbaa !7";
        for lines in [of_struct, "  %0 = load i32, ptr %q, align 1, !dbg !21, !tbaa !7", "  %0 = load i8, ptr getelementptr inbounds (i8, ptr @g, i64 1), align 1, !dbg !21, !tbaa !7"] {
            assert_eq!(odd(22, "return *^(int *)c + p.>v;", lines), (0, 0), "{lines}");
        }
    }

    #[test]
    fn a_new_word_is_never_skipped() {
        for fine in [
            "; Function Attrs: brandnew\n", "@\"größe\" = internal global i32 9, align 4, !dbg !0\n", "declare void @llvm.brandnew(ptr captures(none), i32 immarg) #2\n", "brandnew.end:    ; preds = %brandnew\n", "\"odd name\":\n",
            "  %brandnew = fcmp ogt double %brandnew, +inf, !brandnew !5\n", "  store float f0x3DCCCCCD, ptr %x, align 4\n", "  store float -1.5e+00, ptr %x, align 4\n", "!5 = !DIBrandnew(brandnew: 1)\n", "attributes #0 = { nounwind \"brandnew\"=\"brandnew\" }\n",
            "  call void asm sideeffect \"brandnew\", \"~{memory}\"(), !srcloc !5\n", "@a = constant [2 x i8] c\"\\22\\5C\", align 1\n", "  #dbg_declare(ptr %x, !5, !DIExpression(), !6)\n",
        ] {
            assert!(plain(fine, 23).is_ok(), "{fine} {:?}", plain(fine, 23));
        }
        for odd in [
            "  %0 = load brandnew i32, ptr %x, align 4\n", "  %0 = brandnew i32 %x\n", "  call void @f(ptr brandnew %x)\n", "attributes #0 = { nounwind brandnew }\n", "declare brandnew void @f()\n", "brandnew asm \"x\"\n", "@a = brandnew global i32 1\n",
            "  store float +brandnew, ptr %x\n", "  %0 = add brandnew(3) i32 %x, 1\n", "  store float f0xbrandnew, ptr %x\n",
        ] {
            assert!(plain(odd, 23).is_err_and(|one| one.contains("brandnew") && one.contains(odd.trim())), "{odd}");
        }
    }
}
