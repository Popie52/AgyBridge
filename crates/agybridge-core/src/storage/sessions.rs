use super::{Database, StorageError};
use crate::identity::{InstallationId, PrincipalId, SessionId};
use crate::session::SessionState;
use rusqlite::{OptionalExtension, params};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerScope {
    pub installation: InstallationId,
    pub principal: PrincipalId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: SessionId,
    pub owner: OwnerScope,
    pub state: SessionState,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

fn now() -> Result<i64, StorageError> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StorageError::InvalidData("system clock"))?;
    i64::try_from(duration.as_millis()).map_err(|_| StorageError::InvalidData("timestamp overflow"))
}

fn encode_state(state: SessionState) -> &'static str {
    match state {
        SessionState::Created => "created",
        SessionState::Active => "active",
        SessionState::Suspended => "suspended",
        SessionState::Archived => "archived",
        SessionState::Deleted => "deleted",
    }
}

fn decode_state(state: &str) -> Result<SessionState, StorageError> {
    match state {
        "created" => Ok(SessionState::Created),
        "active" => Ok(SessionState::Active),
        "suspended" => Ok(SessionState::Suspended),
        "archived" => Ok(SessionState::Archived),
        "deleted" => Ok(SessionState::Deleted),
        _ => Err(StorageError::InvalidData("session state")),
    }
}

impl Database {
    // Internal provisioning primitive. Not an authentication or enrollment endpoint.
    pub fn provision_owner(&mut self) -> Result<OwnerScope, StorageError> {
        let installation = InstallationId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("installation identifier"))?;
        let principal = PrincipalId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("principal identifier"))?;
        let timestamp = now()?;
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT INTO installations VALUES (?,?)",
            params![installation.as_bytes().as_slice(), timestamp],
        )?;
        tx.execute(
            "INSERT INTO principals VALUES (?,?,?)",
            params![
                principal.as_bytes().as_slice(),
                installation.as_bytes().as_slice(),
                timestamp
            ],
        )?;
        tx.commit()?;
        Ok(OwnerScope {
            installation,
            principal,
        })
    }

    pub fn create_session(&self, owner: OwnerScope) -> Result<SessionRecord, StorageError> {
        let id = SessionId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("session identifier"))?;
        let timestamp = now()?;
        self.connection.execute("INSERT INTO sessions(id,installation_id,principal_id,state,revision,created_at,updated_at) VALUES (?,?,?,'created',0,?,?)", params![id.as_bytes().as_slice(), owner.installation.as_bytes().as_slice(), owner.principal.as_bytes().as_slice(), timestamp, timestamp])?;
        Ok(SessionRecord {
            id,
            owner,
            state: SessionState::Created,
            revision: 0,
            created_at: timestamp,
            updated_at: timestamp,
        })
    }

    pub fn get_session(
        &self,
        owner: OwnerScope,
        id: SessionId,
    ) -> Result<Option<SessionRecord>, StorageError> {
        let row = self.connection.query_row("SELECT state,revision,created_at,updated_at FROM sessions WHERE id=? AND installation_id=? AND principal_id=?", params![id.as_bytes().as_slice(), owner.installation.as_bytes().as_slice(), owner.principal.as_bytes().as_slice()], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?))).optional()?;
        row.map(|(state, revision, created_at, updated_at)| {
            Ok(SessionRecord {
                id,
                owner,
                state: decode_state(&state)?,
                revision,
                created_at,
                updated_at,
            })
        })
        .transpose()
    }

    pub fn transition_session(
        &mut self,
        owner: OwnerScope,
        id: SessionId,
        expected_revision: i64,
        next: SessionState,
    ) -> Result<SessionRecord, StorageError> {
        let current = self.get_session(owner, id)?.ok_or(StorageError::NotFound)?;
        if current.revision != expected_revision {
            return Err(StorageError::Conflict);
        }
        current
            .state
            .transition(next)
            .map_err(|_| StorageError::InvalidTransition)?;
        let revision = expected_revision
            .checked_add(1)
            .ok_or(StorageError::InvalidData("revision overflow"))?;
        let timestamp = now()?.max(current.updated_at);
        let changed = self.connection.execute("UPDATE sessions SET state=?,revision=?,updated_at=? WHERE id=? AND installation_id=? AND principal_id=? AND revision=? AND state=?", params![encode_state(next), revision, timestamp, id.as_bytes().as_slice(), owner.installation.as_bytes().as_slice(), owner.principal.as_bytes().as_slice(), expected_revision, encode_state(current.state)])?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        Ok(SessionRecord {
            state: next,
            revision,
            updated_at: timestamp,
            ..current
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistent_session_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let mut db = Database::open(&path).unwrap();
        let owner = db.provision_owner().unwrap();
        let session = db.create_session(owner).unwrap();
        let active = db
            .transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.get_session(owner, session.id).unwrap(), Some(active));
    }

    #[test]
    fn independent_owners_cannot_query_each_others_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let a = db.provision_owner().unwrap();
        let b = db.provision_owner().unwrap();
        let session = db.create_session(a).unwrap();
        assert_eq!(db.get_session(b, session.id).unwrap(), None);
        assert!(matches!(
            db.transition_session(b, session.id, 0, SessionState::Active),
            Err(StorageError::NotFound)
        ));
    }

    #[test]
    fn fresh_sessions_have_independent_identity_and_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let a = db.create_session(owner).unwrap();
        let b = db.create_session(owner).unwrap();
        assert_ne!(a.id, b.id);
        db.transition_session(owner, a.id, 0, SessionState::Active)
            .unwrap();
        assert_eq!(db.get_session(owner, b.id).unwrap(), Some(b));
        assert_eq!(Uuid::from_bytes(*a.id.as_bytes()).get_version_num(), 7);
    }

    #[test]
    fn stale_revision_and_invalid_transition_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let session = db.create_session(owner).unwrap();
        assert!(matches!(
            db.transition_session(owner, session.id, 0, SessionState::Archived),
            Err(StorageError::InvalidTransition)
        ));
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        assert!(matches!(
            db.transition_session(owner, session.id, 0, SessionState::Suspended),
            Err(StorageError::Conflict)
        ));
    }

    #[test]
    fn separate_connections_reject_stale_update() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let mut a = Database::open(&path).unwrap();
        let mut b = Database::open(&path).unwrap();
        let owner = a.provision_owner().unwrap();
        let session = a.create_session(owner).unwrap();
        assert_eq!(
            b.get_session(owner, session.id).unwrap().unwrap().revision,
            0
        );
        a.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        assert!(matches!(
            b.transition_session(owner, session.id, 0, SessionState::Active),
            Err(StorageError::Conflict)
        ));
    }
}
