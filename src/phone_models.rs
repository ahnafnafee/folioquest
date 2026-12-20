//! The bridge sees a public menu. Only the desktop resolves a choice to a
//! configured endpoint and credentials.
use crate::{
    explain::{self, Config, PROVIDERS, Reply},
    providers::{self, Route},
};
use serde::Deserialize;
use serde_json::{Value, json};

struct Choice {
    name: String,
    models: Vec<String>,
    cfg: Config,
}
pub(super) struct Catalog {
    providers: Vec<Choice>,
    selected: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    provider: String,
    model: String,
    task: usize,
    prompt: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    id: u64,
    request: Question,
}

impl Catalog {
    pub(super) fn configured(cfg: &Config) -> Result<Self, String> {
        Self::new(cfg, providers::routes())
    }
    pub(super) fn new(cfg: &Config, routes: Vec<Route>) -> Result<Self, String> {
        let mut choices = Vec::new();
        let mut selected = 0;
        let mut add = |name: String, mut models: Vec<String>, config: Config, active: bool| {
            let current = config.model();
            if !current.is_empty() {
                models.insert(0, current.to_owned());
            }
            let mut seen = std::collections::HashSet::new();
            models.retain(|m| !m.trim().is_empty() && seen.insert(m.clone()));
            if models.is_empty() {
                return;
            }
            if active {
                selected = choices.len()
            }
            choices.push(Choice {
                name,
                models,
                cfg: config,
            });
        };
        for (index, name) in PROVIDERS.iter().enumerate() {
            let mut local = cfg.clone();
            local.route = None;
            local.imported.clear();
            local.provider = index;
            add(
                name.to_string(),
                Vec::new(),
                local,
                cfg.imported.is_empty() && cfg.provider == index,
            );
        }
        for route in routes {
            let mut imported = cfg.clone();
            imported.imported = route.id.clone();
            let models = route.models.clone();
            imported.route = Some(route);
            let selected = cfg.imported == imported.imported;
            add(imported.imported.clone(), models, imported, selected);
        }
        if choices.is_empty() {
            return Err("Choose a model in Explain on this PC before sharing models.".into());
        }
        Ok(Self {
            providers: choices,
            selected,
        })
    }

    pub(super) fn public(&self) -> Value {
        let list = self
            .providers
            .iter()
            .enumerate()
            .map(|(n, p)| json!({"id":format!("p{n}"),"name":p.name,"models":p.models}))
            .collect::<Vec<_>>();
        json!({"providers":list,"selected":{"id":format!("p{}",self.selected),"model":self.providers[self.selected].models[0]}})
    }

    fn resolve(&self, q: Question) -> Option<(Config, String)> {
        let index = q.provider.strip_prefix('p')?.parse::<usize>().ok()?;
        let choice = self.providers.get(index)?;
        if q.provider != format!("p{index}")
            || !choice.models.contains(&q.model)
            || q.task >= explain::TASKS.len()
            || q.prompt.trim().is_empty()
            || q.prompt.chars().count() > 420_000
        {
            return None;
        }
        let mut cfg = choice.cfg.clone();
        cfg.task = q.task;
        if cfg.imported.is_empty() {
            cfg.models[cfg.provider] = q.model
        } else {
            cfg.chosen.insert(cfg.imported.clone(), q.model);
        }
        let input = explain::phone_prompt(q.task, &q.prompt);
        Some((cfg, input))
    }

    pub(super) fn respond(
        &self,
        line: &str,
        cancel: async_channel::Receiver<()>,
    ) -> Option<String> {
        let Envelope { id, request } = serde_json::from_str(line).ok()?;
        let (status, body) = match self.resolve(request) {
            None => (400, json!({"error":"Choose a model from the paired PC."})),
            Some((cfg, input)) => {
                if cancel.is_closed() {
                    return None;
                }
                match explain::run_phone(cfg, input, cancel) {
                    Ok(Reply::Text(answer)) if answer.len() <= 128_000 => {
                        (200, json!({"answer":answer}))
                    }
                    // Provider errors may contain local paths, URLs or account details.
                    _ => (
                        502,
                        json!({"error":"The PC model could not answer. Check the provider on your PC or choose a smaller context."}),
                    ),
                }
            }
        };
        Some(json!({"id":id,"status":status,"body":body}).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_contains_only_public_choices_and_pins_models() {
        let mut cfg = Config::default();
        cfg.imported = "Research".into();
        cfg.models[0] = "desktop-model".into();
        cfg.chosen.insert("Research".into(), "chosen".into());
        cfg.research = "private research".into();
        let mut route = Route::default();
        route.id = "Research".into();
        route.base = "https://private.invalid".into();
        route.models = vec!["other".into(), "chosen".into()];
        let menu = Catalog::new(&cfg, vec![route]).unwrap();
        assert_eq!(
            menu.public(),
            json!({"providers":[{"id":"p0","name":"LM Studio","models":["desktop-model"]},{"id":"p1","name":"Research","models":["chosen","other"]}],"selected":{"id":"p1","model":"chosen"}})
        );
        let question = |model: &str| Question {
            provider: "p1".into(),
            model: model.into(),
            task: 0,
            prompt: "A passage".into(),
        };
        assert!(menu.resolve(question("desktop-model")).is_none());
        let (resolved, prompt) = menu.resolve(question("other")).unwrap();
        assert_eq!(resolved.model(), "other");
        assert_eq!(resolved.base(), "https://private.invalid");
        assert!(prompt.contains("|||"));
        assert_eq!(cfg.model(), "chosen");
    }
}
