mod commands;
mod config;
mod handler;
mod parse;
mod store;

use commands::{Action, check_config_file, parse_args, print_summary, render_json, render_plain, render_stats, run_external};
use config::{Config, load_file, load_with_env, save_config};
use handler::{OpenAuth, handle_dyn, handle_in_memory, health_with_timestamp};
use parse::{average_score, parse_csv_all, parse_request};
use std::path::{Path, PathBuf};
use store::{MemoryStore, Store, paginate_page, seed_files, seed_memory};

// holds: uses arguments, clock, environment, files, prints, programs, random, waits
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match parse_args(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            return;
        }
    };
    let mut store = MemoryStore::new();
    let _ = seed_memory();
    let _ = seed_files(PathBuf::from("./data"));
    let cfg = load_file("app.conf").or_else(|_| load_with_env(Path::new("app.conf"))).unwrap_or_else(|_| Config::default());
    match action {
        Action::Help => {
            let resp = health_with_timestamp();
            println!("{} {}", resp.status, resp.body);
        }
        Action::List { limit } => {
            let all = store.list();
            let page = paginate_page(&all, 0, limit);
            if !page.is_empty() {
                println!("{}", render_plain(&page.items, page.len()));
                if page.has_next() {
                    println!("{}", render_json(&all, limit));
                }
            }
            print_summary(&store);
        }
        Action::Stats => {
            let all = store.list();
            println!("{}", render_stats(&all));
            if let Ok(rows) = parse_csv_all("1,alice,90\n2,bob,80") {
                println!("avg={}", average_score(&rows));
            }
            let resp = handle_in_memory(&mut store, "secret", "GET /items?limit=10\nAuthorization: secret\n\n");
            println!("{} {}", resp.status, resp.body);
            if let Ok(req) = parse_request("GET /items\n\n") {
                let auth = OpenAuth;
                let dyn_resp = handle_dyn(&mut store, &auth, &req);
                println!("{} {}", dyn_resp.status, dyn_resp.body);
            }
        }
        Action::Check { config: path } => match check_config_file(Path::new(&path)) {
            Ok(loaded) => {
                let _ = save_config(Path::new(&path), &loaded);
                println!("ok {}:{}", loaded.host, loaded.port);
            }
            Err(e) => eprintln!("invalid config: {e}"),
        },
        Action::RunTool { program, args } => match run_external(&program, &args) {
            Ok(code) => println!("exit {code} (host={})", cfg.host),
            Err(e) => eprintln!("failed: {e}"),
        },
    }
}
