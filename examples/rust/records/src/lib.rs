//! Everyday library patterns: parsing, Option/Result chains, RefCell counters, OnceLock/LazyLock,
//! buffered file reading, lifetime where-clauses, and common value/effect mistakes.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::str::FromStr;
use std::sync::{LazyLock, OnceLock};

pub type Percent = u8; // holds: 0..=100

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub bucket: u8,
    pub weight: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EntryError {
    Format,
    Range,
}

impl FromStr for Entry {
    type Err = EntryError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (b, w) = s.split_once(':').ok_or(EntryError::Format)?;
        let bucket: u8 = b.trim().parse().map_err(|_| EntryError::Format)?;
        let weight: u8 = w.trim().parse().map_err(|_| EntryError::Format)?;
        if bucket == 0 || bucket > 12 || weight > 100 {
            return Err(EntryError::Range);
        }
        Ok(Entry { bucket, weight })
    }
}

pub fn accept_bucket(bucket: u8 /* holds: 1..=12 */) -> u8 {
    bucket
}

pub fn accept_percent(pct: Percent) -> u8 {
    pct
}

// holds: gives 0..=100
pub fn share_ok(part: u32, whole: u32) -> u8 {
    if whole == 0 {
        return 0;
    }
    ((part.min(whole) as u64 * 100) / whole as u64) as u8
}

// Mistake: if part > whole, result can exceed 100 (or wrap on u8 cast)
// holds: gives 0..=100
pub fn share_wrong(part: u32, whole: u32) -> u8 {
    if whole == 0 {
        return 0;
    }
    ((part as u64 * 100) / whole as u64) as u8
}

// holds: uses nothing
pub fn parse_and_route_ok(line: &str) -> Result<u8, EntryError> {
    let e: Entry = line.parse()?;
    Ok(accept_bucket(e.bucket))
}

// Mistake: forgets to bound raw bucket before accept_bucket
pub fn raw_bucket_wrong(b: u8) -> u8 {
    accept_bucket(b % 13)
}

// holds: gives 0..=100
pub fn refcell_counter_ok(steps: &[u8]) -> u8 {
    let acc = RefCell::new(0u8);
    for &s in steps {
        let mut guard = acc.borrow_mut();
        *guard = guard.saturating_add(s).min(100);
    }
    acc.into_inner()
}

// Mistake: RefCell accumulator can exceed 100
// holds: gives 0..=100
pub fn refcell_counter_wrong(a: u8, b: u8) -> u8 {
    let acc = RefCell::new(a);
    let next = acc.borrow().saturating_add(b);
    *acc.borrow_mut() = next;
    acc.into_inner()
}

// Lifetime where-clause on an impl with a pattern limit
pub struct SlicePair<'a, 'b>(&'a [u8], &'b [u8]);

impl<'a, 'b> SlicePair<'a, 'b>
where
    'b: 'a,
{
    pub fn pick_ok(&self, idx: Option<u8> /* holds: Some(0..=9) | None */) -> u8 {
        match idx {
            Some(i) => self.0.get(i as usize).copied().unwrap_or(0),
            None => self.1.first().copied().unwrap_or(0),
        }
    }
}

pub fn use_slice_pair_ok(a: &[u8], b: &[u8], n: u8) -> u8 {
    SlicePair(a, b).pick_ok(Some(n % 10))
}

pub fn use_slice_pair_wrong(a: &[u8], b: &[u8], n: u8) -> u8 {
    SlicePair(a, b).pick_ok(Some(n % 11))
}

// Option / Result chains with type alias limit
pub fn parse_percent_ok(raw: Option<u8>) -> u8 {
    match raw.filter(|&v| v <= 100) {
        Some(v) => accept_percent(v),
        None => 0,
    }
}

pub fn parse_percent_wrong(raw: Option<u8>) -> u8 {
    match raw {
        Some(v) => accept_percent(v),
        None => 0,
    }
}

// Collections aggregation
// holds: uses nothing
pub fn tally_buckets(entries: &[Entry]) -> BTreeMap<u8, u32> {
    let mut map = BTreeMap::new();
    for e in entries {
        *map.entry(e.bucket).or_insert(0) += e.weight as u32;
    }
    map
}

// LazyLock and OnceLock effects
static DEFAULT_WEIGHTS: LazyLock<Vec<u8>> = LazyLock::new(|| vec![10, 20, 30]);
static CONFIG_HOME: OnceLock<Option<String>> = OnceLock::new();

// holds: uses nothing
pub fn default_weight_sum() -> u32 {
    DEFAULT_WEIGHTS.iter().map(|&w| w as u32).sum()
}

// holds: uses environment
pub fn cached_home_len() -> usize {
    CONFIG_HOME.get_or_init(|| std::env::var("HOME").ok()).as_ref().map_or(0, String::len)
}

// Mistake: promises uses nothing, reads env via OnceLock
// holds: uses nothing
pub fn cached_home_broken() -> usize {
    cached_home_len()
}

// Buffered file reading
// holds: uses files
pub fn count_valid_lines(path: &Path) -> std::io::Result<usize> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut ok = 0;
    for line in reader.lines() {
        if line?.parse::<Entry>().is_ok() {
            ok += 1;
        }
    }
    Ok(ok)
}

// Drop that writes a file on cleanup
struct AuditFile(&'static str);
impl Drop for AuditFile {
    fn drop(&mut self) {
        let _ = std::fs::write(self.0, b"done");
    }
}

// holds: uses files
pub fn with_audit_ok(x: u8) -> u8 {
    let _guard = AuditFile("/tmp/holds_audit_unused");
    x.wrapping_add(1)
}

// Mistake: promises uses nothing, Drop writes a file
// holds: uses nothing
pub fn with_audit_broken(x: u8) -> u8 {
    let _guard = AuditFile("/tmp/holds_audit_unused");
    x.wrapping_add(1)
}

// catch_unwind + panicking() in Drop (false-broken regression guard)
struct QuietOnPanic;
impl Drop for QuietOnPanic {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            println!("normal drop");
        }
    }
}

// holds: uses nothing
pub fn drop_during_panic() {
    let _g = QuietOnPanic;
    panic!("aborting");
}

// holds: uses prints
pub fn drop_normal() {
    let _g = QuietOnPanic;
}
