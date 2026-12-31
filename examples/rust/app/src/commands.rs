//! CLI command parsing, formatting trait, and running subprocess commands.
use crate::config::{Config, load_from_path};
use crate::store::{MemoryStore, Record, Store, group_by_priority, top_priorities};
use std::path::Path;
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    List { limit: usize },
    Stats,
    Check { config: String },
    RunTool { program: String, args: Vec<String> },
}

pub trait Formatter {
    fn format_record(&self, record: &Record) -> String;

    fn format_all(&self, records: &[Record]) -> String {
        records.iter().map(|r| self.format_record(r)).collect::<Vec<_>>().join("\n")
    }
}

pub struct PlainFmt;
impl Formatter for PlainFmt {
    fn format_record(&self, record: &Record) -> String {
        format!("#{} [p={}] {}", record.id, record.priority, record.title)
    }
}

pub struct JsonFmt;
impl Formatter for JsonFmt {
    fn format_record(&self, record: &Record) -> String {
        format!("{{\"id\":{},\"priority\":{},\"title\":\"{}\"}}", record.id, record.priority, record.title)
    }
}

// holds: uses nothing
pub fn parse_args(args: &[String]) -> Result<Action, String> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(Action::Help);
    };
    match first {
        "help" | "-h" | "--help" => Ok(Action::Help),
        "list" => {
            let limit = args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(20).clamp(1, 100);
            Ok(Action::List { limit })
        }
        "stats" => Ok(Action::Stats),
        "check" => {
            let config = args.get(1).cloned().ok_or_else(|| "missing config path".to_string())?;
            Ok(Action::Check { config })
        }
        "run" => {
            let program = args.get(1).cloned().ok_or_else(|| "missing program".to_string())?;
            let rest = args.get(2..).unwrap_or(&[]).to_vec();
            Ok(Action::RunTool { program, args: rest })
        }
        other => Err(format!("unknown command: {other}")),
    }
}

// holds: uses nothing
pub fn render_plain(records: &[Record], limit: usize) -> String {
    let top = top_priorities(records, limit);
    PlainFmt.format_all(&top)
}

// holds: uses nothing
pub fn render_json(records: &[Record], limit: usize) -> String {
    let top = top_priorities(records, limit);
    JsonFmt.format_all(&top)
}

// holds: uses nothing
pub fn render_stats(records: &[Record]) -> String {
    let counts = group_by_priority(records);
    counts.into_iter().map(|(p, n)| format!("p{p}: {n}")).collect::<Vec<_>>().join(", ")
}

// holds: uses programs, waits
pub fn run_external(program: &str, args: &[String]) -> Result<i32, String> {
    let status = Command::new(program).args(args).status().map_err(|e| e.to_string())?;
    Ok(status.code().unwrap_or(1))
}

// holds: uses files
pub fn check_config_file(path: &Path) -> Result<Config, String> {
    load_from_path(path).map_err(|e| e.to_string())
}

// holds: uses prints
pub fn print_summary(store: &MemoryStore) {
    let items = store.list();
    let text = render_plain(&items, 10);
    println!("{text}");
}

// Intentional mistake: promises uses nothing, actually starts a subprocess
// holds: uses nothing
pub fn run_external_broken(program: &str) -> bool {
    Command::new(program).status().is_ok()
}
