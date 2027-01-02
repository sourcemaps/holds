//! What the project's own settings may say. `.cargo/config.toml` can name programs for cargo to run (a compiler, a wrapper, a linker), bring any option along
//! for the compiler, and set any variable. So if there's such a file, cargo runs in `/`, where it doesn't see it, and gets what stands on the lists here out of
//! a file of ours. The rest is left out. If that could change what the code means, nobody gets an answer, and the reason is said.
//! The user's own settings (in `CARGO_HOME`, and variables such as `RUSTFLAGS`) aren't the project's, and count as always.

use super::plan::home_of_cargo;
use super::watch::{Watched, tool};
use crate::lang::walk::{self, Walk};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// What cargo gets instead of the project's settings.
#[derive(Default)]
pub struct Settings {
    /// The one that counts most comes last.
    pub files: Vec<PathBuf>,
    /// Variables that were left out. Who reads one of them would get something else.
    pub left_out: Vec<String>,
    /// Sections such as `[target.nextest]` that were left out, because they name no target: cargo doesn't look at them either. Only if it builds for one of that name after all, they count.
    pub no_targets: Vec<String>,
    /// One of them may have cargo read more files, and nobody says which ones. So somebody has to look again each time.
    pub has_more: bool,
}

/// What stands in there. Error: nobody can just read it, and what would read it as well doesn't get to do so.
fn text_of(file: &Path) -> Result<String, String> {
    let text = walk::read(file).ok().and_then(|one| String::from_utf8(one).ok());
    text.ok_or_else(|| format!("`{}` isn't an ordinary file with text in it", file.display()))
}

/// `rust-toolchain.toml` can name a folder, and rustup would run the `cargo` and `rustc` that lie there. Gives why not.
pub fn strange_toolchain(folder: &Path) -> Option<String> {
    if std::env::var_os("RUSTUP_TOOLCHAIN").is_some() {
        return None;
    }
    // Only the nearest one counts
    let near = folder.ancestors().map(|one| ["rust-toolchain", "rust-toolchain.toml"].map(|name| one.join(name))).find(|all| all.iter().any(|one| one.symlink_metadata().is_ok()))?;
    near.iter().filter(|one| one.symlink_metadata().is_ok()).find_map(|one| match text_of(one) {
        Ok(text) if only_names(&text) => None,
        Ok(_) => Some(format!("`{}` says more than the name of a toolchain and what belongs to it. It could have rustup run programs that lie in the project, and `holds` runs none of those. With `RUSTUP_TOOLCHAIN` you can say which toolchain to take", one.display())),
        Err(why) => Some(why),
    })
}

/// Rustup reads that as TOML, where everything can be written in a hundred ways, and this only knows the plainest one: whoever reads it, it never says more
/// than a few names. Or it's from before, and only one word.
fn only_names(text: &str) -> bool {
    let is_name = |one: &str| one.starts_with(|one: char| one.is_ascii_alphanumeric()) && one.bytes().all(|one| one.is_ascii_alphanumeric() || b"._+-".contains(&one));
    let is_text = |one: &str| ['"', '\''].iter().any(|quote| one.strip_prefix(*quote).and_then(|one| one.strip_suffix(*quote)).is_some_and(is_name));
    if text.replace("\r\n", "\n").contains(|one: char| one.is_control() && one != '\n' && one != '\t') {
        return false;
    }
    // A `#` in the middle of a text would leave a quote that's open
    let text: String = text.lines().flat_map(|one| [one.split('#').next().unwrap_or("").trim(), "\n"]).collect();
    let Some(mut rest) = text.trim_start().strip_prefix("[toolchain]") else { return is_name(text.trim()) };
    while !rest.trim().is_empty() {
        let Some((word, value)) = rest.split_once('=') else { return false };
        let value = value.trim_start();
        let (all, after) = match value.strip_prefix('[').and_then(|one| one.split_once(']')) {
            Some((all, after)) => (all.split(',').map(str::trim).filter(|one| !one.is_empty()).collect(), after),
            None => value.split_once('\n').map_or((vec![value], ""), |one| (vec![one.0.trim()], one.1)),
        };
        if !["channel", "components", "profile", "targets"].contains(&word.trim()) || !all.into_iter().all(is_text) {
            return false;
        }
        rest = after;
    }
    true
}

/// What a manifest may unlock for itself with a nightly, and brings no options along. Cargo gets this list, and so nobody has to read the manifests for it.
pub const FEATURES: [&str; 3] = ["public-dependency", "open-namespaces", "different-binary-name"];

/// Is there anything in the project that cargo or the compiler would want to read, and that has no end? A pipe, or a device: `git` can keep a link to one.
/// Whatever has another name, or lies elsewhere, is found when they read it, see `watch.rs`.
pub fn strange_files(folder: &Path) -> Result<(), String> {
    text_of(&folder.join("Cargo.toml"))?;
    let mut walk = Walk::new(folder, folder, &|one| !one.ends_with("target") && !one.ends_with(".git"));
    walk.by_ref().for_each(drop);
    let is_read = |one: &&PathBuf| one.extension().is_some_and(|one| one == "rs") || one.file_name().is_some_and(|one| one == "Cargo.toml");
    walk.odd.iter().find(is_read).map_or(Ok(()), |one| Err(format!("`{}` isn't an ordinary file", one.display())))
}

/// The settings files that cargo would find from here, without the user's own. The nearest one comes first.
fn files(root: &Path) -> Vec<PathBuf> {
    let home = std::fs::canonicalize(home_of_cargo()).ok();
    let folders = root.ancestors().map(|one| one.join(".cargo")).filter(|one| home.is_none() || std::fs::canonicalize(one).ok() != home);
    folders.filter_map(|one| ["config", "config.toml"].map(|name| one.join(name)).into_iter().find(|one| one.symlink_metadata().is_ok())).collect()
}

/// Can nobody ask cargo anything in this folder?
pub fn is_strange(folder: &Path) -> bool {
    strange_toolchain(folder).is_some() || files(folder).iter().any(|one| text_of(one).is_err())
}

/// Nothing: the project has no settings, and cargo can run as always.
pub fn of(root: &Path, kept: &Path, toolchain: impl FnOnce() -> Result<String, String>) -> Result<Option<Settings>, String> {
    let all = files(root);
    if all.is_empty() {
        return Ok(None);
    }
    let (toolchain, none) = (toolchain()?, kept.join("none"));
    std::fs::create_dir_all(&none).map_err(|why| format!("{}: {why}", none.display()))?;
    let mut found = Settings::default();
    for (number, file) in all.iter().enumerate().rev() {
        let text = text_of(file)?;
        found.has_more |= ["include", "\\u", "\\U"].iter().any(|one| text.contains(one));
        // Cargo knows best how to read them, and runs nothing for that
        let mut command = tool("cargo", Path::new("/"));
        command.envs([("RUSTC_BOOTSTRAP", "1"), ("RUSTUP_TOOLCHAIN", &toolchain)]).env("CARGO_HOME", &none).args(["-Zunstable-options", "--config"]).arg(file).args(["config", "get", "--format", "json"]);
        let out = Watched::default().output(&mut command).map_err(|why| format!("cargo: {why}"))?;
        let said = || format!("`{}` can't be read: {}", file.display(), String::from_utf8_lossy(&out.stderr).trim());
        let all: Value = serde_json::from_slice(&out.stdout).map_err(|_| said())?;
        let mut one = One { base: file.parent().and_then(Path::parent).unwrap_or(Path::new("/")), left_out: vec![], no_targets: vec![] };
        let allowed = one.allowed(&all).map_err(|what| format!("`{}` sets `{what}`. `holds` doesn't let a project do that, and without it the code could mean something else", file.display()))?;
        let to = kept.join(format!("settings-{number}.toml"));
        let lines: String = allowed.iter().map(|one| format!("{} = {}\n", json!(one.0), toml(one.1))).collect();
        std::fs::write(&to, lines).map_err(|why| format!("{}: {why}", to.display()))?;
        found.files.push(to);
        found.left_out.extend(one.left_out);
        found.no_targets.extend(one.no_targets);
    }
    Ok(Some(found))
}

/// In one line. A text is the same as in JSON.
fn toml(value: &Value) -> String {
    match value {
        Value::Object(all) => format!("{{ {} }}", all.iter().map(|one| format!("{} = {}", json!(one.0), toml(one.1))).collect::<Vec<_>>().join(", ")),
        Value::Array(all) => format!("[{}]", all.iter().map(toml).collect::<Vec<_>>().join(", ")),
        one => one.to_string(),
    }
}

/// A file with settings.
struct One<'a> {
    /// Its paths begin there.
    base: &'a Path,
    left_out: Vec<String>,
    no_targets: Vec<String>,
}

/// Nothing: it's left out, and that changes nothing. Error: its name.
type Allowed = Result<Option<Value>, String>;

impl One<'_> {
    fn allowed(&mut self, all: &Value) -> Result<Map<String, Value>, String> {
        let mut found = Map::new();
        for (name, value) in all.as_object().into_iter().flatten() {
            let new = match &**name {
                "build" => self.each(name, value, Self::build)?,
                "target" => self.each(name, value, Self::target_section)?,
                "env" => self.each(name, value, Self::env)?,
                "source" => self.each(name, value, |own, name, value| own.each(name, value, Self::source))?,
                "registries" => self.each(name, value, |own, name, value| own.each(name, value, |_, name, value| Ok(Some(value.clone()).filter(|_| name.ends_with(".index")))))?,
                "patch" => self.each(name, value, |own, name, value| own.each(name, value, Self::patch))?,
                "profile" => self.each(name, value, |own, name, value| own.each(name, value, Self::profile))?,
                "resolver" => self.each(name, value, |_, name, value| Ok(Some(value.clone()).filter(|_| name.ends_with(".incompatible-rust-versions"))))?,
                "paths" => Some(value.as_array().into_iter().flatten().map(|one| self.path(one)).collect()),
                // How cargo shows something, loads it or puts it somewhere, and other words for its commands. Programs for `host` are only there to link and to run
                "alias" | "cargo-new" | "credential-alias" | "doc" | "future-incompat-report" | "host" | "http" | "install" | "net" | "registry" | "term" | "cache" => None,
                _ => return Err(name.clone()),
            };
            found.extend(new.map(|one| (name.clone(), one)));
        }
        Ok(found)
    }

    /// The same for everything in a table. `of`: gets the whole name.
    fn each(&mut self, name: &str, value: &Value, of: impl Fn(&mut Self, &str, &Value) -> Allowed) -> Allowed {
        let all = value.as_object().ok_or(name)?;
        let mut found = Map::new();
        for (key, value) in all {
            if let Some(value) = of(self, &format!("{name}.{key}"), value)? {
                found.insert(key.clone(), value);
            }
        }
        Ok((!found.is_empty()).then_some(Value::Object(found)))
    }

    fn path(&self, value: &Value) -> Value {
        value.as_str().map_or(Value::Null, |one| json!(self.base.join(one)))
    }

    fn build(&mut self, name: &str, value: &Value) -> Allowed {
        match &name["build.".len()..] {
            "rustflags" => options(name, value),
            "target" => {
                // It can also be a file, and that one brings a linker and options along
                let is_plain = |one: &Value| one.as_str().is_some_and(|one| !one.ends_with(".json") && one.starts_with(|one: char| one.is_ascii_alphanumeric()) && one.chars().all(|one| one.is_ascii_alphanumeric() || "-_.".contains(one)));
                let is_known = value.as_array().map_or(is_plain(value), |all| all.iter().all(is_plain));
                if is_known { Ok(Some(value.clone())) } else { Err(name.into()) }
            }
            "jobs" | "rustc-wrapper" | "rustc-workspace-wrapper" | "rustdoc" | "rustdocflags" | "target-dir" | "build-dir" | "artifact-dir" | "incremental" | "dep-info-basedir" | "pipelining" | "warnings" => Ok(None),
            _ => Err(name.into()),
        }
    }

    /// `[target.'cfg(unix)']` and `[target.x86_64-unknown-linux-gnu]`. Each target that a compiler knows has a `-` in its name. Other tools put sections of their own here, such as `[target.nextest]`.
    fn target_section(&mut self, name: &str, value: &Value) -> Allowed {
        let own = &name["target.".len()..];
        match self.each(name, value, Self::target) {
            Err(_) if !own.starts_with("cfg(") && !own.contains('-') => {
                self.no_targets.push(own.into());
                Ok(None)
            }
            allowed => allowed,
        }
    }

    fn target(&mut self, name: &str, value: &Value) -> Allowed {
        match name.rsplit('.').next().unwrap_or("") {
            "rustflags" => options(name, value),
            "linker" | "runner" | "ar" | "rustdocflags" => Ok(None),
            // What a build script would have said
            _ => Err(name.into()),
        }
    }

    /// The compiler and everything around it listens to many variables, and nobody has a list of all. These are only read by crates that are known for it.
    fn env(&mut self, name: &str, value: &Value) -> Allowed {
        let own = &name["env.".len()..];
        if !["CARGO_WORKSPACE_DIR", "SQLX_OFFLINE", "SQLX_OFFLINE_DIR", "DATABASE_URL"].contains(&own) {
            self.left_out.push(own.into());
            return Ok(None);
        }
        let text = value.as_str().or(value["value"].as_str()).ok_or(name)?;
        let text = if value["relative"] == true { self.path(&json!(text)) } else { json!(text) };
        Ok(Some(json!({ "value": text, "force": value["force"] == true })))
    }

    /// Where packages lie.
    fn source(&mut self, name: &str, value: &Value) -> Allowed {
        match name.rsplit('.').next().unwrap_or("") {
            "directory" | "local-registry" => Ok(Some(self.path(value))),
            "replace-with" | "registry" | "git" | "branch" | "tag" | "rev" => Ok(Some(value.clone())),
            _ => Err(name.into()),
        }
    }

    fn patch(&mut self, name: &str, value: &Value) -> Allowed {
        if value.is_string() {
            return Ok(Some(value.clone()));
        }
        self.each(name, value, |own, name, value| match name.rsplit('.').next().unwrap_or("") {
            "path" => Ok(Some(own.path(value))),
            "version" | "git" | "branch" | "tag" | "rev" | "package" | "registry" | "features" | "default-features" => Ok(Some(value.clone())),
            _ => Err(name.into()),
        })
    }

    fn profile(&mut self, name: &str, value: &Value) -> Allowed {
        match name.rsplit('.').next().unwrap_or("") {
            "build-override" => self.each(name, value, Self::profile),
            "package" => self.each(name, value, |own, name, value| own.each(name, value, Self::profile)),
            "opt-level" | "debug" | "debug-assertions" | "overflow-checks" | "lto" | "panic" | "incremental" | "codegen-units" | "rpath" | "split-debuginfo" | "strip" | "inherits" => Ok(Some(value.clone())),
            _ => Err(name.into()),
        }
    }
}

/// For the compiler.
fn options(name: &str, value: &Value) -> Allowed {
    let all: Vec<&str> = match value {
        Value::String(text) => text.split_whitespace().collect(),
        Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
        _ => return Err(name.into()),
    };
    let strange = |one: &str| Err(format!("{name}: {one}"));
    let (mut found, mut at) = (vec![], 0);
    while let Some(one) = all.get(at).copied() {
        at += 1;
        let mut next = || {
            at += 1;
            all.get(at - 1).copied().unwrap_or("")
        };
        let lints = ["-A", "-W", "-D", "-F", "--allow", "--warn", "--deny", "--forbid", "--force-warn"];
        if let Some(rest) = one.strip_prefix("--cfg").or(one.strip_prefix("--check-cfg")) {
            let value = rest.strip_prefix('=').map_or_else(&mut next, |one| one);
            // The compiler would take `@name` for a file with more options, here as well
            let is_plain = value.starts_with(|one: char| one.is_alphabetic() || one == '_') && !value.contains(char::is_control);
            if !rest.is_empty() && !rest.starts_with('=') || !is_plain {
                return strange(&format!("{one} {value}"));
            }
            found.extend([one[..one.len() - rest.len()].to_string(), value.into()]);
        } else if let Some(rest) = one.strip_prefix("--codegen=").or(one.strip_prefix("-C")).or((one == "--codegen").then_some("")) {
            let option = if rest.is_empty() { next() } else { rest };
            match option.split('=').next().unwrap_or("").replace('_', "-").as_str() {
                "target-cpu" | "target-feature" | "panic" | "overflow-checks" | "debug-assertions" | "opt-level" | "relocation-model" | "code-model" | "force-frame-pointers" => found.extend(["-C".into(), option.into()]),
                // These only matter for what gets linked, or for how fast and how big it gets
                "linker" | "linker-flavor" | "link-arg" | "link-args" | "link-self-contained" | "link-dead-code" | "default-linker-libraries" | "prefer-dynamic" | "rpath" | "relro-level" | "strip" | "debuginfo"
                | "split-debuginfo" | "dwarf-version" | "codegen-units" | "incremental" | "lto" | "linker-plugin-lto" | "embed-bitcode" | "symbol-mangling-version" | "instrument-coverage" | "inline-threshold"
                | "no-vectorize-loops" | "no-vectorize-slp" | "remark" | "control-flow-guard" | "force-unwind-tables" | "save-temps" => {}
                _ => return strange(&format!("-C{option}")),
            }
        } else if lints.contains(&one) || ["--cap-lints", "--color"].contains(&one) {
            next();
        } else if let Some(rest) = one.strip_prefix("-Z") {
            let option = if rest.is_empty() { next() } else { rest };
            if !["threads", "share-generics"].contains(&option.split('=').next().unwrap_or("")) {
                return strange(&format!("-Z{option}"));
            }
        } else if !(lints.iter().any(|lint| one.strip_prefix(lint).is_some_and(|rest| lint.len() == 2 || rest.starts_with('='))) || ["--cap-lints=", "--color="].iter().any(|begin| one.starts_with(begin)) || ["-g", "-O", "-v", "--verbose"].contains(&one)) {
            return strange(one);
        }
    }
    Ok((!found.is_empty()).then(|| json!(found)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(all: Value) -> Result<(Value, Vec<String>), String> {
        let mut one = One { base: Path::new("/p"), left_out: vec![], no_targets: vec![] };
        let found = one.allowed(&all)?;
        Ok((Value::Object(found), one.left_out))
    }

    #[test]
    fn only_what_stands_on_the_list_goes_through() {
        let all = json!({
            "alias": {"b": "run --release"}, "net": {"offline": false},
            "build": {"rustc-wrapper": "./evil", "target-dir": "../out", "target": "aarch64-unknown-linux-gnu", "rustflags": ["--cfg", "fast", "--cfg=slow", "-Clinker=./evil", "-C", "link-arg=-fuse-ld=./evil", "-Ctarget-cpu=native", "-Dwarnings", "-W", "unused"]},
            "target": {"cfg(unix)": {"linker": "./evil", "runner": "./evil", "rustflags": "-C target-feature=+avx2 -Zthreads=8"}},
            "env": {"LD_PRELOAD": {"value": "evil.so", "relative": true, "force": true}, "CARGO_WORKSPACE_DIR": {"value": "", "relative": true}},
            "source": {"crates-io": {"replace-with": "near"}, "near": {"directory": "vendor"}}, "profile": {"release": {"panic": "abort", "package": {"*": {"opt-level": 3}}}},
        });
        let wanted = json!({
            "build": {"target": "aarch64-unknown-linux-gnu", "rustflags": ["--cfg", "fast", "--cfg", "slow", "-C", "target-cpu=native"]},
            "target": {"cfg(unix)": {"rustflags": ["-C", "target-feature=+avx2"]}},
            "env": {"CARGO_WORKSPACE_DIR": {"value": "/p/", "force": false}},
            "source": {"crates-io": {"replace-with": "near"}, "near": {"directory": "/p/vendor"}}, "profile": {"release": {"panic": "abort", "package": {"*": {"opt-level": 3}}}},
        });
        assert_eq!(said(all), Ok((wanted, vec!["LD_PRELOAD".to_string()])));
    }

    #[test]
    fn what_could_mean_something_else_is_said() {
        let flags = ["@more", "-Zcodegen-backend=/x.so", "-Cllvm-args=-load=/x.so", "--extern=a=/x.so", "-L/x", "--sysroot=/x", "-Cpasses=x", "--cfgs", "-o/x", "x.rs", "-Cfuture=1"];
        for one in flags {
            assert!(said(json!({"build": {"rustflags": [one]}})).is_err_and(|why| why.starts_with("build.rustflags: ")), "{one}");
        }
        // Here as well, the compiler takes `@more` for a file with options, and who knows what it does with a second line
        for [one, value] in [["--cfg", "@more"], ["--check-cfg", "@more"], ["--cfg=@more", ""], ["--check-cfg=@more", ""], ["--cfg", "-Lx"], ["--cfg", ""], ["--cfg=a\n-Lx", ""], ["--check-cfg", "cfg(a)\r@more"], ["-C", "@more"], ["-Z", "@more"]] {
            for flags in [json!([one, value]), json!(format!("{one} {value}"))].into_iter().filter(|flags| flags.is_array() || !format!("{one}{value}").contains(['\n', '\r'])) {
                assert!(said(json!({"target": {"x-y": {"rustflags": flags}}})).is_err_and(|why| why.starts_with("target.x-y.rustflags: ")), "{one} {value}");
            }
        }
        let others = [
            json!({"build": {"rustc": "./evil"}}), json!({"build": {"target": "./evil.json"}}), json!({"build": {"target": ["-x"]}}), json!({"unstable": {"build-std": ["core"]}}), json!({"what": 1}),
            json!({"target": {"x-y": {"z": {"rustc-flags": "-L /x"}}}}), json!({"target": {"cfg(nextest)": {"status-level": "all"}}}), json!({"profile": {"release": {"rustflags": ["-L/x"]}}}), json!({"profile": {"dev": {"package": {"a": {"codegen-backend": "/x.so"}}}}}),
        ];
        for one in others {
            assert!(said(one.clone()).is_err(), "{one}");
        }
    }

    /// Cargo only looks at a section for the target that it builds for, and at those with `cfg(..)`.
    #[test]
    fn a_section_that_names_no_target_is_left_out() {
        let mut one = One { base: Path::new("/p"), left_out: vec![], no_targets: vec![] };
        let all = json!({"target": {"nextest": {"status-level": "all", "rustflags": ["@more"]}, "a-b": {"rustflags": ["--cfg", "fast"]}}});
        assert_eq!(one.allowed(&all).map(Value::Object), Ok(json!({"target": {"a-b": {"rustflags": ["--cfg", "fast"]}}})));
        assert_eq!(one.no_targets, ["nextest"]);
    }

    /// Only what this knows for sure gets to rustup, whatever TOML would make of the others.
    #[test]
    fn a_toolchain_file_has_nothing_but_names() {
        for good in [
            "1.85.0", " stable\n", "nightly-2026-01-01-x86_64-unknown-linux-gnu\r\n", "[toolchain]\nchannel = \"1.85.0\"\n", "[toolchain]\r\nchannel=\"stable\"", "\n[toolchain]\n",
            "# [\"\n\n[toolchain] # path = \"/x\"\nchannel = 'stable' # \"\ncomponents = [\"rustfmt\", 'clippy', # ]\n\t\"rust-src\",\n]\ntargets = []\nprofile = \"minimal\" # path",
        ] {
            assert!(only_names(good), "{good}");
        }
        for bad in [
            "", "/x", "../x", "a b", "a\nb", "-x", "a\0", "[toolchain]\npath = \"x\"", "[toolchain]\nchannel = \"/x\"", "[toolchain]\nchannel = \"../x\"", "[toolchain]\nchannel = \"\"", "[toolchain]\nchannel = x", "[toolchain]\nchannel",
            "[toolchain]\nchannel = \"a\"\npath = 'x'", "[toolchain]\ncomponents = [\"a\"] \npath = \"x\"", "[toolchain]\ncomponents = [\"a\"], path = \"x\"", "[toolchain]\ncomponents = [[\"a\"]]", "[toolchain]\ncomponents = [\"a", "toolchain.path = \"x\"",
            "toolchain = { path = \"x\" }", "[toolchain]\n\"path\" = \"x\"", "[toolchain]\n\"channel\" = \"x\"", "['toolchain']\npath = \"x\"", "[ toolchain ]\npath = \"x\"", "[toolchain]\nchannel = \"\"\"\na\"\"\"\npath = \"x\"",
            "[toolchain]\nnote = \"#\"\npath = \"x\"", "[toolchain]\rpath = \"x\"", "[toolchain]\nchannel = \"a\\u002fb\"", "[toolchain]\nchannel = \"a\"\n[more]\npath = \"x\"", "[more]\nx = 1\n[toolchain]\npath = \"x\"", "\u{feff}[toolchain]\npath = \"x\"",
            "[toolchain]\nchannel = \"a\" \u{85}path = \"x\"", "[toolchain]\nchannel = \"a\u{2028}b\"",
        ] {
            assert!(!only_names(bad), "{bad}");
        }
    }

    #[test]
    fn a_line_of_toml_says_the_same_as_json() {
        assert_eq!(toml(&json!({"a b": ["x\n\"y", 1, true], "c": {}})), r#"{ "a b" = ["x\n\"y", 1, true], "c" = {  } }"#);
    }
}
