use super::conversations::BindingRecord;
use super::sessions::OwnerScope;
use super::{Database, StorageError};
use crate::identity::{OperationId, SessionId};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedIntent {
    pub id: OperationId,
    pub session: SessionId,
    pub workspace_revision: Option<i64>,
}

impl Database {
    // Internal ledger only. Recording an intent never authorizes execution.
    pub fn record_intent(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        request_id: &str,
        fingerprint: [u8; 32],
    ) -> Result<RecordedIntent, StorageError> {
        if request_id.trim().is_empty()
            || request_id.len() > 128
            || request_id.chars().any(char::is_control)
        {
            return Err(StorageError::InvalidData("request identifier"));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM conversation_bindings b JOIN sessions s ON s.id=b.session_id WHERE b.id=? AND b.session_id=? AND b.installation_id=? AND b.principal_id=? AND b.revision=? AND b.active=1 AND s.state='active')",params![binding.id.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.revision],|r|r.get(0))?;
        if !valid {
            return Err(StorageError::NotFound);
        }
        let current: Option<i64> = tx.query_row(
            "SELECT MAX(revision) FROM workspace_bindings WHERE session_id=?",
            [binding.session.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let existing=tx.query_row("SELECT id,fingerprint,binding_id,binding_revision,workspace_revision FROM operations WHERE session_id=? AND request_id=?",params![binding.session.as_bytes().as_slice(),request_id],|r|Ok((r.get::<_,Vec<u8>>(0)?,r.get::<_,Vec<u8>>(1)?,r.get::<_,Vec<u8>>(2)?,r.get::<_,i64>(3)?,r.get::<_,Option<i64>>(4)?))).optional()?;
        if let Some((raw, digest, bid, rev, workspace_revision)) = existing {
            if digest.as_slice() != fingerprint
                || bid.as_slice() != binding.id.as_bytes()
                || rev != binding.revision
                || workspace_revision != current
            {
                return Err(StorageError::Conflict);
            }
            let bytes: [u8; 16] = raw
                .try_into()
                .map_err(|_| StorageError::InvalidData("operation identifier"))?;
            let id = OperationId::from_bytes(bytes)
                .ok_or(StorageError::InvalidData("operation identifier"))?;
            tx.commit()?;
            return Ok(RecordedIntent {
                id,
                session: binding.session,
                workspace_revision,
            });
        }
        let id = OperationId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("operation identifier"))?;
        tx.execute("INSERT INTO operations(id,installation_id,principal_id,session_id,binding_id,binding_revision,workspace_revision,request_id,fingerprint,created_at) VALUES (?,?,?,?,?,?,?,?,?,unixepoch()*1000)",params![id.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,current,request_id,fingerprint.as_slice()])?;
        tx.execute("INSERT INTO operation_events(session_id,operation_id,event_type,created_at) VALUES (?,?,'operation.received',unixepoch()*1000)",params![binding.session.as_bytes().as_slice(),id.as_bytes().as_slice()])?;
        tx.commit()?;
        Ok(RecordedIntent {
            id,
            session: binding.session,
            workspace_revision: current,
        })
    }

    pub fn get_intent(
        &self,
        owner: OwnerScope,
        session: SessionId,
        id: OperationId,
    ) -> Result<Option<RecordedIntent>, StorageError> {
        let row=self.connection.query_row("SELECT workspace_revision FROM operations WHERE id=? AND session_id=? AND installation_id=? AND principal_id=?",params![id.as_bytes().as_slice(),session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()],|r|r.get::<_,Option<i64>>(0)).optional()?;
        Ok(row.map(|workspace_revision| RecordedIntent {
            id,
            session,
            workspace_revision,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    use crate::storage::conversations::ConversationKey;
    fn bind(db: &mut Database, owner: OwnerScope, locator: &str) -> BindingRecord {
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        db.bind_conversation(
            owner,
            session.id,
            &ConversationKey {
                provider: "test-provider".into(),
                account_scope: "test-account".into(),
                locator: locator.into(),
            },
        )
        .unwrap()
    }
    fn setup() -> (tempfile::TempDir, Database, OwnerScope, BindingRecord) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let binding = bind(&mut db, owner, "conversation-a");
        (dir, db, owner, binding)
    }
    #[test]
    fn duplicate_intent_returns_same_operation() {
        let (_d, mut db, owner, b) = setup();
        let a = db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        assert_eq!(db.record_intent(owner, b, "r1", [1; 32]).unwrap(), a);
        let count: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM operation_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
    #[test]
    fn changed_fingerprint_rejected() {
        let (_d, mut db, owner, b) = setup();
        db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        assert!(matches!(
            db.record_intent(owner, b, "r1", [2; 32]),
            Err(StorageError::Conflict)
        ));
    }
    #[test]
    fn independent_sessions_can_reuse_request_id() {
        let (_d, mut db, owner, a) = setup();
        let b = bind(&mut db, owner, "conversation-b");
        let x = db.record_intent(owner, a, "r1", [1; 32]).unwrap();
        let y = db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        assert_ne!(x.id, y.id);
        assert_eq!(db.get_intent(owner, b.session, x.id).unwrap(), None);
    }
    #[test]
    fn operation_retains_workspace_revision() {
        let (_d, mut db, owner, b) = setup();
        let w = db.register_workspace(owner, "synthetic-a").unwrap();
        db.select_workspace(owner, b.session, 0, Some(w)).unwrap();
        let a = db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        db.select_workspace(owner, b.session, 1, None).unwrap();
        assert_eq!(
            db.get_intent(owner, b.session, a.id)
                .unwrap()
                .unwrap()
                .workspace_revision,
            Some(1)
        );
        assert!(matches!(
            db.record_intent(owner, b, "r1", [1; 32]),
            Err(StorageError::Conflict)
        ));
    }
    #[test]
    fn revoked_binding_cannot_record_intent() {
        let (_d, mut db, owner, b) = setup();
        db.revoke_binding(owner, b).unwrap();
        assert!(db.record_intent(owner, b, "r1", [1; 32]).is_err());
    }
    #[test]
    fn intent_and_event_survive_reopening() {
        let (d, mut db, owner, b) = setup();
        let a = db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        drop(db);
        let db = Database::open(d.path().join("state.sqlite")).unwrap();
        assert_eq!(db.get_intent(owner, b.session, a.id).unwrap(), Some(a));
        let count: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM operation_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
    #[test]
    fn event_failure_rolls_back_intent() {
        let (_d, mut db, owner, b) = setup();
        db.connection.execute_batch("CREATE TEMP TRIGGER reject_event BEFORE INSERT ON operation_events BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").unwrap();
        assert!(db.record_intent(owner, b, "r1", [1; 32]).is_err());
        let count: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
}
