use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;
pub struct Names(pub [String]);
pub struct Places(pub Path);
pub struct Words(pub [u16]);
// holds: gives 0..=1
pub fn m_names(x: &Names) -> usize { x.0.len() }
// holds: gives 0..=1
pub fn q_places(x: &Places) -> usize { x.0.as_os_str().len() }
// holds: gives 0..=1
pub fn m_path(x: &Path) -> usize { x.as_os_str().len() }
// holds: gives 0..=1
pub fn m_words(x: &Words) -> usize { x.0.len() }
// holds: gives 0..=1
pub fn q_cell(x: &Cell<[u16]>) -> usize { x.as_slice_of_cells().len() }
// holds: gives 0..=1
pub fn q_arc(x: Arc<[u16]>) -> usize { x.len() }
