//! A small web-style request handler with its own types, auth trait, and Result chains.
use crate::parse::{Method, ParsedRequest, parse_page_size, parse_request};
use crate::store::{MemoryStore, Record, Store, paginate};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized,
    NotFound,
    Internal(String),
}

pub fn make_response(status: u16 /* holds: 100..=599 */, body: String) -> Response {
    Response { status, body }
}

pub trait Auth {
    fn is_allowed(&self, token: Option<&str>) -> bool;
}

pub struct OpenAuth;
impl Auth for OpenAuth {
    fn is_allowed(&self, _token: Option<&str>) -> bool {
        true
    }
}

pub struct TokenAuth {
    pub expected: String,
}

impl Auth for TokenAuth {
    fn is_allowed(&self, token: Option<&str>) -> bool {
        token == Some(self.expected.as_str())
    }
}

pub struct EnvAuth {
    pub var_name: String,
}

impl Auth for EnvAuth {
    fn is_allowed(&self, token: Option<&str>) -> bool {
        let Ok(expected) = std::env::var(&self.var_name) else { return false };
        token == Some(expected.as_str())
    }
}

// holds: gives 100..=599
pub fn status_for_error(err: &ApiError) -> u16 {
    match err {
        ApiError::BadRequest(_) => 400,
        ApiError::Unauthorized => 401,
        ApiError::NotFound => 404,
        ApiError::Internal(_) => 500,
    }
}

// holds: uses nothing
pub fn error_response(err: ApiError) -> Response {
    let code = status_for_error(&err);
    let msg = match err {
        ApiError::BadRequest(m) => m,
        ApiError::Unauthorized => "unauthorized".into(),
        ApiError::NotFound => "not found".into(),
        ApiError::Internal(m) => m,
    };
    make_response(code, msg)
}

fn parse_id(path: &str) -> Result<u32, ApiError> {
    let tail = path.strip_prefix("/items/").ok_or(ApiError::NotFound)?;
    tail.parse().map_err(|_| ApiError::BadRequest("invalid id".into()))
}

pub fn handle_generic<S: Store, A: Auth>(store: &mut S, auth: &A, req: &ParsedRequest) -> Result<Response, ApiError> {
    let token = req.headers.get("authorization").map(String::as_str);
    if !auth.is_allowed(token) {
        return Err(ApiError::Unauthorized);
    }
    match (req.method, req.path.as_str()) {
        (Method::Get, "/health") => Ok(make_response(200, "ok".into())),
        (Method::Get, "/items") => {
            let page = req.query.get("page").and_then(|s| s.parse().ok()).unwrap_or(0);
            let per_page = parse_page_size(&req.query);
            let items = paginate(&store.list(), page, per_page);
            let lines: Vec<String> = items.into_iter().map(|r| format!("{}:{}", r.id, r.title)).collect();
            Ok(make_response(200, lines.join("\n")))
        }
        (Method::Get, path) if path.starts_with("/items/") => {
            let id = parse_id(path)?;
            let item = store.get(id).ok_or(ApiError::NotFound)?;
            Ok(make_response(200, format!("{}:{}", item.id, item.title)))
        }
        (Method::Post, "/items") => {
            let (id_str, title) = req.body.split_once(':').ok_or_else(|| ApiError::BadRequest("expected id:title".into()))?;
            let id: u32 = id_str.trim().parse().map_err(|_| ApiError::BadRequest("bad id".into()))?;
            let rec = Record { id, title: title.trim().into(), tags: vec![], priority: 1 };
            store.put(rec).map_err(ApiError::Internal)?;
            Ok(make_response(201, "created".into()))
        }
        (Method::Delete, path) if path.starts_with("/items/") => {
            let id = parse_id(path)?;
            if store.remove(id) {
                Ok(make_response(204, String::new()))
            } else {
                Err(ApiError::NotFound)
            }
        }
        _ => Err(ApiError::NotFound),
    }
}

// holds: uses random
pub fn handle_in_memory(store: &mut MemoryStore, token: &str, raw: &str) -> Response {
    let auth = TokenAuth { expected: token.into() };
    let parsed = match parse_request(raw) {
        Ok(req) => req,
        Err(_) => return make_response(400, "bad request".into()),
    };
    handle_generic(store, &auth, &parsed).unwrap_or_else(error_response)
}

// Dynamic dispatch version
pub fn handle_dyn(store: &mut dyn Store, auth: &dyn Auth, req: &ParsedRequest) -> Response {
    let token = req.headers.get("authorization").map(String::as_str);
    if !auth.is_allowed(token) {
        return make_response(401, "unauthorized".into());
    }
    if req.method == Method::Get && req.path == "/items" {
        let count = store.count();
        return make_response(200, format!("{count}"));
    }
    make_response(404, "not found".into())
}

// holds: uses clock
pub fn health_with_timestamp() -> Response {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    make_response(200, format!("ok {secs}"))
}

// Intentional mistake: status 99 is below 100..=599
pub fn bad_status_response(code: u16) -> Response {
    make_response(code % 600, "maybe invalid".into())
}

// Intentional mistake: promises uses nothing, actually reads env via EnvAuth
// holds: uses nothing
pub fn handle_env_auth_broken(store: &mut MemoryStore, req: &ParsedRequest) -> Response {
    let auth = EnvAuth { var_name: "API_TOKEN".into() };
    handle_generic(store, &auth, req).unwrap_or_else(error_response)
}
