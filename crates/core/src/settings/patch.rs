//! The patch engine: every settings change sets or removes one path of a key's stored JSON. The patches of one change
//! are written in one `BEGIN IMMEDIATE` transaction; each key's stored value is read, patched and checked readable
//! before it is saved, so fields the app doesn't know survive and a value it can't read is never overwritten (the
//! change fails instead). The keys whose value changed are returned, for `SettingChanged`.

use rusqlite::{Connection, TransactionBehavior};
use serde::Serialize;
use serde_json::{Map, Value};

use super::keys::{SettingKey, parse_stored_value};
use super::values::get_setting;
use crate::{Error, Result, now_ms};

/// One path of one key's JSON, set to a value or removed. An empty path is the whole value; removing it deletes the
/// setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    pub key: SettingKey,
    pub path: Vec<String>,
    /// None: remove.
    pub value: Option<Value>,
}

impl Patch {
    /// Sets the key's whole value.
    pub fn set(key: SettingKey, value: impl Serialize) -> Patch {
        Patch::set_at(key, &[], value)
    }

    /// Sets one field (a path of object keys) of the key's value.
    pub fn set_at(key: SettingKey, path: &[&str], value: impl Serialize) -> Patch {
        Patch {
            key,
            path: path.iter().map(|p| p.to_string()).collect(),
            value: Some(serde_json::to_value(value).unwrap_or(Value::Null)),
        }
    }

    /// Removes one field of the key's value.
    pub fn remove_at(key: SettingKey, path: &[&str]) -> Patch {
        Patch {
            key,
            path: path.iter().map(|p| p.to_string()).collect(),
            value: None,
        }
    }
}

/// Writes `patches` in one transaction; returns the keys whose stored value changed, in the order first patched.
pub fn write_patches(conn: &mut Connection, patches: &[Patch]) -> Result<Vec<SettingKey>> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut keys: Vec<SettingKey> = Vec::new();
    for patch in patches {
        if !keys.contains(&patch.key) {
            keys.push(patch.key);
        }
    }
    let mut changed = Vec::new();
    for key in keys {
        let old = get_setting(&tx, key.as_str())?.map(|text| parse_stored_value(&text));
        if old.as_ref().is_some_and(|value| !key.is_readable(value)) {
            return Err(Error::Conflict(format!(
                "the {key} setting holds a value that can't be read; it was left as it is"
            )));
        }
        let mut value = old.clone();
        for patch in patches.iter().filter(|p| p.key == key) {
            patch_path(&mut value, &patch.path, patch.value.clone(), key)?;
        }
        if value.as_ref().is_some_and(|value| !key.is_readable(value)) {
            return Err(Error::InvalidInput(format!("not a value of the {key} setting")));
        }
        if value == old {
            continue;
        }
        match value {
            Some(value) => {
                tx.execute(
                    "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                    rusqlite::params![key.as_str(), value.to_string(), now_ms()],
                )?;
            }
            None => {
                tx.execute("DELETE FROM settings WHERE key = ?1", [key.as_str()])?;
            }
        }
        changed.push(key);
    }
    tx.commit()?;
    Ok(changed)
}

/// Sets or removes `path` in `value` (None: the setting is absent), creating the objects on the way.
fn patch_path(value: &mut Option<Value>, path: &[String], new: Option<Value>, key: SettingKey) -> Result<()> {
    let Some((last, parents)) = path.split_last() else {
        *value = new;
        return Ok(());
    };
    let unreadable = || Error::Conflict(format!("the {key} setting isn't an object at {}", path.join(".")));
    let root = value.get_or_insert_with(|| Value::Object(Map::new()));
    if root.is_null() {
        *root = Value::Object(Map::new());
    }
    let mut object = root.as_object_mut().ok_or_else(unreadable)?;
    for parent in parents {
        let child = object
            .entry(parent.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        if child.is_null() {
            *child = Value::Object(Map::new());
        }
        object = child.as_object_mut().ok_or_else(unreadable)?;
    }
    match new {
        Some(new) => {
            object.insert(last.clone(), new);
        }
        None => {
            object.remove(last);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::settings::values::{SettingsSetInput, set_setting};
    use serde_json::json;

    pub(crate) fn open_settings_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER)")
            .unwrap();
        conn
    }

    pub(crate) fn save(conn: &Connection, key: &str, value: &str) {
        set_setting(
            conn,
            &SettingsSetInput {
                key: key.into(),
                value: value.into(),
            },
        )
        .unwrap();
    }

    pub(crate) fn stored(conn: &Connection, key: SettingKey) -> Option<Value> {
        get_setting(conn, key.as_str())
            .unwrap()
            .map(|text| parse_stored_value(&text))
    }

    #[test]
    fn a_patch_changes_only_its_path_and_keeps_unknown_fields() {
        let mut conn = open_settings_db();
        save(
            &conn,
            "notifications",
            r#"{"chatReplies":true,"zzUnknown":1,"nested":{"a":1}}"#,
        );
        let patches = [
            Patch::set_at(SettingKey::Notifications, &["chatReplies"], false),
            Patch::set_at(SettingKey::Notifications, &["nested", "b"], 2),
        ];
        assert_eq!(
            write_patches(&mut conn, &patches).unwrap(),
            vec![SettingKey::Notifications]
        );
        assert_eq!(
            stored(&conn, SettingKey::Notifications),
            Some(json!({ "chatReplies": false, "zzUnknown": 1, "nested": { "a": 1, "b": 2 } }))
        );
    }

    #[test]
    fn an_unreadable_value_is_never_overwritten() {
        let mut conn = open_settings_db();
        save(&conn, "notifications", "not json at all");
        let error = write_patches(
            &mut conn,
            &[Patch::set_at(SettingKey::Notifications, &["chatReplies"], false)],
        )
        .unwrap_err();
        assert!(matches!(error, Error::Conflict(_)), "{error:?}");
        assert_eq!(
            get_setting(&conn, "notifications").unwrap().as_deref(),
            Some("not json at all")
        );
    }

    #[test]
    fn a_failed_key_writes_none_of_the_change() {
        let mut conn = open_settings_db();
        save(&conn, "autoTranscribe", "7");
        let patches = [
            Patch::set(SettingKey::LiveTranscription, true),
            Patch::set(SettingKey::AutoTranscribe, true),
        ];
        assert!(write_patches(&mut conn, &patches).is_err());
        assert_eq!(stored(&conn, SettingKey::LiveTranscription), None);
    }

    #[test]
    fn an_unchanged_value_is_not_reported() {
        let mut conn = open_settings_db();
        let patch = [Patch::set(SettingKey::ChatTitles, false)];
        assert_eq!(write_patches(&mut conn, &patch).unwrap(), vec![SettingKey::ChatTitles]);
        assert!(write_patches(&mut conn, &patch).unwrap().is_empty());
        assert_eq!(
            write_patches(&mut conn, &[Patch::remove_at(SettingKey::ChatTitles, &[])]).unwrap(),
            vec![SettingKey::ChatTitles]
        );
        assert_eq!(stored(&conn, SettingKey::ChatTitles), None);
    }
}
