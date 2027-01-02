"""Small projects on the packages that other packages use most, as far as cargo has them on this machine. Nearly every real project has some of them, and they bring along what small tests
don't have: build scripts that ask the compiler what it can do, derives, macros of other crates, and code for many kinds. And small projects whose functions come from a macro, each in
another way. Whatever one version of the program says about all these, the next one has to say as well: no error that wasn't there, and no answer less.
usage: packages.py OLD-HOLDS HOLDS [packages | macro | NAME | FOLDER..]     Nothing: all of them. A name needn't be whole (`macro-static`), and a folder is a project of its own, such
as the source of a package. JOBS=3, SECONDS_MOST=250
Ends with 1 if there's an error, an answer less, or one that says the opposite. What's only different gets printed: somebody has to look at it."""
import collections, glob, json, os, re, shutil, subprocess, sys, time, moment
from concurrent.futures import ThreadPoolExecutor

MONTH = "pub fn days(m: u32 /* holds: 1..=12 */) -> u32 /* holds: 28..=31 */ { if m == 2 { 28 } else { 31 } }\n"
MACRO = ("[package]\nname = \"mac\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lib]\nproc-macro = true\n[dependencies]\n", "mac = { path = \"mac\" }\n")
# The name, what stands below `[dependencies]`, and `src/lib.rs`, or several files
ALL = {
    "chrono": ("chrono = \"0.4\"\n", MONTH + """use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
// holds: uses nothing
pub fn is_valid(y: i32, m: u32, d: u32) -> bool { NaiveDate::from_ymd_opt(y, m, d).is_some() }
pub fn of(d: NaiveDate) -> u32 { days(d.month()) }
pub fn of_wrong() -> u32 { days(13) }
// holds: uses clock
pub fn now() -> i32 { Utc::now().year() }
// holds: uses nothing
pub fn later(d: NaiveDate) -> Option<NaiveDate> { d.checked_add_signed(Duration::days(1)) }
pub fn shown(d: DateTime<Utc>) -> String { d.format("%Y").to_string() }
pub fn at(s: i64) -> Option<DateTime<Utc>> { Utc.timestamp_opt(s, 0).single() }
"""),
    "num-traits": ("num-traits = \"0.2\"\n", MONTH + """use num_traits::{Bounded, CheckedAdd, FromPrimitive, Num, ToPrimitive, Zero};
// holds: uses nothing
pub fn sum<T: Num + Copy>(all: &[T]) -> T { all.iter().fold(T::zero(), |a, b| a + *b) }
// holds: uses nothing
pub fn sum_of(all: &[u32]) -> u32 { sum(all) }
// holds: uses nothing
pub fn add(a: u8, b: u8) -> Option<u8> { CheckedAdd::checked_add(&a, &b) }
pub fn small(a: u64) -> u8 { a.to_u8().unwrap_or(u8::max_value()) }
pub fn none() -> bool { u32::zero().is_zero() && u8::from_i32(300).is_none() }
pub fn of(a: u64) -> u32 { a.to_u32().filter(|m| (1..=12).contains(m)).map_or(0, days) }
"""),
    "num-bigint": ("num-bigint = \"0.4\"\nnum-integer = \"0.1\"\n", """use num_bigint::{BigInt, BigUint};
use num_integer::Integer;
pub fn big(n: u32) -> BigUint { (1..=n).fold(BigUint::from(1u8), |a, b| a * b) }
// holds: uses nothing
pub fn common(a: u32, b: u32) -> u32 { a.gcd(&b) }
pub fn read(text: &str) -> Option<BigInt> { text.parse().ok() }
// holds: uses nothing
pub fn even(a: u32) -> bool { a.is_even() }
"""),
    "serde": ("serde = { version = \"1\", features = [\"derive\"] }\nserde_json = \"1\"\n", MONTH + """use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Day { pub year: i32, pub month: u32, #[serde(default)] pub note: Option<String>, #[serde(skip)] pub hidden: u8 }
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape { Round { size: f64 }, Square(Side), Nothing }
#[derive(Serialize, Deserialize, Debug)]
pub struct Side { pub size: f64 }
pub fn read(text: &str) -> Result<Day, serde_json::Error> { serde_json::from_str(text) }
// holds: uses nothing
pub fn write(day: &Day) -> Option<String> { serde_json::to_string(day).ok() }
pub fn shape(text: &str) -> Option<Shape> { serde_json::from_str(text).ok() }
pub fn of(day: &Day) -> u32 { if (1..=12).contains(&day.month) { days(day.month) } else { 0 } }
pub fn of_wrong() -> u32 { days(Day::default().month) }
pub fn size(text: &str) -> Option<u64> { serde_json::from_str::<serde_json::Value>(text).ok()?["size"].as_u64() }
"""),
    "thiserror": ("thiserror = \"2\"\n", """use thiserror::Error;
#[derive(Error, Debug)]
pub enum Fault {
    #[error("there's no {0}")] None(String),
    #[error("it can't be read")] Read(#[from] std::io::Error),
    #[error("{month} is no month")] Month { month: u8 },
    #[error(transparent)] Number(#[from] std::num::ParseIntError),
}
pub fn load(path: &str) -> Result<u8, Fault> { Ok(std::fs::read_to_string(path)?.trim().parse()?) }
// holds: uses nothing
pub fn check(month: u8) -> Result<u8, Fault> { if month > 12 { Err(Fault::Month { month }) } else { Ok(month) } }
pub fn shown(fault: &Fault) -> String { fault.to_string() }
"""),
    "thiserror-1": ("thiserror = \"1\"\nanyhow = \"1\"\n", """use anyhow::{bail, Context, Result};
#[derive(thiserror::Error, Debug)]
#[error("too much: {0}")]
pub struct TooMuch(pub u32);
pub fn load(path: &str) -> Result<u32> { let all = std::fs::read_to_string(path).with_context(|| format!("no {path}"))?; Ok(all.trim().parse()?) }
// holds: uses nothing
pub fn check(a: u32) -> std::result::Result<u32, TooMuch> { if a > 9 { Err(TooMuch(a)) } else { Ok(a) } }
pub fn either(a: u32) -> Result<u32> { if a == 3 { bail!("not {a}") } Ok(check(a)?) }
"""),
    "syn": ("", {"Cargo.toml": MACRO[1], "mac/Cargo.toml": MACRO[0] + "syn = { version = \"2\", features = [\"full\"] }\nquote = \"1\"\nproc-macro2 = \"1\"\n", "mac/src/lib.rs": """use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, ItemFn};
#[proc_macro_derive(Count)]
pub fn count(all: TokenStream) -> TokenStream {
    let one = parse_macro_input!(all as DeriveInput);
    let (name, count) = (&one.ident, match &one.data { Data::Struct(one) => one.fields.len(), Data::Enum(one) => one.variants.len(), _ => 0 });
    quote! { impl #name { pub fn count() -> usize { #count } pub fn shown() -> String { format!("{}", stringify!(#name)) } } }.into()
}
#[proc_macro_attribute]
pub fn loud(_: TokenStream, all: TokenStream) -> TokenStream {
    let one = parse_macro_input!(all as ItemFn);
    let (head, body, name) = (&one.sig, &one.block, one.sig.ident.to_string());
    quote! { pub #head { println!("{}", #name); #body } }.into()
}
#[proc_macro]
pub fn make(all: TokenStream) -> TokenStream {
    let name = parse_macro_input!(all as syn::Ident);
    quote! { pub fn #name() -> u32 { crate::days(13) } }.into()
}
""", "src/lib.rs": MONTH + """#[derive(mac::Count)]
pub struct Two { pub a: u8, pub b: u8 }
#[derive(mac::Count)]
pub enum Three { A, B, C }
pub fn both() -> usize { Two::count() + Three::count() }
#[mac::loud]
pub fn says() -> u8 { 1 }
mac::make!(made);
// holds: uses nothing
pub fn calm() -> usize { Two::count() }
"""}),
    "syn-itself": ("syn = { version = \"2\", features = [\"full\", \"extra-traits\"] }\nquote = \"1\"\nproc-macro2 = \"1\"\n", """use quote::ToTokens;
pub fn names(text: &str) -> Vec<String> {
    let Ok(all) = syn::parse_file(text) else { return vec![] };
    all.items.iter().filter_map(|one| if let syn::Item::Fn(one) = one { Some(one.sig.ident.to_string()) } else { None }).collect()
}
pub fn shown(text: &str) -> String { syn::parse_str::<syn::Expr>(text).map_or(String::new(), |one| one.to_token_stream().to_string()) }
"""),
    "libc": ("libc = \"0.2\"\n", """// holds: uses nothing
pub fn size() -> usize { std::mem::size_of::<libc::stat>() }
pub fn me() -> i32 { unsafe { libc::getpid() } }
pub fn length(text: &std::ffi::CStr) -> usize { unsafe { libc::strlen(text.as_ptr()) } }
// holds: uses nothing
pub fn ends(status: i32) -> Option<i32> { libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status)) }
"""),
    "clap": ("clap = { version = \"4\", features = [\"derive\"] }\n", MONTH + """use clap::{Args, Parser, Subcommand, ValueEnum};
/// Says something about months.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli { #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=12))] pub month: u32, #[arg(long)] pub loud: bool, #[command(subcommand)] pub what: Option<What> }
#[derive(Subcommand, Debug)]
pub enum What { Show(Show), Count { #[arg(value_enum)] kind: Kind } }
#[derive(Args, Debug)]
pub struct Show { pub files: Vec<std::path::PathBuf> }
#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum Kind { Short, Long }
pub fn parsed() -> Cli { Cli::parse() }
pub fn from(all: &[String]) -> Option<Cli> { Cli::try_parse_from(all).ok() }
pub fn of(cli: &Cli) -> u32 { if (1..=12).contains(&cli.month) { days(cli.month) } else { 0 } }
// holds: uses nothing
pub fn is_long(kind: Kind) -> bool { matches!(kind, Kind::Long) }
"""),
    "clap-plain": ("clap = \"4\"\n", """use clap::{Arg, ArgAction, Command};
pub fn command() -> Command { Command::new("one").arg(Arg::new("loud").long("loud").action(ArgAction::SetTrue)).arg(Arg::new("file")) }
pub fn is_loud(all: &[String]) -> bool { command().try_get_matches_from(all).is_ok_and(|one| one.get_flag("loud")) }
"""),
    "tokio": ("tokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\", \"time\", \"sync\", \"fs\", \"net\", \"io-util\"] }\n", MONTH + """use tokio::sync::{mpsc, Mutex};
use tokio::time::{sleep, timeout, Duration};
pub async fn wait(a: u64) { sleep(Duration::from_millis(a)).await }
pub async fn load(path: &str) -> std::io::Result<String> { tokio::fs::read_to_string(path).await }
pub async fn first(mut from: mpsc::Receiver<u32>) -> u32 { tokio::select! { one = from.recv() => one.unwrap_or(0), _ = sleep(Duration::from_secs(1)) => 0 } }
pub async fn add(all: &Mutex<u32>) { *all.lock().await += 1 }
pub async fn of(m: u32) -> u32 { timeout(Duration::from_secs(1), async { days(m % 12 + 1) }).await.unwrap_or(0) }
pub fn run() -> u32 { tokio::runtime::Builder::new_current_thread().enable_all().build().map_or(0, |one| one.block_on(of(3))) }
// holds: uses nothing
pub fn calm(a: u32) -> u32 { a / 2 }
pub fn spawned() { tokio::spawn(async { wait(1).await }); }
"""),
    "tokio-main": ("tokio = { version = \"1\", features = [\"full\"] }\n", {"src/main.rs": """// holds: uses nothing
fn half(a: u32) -> u32 { a / 2 }
#[tokio::main]
async fn main() { let (to, from) = tokio::sync::oneshot::channel(); tokio::spawn(async move { to.send(half(4)) }); println!("{:?}", from.await); }
"""}),
    "rayon": ("rayon = \"1\"\n", """use rayon::prelude::*;
pub fn sum(all: &[u32]) -> u32 { all.par_iter().map(|one| one / 2).sum() }
"""),
    "regex": ("regex = \"1\"\n", MONTH + """use regex::Regex;
use std::sync::LazyLock;
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\\d{4})-(\\d{2})$").unwrap());
pub fn month(text: &str) -> Option<u32> { DATE.captures(text)?.get(2)?.as_str().parse().ok() }
pub fn of(text: &str) -> u32 { month(text).filter(|m| (1..=12).contains(m)).map_or(0, days) }
pub fn has(text: &str) -> bool { Regex::new("a+b").is_ok_and(|one| one.is_match(text)) }
"""),
    "rand": ("rand = \"0.10\"\n", MONTH + """use rand::{RngExt, SeedableRng, rngs::StdRng, seq::SliceRandom};
pub fn any() -> u32 { days(rand::rng().random_range(1..=12)) }
pub fn fixed(seed: u64) -> u32 { StdRng::seed_from_u64(seed).random_range(0..10) }
pub fn mixed(all: &mut Vec<u32>) { all.shuffle(&mut rand::rng()) }
"""),
    "rand-old": ("rand = \"0.7\"\n", MONTH + """use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};
pub fn any() -> u32 { days(rand::thread_rng().gen_range(1, 13)) }
pub fn fixed(seed: u64) -> u32 { StdRng::seed_from_u64(seed).gen_range(0, 10) }
pub fn mixed(all: &mut Vec<u32>) { all.shuffle(&mut rand::thread_rng()) }
"""),
    "once_cell": ("once_cell = \"1\"\nlazy_static = \"1\"\n", """use once_cell::sync::{Lazy, OnceCell};
static ALL: Lazy<Vec<u32>> = Lazy::new(|| (1..=12).collect());
static ONE: OnceCell<String> = OnceCell::new();
lazy_static::lazy_static! { static ref NAMES: Vec<&'static str> = vec!["a", "b"]; }
pub fn count() -> usize { ALL.len() + NAMES.len() }
pub fn name() -> &'static str { ONE.get_or_init(|| std::env::var("NAME").unwrap_or_default()) }
"""),
    "bitflags": ("bitflags = \"2\"\n", """bitflags::bitflags! { #[derive(Clone, Copy, Debug, PartialEq)] pub struct May: u8 { const READ = 1; const WRITE = 2; const BOTH = Self::READ.bits() | Self::WRITE.bits(); } }
// holds: uses nothing
pub fn can_read(may: May) -> bool { may.contains(May::READ) }
pub fn from(bits: u8) -> Option<May> { May::from_bits(bits) }
"""),
    "log": ("log = \"0.4\"\ntracing = \"0.1\"\n", """pub fn says(a: u32) { log::info!("it's {a}"); tracing::warn!(a, "careful"); }
#[tracing::instrument]
pub fn traced(a: u32) -> u32 { a / 2 }
// holds: uses nothing
pub fn level(a: u8) -> log::Level { if a > 3 { log::Level::Debug } else { log::Level::Error } }
"""),
    "collections": ("itertools = \"0.15\"\nindexmap = \"2\"\nhashbrown = \"*\"\nsmallvec = \"1\"\neither = \"1\"\nbytes = \"1\"\n", MONTH + """use itertools::Itertools;
pub fn sorted(all: &[u32]) -> Vec<u32> { all.iter().copied().sorted().dedup().collect() }
pub fn joined(all: &[u32]) -> String { all.iter().join(", ") }
pub fn counted(all: &[String]) -> indexmap::IndexMap<&str, u32> { let mut found = indexmap::IndexMap::new(); for one in all { *found.entry(one.as_str()).or_insert(0) += 1 } found }
pub fn few(a: u32) -> smallvec::SmallVec<[u32; 4]> { (0..a).collect() }
pub fn fixed() -> smallvec::SmallVec<[u32; 3]> { [1, 2, 3].into_iter().map(days).collect() }
pub fn known(all: &hashbrown::HashMap<u32, u32>, a: u32) -> u32 { all.get(&a).copied().unwrap_or(0) }
pub fn either(a: bool) -> either::Either<u32, String> { if a { either::Left(1) } else { either::Right(String::new()) } }
pub fn part(all: &bytes::Bytes) -> bytes::Bytes { all.slice(..all.len() / 2) }
"""),
    "ids": ("uuid = { version = \"1\", features = [\"v4\"] }\nurl = \"2\"\nsemver = \"1\"\nbase64 = \"*\"\nhex = \"*\"\nsha2 = \"*\"\n", """use sha2::{Digest, Sha256};
pub fn id() -> String { uuid::Uuid::new_v4().to_string() }
pub fn host(text: &str) -> Option<String> { url::Url::parse(text).ok()?.host_str().map(String::from) }
pub fn fits(text: &str) -> bool { semver::Version::parse(text).is_ok_and(|one| one.major == 1) }
pub fn hash(all: &[u8]) -> String { hex::encode(Sha256::digest(all)) }
pub fn nil() -> uuid::Uuid { uuid::Uuid::nil() }
"""),
    "time": ("time = { version = \"0.3\", features = [\"macros\", \"formatting\", \"parsing\"] }\n", MONTH + """use time::{macros::{date, format_description}, Date, OffsetDateTime};
pub fn of(one: Date) -> u32 { days(u32::from(u8::from(one.month()))) }
pub fn begin() -> Date { date!(2020 - 01 - 01) }
pub fn now() -> i32 { OffsetDateTime::now_utc().year() }
pub fn shown(one: Date) -> String { one.format(format_description!("[year]-[month]")).unwrap_or_default() }
"""),
    "parsers": ("nom = \"7\"\nwinnow = \"*\"\ntoml = \"1\"\n", """use nom::{bytes::complete::tag, character::complete::digit1, combinator::map_res, sequence::preceded, IResult};
pub fn number(text: &str) -> IResult<&str, u32> { preceded(tag("n"), map_res(digit1, str::parse))(text) }
pub fn size(text: &str) -> Option<i64> { text.parse::<toml::Table>().ok()?.get("size")?.as_integer() }
"""),
    "threads": ("crossbeam-utils = \"0.8\"\nparking_lot = \"0.12\"\nfutures = \"0.3\"\n", """use parking_lot::{Mutex, RwLock};
static ALL: Mutex<Vec<u32>> = Mutex::new(Vec::new());
pub fn add(a: u32) { ALL.lock().push(a) }
pub fn read(all: &RwLock<u32>) -> u32 { *all.read() }
pub fn both(a: &[u32], b: &[u32]) -> u32 { crossbeam_utils::thread::scope(|s| { let one = s.spawn(|_| a.iter().sum::<u32>()); b.len() as u32 + one.join().unwrap_or(0) }).unwrap_or(0) }
pub fn sent() -> Option<u32> { let (to, from) = futures::channel::oneshot::channel(); to.send(1).ok()?; futures::executor::block_on(from).ok() }
pub async fn two() -> (u32, u32) { futures::join!(async { 1 }, async { 2 }) }
pub fn waited() -> (u32, u32) { futures::executor::block_on(two()) }
"""),
    "system": ("tempfile = \"3\"\nnix = { version = \"*\", features = [\"process\", \"signal\"] }\nrustix = { version = \"1\", features = [\"fs\", \"process\"] }\ndirs = \"*\"\nwalkdir = \"*\"\n", """pub fn made() -> std::io::Result<std::path::PathBuf> { Ok(tempfile::NamedTempFile::new()?.path().into()) }
pub fn me() -> i32 { nix::unistd::getpid().as_raw() }
pub fn me_too() -> i32 { rustix::process::getpid().as_raw_nonzero().get() }
pub fn home() -> Option<std::path::PathBuf> { dirs::home_dir() }
pub fn files(at: &str) -> usize { walkdir::WalkDir::new(at).into_iter().filter_map(Result::ok).count() }
"""),
    "derives": ("derive_more = { version = \"2\", features = [\"full\"] }\nbytemuck = \"1\"\nzerocopy = { version = \"0.8\", features = [\"derive\"] }\npin-project = \"1\"\n", """use derive_more::{Add, Display, From, Into};
#[derive(Add, Display, From, Into, Clone, Copy, PartialEq, Debug)]
#[display("{_0} m")]
pub struct Meters(pub u32);
#[derive(zerocopy::FromBytes, zerocopy::Immutable, zerocopy::KnownLayout)]
#[repr(C)]
pub struct Head { pub kind: u8, pub size: [u8; 2] }
#[pin_project::pin_project]
pub struct Waits<F> { #[pin] pub inner: F, pub count: u32 }
pub fn both(a: Meters, b: Meters) -> Meters { a + b }
pub fn shown(a: Meters) -> String { a.to_string() }
pub fn bytes(all: &[u32]) -> &[u8] { bytemuck::cast_slice(all) }
pub fn head(all: &[u8]) -> Option<&Head> { zerocopy::FromBytes::ref_from_prefix(all).ok().map(|one: (&Head, &[u8])| one.0) }
"""),
    "web": ("http = \"1\"\nhyper = { version = \"1\", features = [\"http1\", \"server\"] }\ntower = { version = \"0.5\", features = [\"util\"] }\n", """use http::{Request, Response, StatusCode};
pub fn ask(at: &str) -> Option<Request<()>> { Request::builder().uri(at).header("a", "b").body(()).ok() }
pub fn none() -> Response<String> { let mut one = Response::new(String::new()); *one.status_mut() = StatusCode::NOT_FOUND; one }
pub async fn served(one: Request<hyper::body::Incoming>) -> Result<Response<String>, std::convert::Infallible> { Ok(Response::new(one.uri().path().to_string())) }
pub async fn half(a: u32) -> Option<u32> { use tower::ServiceExt; tower::service_fn(|a: u32| async move { Ok::<_, ()>(a / 2) }).oneshot(a).await.ok() }
"""),
    "pest": ("pest = \"2\"\npest_derive = \"2\"\n", """#[derive(pest_derive::Parser)]
#[grammar_inline = "number = { ASCII_DIGIT+ }"]
pub struct Numbers;
pub fn reads(text: &str) -> bool { use pest::Parser; Numbers::parse(Rule::number, text).is_ok() }
// holds: uses nothing
pub fn half(a: u32) -> u32 { a / 2 }
"""),
    "autocfg": ("", {"Cargo.toml": "[build-dependencies]\nautocfg = \"1\"\nrustversion = \"1\"\ncfg-if = \"1\"\n", "build.rs": """fn main() {
    let can = autocfg::new();
    for one in ["has_ilog", "has_nothing", "has_kind"] { println!("cargo:rustc-check-cfg=cfg({one})"); }
    can.emit_expression_cfg("8u32.ilog2()", "has_ilog");
    can.emit_path_cfg("std::nothing::AtAll", "has_nothing");
    can.emit_type_cfg("std::num::NonZeroU8", "has_kind");
}
""", "src/lib.rs": """// holds: uses nothing
pub fn first() { #[cfg(not(has_ilog))] println!("wrong") }
// holds: uses nothing
pub fn second() { #[cfg(has_nothing)] println!("wrong") }
// holds: uses nothing
pub fn third() { #[cfg(has_kind)] println!("right, and it breaks its promise") }
"""}),
    # Each of these has a build script that asks the compiler what it can do, and there are some ways to do that
    "scripts": ("ahash = \"0.8\"\ncamino = \"1\"\ncrc32fast = \"1\"\neyre = \"0.6\"\ngeneric-array = \"0.14\"\ngetrandom = \"0.3\"\nhttparse = \"1\"\nindexmap = \"1\"\nlock_api = \"0.4\"\nmemoffset = \"0.9\"\nportable-atomic = \"1\"\ntarget-lexicon = \"0.13\"\ntypeid = \"1\"\n", MONTH + """use generic_array::{GenericArray, typenum::U4};
use portable_atomic::{AtomicU32, Ordering};
// holds: uses nothing
pub fn sum(all: &[u8]) -> u32 { crc32fast::hash(all) }
// holds: uses nothing
pub fn four() -> GenericArray<u8, U4> { GenericArray::default() }
// holds: uses nothing
pub fn first(all: &GenericArray<u8, U4>) -> u8 { all[0] }
pub fn any() -> Option<u32> { getrandom::u32().ok() }
#[repr(C)]
pub struct Both { pub one: u8, pub two: u32 }
// holds: uses nothing
pub fn place() -> usize { memoffset::offset_of!(Both, two) }
pub fn next(a: &AtomicU32) -> u32 { a.fetch_add(1, Ordering::SeqCst) }
pub fn head(text: &[u8]) -> Option<usize> {
    let mut all = [httparse::EMPTY_HEADER; 4];
    httparse::Request::new(&mut all).parse(text).ok().and_then(|one| match one { httparse::Status::Complete(at) => Some(at), httparse::Status::Partial => None })
}
pub fn of_path(path: &camino::Utf8Path) -> u32 { path.as_str().parse().ok().filter(|m| (1..=12).contains(m)).map_or(0, days) }
pub fn wrong(text: &str) -> eyre::Result<u32> { Ok(days(text.parse::<u32>()?)) }
pub fn kept(names: &[&str]) -> usize { let all: indexmap::IndexMap<&str, usize, ahash::RandomState> = names.iter().enumerate().map(|(at, one)| (*one, at)).collect(); all.len() }
pub fn here() -> String { target_lexicon::HOST.to_string() }
// holds: uses nothing
pub fn same<T, U>() -> bool { typeid::of::<T>() == typeid::of::<U>() }
"""),
    "tls": ("rustls = { version = \"0.23\", default-features = false, features = [\"ring\", \"std\"] }\nring = \"0.17\"\n", """use ring::digest;
pub fn sum(all: &[u8]) -> usize { digest::digest(&digest::SHA256, all).as_ref().len() }
pub fn roots() -> rustls::RootCertStore { rustls::RootCertStore::empty() }
pub fn is_empty(all: &rustls::RootCertStore) -> bool { all.is_empty() }
pub fn name(text: &str) -> Option<rustls::pki_types::ServerName<'static>> { rustls::pki_types::ServerName::try_from(text.to_string()).ok() }
"""),
    "text": ("memchr = \"2\"\naho-corasick = \"1\"\nunicode-width = \"0.2\"\nunicode-segmentation = \"1\"\npercent-encoding = \"2\"\nglobset = \"0.4\"\npulldown-cmark = { version = \"0.13\", default-features = false }\nquick-xml = \"*\"\nowo-colors = \"4\"\n", MONTH + """use owo_colors::OwoColorize;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub fn at(text: &[u8]) -> Option<usize> { memchr::memchr(b'a', text) }
pub fn words(text: &str) -> usize { text.unicode_words().count() }
// holds: uses nothing
pub fn wide(text: &str) -> usize { text.width() }
pub fn any(text: &str) -> Option<usize> { aho_corasick::AhoCorasick::new(["a", "b"]).ok()?.find(text).map(|one| one.start()) }
pub fn plain(text: &str) -> Option<String> { percent_encoding::percent_decode_str(text).decode_utf8().ok().map(|one| one.into_owned()) }
pub fn fits(text: &str) -> bool { globset::Glob::new("*.rs").is_ok_and(|one| one.compile_matcher().is_match(text)) }
pub fn parts(text: &str) -> usize { pulldown_cmark::Parser::new(text).count() }
pub fn red(text: &str) -> String { text.red().to_string() }
pub fn tags(text: &str) -> usize { let mut all = quick_xml::Reader::from_str(text); let mut n = 0; while let Ok(one) = all.read_event() { if matches!(one, quick_xml::events::Event::Eof) { break } n += 1; } n }
pub fn of_width(text: &str) -> u32 { days(text.width() as u32) }
"""),
    "graph": ("petgraph = \"0.8\"\nslab = \"0.4\"\nsignal-hook = \"0.3\"\nfoldhash = \"0.2\"\nphf = { version = \"0.11\", features = [\"macros\"] }\n", MONTH + """use petgraph::graph::DiGraph;
use std::sync::{Arc, atomic::AtomicBool};
pub fn order(edges: &[(u32, u32)]) -> Option<Vec<usize>> { let all = DiGraph::<(), ()>::from_edges(edges); petgraph::algo::toposort(&all, None).ok().map(|all| all.into_iter().map(|one| one.index()).collect()) }
pub fn put(all: &mut slab::Slab<u32>, one: u32) -> usize { all.insert(one) }
pub fn first(all: &slab::Slab<u32>) -> u32 { all.get(0).copied().filter(|m| (1..=12).contains(m)).map_or(0, days) }
pub fn first_wrong(all: &slab::Slab<u32>) -> u32 { all.get(0).copied().map_or(0, days) }
pub fn stops(is_over: Arc<AtomicBool>) -> bool { signal_hook::flag::register(15, is_over).is_ok() }
pub fn hashed(all: &[u32]) -> usize { let mut found: std::collections::HashMap<u32, u32, foldhash::fast::FixedState> = Default::default(); all.iter().for_each(|one| { *found.entry(*one).or_default() += 1; }); found.len() }
static LONG: phf::Map<&'static str, u32> = phf::phf_map! { "may" => 31, "june" => 30 };
pub fn long(name: &str) -> Option<u32> { LONG.get(name).copied() }
"""),
}
PACKAGES = list(ALL)
# How a macro gets to `days`. `HERE` is the crate that has it. Each gets used twice, with `3` and with `13`
LIMITED = MONTH.replace("u32", "u8").replace(" /* holds: 28..=31 */", "") + """pub static HANDLER: fn(u8) -> u8 = days;
pub const FIXED: fn(u8) -> u8 = days;
pub static TABLE: [fn(u8) -> u8; 1] = [days];
pub struct Ops { pub run: fn(u8) -> u8 }
pub static OPS: Ops = Ops { run: days };
pub trait Days: Sync { fn of(&self, m: u8) -> u8; }
pub struct One;
impl Days for One { fn of(&self, m: u8 /* holds: 1..=12 */) -> u8 { m } }
impl One { pub fn own(&self, m: u8 /* holds: 1..=12 */) -> u8 { m } }
pub static DAYS: &dyn Days = &One;
pub fn given() -> fn(u8) -> u8 { days }
pub fn through<T: Days>(one: &T, m: u8) -> u8 { one.of(m) }
pub fn helper(m: u8) -> u8 { days(m) }
pub trait Made { fn made(&self) -> u8; }
"""
WAYS = {
    "direct": "HERE::days($value)", "static": "HERE::HANDLER($value)", "const": "HERE::FIXED($value)", "table": "HERE::TABLE[0]($value)", "field": "(HERE::OPS.run)($value)",
    "dyn": "{ use HERE::Days; HERE::DAYS.of($value) }", "method": "HERE::One.own($value)", "given": "HERE::given()($value)", "generic": "HERE::through(&HERE::One, $value)", "helper": "HERE::helper($value)",
    "map": "Some($value).map(HERE::days).unwrap_or(0)", "pointer": "{ let f: fn(u8) -> u8 = HERE::days; f($value) }", "boxed": "{ let f: Box<dyn Fn(u8) -> u8> = Box::new(|m| HERE::days(m)); f($value) }",
    # What the use hands over does it
    "text": ("$value", "HERE::days(VALUE)"), "text-dyn": ("$value", "{ use HERE::Days; HERE::DAYS.of(VALUE) }"), "text-static": ("$value", "HERE::HANDLER(VALUE)"), "name": ("$value(WHICH)", "HERE::days"),
    # What it calls comes in from outside, and only this shape has that
    "param": ("{ use HERE::Days; $name.of($value) }", "VALUE", "param"), "text-param": ("$value", "{ use HERE::Days; NAME.of(VALUE) }", "param"),
    # Nothing has limits, but it matters what it uses
    "prints": "{ if $value > 3 { println!() } 1 }", "calm": "$value / 2",
}
# What the macro writes, and what the use looks like. Somebody else may use that one, too, and the last two stand inside of a function that's in the text
FN = "pub fn $name() -> u8 { BODY }"
SHAPES = {
    "fn": (FN, "USE;"), "mod": ("pub mod $name { pub fn make() -> u8 { BODY } }", "USE;"), "impl": ("pub struct $name; impl $name { pub fn make(&self) -> u8 { BODY } }", "USE;"),
    "trait": ("pub struct $name; impl HERE::Made for $name { fn made(&self) -> u8 { BODY } }", "USE;"), "closure": ("pub static $name: fn() -> u8 = || BODY;", "USE;"),
    "generic": ("pub fn $name<T: Default + Into<u8>>() -> u8 { T::default().into() + BODY }", "USE;\npub fn by_NAME() -> u8 { NAME::<u8>() }"), "async": ("pub async fn $name() -> u8 { BODY }", "USE;"),
    "promise": (FN, "USE;\n// holds: uses nothing\npub fn by_NAME() -> u8 { NAME() }"), "gives": (FN, "USE;\npub fn by_NAME() -> u8 /* holds: 1..=12 */ { NAME() }"),
    "param": ("pub fn $name($name: &dyn HERE::Days) -> u8 { BODY }", "USE;"),
    "c": ("#[no_mangle] pub extern \"C\" fn $name() -> u8 { BODY }", "USE;"), "drop": ("pub struct $name; impl Drop for $name { fn drop(&mut self) { std::hint::black_box(BODY); } }", "USE;\npub fn by_NAME() { drop(NAME) }"),
    "default": ("pub mod $name { pub trait Has { fn make(&self) -> u8 { BODY } } impl Has for u8 {} }", "USE;"), "kind": ("pub struct $name<T>(pub T); impl<T: Copy + Into<u8>> $name<T> { pub fn make(&self) -> u8 { self.0.into() + BODY } }", "USE;\npub fn by_NAME() -> u8 { NAME(0u8).make() }"),
    "two": ("pub fn $name() -> u8 { BODY } pub mod by_it { pub fn calm() -> u8 { 1 } }", "pub mod in_NAME { USE; }"), "wrapped": ("one!($name, $value);", "USE;"),
    "inner": ("{ fn $name() -> u8 { BODY } $name() }", "pub fn NAME() -> u8 { USE }"), "each": ("[1u8].iter().map(|_| BODY).fold(0, |$name, one| one.max($name))", "pub fn NAME() -> u8 { USE }"),
}
# Where `days` is, where the macro stands, and where it's used
PLACES = {"same": ("app", "lib", "lib"), "file": ("app", "macs", "user"), "crate": ("app", "far", "user"), "crate-both": ("far", "far", "user"), "same-far": ("far", "lib", "lib"), "include": ("app", "lib", "user")}


def macros():
    """Three shapes for each way in each place. All of them would be three times as many, and every shape comes to every place anyway."""
    shapes, all = [one for one in SHAPES if one != "param"], {}
    for a, (way, body) in enumerate(WAYS.items()):
        for b, (place, (days, stands, used)) in enumerate(PLACES.items()):
            here = "crate" if days == "app" else "far"
            body_, value, *shape = body if isinstance(body, tuple) else (body, "VALUE")
            for shape in shape or [shapes[(a + 2 * b + c) % len(shapes)] for c in (0, 2, 3)]:
                export = "#[macro_export]\n" if stands == "far" else ""
                write = lambda name, text: f"{export}macro_rules! {name} {{\n  ($name:ident, $value:expr) => {{\n    {text}\n  }};\n}}\n"
                make = write("make", SHAPES[shape][0].replace("one!", "$crate::one!" if export else "one!"))
                make = (write("one", FN) * (shape == "wrapped") + make).replace("BODY", body_).replace("WHICH", "13" if b % 2 else "3").replace("HERE", here)
                use = f"{'far::' if export else ''}make!(NAME, {value.replace('HERE', here)})"
                uses = "".join(SHAPES[shape][1].replace("USE", use).replace("NAME", name).replace("VALUE", number) + "\n" for name, number in (("good", "3"), ("bad", "13")))
                files = {"lib": "", "user": "", "macs": "", "far": ""}
                files["far" if days == "far" else "lib"] = LIMITED
                files[stands] += make
                files[used] += uses
                lib = ("#[macro_use]\nmod macs;\n" if stands == "macs" else "") + (files["lib"] + "include!(\"user.rs\");\n" if place == "include" else "pub mod user;\n" + files["lib"])
                all[f"macro-{way}-{shape}-{place}"] = ("", {
                    "Cargo.toml": "far = { path = \"far\" }\n", "src/lib.rs": lib, "src/user.rs": files["user"], "far/src/lib.rs": files["far"],
                    "far/Cargo.toml": "[package]\nname = \"far\"\nversion = \"0.1.0\"\nedition = \"2021\"\n", **({"src/macs.rs": files["macs"]} if stands == "macs" else {})})
    return all


ALL.update(macros())
HEAD = "[package]\nname = \"user\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n"
DECIDED = ("ok", "mistake", "kept", "broken")
# An error that wasn't there, an answer less, and one that says the opposite now
BAD = ("ERROR", "LESS", "TURNED")


def put(at, name):
    """The project with this name, or a copy of this folder."""
    if name not in ALL:
        shutil.copytree(name, at, ignore=lambda _, all: [one for one in all if one in ("target", "tests", "benches", "examples", ".cargo-checksum.json", "Cargo.lock", ".git")])
        # In most cases, what only its own tests need isn't here, and neither is what somebody has to ask for
        parts = re.split(r"^(?=\[)", open(at + "/Cargo.toml").read(), flags=re.M)
        optional = [one for one in parts if re.match(r"\[(target\..*\.)?dependencies\.", one) and "optional = true" in one]
        text = "".join(one for one in parts if one not in optional and not re.match(r"\[+(target\..*\.)?(dev-dependencies|bench|test|example)\b", one))
        for name in [re.match(r"\[.*dependencies\.([\w-]+)\]", one)[1] for one in optional]:
            text = re.sub(rf'"(dep:)?{name}(\??/[^"]*)?",?', "", text)
        return open(at + "/Cargo.toml", "w").write(text if "[workspace]" in text else text + "\n[workspace]\n")
    needs, files = ALL[name]
    files = dict(files) if isinstance(files, dict) else {"src/lib.rs": files}
    more = needs or files.get("Cargo.toml", "")
    files["Cargo.toml"] = HEAD + ("" if more.startswith("[") else "[dependencies]\n") + more
    for file, text in files.items():
        os.makedirs(os.path.dirname(f"{at}/{file}"), exist_ok=True)
        open(f"{at}/{file}", "w").write(text)


def resolved(at):
    """Does cargo have all that this needs? It takes the newest package that it has, and gives up if that one needs something else that isn't here. An older one may do."""
    host = re.search(r"host: (\S+)", subprocess.run(["rustc", "-vV"], capture_output=True, text=True).stdout)[1]
    registry, file = os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo")) + "/registry/cache", at + "/Cargo.toml"
    text = open(file).read()

    def try_it(text):
        open(file, "w").write(text)
        return subprocess.run(["cargo", "fetch", "--offline", "--target", host], cwd=at, capture_output=True).returncode == 0

    others = [text]
    for line in re.findall(r'^[\w-]+ = .*"[\d.*]+".*$', text, re.M):
        name, wanted = re.match(r'([\w-]+) = .*?"([\d.*]+)"', line).groups()
        here = [re.fullmatch(rf"{name}-([\d.]+)\.crate", os.path.basename(one)) for one in glob.glob(f"{registry}/*/{name}-*.crate")]
        versions = sorted({one[1] for one in here if one}, key=lambda one: [int(part) for part in one.split(".")], reverse=True)
        others += [text.replace(line, line.replace(f'"{wanted}"', f'"={one}"')) for one in versions if wanted == "*" or one.startswith(wanted + ".")]
    return any(try_it(one) for one in others)


def asked(holds, at, kept):
    """What it says about the whole project, and about a single file of it if that's what the project is for."""
    begun, all = time.time(), []
    for part in [at, at + "/src/user.rs"]:
        if os.path.exists(part):
            try:
                out = subprocess.run([holds, "check", "--all", "--json", part], capture_output=True, text=True, timeout=float(os.environ.get("SECONDS_MOST", 250)), env={**os.environ, "HOLDS_CACHE": kept}).stdout
                all.append([json.loads(one) for one in out.splitlines()])
            except subprocess.TimeoutExpired:
                all.append([{"function": None, "error": "it takes too long"}])
    shutil.rmtree(kept, ignore_errors=True)
    return all, time.time() - begun


def sorted_out(said):
    """What's an error, and what's said of each function or static: by its file and its name, and then by its line."""
    errors = collections.Counter(re.sub(r"_[0-9a-f]{16}_\d+", "_..", f"{one.get('file')}:{one.get('line')}: {one.get('error')}") for one in said if not one.get("function") and "verdict" not in one)
    found = collections.defaultdict(dict)
    for one in said:
        if one.get("function"):
            found[one["file"], re.sub(r":\d+$", "", one["function"])][one["first"]] = one
        elif "verdict" in one:
            found[one["file"], f"({one.get('name')})"].setdefault(one.get("line"), {"types": []})["types"].append(one)
    return errors, found


def verdicts(one):
    """Everything that's decided about this one, or that could be."""
    found = collections.defaultdict(list)
    for each in one.get("types", []):
        found[each["what"]].append(each["verdict"])
    if "promise" in one:
        found["promise"].append(one["promise"])
    if "needs" in one:
        found["needs"].append("open" if one.get("open") else ", ".join(one["needs"] or ["nothing"]))
    return {what: sorted(all) for what, all in found.items()}


def sure(what, all):
    return [one for one in all if one in DECIDED or what == "needs" and one != "open"]


def compared(old, new):
    """Lines that begin with one of `BAD`, or that only say what's different."""
    (old_errors, old), (new_errors, new) = sorted_out(old), sorted_out(new)
    said, count, together = [f"ERROR  {one}" for one in new_errors - old_errors], 0, 0
    said += [f"gone   {one}" for one in old_errors - new_errors]
    for (file, name), its in sorted(old.items()):
        others = new.get((file, name), {})
        # If nobody has to know which use of a macro has written something, it stands in the text of the macro, all of its uses together. It has to be in the same file
        beside = [one for line, one in others.items() if line not in its]
        uses = {each for one in beside for each in one.get("needs") or []}
        for line, one in sorted(its.items()):
            count += 1
            other = others.get(line)
            if not other:
                is_there = beside and set(one.get("needs") or []) <= uses and not one.get("types") and "promise" not in one
                together += bool(is_there)
                # It may stand somewhere else now, or somebody else answers for that line. Whoever that is wasn't there before
                moved = [(where, called, at, verdicts(each)) for (where, called), many in new.items() for at, each in many.items() if at not in old.get((where, called), {})
                         and ((where, at) == (file, line) or called.strip("()") == name.strip("()"))]
                same = [each for each in moved if all(len(each[3].get(what, [])) >= len(was) and set(sure(what, was)) <= set(each[3][what]) for what, was in verdicts(one).items())]
                if not is_there:
                    said.append(f"other  {file}:{line}: {name} is {same[0][1]} in {same[0][0]}:{same[0][2]} now" if same else f"LESS   {file}:{line}: {name} isn't there any more")
                continue
            was, now = verdicts(one), verdicts(other)
            for what in sorted(was.keys() | now.keys()):
                a, b = was.get(what, []), now.get(what, [])
                if a != b:
                    first, second = sure(what, a), sure(what, b)
                    how = "LESS  " if len(second) < len(first) or len(b) < len(a) else "TURNED" if first and first != second else "other "
                    said.append(f"{how} {file}:{line}: {name}: {what}: {' '.join(a) or 'nobody said anything'} -> {' '.join(b) or 'nobody says anything'}")
    known = {name for _, name in old}
    said += [f"more   {file}: {name} in {sorted(its)}" for (file, name), its in sorted(new.items()) if name not in known]
    return said, count, together


def tried(top, number, name, old, new):
    at = f"{top}/{number}/{os.path.basename(name.rstrip('/'))}"
    os.makedirs(os.path.dirname(at))
    put(at, name)
    if not resolved(at):
        return name, None, "cargo doesn't have all of it here"
    before, first = asked(old, at, at + "-old")
    about = [one.get("error") or "" for one in before[0] if not one.get("function") and "verdict" not in one]
    after, second = asked(new, at, at + "-new")
    said, count, together = compared(before[0], after[0])
    for more in zip(before[1:], after[1:]):
        said += [f"{one} (if somebody only asks about this file)" for one in compared(*more)[0]]
    if about and name in ALL:
        said.append(f"ERROR  this project is broken, and nobody can compare anything: {about[0][:300]}")
    rest = f", {together} more in the text of their macro now" if together else ""
    return name, said, f"{count} functions{rest}, {first:.1f} s and {second:.1f} s"


def main():
    old, new, names = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), []
    for one in sys.argv[3:] or [""]:
        its = PACKAGES if one == "packages" else [name for name in ALL if name.startswith(one)] or [one] * os.path.isdir(one)
        if not its:
            sys.exit(f"{one}: nothing here begins with that, and it's no folder")
        names += [name for name in its if name not in names]
    is_bad = False
    with moment.folder("packages") as top, ThreadPoolExecutor(int(os.environ.get("JOBS", 3))) as pool:
        for name, said, what in pool.map(lambda one: tried(top, one[0], one[1], old, new), enumerate(names)):
            bad = [one for one in said or [] if one.startswith(BAD)]
            is_bad |= bool(bad)
            print(f"{'WRONG' if bad else 'fine ' if said is not None else '-    '} {os.path.basename(name.rstrip('/'))}: {what}", *[f"      {one}" for one in said or []], sep="\n", flush=True)
    sys.exit(is_bad)


if __name__ == "__main__":
    main()
