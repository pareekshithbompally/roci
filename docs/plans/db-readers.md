# Database: one writer, a pool of readers; a schema version that never guesses

Status: approved to build, 2026-12-10. Fixes the two gaps of the 2026-12-10 database review.

## The two gaps

1. **One connection behind one lock.** `Store` holds `Arc<Mutex<Connection>>`. Every read waits behind every write: a
   scrolled page queues behind a summary save or an indexing batch. WAL lets readers run beside the writer; the store
   never uses it.
2. **`read_schema_version` turns any error into version 0.** A failed read at open (busy, a bad value) reads as "new
   database": `create_schema` changes nothing (`IF NOT EXISTS`) and writes v22, so pending migrations are skipped for
   good.

## Spec

### 1. Readers (crates/core/src/store.rs)

- **The writer** stays as it is: one `Connection` behind a `Mutex`, the only one that writes, migrates or runs a
  transaction.
- **Readers**: an `r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>` on the same file, opened after the schema is
  current. `READERS = 4` connections. Each opens read-write with the one shared set-up (below), then
  `PRAGMA query_only=ON`: SQLite refuses any write on it (`SQLITE_READONLY`), never silently. Not `SQLITE_OPEN_READ_ONLY`:
  GraphQLite creates its tables as each connection opens, and that failed write fails a read-only open.
- **One set-up** for every connection, `fn configure(conn)`: `busy_timeout=5000`, `foreign_keys=ON`; the writer adds
  `journal_mode=WAL`. Extensions come from `register_extensions()` (auto-extension, every connection). No pragma string
  is written twice.
- **API**: names that say what they do.
  - `write_blocking(|conn| …)` / `write_now(|conn| …)`: the writer (today's `run_blocking` / `run_now`, renamed).
  - `read_blocking(|conn| …)` / `read_now(|conn| …)`: a reader from the pool, `&Connection`.
  - `run_blocking` / `run_now` go: no third name.
- **Memory store** (tests): one in-memory connection can't be shared, so reads run on the writer, held `query_only`
  while they run: a test catches a "read" that writes, as the app would.
- **Errors**: a pool error (timeout, open failure) maps to `Error::Database` with what failed; no `unwrap`.

### 2. Which calls read

A closure is a read when it only runs `SELECT`s (and `cypher` `MATCH … RETURN`) and calls nothing that writes. Anything
else stays a write: `INSERT`/`UPDATE`/`DELETE`, any transaction, `last_insert_rowid`, `cypher` `MERGE`/`CREATE`/`DELETE`,
a read that writes on the way (a lazy backfill, a `sweep`, an `INSERT OR IGNORE`). When unsure: write. A wrong "read"
fails loudly (`SQLITE_READONLY`) in tests and the app, so the cost of a mistake is a test failure, not data.

### 3. Schema version (crates/core/src/store/schema.rs)

`read_schema_version(conn) -> Result<u32>`:

- `meta` table absent: `0` (a new database). Other tables don't count: GraphQLite makes its own as every connection
  opens, before the schema exists.
- `meta` present: its `schema_version` row parsed; a missing row or a value that isn't a number is an error.
- Any SQLite error is returned, never read as 0.

`migrate_schema` propagates it; the open fails with the message, the database untouched.

### 4. Tests (minimal, per docs/testing.md)

- store: on a file store, a reader sees what the writer committed; a write on a reader fails `ReadOnly`; a Cypher
  `MATCH`, a `vec0` KNN and an FTS `MATCH` run on a reader.
- schema: a new file reads 0; an unreadable version (text) or a `meta` without one fails the open; an
  existing v22 database opens unchanged.

## Scope

- In: `crates/core/src/store.rs`, `store/schema.rs`, every `run_blocking`/`run_now` call (42 files in core, api, ai,
  cli tests), `Cargo.toml` (r2d2, r2d2_sqlite), `docs/architecture.md` (the store section).
- Out: the schema itself, migrations' content, the FFI surface, Swift. No table, column, trigger or data changes.

## Steps

1. Foundation (one hand): deps, `Store` with writer + readers, `configure`, the rename to `write_*` across every call
   site (mechanical), `read_schema_version`, their tests. Build and test green.
2. Classify reads (three agents, disjoint files): core; api; ai + cli. Each turns pure reads into `read_*`, leaves the
   rest, and lists each change with its reason.
3. Audit (one agent): every `read_*` checked against rule 2; every write still a write; no duplicated set-up.
4. Build, `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, Swift build and logic tests; commit by
   path.
