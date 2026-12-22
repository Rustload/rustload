//! The description a plugin exports, and the values the user gave to its settings.

use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    sync::LazyLock,
};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

use super::network::Rules;
use crate::util::user_regex;

pub type Values = Map<String, Value>;

/// Longest value of a setting.
const MAX_VALUE: usize = 4096;

/// A text for the user: one for everybody, or one per language (`{ en: '…', fr: '…' }`), chosen by
/// the interface.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    Translated(BTreeMap<String, String>),
}

impl Default for Text {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

/// In English, or the first language there is.
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Plain(text) => text,
            Self::Translated(texts) => {
                texts.get("en").or_else(|| texts.values().next()).map(String::as_str).unwrap_or_default()
            }
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: Text,
    pub description: Text,
    pub version: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub hosts: Vec<String>,
    pub settings: Vec<Setting>,
    /// Regular expressions on links (hosters).
    pub matches: Vec<String>,
    /// Seconds to wait for other finished packages before `onFinished` is called for all of them.
    pub batch: u64,
    /// Names of the functions the plugin has.
    pub hooks: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Setting {
    pub key: String,
    pub label: Text,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub placeholder: Option<String>,
    pub help: Option<Text>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<Choice>,
    #[serde(default)]
    pub default: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Url,
    Secret,
    Toggle,
    Select,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: Text,
}

pub fn is_valid_id(id: &str) -> bool {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9][a-z0-9-]{0,39}$").expect("valid regex"));
    ID.is_match(id)
}

impl Manifest {
    pub fn parse(description: Value) -> Result<Self, String> {
        let manifest: Self = serde_json::from_value(description).map_err(|error| format!("invalid plugin: {error}"))?;
        manifest.check().map_err(|error| format!("invalid plugin: {error}"))?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), String> {
        if !is_valid_id(&self.id) {
            return Err("`id` must be made of lowercase letters, digits and dashes (40 at most)".into());
        }
        if self.name.to_string().trim().is_empty() {
            return Err("`name` is missing".into());
        }
        if self.homepage.as_ref().is_some_and(|page| !page.starts_with("https://") && !page.starts_with("http://")) {
            return Err("`homepage` must be a web address".into());
        }
        for host in &self.hosts {
            let valid = host.contains('.')
                && !host.starts_with('.')
                && host.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.".contains(c));
            if !valid {
                return Err(format!("`{host}` in `hosts` must be a domain name like example.com"));
            }
        }
        if self.batch > 300 {
            return Err("`batch` cannot exceed 300 seconds".into());
        }
        if self.has("resolve") == self.matches.is_empty() {
            return Err("a hoster needs both `matches` and `resolve`".into());
        }
        if self.has("expand") && !self.has("resolve") {
            return Err("`expand` needs `matches` and `resolve`".into());
        }
        self.patterns()?;
        let mut keys = HashSet::new();
        for setting in &self.settings {
            if setting.key.is_empty() || !keys.insert(&setting.key) {
                return Err(format!("the setting key `{}` is empty or used twice", setting.key));
            }
            if setting.kind == Kind::Select && setting.options.is_empty() {
                return Err(format!("the setting `{}` needs `options`", setting.key));
            }
            if !setting.default.is_null() {
                setting.accept(&setting.default).map_err(|error| format!("`default` of {}: {error}", setting.key))?;
            }
        }
        Ok(())
    }

    pub fn has(&self, hook: &str) -> bool {
        self.hooks.iter().any(|name| name == hook)
    }

    /// What the plugin does, as shown by the API.
    pub fn capabilities(&self) -> Vec<&'static str> {
        [
            ("onFinished", "finished"),
            ("onFailed", "failed"),
            ("resolve", "hoster"),
            ("organize", "organize"),
            ("test", "test"),
        ]
        .into_iter()
        .filter(|(hook, _)| self.has(hook))
        .map(|(_, capability)| capability)
        .collect()
    }

    pub fn patterns(&self) -> Result<Vec<Regex>, String> {
        self.matches
            .iter()
            .map(|pattern| user_regex(pattern).map_err(|_| format!("`{pattern}` in `matches` is not a valid rule")))
            .collect()
    }

    /// Every setting with its value, from what is stored or its default: plugins never see a
    /// missing one.
    pub fn values(&self, stored: &Values) -> Values {
        self.settings.iter().map(|setting| (setting.key.clone(), setting.value(stored))).collect()
    }

    /// The first required setting without a value.
    pub fn missing(&self, stored: &Values) -> Option<&Setting> {
        self.settings.iter().find(|setting| setting.required && !setting.is_set(stored))
    }

    pub fn secrets(&self, stored: &Values) -> Vec<String> {
        let secrets = self.settings.iter().filter(|setting| setting.kind == Kind::Secret);
        secrets.filter_map(|setting| setting.value(stored).as_str().map(str::to_owned)).collect()
    }

    pub fn rules(&self, stored: &Values) -> Rules {
        let mut rules = Rules { domains: self.hosts.clone(), trusted: Vec::new() };
        for setting in self.settings.iter().filter(|setting| setting.kind == Kind::Url) {
            let host = |value: &Value| Url::parse(value.as_str()?).ok()?.host_str().map(str::to_owned);
            // Only an address the user saved opens the local network, not one the author wrote.
            rules.trusted.extend(setting.stored(stored).and_then(host));
            rules.domains.extend(host(&setting.default));
        }
        rules
    }
}

impl Setting {
    /// The stored value, unless the plugin changed since and cannot use it anymore.
    fn stored<'a>(&self, stored: &'a Values) -> Option<&'a Value> {
        stored.get(&self.key).filter(|value| self.accept(value).is_ok())
    }

    pub fn value(&self, stored: &Values) -> Value {
        match self.stored(stored) {
            Some(value) => value.clone(),
            None if !self.default.is_null() => self.default.clone(),
            None if self.kind == Kind::Toggle => Value::Bool(false),
            None => Value::String(String::new()),
        }
    }

    pub fn is_set(&self, stored: &Values) -> bool {
        self.value(stored).as_str() != Some("")
    }

    /// Checks a value and returns it as stored.
    pub fn accept(&self, value: &Value) -> Result<Value, String> {
        if self.kind == Kind::Toggle {
            return value.as_bool().map(Value::Bool).ok_or_else(|| "expected true or false".into());
        }
        let text = value.as_str().ok_or("expected text")?.trim();
        if text.len() > MAX_VALUE {
            return Err("the value is too long".into());
        }
        let valid = text.is_empty()
            || match self.kind {
                Kind::Url => Url::parse(text).is_ok_and(|url| matches!(url.scheme(), "http" | "https")),
                Kind::Select => self.options.iter().any(|option| option.value == text),
                Kind::Text | Kind::Secret | Kind::Toggle => true,
            };
        match self.kind {
            _ if valid => Ok(text.into()),
            Kind::Url => Err("the address must start with http:// or https://".into()),
            _ => Err(format!("`{text}` is not one of the choices")),
        }
    }
}
