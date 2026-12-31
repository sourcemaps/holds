//! Collections and storage implementations behind a trait.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: u32,
    pub title: String,
    pub tags: Vec<String>,
    pub priority: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: usize,
    pub per_page: usize,
    pub total: usize,
}

impl<T> Page<T> {
    // holds: uses nothing
    pub fn len(&self) -> usize {
        self.items.len()
    }

    // holds: uses nothing
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    // holds: uses nothing
    pub fn has_next(&self) -> bool {
        self.page.saturating_add(1).saturating_mul(self.per_page) < self.total
    }
}

pub trait Store {
    fn get(&self, id: u32) -> Option<Record>;
    fn put(&mut self, record: Record) -> Result<(), String>;
    fn remove(&mut self, id: u32) -> bool;
    fn list(&self) -> Vec<Record>;

    fn count(&self) -> usize {
        self.list().len()
    }
}

#[derive(Default)]
pub struct MemoryStore {
    items: BTreeMap<u32, Record>,
}

impl MemoryStore {
    pub fn new() -> Self {
        MemoryStore { items: BTreeMap::new() }
    }

    // holds: uses nothing
    pub fn by_tag(&self, tag: &str) -> Vec<Record> {
        self.items.values().filter(|r| r.tags.iter().any(|t| t == tag)).cloned().collect()
    }

    // holds: uses nothing
    pub fn all_tags(&self) -> BTreeSet<String> {
        self.items.values().flat_map(|r| r.tags.iter().cloned()).collect()
    }
}

impl Store for MemoryStore {
    fn get(&self, id: u32) -> Option<Record> {
        self.items.get(&id).cloned()
    }

    fn put(&mut self, record: Record) -> Result<(), String> {
        self.items.insert(record.id, record);
        Ok(())
    }

    fn remove(&mut self, id: u32) -> bool {
        self.items.remove(&id).is_some()
    }

    fn list(&self) -> Vec<Record> {
        self.items.values().cloned().collect()
    }
}

pub struct FileStore {
    pub dir: PathBuf,
    cache: HashMap<u32, Record>,
}

impl FileStore {
    pub fn new(dir: PathBuf) -> Self {
        FileStore { dir, cache: HashMap::new() }
    }

    fn path_for(&self, id: u32) -> PathBuf {
        self.dir.join(format!("{id}.txt"))
    }
}

impl Store for FileStore {
    fn get(&self, id: u32) -> Option<Record> {
        if let Some(hit) = self.cache.get(&id) {
            return Some(hit.clone());
        }
        let text = fs::read_to_string(self.path_for(id)).ok()?;
        let mut lines = text.lines();
        let title = lines.next()?.to_string();
        let priority = lines.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        let tags = lines.map(String::from).collect();
        Some(Record { id, title, tags, priority })
    }

    fn put(&mut self, record: Record) -> Result<(), String> {
        let mut body = format!("{}\n{}\n", record.title, record.priority);
        for tag in &record.tags {
            body.push_str(tag);
            body.push('\n');
        }
        fs::write(self.path_for(record.id), body).map_err(|e| e.to_string())?;
        self.cache.insert(record.id, record);
        Ok(())
    }

    fn remove(&mut self, id: u32) -> bool {
        self.cache.remove(&id);
        fs::remove_file(self.path_for(id)).is_ok()
    }

    fn list(&self) -> Vec<Record> {
        self.cache.values().cloned().collect()
    }
}

// holds: uses nothing
pub fn paginate(items: &[Record], page: usize, per_page: usize /* holds: 1..=100 */) -> Vec<Record> {
    let start = page.saturating_mul(per_page);
    if start >= items.len() {
        return Vec::new();
    }
    let end = start.saturating_add(per_page).min(items.len());
    items[start..end].to_vec()
}

// holds: uses nothing
pub fn top_priorities(items: &[Record], limit: usize) -> Vec<Record> {
    let mut copy = items.to_vec();
    copy.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
    copy.truncate(limit);
    copy
}

// holds: uses nothing
pub fn group_by_priority(items: &[Record]) -> BTreeMap<u8, usize> {
    let mut counts = BTreeMap::new();
    for item in items {
        *counts.entry(item.priority).or_insert(0) += 1;
    }
    counts
}

// Generic helper over `Store` (only called with MemoryStore / FileStore in this app)
pub fn seed_defaults<S: Store>(store: &mut S) -> Result<usize, String> {
    let first = Record { id: 1, title: "welcome".into(), tags: vec!["init".into()], priority: 5 };
    store.put(first)?;
    Ok(store.count())
}

// holds: uses nothing
pub fn seed_memory() -> Result<usize, String> {
    let mut store = MemoryStore::new();
    seed_defaults(&mut store)
}

// holds: uses nothing
pub fn paginate_page(items: &[Record], page: usize, per_page: usize /* holds: 1..=100 */) -> Page<Record> {
    let slice = paginate(items, page, per_page);
    Page { items: slice, page, per_page, total: items.len() }
}

// holds: uses files, random
pub fn seed_files(dir: PathBuf) -> Result<usize, String> {
    let mut store = FileStore::new(dir);
    seed_defaults(&mut store)
}
