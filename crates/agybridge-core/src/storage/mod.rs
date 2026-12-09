pub mod conversations;
pub mod deliveries;
pub mod event_cursors;
pub mod operations;
pub mod pure_execution;
pub mod sessions;
pub mod workspaces;

use rusqlite::{Connection, TransactionBehavior};
use std::{path::Path, time::Duration};
use thiserror::Error;

const SCHEMA_VERSION: i64 = 8;
const INITIAL_SCHEMA: &str = include_str!("migrations/001_initial.sql");

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("invalid stored data: {0}")]
    InvalidData(&'static str),
    #[error("resource not found")]
    NotFound,
    #[error("revision conflict")]
    Conflict,
    #[error("invalid state transition")]
    InvalidTransition,
    #[error("database operation failed: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("unsupported database schema version: {0}")]
    UnsupportedSchema(i64),
    #[error("required database configuration unavailable: {0}")]
    Configuration(&'static str),
}

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let enabled: i64 = connection.pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
        if enabled != 1 {
            return Err(StorageError::Configuration("foreign keys"));
        }
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if !(0..=SCHEMA_VERSION).contains(&version) {
            return Err(StorageError::UnsupportedSchema(version));
        }
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let mode: String = connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(StorageError::Configuration("WAL"));
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        Self::migrate(&mut connection)?;
        Ok(Self { connection })
    }

    fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if !(0..=SCHEMA_VERSION).contains(&version) {
            return Err(StorageError::UnsupportedSchema(version));
        }
        if version < 1 {
            transaction.execute_batch(INITIAL_SCHEMA)?;
            transaction.pragma_update(None, "user_version", 1)?;
        }
        if version < 2 {
            transaction.execute_batch(include_str!("migrations/002_conversations.sql"))?;
            transaction.pragma_update(None, "user_version", 2)?;
        }
        if version < 3 {
            transaction.execute_batch(include_str!("migrations/003_binding_revocation.sql"))?;
            transaction.pragma_update(None, "user_version", 3)?;
        }
        if version < 4 {
            transaction.execute_batch(include_str!("migrations/004_workspaces.sql"))?;
            transaction.pragma_update(None, "user_version", 4)?;
        }
        if version < 5 {
            transaction.execute_batch(include_str!("migrations/005_operations.sql"))?;
            transaction.pragma_update(None, "user_version", 5)?;
        }
        if version < 6 {
            transaction.execute_batch(include_str!("migrations/006_event_cursors.sql"))?;
            transaction.pragma_update(None, "user_version", 6)?;
        }
        if version < 7 {
            transaction.execute_batch(include_str!("migrations/007_deliveries.sql"))?;
            transaction.pragma_update(None, "user_version", 7)?;
        }
        if version < 8 {
            transaction.execute_batch(include_str!("migrations/008_pure_results.sql"))?;
            transaction.pragma_update(None, "user_version", 8)?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, StorageError> {
        Ok(self
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    #[test]
    fn initializes_and_reopens_database() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sqlite");
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 8);
        db.connection
            .execute(
                "INSERT INTO installations VALUES (?, ?)",
                params![&[1u8; 16][..], 1],
            )
            .unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        let count: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM installations", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn enforces_installation_ownership() {
        let directory = tempfile::tempdir().unwrap();
        let db = Database::open(directory.path().join("state.sqlite")).unwrap();
        let a = &[1u8; 16][..];
        let b = &[2u8; 16][..];
        let principal = &[3u8; 16][..];
        let session = &[4u8; 16][..];
        for id in [a, b] {
            db.connection
                .execute("INSERT INTO installations VALUES (?, 1)", [id])
                .unwrap();
        }
        db.connection
            .execute(
                "INSERT INTO principals VALUES (?, ?, 1)",
                params![principal, a],
            )
            .unwrap();
        let sql = "INSERT INTO sessions VALUES (?, ?, ?, 'active', 0, 1, 1)";
        assert!(
            db.connection
                .execute(sql, params![session, b, principal])
                .is_err()
        );
        assert_eq!(
            db.connection
                .execute(sql, params![session, a, principal])
                .unwrap(),
            1
        );
    }

    #[test]
    fn rejects_future_schema() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("state.sqlite");
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        drop(connection);
        assert!(matches!(
            Database::open(&path),
            Err(StorageError::UnsupportedSchema(999))
        ));
    }
}
