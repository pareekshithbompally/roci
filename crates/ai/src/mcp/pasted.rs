//! Keys in an MCP configuration the user pastes: found, held back, and named by a placeholder (`{{LINEAR_API_KEY}}`), so
//! the model and the saved chat never hold them. The values go back in only as the server is saved.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

/// What a name ends with when its value is a secret.
const SECRET_NAME: &str = r"[A-Za-z0-9_-]*(?:api[_-]?key|access[_-]?key|private[_-]?key|token|secret|password|passwd|pwd|authorization|bearer|key)";

#[expect(clippy::expect_used, reason = "fixed patterns, built by the tests")]
static PATTERNS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
        // "NAME": "value", and "--flag", "value" in a list of arguments.
        format!(r#"(?i)(?P<before>"-{{0,2}}(?P<name>{SECRET_NAME})"\s*[:,]\s*")(?P<value>[^"]+)"#),
        // NAME=value, ?name=value and --flag=value, the value quoted or not.
        format!(r#"(?i)(?P<before>\b(?P<name>{SECRET_NAME})=["']?)(?P<value>[^\s"'&,}}\]]+)"#),
        // --flag value.
        format!(r#"(?i)(?P<before>--(?P<name>{SECRET_NAME})\s+["']?)(?P<value>[^\s"'&,}}\]-][^\s"'&,}}\]]*)"#),
        // A header: Authorization: Bearer value.
        r#"(?i)(?P<before>\b(?P<name>authorization|[a-z-]*api-key)\s*:\s*)(?P<value>(?:(?:bearer|basic|token)\s+)?[^\s"',}]+)"#.to_owned(),
    ]
    .map(|pattern| Regex::new(&pattern).expect("a fixed pattern"))
});

#[expect(clippy::expect_used, reason = "a fixed pattern, built by the tests")]
static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{([A-Za-z0-9_-]+)\}\}").expect("a fixed pattern"));

/// Values held back, by name; None: one name with two different values, so neither is used unasked.
pub type HeldKeys = BTreeMap<String, Option<String>>;

/// Whether `value` stands for a key the user has yet to give.
fn is_placeholder(value: &str) -> bool {
    let value = value.trim();
    let lowered = value.to_lowercase();
    value.is_empty()
        || value.starts_with(['<', '$', '{', '['])
        || lowered.starts_with("your")
        || lowered.chars().all(|c| matches!(c, 'x' | '*' | '.' | '…'))
}

fn make_placeholder(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

/// Whether `text` holds an MCP server's configuration.
fn looks_like_config(text: &str) -> bool {
    let lowered = text.to_lowercase();
    lowered.contains("mcp") || lowered.contains("\"command\"")
}

/// `text` with the keys of any MCP configuration in it replaced by their names, and the keys.
pub fn hold_back_keys(text: &str) -> (String, HeldKeys) {
    let mut held = HeldKeys::new();
    if !looks_like_config(text) {
        return (text.to_owned(), held);
    }
    let mut shown = text.to_owned();
    for pattern in PATTERNS.iter() {
        shown = pattern
            .replace_all(&shown, |found: &Captures<'_>| {
                let (before, name, value) = (&found["before"], &found["name"], &found["value"]);
                if is_placeholder(value) {
                    return found[0].to_owned();
                }
                add_held_key(&mut held, name, value);
                format!("{before}{}", make_placeholder(name))
            })
            .into_owned();
    }
    (shown, held)
}

/// Keeps `value` under `name`; a second, different value makes the name ambiguous.
pub fn add_held_key(held: &mut HeldKeys, name: &str, value: &str) {
    held.entry(name.to_owned())
        .and_modify(|kept| {
            if kept.as_deref() != Some(value) {
                *kept = None;
            }
        })
        .or_insert_with(|| Some(value.to_owned()));
}

/// `entry` with every key it holds or leaves open as a placeholder, and the names of those placeholders.
pub fn name_needed_keys(entry: &mut Value) -> Vec<String> {
    for field in ["env", "headers"] {
        let Some(pairs) = entry.get_mut(field).and_then(Value::as_object_mut) else {
            continue;
        };
        for (name, value) in pairs {
            let text = value.as_str().unwrap_or_default();
            if !PLACEHOLDER.is_match(text) && (is_placeholder(text) || is_secret_name(name)) {
                *value = Value::String(make_placeholder(name));
            }
        }
    }
    let (shown, _) = hold_back_keys(&format!("\"command\" {entry}"));
    if let Ok(held) = serde_json::from_str(shown.trim_start_matches("\"command\" ")) {
        *entry = held;
    }
    let names: BTreeSet<String> = PLACEHOLDER
        .captures_iter(&entry.to_string())
        .map(|found| found[1].to_owned())
        .collect();
    names.into_iter().collect()
}

fn is_secret_name(name: &str) -> bool {
    Regex::new(&format!("(?i)^{SECRET_NAME}$")).is_ok_and(|pattern| pattern.is_match(name))
}

/// `entry` with its placeholders replaced by `keys`; Err names the first key missing.
pub fn fill_keys(entry: &Value, keys: &BTreeMap<String, String>) -> Result<Value, String> {
    Ok(match entry {
        Value::String(text) => {
            let missing = PLACEHOLDER
                .captures_iter(text)
                .map(|found| found[1].to_owned())
                .find(|name| keys.get(name).is_none_or(|key| key.trim().is_empty()));
            if let Some(name) = missing {
                return Err(name);
            }
            let filled = PLACEHOLDER.replace_all(text, |found: &Captures<'_>| keys[&found[1]].trim().to_owned());
            Value::String(filled.into_owned())
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| fill_keys(item, keys))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, value)| Ok((name.clone(), fill_keys(value, keys)?)))
                .collect::<Result<_, String>>()?,
        ),
        other => other.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_in_a_pasted_configuration_never_reach_the_model() {
        let text = r#"Add this MCP: {"mcpServers":{"linear":{"command":"npx","args":["-y","linear-mcp","--api-key","lin_123"],
            "env":{"LINEAR_API_KEY":"lin_456","LOG_LEVEL":"debug","OTHER_TOKEN":"<your token>"},
            "url":"https://x.dev/mcp?token=tok_789&v=2","headers":{"Authorization":"Bearer abc.def"}}}}"#;
        let (shown, held) = hold_back_keys(text);
        for secret in ["lin_123", "lin_456", "tok_789", "abc.def"] {
            assert!(!shown.contains(secret), "{secret} is still in {shown}");
        }
        assert!(shown.contains("\"LINEAR_API_KEY\":\"{{LINEAR_API_KEY}}\""));
        assert!(shown.contains("debug") && shown.contains("&v=2") && shown.contains("<your token>"));
        assert_eq!(held["Authorization"].as_deref(), Some("Bearer abc.def"));
        assert_eq!(held["LINEAR_API_KEY"].as_deref(), Some("lin_456"));
        let command = "claude mcp add x --header \"Authorization: Bearer abc\" -e API_KEY=k1 -- npx x";
        let (shown, held) = hold_back_keys(command);
        assert!(!shown.contains("Bearer abc") && !shown.contains("k1"), "{shown}");
        assert_eq!(held.len(), 2);
        let (shown, _) = hold_back_keys("npx linear-mcp --api-key lin_1 --token='t-2' --verbose");
        assert!(
            !shown.contains("lin_1") && !shown.contains("t-2") && shown.contains("--verbose"),
            "{shown}"
        );
        let chat = "my password=hunter2 is weak";
        assert_eq!(hold_back_keys(chat).0, chat);
    }

    #[test]
    fn one_name_with_two_values_is_asked_for() {
        let (_, held) = hold_back_keys(r#"mcp {"a":{"env":{"API_KEY":"one"}},"b":{"env":{"API_KEY":"two"}}}"#);
        assert_eq!(held["API_KEY"], None);
    }

    #[test]
    fn a_servers_keys_are_named_then_filled_in() {
        let mut entry =
            json!({ "command": "npx", "args": ["-y", "x"], "env": { "API_KEY": "leaked", "REGION": "eu", "URL": "" } });
        assert_eq!(name_needed_keys(&mut entry), ["API_KEY", "URL"]);
        assert!(!entry.to_string().contains("leaked"));
        let mut keys = BTreeMap::from([("API_KEY".to_owned(), "k".to_owned())]);
        assert_eq!(fill_keys(&entry, &keys), Err("URL".to_owned()));
        keys.insert("URL".into(), "u".into());
        let filled = fill_keys(&entry, &keys).unwrap_or_default();
        assert_eq!(filled["env"], json!({ "API_KEY": "k", "REGION": "eu", "URL": "u" }));
    }
}
