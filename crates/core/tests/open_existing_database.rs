//! An existing user database opens unchanged.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use roci_core::events::Events;
use roci_core::secrets::Secrets;
use roci_core::store::{Store, schema};
use roci_core::{Paths, now_ms};
use rusqlite::{Connection, params};

const SCHEMA_V18: &str = include_str!("fixtures/schema_v18.sql");
/// GraphQLite's tables, by how their names start.
const GRAPH_TABLES: [&str; 5] = ["nodes", "edges", "node_", "edge_", "property_keys"];
/// What the upgrades since v18 change.
const UPGRADED_OBJECTS: [&str; 42] = [
    "chunks_ai",
    "chunks_ad",
    "chunks_au",
    "index_state",
    "dictations",
    "dictations_chunks_ad",
    "dictations_index_state_ad",
    "chats",
    "meetings",
    "notes",
    "idx_notes_meeting",
    "apple_notes",
    "sqlite_autoindex_apple_notes_1",
    "sqlite_autoindex_apple_notes_2",
    "entity_names",
    "sqlite_autoindex_entity_names_1",
    "merged_entities",
    "sqlite_autoindex_merged_entities_1",
    "idx_entity_names_entity",
    "artifact_versions",
    "sqlite_autoindex_artifact_versions_1",
    "meeting_versions",
    "sqlite_autoindex_meeting_versions_1",
    "skills",
    "sqlite_autoindex_skills_1",
    "sqlite_autoindex_skills_2",
    "routines",
    "sqlite_autoindex_routines_1",
    "idx_routines_skill",
    "runs",
    "sqlite_autoindex_runs_1",
    "sqlite_autoindex_runs_2",
    "idx_runs_meeting",
    "idx_runs_routine",
    "idx_chats_run",
    "meeting_names",
    "sqlite_autoindex_meeting_names_1",
    "idx_meeting_names_name",
    "meeting_relations",
    "sqlite_autoindex_meeting_relations_1",
    "dismissed_names",
    "sqlite_autoindex_dismissed_names_1",
];
/// The vector table, its shadow tables and their indexes, remade when search's model changes.
const VECTORS: &str = "vec_chunks";
/// The rows 2.0.2's upgrade writes: the vectors and model a model change rewrites, and first-run setup marked done.
const MODEL_ROWS: [&str; 4] = ["FROM vec_chunks", "embedding_model=", "embedding_dim=", "onboarding{"];
const TEST_KEY: [u8; 32] = [9; 32];

fn test_paths(dir: &Path, database: &Path) -> Paths {
    Paths {
        app_data: dir.to_path_buf(),
        database: database.to_path_buf(),
        resources: dir.join("resources"),
        logs: dir.join("logs"),
        downloads: dir.join("downloads"),
        llama_server: None,
    }
}

/// Every schema object, as SQLite records it.
fn read_schema(conn: &Connection) -> Vec<(String, String, Option<String>)> {
    conn.prepare("SELECT type, name, sql FROM sqlite_master ORDER BY type, name")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// A v18 database as the old app left it: its schema and one row in each main table.
fn write_v18_database(path: &Path) {
    schema::register_extensions();
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
        .unwrap();
    // GraphQLite makes its own tables as each connection opens, so the fixture's copies of them must not fail.
    let schema = SCHEMA_V18
        .replace("CREATE TABLE ", "CREATE TABLE IF NOT EXISTS ")
        .replace("CREATE INDEX ", "CREATE INDEX IF NOT EXISTS ");
    conn.execute_batch(&schema).unwrap();
    let sealed = Secrets::from_key(TEST_KEY).seal_key("sk-test").unwrap();
    let vector: Vec<u8> = (0..1024).flat_map(|i| (i as f32 / 1024.0).to_le_bytes()).collect();
    conn.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('schema_version', '18'), ('embedding_model', 'qwen3-embedding-0.6b'),
             ('embedding_dim', '1024'), ('created_at', '1795374284806'), ('inline_attachments_moved', '1');
         INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES ('m1', 'Planning', 'ready', 1, 2);
         INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m1', 'We agreed to ship on Friday.', 3);
         INSERT INTO summaries (meeting_id, overview, data, created_at, updated_at) VALUES ('m1', 'Ship Friday', '{}', 4, 4);
         INSERT INTO todos (id, meeting_id, text, source, created_at) VALUES ('t1', 'm1', 'Write release notes', 'ai', 5);
         INSERT INTO chats (id, title, created_at, last_message_at) VALUES ('c1', 'Release', 6, 7);
         INSERT INTO chat_messages (id, chat_id, seq, role, text, created_at) VALUES ('cm1', 'c1', 0, 'user', 'When do we ship?', 7);
         INSERT INTO settings (key, value, updated_at) VALUES ('theme', '\"dark\"', 8);
         INSERT INTO chunks (owner_kind, owner_id, chunk_index, chunk_text, chunk_type) VALUES ('meeting', 'm1', 0, 'ship on Friday', 'transcript');",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO providers (provider, active, updated_at, api_key) VALUES ('openai', 1, 9, ?1)",
        params![sealed],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO vec_chunks (chunk_id, owner_kind, owner_id, kept, embedding) VALUES (1, 'meeting', 'm1', 0, ?1)",
        params![vector],
    )
    .unwrap();
}

/// Every row of the tables the test fills, in a fixed order.
fn read_rows(conn: &Connection) -> Vec<String> {
    let queries = [
        "SELECT key || '=' || value FROM meta ORDER BY key",
        "SELECT id || title || status || created_at || updated_at FROM meetings",
        "SELECT meeting_id || text FROM transcripts",
        "SELECT meeting_id || overview || data FROM summaries",
        "SELECT id || text || source FROM todos",
        "SELECT id || title FROM chats",
        "SELECT id || seq || role || text FROM chat_messages",
        "SELECT key || value FROM settings",
        "SELECT provider || active || hex(api_key) FROM providers",
        "SELECT id || chunk_text FROM chunks",
        "SELECT chunk_id || owner_id || hex(embedding) FROM vec_chunks",
        "SELECT rowid FROM chunks_fts WHERE chunks_fts MATCH 'friday'",
    ];
    queries
        .iter()
        .flat_map(|query| {
            conn.prepare(query)
                .unwrap()
                .query_map([], |r| r.get::<_, rusqlite::types::Value>(0))
                .unwrap()
                .map(|value| format!("{query}: {:?}", value.unwrap()))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[tokio::test]
async fn an_existing_v18_database_opens_with_its_schema_and_rows_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("app.db");
    write_v18_database(&database);
    let (schema_before, rows_before) = {
        let conn = Connection::open(&database).unwrap();
        (read_schema(&conn), read_rows(&conn))
    };
    assert!(rows_before.len() > 10, "the fixture has rows: {rows_before:?}");

    let store = Store::open_store(
        test_paths(dir.path(), &database),
        Events::new(),
        Secrets::from_key(TEST_KEY),
    )
    .await
    .unwrap();
    let (schema_after, rows_after, key) = store
        .write_blocking(|conn| {
            let sealed: Vec<u8> = conn.query_row("SELECT api_key FROM providers", [], |r| r.get(0))?;
            Ok((read_schema(conn), read_rows(conn), sealed))
        })
        .await
        .unwrap();

    // Search's model changed since v18: its vector table is remade empty, at the new size.
    let upgraded = |name: &str| UPGRADED_OBJECTS.contains(&name) || name.contains(VECTORS);
    let kept = |schema: &[(String, String, Option<String>)]| -> Vec<_> {
        schema.iter().filter(|(_, name, _)| !upgraded(name)).cloned().collect()
    };
    assert_eq!(
        kept(&schema_after),
        kept(&schema_before),
        "the schema is unchanged but for the upgrades"
    );
    for name in UPGRADED_OBJECTS {
        assert!(
            schema_after.iter().any(|(_, n, _)| n == name),
            "the upgrades keep {name}"
        );
    }
    // Every row is unchanged but the stored schema version and what search's new model rewrites.
    let version = |rows: &[String]| -> Vec<String> {
        rows.iter()
            .filter(|row| !row.contains("schema_version=") && !MODEL_ROWS.iter().any(|m| row.contains(m)))
            .cloned()
            .collect()
    };
    assert!(
        rows_after
            .iter()
            .any(|row| row.contains(&format!("embedding_model={}", schema::DEFAULT_MODEL))),
        "search's model is the new one"
    );
    assert!(
        !rows_after.iter().any(|row| row.contains("FROM vec_chunks")),
        "old vectors are gone"
    );
    assert_eq!(version(&rows_after), version(&rows_before), "every row is unchanged");
    assert!(
        rows_after
            .iter()
            .any(|row| row.contains(&format!("schema_version={}", schema::SCHEMA_VERSION)))
    );
    assert_eq!(
        store.secrets().open_key(&key).unwrap(),
        "sk-test",
        "the saved API key still opens"
    );
    assert!(now_ms() > 1_795_374_284_806, "time is Unix milliseconds");
}

/// The user's own database, copied first so it is never touched: `CORE_TEST_DATABASE=<path> cargo test -- --ignored`.
#[tokio::test]
#[ignore = "reads a real database named by CORE_TEST_DATABASE"]
async fn a_copy_of_a_real_database_keeps_its_rows() {
    let source = std::env::var("CORE_TEST_DATABASE").expect("CORE_TEST_DATABASE names a database");
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("copy.db");
    // The file and its WAL are copied, so the original is never opened (GraphQLite writes its tables on open).
    std::fs::copy(&source, &database).unwrap();
    for suffix in ["-wal", "-shm"] {
        let side = format!("{source}{suffix}");
        if Path::new(&side).exists() {
            std::fs::copy(&side, format!("{}{suffix}", database.display())).unwrap();
        }
    }
    schema::register_extensions();
    let count_rows = |conn: &Connection| -> Vec<(String, i64)> {
        read_schema(conn)
            .into_iter()
            .filter(|(kind, name, _)| kind == "table" && !name.starts_with("sqlite_"))
            .map(|(_, name, _)| {
                let count = conn
                    .query_row(&format!("SELECT COUNT(*) FROM \"{name}\""), [], |r| r.get(0))
                    .unwrap();
                (name, count)
            })
            .collect()
    };
    let (schema_before, counts_before) = {
        let conn = Connection::open(&database).unwrap();
        (read_schema(&conn), count_rows(&conn))
    };

    let store = Store::open_store(
        test_paths(dir.path(), &database),
        Events::new(),
        Secrets::from_key(TEST_KEY),
    )
    .await
    .unwrap();
    let (schema_after, counts_after) = store
        .write_blocking(move |conn| Ok((read_schema(conn), count_rows(conn))))
        .await
        .unwrap();

    let upgraded = |name: &str| UPGRADED_OBJECTS.contains(&name) || name.contains(VECTORS);
    let is_graph = |name: &str| GRAPH_TABLES.iter().any(|prefix| name.starts_with(prefix));
    let kept_schema = |schema: &[(String, String, Option<String>)]| -> Vec<_> {
        schema.iter().filter(|(_, name, _)| !upgraded(name)).cloned().collect()
    };
    let kept_counts = |counts: &[(String, i64)]| -> Vec<_> {
        let kept = |name: &str| !upgraded(name) && !is_graph(name);
        counts.iter().filter(|(name, _)| kept(name)).cloned().collect()
    };
    for (name, after) in counts_after.iter().filter(|(name, _)| is_graph(name)) {
        let before = counts_before.iter().find(|(n, _)| n == name).map(|(_, count)| count);
        println!("{name}: {before:?} -> {after}");
    }
    assert_eq!(kept_schema(&schema_after), kept_schema(&schema_before));
    assert_eq!(kept_counts(&counts_after), kept_counts(&counts_before));
}
