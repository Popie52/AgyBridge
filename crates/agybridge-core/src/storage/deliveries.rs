use super::conversations::BindingRecord;
use super::sessions::OwnerScope;
use super::{Database, StorageError};
use crate::identity::{DeliveryId, OperationId};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingDelivery {
    pub id: DeliveryId,
    pub operation: OperationId,
    pub payload: Vec<u8>,
    pub revision: i64,
}

impl Database {
    // Internal storage primitive. No provider submission or acknowledgement occurs here.
    pub fn pending_deliveries(
        &self,
        owner: OwnerScope,
        binding: BindingRecord,
        limit: u32,
    ) -> Result<Vec<PendingDelivery>, StorageError> {
        if !(1..=100).contains(&limit) {
            return Err(StorageError::InvalidData("delivery page size"));
        }
        let mut statement=self.connection.prepare("SELECT d.id,d.operation_id,d.payload,d.revision FROM deliveries d JOIN conversation_bindings b ON b.id=d.binding_id JOIN sessions s ON s.id=b.session_id WHERE d.binding_id=? AND d.binding_revision=? AND d.session_id=? AND b.installation_id=? AND b.principal_id=? AND b.revision=d.binding_revision AND b.active=1 AND s.state='active' AND d.state='pending' ORDER BY d.created_at,d.id LIMIT ?")?;
        let rows = statement.query_map(
            params![
                binding.id.as_bytes().as_slice(),
                binding.revision,
                binding.session.as_bytes().as_slice(),
                owner.installation.as_bytes().as_slice(),
                owner.principal.as_bytes().as_slice(),
                limit
            ],
            |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )?;
        let mut result = Vec::new();
        for row in rows {
            let (id, operation, payload, revision) = row?;
            let id = DeliveryId::from_bytes(
                id.try_into()
                    .map_err(|_| StorageError::InvalidData("delivery identifier"))?,
            )
            .ok_or(StorageError::InvalidData("delivery identifier"))?;
            let operation = OperationId::from_bytes(
                operation
                    .try_into()
                    .map_err(|_| StorageError::InvalidData("operation identifier"))?,
            )
            .ok_or(StorageError::InvalidData("operation identifier"))?;
            result.push(PendingDelivery {
                id,
                operation,
                payload,
                revision,
            });
        }
        Ok(result)
    }

    // Atomically reserve a pending delivery for a single attempt. Transport authorization is separate.
    pub fn claim_delivery(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        id: DeliveryId,
        expected_revision: i64,
    ) -> Result<i64, StorageError> {
        let revision = expected_revision
            .checked_add(1)
            .ok_or(StorageError::InvalidData("delivery revision overflow"))?;
        let changed=self.connection.execute("UPDATE deliveries SET state='in_flight',revision=? WHERE id=? AND binding_id=? AND binding_revision=? AND session_id=? AND revision=? AND state='pending' AND EXISTS(SELECT 1 FROM conversation_bindings b JOIN sessions s ON s.id=b.session_id WHERE b.id=deliveries.binding_id AND b.revision=deliveries.binding_revision AND b.active=1 AND b.installation_id=? AND b.principal_id=? AND s.state='active')",params![revision,id.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,binding.session.as_bytes().as_slice(),expected_revision,owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()])?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        Ok(revision)
    }

    // An uncertain attempt cannot return directly to the pending queue.
    pub fn mark_delivery_uncertain(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        id: DeliveryId,
        expected_revision: i64,
    ) -> Result<i64, StorageError> {
        let revision = expected_revision
            .checked_add(1)
            .ok_or(StorageError::InvalidData("delivery revision overflow"))?;
        let changed=self.connection.execute("UPDATE deliveries SET state='uncertain',revision=? WHERE id=? AND binding_id=? AND binding_revision=? AND session_id=? AND state='in_flight' AND revision=? AND EXISTS(SELECT 1 FROM conversation_bindings b WHERE b.id=deliveries.binding_id AND b.installation_id=? AND b.principal_id=?)",params![revision,id.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,binding.session.as_bytes().as_slice(),expected_revision,owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()])?;
        if changed != 1 {
            return Err(StorageError::Conflict);
        }
        Ok(revision)
    }

    pub fn delivery_state(
        &self,
        owner: OwnerScope,
        binding: BindingRecord,
        id: DeliveryId,
    ) -> Result<Option<String>, StorageError> {
        Ok(self.connection.query_row("SELECT d.state FROM deliveries d JOIN conversation_bindings b ON b.id=d.binding_id WHERE d.id=? AND d.binding_id=? AND d.binding_revision=? AND d.session_id=? AND b.installation_id=? AND b.principal_id=?",params![id.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()],|r|r.get(0)).optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    use crate::storage::conversations::ConversationKey;
    use uuid::Uuid;

    fn setup() -> (
        tempfile::TempDir,
        Database,
        OwnerScope,
        BindingRecord,
        DeliveryId,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        let binding = db
            .bind_conversation(
                owner,
                session.id,
                &ConversationKey {
                    provider: "synthetic-provider".into(),
                    account_scope: "synthetic-account".into(),
                    locator: "synthetic-conversation".into(),
                },
            )
            .unwrap();
        let op = db
            .record_intent(owner, binding, "request-1", [1; 32])
            .unwrap();
        let id = DeliveryId::from_bytes(*Uuid::now_v7().as_bytes()).unwrap();
        // Synthetic fixture only; production publication must require verified execution evidence.
        db.connection.execute("INSERT INTO deliveries(id,session_id,operation_id,binding_id,binding_revision,payload,created_at) VALUES (?,?,?,?,?,?,1)",params![id.as_bytes().as_slice(),session.id.as_bytes().as_slice(),op.id.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,&b"synthetic-result"[..]]).unwrap();
        (dir, db, owner, binding, id)
    }
    #[test]
    fn pending_delivery_survives_reopen() {
        let (dir, db, owner, binding, id) = setup();
        drop(db);
        let db = Database::open(dir.path().join("state.sqlite")).unwrap();
        let deliveries = db.pending_deliveries(owner, binding, 10).unwrap();
        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].id, id);
        assert_eq!(deliveries[0].payload, b"synthetic-result");
    }
    #[test]
    fn only_one_claim_succeeds() {
        let (dir, mut db, owner, binding, id) = setup();
        let mut second = Database::open(dir.path().join("state.sqlite")).unwrap();
        assert_eq!(db.claim_delivery(owner, binding, id, 0).unwrap(), 1);
        assert!(second.claim_delivery(owner, binding, id, 0).is_err());
        assert!(
            db.pending_deliveries(owner, binding, 10)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn uncertain_delivery_is_not_automatically_requeued() {
        let (dir, mut db, owner, binding, id) = setup();
        db.claim_delivery(owner, binding, id, 0).unwrap();
        db.mark_delivery_uncertain(owner, binding, id, 1).unwrap();
        drop(db);
        let mut db = Database::open(dir.path().join("state.sqlite")).unwrap();
        assert_eq!(
            db.delivery_state(owner, binding, id).unwrap().as_deref(),
            Some("uncertain")
        );
        assert!(
            db.pending_deliveries(owner, binding, 10)
                .unwrap()
                .is_empty()
        );
        assert!(db.claim_delivery(owner, binding, id, 2).is_err());
    }
    #[test]
    fn revoked_binding_cannot_claim_or_list_payload() {
        let (_dir, mut db, owner, binding, id) = setup();
        db.revoke_binding(owner, binding).unwrap();
        assert!(
            db.pending_deliveries(owner, binding, 10)
                .unwrap()
                .is_empty()
        );
        assert!(db.claim_delivery(owner, binding, id, 0).is_err());
    }
    #[test]
    fn unrelated_owner_cannot_access_delivery() {
        let (_dir, mut db, _owner, binding, id) = setup();
        let other = db.provision_owner().unwrap();
        assert!(
            db.pending_deliveries(other, binding, 10)
                .unwrap()
                .is_empty()
        );
        assert!(db.claim_delivery(other, binding, id, 0).is_err());
        assert_eq!(db.delivery_state(other, binding, id).unwrap(), None);
    }
    #[test]
    fn recipient_and_payload_are_immutable() {
        let (_dir, db, _owner, _binding, id) = setup();
        assert!(
            db.connection
                .execute(
                    "UPDATE deliveries SET payload=X'01' WHERE id=?",
                    [id.as_bytes().as_slice()]
                )
                .is_err()
        );
    }
}
