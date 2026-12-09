use super::sessions::OwnerScope;
use super::{Database, StorageError};
use crate::identity::{ConversationBindingId, SessionId};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationKey {
    pub provider: String,
    pub account_scope: String,
    pub locator: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingRecord {
    pub id: ConversationBindingId,
    pub session: SessionId,
    pub revision: i64,
}

impl ConversationKey {
    fn validate(&self) -> Result<(), StorageError> {
        if self.provider.is_empty()
            || self.provider.len() > 64
            || !self
                .provider
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || self.account_scope.trim().is_empty()
            || self.account_scope.len() > 512
            || self.locator.trim().is_empty()
            || self.locator.len() > 2048
            || self.account_scope.chars().any(char::is_control)
            || self.locator.chars().any(char::is_control)
        {
            return Err(StorageError::InvalidData("conversation key"));
        }
        Ok(())
    }
}

impl Database {
    // Internal persistence primitive. The caller must verify provider identity and authorization.
    pub fn bind_conversation(
        &mut self,
        owner: OwnerScope,
        session: SessionId,
        key: &ConversationKey,
    ) -> Result<BindingRecord, StorageError> {
        key.validate()?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state: Option<String> = tx
            .query_row(
                "SELECT state FROM sessions WHERE id=? AND installation_id=? AND principal_id=?",
                params![
                    session.as_bytes().as_slice(),
                    owner.installation.as_bytes().as_slice(),
                    owner.principal.as_bytes().as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?;
        match state.as_deref() {
            None => return Err(StorageError::NotFound),
            Some("active") => {}
            _ => return Err(StorageError::InvalidTransition),
        }
        let existing = tx.query_row("SELECT id,session_id,principal_id,revision FROM conversation_bindings WHERE installation_id=? AND provider=? AND account_scope=? AND conversation_locator=? AND active=1",params![owner.installation.as_bytes().as_slice(),key.provider,key.account_scope,key.locator],|r| Ok((r.get::<_,Vec<u8>>(0)?,r.get::<_,Vec<u8>>(1)?,r.get::<_,Vec<u8>>(2)?,r.get::<_,i64>(3)?))).optional()?;
        if let Some((id, bound_session, principal, revision)) = existing {
            if bound_session.as_slice() != session.as_bytes()
                || principal.as_slice() != owner.principal.as_bytes()
            {
                return Err(StorageError::Conflict);
            }
            let bytes: [u8; 16] = id
                .try_into()
                .map_err(|_| StorageError::InvalidData("binding identifier"))?;
            let id = ConversationBindingId::from_bytes(bytes)
                .ok_or(StorageError::InvalidData("binding identifier"))?;
            tx.commit()?;
            return Ok(BindingRecord {
                id,
                session,
                revision,
            });
        }
        let occupied: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM conversation_bindings WHERE session_id=? AND active=1)",
            [session.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if occupied {
            return Err(StorageError::Conflict);
        }
        let id = ConversationBindingId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("binding identifier"))?;
        tx.execute("INSERT INTO conversation_bindings(id,installation_id,principal_id,session_id,provider,account_scope,conversation_locator,created_at) VALUES (?,?,?,?,?,?,?,unixepoch()*1000)",params![id.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),session.as_bytes().as_slice(),key.provider,key.account_scope,key.locator])?;
        tx.commit()?;
        Ok(BindingRecord {
            id,
            session,
            revision: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    fn key(locator: &str) -> ConversationKey {
        ConversationKey {
            provider: "test-provider".into(),
            account_scope: "synthetic-account".into(),
            locator: locator.into(),
        }
    }
    fn active(db: &mut Database, owner: OwnerScope) -> SessionId {
        let s = db.create_session(owner).unwrap();
        db.transition_session(owner, s.id, 0, SessionState::Active)
            .unwrap();
        s.id
    }
    #[test]
    fn repeated_binding_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let s = active(&mut db, owner);
        let a = db.bind_conversation(owner, s, &key("a")).unwrap();
        assert_eq!(db.bind_conversation(owner, s, &key("a")).unwrap(), a);
    }
    #[test]
    fn independent_conversations_and_conflicts() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let a = active(&mut db, owner);
        let b = active(&mut db, owner);
        let first = db.bind_conversation(owner, a, &key("a")).unwrap();
        assert!(matches!(
            db.bind_conversation(owner, b, &key("a")),
            Err(StorageError::Conflict)
        ));
        let second = db.bind_conversation(owner, b, &key("b")).unwrap();
        assert_ne!(first.id, second.id);
        assert!(matches!(
            db.bind_conversation(owner, a, &key("c")),
            Err(StorageError::Conflict)
        ));
    }
    #[test]
    fn rejects_wrong_owner_and_inactive_session() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let a = db.provision_owner().unwrap();
        let b = db.provision_owner().unwrap();
        let s = db.create_session(a).unwrap();
        assert!(matches!(
            db.bind_conversation(b, s.id, &key("a")),
            Err(StorageError::NotFound)
        ));
        assert!(matches!(
            db.bind_conversation(a, s.id, &key("a")),
            Err(StorageError::InvalidTransition)
        ));
    }
    #[test]
    fn binding_survives_reopen() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("state.sqlite");
        let mut db = Database::open(&path).unwrap();
        let owner = db.provision_owner().unwrap();
        let s = active(&mut db, owner);
        let binding = db.bind_conversation(owner, s, &key("a")).unwrap();
        drop(db);
        let mut db = Database::open(&path).unwrap();
        assert_eq!(db.bind_conversation(owner, s, &key("a")).unwrap(), binding);
    }
    #[test]
    fn upgrades_version_one_without_losing_sessions() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("state.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(super::super::INITIAL_SCHEMA).unwrap();
        conn.execute("INSERT INTO installations VALUES (?,1)", [&[1u8; 16][..]])
            .unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        drop(conn);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 3);
        let count: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM installations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}

impl Database {
    // Storage check only: trusted caller must independently verify connection identity.
    pub fn binding_is_active(
        &self,
        owner: OwnerScope,
        binding: BindingRecord,
    ) -> Result<bool, StorageError> {
        Ok(self.connection.query_row("SELECT EXISTS(SELECT 1 FROM conversation_bindings b JOIN sessions s ON s.id=b.session_id AND s.installation_id=b.installation_id AND s.principal_id=b.principal_id WHERE b.id=? AND b.session_id=? AND b.installation_id=? AND b.principal_id=? AND b.revision=? AND b.active=1 AND s.state='active')", params![binding.id.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.revision], |r|r.get(0))?)
    }

    // Internal revocation primitive; not a public authorization endpoint.
    pub fn revoke_binding(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
    ) -> Result<(), StorageError> {
        let revision = binding
            .revision
            .checked_add(1)
            .ok_or(StorageError::InvalidData("binding revision overflow"))?;
        let changed=self.connection.execute("UPDATE conversation_bindings SET active=0,revision=? WHERE id=? AND session_id=? AND installation_id=? AND principal_id=? AND revision=? AND active=1",params![revision,binding.id.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.revision])?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        Ok(())
    }
}

#[cfg(test)]
mod revocation_tests {
    use super::*;
    use crate::session::SessionState;

    fn setup() -> (
        tempfile::TempDir,
        Database,
        OwnerScope,
        BindingRecord,
        ConversationKey,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        let key = ConversationKey {
            provider: "test-provider".into(),
            account_scope: "test-account".into(),
            locator: "conversation-a".into(),
        };
        let binding = db.bind_conversation(owner, session.id, &key).unwrap();
        (dir, db, owner, binding, key)
    }

    #[test]
    fn revoked_binding_cannot_be_reused() {
        let (_dir, mut db, owner, binding, key) = setup();
        assert!(db.binding_is_active(owner, binding).unwrap());
        db.revoke_binding(owner, binding).unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
        assert!(matches!(
            db.revoke_binding(owner, binding),
            Err(StorageError::Conflict)
        ));
        let next = db.bind_conversation(owner, binding.session, &key).unwrap();
        assert_ne!(next.id, binding.id);
        assert!(db.binding_is_active(owner, next).unwrap());
        assert!(!db.binding_is_active(owner, binding).unwrap());
    }

    #[test]
    fn wrong_owner_cannot_revoke_binding() {
        let (_dir, mut db, owner, binding, _key) = setup();
        let other = db.provision_owner().unwrap();
        assert!(!db.binding_is_active(other, binding).unwrap());
        assert!(db.revoke_binding(other, binding).is_err());
        assert!(db.binding_is_active(owner, binding).unwrap());
    }

    #[test]
    fn archived_session_revokes_old_binding_permanently() {
        let (_dir, mut db, owner, binding, _key) = setup();
        db.transition_session(owner, binding.session, 1, SessionState::Archived)
            .unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
        db.transition_session(owner, binding.session, 2, SessionState::Active)
            .unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
    }

    #[test]
    fn deleted_session_revokes_binding() {
        let (_dir, mut db, owner, binding, _key) = setup();
        db.transition_session(owner, binding.session, 1, SessionState::Deleted)
            .unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
        let active: i64 = db
            .connection
            .query_row(
                "SELECT active FROM conversation_bindings WHERE id=?",
                [binding.id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active, 0);
    }

    #[test]
    fn suspended_session_rejects_active_binding_check() {
        let (_dir, mut db, owner, binding, _key) = setup();
        db.transition_session(owner, binding.session, 1, SessionState::Suspended)
            .unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
    }

    #[test]
    fn revocation_survives_database_reopening() {
        let (dir, mut db, owner, binding, _key) = setup();
        db.revoke_binding(owner, binding).unwrap();
        drop(db);
        let db = Database::open(dir.path().join("state.sqlite")).unwrap();
        assert!(!db.binding_is_active(owner, binding).unwrap());
    }
}
