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
impl Route {
    pub fn token(&self) -> Result<Option<String>> {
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
    let mut out = vec![];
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
