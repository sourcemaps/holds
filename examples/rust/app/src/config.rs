//! Reading config files and environment settings.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub max_items: usize,
    pub data_dir: PathBuf,
    pub debug: bool,
}

#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    BadLine(usize),
    BadNumber(String),
}

impl From<std::io::Error> for ConfigError {
    fn from(err: std::io::Error) -> Self {
        ConfigError::Io(err)
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "io error: {e}"),
            ConfigError::BadLine(n) => write!(f, "bad config line {n}"),
            ConfigError::BadNumber(s) => write!(f, "bad number: {s}"),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            host: "127.0.0.1".into(),
            port: 8080,
            max_items: 50,
            data_dir: PathBuf::from("./data"),
            debug: false,
        }
    }
}

pub fn valid_port(port: u16 /* holds: 1..=65535 */) -> u16 {
    port
}

// holds: uses nothing
pub fn parse_kv(text: &str) -> Result<BTreeMap<String, String>, ConfigError> {
    let mut map = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once('=').ok_or(ConfigError::BadLine(idx + 1))?;
        map.insert(k.trim().to_string(), v.trim().to_string());
    }
    Ok(map)
}

// holds: uses nothing
pub fn from_map(map: &BTreeMap<String, String>) -> Result<Config, ConfigError> {
    let mut cfg = Config::default();
    if let Some(host) = map.get("host") {
        cfg.host = host.clone();
    }
    if let Some(raw) = map.get("port") {
        let port: u16 = raw.parse().map_err(|_| ConfigError::BadNumber(raw.clone()))?;
        if port == 0 {
            return Err(ConfigError::BadNumber(raw.clone()));
        }
        cfg.port = valid_port(port);
    }
    if let Some(raw) = map.get("max_items") {
        let n: usize = raw.parse().map_err(|_| ConfigError::BadNumber(raw.clone()))?;
        cfg.max_items = n.clamp(1, 100);
    }
    if let Some(dir) = map.get("data_dir") {
        cfg.data_dir = PathBuf::from(dir);
    }
    if let Some(raw) = map.get("debug") {
        cfg.debug = raw == "true" || raw == "1";
    }
    Ok(cfg)
}

// holds: uses files
pub fn load_file<P: AsRef<Path>>(path: P) -> Result<Config, ConfigError> {
    let text = fs::read_to_string(path)?;
    let map = parse_kv(&text)?;
    from_map(&map)
}

// holds: uses files
pub fn load_from_path(path: &Path) -> Result<Config, ConfigError> {
    let text = fs::read_to_string(path)?;
    let map = parse_kv(&text)?;
    from_map(&map)
}

// holds: uses files, environment
pub fn load_with_env(path: &Path) -> Result<Config, ConfigError> {
    let mut cfg = load_from_path(path)?;
    if let Ok(port_str) = std::env::var("APP_PORT") {
        if let Ok(port) = port_str.parse::<u16>() {
            if port > 0 {
                cfg.port = valid_port(port);
            }
        }
    }
    if let Ok(host) = std::env::var("APP_HOST") {
        if !host.is_empty() {
            cfg.host = host;
        }
    }
    Ok(cfg)
}

// Intentional mistake: port could be 0 if unchecked
pub fn parse_port_unchecked(raw: &str) -> Result<u16, ConfigError> {
    let port: u16 = raw.parse().map_err(|_| ConfigError::BadNumber(raw.into()))?;
    Ok(valid_port(port))
}

// holds: gives 1..=100
pub fn clamped_limit(cfg: &Config) -> usize {
    cfg.max_items.clamp(1, 100)
}

// holds: uses files
pub fn save_config(path: &Path, cfg: &Config) -> std::io::Result<()> {
    let body = format!(
        "host={}\nport={}\nmax_items={}\ndata_dir={}\ndebug={}\n",
        cfg.host,
        cfg.port,
        cfg.max_items,
        cfg.data_dir.display(),
        cfg.debug
    );
    fs::write(path, body)
}
