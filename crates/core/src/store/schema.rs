use rusqlite::{Connection, OptionalExtension};

use serde_json::{Map, Value, json};

use crate::knowledge::graph::{query_rows, run_cypher};
use crate::knowledge::{
    EntityId, EntityRef, PROJECT, adopt_settings_profile, move_links, resolve_entity, separate_heard_names,
};
use crate::meetings::due::normalize_due;
use crate::secrets::{Secrets, read_key_in_settings, write_key_in_settings};
use crate::{Error, Result};

/// The schema version this build creates and reads.
pub const SCHEMA_VERSION: u32 = 37;

/// Search's embedding model and its vectors' length.
pub const DEFAULT_MODEL: &str = "embeddinggemma-2";
pub const DEFAULT_DIM: u32 = 768;
/// The piece type of a page or image embedded as a picture: a vector with a label, kept out of the keyword index.
pub const PICTURE_PIECE: &str = "picture";

unsafe extern "C" {
    /// GraphQLite's entry point, compiled in by build.rs.
    fn sqlite3_graphqlite_init(
        db: *mut rusqlite::ffi::sqlite3,
        err: *mut *mut std::os::raw::c_char,
        api: *const rusqlite::ffi::sqlite3_api_routines,
    ) -> std::os::raw::c_int;
}

/// The entry point every SQLite extension has.
type ExtensionEntry = unsafe extern "C" fn(
    *mut rusqlite::ffi::sqlite3,
    *mut *mut std::os::raw::c_char,
    *const rusqlite::ffi::sqlite3_api_routines,
) -> std::os::raw::c_int;

/// Registers the store's SQLite extensions for every connection opened after: sqlite-vec and GraphQLite.
pub fn register_extensions() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: sqlite-vec's entry point is cast to the signature `sqlite3_auto_extension` expects, before any open.
        unsafe {
            rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute::<*const (), ExtensionEntry>(
                sqlite_vec::sqlite3_vec_init as *const (),
            )));
            rusqlite::ffi::sqlite3_auto_extension(Some(sqlite3_graphqlite_init as ExtensionEntry));
        }
    });
}

/// Creates the schema, or brings a v10–v36 database to the current version with its data; any other version is refused.
pub fn migrate_schema(conn: &Connection, secrets: &Secrets) -> Result<()> {
    match read_schema_version(conn)? {
        0 => create_schema(conn)?,
        version @ 10..=36 => upgrade_from_version(conn, version, secrets)?,
        SCHEMA_VERSION => {}
        found if found > SCHEMA_VERSION => {
            return Err(Error::NewerData {
                found,
                supported: SCHEMA_VERSION,
            });
        }
        other => {
            let e =
                format!("the database is schema v{other}, this build is v{SCHEMA_VERSION}: remove it to start fresh");
            tracing::error!("{e}");
            return Err(Error::Database(e));
        }
    }
    match_embedding_model(conn)
}

/// v10 → v11: the index-state tables nothing reads any more go.
fn upgrade_to_v11(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v11: {}", e)))?;
    tx.execute_batch(
        "DROP TABLE IF EXISTS meeting_index_state;
         DROP TABLE IF EXISTS chat_index_state;
         CREATE INDEX IF NOT EXISTS idx_usage_session ON usage_log(session_id);",
    )
    .map_err(|e| Error::Database(format!("v11: {}", e)))?;
    write_schema_version(&tx, 11)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v11: {}", e)))?;
    tracing::info!("Schema v10→v11 (index state dropped, usage by session indexed)");
    Ok(())
}

/// v11 → v12: API keys stop being plain text.
fn upgrade_to_v12(conn: &Connection, secrets: &Secrets) -> Result<()> {
    let rows: Vec<(String, Option<String>, Option<String>)> = conn
        .prepare("SELECT provider, api_key_encrypted, data FROM providers")
        .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect())
        .map_err(|e| Error::Database(format!("v12 read providers: {}", e)))?;
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v12: {}", e)))?;
    tx.execute_batch("ALTER TABLE providers ADD COLUMN api_key BLOB;")
        .map_err(|e| Error::Database(format!("v12 key column: {}", e)))?;
    for (provider, column, data) in rows {
        let key = column
            .filter(|k| !k.trim().is_empty())
            .or_else(|| read_key_in_settings(data.as_deref()));
        let sealed = key.map(|key| secrets.seal_key(key.trim())).transpose()?;
        tx.execute(
            "UPDATE providers SET data = ?2, api_key = ?3 WHERE provider = ?1",
            rusqlite::params![provider, write_key_in_settings(data, ""), sealed],
        )
        .map_err(|e| Error::Database(format!("v12 {provider}: {}", e)))?;
    }
    tx.execute_batch("ALTER TABLE providers DROP COLUMN api_key_encrypted;")
        .map_err(|e| Error::Database(format!("v12: {}", e)))?;
    write_schema_version(&tx, 12)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v12: {}", e)))?;
    tracing::info!("Schema v11→v12 (API keys encrypted in their rows)");
    Ok(())
}

/// Each step from `version` up, in order.
fn upgrade_from_version(conn: &Connection, version: u32, secrets: &Secrets) -> Result<()> {
    if version <= 10 {
        upgrade_to_v11(conn)?;
    }
    if version <= 11 {
        upgrade_to_v12(conn, secrets)?;
    }
    if version <= 12 {
        upgrade_to_v13(conn)?;
    }
    if version <= 13 {
        upgrade_to_v14(conn)?;
    }
    if version <= 14 {
        upgrade_to_v15(conn)?;
    }
    if version <= 15 {
        upgrade_to_v16(conn)?;
    }
    if version <= 16 {
        upgrade_to_v17(conn)?;
    }
    if version <= 17 {
        upgrade_to_v18(conn)?;
    }
    if version <= 18 {
        upgrade_to_v19(conn)?;
    }
    if version <= 19 {
        upgrade_to_v20(conn)?;
    }
    if version <= 20 {
        upgrade_to_v21(conn)?;
    }
    if version <= 21 {
        upgrade_to_v22(conn)?;
    }
    if version <= 22 {
        upgrade_to_v23(conn)?;
    }
    if version <= 23 {
        upgrade_to_v24(conn)?;
    }
    if version <= 24 {
        upgrade_to_v25(conn)?;
    }
    if version <= 25 {
        upgrade_to_v26(conn)?;
    }
    if version <= 26 {
        upgrade_to_v27(conn)?;
    }
    if version <= 27 {
        upgrade_to_v28(conn)?;
    }
    if version <= 28 {
        upgrade_to_v29(conn)?;
    }
    if version <= 29 {
        upgrade_to_v30(conn)?;
    }
    if version <= 30 {
        upgrade_to_v31(conn)?;
    }
    if version <= 31 {
        upgrade_to_v32(conn)?;
    }
    if version <= 32 {
        upgrade_to_v33(conn)?;
    }
    if version <= 33 {
        upgrade_to_v34(conn)?;
    }
    if version <= 34 {
        upgrade_to_v35(conn)?;
    }
    if version <= 35 {
        upgrade_to_v36(conn)?;
    }
    upgrade_to_v37(conn)
}

/// v36 → v37: a dictation waiting on a device says which computer it is for.
fn upgrade_to_v37(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if !has_column(&tx, "dictations", "computer")? {
        tx.execute_batch("ALTER TABLE dictations ADD COLUMN computer TEXT;")?;
    }
    write_schema_version(&tx, 37)?;
    tx.commit()?;
    tracing::info!("Schema v36→v37 (a waiting dictation names its computer)");
    Ok(())
}

/// The names each summary heard and the relations it stated between them, and the names the user removed from People.
const MEETING_NAMES_DDL: &str = "
    CREATE TABLE IF NOT EXISTS meeting_names (
        meeting_id TEXT    NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
        kind       TEXT    NOT NULL,
        name_key   TEXT    NOT NULL,
        name       TEXT    NOT NULL,
        -- Who the user said it is; none with by_user: no one of theirs.
        entity_id  TEXT,
        by_user    INTEGER NOT NULL DEFAULT 0,
        -- 0: an earlier summary heard it; what the user said about it waits for the name to come back.
        heard      INTEGER NOT NULL DEFAULT 1,
        PRIMARY KEY (meeting_id, kind, name_key)
    );
    CREATE INDEX IF NOT EXISTS idx_meeting_names_name ON meeting_names(kind, name_key);
    CREATE TABLE IF NOT EXISTS meeting_relations (
        meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
        from_key   TEXT NOT NULL,
        relation   TEXT NOT NULL,
        to_key     TEXT NOT NULL,
        PRIMARY KEY (meeting_id, from_key, relation, to_key)
    );
    CREATE TABLE IF NOT EXISTS dismissed_names (
        kind     TEXT NOT NULL,
        name_key TEXT NOT NULL,
        PRIMARY KEY (kind, name_key)
    );";

/// v35 → v36: a name only heard in a meeting stays with the meeting; People keeps who the user deals with.
fn upgrade_to_v36(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(MEETING_NAMES_DDL)?;
    if !has_column(&tx, "meeting_versions", "knowledge")? {
        tx.execute_batch("ALTER TABLE meeting_versions ADD COLUMN knowledge TEXT;")?;
    }
    separate_heard_names(&tx)?;
    write_schema_version(&tx, 36)?;
    tx.commit()?;
    tracing::info!("Schema v35→v36 (names only heard stay with their meetings)");
    Ok(())
}

/// v34 → v35: a routine can do without a skill.
fn upgrade_to_v35(conn: &Connection) -> Result<()> {
    // Dropping a table deletes its rows first: with foreign keys on, every run and its chat would go with them.
    conn.pragma_update(None, "foreign_keys", false)?;
    let upgraded = rebuild_routines(conn);
    conn.pragma_update(None, "foreign_keys", true)?;
    upgraded?;
    tracing::info!("Schema v34→v35 (a routine's skill is optional)");
    Ok(())
}

/// Makes `routines` again as `ROUTINES_DDL` has it, with its rows; refused while foreign keys are on.
fn rebuild_routines(conn: &Connection) -> Result<()> {
    if conn.pragma_query_value(None, "foreign_keys", |row| row.get::<_, bool>(0))? {
        return Err(Error::Database("v35: foreign keys are still on".into()));
    }
    let columns =
        "id, name, skill_id, request, starts_on, model, tools, notify, enabled, next_run_at, created_at, updated_at";
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(&format!(
        "CREATE TEMP TABLE routines_v34 AS SELECT {columns} FROM main.routines;
         DROP TABLE main.routines;"
    ))?;
    tx.execute_batch(ROUTINES_DDL)?;
    tx.execute_batch(&format!(
        "INSERT INTO main.routines ({columns}) SELECT {columns} FROM temp.routines_v34;
         DROP TABLE temp.routines_v34;"
    ))?;
    write_schema_version(&tx, 35)?;
    tx.commit()?;
    Ok(())
}

/// v33 → v34: other names keep how they were written, and who the user is moves from Settings to their own card.
fn upgrade_to_v34(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if !has_column(&tx, "entity_names", "name")? {
        tx.execute_batch("ALTER TABLE entity_names ADD COLUMN name TEXT;")?;
    }
    move_settings_profile(&tx)?;
    write_schema_version(&tx, 34)?;
    tx.commit()?;
    tracing::info!("Schema v33→v34 (cards the user fills in)");
    Ok(())
}

/// Moves `personalization.profile` onto the user's card; settings that can't be read stay as they are.
fn move_settings_profile(conn: &Connection) -> Result<()> {
    let Some(mut personalization) = read_personalization_fields(conn)? else {
        return Ok(());
    };
    let Some(profile) = personalization.remove("profile") else {
        return Ok(());
    };
    let text = |key: &str| profile.get(key).and_then(Value::as_str).unwrap_or_default();
    let (name, about) = (text("name"), text("about"));
    if !name.trim().is_empty() || !about.trim().is_empty() {
        adopt_settings_profile(conn, name, about, crate::now_ms())?;
    }
    write_personalization_fields(conn, personalization)
}

/// The stored personalization's fields; none when unset or unreadable.
fn read_personalization_fields(conn: &Connection) -> Result<Option<Map<String, Value>>> {
    let stored: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'personalization'", [], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(stored.and_then(|text| serde_json::from_str(&text).ok()))
}

fn write_personalization_fields(conn: &Connection, fields: Map<String, Value>) -> Result<()> {
    conn.execute(
        "UPDATE settings SET value = ?1 WHERE key = 'personalization'",
        [Value::Object(fields).to_string()],
    )?;
    Ok(())
}

/// v32 → v33: routines and their runs, a run's chat, and the routines the app starts with.
fn upgrade_to_v33(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if !has_column(&tx, "chats", "run_id")? {
        tx.execute_batch("ALTER TABLE chats ADD COLUMN run_id TEXT REFERENCES runs(id) ON DELETE CASCADE;")?;
    }
    create_routines(&tx)?;
    write_schema_version(&tx, 33)?;
    tx.commit()?;
    tracing::info!("Schema v32→v33 (routines and their runs)");
    Ok(())
}

/// The routines' tables, then the app's skills and the routines that use them.
fn create_routines(conn: &Connection) -> Result<()> {
    conn.execute_batch(ROUTINES_DDL)?;
    let now = crate::now_ms();
    crate::skills::write_app_skill_rows(conn, now)?;
    crate::routines::add_app_routines(conn, now)
}

/// v31 → v32: skills, and the prompts saved in Personalization become the user's first ones.
fn upgrade_to_v32(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(SKILLS_DDL)?;
    move_saved_prompts(&tx)?;
    write_schema_version(&tx, 32)?;
    tx.commit()?;
    tracing::info!("Schema v31→v32 (skills, with the saved prompts)");
    Ok(())
}

/// Moves `personalization.savedPrompts` into `skills`; prompts that can't be read stay where they are.
fn move_saved_prompts(conn: &Connection) -> Result<()> {
    let Some(mut personalization) = read_personalization_fields(conn)? else {
        return Ok(());
    };
    let Some(prompts) = personalization.get("savedPrompts") else {
        return Ok(());
    };
    let Some(prompts) = read_saved_prompts(prompts) else {
        tracing::error!("The saved prompts can't be read: they stay in personalization");
        return Ok(());
    };
    let now = crate::now_ms();
    let mut taken = std::collections::HashSet::new();
    for (name, prompt) in prompts {
        let mut free = name.clone();
        let mut number = 2;
        while !taken.insert(free.to_lowercase()) {
            free = format!("{name} {number}");
            number += 1;
        }
        conn.execute(
            "INSERT INTO skills (id, name, body, source, created_at, updated_at) VALUES (?1, ?2, ?3, 'user', ?4, ?4)",
            rusqlite::params![crate::new_id(), free, prompt, now],
        )?;
    }
    personalization.remove("savedPrompts");
    write_personalization_fields(conn, personalization)
}

/// Each saved prompt's name and text; None when any can't be read.
fn read_saved_prompts(prompts: &Value) -> Option<Vec<(String, String)>> {
    prompts
        .as_array()?
        .iter()
        .map(|prompt| {
            let name = crate::collapse_spaces(prompt.get("name")?.as_str()?);
            let text = prompt.get("prompt")?.as_str()?.to_owned();
            Some((if name.is_empty() { "Prompt".to_owned() } else { name }, text))
        })
        .collect()
}

/// v30 → v31: a meeting keeps its previous version, the names it is told, who spoke when, and that it is being redone.
fn upgrade_to_v31(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let columns = [
        ("names", "TEXT"),
        ("spoken", "TEXT"),
        ("redoing", "INTEGER NOT NULL DEFAULT 0"),
    ];
    for (column, kind) in columns {
        if !has_column(&tx, "meetings", column)? {
            tx.execute_batch(&format!("ALTER TABLE meetings ADD COLUMN {column} {kind};"))?;
        }
    }
    tx.execute_batch(MEETING_VERSIONS_DDL)?;
    write_schema_version(&tx, 31)?;
    tx.commit()?;
    tracing::info!("Schema v30→v31 (meeting versions, names and speakers)");
    Ok(())
}

/// v29 → v30: an artifact keeps its earlier pages.
fn upgrade_to_v30(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(ARTIFACT_VERSIONS_DDL)?;
    write_schema_version(&tx, 30)?;
    tx.commit()?;
    tracing::info!("Schema v29→v30 (artifact versions)");
    Ok(())
}

/// A built-in tool's name before v29 as it is now; none for any other name.
fn rename_tool(name: &str) -> Option<&'static str> {
    match name {
        "find" | "read" => Some("roci_knowledge"),
        "suggest_todo" => Some("roci_todo"),
        "suggest_memory" => Some("roci_memory"),
        "show" => Some("roci_chart"),
        "generate_image" => Some("roci_image"),
        "generate_audio" => Some("roci_audio"),
        _ => None,
    }
}

/// An action or scope a tool took before v29 as it is now; none where it is unchanged.
fn rename_tool_value(tool: &str, field: &str, value: &str) -> Option<&'static str> {
    match (tool, field, value) {
        ("find", "in", "knowledge") => Some("people_and_projects"),
        ("suggest_todo", "action", "add") => Some("create"),
        ("suggest_memory", "action", "save") => Some("create"),
        ("suggest_memory", "action", "forget") => Some("delete"),
        ("roci_settings", "action", "suggest") => Some("update"),
        _ => None,
    }
}

/// Renames `field` of `object` when `tool` took another value there before v29; whether it did.
fn rename_tool_field(object: Option<&mut Value>, tool: &str, field: &str) -> bool {
    let Some(slot) = object.and_then(|o| o.get_mut(field)) else {
        return false;
    };
    let Some(new) = slot.as_str().and_then(|old| rename_tool_value(tool, field, old)) else {
        return false;
    };
    *slot = json!(new);
    true
}

/// Brings one of our own tool calls (no `server`) to its v29 name, action and scope; whether anything changed.
fn rename_tool_part(part: &mut Value) -> bool {
    let old = match part
        .get("type")
        .and_then(Value::as_str)
        .and_then(|t| t.strip_prefix("tool-"))
    {
        Some(name) if part.get("server").is_none() => name.to_owned(),
        _ => return false,
    };
    let mut changed = false;
    if let Some(new) = rename_tool(&old) {
        part["type"] = json!(format!("tool-{new}"));
        if let Some(name) = part.pointer_mut("/output/meta/tool_name") {
            *name = json!(new);
        }
        changed = true;
    }
    if let ("find" | "read", Some(input)) = (old.as_str(), part.get_mut("input").and_then(Value::as_object_mut)) {
        input.insert("action".into(), json!(old));
    }
    changed |= rename_tool_field(part.get_mut("input"), &old, "in");
    changed |= rename_tool_field(part.get_mut("input"), &old, "action");
    changed |= rename_tool_field(part.pointer_mut("/output/meta/proposed/proposal"), &old, "action");
    changed | rename_revealed_tools(part)
}

/// Brings the tools a `tool_search` call found to their v29 names; whether any changed.
fn rename_revealed_tools(part: &mut Value) -> bool {
    let Some(revealed) = part
        .pointer_mut("/output/meta/revealed_tools")
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let mut changed = false;
    for name in revealed {
        if let Some(new) = name.as_str().and_then(rename_tool) {
            *name = json!(new);
            changed = true;
        }
    }
    changed
}

/// A saved message with its tool calls under their v29 names; none when it can't be read or nothing in it changes.
fn rename_tool_parts(data: &str) -> Option<String> {
    let mut message: Value = serde_json::from_str(data).ok()?;
    let parts = message.get_mut("parts")?.as_array_mut()?;
    let mut changed = false;
    for part in parts {
        changed |= rename_tool_part(part);
    }
    changed.then(|| message.to_string())
}

/// v28 → v29: saved tool calls take the tools' new names, actions and scopes, and the tool-call rows are refilled.
fn upgrade_to_v29(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let renamed: Vec<(String, String)> = {
        let mut rows = tx.prepare("SELECT id, data FROM chat_messages")?;
        let messages = rows.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        let mut renamed = Vec::new();
        for message in messages {
            let (id, data) = message?;
            if let Some(new) = data.as_deref().and_then(rename_tool_parts) {
                renamed.push((id, new));
            }
        }
        renamed
    };
    for (id, data) in &renamed {
        tx.execute("UPDATE chat_messages SET data = ?1 WHERE id = ?2", [data, id])?;
    }
    tx.execute("DELETE FROM tool_calls", [])?;
    tx.execute(FILL_TOOL_CALLS, [Option::<String>::None])?;
    write_schema_version(&tx, 29)?;
    tx.commit()?;
    tracing::info!("Schema v28→v29 (tool names; {} messages renamed)", renamed.len());
    Ok(())
}

/// v27 → v28: a chat keeps the model picked for it.
fn upgrade_to_v28(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    if !has_column(&tx, "chats", "model")? {
        tx.execute_batch("ALTER TABLE chats ADD COLUMN model TEXT;")?;
    }
    write_schema_version(&tx, 28)?;
    tx.commit()?;
    tracing::info!("Schema v27→v28 (a chat's picked model)");
    Ok(())
}

/// The other names an entity goes by (a merged one's, an email, or "you" for the user), and the ids merged into it.
const CREATE_ENTITY_NAMES: &str = "
        CREATE TABLE IF NOT EXISTS entity_names (
            kind      TEXT NOT NULL,
            name_key  TEXT NOT NULL,
            entity_id TEXT NOT NULL,
            name      TEXT,
            PRIMARY KEY (kind, name_key)
        );
        CREATE INDEX IF NOT EXISTS idx_entity_names_entity ON entity_names(entity_id);
        CREATE TABLE IF NOT EXISTS merged_entities (
            id        TEXT PRIMARY KEY,
            entity_id TEXT NOT NULL
        );";

/// v26 → v27: entities are people, organizations and projects; a topic or event with a memory becomes a project.
fn upgrade_to_v27(conn: &Connection) -> Result<()> {
    #[derive(serde::Deserialize)]
    struct Subject {
        id: EntityId,
        name: String,
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(CREATE_ENTITY_NAMES)?;
    // "You" is the user, whom a memory is about when it names no one.
    run_cypher(
        &tx,
        "MATCH (e) WHERE e.kind IS NOT NULL AND e.key = 'you' DETACH DELETE e",
        json!({}),
    )?;
    run_cypher(&tx, "MATCH (:Meeting)-[r:DISCUSSED]->(e) SET r.name = e.key", json!({}))?;
    let subjects: Vec<Subject> = query_rows(
        &tx,
        "MATCH (:Fact)-[:ABOUT]->(e) WHERE e.kind IN ['topic', 'event'] RETURN DISTINCT e.id AS id, e.name AS name",
        json!({}),
    )?;
    for Subject { id, name } in subjects {
        let project = EntityRef {
            name,
            entity_type: PROJECT.into(),
        };
        move_links(&tx, &id, &resolve_entity(&tx, &project, crate::now_ms())?)?;
    }
    run_cypher(
        &tx,
        "MATCH (e) WHERE e.kind IN ['topic', 'event'] DETACH DELETE e",
        json!({}),
    )?;
    write_schema_version(&tx, 27)?;
    tx.commit()?;
    tracing::info!("Schema v26→v27 (people, organizations and projects)");
    Ok(())
}

/// The notes Roci wrote to Apple Notes: what was sent, and the content Notes returned, which tells an edit.
const CREATE_APPLE_NOTES: &str = "
        CREATE TABLE IF NOT EXISTS apple_notes (
            note_id    TEXT PRIMARY KEY,
            meeting_id TEXT UNIQUE REFERENCES meetings(id) ON DELETE SET NULL,
            sent_hash  TEXT NOT NULL,
            body_hash  TEXT NOT NULL
        );";

/// v25 → v26: notes written to Apple Notes are remembered.
fn upgrade_to_v26(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v26: {}", e)))?;
    tx.execute_batch(CREATE_APPLE_NOTES)
        .map_err(|e| Error::Database(format!("v26 apple_notes: {}", e)))?;
    tx.execute(
        "UPDATE settings SET value = json_set(value, '$.since', ?1)
         WHERE key = 'appleNotesIntegration' AND CASE WHEN json_valid(value) THEN json_extract(value, '$.enabled') END",
        [crate::now_ms()],
    )
    .map_err(|e| Error::Database(format!("v26 notes sync: {}", e)))?;
    write_schema_version(&tx, 26)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v26: {}", e)))?;
    tracing::info!("Schema v25→v26 (notes written to Apple Notes)");
    Ok(())
}

/// v24 → v25: a server saved as "Llama" is llama.cpp: Llama is Meta's models, not an app that serves them.
fn upgrade_to_v25(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v25: {}", e)))?;
    tx.execute_batch(
        "UPDATE providers SET data = json_set(data, '$.server_app', 'llamacpp')
         WHERE CASE WHEN json_valid(data) THEN json_extract(data, '$.server_app') END = 'llama';",
    )
    .map_err(|e| Error::Database(format!("v25 server app: {}", e)))?;
    write_schema_version(&tx, 25)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v25: {}", e)))?;
    tracing::info!("Schema v24→v25 (servers saved as Llama are llama.cpp)");
    Ok(())
}

/// v23 → v24: a meeting keeps why its recording stopped by itself (the recording check).
fn upgrade_to_v24(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v24: {}", e)))?;
    if !has_column(&tx, "meetings", "stop_reason")? {
        tx.execute_batch("ALTER TABLE meetings ADD COLUMN stop_reason TEXT;")
            .map_err(|e| Error::Database(format!("v24 stop_reason: {}", e)))?;
    }
    write_schema_version(&tx, 24)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v24: {}", e)))?;
    tracing::info!("Schema v23→v24 (a meeting's stop reason)");
    Ok(())
}

/// v22 → v23: picture pieces skip the keyword index, vectors gain `picture`, and an existing user skips first-run setup.
fn upgrade_to_v23(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v23: {}", e)))?;
    tx.execute_batch(
        "DROP TRIGGER IF EXISTS chunks_ai; DROP TRIGGER IF EXISTS chunks_ad; DROP TRIGGER IF EXISTS chunks_au;",
    )
    .map_err(|e| Error::Database(format!("v23 drop keyword triggers: {}", e)))?;
    tx.execute_batch(&search_ddl())
        .map_err(|e| Error::Database(format!("v23 keyword triggers: {}", e)))?;
    tx.execute_batch(
        "DROP TABLE IF EXISTS vec_chunks;
         UPDATE index_state SET state = 'pending' WHERE state = 'ready';",
    )
    .map_err(|e| Error::Database(format!("v23 vectors: {}", e)))?;
    create_vectors(&tx)?;
    // A database being upgraded belongs to someone already set up: first-run setup is for new ones.
    tx.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('onboarding', '{\"completed\":true}', ?1)
         ON CONFLICT(key) DO NOTHING",
        [crate::now_ms()],
    )
    .map_err(|e| Error::Database(format!("v23 onboarding: {}", e)))?;
    write_schema_version(&tx, 23)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v23: {}", e)))?;
    tracing::info!("Schema v22→v23 (picture pieces skip the keyword index)");
    Ok(())
}

/// v20 → v21: failed steps say when Set up AI fixes them; a meeting's notes join into one document, in order.
fn upgrade_to_v21(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v21: {}", e)))?;
    if !has_column(&tx, "meetings", "needs_setup")? {
        tx.execute_batch("ALTER TABLE meetings ADD COLUMN needs_setup INTEGER NOT NULL DEFAULT 0;")
            .map_err(|e| Error::Database(format!("v21 needs_setup: {}", e)))?;
    }
    tx.execute_batch(
        "UPDATE notes SET text = (
             SELECT group_concat(o.text, char(10) ORDER BY o.created_at, o.id)
             FROM notes o WHERE o.meeting_id = notes.meeting_id)
         WHERE id = (SELECT f.id FROM notes f WHERE f.meeting_id = notes.meeting_id ORDER BY f.created_at, f.id LIMIT 1);
         DELETE FROM notes WHERE id <> (
             SELECT f.id FROM notes f WHERE f.meeting_id = notes.meeting_id ORDER BY f.created_at, f.id LIMIT 1);
         DROP INDEX IF EXISTS idx_notes_meeting;
         CREATE UNIQUE INDEX idx_notes_meeting ON notes(meeting_id);",
    )
    .map_err(|e| Error::Database(format!("v21: {}", e)))?;
    write_schema_version(&tx, 21)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v21: {}", e)))?;
    tracing::info!("Schema v20→v21 (Set up AI on failed steps; one notes document per meeting)");
    Ok(())
}

/// v21 → v22: notes are Markdown: the RTF column goes; the old editor's list markers become Markdown's.
fn upgrade_to_v22(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v22: {}", e)))?;
    if has_column(&tx, "notes", "formatting")? {
        tx.execute_batch("ALTER TABLE notes DROP COLUMN formatting;")
            .map_err(|e| Error::Database(format!("v22 formatting: {}", e)))?;
    }
    let notes: Vec<(String, String)> = tx
        .prepare("SELECT id, text FROM notes")
        .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(|e| Error::Database(format!("v22 read notes: {}", e)))?;
    for (id, text) in notes {
        let markdown = markdown_list_markers(&text);
        if markdown != text {
            tx.execute("UPDATE notes SET text = ?1 WHERE id = ?2", [&markdown, &id])
                .map_err(|e| Error::Database(format!("v22 notes: {}", e)))?;
        }
    }
    write_schema_version(&tx, 22)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v22: {}", e)))?;
    tracing::info!("Schema v21→v22 (notes are Markdown)");
    Ok(())
}

/// Notes the old rich-text editor wrote, with its list markers ("•\t", "1.\t") as Markdown's ("- ", "1. ").
fn markdown_list_markers(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let body = line.trim_start_matches('\t');
            match body.split_once('\t') {
                Some(("•", rest)) => format!("- {rest}"),
                Some((marker, rest)) if marker.strip_suffix('.').is_some_and(|n| n.parse::<u32>().is_ok()) => {
                    format!("{marker} {rest}")
                }
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `table` has `column` already (a migration run again over a newer table leaves it as it is).
fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
        [table, column],
        |r| r.get::<_, i64>(0),
    )
    .map(|count| count > 0)
    .map_err(|e| Error::Database(format!("read {table}: {e}")))
}

/// v19 → v20: every to-do's due date in the one stored form; a value that names no date is left as it was.
fn upgrade_to_v20(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v20: {}", e)))?;
    let dues = tx
        .prepare("SELECT id, due_date FROM todos WHERE due_date IS NOT NULL")
        .and_then(|mut stmt| {
            stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .map_err(|e| Error::Database(format!("v20 read due dates: {}", e)))?;
    let mut rewritten = 0;
    for (id, due) in dues {
        let Some(stored) = normalize_due(Some(&due)).filter(|stored| *stored != due) else {
            continue;
        };
        tx.execute("UPDATE todos SET due_date = ?2 WHERE id = ?1", [&id, &stored])
            .map_err(|e| Error::Database(format!("v20 due date: {}", e)))?;
        rewritten += 1;
    }
    write_schema_version(&tx, 20)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v20: {}", e)))?;
    tracing::info!("Schema v19→v20 (to-do due dates in one form: {rewritten} rewritten)");
    Ok(())
}

/// v18 → v19: dictations join the search index, and deleting one takes its pieces and state with it.
fn upgrade_to_v19(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v19: {}", e)))?;
    tx.execute_batch(
        "DROP TRIGGER IF EXISTS meetings_index_state_ad; DROP TRIGGER IF EXISTS chats_index_state_ad; DROP TRIGGER IF EXISTS files_source_ad;
         ALTER TABLE index_state RENAME TO index_state_v18;",
    )
    .map_err(|e| Error::Database(format!("v19 set index state aside: {}", e)))?;
    tx.execute_batch(&search_ddl())
        .map_err(|e| Error::Database(format!("v19 search index: {}", e)))?;
    tx.execute_batch(SOURCES_DDL)
        .map_err(|e| Error::Database(format!("v19 index state: {}", e)))?;
    tx.execute_batch(
        "INSERT INTO index_state (owner_kind, owner_id, version, state, error, attempted_at)
             SELECT owner_kind, owner_id, version, state, error, attempted_at FROM index_state_v18;
         DROP TABLE index_state_v18;",
    )
    .map_err(|e| Error::Database(format!("v19 carry index state: {}", e)))?;
    write_schema_version(&tx, 19)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v19: {}", e)))?;
    tracing::info!("Schema v18→v19 (dictations in the search index)");
    Ok(())
}

/// v17 → v18: the search index knows each vector's owner and whether the library keeps it.
fn upgrade_to_v18(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v18: {}", e)))?;
    tx.execute_batch("DROP TABLE vec_chunks;")
        .map_err(|e| Error::Database(format!("v18 drop vectors: {}", e)))?;
    create_vectors(&tx)?;
    tx.execute_batch(
        "DROP TRIGGER IF EXISTS meetings_index_state_ad; DROP TRIGGER IF EXISTS chats_index_state_ad; DROP TRIGGER IF EXISTS files_source_ad;
         DROP TABLE IF EXISTS index_state;",
    )
    .map_err(|e| Error::Database(format!("v18 vectors and index state: {}", e)))?;
    tx.execute_batch(SOURCES_DDL)
        .map_err(|e| Error::Database(format!("v18 index state: {}", e)))?;
    tx.execute_batch(ASSETS_RULES_DDL)
        .map_err(|e| Error::Database(format!("v18 asset rules: {}", e)))?;
    write_schema_version(&tx, 18)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v18: {}", e)))?;
    tracing::info!("Schema v17→v18 (vector owners and library flag, index state without hash, asset rules)");
    Ok(())
}

/// v16 → v17: every kept file's row points into `assets/`; the files move at the next open, outside the transaction.
fn upgrade_to_v17(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v17: {}", e)))?;
    let has_kept: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('assets') WHERE name = 'kept'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|count| count > 0)
        .map_err(|e| Error::Database(format!("v17 read assets: {}", e)))?;
    if !has_kept {
        tx.execute_batch("ALTER TABLE assets ADD COLUMN kept INTEGER NOT NULL DEFAULT 0;")
            .map_err(|e| Error::Database(format!("v17 kept: {}", e)))?;
    }
    let has_page: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('chunks') WHERE name = 'page'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|count| count > 0)
        .map_err(|e| Error::Database(format!("v17 read chunks: {}", e)))?;
    if !has_page {
        tx.execute_batch("ALTER TABLE chunks ADD COLUMN page INTEGER;")
            .map_err(|e| Error::Database(format!("v17 page: {}", e)))?;
    }
    tx.execute_batch(
        "UPDATE assets SET path = 'assets/' || substr(path, instr(path, '/') + 1)
             WHERE path LIKE 'recordings/%' OR path LIKE 'images/%' OR path LIKE 'speech/%';
         UPDATE assets SET preview_path = 'assets/' || substr(preview_path, instr(preview_path, '/') + 1)
             WHERE preview_path LIKE 'images/%';
         UPDATE chat_messages SET data = replace(data, '\"path\":\"images/', '\"path\":\"assets/')
             WHERE data LIKE '%\"path\":\"images/%';
         DELETE FROM meta WHERE key = 'images_adopted';",
    )
    .map_err(|e| Error::Database(format!("v17 one assets folder: {}", e)))?;
    tx.execute_batch(SOURCES_DDL)
        .map_err(|e| Error::Database(format!("v17 index state: {}", e)))?;
    write_schema_version(&tx, 17)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v17: {}", e)))?;
    tracing::info!("Schema v16→v17 (one assets folder, kept files, index state)");
    Ok(())
}

/// v15 → v16: meetings' and chats' search tables become the one search index (memories live in the graph).
fn upgrade_to_v16(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v16: {}", e)))?;
    merge_search_indexes(&tx)?;
    write_schema_version(&tx, 16)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v16: {}", e)))?;
    tracing::info!("Schema v15→v16 (one search index)");
    Ok(())
}

/// v16: meetings' and chats' separate search tables become the one index.
fn merge_search_indexes(tx: &Connection) -> Result<()> {
    let old: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'chat_chunks'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)
        .map_err(|e| Error::Database(format!("v16 read search tables: {}", e)))?;
    if !old {
        return Ok(());
    }
    tx.execute_batch(
        "DROP TRIGGER IF EXISTS chunks_ai; DROP TRIGGER IF EXISTS chunks_ad; DROP TRIGGER IF EXISTS chunks_bu; DROP TRIGGER IF EXISTS chunks_au;
         DROP TRIGGER IF EXISTS chat_chunks_ai; DROP TRIGGER IF EXISTS chat_chunks_ad; DROP TRIGGER IF EXISTS chat_chunks_bu; DROP TRIGGER IF EXISTS chat_chunks_au;
         DROP TABLE IF EXISTS chunks_fts; DROP TABLE IF EXISTS chat_chunks_fts;
         DROP TABLE IF EXISTS vec_chunks; DROP TABLE IF EXISTS chat_vec_chunks;
         ALTER TABLE chunks RENAME TO meeting_chunks_v15;",
    )
    .map_err(|e| Error::Database(format!("v16 drop old search tables: {}", e)))?;
    tx.execute_batch(&search_ddl())
        .map_err(|e| Error::Database(format!("v16 search index: {}", e)))?;
    create_vectors(tx)?;
    tx.execute_batch(
        "INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type, start_pos, end_pos)
             SELECT 'meeting', meeting_id, chunk_index, chunk_text, chunk_type, start_pos, end_pos FROM meeting_chunks_v15;
         INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type)
             SELECT 'chat', chat_id, chunk_index, chunk_text, chunk_type FROM chat_chunks;
         DROP TABLE meeting_chunks_v15; DROP TABLE chat_chunks;",
    )
    .map_err(|e| Error::Database(format!("v16 move search pieces: {}", e)))
}

/// v14 → v15: a provider's API key is kept encrypted in its row; a database v12 made already has the column.
fn upgrade_to_v15(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v15: {}", e)))?;
    let has_column: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('providers') WHERE name = 'api_key'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|count| count > 0)
        .map_err(|e| Error::Database(format!("v15 read providers: {}", e)))?;
    if !has_column {
        tx.execute_batch("ALTER TABLE providers ADD COLUMN api_key BLOB;")
            .map_err(|e| Error::Database(format!("v15: {}", e)))?;
    }
    write_schema_version(&tx, 15)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v15: {}", e)))?;
    tracing::info!("Schema v14→v15 (API keys encrypted in their rows)");
    Ok(())
}

/// v13 → v14: a speech call's audio length is kept with its usage, so speech billed by the minute is priced and counted.
fn upgrade_to_v14(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v14: {}", e)))?;
    tx.execute_batch("ALTER TABLE usage_log ADD COLUMN audio_seconds REAL NOT NULL DEFAULT 0;")
        .map_err(|e| Error::Database(format!("v14: {}", e)))?;
    write_schema_version(&tx, 14)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v14: {}", e)))?;
    tracing::info!("Schema v13→v14 (usage keeps audio seconds)");
    Ok(())
}

/// v12 → v13: tool calls get their own table, filled from the chats saved so far; the audit log nothing read goes.
fn upgrade_to_v13(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin v13: {}", e)))?;
    tx.execute_batch(TOOL_CALLS_DDL)
        .map_err(|e| Error::Database(format!("v13 tool calls: {}", e)))?;
    tx.execute(FILL_TOOL_CALLS, [Option::<String>::None])
        .map_err(|e| Error::Database(format!("v13 fill tool calls: {}", e)))?;
    tx.execute_batch("DROP TABLE IF EXISTS audit_log;")
        .map_err(|e| Error::Database(format!("v13 drop audit log: {}", e)))?;
    write_schema_version(&tx, 13)?;
    tx.commit().map_err(|e| Error::Database(format!("commit v13: {}", e)))?;
    tracing::info!("Schema v12→v13 (tool calls; audit log dropped)");
    Ok(())
}

/// Every table, in one transaction, at the current version.
fn create_schema(conn: &Connection) -> Result<()> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin schema: {}", e)))?;
    create_baseline(&tx)?;
    write_schema_version(&tx, SCHEMA_VERSION)?;
    tx.commit()
        .map_err(|e| Error::Database(format!("commit schema: {}", e)))?;
    tracing::info!(
        "Created schema v{} (model={}, dim={})",
        SCHEMA_VERSION,
        DEFAULT_MODEL,
        DEFAULT_DIM
    );
    Ok(())
}

/// Another model's vectors can't be searched with this one's: they are dropped and every ready source is embedded again.
fn match_embedding_model(conn: &Connection) -> Result<()> {
    let stored: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'embedding_model'", [], |row| {
            row.get(0)
        })
        .ok();
    if stored.as_deref() == Some(DEFAULT_MODEL) {
        return Ok(());
    }
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| Error::Database(format!("begin embedding model change: {}", e)))?;
    // No model recorded: no vectors were ever written to drop.
    if stored.is_some() {
        tx.execute_batch(
            "DROP TABLE IF EXISTS vec_chunks;
             UPDATE index_state SET state = 'pending' WHERE state = 'ready';",
        )
        .map_err(|e| Error::Database(format!("drop old embeddings: {}", e)))?;
        create_vectors(&tx)?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('embedding_model', ?1), ('embedding_dim', ?2)",
        [DEFAULT_MODEL.to_string(), DEFAULT_DIM.to_string()],
    )
    .map_err(|e| Error::Database(format!("set embedding model: {}", e)))?;
    tx.commit()
        .map_err(|e| Error::Database(format!("commit embedding model change: {}", e)))?;
    tracing::info!("Embedding model is now {} (old vectors dropped)", DEFAULT_MODEL);
    Ok(())
}

/// The search pieces, their keyword index kept in step by triggers (picture pieces stay out), and owners' delete triggers.
fn search_ddl() -> String {
    format!(
        "
    CREATE TABLE IF NOT EXISTS chunks (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_kind  TEXT    NOT NULL,
        owner_id    TEXT    NOT NULL,
        chunk_index INTEGER NOT NULL,
        chunk_text  TEXT    NOT NULL,
        chunk_type  TEXT    NOT NULL,
        start_pos   INTEGER,
        end_pos     INTEGER,
        page        INTEGER,
        UNIQUE (owner_kind, owner_id, chunk_index)
    );
    CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(chunk_text, content=chunks, content_rowid=id, prefix='2 3');
    CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks WHEN new.chunk_type <> '{PICTURE_PIECE}' BEGIN
        INSERT INTO chunks_fts(rowid, chunk_text) VALUES (new.id, new.chunk_text);
    END;
    CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks WHEN old.chunk_type <> '{PICTURE_PIECE}' BEGIN
        INSERT INTO chunks_fts(chunks_fts, rowid, chunk_text) VALUES ('delete', old.id, old.chunk_text);
    END;
    CREATE TRIGGER IF NOT EXISTS chunks_au AFTER UPDATE OF chunk_text, chunk_type ON chunks BEGIN
        INSERT INTO chunks_fts(chunks_fts, rowid, chunk_text) SELECT 'delete', old.id, old.chunk_text WHERE old.chunk_type <> '{PICTURE_PIECE}';
        INSERT INTO chunks_fts(rowid, chunk_text) SELECT new.id, new.chunk_text WHERE new.chunk_type <> '{PICTURE_PIECE}';
    END;
    CREATE TRIGGER IF NOT EXISTS meetings_chunks_ad AFTER DELETE ON meetings BEGIN
        DELETE FROM chunks WHERE owner_kind = 'meeting' AND owner_id = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS chats_chunks_ad AFTER DELETE ON chats BEGIN
        DELETE FROM chunks WHERE owner_kind = 'chat' AND owner_id = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS dictations_chunks_ad AFTER DELETE ON dictations BEGIN
        DELETE FROM chunks WHERE owner_kind = 'dictation' AND owner_id = old.id;
    END;"
    )
}

/// Knowledge sources: each indexed source's state, keyed like its pieces.
const SOURCES_DDL: &str = "
    CREATE TABLE IF NOT EXISTS index_state (
        owner_kind   TEXT    NOT NULL CHECK(owner_kind IN ('meeting','chat','file','dictation')),
        owner_id     TEXT    NOT NULL,
        version      INTEGER NOT NULL,
        state        TEXT    NOT NULL CHECK(state IN ('pending','ready','failed')),
        error        TEXT,
        attempted_at INTEGER NOT NULL,
        PRIMARY KEY (owner_kind, owner_id)
    );
    CREATE TRIGGER IF NOT EXISTS meetings_index_state_ad AFTER DELETE ON meetings BEGIN
        DELETE FROM index_state WHERE owner_kind = 'meeting' AND owner_id = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS chats_index_state_ad AFTER DELETE ON chats BEGIN
        DELETE FROM index_state WHERE owner_kind = 'chat' AND owner_id = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS files_source_ad AFTER DELETE ON assets WHEN old.kind = 'file' BEGIN
        DELETE FROM chunks WHERE owner_kind = 'file' AND owner_id = old.id;
        DELETE FROM index_state WHERE owner_kind = 'file' AND owner_id = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS dictations_index_state_ad AFTER DELETE ON dictations BEGIN
        DELETE FROM index_state WHERE owner_kind = 'dictation' AND owner_id = old.id;
    END;";

/// The pieces' vectors (sqlite-vec, by owner kind, with owner, kept and picture filters) and their delete trigger.
fn create_vectors(conn: &Connection) -> Result<()> {
    conn.execute_batch(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS vec_chunks USING vec0(
             chunk_id INTEGER PRIMARY KEY,
             owner_kind TEXT PARTITION KEY,
             owner_id TEXT,
             kept INTEGER,
             picture INTEGER,
             embedding float[{DEFAULT_DIM}]
         );
         CREATE TRIGGER IF NOT EXISTS chunks_vec_ad AFTER DELETE ON chunks BEGIN
             DELETE FROM vec_chunks WHERE chunk_id = old.id;
         END;"
    ))
    .map_err(|e| Error::Database(format!("create vectors: {}", e)))
}

/// Each tool call the AI made in a chat, as its saved message shows it: read by usage over a time window.
const TOOL_CALLS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS tool_calls (
        id          INTEGER PRIMARY KEY,
        chat_id     TEXT    NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        tool        TEXT    NOT NULL,
        ok          INTEGER NOT NULL,
        duration_ms INTEGER,
        created_at  INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_tool_calls_created ON tool_calls(created_at);
    CREATE INDEX IF NOT EXISTS idx_tool_calls_chat ON tool_calls(chat_id);";

/// The tool-call rows of one chat's saved messages, or of every chat, read from the AI SDK's tool parts.
pub(crate) const FILL_TOOL_CALLS: &str = "
    INSERT INTO tool_calls (chat_id, tool, ok, duration_ms, created_at)
    SELECT m.chat_id,
           COALESCE(json_extract(p.value, '$.toolName'), substr(json_extract(p.value, '$.type'), 6)),
           json_extract(p.value, '$.state') IS 'output-available' AND COALESCE(json_extract(p.value, '$.output.isError'), 0) = 0,
           json_extract(p.value, '$.output.meta.executionMs'), m.created_at
    FROM chat_messages m, json_each(CASE WHEN json_valid(m.data) THEN m.data END, '$.parts') p
    WHERE (?1 IS NULL OR m.chat_id = ?1)
      AND (json_extract(p.value, '$.type') LIKE 'tool-%' OR json_extract(p.value, '$.type') = 'dynamic-tool')";

/// An artifact's earlier pages, each the whole page its version was; they go with their asset.
const ARTIFACT_VERSIONS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS artifact_versions (
        asset_id   TEXT    NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
        version    INTEGER NOT NULL,
        content    TEXT    NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (asset_id, version)
    );";

/// The version of a meeting its last redo replaced, one per meeting; `todos` are its untouched AI to-dos and `knowledge` the names it heard, as JSON.
const MEETING_VERSIONS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS meeting_versions (
        meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
        text       TEXT    NOT NULL,
        language   TEXT,
        model      TEXT,
        segments   TEXT,
        overview   TEXT    NOT NULL,
        data       TEXT    NOT NULL,
        todos      TEXT    NOT NULL,
        created_at INTEGER NOT NULL,
        knowledge  TEXT
    );";

/// Documents that say how to do a job; `meta` is an imported one's other header fields as written.
const SKILLS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS skills (
        id          TEXT    PRIMARY KEY,
        name        TEXT    NOT NULL UNIQUE COLLATE NOCASE,
        description TEXT    NOT NULL DEFAULT '',
        body        TEXT    NOT NULL,
        source      TEXT    NOT NULL CHECK (source IN ('app', 'user')),
        enabled     INTEGER NOT NULL DEFAULT 1,
        meta        TEXT,
        created_at  INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL
    );";

/// What to do (a skill, a request or both) and when (`starts_on`: one trigger as JSON), and each run, once per occasion.
const ROUTINES_DDL: &str = "
    CREATE TABLE IF NOT EXISTS routines (
        id          TEXT    PRIMARY KEY,
        name        TEXT    NOT NULL,
        skill_id    TEXT    REFERENCES skills(id) ON DELETE RESTRICT,
        request     TEXT,
        starts_on   TEXT    NOT NULL,
        model       TEXT,
        tools       TEXT    NOT NULL,
        notify      TEXT    NOT NULL DEFAULT 'result' CHECK (notify IN ('result', 'needs_you', 'never')),
        enabled     INTEGER NOT NULL DEFAULT 1,
        next_run_at INTEGER,
        created_at  INTEGER NOT NULL,
        updated_at  INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_routines_skill ON routines(skill_id);
    CREATE TABLE IF NOT EXISTS runs (
        id          TEXT    PRIMARY KEY,
        routine_id  TEXT    NOT NULL REFERENCES routines(id) ON DELETE CASCADE,
        occasion    TEXT    NOT NULL,
        meeting_id  TEXT    REFERENCES meetings(id) ON DELETE SET NULL,
        status      TEXT    NOT NULL CHECK (status IN ('queued', 'running', 'done', 'failed', 'stopped')),
        attempts    INTEGER NOT NULL DEFAULT 0,
        headline    TEXT,
        error       TEXT,
        created_at  INTEGER NOT NULL,
        started_at  INTEGER,
        finished_at INTEGER,
        seen_at     INTEGER,
        UNIQUE (routine_id, occasion)
    );
    CREATE INDEX IF NOT EXISTS idx_runs_meeting ON runs(meeting_id);
    CREATE INDEX IF NOT EXISTS idx_runs_routine ON runs(routine_id, created_at);
    CREATE UNIQUE INDEX IF NOT EXISTS idx_chats_run ON chats(run_id) WHERE run_id IS NOT NULL;";

/// Dictations made in the app, newest first.
const DICTATIONS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS dictations (
        id          TEXT PRIMARY KEY,
        text        TEXT    NOT NULL,
        created_at  INTEGER NOT NULL,
        duration_ms INTEGER,
        model       TEXT,
        -- On a paired device: the key of the computer it waits for; none is the open one. Always none on a computer.
        computer    TEXT
    );
    CREATE INDEX IF NOT EXISTS idx_dictations_created ON dictations(created_at DESC);";

/// The schema version: 0 only when `meta` is absent (a new database); anything unreadable fails, never skipping upgrades.
fn read_schema_version(conn: &Connection) -> Result<u32> {
    let has_meta: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
        [],
        |row| row.get(0),
    )?;
    if !has_meta {
        return Ok(0);
    }
    let value: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'schema_version'", [], |row| {
            row.get(0)
        })
        .optional()?;
    let value = value.ok_or_else(|| Error::Database("the database has no schema version".to_string()))?;
    value
        .parse::<u32>()
        .map_err(|_| Error::Database(format!("the database's schema version {value:?} isn't a number")))
}

fn write_schema_version(conn: &Connection, version: u32) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', ?1)",
        [version.to_string()],
    )
    .map_err(|e| Error::Database(format!("set schema_version: {}", e)))?;
    Ok(())
}

/// Baseline DDL (migration v1): creates every table in one transaction.
fn create_baseline(conn: &Connection) -> Result<()> {
    create_tables(conn)?;
    conn.execute_batch(CREATE_APPLE_NOTES)
        .map_err(|e| Error::Database(format!("create apple_notes: {}", e)))?;
    conn.execute_batch(CREATE_ENTITY_NAMES)
        .map_err(|e| Error::Database(format!("create entity_names: {}", e)))
}

fn create_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        -- ── Metadata ──────────────────────────────────────────────────────
        CREATE TABLE IF NOT EXISTS meta (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        -- ── 2.1 Meetings domain ──────────────────────────────────────────
        CREATE TABLE meetings (
            id                    TEXT PRIMARY KEY,
            title                 TEXT    NOT NULL,
            input_source          TEXT,
            status                TEXT    NOT NULL DEFAULT 'ready' CHECK(status IN (
                                      'recording','captured','transcribing','transcribed',
                                      'summarizing','ready','failed')),
            failed_step           TEXT CHECK(failed_step IN ('record','transcribe','summarize')),
            error                 TEXT,
            needs_setup           INTEGER NOT NULL DEFAULT 0,
            title_source          TEXT    NOT NULL DEFAULT 'default' CHECK(title_source IN ('default','calendar','user','ai')),
            step_attempts         INTEGER NOT NULL DEFAULT 0,
            redoing               INTEGER NOT NULL DEFAULT 0,
            audio_removed_at      INTEGER,
            stop_reason           TEXT,
            calendar_event_id     TEXT,
            calendar_meta         TEXT,
            names                 TEXT,
            spoken                TEXT,
            created_at            INTEGER NOT NULL,
            updated_at            INTEGER NOT NULL
        );
        CREATE INDEX idx_meetings_created_at ON meetings(created_at DESC);
        CREATE INDEX idx_meetings_calendar_event ON meetings(calendar_event_id) WHERE calendar_event_id IS NOT NULL;

        CREATE TABLE transcripts (
            meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
            text       TEXT    NOT NULL,
            language   TEXT,
            model      TEXT,
            segments   TEXT,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE summaries (
            meeting_id TEXT PRIMARY KEY REFERENCES meetings(id) ON DELETE CASCADE,
            overview   TEXT    NOT NULL DEFAULT '',
            data       TEXT    NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE notes (
            id         TEXT PRIMARY KEY,
            meeting_id TEXT    NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            text       TEXT    NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE UNIQUE INDEX idx_notes_meeting ON notes(meeting_id);

        CREATE TABLE todos (
            id         TEXT PRIMARY KEY,
            meeting_id TEXT    REFERENCES meetings(id) ON DELETE CASCADE,
            text       TEXT    NOT NULL,
            owner      TEXT,
            due_date   TEXT,
            completed  INTEGER NOT NULL DEFAULT 0,
            source     TEXT    NOT NULL CHECK(source IN ('ai','user')),
            created_at INTEGER NOT NULL
        );
        CREATE INDEX idx_todos_meeting ON todos(meeting_id);
        CREATE INDEX idx_todos_open ON todos(completed, due_date);

        CREATE TABLE reminders (
            todo_id         TEXT PRIMARY KEY REFERENCES todos(id) ON DELETE CASCADE,
            notification_id INTEGER NOT NULL,
            fire_at         INTEGER NOT NULL,
            status          TEXT    NOT NULL CHECK(status IN ('scheduled','fired','cancelled')),
            created_at      INTEGER NOT NULL
        );
        CREATE INDEX idx_reminders_due ON reminders(status, fire_at);

        -- ── 2.2 Chat domain ──────────────────────────────────────────────
        CREATE TABLE chats (
            id              TEXT PRIMARY KEY,
            title           TEXT    NOT NULL,
            meeting_id      TEXT REFERENCES meetings(id) ON DELETE SET NULL,
            created_at      INTEGER NOT NULL,
            last_message_at INTEGER NOT NULL,
            -- The model picked since its first reply (`provider::model`); none: that reply's.
            model           TEXT,
            -- The routine's run it is the result of; none: the user's own chat.
            run_id          TEXT REFERENCES runs(id) ON DELETE CASCADE
        );
        CREATE INDEX idx_chats_last_message ON chats(last_message_at DESC);
        CREATE INDEX idx_chats_meeting ON chats(meeting_id);

        CREATE TABLE chat_messages (
            id         TEXT PRIMARY KEY,
            chat_id    TEXT    NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
            seq        INTEGER NOT NULL,
            role       TEXT    NOT NULL CHECK(role IN ('user','model')),
            text       TEXT    NOT NULL DEFAULT '',
            provider   TEXT,
            model      TEXT,
            data       TEXT,
            created_at INTEGER NOT NULL,
            UNIQUE(chat_id, seq)
        );
        CREATE INDEX idx_chat_messages_chat_time ON chat_messages(chat_id, created_at, id);

        -- ── 2.3 Config ───────────────────────────────────────────────────
        CREATE TABLE settings (
            key        TEXT PRIMARY KEY,
            value      TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE providers (
            provider          TEXT PRIMARY KEY,
            active            INTEGER NOT NULL DEFAULT 0,
            base_url          TEXT,
            data              TEXT,
            updated_at        INTEGER NOT NULL,
            -- AES-256-GCM under the Keychain's Keychain item's key (core::secrets); NULL when none is saved.
            api_key           BLOB
        );

        CREATE TABLE categories (
            id         TEXT PRIMARY KEY,
            name       TEXT NOT NULL UNIQUE,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE meeting_categories (
            meeting_id  TEXT NOT NULL REFERENCES meetings(id)    ON DELETE CASCADE,
            category_id TEXT NOT NULL REFERENCES categories(id)  ON DELETE CASCADE,
            PRIMARY KEY(meeting_id, category_id)
        );
        CREATE INDEX idx_meeting_categories_category ON meeting_categories(category_id);

        ",
    )
    .map_err(|e| Error::Database(format!("create baseline tables: {}", e)))?;

    conn.execute_batch(ASSETS_DDL)
        .map_err(|e| Error::Database(format!("create assets: {}", e)))?;
    conn.execute_batch(RECORDING_REMOVED_TRIGGER)
        .map_err(|e| Error::Database(format!("create assets: {}", e)))?;
    conn.execute_batch(ARTIFACT_VERSIONS_DDL)
        .map_err(|e| Error::Database(format!("create artifact versions: {}", e)))?;
    conn.execute_batch(MEETING_VERSIONS_DDL)
        .map_err(|e| Error::Database(format!("create meeting versions: {}", e)))?;
    conn.execute_batch(MEETING_NAMES_DDL)?;
    conn.execute_batch(SKILLS_DDL)
        .map_err(|e| Error::Database(format!("create skills: {}", e)))?;
    create_routines(conn)?;
    conn.execute_batch(DICTATIONS_DDL)
        .map_err(|e| Error::Database(format!("create dictations table: {}", e)))?;
    conn.execute_batch(TOOL_CALLS_DDL)
        .map_err(|e| Error::Database(format!("create tool calls table: {}", e)))?;

    conn.execute_batch(&search_ddl())
        .map_err(|e| Error::Database(format!("create search index: {}", e)))?;
    conn.execute_batch(SOURCES_DDL)
        .map_err(|e| Error::Database(format!("create index state: {}", e)))?;

    // Usage log
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS usage_log (
            id                 TEXT PRIMARY KEY,
            timestamp          INTEGER NOT NULL,
            category           TEXT NOT NULL,
            session_id         TEXT,
            provider           TEXT NOT NULL,
            model              TEXT NOT NULL,
            input_tokens       INTEGER NOT NULL DEFAULT 0,
            output_tokens      INTEGER NOT NULL DEFAULT 0,
            cache_read_tokens  INTEGER DEFAULT 0,
            cache_write_tokens INTEGER DEFAULT 0,
            reasoning_tokens   INTEGER DEFAULT 0,
            estimated_cost     REAL DEFAULT 0,
            audio_seconds      REAL NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_usage_timestamp ON usage_log(timestamp);
        CREATE INDEX IF NOT EXISTS idx_usage_provider_model ON usage_log(provider, model);
        CREATE INDEX IF NOT EXISTS idx_usage_session ON usage_log(session_id);
        ",
    )
    .map_err(|e| Error::Database(format!("create usage_log: {}", e)))?;

    create_vectors(conn)?;
    conn.execute_batch(ASSETS_RULES_DDL)
        .map_err(|e| Error::Database(format!("create asset rules: {}", e)))?;

    // Insert metadata
    conn.execute_batch(&format!(
        "
        INSERT OR REPLACE INTO meta (key, value) VALUES ('embedding_model', '{}');
        INSERT OR REPLACE INTO meta (key, value) VALUES ('embedding_dim', '{}');
        INSERT OR REPLACE INTO meta (key, value) VALUES ('created_at', CAST(CAST(unixepoch('subsec') * 1000 AS INTEGER) AS TEXT));
        ",
        DEFAULT_MODEL, DEFAULT_DIM,
    ))
    .map_err(|e| Error::Database(format!("insert meta: {}", e)))?;

    Ok(())
}

/// Tables and triggers of the asset store; part of the baseline and of migration v8.
pub(crate) const ASSETS_DDL: &str = "
    CREATE TABLE IF NOT EXISTS assets (
        id               TEXT PRIMARY KEY,
        kind             TEXT    NOT NULL,
        path             TEXT    NOT NULL UNIQUE,
        preview_path     TEXT,
        meeting_id       TEXT REFERENCES meetings(id) ON DELETE CASCADE,
        chat_id          TEXT REFERENCES chats(id)    ON DELETE CASCADE,
        duration_seconds REAL,
        meta             TEXT,
        created_at       INTEGER NOT NULL,
        kept             INTEGER NOT NULL DEFAULT 0,
        CHECK (meeting_id IS NULL OR chat_id IS NULL)
    );
    CREATE INDEX IF NOT EXISTS idx_assets_meeting ON assets(meeting_id);
    CREATE INDEX IF NOT EXISTS idx_assets_chat ON assets(chat_id);
    CREATE INDEX IF NOT EXISTS idx_assets_kind_created ON assets(kind, created_at);

    CREATE TABLE IF NOT EXISTS purge_queue (
        id   INTEGER PRIMARY KEY,
        kind TEXT NOT NULL CHECK(kind IN ('file','notice')),
        ref  TEXT NOT NULL
    );

    CREATE TRIGGER IF NOT EXISTS assets_ad AFTER DELETE ON assets BEGIN
        INSERT INTO purge_queue (kind, ref) VALUES ('file', old.path);
        INSERT INTO purge_queue (kind, ref) SELECT 'file', old.preview_path WHERE old.preview_path IS NOT NULL;
    END;
    CREATE TRIGGER IF NOT EXISTS reminders_ad AFTER DELETE ON reminders WHEN old.status = 'scheduled' BEGIN
        INSERT INTO purge_queue (kind, ref) VALUES ('notice', old.todo_id);
    END;";

/// A meeting whose recording was cut remembers when, to say "Audio removed"; a whole-meeting delete stamps nothing.
pub(crate) const RECORDING_REMOVED_TRIGGER: &str = "
    CREATE TRIGGER IF NOT EXISTS assets_recording_removed AFTER DELETE ON assets
    WHEN old.kind = 'recording' AND old.meeting_id IS NOT NULL BEGIN
        UPDATE meetings SET audio_removed_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = old.meeting_id;
    END;";

/// Rules the asset rows keep: a kept file has no parent, and keeping a file marks its vectors kept.
pub(crate) const ASSETS_RULES_DDL: &str = "
    CREATE INDEX IF NOT EXISTS idx_assets_listing ON assets(kind, kept, created_at DESC, id DESC);
    CREATE INDEX IF NOT EXISTS idx_assets_preview ON assets(preview_path);
    CREATE TRIGGER IF NOT EXISTS assets_kept_bi BEFORE INSERT ON assets
        WHEN new.kept = 1 AND (new.meeting_id IS NOT NULL OR new.chat_id IS NOT NULL) BEGIN
        SELECT RAISE(ABORT, 'a kept file has no parent');
    END;
    CREATE TRIGGER IF NOT EXISTS assets_kept_bu BEFORE UPDATE ON assets
        WHEN new.kept = 1 AND (new.meeting_id IS NOT NULL OR new.chat_id IS NOT NULL) BEGIN
        SELECT RAISE(ABORT, 'a kept file has no parent');
    END;
    CREATE TRIGGER IF NOT EXISTS assets_kept_au AFTER UPDATE OF kept ON assets WHEN new.kind = 'file' BEGIN
        UPDATE vec_chunks SET kept = new.kept
            WHERE chunk_id IN (SELECT id FROM chunks WHERE owner_kind = 'file' AND owner_id = new.id);
    END;";

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, params};

    fn open_test_db() -> Connection {
        super::register_extensions();

        let conn = Connection::open_in_memory().expect("open in-memory");
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .expect("set pragmas");

        conn
    }

    fn test_secrets() -> Secrets {
        Secrets::from_key([7; 32])
    }

    fn init_db(conn: &Connection) {
        migrate_schema(conn, &test_secrets()).expect("migrate");
    }

    fn has_api_key_column(conn: &Connection) -> bool {
        conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('providers') WHERE name = 'api_key'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .expect("read providers")
            > 0
    }

    #[test]
    fn providers_keep_their_encrypted_key_in_the_row_and_v15_adds_it_to_older_databases() {
        let conn = open_test_db();
        init_db(&conn);
        assert!(has_api_key_column(&conn));

        let older = open_test_db();
        older
            .execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE providers (provider TEXT PRIMARY KEY, active INTEGER NOT NULL DEFAULT 0, base_url TEXT, data TEXT, updated_at INTEGER NOT NULL);",
            )
            .expect("v14 providers");
        upgrade_to_v15(&older).expect("v15");
        assert!(has_api_key_column(&older));
        assert_eq!(read_schema_version(&older).unwrap(), 15);
        upgrade_to_v15(&older).expect("v15 again keeps the column");
    }

    #[test]
    fn the_graph_runs_on_the_store_connection() {
        let conn = open_test_db();
        init_db(&conn);
        let cypher = |q: &str| {
            conn.query_row("SELECT cypher(?1)", [q], |r| r.get::<_, Option<String>>(0))
                .unwrap()
                .unwrap_or_default()
        };
        cypher("MERGE (:Person {id:'p1', name:'Priya'})");
        cypher("MERGE (:Person {id:'p1', name:'Priya'})");
        assert_eq!(cypher("MATCH (p:Person) RETURN count(p) AS n"), r#"[{"n":1}]"#);
    }

    /// v16 → v17: every asset row and every image a chat saved point into `assets/`; nothing else in a message changes.
    #[test]
    fn v16_paths_move_into_the_one_assets_folder() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            r#"INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Standup', 1, 1);
               INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c', 'Chat', 1, 1);
               INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES ('r', 'recording', 'recordings/m.wav', 'm', 1);
               INSERT INTO assets (id, kind, path, preview_path, chat_id, created_at) VALUES ('i', 'image', 'images/x.png', 'images/x.thumb.jpg', 'c', 1);
               INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at)
                   VALUES ('q', 'c', 0, 'model', '{"parts":[{"text":"see images/ folder"},{"output":{"meta":{"image":{"path":"images/x.png"}}}}]}', 1);
               UPDATE meta SET value = '16' WHERE key = 'schema_version';"#,
        )
        .expect("v16 rows");

        migrate_schema(&conn, &test_secrets()).expect("upgrade");

        let paths: Vec<(String, Option<String>)> = conn
            .prepare("SELECT path, preview_path FROM assets ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            paths,
            vec![
                ("assets/x.png".into(), Some("assets/x.thumb.jpg".into())),
                ("assets/m.wav".into(), None)
            ]
        );
        let data: String = conn
            .query_row("SELECT data FROM chat_messages", [], |r| r.get(0))
            .unwrap();
        assert!(
            data.contains(r#""path":"assets/x.png""#) && data.contains("see images/ folder"),
            "{data}"
        );
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn data_from_a_newer_build_is_refused_and_left_alone() {
        let conn = open_test_db();
        init_db(&conn);
        let newer = SCHEMA_VERSION + 1;
        write_schema_version(&conn, newer).unwrap();
        let refused = migrate_schema(&conn, &test_secrets()).unwrap_err();
        assert_eq!(refused.code(), "newer_data");
        assert_eq!(read_schema_version(&conn).unwrap(), newer);
    }

    #[test]
    fn v29_renames_a_tool_part_and_leaves_the_rest() {
        let part = |ty: &str, input: Value, meta: Value| {
            json!({ "type": ty, "toolCallId": "a", "state": "output-available",
                    "input": input, "output": { "content": "x", "isError": false, "meta": meta } })
        };
        let data = json!({ "parts": [
            part("tool-find", json!({"in": "knowledge", "query": "q"}), json!({"tool_name": "find"})),
            part("tool-read", json!({"meeting_id": "m1"}), json!({"tool_name": "read"})),
            part("tool-suggest_todo", json!({"action": "add", "text": "t"}), json!({"tool_name": "suggest_todo"})),
            part("tool-suggest_memory", json!({"action": "forget", "memory_id": "x"}),
                 json!({"tool_name": "suggest_memory", "proposed": {"proposal": {"kind": "memory", "action": "forget", "text": "t"}, "decision": "proposed"}})),
            part("tool-roci_settings", json!({"action": "suggest"}), json!({"tool_name": "roci_settings"})),
            part("tool-show", json!({"kind": "chart"}), json!({"tool_name": "show"})),
            part("tool-tool_search", json!({"query": "image"}), json!({"tool_name": "tool_search", "revealed_tools": ["generate_image", "apple_notes"]})),
            json!({ "type": "tool-read", "toolCallId": "s", "state": "output-error", "errorText": "Stopped before it finished." }),
            json!({ "type": "tool-read", "toolCallId": "m", "server": "files", "state": "output-available", "input": {"path": "/x"} }),
            json!({ "type": "text", "text": "find and read are words too" }),
        ]})
        .to_string();
        let out: Value = serde_json::from_str(&rename_tool_parts(&data).unwrap()).unwrap();
        let p = &out["parts"];
        assert_eq!(p[0]["type"], "tool-roci_knowledge");
        assert_eq!(
            p[0]["input"],
            json!({"action": "find", "in": "people_and_projects", "query": "q"})
        );
        assert_eq!(p[0]["output"]["meta"]["tool_name"], "roci_knowledge");
        assert_eq!(p[1]["input"], json!({"action": "read", "meeting_id": "m1"}));
        assert_eq!(p[2]["type"], "tool-roci_todo");
        assert_eq!(p[2]["input"]["action"], "create");
        assert_eq!(p[3]["input"]["action"], "delete");
        assert_eq!(p[3]["output"]["meta"]["proposed"]["proposal"]["action"], "delete");
        assert_eq!(p[4]["type"], "tool-roci_settings");
        assert_eq!(p[4]["input"]["action"], "update");
        assert_eq!(p[5]["type"], "tool-roci_chart");
        assert_eq!(
            p[6]["output"]["meta"]["revealed_tools"],
            json!(["roci_image", "apple_notes"])
        );
        assert_eq!(p[7]["type"], "tool-roci_knowledge");
        assert_eq!(p[7]["errorText"], "Stopped before it finished.");
        assert_eq!(p[8]["type"], "tool-read");
        assert_eq!(p[9]["text"], "find and read are words too");
    }

    #[test]
    fn v29_leaves_what_it_cannot_read_and_what_needs_no_change() {
        assert_eq!(rename_tool_parts("not json"), None);
        assert_eq!(rename_tool_parts(r#"{"parts":[{"type":"text","text":"hi"}]}"#), None);
        // A second pass finds nothing left to rename.
        let once = rename_tool_parts(r#"{"parts":[{"type":"tool-find","input":{"in":"meetings"}}]}"#).unwrap();
        assert_eq!(rename_tool_parts(&once), None);
    }

    /// v29 → v30: the table is added, and an artifact's earlier pages go with its asset.
    #[test]
    fn a_v29_database_gains_artifact_versions_that_go_with_their_asset() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "DROP TABLE artifact_versions;
             UPDATE meta SET value = '29' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        conn.execute_batch(
            "INSERT INTO assets (id, kind, path, created_at) VALUES ('a', 'artifact', 'assets/a.html', 1);
             INSERT INTO artifact_versions (asset_id, version, content, created_at) VALUES ('a', 1, '<p>old</p>', 1);
             DELETE FROM assets WHERE id = 'a';",
        )
        .unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM artifact_versions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    /// v30 → v31: meetings keep their rows, and gain what a redo needs.
    #[test]
    fn a_v30_database_keeps_its_meetings_and_gains_versions() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "DROP TABLE meeting_versions;
             ALTER TABLE meetings DROP COLUMN names;
             ALTER TABLE meetings DROP COLUMN spoken;
             ALTER TABLE meetings DROP COLUMN redoing;
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Standup', 1, 1);
             UPDATE meta SET value = '30' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let kept: (String, Option<String>, i64) = conn
            .query_row(
                "SELECT title, names, (SELECT COUNT(*) FROM meeting_versions) FROM meetings",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(kept, ("Standup".into(), None, 0));
    }

    /// v36 → v37: every dictation stays, waiting for no computer by name.
    #[test]
    fn a_v36_database_keeps_its_dictations() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "ALTER TABLE dictations DROP COLUMN computer;
             INSERT INTO dictations (id, text, created_at, duration_ms, model) VALUES ('d', 'said', 1, 900, 'parakeet');
             UPDATE meta SET value = '36' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let kept: (String, Option<String>, Option<String>) = conn
            .query_row("SELECT text, model, computer FROM dictations", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(kept, ("said".into(), Some("parakeet".into()), None));
    }

    /// A v31 database whose personalization is `value`, upgraded: the user's skills by name, and personalization as kept.
    fn upgrade_v31_personalization(value: &str) -> (Vec<(String, String, String)>, String) {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "DROP INDEX idx_chats_run;
             ALTER TABLE chats DROP COLUMN run_id;
             DROP TABLE runs;
             DROP TABLE routines;
             DROP TABLE skills;
             UPDATE meta SET value = '31' WHERE key = 'schema_version';",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES ('personalization', ?1, 1)",
            [value],
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let mut stmt = conn
            .prepare("SELECT name, body, description FROM skills WHERE source = 'user' ORDER BY name")
            .unwrap();
        let skills = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let kept = conn
            .query_row("SELECT value FROM settings WHERE key = 'personalization'", [], |r| {
                r.get(0)
            })
            .unwrap();
        (skills, kept)
    }

    // The upgrade to v35 loses a routine, or deletes its runs and their chats with the table it remakes.
    #[test]
    fn a_v34_databases_routines_keep_their_runs_and_can_do_without_a_skill() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE routines;
             CREATE TABLE routines (
                 id TEXT PRIMARY KEY, name TEXT NOT NULL,
                 skill_id TEXT NOT NULL REFERENCES skills(id) ON DELETE RESTRICT,
                 request TEXT, starts_on TEXT NOT NULL, model TEXT, tools TEXT NOT NULL,
                 notify TEXT NOT NULL DEFAULT 'result' CHECK (notify IN ('result', 'needs_you', 'never')),
                 enabled INTEGER NOT NULL DEFAULT 1, next_run_at INTEGER, created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX idx_routines_skill ON routines(skill_id);
             PRAGMA foreign_keys = ON;
             INSERT INTO routines VALUES
                 ('r', 'Plan', 'app-morning-plan', 'Skip the gym', '\"by_hand\"', 'lab::small', '{}', 'never', 0, 7, 1, 2);
             INSERT INTO runs (id, routine_id, occasion, status, created_at) VALUES ('n', 'r', 'at:1', 'done', 1);
             INSERT INTO chats (id, title, created_at, last_message_at, run_id) VALUES ('c', 'Plan', 1, 1, 'n');
             UPDATE meta SET value = '34' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        let kept = "SELECT COUNT(*) FROM routines WHERE id = 'r' AND name = 'Plan' AND skill_id = 'app-morning-plan'
             AND request = 'Skip the gym' AND model = 'lab::small' AND notify = 'never' AND enabled = 0
             AND next_run_at = 7 AND created_at = 1 AND updated_at = 2";
        assert_eq!(count(kept), 1);
        let result = "SELECT COUNT(*) FROM chats c JOIN runs n ON n.id = c.run_id WHERE n.routine_id = 'r'";
        assert_eq!(count(result), 1);

        conn.execute("UPDATE routines SET skill_id = NULL WHERE id = 'r'", [])
            .unwrap();
        // Foreign keys are on again: a routine takes its runs and their chats with it.
        conn.execute("DELETE FROM routines WHERE id = 'r'", []).unwrap();
        assert_eq!(count("SELECT COUNT(*) FROM chats"), 0);
    }

    // The upgrade to v36 keeps a stranger, or loses someone the user deals with, a name a meeting said or a link to who it meant.
    #[test]
    fn a_v35_databases_people_are_who_the_user_deals_with() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "DROP TABLE meeting_names; DROP TABLE meeting_relations; DROP TABLE dismissed_names;
             ALTER TABLE meeting_versions DROP COLUMN knowledge;
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Sync', 1, 1);
             UPDATE meta SET value = '35' WHERE key = 'schema_version';",
        )
        .unwrap();
        for cypher in [
            "CREATE (:Meeting {id: 'm'})",
            "CREATE (:Fact {id: 'f', text: 'Prefers Slack'})",
            "CREATE (:Person {id: 'invited', key: 'ada stone', name: 'Ada Stone', kind: 'person'})",
            "CREATE (:Person {id: 'edited', key: 'sam', name: 'Sam', kind: 'person', edited: true})",
            "CREATE (:Person {id: 'remembered', key: 'priya', name: 'Priya', kind: 'person'})",
            "CREATE (:Person {id: 'stranger', key: 'famous guest', name: 'Famous Guest', kind: 'person'})",
            "MATCH (m:Meeting), (e {id: 'invited'}) CREATE (m)-[:INVITED {name: 'ada stone'}]->(e)",
            "MATCH (m:Meeting), (e {id: 'invited'}) CREATE (m)-[:DISCUSSED {name: 'ada'}]->(e)",
            "MATCH (m:Meeting), (e {id: 'edited'}) CREATE (m)-[:DISCUSSED {name: 'sam'}]->(e)",
            "MATCH (m:Meeting), (e {id: 'edited'}) CREATE (m)-[:DISCUSSED {name: 'the captain'}]->(e)",
            "MATCH (m:Meeting), (e {id: 'stranger'}) CREATE (m)-[:DISCUSSED {name: 'famous guest'}]->(e)",
            "MATCH (f:Fact), (e {id: 'remembered'}) CREATE (f)-[:ABOUT]->(e)",
            "MATCH (a {id: 'stranger'}), (b {id: 'invited'}) CREATE (a)-[:RELATES {type: 'interviews', source: 'm'}]->(b)",
        ] {
            run_cypher(&conn, cypher, json!({})).unwrap();
        }
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let people = crate::knowledge::find_entities(&conn, "", None, 50).unwrap();
        let mut people: Vec<&str> = people.iter().map(|hit| hit.id.as_str()).collect();
        people.sort_unstable();
        assert_eq!(people, ["edited", "invited", "remembered"]);
        let relations = crate::knowledge::get_meeting_relations(&conn, &"m".into()).unwrap();
        let mentioned: Vec<&str> = relations.mentioned.iter().map(|name| name.name.as_str()).collect();
        assert_eq!((relations.entities.len(), mentioned), (2, vec!["Famous Guest"]));
        let read = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(
            read("SELECT group_concat(name_key || '>' || entity_id) FROM meeting_names WHERE by_user = 1"),
            "the captain>edited",
            "a first name finds its person by itself, so the user never said it"
        );
        assert_eq!(
            read("SELECT from_key || '>' || to_key FROM meeting_relations"),
            "famous guest>ada"
        );
    }

    // The upgrade to v34 loses who the user said they are, or leaves them apart from the person meetings mention.
    #[test]
    fn a_v33_databases_profile_becomes_the_users_card() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            r#"ALTER TABLE entity_names DROP COLUMN name;
               INSERT INTO settings (key, value, updated_at) VALUES
                   ('personalization', '{"profile":{"name":"Noor","about":"Runs payments."},"customInstructions":"Be short."}', 1);
               UPDATE meta SET value = '33' WHERE key = 'schema_version';"#,
        )
        .unwrap();
        run_cypher(
            &conn,
            "CREATE (:Meeting {id: 'm'})-[:DISCUSSED {name: 'noor'}]->(:Person {id: 'p', key: 'noor', name: 'Noor', kind: 'person'})",
            json!({}),
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        assert_eq!(crate::knowledge::get_self(&conn).unwrap().unwrap().id.as_str(), "p");
        let card = crate::knowledge::get_self_profile(&conn).unwrap().unwrap();
        assert_eq!(
            (card.name.as_str(), card.about.as_deref()),
            ("Noor", Some("Runs payments."))
        );
        let kept: String = conn
            .query_row("SELECT value FROM settings WHERE key = 'personalization'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(kept, r#"{"customInstructions":"Be short."}"#);
    }

    // The upgrade to v32 loses a saved prompt, or what is beside it in personalization.
    #[test]
    fn a_v31_databases_saved_prompts_become_skills() {
        let (skills, kept) = upgrade_v31_personalization(
            r#"{"customInstructions":"Be short.","savedPrompts":[{"id":"a","name":"Recap","prompt":"Recap this."},{"id":"b","name":"recap","prompt":"Again."}]}"#,
        );
        let skill = |name: &str, body: &str| (name.to_owned(), body.to_owned(), String::new());
        assert_eq!(skills, [skill("Recap", "Recap this."), skill("recap 2", "Again.")]);
        assert_eq!(kept, r#"{"customInstructions":"Be short."}"#);

        let unreadable = r#"{"savedPrompts":[{"name":"Recap","prompt":"Recap this."},{"name":7}]}"#;
        assert_eq!(upgrade_v31_personalization(unreadable), (vec![], unreadable.to_owned()));
    }

    #[test]
    fn a_v28_database_keeps_its_chats_under_the_new_names() {
        let conn = open_test_db();
        init_db(&conn);
        let parts = json!({ "parts": [
            { "type": "tool-find", "toolCallId": "a", "state": "output-available", "input": { "in": "meetings" },
              "output": { "content": "x", "isError": false, "meta": { "tool_name": "find" } } },
            { "type": "tool-read", "toolCallId": "b", "server": "files", "state": "output-available", "input": {} },
        ]})
        .to_string();
        conn.execute_batch("INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c', 'Chat', 1, 1);")
            .unwrap();
        conn.execute(
            "INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at) VALUES ('a', 'c', 0, 'model', ?1, 1)",
            [&parts],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO chat_messages (id, chat_id, seq, role, data, created_at) VALUES ('b', 'c', 1, 'model', 'not json', 2);
             INSERT INTO tool_calls (chat_id, tool, ok, created_at) VALUES ('c', 'find', 1, 1);
             UPDATE meta SET value = '28' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let data = |id: &str| -> String {
            conn.query_row("SELECT data FROM chat_messages WHERE id = ?1", [id], |r| r.get(0))
                .unwrap()
        };
        let renamed: Value = serde_json::from_str(&data("a")).unwrap();
        assert_eq!(renamed["parts"][0]["type"], "tool-roci_knowledge");
        assert_eq!(
            renamed["parts"][0]["input"],
            json!({"in": "meetings", "action": "find"})
        );
        assert_eq!(data("b"), "not json");
        let mut rows = conn.prepare("SELECT tool FROM tool_calls ORDER BY rowid").unwrap();
        let tools: Vec<String> = rows
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|tool| tool.unwrap())
            .collect();
        assert_eq!(tools, vec!["roci_knowledge", "read"]);
    }

    /// v27 → v28: chats stay, with no model picked.
    #[test]
    fn v28_chats_stay_and_have_no_model_picked() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c', 'Plans', 1, 1);
             ALTER TABLE chats DROP COLUMN model;
             UPDATE meta SET value = '27' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        let kept: (String, Option<String>) = conn
            .query_row("SELECT title, model FROM chats", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(kept, ("Plans".into(), None));
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    /// v26 → v27: topics and events go; one a memory is about becomes the project of that name, and links keep the name used.
    #[test]
    fn v27_keeps_what_memories_are_about_and_drops_other_topics() {
        let conn = open_test_db();
        init_db(&conn);
        for cypher in [
            "CREATE (:Meeting {id: 'm'}), (:Fact {id: 'f', text: 'Owns it'})",
            "CREATE (:Person {id: 'p', key: 'priya', name: 'Priya', kind: 'person', edited: true})",
            "CREATE (:Project {id: 'j', key: 'pricing', name: 'Pricing', kind: 'project'})",
            "CREATE (:Topic {id: 't', key: 'pricing', name: 'Pricing', kind: 'topic'})",
            "CREATE (:Event {id: 'e', key: 'offsite', name: 'Offsite', kind: 'event'})",
            "CREATE (:Topic {id: 'h', key: 'hiring', name: 'Hiring', kind: 'topic'})",
            "CREATE (:Person {id: 'y', key: 'you', name: 'You', kind: 'person'})",
            "MATCH (f:Fact), (h {id: 'h'}) CREATE (f)-[:ABOUT]->(h)",
            "MATCH (f:Fact), (y {id: 'y'}) CREATE (f)-[:ABOUT]->(y)",
            "MATCH (f:Fact), (t {id: 't'}) CREATE (f)-[:ABOUT]->(t)",
            "MATCH (m:Meeting), (e) WHERE e.kind IS NOT NULL CREATE (m)-[:DISCUSSED]->(e)",
        ] {
            run_cypher(&conn, cypher, json!({})).unwrap();
        }
        conn.execute_batch("DROP TABLE entity_names; DROP TABLE merged_entities; UPDATE meta SET value = '26' WHERE key = 'schema_version';")
            .unwrap();

        migrate_schema(&conn, &test_secrets()).unwrap();

        let read = |cypher: &str| run_cypher(&conn, cypher, json!({})).unwrap();
        assert_eq!(
            read("MATCH (:Meeting)-[r:DISCUSSED]->(e) RETURN e.kind AS kind, r.name AS name ORDER BY name"),
            [
                json!({"kind": "project", "name": "hiring"}),
                json!({"kind": "project", "name": "pricing"}),
                json!({"kind": "person", "name": "priya"}),
            ]
        );
        assert_eq!(
            read("MATCH (:Fact)-[:ABOUT]->(e) RETURN e.name AS name, e.kind AS kind ORDER BY name"),
            [
                json!({"name": "Hiring", "kind": "project"}),
                json!({"name": "Pricing", "kind": "project"})
            ]
        );
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    /// v25 → v26: the notes sync starts from now, so meetings already in Apple Notes aren't written twice.
    #[test]
    fn v26_the_notes_sync_starts_from_now() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            r#"DROP TABLE apple_notes;
               INSERT INTO settings (key, value, updated_at) VALUES ('appleNotesIntegration', '{"enabled":true,"since":5}', 1);
               UPDATE meta SET value = '25' WHERE key = 'schema_version';"#,
        )
        .unwrap();
        let before = crate::now_ms();
        migrate_schema(&conn, &test_secrets()).unwrap();
        let since: i64 = conn
            .query_row("SELECT json_extract(value, '$.since') FROM settings", [], |r| r.get(0))
            .unwrap();
        assert!(since >= before);
        assert!(has_column(&conn, "apple_notes", "body_hash").unwrap());
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    /// v24 → v25: a server saved as "Llama" is llama.cpp, the rest of its row kept; no other provider changes.
    #[test]
    fn v25_servers_saved_as_llama_are_llama_cpp() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            r#"INSERT INTO providers (provider, active, base_url, data, updated_at, api_key) VALUES
                 ('local:localhost:9931', 1, 'http://localhost:9931/v1', '{"server_app":"llama","models":[{"id":"a/b:Q8","name":"B"}]}', 7, x'01'),
                 ('local:mac.ts.net', 1, 'https://mac.ts.net/v1', '{"server_app":"ollama"}', 7, NULL),
                 ('openai', 1, NULL, NULL, 7, NULL), ('broken', 0, NULL, 'not json', 7, NULL);
               UPDATE meta SET value = '24' WHERE key = 'schema_version';"#,
        )
        .unwrap();
        migrate_schema(&conn, &test_secrets()).unwrap();
        let row = |id: &str| -> (bool, Option<String>, Option<String>, i64, Option<Vec<u8>>) {
            conn.query_row(
                "SELECT active, base_url, data, updated_at, api_key FROM providers WHERE provider = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap()
        };
        assert_eq!(
            row("local:localhost:9931"),
            (
                true,
                Some("http://localhost:9931/v1".into()),
                Some(r#"{"server_app":"llamacpp","models":[{"id":"a/b:Q8","name":"B"}]}"#.into()),
                7,
                Some(vec![1])
            )
        );
        assert_eq!(row("local:mac.ts.net").2.as_deref(), Some(r#"{"server_app":"ollama"}"#));
        assert_eq!(row("openai").2, None);
        assert_eq!(row("broken").2.as_deref(), Some("not json"));
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    /// v21 → v22: the RTF column goes; the old editor's list markers become Markdown's; other lines and endings stay.
    #[test]
    fn v22_notes_become_markdown() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "ALTER TABLE notes ADD COLUMN formatting BLOB;
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Standup', 1, 1);
             INSERT INTO notes (id, meeting_id, text, formatting, created_at, updated_at) VALUES
                 ('a', 'm', 'Plan' || char(10) || char(9) || '•' || char(9) || 'ask Aisha' || char(10) || '1.' || char(9) || 'meters' || char(10), x'01', 1, 1);
             UPDATE meta SET value = '21' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &Secrets::from_key([7; 32])).unwrap();
        let text: String = conn.query_row("SELECT text FROM notes", [], |r| r.get(0)).unwrap();
        assert_eq!(text, "Plan\n- ask Aisha\n1. meters\n");
        assert!(!has_column(&conn, "notes", "formatting").unwrap());
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    /// v20 → v21: a meeting's old notes join into one document in the order written; nothing is lost.
    #[test]
    fn v21_old_notes_join_into_one_document() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "DROP INDEX idx_notes_meeting; CREATE INDEX idx_notes_meeting ON notes(meeting_id);
             ALTER TABLE meetings DROP COLUMN needs_setup;
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Standup', 1, 1), ('k', 'Kickoff', 1, 1);
             INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES
                 ('b', 'm', 'second', 2, 2), ('a', 'm', 'first', 1, 1), ('c', 'k', 'only', 5, 5);
             UPDATE meta SET value = '20' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &Secrets::from_key([7; 32])).unwrap();
        let notes = |id: &str| -> (i64, String) {
            conn.query_row(
                "SELECT COUNT(*), group_concat(text) FROM notes WHERE meeting_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
        };
        assert_eq!(notes("m"), (1, "first\nsecond".into()));
        assert_eq!(notes("k"), (1, "only".into()));
    }

    /// v19 → v20: rewrites old due dates into the one stored form and keeps text that names no date.
    #[test]
    fn v20_due_dates_take_the_one_stored_form() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "INSERT INTO todos (id, text, due_date, source, created_at) VALUES
                 ('old', 'a', '2026-12-24T04:00:00.000Z', 'user', 1), ('day', 'b', '2026-12-24', 'user', 1),
                 ('word', 'c', 'next Friday', 'user', 1);
             UPDATE meta SET value = '19' WHERE key = 'schema_version';",
        )
        .unwrap();
        migrate_schema(&conn, &Secrets::from_key([7; 32])).unwrap();
        let due = |id: &str| -> String {
            conn.query_row("SELECT due_date FROM todos WHERE id = ?1", [id], |r| r.get(0))
                .unwrap()
        };
        let old = crate::meetings::due::TodoDue::read("2026-12-24T04:00:00.000Z")
            .unwrap()
            .format();
        assert_eq!(
            (due("old"), due("day"), due("word")),
            (old, "2026-12-24".into(), "next Friday".into())
        );
    }

    /// v17 → v18: old vectors go (search's model changed since, so its pieces are embedded again); index state loses its hash.
    #[test]
    fn v17_vectors_go_and_index_state_loses_its_hash() {
        let conn = open_test_db();
        init_db(&conn);
        let vector = format!("[{}]", vec!["0.1"; DEFAULT_DIM as usize].join(","));
        conn.execute_batch(&format!(
            "DROP TRIGGER assets_kept_bi; DROP TRIGGER assets_kept_bu; DROP TRIGGER assets_kept_au;
             DROP TABLE vec_chunks; DROP TABLE index_state;
             CREATE VIRTUAL TABLE vec_chunks USING vec0(chunk_id INTEGER PRIMARY KEY, owner_kind TEXT PARTITION KEY, embedding float[{DEFAULT_DIM}]);
             CREATE TABLE index_state (owner_kind TEXT NOT NULL, owner_id TEXT NOT NULL, text_hash TEXT NOT NULL, version INTEGER NOT NULL,
                 state TEXT NOT NULL, error TEXT, attempted_at INTEGER NOT NULL, PRIMARY KEY (owner_kind, owner_id));
             INSERT INTO assets (id, kind, path, created_at, kept) VALUES ('f', 'file', 'assets/f.pdf', 1, 1);
             INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES ('file', 'f', 0, 'Q3 pricing', 'page');
             INSERT INTO vec_chunks (chunk_id, owner_kind, embedding) VALUES (last_insert_rowid(), 'file', '{vector}');
             INSERT INTO index_state VALUES ('file', 'f', 'h', 1, 'ready', NULL, 0);
             UPDATE meta SET value = '17' WHERE key = 'schema_version';"
        ))
        .expect("v17 tables");

        migrate_schema(&conn, &test_secrets()).expect("upgrade");

        let vectors: i64 = conn
            .query_row("SELECT COUNT(*) FROM vec_chunks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(vectors, 0);
        let hash: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('index_state') WHERE name = 'text_hash'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(hash, 0);
        conn.execute_batch("INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c', 'Chat', 1, 1);")
            .unwrap();
        assert!(
            conn.execute("UPDATE assets SET chat_id = 'c' WHERE id = 'f'", [])
                .is_err(),
            "a kept file can't have a parent"
        );
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn v15_search_pieces_move_into_the_one_index() {
        let conn = open_test_db();
        init_db(&conn);
        // The v15 search tables, as they were (each owner's pieces, keyword index and vectors apart).
        conn.execute_batch(&format!(
            "DROP TRIGGER meetings_chunks_ad; DROP TRIGGER chats_chunks_ad; DROP TRIGGER dictations_chunks_ad; DROP TRIGGER files_source_ad; DROP TRIGGER assets_kept_au; DROP TABLE vec_chunks; DROP TABLE chunks_fts; DROP TABLE chunks;
             CREATE TABLE chunks (id INTEGER PRIMARY KEY AUTOINCREMENT, meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
                 chunk_index INTEGER NOT NULL, chunk_text TEXT NOT NULL, chunk_type TEXT NOT NULL DEFAULT 'transcript',
                 start_pos INTEGER, end_pos INTEGER, UNIQUE(meeting_id, chunk_index));
             CREATE TABLE chat_chunks (id INTEGER PRIMARY KEY AUTOINCREMENT, chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
                 chunk_index INTEGER NOT NULL, chunk_text TEXT NOT NULL, chunk_type TEXT NOT NULL DEFAULT 'turn', UNIQUE(chat_id, chunk_index));
             CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_text, content=chunks, content_rowid=id);
             CREATE VIRTUAL TABLE chat_chunks_fts USING fts5(chunk_text, content=chat_chunks, content_rowid=id);
             CREATE TRIGGER chunks_ai AFTER INSERT ON chunks BEGIN INSERT INTO chunks_fts(rowid, chunk_text) VALUES (new.id, new.chunk_text); END;
             CREATE TRIGGER chat_chunks_ai AFTER INSERT ON chat_chunks BEGIN INSERT INTO chat_chunks_fts(rowid, chunk_text) VALUES (new.id, new.chunk_text); END;
             CREATE VIRTUAL TABLE vec_chunks USING vec0(chunk_id INTEGER PRIMARY KEY, embedding float[{DEFAULT_DIM}]);
             CREATE VIRTUAL TABLE chat_vec_chunks USING vec0(chunk_id INTEGER PRIMARY KEY, embedding float[{DEFAULT_DIM}]);
             INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m', 'Standup', 1, 1);
             INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c', 'Chat', 1, 1);
             INSERT INTO chunks (meeting_id, chunk_index, chunk_text) VALUES ('m', 0, 'budget review');
             INSERT INTO chat_chunks (chat_id, chunk_index, chunk_text) VALUES ('c', 0, 'budget question');
             UPDATE meta SET value = '15' WHERE key = 'schema_version';"
        ))
        .expect("v15 search tables");

        migrate_schema(&conn, &test_secrets()).expect("upgrade");

        let owners: Vec<String> = conn
            .prepare("SELECT c.owner_kind || ':' || c.owner_id FROM chunks_fts f JOIN chunks c ON c.id = f.rowid WHERE chunks_fts MATCH 'budget' ORDER BY 1")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            owners,
            ["chat:c", "meeting:m"],
            "both pieces moved, keyword index rebuilt"
        );
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('chat_chunks', 'chat_chunks_fts', 'chat_vec_chunks', 'meeting_chunks_v15')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0, "the old tables are gone");
        conn.execute("DELETE FROM chats WHERE id = 'c'", []).unwrap();
        let chat_pieces: i64 = conn
            .query_row("SELECT COUNT(*) FROM chunks WHERE owner_kind = 'chat'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(chat_pieces, 0, "an owner's delete trigger is in place");
    }

    #[test]
    fn schema_creates_all_tables() {
        let conn = open_test_db();
        init_db(&conn);

        let expected_tables = vec![
            "meta",
            "meetings",
            "transcripts",
            "summaries",
            "assets",
            "purge_queue",
            "notes",
            "todos",
            "reminders",
            "chats",
            "chat_messages",
            "dictations",
            "settings",
            "providers",
            "categories",
            "meeting_categories",
            "chunks",
            "chunks_fts",
            "vec_chunks",
            "usage_log",
            "tool_calls",
            "entity_names",
            "merged_entities",
            "meeting_names",
            "meeting_relations",
            "dismissed_names",
            "skills",
            // GraphQLite's own (it creates and owns them; an update that renames them fails here).
            "nodes",
            "edges",
            "node_labels",
            "property_keys",
        ];

        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .expect("prepare");

        let existing: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .expect("query")
            .filter_map(|r| r.ok())
            .collect();

        for table in &expected_tables {
            assert!(existing.contains(&table.to_string()), "missing table: {}", table);
        }

        // Verify meta entries
        let sv: String = conn
            .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |row| {
                row.get(0)
            })
            .expect("schema_version");
        assert_eq!(sv, SCHEMA_VERSION.to_string());

        let model: String = conn
            .query_row("SELECT value FROM meta WHERE key='embedding_model'", [], |row| {
                row.get(0)
            })
            .expect("embedding_model");
        assert_eq!(model, DEFAULT_MODEL);
    }

    #[test]
    fn a_v13_database_keeps_its_usage_and_gains_audio_seconds() {
        let conn = open_test_db();
        init_db(&conn);
        conn.execute_batch(
            "INSERT INTO usage_log (id, timestamp, category, provider, model) VALUES ('old', 1, 'summary', 'openai', 'gpt');
             ALTER TABLE usage_log DROP COLUMN audio_seconds;",
        )
        .unwrap();
        write_schema_version(&conn, 13).unwrap();
        migrate_schema(&conn, &test_secrets()).expect("v13 upgrades");
        assert_eq!(read_schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let seconds: f64 = conn
            .query_row("SELECT audio_seconds FROM usage_log WHERE id = 'old'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(seconds, 0.0, "the old row stays, with no audio");
    }

    #[test]
    fn foreign_keys_cascade_on_meeting_delete() {
        let conn = open_test_db();
        init_db(&conn);

        let now = now_test_millis();

        // Insert meeting
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params!["m1", "Test Meeting", now, now],
        )
        .expect("insert meeting");

        // Insert children
        conn.execute(
            "INSERT INTO transcripts (meeting_id, text, created_at) VALUES (?1, ?2, ?3)",
            params!["m1", "Hello world", now],
        )
        .expect("insert transcript");
        conn.execute(
            "INSERT INTO summaries (meeting_id, overview, data, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["m1", "", "{}", now, now],
        )
        .expect("insert summary");
        conn.execute(
            "INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["n1", "m1", "a note", now, now],
        )
        .expect("insert note");
        conn.execute(
            "INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["t1", "m1", "do thing", "ai", now],
        )
        .expect("insert todo");
        conn.execute(
            "INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES ('meeting', ?1, ?2, ?3, 'transcript')",
            params!["m1", 0, "chunk text"],
        )
        .expect("insert chunk");
        conn.execute(
            "INSERT INTO assets (id, kind, path, meeting_id, created_at) VALUES (?1, 'recording', ?2, ?3, ?4)",
            params!["r1", "recordings/test.wav", "m1", now],
        )
        .expect("insert recording");

        // Insert category + meeting_category
        conn.execute(
            "INSERT INTO categories (id, name, created_at) VALUES (?1, ?2, ?3)",
            params!["cat1", "Design", now],
        )
        .expect("insert category");
        conn.execute(
            "INSERT INTO meeting_categories (meeting_id, category_id) VALUES (?1, ?2)",
            params!["m1", "cat1"],
        )
        .expect("insert meeting_category");

        // Insert chat linked to meeting
        conn.execute(
            "INSERT INTO chats (id, title, meeting_id, created_at, last_message_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["c1", "Chat 1", "m1", now, now],
        )
        .expect("insert chat");

        // Delete meeting — should cascade
        conn.execute("DELETE FROM meetings WHERE id = ?1", params!["m1"])
            .expect("delete meeting");

        // Assert cascaded deletions
        let transcript_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?1",
                params!["m1"],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(transcript_count, 0, "transcript should cascade-delete");

        let summary_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM summaries WHERE meeting_id = ?1",
                params!["m1"],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(summary_count, 0, "summary should cascade-delete");

        let notes_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM notes WHERE meeting_id = ?1", params!["m1"], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(notes_count, 0, "notes should cascade-delete");

        let todos_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM todos WHERE meeting_id = ?1", params!["m1"], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(todos_count, 0, "todos should cascade-delete");

        let chunks_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM chunks WHERE owner_kind = 'meeting' AND owner_id = ?1",
                params!["m1"],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(chunks_count, 0, "chunks should cascade-delete");

        let assets_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM assets WHERE meeting_id = ?1",
                params!["m1"],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(assets_count, 0, "assets should cascade-delete");
        let queued: String = conn
            .query_row("SELECT ref FROM purge_queue WHERE kind = 'file'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(queued, "recordings/test.wav", "a deleted asset queues its file");

        let mc_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM meeting_categories WHERE meeting_id = ?1",
                params!["m1"],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(mc_count, 0, "meeting_categories should cascade-delete");

        // Chat should survive but meeting_id set to NULL
        let chat_meeting_id: Option<String> = conn
            .query_row("SELECT meeting_id FROM chats WHERE id = ?1", params!["c1"], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(chat_meeting_id, None, "chat meeting_id should be SET NULL");

        // Category should survive
        let cat_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM categories WHERE id = ?1", params!["cat1"], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(cat_count, 1, "category should survive");
    }

    #[test]
    fn check_constraints_reject_invalid_enum_values() {
        let conn = open_test_db();
        init_db(&conn);
        let now = now_test_millis();

        // Insert meeting (required for FK)
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params!["m1", "Test", now, now],
        )
        .expect("insert meeting");

        // todos.source CHECK
        let err = conn.execute(
            "INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["t1", "m1", "do", "invalid_source", now],
        );
        assert!(err.is_err(), "todos.source should reject invalid value");

        // reminders.status CHECK
        conn.execute(
            "INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["t2", "m1", "do", "ai", now],
        )
        .expect("insert todo for reminder test");
        let err = conn.execute(
            "INSERT INTO reminders (todo_id, notification_id, fire_at, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params!["t2", 1, now, "invalid_status", now],
        );
        assert!(err.is_err(), "reminders.status should reject invalid value");

        // chat_messages.role CHECK
        conn.execute(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES (?1, ?2, ?3, ?4)",
            params!["c1", "Chat", now, now],
        )
        .expect("insert chat");
        let err = conn.execute(
            "INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params!["msg1", "c1", 0, "bot", "hi", now],
        );
        assert!(err.is_err(), "chat_messages.role should reject 'bot'");
    }

    #[test]
    fn unique_constraint_rejects_duplicate_chat_message_seq() {
        let conn = open_test_db();
        init_db(&conn);
        let now = now_test_millis();

        conn.execute(
            "INSERT INTO chats (id, title, created_at, last_message_at) VALUES (?1, ?2, ?3, ?4)",
            params!["c1", "Chat", now, now],
        )
        .expect("insert chat");

        conn.execute(
            "INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params!["msg1", "c1", 0, "user", "first", now],
        )
        .expect("insert first message");

        let err = conn.execute(
            "INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params!["msg2", "c1", 0, "model", "dupe", now],
        );
        assert!(err.is_err(), "UNIQUE(chat_id, seq) should reject duplicate");
    }

    #[test]
    fn foreign_key_rejects_invalid_parent() {
        let conn = open_test_db();
        init_db(&conn);
        let now = now_test_millis();

        let err = conn.execute(
            "INSERT INTO transcripts (meeting_id, text, created_at) VALUES (?1, ?2, ?3)",
            params!["nonexistent", "text", now],
        );
        assert!(err.is_err(), "should reject transcript with nonexistent meeting_id");

        let err = conn.execute(
            "INSERT INTO chunks (meeting_id, chunk_index, chunk_text) VALUES (?1, ?2, ?3)",
            params!["nonexistent", 0, "text"],
        );
        assert!(err.is_err(), "should reject chunk with nonexistent meeting_id");
    }

    #[test]
    fn a_version_that_cannot_be_read_fails_the_open_instead_of_skipping_upgrades() {
        let conn = open_test_db();
        assert_eq!(read_schema_version(&conn).unwrap(), 0, "a new database");
        conn.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
            .unwrap();
        assert!(
            migrate_schema(&conn, &test_secrets()).is_err(),
            "meta without a version"
        );
        conn.execute("INSERT INTO meta (key, value) VALUES ('schema_version', 'v?')", [])
            .unwrap();
        assert!(
            migrate_schema(&conn, &test_secrets()).is_err(),
            "a version that isn't a number"
        );
        let tables: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name = 'meetings'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(tables, 0, "nothing created over it");
    }

    #[test]
    fn migration_is_transactional_no_partial_apply() {
        let conn = open_test_db();

        // Table doesn't exist yet because migrate_schema() hasn't run
        let has_meta: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='meta'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)
            .unwrap_or(false);
        assert!(!has_meta, "meta table should not exist before migration");

        migrate_schema(&conn, &test_secrets()).expect("migrate");

        // After migration, schema_version is current
        let sv: String = conn
            .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))
            .expect("schema_version");
        assert_eq!(sv, SCHEMA_VERSION.to_string());

        // Running migrate_schema again is idempotent
        migrate_schema(&conn, &test_secrets()).expect("migrate again");
        let sv2: String = conn
            .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))
            .expect("schema_version");
        assert_eq!(sv2, SCHEMA_VERSION.to_string());
    }

    fn now_test_millis() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
    }

    #[test]
    fn a_new_embedding_model_drops_old_vectors_once() {
        let conn = open_test_db();
        init_db(&conn);
        let now = now_test_millis();
        conn.execute(
            "INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'M', ?1, ?1)",
            params![now],
        )
        .expect("insert meeting");
        let vector = format!("[{}]", vec!["0.1"; DEFAULT_DIM as usize].join(","));
        conn.execute("INSERT INTO vec_chunks (chunk_id, owner_kind, owner_id, kept, picture, embedding) VALUES (1, 'meeting', 'm1', 0, 0, ?1)", params![vector]).expect("insert vector");
        conn.execute("UPDATE meta SET value = 'old-model' WHERE key = 'embedding_model'", [])
            .expect("set old model");

        migrate_schema(&conn, &test_secrets()).expect("migrate");

        let vectors: i64 = conn
            .query_row("SELECT COUNT(*) FROM vec_chunks", [], |r| r.get(0))
            .unwrap();
        let model: String = conn
            .query_row("SELECT value FROM meta WHERE key = 'embedding_model'", [], |r| r.get(0))
            .unwrap();
        assert_eq!((vectors, model.as_str()), (0, DEFAULT_MODEL));

        conn.execute("INSERT INTO vec_chunks (chunk_id, owner_kind, owner_id, kept, picture, embedding) VALUES (2, 'meeting', 'm1', 0, 0, ?1)", params![vector]).expect("insert vector");
        migrate_schema(&conn, &test_secrets()).expect("migrate again");
        let kept: i64 = conn
            .query_row("SELECT COUNT(*) FROM vec_chunks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kept, 1, "the same model keeps its vectors");
    }
}
