//! Parsing request lines, headers, query parameters, and CSV records.
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedRequest {
    pub method: Method,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvRow {
    pub id: u32,
    pub name: String,
    pub score: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    BadMethod,
    BadHeader,
    BadField,
    OutOfRange,
}

pub fn check_score(score: u8 /* holds: 0..=100 */) -> u8 {
    score
}

// holds: uses nothing
pub fn parse_method(word: &str) -> Result<Method, ParseError> {
    match word {
        "GET" => Ok(Method::Get),
        "POST" => Ok(Method::Post),
        "DELETE" => Ok(Method::Delete),
        _ => Err(ParseError::BadMethod),
    }
}

// holds: uses random
pub fn parse_query(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            out.insert(k.to_string(), v.to_string());
        } else {
            out.insert(pair.to_string(), String::new());
        }
    }
    out
}

// holds: uses random
pub fn parse_request(raw: &str) -> Result<ParsedRequest, ParseError> {
    let mut sections = raw.splitn(2, "\n\n");
    let head = sections.next().ok_or(ParseError::Empty)?;
    let body = sections.next().unwrap_or("").to_string();
    let mut lines = head.lines();
    let first = lines.next().ok_or(ParseError::Empty)?;
    let mut parts = first.split_whitespace();
    let method = parse_method(parts.next().ok_or(ParseError::Empty)?)?;
    let target = parts.next().ok_or(ParseError::Empty)?;
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), parse_query(q)),
        None => (target.to_string(), HashMap::new()),
    };
    let mut headers = HashMap::new();
    for line in lines {
        let (k, v) = line.split_once(':').ok_or(ParseError::BadHeader)?;
        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
    }
    Ok(ParsedRequest { method, path, query, headers, body })
}

// holds: uses nothing
pub fn parse_csv_row(line: &str) -> Result<CsvRow, ParseError> {
    let mut cols = line.split(',');
    let id: u32 = cols.next().ok_or(ParseError::BadField)?.trim().parse().map_err(|_| ParseError::BadField)?;
    let name = cols.next().ok_or(ParseError::BadField)?.trim().to_string();
    let score: u8 = cols.next().ok_or(ParseError::BadField)?.trim().parse().map_err(|_| ParseError::BadField)?;
    if score > 100 {
        return Err(ParseError::OutOfRange);
    }
    Ok(CsvRow { id, name, score: check_score(score) })
}

// Intentional mistake: forgets to reject scores > 100
pub fn parse_csv_row_unchecked(line: &str) -> Result<CsvRow, ParseError> {
    let mut cols = line.split(',');
    let id: u32 = cols.next().ok_or(ParseError::BadField)?.trim().parse().map_err(|_| ParseError::BadField)?;
    let name = cols.next().ok_or(ParseError::BadField)?.trim().to_string();
    let score: u8 = cols.next().ok_or(ParseError::BadField)?.trim().parse().map_err(|_| ParseError::BadField)?;
    Ok(CsvRow { id, name, score: check_score(score) })
}

// holds: uses nothing
pub fn parse_csv_all(text: &str) -> Result<Vec<CsvRow>, ParseError> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(parse_csv_row)
        .collect()
}

// holds: gives 1..=100
pub fn parse_page_size(query: &HashMap<String, String>) -> usize {
    query
        .get("limit")
        .and_then(|s| s.parse::<usize>().ok())
        .map_or(20, |n| n.clamp(1, 100))
}

// holds: gives 0..=100
pub fn average_score(rows: &[CsvRow]) -> u8 {
    if rows.is_empty() {
        return 0;
    }
    let total: u64 = rows.iter().map(|r| r.score.min(100) as u64).sum();
    (total / rows.len() as u64).min(100) as u8
}
