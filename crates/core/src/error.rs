//! Core's one error type. Every code is stable snake_case: the api crate passes it on as `ApiError.code`.

/// Every core failure.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("constraint failed: {0}")]
    Constraint(String),
    #[error("database: {0}")]
    Database(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("network: {0}")]
    Network(String),
    #[error("checksum mismatch: {0}")]
    ChecksumMismatch(String),
    #[error("keychain: {0}")]
    Keychain(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// The user must set something up first (a model to choose, an API key to add); the message says what.
    #[error("setup required: {0}")]
    SetupRequired(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Internal(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// The stable code the apps key their messages on.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound(_) => "not_found",
            Error::Conflict(_) => "conflict",
            Error::InvalidInput(_) => "invalid_input",
            Error::Constraint(_) => "constraint",
            Error::Database(_) => "database",
            Error::Io(_) => "io",
            Error::Network(_) => "network",
            Error::ChecksumMismatch(_) => "checksum_mismatch",
            Error::Keychain(_) => "keychain",
            Error::Unavailable(_) => "unavailable",
            Error::SetupRequired(_) => "setup_required",
            Error::Cancelled => "cancelled",
            Error::Internal(_) => "internal",
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match &error {
            rusqlite::Error::QueryReturnedNoRows => Error::NotFound("Entity not found".to_string()),
            rusqlite::Error::SqliteFailure(failure, _) if failure.code == rusqlite::ErrorCode::ConstraintViolation => {
                match failure.extended_code {
                    rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE | rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY => {
                        Error::Conflict(error.to_string())
                    }
                    _ => Error::Constraint(error.to_string()),
                }
            }
            _ => Error::Database(error.to_string()),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Error::InvalidInput(error.to_string())
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Error::Network(error.to_string())
    }
}

impl From<tokio::task::JoinError> for Error {
    fn from(error: tokio::task::JoinError) -> Self {
        Error::Internal(format!("background task failed: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// Schema with UNIQUE, CHECK and FOREIGN KEY constraints, to trigger real `SqliteFailure` values.
    fn open_test_connection() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE parents (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
             CREATE TABLE children (
                 id INTEGER PRIMARY KEY,
                 parent_id INTEGER NOT NULL,
                 age INTEGER CHECK (age >= 0),
                 FOREIGN KEY (parent_id) REFERENCES parents(id)
             );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn unique_violation_maps_to_conflict() {
        let conn = open_test_connection();
        conn.execute("INSERT INTO parents (name) VALUES ('alice')", []).unwrap();
        let error = Error::from(
            conn.execute("INSERT INTO parents (name) VALUES ('alice')", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "conflict");
    }

    #[test]
    fn check_violation_maps_to_constraint() {
        let conn = open_test_connection();
        conn.execute("INSERT INTO parents (name) VALUES ('alice')", []).unwrap();
        let error = Error::from(
            conn.execute("INSERT INTO children (parent_id, age) VALUES (1, -1)", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "constraint");
    }

    #[test]
    fn foreign_key_violation_maps_to_constraint() {
        let conn = open_test_connection();
        let error = Error::from(
            conn.execute("INSERT INTO children (parent_id, age) VALUES (999, 1)", [])
                .unwrap_err(),
        );
        assert_eq!(error.code(), "constraint");
    }

    #[test]
    fn query_returned_no_rows_maps_to_not_found() {
        let conn = open_test_connection();
        let error = Error::from(
            conn.query_row("SELECT id FROM parents WHERE id = 1", [], |row| row.get::<_, i64>(0))
                .unwrap_err(),
        );
        assert_eq!(error.code(), "not_found");
        assert_eq!(error.to_string(), "not found: Entity not found");
    }
}
