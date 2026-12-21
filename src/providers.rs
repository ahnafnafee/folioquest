use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{fs, path::PathBuf};

#[derive(Clone, Default)]
pub struct Route {
    pub id: String,
    pub base: String,
    pub models: Vec<String>,
    pub anthropic: bool,
    pub azure: bool,
    key: String,
    env: String,
}
fn home() -> PathBuf {
    directories::BaseDirs::new().unwrap().home_dir().into()
}
pub const ANTHROPIC: &str = "Anthropic API";
const ANTHROPIC_BASE: &str = "https://api.anthropic.com";
pub const DEFAULT_MODEL: &str = "claude-sonnet-5-5";

// The installed reader and portable build share a per-user pointer. Never
// discover credentials from an untrusted working directory or PDF folder.
fn anthropic_file() -> Option<PathBuf> {
    let pointer = crate::system::home().join("anthropic-key-path.txt");
    let path = PathBuf::from(fs::read_to_string(pointer).ok()?.trim());
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn parse_key(contents: &str) -> Option<String> {
    contents
        .trim_start_matches('\u{feff}')
        .lines()
        .find_map(|line| {
            let line = line.trim();
            let (name, value) = line
                .strip_prefix("export ")
                .unwrap_or(line)
                .split_once('=')?;
            if !matches!(name.trim(), "CLAUDE_API_KEY" | "ANTHROPIC_API_KEY") {
                return None;
            }
            let v = value.trim();
            let v = if v.starts_with(['"', '\'']) {
                let quote = v.chars().next()?;
                v[1..].split_once(quote)?.0
            } else {
                v.split_whitespace().next()?
            };
            (!v.is_empty() && !v.starts_with('#') && v.bytes().all(|c| c.is_ascii_graphic()))
                .then(|| v.to_owned())
        })
}

pub fn anthropic_route() -> Option<Route> {
    anthropic_file()?;
    Some(Route {
        id: ANTHROPIC.into(),
        base: ANTHROPIC_BASE.into(),
        anthropic: true,
        models: [
            DEFAULT_MODEL,
            "claude-haiku-5-5",
            "claude-opus-5-5",
            "claude-sonnet-4-6",
        ]
        .map(String::from)
        .to_vec(),
        ..Route::default()
    })
}

impl Route {
    pub fn token(&self) -> Result<Option<String>> {
        if self.id == ANTHROPIC {
            ensure!(
                self.anthropic && self.base == ANTHROPIC_BASE,
                "Unexpected credential destination."
            );
            let path = anthropic_file().context("Anthropic key file unavailable.")?;
            let contents = fs::read_to_string(path).context("Cannot read Anthropic key file.")?;
            return Ok(Some(
                parse_key(&contents).context("Set CLAUDE_API_KEY in your key file.")?,
            ));
        }
        let value = self.key.trim();
        let token = if let Some(p) = value
            .strip_prefix("{file:")
            .and_then(|x| x.strip_suffix('}'))
        {
            let path = if let Some(rel) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
                home().join(rel)
            } else {
                PathBuf::from(p)
            };
            let path = path
                .canonicalize()
                .context("Configured provider key file not found.")?;
            ensure!(
                [
                    ".secrets",
                    "AppData/Local/OpenCode/provider-keys",
                    "AppData/Local/CyberFrost35B"
                ]
                .iter()
                .filter_map(|rel| home().join(rel).canonicalize().ok())
                .any(|dir| path.starts_with(dir)),
                "Use a provider key in a configured key directory."
            );
            fs::read_to_string(path).context("Cannot read provider key.")?
        } else if value.is_empty() || value.starts_with("{env:") {
            let name = value
                .strip_prefix("{env:")
                .and_then(|x| x.strip_suffix('}'))
                .unwrap_or(&self.env);
            if name.is_empty() {
                return Ok(None);
            }
            std::env::var(name).with_context(|| format!("Set {name} and restart FolioQuest."))?
        } else {
            value.to_string()
        };
        ensure!(!token.trim().is_empty(), "Empty provider credential.");
        Ok(Some(token.trim().to_string()))
    }
}
fn string(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
pub fn routes() -> Vec<Route> {
    let mut out: Vec<Route> = anthropic_route().into_iter().collect();
    if let Some(v) = fs::read(home().join(".config/opencode/opencode.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        if let Some(map) = v
            .get("providers")
            .or_else(|| v.get("provider"))
            .and_then(Value::as_object)
        {
            for (name, p) in map {
                let settings = p.get("settings").unwrap_or(&p["options"]);
                let models = p["models"]
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let azure = p["headers"]["api-key"].is_string();
                out.push(Route {
                    id: format!("OpenCode / {name}"),
                    base: string(&settings["baseURL"]),
                    models,
                    azure,
                    anthropic: string(&p["package"]).contains("anthropic"),
                    key: string(if azure {
                        &p["headers"]["api-key"]
                    } else {
                        &settings["apiKey"]
                    }),
                    env: string(&p["env"][0]),
                });
            }
        }
    }
    for profile in ["desktop", "headless", "web"] {
        let Ok(raw) = fs::read_to_string(
            home()
                .join(".dsh/profiles")
                .join(profile)
                .join("cordis.patch.yml"),
        ) else {
            continue;
        };
        let mut lines = raw.lines();
        while let Some(line) = lines.next() {
            if line.trim_end() != "    providers:" {
                continue;
            }
            let section = lines
                .by_ref()
                .take_while(|x| x.starts_with("      ") || x.trim().is_empty())
                .map(|x| x.get(6..).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("\n");
            let Ok(Value::Object(map)) = serde_yaml_ng::from_str::<Value>(&section) else {
                continue;
            };
            for (name, p) in map {
                let Some(ms) = p["models"].as_array() else {
                    continue;
                };
                let models = ms
                    .iter()
                    .map(|m| string(&m["id"]))
                    .filter(|s| !s.is_empty())
                    .collect();
                let key = string(&p["headers"]["Authorization"]);
                out.push(Route {
                    id: format!("DSH {profile} / {name}"),
                    base: string(&p["baseURL"]),
                    models,
                    anthropic: p["api"] == "anthropic-messages",
                    azure: name == "azure",
                    key: key.trim_start_matches("Bearer ").into(),
                    env: string(&p["apiKeyEnv"]),
                });
            }
        }
    }
    out.retain_mut(|r| {
        r.base = r.base.trim_end_matches('/').into();
        reqwest::Url::parse(&r.base).is_ok_and(|u| {
            matches!(u.scheme(), "https" | "http")
                && u.username().is_empty()
                && u.password().is_none()
                && u.query().is_none()
                && u.fragment().is_none()
        })
    });
    out
}

#[test]
fn key_reader_handles_windows_env_files() {
    assert_eq!(
        parse_key("\u{feff}# example\r\nexport CLAUDE_API_KEY = 'a=b' # note\r\n").as_deref(),
        Some("a=b")
    );
    assert_eq!(
        parse_key("ANTHROPIC_API_KEY=xyz # note").as_deref(),
        Some("xyz")
    );
    assert!(parse_key("OTHER_KEY=example\nCLAUDE_API_KEY=''").is_none());
    let route = Route {
        id: ANTHROPIC.into(),
        anthropic: true,
        base: "https://invalid.example".into(),
        ..Default::default()
    };
    assert!(route.token().is_err());
}
