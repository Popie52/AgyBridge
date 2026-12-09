use super::{Database, StorageError, conversations::BindingRecord, sessions::OwnerScope};
use crate::{
    identity::OperationId,
    protocol::{MAX_REQUEST_BYTES, ToolRequest},
    tools::ValidatedTool,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PureExecutionResult {
    pub operation: OperationId,
    pub payload: Vec<u8>,
    pub replayed: bool,
}

impl Database {
    // Local development only. The caller is trusted internal code, not a remote principal.
    // This transaction permits only bounded, side-effect-free registered computation.
    pub fn execute_pure_request(
        &mut self,
        owner: OwnerScope,
        binding: BindingRecord,
        bytes: &[u8],
    ) -> Result<PureExecutionResult, StorageError> {
        let request =
            ToolRequest::parse(bytes).map_err(|_| StorageError::InvalidData("request"))?;
        let tool = ValidatedTool::validate(&request)
            .map_err(|_| StorageError::InvalidData("pure tool"))?;
        let fingerprint = request
            .fingerprint()
            .map_err(|_| StorageError::InvalidData("request fingerprint"))?;
        let request_payload = serde_json::to_vec(&request)
            .map_err(|_| StorageError::InvalidData("request payload"))?;
        if request_payload.len() > MAX_REQUEST_BYTES {
            return Err(StorageError::InvalidData("request payload size"));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM conversation_bindings b JOIN sessions s ON s.id=b.session_id WHERE b.id=? AND b.session_id=? AND b.installation_id=? AND b.principal_id=? AND b.revision=? AND b.active=1 AND s.state='active')",params![binding.id.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.revision],|r|r.get(0))?;
        if !active {
            return Err(StorageError::NotFound);
        }
        let workspace: Option<i64> = tx.query_row(
            "SELECT MAX(revision) FROM workspace_bindings WHERE session_id=?",
            [binding.session.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        let existing=tx.query_row("SELECT o.id,o.fingerprint,o.binding_id,o.binding_revision,o.workspace_revision,o.state,p.result_payload,p.result_fingerprint FROM operations o LEFT JOIN pure_results p ON p.operation_id=o.id WHERE o.session_id=? AND o.request_id=?",params![binding.session.as_bytes().as_slice(),request.request_id],|r|Ok((r.get::<_,Vec<u8>>(0)?,r.get::<_,Vec<u8>>(1)?,r.get::<_,Vec<u8>>(2)?,r.get::<_,i64>(3)?,r.get::<_,Option<i64>>(4)?,r.get::<_,String>(5)?,r.get::<_,Option<Vec<u8>>>(6)?,r.get::<_,Option<Vec<u8>>>(7)?))).optional()?;
        if let Some((id, digest, bid, revision, old_workspace, state, payload, result_digest)) =
            existing
        {
            if digest.as_slice() != fingerprint
                || bid.as_slice() != binding.id.as_bytes()
                || revision != binding.revision
                || old_workspace != workspace
                || state != "succeeded"
            {
                return Err(StorageError::Conflict);
            }
            let payload = payload.ok_or(StorageError::InvalidData("missing result"))?;
            let stored_digest =
                result_digest.ok_or(StorageError::InvalidData("missing result fingerprint"))?;
            let computed: [u8; 32] = Sha256::digest(&payload).into();
            if stored_digest.as_slice() != computed {
                return Err(StorageError::InvalidData("result fingerprint mismatch"));
            }
            let operation = OperationId::from_bytes(
                id.try_into()
                    .map_err(|_| StorageError::InvalidData("operation identifier"))?,
            )
            .ok_or(StorageError::InvalidData("operation identifier"))?;
            tx.commit()?;
            return Ok(PureExecutionResult {
                operation,
                payload,
                replayed: true,
            });
        }
        let operation = OperationId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("operation identifier"))?;
        let delivery = Uuid::now_v7();
        tx.execute("INSERT INTO operations(id,installation_id,principal_id,session_id,binding_id,binding_revision,workspace_revision,request_id,fingerprint,created_at) VALUES (?,?,?,?,?,?,?,?,?,unixepoch()*1000)",params![operation.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,workspace,request.request_id,fingerprint.as_slice()])?;
        tx.execute("INSERT INTO operation_events(session_id,operation_id,event_type,created_at) VALUES (?,?,'operation.received',unixepoch()*1000)",params![binding.session.as_bytes().as_slice(),operation.as_bytes().as_slice()])?;
        use crate::lifecycle::OperationState;
        let mut current = OperationState::Received;
        let stages = [
            (OperationState::Validated, "validated"),
            (OperationState::Authorized, "authorized"),
            (OperationState::Accepted, "accepted"),
            (OperationState::Queued, "queued"),
            (OperationState::Preparing, "preparing"),
            (OperationState::Running, "running"),
            (OperationState::Verifying, "verifying"),
            (OperationState::Succeeded, "succeeded"),
        ];
        let mut payload = Vec::new();
        for (index, (next, name)) in stages.into_iter().enumerate() {
            current = current
                .transition(next)
                .map_err(|_| StorageError::InvalidTransition)?;
            if next == OperationState::Verifying {
                payload = serde_json::to_vec(&tool.evaluate())
                    .map_err(|_| StorageError::InvalidData("result serialization"))?;
                if payload.is_empty() || payload.len() > 65536 {
                    return Err(StorageError::InvalidData("result size"));
                }
            }
            let changed = tx.execute(
                "UPDATE operations SET state=?,revision=revision+1 WHERE id=? AND revision=?",
                params![name, operation.as_bytes().as_slice(), index as i64],
            )?;
            if changed != 1 {
                return Err(StorageError::Conflict);
            }
            tx.execute("INSERT INTO operation_events(session_id,operation_id,event_type,created_at) VALUES (?,?,?,unixepoch()*1000)",params![binding.session.as_bytes().as_slice(),operation.as_bytes().as_slice(),format!("operation.{name}")])?;
        }
        let result_digest: [u8; 32] = Sha256::digest(&payload).into();
        tx.execute("INSERT INTO pure_results(operation_id,request_payload,result_payload,result_fingerprint,created_at) VALUES (?,?,?,?,unixepoch()*1000)",params![operation.as_bytes().as_slice(),request_payload,payload,result_digest.as_slice()])?;
        tx.execute("INSERT INTO deliveries(id,session_id,operation_id,binding_id,binding_revision,payload,created_at) VALUES (?,?,?,?,?,?,unixepoch()*1000)",params![delivery.as_bytes().as_slice(),binding.session.as_bytes().as_slice(),operation.as_bytes().as_slice(),binding.id.as_bytes().as_slice(),binding.revision,payload])?;
        tx.commit()?;
        Ok(PureExecutionResult {
            operation,
            payload,
            replayed: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{session::SessionState, storage::conversations::ConversationKey};
    fn setup() -> (tempfile::TempDir, Database, OwnerScope, BindingRecord) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(dir.path().join("pure.sqlite")).unwrap();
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
                    locator: "pure-demo".into(),
                },
            )
            .unwrap();
        (dir, db, owner, binding)
    }
    fn request(message: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"version":1,"message_type":"tool_request","request_id":"r1","tool":"synthetic_echo","schema_version":1,"arguments":{"message":message}})).unwrap()
    }
    #[test]
    fn atomic_result_and_delivery_survive_restart() {
        let (dir, mut db, owner, binding) = setup();
        let first = db
            .execute_pure_request(owner, binding, &request("hello"))
            .unwrap();
        assert!(!first.replayed);
        drop(db);
        let mut db = Database::open(dir.path().join("pure.sqlite")).unwrap();
        let replay = db
            .execute_pure_request(owner, binding, &request("hello"))
            .unwrap();
        assert!(replay.replayed);
        assert_eq!(first.operation, replay.operation);
        assert_eq!(first.payload, replay.payload);
        let deliveries = db.pending_deliveries(owner, binding, 10).unwrap();
        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].payload, first.payload);
        assert_eq!(
            db.replay_operation_events(owner, binding.session, 0, 20)
                .unwrap()
                .len(),
            9
        );
        assert_eq!(
            db.intent_status(owner, binding.session, first.operation)
                .unwrap()
                .unwrap()
                .state,
            crate::lifecycle::OperationState::Succeeded
        );
    }
    #[test]
    fn failed_outbox_insert_rolls_back_everything() {
        let (_dir, mut db, owner, binding) = setup();
        db.connection.execute_batch("CREATE TRIGGER injected_failure BEFORE INSERT ON deliveries BEGIN SELECT RAISE(ABORT,'injected failure'); END;").unwrap();
        assert!(
            db.execute_pure_request(owner, binding, &request("hello"))
                .is_err()
        );
        for table in [
            "operations",
            "operation_events",
            "pure_results",
            "deliveries",
        ] {
            let count: i64 = db
                .connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 0);
        }
    }
    #[test]
    fn duplicate_identifier_with_changed_payload_is_rejected() {
        let (_dir, mut db, owner, binding) = setup();
        db.execute_pure_request(owner, binding, &request("first"))
            .unwrap();
        assert!(
            db.execute_pure_request(owner, binding, &request("second"))
                .is_err()
        );
    }
    #[test]
    fn revoked_binding_cannot_execute_or_replay() {
        let (_dir, mut db, owner, binding) = setup();
        db.execute_pure_request(owner, binding, &request("hello"))
            .unwrap();
        db.revoke_binding(owner, binding).unwrap();
        assert!(
            db.execute_pure_request(owner, binding, &request("hello"))
                .is_err()
        );
    }
    #[test]
    fn unrelated_owner_cannot_execute() {
        let (_dir, mut db, _owner, binding) = setup();
        let other = db.provision_owner().unwrap();
        assert!(
            db.execute_pure_request(other, binding, &request("hello"))
                .is_err()
        );
    }
}
