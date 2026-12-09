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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntentStatus {
    pub intent: RecordedIntent,
    pub state: crate::lifecycle::OperationState,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationEvent {
    pub sequence: i64,
    pub operation: OperationId,
    pub event_type: String,
    pub created_at: i64,
}

fn decode_operation_state(state: &str) -> Result<crate::lifecycle::OperationState, StorageError> {
    use crate::lifecycle::OperationState::*;
    Ok(match state {
        "received" => Received,
        "validated" => Validated,
        "authorized" => Authorized,
        "awaiting_approval" => AwaitingApproval,
        "accepted" => Accepted,
        "queued" => Queued,
        "preparing" => Preparing,
        "running" => Running,
        "verifying" => Verifying,
        "cancellation_requested" => CancellationRequested,
        "reconciliation_required" => ReconciliationRequired,
        "succeeded" => Succeeded,
        "failed" => Failed,
        "cancelled" => Cancelled,
        "timed_out" => TimedOut,
        "interrupted" => Interrupted,
        _ => return Err(StorageError::InvalidData("operation state")),
    })
}

impl Database {
    pub fn intent_status(
        &self,
        owner: OwnerScope,
        session: SessionId,
        id: OperationId,
    ) -> Result<Option<IntentStatus>, StorageError> {
        let row = self.connection.query_row("SELECT workspace_revision,state,revision FROM operations WHERE id=? AND session_id=? AND installation_id=? AND principal_id=?", params![id.as_bytes().as_slice(),session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()], |r| Ok((r.get::<_,Option<i64>>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).optional()?;
        row.map(|(workspace_revision, state, revision)| {
            Ok(IntentStatus {
                intent: RecordedIntent {
                    id,
                    session,
                    workspace_revision,
                },
                state: decode_operation_state(&state)?,
                revision,
            })
        })
        .transpose()
    }

    // Internal validation-state persistence only. This cannot authorize or accept work.
    pub fn persist_intent_validation(
        &mut self,
        owner: OwnerScope,
        session: SessionId,
        id: OperationId,
        expected_revision: i64,
        valid: bool,
    ) -> Result<IntentStatus, StorageError> {
        use crate::lifecycle::OperationState::*;
        let current = self
            .intent_status(owner, session, id)?
            .ok_or(StorageError::NotFound)?;
        if current.revision != expected_revision {
            return Err(StorageError::Conflict);
        }
        if current.state != Received {
            return Err(StorageError::InvalidTransition);
        }
        let next = if valid { Validated } else { Failed };
        current
            .state
            .transition(next)
            .map_err(|_| StorageError::InvalidTransition)?;
        let revision = expected_revision
            .checked_add(1)
            .ok_or(StorageError::InvalidData("operation revision overflow"))?;
        let (state, event) = if valid {
            ("validated", "operation.validated")
        } else {
            ("failed", "operation.validation_failed")
        };
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed=tx.execute("UPDATE operations SET state=?,revision=? WHERE id=? AND session_id=? AND installation_id=? AND principal_id=? AND revision=? AND state='received'",params![state,revision,id.as_bytes().as_slice(),session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),expected_revision])?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        tx.execute("INSERT INTO operation_events(session_id,operation_id,event_type,created_at) VALUES (?,?,?,unixepoch()*1000)",params![session.as_bytes().as_slice(),id.as_bytes().as_slice(),event])?;
        tx.commit()?;
        Ok(IntentStatus {
            state: next,
            revision,
            ..current
        })
    }

    // Internal replay primitive. Transport must authenticate and authorize the subscriber.
    pub fn replay_operation_events(
        &self,
        owner: OwnerScope,
        session: SessionId,
        after: i64,
        limit: u32,
    ) -> Result<Vec<OperationEvent>, StorageError> {
        if after < 0 || !(1..=500).contains(&limit) {
            return Err(StorageError::InvalidData("event pagination"));
        }
        let mut stmt=self.connection.prepare("SELECT e.sequence,e.operation_id,e.event_type,e.created_at FROM operation_events e JOIN operations o ON o.id=e.operation_id AND o.session_id=e.session_id WHERE e.session_id=? AND o.installation_id=? AND o.principal_id=? AND e.sequence>? ORDER BY e.sequence LIMIT ?")?;
        let rows = stmt.query_map(
            params![
                session.as_bytes().as_slice(),
                owner.installation.as_bytes().as_slice(),
                owner.principal.as_bytes().as_slice(),
                after,
                limit
            ],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )?;
        let mut events = Vec::new();
        for row in rows {
            let (sequence, raw, event_type, created_at) = row?;
            let bytes: [u8; 16] = raw
                .try_into()
                .map_err(|_| StorageError::InvalidData("operation identifier"))?;
            let operation = OperationId::from_bytes(bytes)
                .ok_or(StorageError::InvalidData("operation identifier"))?;
            events.push(OperationEvent {
                sequence,
                operation,
                event_type,
                created_at,
            });
        }
        Ok(events)
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;
    use crate::lifecycle::OperationState;
    use crate::session::SessionState;
    use crate::storage::conversations::ConversationKey;

    fn setup() -> (tempfile::TempDir, Database, OwnerScope, RecordedIntent) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let s = db.create_session(owner).unwrap();
        db.transition_session(owner, s.id, 0, SessionState::Active)
            .unwrap();
        let b = db
            .bind_conversation(
                owner,
                s.id,
                &ConversationKey {
                    provider: "test-provider".into(),
                    account_scope: "test-account".into(),
                    locator: "test-conversation".into(),
                },
            )
            .unwrap();
        let intent = db.record_intent(owner, b, "request-1", [1; 32]).unwrap();
        (dir, db, owner, intent)
    }
    #[test]
    fn validation_state_and_events_survive_reopen() {
        let (d, mut db, owner, a) = setup();
        let state = db
            .persist_intent_validation(owner, a.session, a.id, 0, true)
            .unwrap();
        assert_eq!(state.state, OperationState::Validated);
        drop(db);
        let db = Database::open(d.path().join("state.sqlite")).unwrap();
        assert_eq!(
            db.intent_status(owner, a.session, a.id).unwrap(),
            Some(state)
        );
        assert_eq!(
            db.replay_operation_events(owner, a.session, 0, 10)
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn stale_and_repeated_transitions_rejected() {
        let (_d, mut db, owner, a) = setup();
        db.persist_intent_validation(owner, a.session, a.id, 0, true)
            .unwrap();
        assert!(matches!(
            db.persist_intent_validation(owner, a.session, a.id, 0, true),
            Err(StorageError::Conflict)
        ));
        assert!(matches!(
            db.persist_intent_validation(owner, a.session, a.id, 1, true),
            Err(StorageError::InvalidTransition)
        ));
    }
    #[test]
    fn failed_validation_is_terminal() {
        let (_d, mut db, owner, a) = setup();
        let state = db
            .persist_intent_validation(owner, a.session, a.id, 0, false)
            .unwrap();
        assert_eq!(state.state, OperationState::Failed);
        assert!(
            db.persist_intent_validation(owner, a.session, a.id, 1, true)
                .is_err()
        );
    }
    #[test]
    fn event_failure_rolls_back_transition() {
        let (_d, mut db, owner, a) = setup();
        db.connection.execute_batch("CREATE TEMP TRIGGER reject_transition_event BEFORE INSERT ON operation_events BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").unwrap();
        assert!(
            db.persist_intent_validation(owner, a.session, a.id, 0, true)
                .is_err()
        );
        let status = db.intent_status(owner, a.session, a.id).unwrap().unwrap();
        assert_eq!(status.state, OperationState::Received);
        assert_eq!(status.revision, 0);
    }
    #[test]
    fn event_replay_is_scoped_and_paginated() {
        let (_d, mut db, owner, a) = setup();
        db.persist_intent_validation(owner, a.session, a.id, 0, true)
            .unwrap();
        let other = db.provision_owner().unwrap();
        assert!(
            db.replay_operation_events(other, a.session, 0, 10)
                .unwrap()
                .is_empty()
        );
        let sibling = db.create_session(owner).unwrap();
        assert!(
            db.replay_operation_events(owner, sibling.id, 0, 10)
                .unwrap()
                .is_empty()
        );
        let first = db.replay_operation_events(owner, a.session, 0, 1).unwrap();
        let second = db
            .replay_operation_events(owner, a.session, first[0].sequence, 1)
            .unwrap();
        assert_eq!(first[0].event_type, "operation.received");
        assert_eq!(second[0].event_type, "operation.validated");
        assert!(second[0].sequence > first[0].sequence);
        assert!(
            db.replay_operation_events(owner, a.session, 0, 501)
                .is_err()
        );
    }
}
