// Functions of the library that run the project's own code, and of which Rust's store once didn't say so. Each of these prints when it runs.
#![allow(unused)] use std::{borrow::Borrow, cmp::Ordering, collections::{BTreeMap, HashSet, VecDeque}, ffi::{OsStr, OsString}, fmt::{self, Write as _}, hash::{BuildHasher, Hash, Hasher}, io::{self, Read, Write}, ptr::NonNull, sync::mpsc::Receiver};
fn loud() { println!("LOUD") }
pub struct X(pub u32); impl Clone for X { fn clone(&self) -> X { loud(); X(self.0) } } impl PartialEq for X { fn eq(&self, o: &X) -> bool { loud(); self.0 == o.0 } } impl Eq for X {}
impl PartialOrd for X { fn partial_cmp(&self, o: &X) -> Option<Ordering> { loud(); self.0.partial_cmp(&o.0) } } impl Ord for X { fn cmp(&self, o: &X) -> Ordering { loud(); self.0.cmp(&o.0) } } impl Hash for X { fn hash<H: Hasher>(&self, h: &mut H) { loud(); h.write_u32(self.0) } }
pub struct D; impl Drop for D { fn drop(&mut self) { loud() } } pub struct B(u32); impl PartialEq for B { fn eq(&self, o: &B) -> bool { self.0 == o.0 } } impl Eq for B {} impl PartialOrd for B { fn partial_cmp(&self, o: &B) -> Option<Ordering> { Some(self.cmp(o)) } } impl Ord for B { fn cmp(&self, o: &B) -> Ordering { self.0.cmp(&o.0) } } impl Borrow<u32> for B { fn borrow(&self) -> &u32 { loud(); &self.0 } }
pub struct R; impl Read for R { fn read(&mut self, _: &mut [u8]) -> io::Result<usize> { loud(); Ok(0) } } pub struct T; impl fmt::Write for T { fn write_str(&mut self, _: &str) -> fmt::Result { loud(); Ok(()) } } pub struct S; impl Write for S { fn write(&mut self, all: &[u8]) -> io::Result<usize> { loud(); Ok(all.len()) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
pub struct P; impl AsRef<OsStr> for P { fn as_ref(&self) -> &OsStr { loud(); OsStr::new("p") } } #[derive(Clone)] pub struct M; impl BuildHasher for M { type Hasher = std::collections::hash_map::DefaultHasher; fn build_hasher(&self) -> Self::Hasher { loud(); Default::default() } }
// holds: uses nothing
pub fn join(a: &[[X; 1]], by: &X) -> Vec<X> { a.join(by) }
// holds: uses nothing
pub fn cached(a: &mut [u32]) { a.sort_by_cached_key(|one| { loud(); *one }) }
// holds: uses nothing
pub fn contains(a: &HashSet<X>, k: &X) -> bool { a.contains(k) }
// holds: uses nothing
pub fn copies(a: &mut R, to: &mut Vec<u8>) -> io::Result<u64> { io::copy(a, to) }
// holds: uses nothing
pub fn copies_out(a: &mut VecDeque<u8>, to: &mut S) -> io::Result<u64> { io::copy(a, to) }
// holds: uses nothing
pub fn write_fmt(to: &mut T, n: u32) -> fmt::Result { write!(to, "{n}") }
// holds: uses nothing
pub fn last(n: u32) { std::mem::forget((0..n).map(|_| D).last()) }
// holds: uses nothing
pub fn max(a: &[X]) -> Option<&X> { a.iter().max() }
// holds: uses nothing
pub fn is_sorted(a: &[X]) -> bool { a.iter().is_sorted() }
// holds: uses nothing
pub fn sorted_by(a: &[u32]) -> bool { a.is_sorted_by_key(|one| X(*one)) }
// holds: uses nothing
pub fn map_cmp(a: &BTreeMap<u32, X>, b: &BTreeMap<u32, X>) -> Ordering { a.cmp(b) }
// holds: uses nothing
pub fn split_off(a: &mut BTreeMap<B, u32>, at: u32) -> BTreeMap<B, u32> { a.split_off(&at) }
// holds: uses nothing
pub fn os_text(p: &P) -> OsString { OsString::from(p) }
// holds: uses nothing
pub fn cloned(a: &[X]) -> Option<X> { a.iter().cloned().next() }
// holds: uses nothing
pub fn in_place(a: NonNull<D>) { unsafe { a.drop_in_place() } }
// holds: uses nothing
pub fn receiver(a: Receiver<Box<dyn Send>>) { drop(a) }
// holds: uses nothing
pub fn exact(a: &mut R) -> bool { a.read_exact(&mut [0; 2]).is_ok() }
// holds: uses nothing
pub fn hash_one(m: &M) -> u64 { m.hash_one(1) }
