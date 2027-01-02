use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
#[derive(Debug)] struct LoudSrc;
impl std::fmt::Display for LoudSrc { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("ok") } }
impl std::error::Error for LoudSrc { fn source(&self) -> Option<&(dyn std::error::Error + 'static)> { panic!("boom") } }
#[derive(Debug)] struct DropCallsSrc(Error);
impl std::fmt::Display for DropCallsSrc { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("ok") } }
impl std::error::Error for DropCallsSrc {}
impl Drop for DropCallsSrc { fn drop(&mut self) { let _ = std::error::Error::source(&self.0); } }
// holds: uses nothing
pub fn o_error_drop() { let e = Error::other(DropCallsSrc(Error::other(LoudSrc))); let _ = catch_unwind(A(move || drop(e))); }
