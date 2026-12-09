use super::conversations::BindingRecord;
use super::sessions::OwnerScope;
use super::{Database, StorageError};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

fn validate_binding(
    conn: &Connection,
    owner: OwnerScope,
    binding: BindingRecord,
) -> Result<(), StorageError> {
    let valid: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM conversation_bindings b JOIN sessions s ON s.id=b.session_id WHERE b.id=? AND b.session_id=? AND b.installation_id=? AND b.principal_id=? AND b.revision=? AND b.active=1 AND s.state='active')", params![binding.id.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.revision], |r|r.get(0))?;
    if !valid {
        return Err(StorageError::NotFound);
    }
    Ok(())
}

fn read_cursor(
    conn: &Connection,
    owner: OwnerScope,
    binding: BindingRecord,
) -> Result<i64, StorageError> {
    let cursor = conn.query_row("SELECT acknowledged_sequence FROM event_cursors WHERE binding_id=? AND binding_revision=? AND installation_id=? AND principal_id=? AND session_id=?",params![binding.id.as_bytes().as_slice(),binding.revision,owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.session.as_bytes().as_slice()], |r|r.get(0)).optional()?;
    Ok(cursor.unwrap_or(0))
}

impl Database {
    pub fn event_cursor(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
    ) -> Result<i64, StorageError> {
        let tx = self.connection.transaction()?;
        validate_binding(&tx, owner, binding)?;
        let cursor = read_cursor(&tx, owner, binding)?;
        tx.commit()?;
        Ok(cursor)
    }

    // Internal cumulative acknowledgement. Caller must verify actual delivery evidence.
    pub fn acknowledge_events(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        sequence: i64,
    ) -> Result<i64, StorageError> {
        if sequence <= 0 {
            return Err(StorageError::InvalidData("event sequence"));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        validate_binding(&tx, owner, binding)?;
        let current = read_cursor(&tx, owner, binding)?;
        if sequence < current {
            return Err(StorageError::Conflict);
        }
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM operation_events e JOIN operations o ON o.id=e.operation_id AND o.session_id=e.session_id WHERE e.session_id=? AND e.sequence=? AND o.binding_id=? AND o.binding_revision=? AND o.installation_id=? AND o.principal_id=?)",
            params![binding.session.as_bytes().as_slice(), sequence, binding.id.as_bytes().as_slice(), binding.revision, owner.installation.as_bytes().as_slice(), owner.principal.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(StorageError::NotFound);
        }
        if sequence == current {
            tx.commit()?;
            return Ok(current);
        }
        tx.execute("INSERT INTO event_cursors(installation_id,principal_id,session_id,binding_id,binding_revision,acknowledged_sequence,updated_at) VALUES (?,?,?,?,?,?,unixepoch()*1000) ON CONFLICT(binding_id,binding_revision) DO UPDATE SET acknowledged_sequence=excluded.acknowledged_sequence,updated_at=excluded.updated_at",params![owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,sequence])?;
        tx.commit()?;
        Ok(sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    use crate::storage::conversations::ConversationKey;

    fn bind(db: &mut Database, owner: OwnerScope, locator: &str) -> BindingRecord {
        let s = db.create_session(owner).unwrap();
        db.transition_session(owner, s.id, 0, SessionState::Active)
            .unwrap();
        db.bind_conversation(
            owner,
            s.id,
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
        let b = bind(&mut db, owner, "a");
        let op = db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        db.persist_intent_validation(owner, b.session, op.id, 0, true)
            .unwrap();
        (dir, db, owner, b)
    }
    #[test]
    fn cursor_persists_across_restart() {
        let (d, mut db, owner, b) = setup();
        assert_eq!(db.event_cursor(owner, b).unwrap(), 0);
        let events = db.replay_operation_events(owner, b.session, 0, 10).unwrap();
        let sequence = events[1].sequence;
        db.acknowledge_events(owner, b, sequence).unwrap();
        drop(db);
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        assert_eq!(db.event_cursor(owner, b).unwrap(), sequence);
    }
    #[test]
    fn acknowledgements_are_monotonic_and_idempotent() {
        let (_d, mut db, owner, b) = setup();
        let events = db.replay_operation_events(owner, b.session, 0, 10).unwrap();
        let sequence = events[1].sequence;
        assert_eq!(db.acknowledge_events(owner, b, sequence).unwrap(), sequence);
        assert_eq!(db.acknowledge_events(owner, b, sequence).unwrap(), sequence);
        assert!(matches!(
            db.acknowledge_events(owner, b, events[0].sequence),
            Err(StorageError::Conflict)
        ));
    }
    #[test]
    fn sibling_session_event_cannot_be_acknowledged() {
        let (_d, mut db, owner, a) = setup();
        let b = bind(&mut db, owner, "b");
        db.record_intent(owner, b, "r1", [1; 32]).unwrap();
        let sequence = db.replay_operation_events(owner, b.session, 0, 10).unwrap()[0].sequence;
        assert!(db.acknowledge_events(owner, a, sequence).is_err());
        assert_eq!(db.event_cursor(owner, a).unwrap(), 0);
    }
    #[test]
    fn revoked_binding_cannot_read_or_update_cursor() {
        let (_d, mut db, owner, b) = setup();
        let sequence = db.replay_operation_events(owner, b.session, 0, 10).unwrap()[0].sequence;
        db.revoke_binding(owner, b).unwrap();
        assert!(db.event_cursor(owner, b).is_err());
        assert!(db.acknowledge_events(owner, b, sequence).is_err());
    }
    #[test]
    fn wrong_owner_and_invalid_sequence_rejected() {
        let (_d, mut db, owner, b) = setup();
        let other = db.provision_owner().unwrap();
        assert!(db.event_cursor(other, b).is_err());
        assert!(db.acknowledge_events(other, b, 1).is_err());
        assert!(db.acknowledge_events(owner, b, 0).is_err());
        assert!(db.acknowledge_events(owner, b, i64::MAX).is_err());
    }
}

impl Database {
    // Binding-scoped replay for a trusted internal caller. Authentication is separate.
    pub fn replay_binding_events(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        after: i64,
        limit: u32,
    ) -> Result<Vec<super::operations::OperationEvent>, StorageError> {
        use super::operations::OperationEvent;
        use crate::identity::OperationId;
        if after < 0 || !(1..=500).contains(&limit) {
            return Err(StorageError::InvalidData("event pagination"));
        }
        let tx = self.connection.transaction()?;
        validate_binding(&tx, owner, binding)?;
        let events = {
            let mut statement = tx.prepare("SELECT e.sequence,e.operation_id,e.event_type,e.created_at FROM operation_events e JOIN operations o ON o.id=e.operation_id AND o.session_id=e.session_id WHERE e.session_id=? AND o.installation_id=? AND o.principal_id=? AND o.binding_id=? AND o.binding_revision=? AND e.sequence>? ORDER BY e.sequence LIMIT ?")?;
            let rows = statement.query_map(
                params![
                    binding.session.as_bytes().as_slice(),
                    owner.installation.as_bytes().as_slice(),
                    owner.principal.as_bytes().as_slice(),
                    binding.id.as_bytes().as_slice(),
                    binding.revision,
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
                let operation = OperationId::from_bytes(
                    raw.try_into()
                        .map_err(|_| StorageError::InvalidData("operation identifier"))?,
                )
                .ok_or(StorageError::InvalidData("operation identifier"))?;
                events.push(OperationEvent {
                    sequence,
                    operation,
                    event_type,
                    created_at,
                });
            }
            events
        };
        tx.commit()?;
        Ok(events)
    }
}

#[cfg(test)]
mod binding_replay_tests {
    use super::super::conversations::ConversationKey;
    use super::*;
    use crate::session::SessionState;
    #[test]
    fn replacement_binding_cannot_replay_or_acknowledge_old_events() {
        let directory = tempfile::tempdir().unwrap();
        let mut db = Database::open(directory.path().join("binding-replay.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        let key = |locator: &str| ConversationKey {
            provider: "synthetic-provider".into(),
            account_scope: "synthetic-account".into(),
            locator: locator.into(),
        };
        let old = db
            .bind_conversation(owner, session.id, &key("old"))
            .unwrap();
        db.record_intent(owner, old, "old-request", [1; 32])
            .unwrap();
        let events = db.replay_binding_events(owner, old, 0, 10).unwrap();
        assert_eq!(events.len(), 1);
        let old_sequence = events[0].sequence;
        db.revoke_binding(owner, old).unwrap();
        let new = db
            .bind_conversation(owner, session.id, &key("new"))
            .unwrap();
        assert!(db.replay_binding_events(owner, old, 0, 10).is_err());
        assert!(
            db.replay_binding_events(owner, new, 0, 10)
                .unwrap()
                .is_empty()
        );
        assert!(db.acknowledge_events(owner, new, old_sequence).is_err());
        let intent = db
            .record_intent(owner, new, "new-request", [2; 32])
            .unwrap();
        let events = db.replay_binding_events(owner, new, 0, 10).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].operation, intent.id);
        assert_eq!(
            db.acknowledge_events(owner, new, events[0].sequence)
                .unwrap(),
            events[0].sequence
        );
        let other = db.provision_owner().unwrap();
        assert!(db.replay_binding_events(other, new, 0, 10).is_err());
    }
}
