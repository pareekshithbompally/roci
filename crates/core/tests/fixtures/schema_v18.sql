CREATE TABLE nodes (  id INTEGER PRIMARY KEY AUTOINCREMENT);
CREATE TABLE edges (  id INTEGER PRIMARY KEY AUTOINCREMENT,  source_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  target_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  type TEXT NOT NULL);
CREATE TABLE property_keys (  id INTEGER PRIMARY KEY AUTOINCREMENT,  key TEXT UNIQUE NOT NULL);
CREATE TABLE node_labels (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  label TEXT NOT NULL,  PRIMARY KEY (node_id, label));
CREATE TABLE node_props_int (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value INTEGER NOT NULL,  PRIMARY KEY (node_id, key_id));
CREATE TABLE node_props_text (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value TEXT NOT NULL,  PRIMARY KEY (node_id, key_id));
CREATE TABLE node_props_real (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value REAL NOT NULL,  PRIMARY KEY (node_id, key_id));
CREATE TABLE node_props_bool (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value INTEGER NOT NULL CHECK (value IN (0, 1)),  PRIMARY KEY (node_id, key_id));
CREATE TABLE edge_props_int (  edge_id INTEGER NOT NULL REFERENCES edges(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value INTEGER NOT NULL,  PRIMARY KEY (edge_id, key_id));
CREATE TABLE edge_props_text (  edge_id INTEGER NOT NULL REFERENCES edges(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value TEXT NOT NULL,  PRIMARY KEY (edge_id, key_id));
CREATE TABLE edge_props_real (  edge_id INTEGER NOT NULL REFERENCES edges(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value REAL NOT NULL,  PRIMARY KEY (edge_id, key_id));
CREATE TABLE edge_props_bool (  edge_id INTEGER NOT NULL REFERENCES edges(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value INTEGER NOT NULL CHECK (value IN (0, 1)),  PRIMARY KEY (edge_id, key_id));
CREATE TABLE node_props_json (  node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value TEXT NOT NULL CHECK (json_valid(value)),  PRIMARY KEY (node_id, key_id));
CREATE TABLE edge_props_json (  edge_id INTEGER NOT NULL REFERENCES edges(id) ON DELETE CASCADE,  key_id INTEGER NOT NULL REFERENCES property_keys(id),  value TEXT NOT NULL CHECK (json_valid(value)),  PRIMARY KEY (edge_id, key_id));
CREATE TABLE meta (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
CREATE TABLE meetings (
            id                    TEXT PRIMARY KEY,
            title                 TEXT    NOT NULL,
            input_source          TEXT,
            status                TEXT    NOT NULL DEFAULT 'ready' CHECK(status IN (
                                      'recording','captured','transcribing','transcribed',
                                      'summarizing','ready','failed')),
            failed_step           TEXT CHECK(failed_step IN ('record','transcribe','summarize')),
            error                 TEXT,
            title_source          TEXT    NOT NULL DEFAULT 'default' CHECK(title_source IN ('default','calendar','user','ai')),
            step_attempts         INTEGER NOT NULL DEFAULT 0,
            audio_removed_at      INTEGER,
            calendar_event_id     TEXT,
            calendar_meta         TEXT,
            created_at            INTEGER NOT NULL,
            updated_at            INTEGER NOT NULL
        );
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
CREATE TABLE reminders (
            todo_id         TEXT PRIMARY KEY REFERENCES todos(id) ON DELETE CASCADE,
            notification_id INTEGER NOT NULL,
            fire_at         INTEGER NOT NULL,
            status          TEXT    NOT NULL CHECK(status IN ('scheduled','fired','cancelled')),
            created_at      INTEGER NOT NULL
        );
CREATE TABLE chats (
            id              TEXT PRIMARY KEY,
            title           TEXT    NOT NULL,
            meeting_id      TEXT REFERENCES meetings(id) ON DELETE SET NULL,
            created_at      INTEGER NOT NULL,
            last_message_at INTEGER NOT NULL
        );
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
            -- AES-256-GCM under the Keychain's Roci Safe Storage key (api_keys.rs); NULL when none is saved.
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
CREATE TABLE assets (
        id               TEXT PRIMARY KEY,
        kind             TEXT    NOT NULL,
        path             TEXT    NOT NULL UNIQUE,
        preview_path     TEXT,
        meeting_id       TEXT REFERENCES meetings(id) ON DELETE CASCADE,
        chat_id          TEXT REFERENCES chats(id)    ON DELETE CASCADE,
        duration_seconds REAL,
        meta             TEXT,
        created_at       INTEGER NOT NULL, kept INTEGER NOT NULL DEFAULT 0,
        CHECK (meeting_id IS NULL OR chat_id IS NULL)
    );
CREATE TABLE purge_queue (
        id   INTEGER PRIMARY KEY,
        kind TEXT NOT NULL CHECK(kind IN ('file','notice')),
        ref  TEXT NOT NULL
    );
CREATE TABLE dictations (
        id          TEXT PRIMARY KEY,
        text        TEXT    NOT NULL,
        created_at  INTEGER NOT NULL,
        duration_ms INTEGER,
        model       TEXT
    );
CREATE TABLE tool_calls (
        id          INTEGER PRIMARY KEY,
        chat_id     TEXT    NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        tool        TEXT    NOT NULL,
        ok          INTEGER NOT NULL,
        duration_ms INTEGER,
        created_at  INTEGER NOT NULL
    );
CREATE TABLE chunks (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        owner_kind  TEXT    NOT NULL,
        owner_id    TEXT    NOT NULL,
        chunk_index INTEGER NOT NULL,
        chunk_text  TEXT    NOT NULL,
        chunk_type  TEXT    NOT NULL,
        start_pos   INTEGER,
        end_pos     INTEGER, page INTEGER,
        UNIQUE (owner_kind, owner_id, chunk_index)
    );
CREATE VIRTUAL TABLE chunks_fts USING fts5(chunk_text, content=chunks, content_rowid=id, prefix='2 3');
CREATE TABLE usage_log (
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
CREATE TABLE index_state (
        owner_kind   TEXT    NOT NULL CHECK(owner_kind IN ('meeting','chat','file')),
        owner_id     TEXT    NOT NULL,
        version      INTEGER NOT NULL,
        state        TEXT    NOT NULL CHECK(state IN ('pending','ready','failed')),
        error        TEXT,
        attempted_at INTEGER NOT NULL,
        PRIMARY KEY (owner_kind, owner_id)
    );
CREATE VIRTUAL TABLE vec_chunks USING vec0(
             chunk_id INTEGER PRIMARY KEY,
             owner_kind TEXT PARTITION KEY,
             owner_id TEXT,
             kept INTEGER,
             embedding float[1024]
         );
CREATE INDEX idx_edges_source ON edges(source_id, type);
CREATE INDEX idx_edges_target ON edges(target_id, type);
CREATE INDEX idx_edges_type ON edges(type);
CREATE INDEX idx_node_labels_label ON node_labels(label, node_id);
CREATE INDEX idx_property_keys_key ON property_keys(key);
CREATE INDEX idx_node_props_int_key_value ON node_props_int(key_id, value, node_id);
CREATE INDEX idx_node_props_text_key_value ON node_props_text(key_id, value, node_id);
CREATE INDEX idx_node_props_real_key_value ON node_props_real(key_id, value, node_id);
CREATE INDEX idx_node_props_bool_key_value ON node_props_bool(key_id, value, node_id);
CREATE INDEX idx_edge_props_int_key_value ON edge_props_int(key_id, value, edge_id);
CREATE INDEX idx_edge_props_text_key_value ON edge_props_text(key_id, value, edge_id);
CREATE INDEX idx_edge_props_real_key_value ON edge_props_real(key_id, value, edge_id);
CREATE INDEX idx_edge_props_bool_key_value ON edge_props_bool(key_id, value, edge_id);
CREATE INDEX idx_node_props_json_key_value ON node_props_json(key_id, node_id);
CREATE INDEX idx_edge_props_json_key_value ON edge_props_json(key_id, edge_id);
CREATE INDEX idx_meetings_created_at ON meetings(created_at DESC);
CREATE INDEX idx_meetings_calendar_event ON meetings(calendar_event_id) WHERE calendar_event_id IS NOT NULL;
CREATE INDEX idx_notes_meeting ON notes(meeting_id);
CREATE INDEX idx_todos_meeting ON todos(meeting_id);
CREATE INDEX idx_todos_open ON todos(completed, due_date);
CREATE INDEX idx_reminders_due ON reminders(status, fire_at);
CREATE INDEX idx_chats_last_message ON chats(last_message_at DESC);
CREATE INDEX idx_chats_meeting ON chats(meeting_id);
CREATE INDEX idx_chat_messages_chat_time ON chat_messages(chat_id, created_at, id);
CREATE INDEX idx_meeting_categories_category ON meeting_categories(category_id);
CREATE INDEX idx_assets_meeting ON assets(meeting_id);
CREATE INDEX idx_assets_chat ON assets(chat_id);
CREATE INDEX idx_assets_kind_created ON assets(kind, created_at);
CREATE INDEX idx_dictations_created ON dictations(created_at DESC);
CREATE INDEX idx_tool_calls_created ON tool_calls(created_at);
CREATE INDEX idx_tool_calls_chat ON tool_calls(chat_id);
CREATE INDEX idx_usage_timestamp ON usage_log(timestamp);
CREATE INDEX idx_usage_provider_model ON usage_log(provider, model);
CREATE INDEX idx_usage_session ON usage_log(session_id);
CREATE INDEX idx_assets_listing ON assets(kind, kept, created_at DESC, id DESC);
CREATE INDEX idx_assets_preview ON assets(preview_path);
CREATE TRIGGER assets_ad AFTER DELETE ON assets BEGIN
        INSERT INTO purge_queue (kind, ref) VALUES ('file', old.path);
        INSERT INTO purge_queue (kind, ref) SELECT 'file', old.preview_path WHERE old.preview_path IS NOT NULL;
    END;
CREATE TRIGGER reminders_ad AFTER DELETE ON reminders WHEN old.status = 'scheduled' BEGIN
        INSERT INTO purge_queue (kind, ref) VALUES ('notice', old.todo_id);
    END;
CREATE TRIGGER assets_recording_removed AFTER DELETE ON assets
    WHEN old.kind = 'recording' AND old.meeting_id IS NOT NULL BEGIN
        UPDATE meetings SET audio_removed_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) WHERE id = old.meeting_id;
    END;
CREATE TRIGGER chunks_ai AFTER INSERT ON chunks BEGIN
        INSERT INTO chunks_fts(rowid, chunk_text) VALUES (new.id, new.chunk_text);
    END;
CREATE TRIGGER chunks_ad AFTER DELETE ON chunks BEGIN
        INSERT INTO chunks_fts(chunks_fts, rowid, chunk_text) VALUES ('delete', old.id, old.chunk_text);
    END;
CREATE TRIGGER chunks_au AFTER UPDATE OF chunk_text ON chunks BEGIN
        INSERT INTO chunks_fts(chunks_fts, rowid, chunk_text) VALUES ('delete', old.id, old.chunk_text);
        INSERT INTO chunks_fts(rowid, chunk_text) VALUES (new.id, new.chunk_text);
    END;
CREATE TRIGGER meetings_chunks_ad AFTER DELETE ON meetings BEGIN
        DELETE FROM chunks WHERE owner_kind = 'meeting' AND owner_id = old.id;
    END;
CREATE TRIGGER chats_chunks_ad AFTER DELETE ON chats BEGIN
        DELETE FROM chunks WHERE owner_kind = 'chat' AND owner_id = old.id;
    END;
CREATE TRIGGER chunks_vec_ad AFTER DELETE ON chunks BEGIN
             DELETE FROM vec_chunks WHERE chunk_id = old.id;
         END;
CREATE TRIGGER meetings_index_state_ad AFTER DELETE ON meetings BEGIN
        DELETE FROM index_state WHERE owner_kind = 'meeting' AND owner_id = old.id;
    END;
CREATE TRIGGER chats_index_state_ad AFTER DELETE ON chats BEGIN
        DELETE FROM index_state WHERE owner_kind = 'chat' AND owner_id = old.id;
    END;
CREATE TRIGGER files_source_ad AFTER DELETE ON assets WHEN old.kind = 'file' BEGIN
        DELETE FROM chunks WHERE owner_kind = 'file' AND owner_id = old.id;
        DELETE FROM index_state WHERE owner_kind = 'file' AND owner_id = old.id;
    END;
CREATE TRIGGER assets_kept_bi BEFORE INSERT ON assets
        WHEN new.kept = 1 AND (new.meeting_id IS NOT NULL OR new.chat_id IS NOT NULL) BEGIN
        SELECT RAISE(ABORT, 'a kept file has no parent');
    END;
CREATE TRIGGER assets_kept_bu BEFORE UPDATE ON assets
        WHEN new.kept = 1 AND (new.meeting_id IS NOT NULL OR new.chat_id IS NOT NULL) BEGIN
        SELECT RAISE(ABORT, 'a kept file has no parent');
    END;
CREATE TRIGGER assets_kept_au AFTER UPDATE OF kept ON assets WHEN new.kind = 'file' BEGIN
        UPDATE vec_chunks SET kept = new.kept
            WHERE chunk_id IN (SELECT id FROM chunks WHERE owner_kind = 'file' AND owner_id = new.id);
    END;
