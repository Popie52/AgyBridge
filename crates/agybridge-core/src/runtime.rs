use crate::lifecycle::OperationState;
use crate::protocol::{ProtocolError, ToolRequest};
use crate::storage::{
    Database, StorageError, conversations::BindingRecord, operations::IntentStatus,
    sessions::OwnerScope,
};
use crate::tools::{ToolError, ValidatedTool};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("inactive conversation binding")]
    InactiveBinding,
    #[error("unexpected intent state")]
    UnexpectedState,
}

// Local development integration only. Owner and binding must originate from a trusted caller.
// This component neither authenticates callers nor grants execution privileges.
pub fn ingest_pure_request(
    db: &mut Database,
    owner: OwnerScope,
    binding: BindingRecord,
    bytes: &[u8],
) -> Result<IntentStatus, RuntimeError> {
    let request = ToolRequest::parse(bytes)?;
    ValidatedTool::validate(&request)?;
    let fingerprint = request.fingerprint()?;
    if !db.binding_is_active(owner, binding)? {
        return Err(RuntimeError::InactiveBinding);
    }
    let intent = db.record_intent(owner, binding, &request.request_id, fingerprint)?;
    let status = db
        .intent_status(owner, binding.session, intent.id)?
        .ok_or(StorageError::NotFound)?;
    match status.state {
        OperationState::Received => Ok(db.persist_intent_validation(
            owner,
            binding.session,
            intent.id,
            status.revision,
            true,
        )?),
        OperationState::Validated => Ok(status),
        _ => Err(RuntimeError::UnexpectedState),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    use crate::storage::conversations::ConversationKey;
    use serde_json::json;

    fn bind(db: &mut Database, owner: OwnerScope, locator: &str) -> BindingRecord {
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        db.bind_conversation(
            owner,
            session.id,
            &ConversationKey {
                provider: "synthetic-provider".into(),
                account_scope: "synthetic-account".into(),
                locator: locator.into(),
            },
        )
        .unwrap()
    }

    fn request(tool: &str, message: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"version":1,"message_type":"tool_request","request_id":"request-1","tool":tool,"schema_version":1,"arguments":{"message":message}})).unwrap()
    }

    #[test]
    fn validated_request_survives_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runtime.sqlite");
        let mut db = Database::open(&path).unwrap();
        let owner = db.provision_owner().unwrap();
        let binding = bind(&mut db, owner, "a");
        let bytes = request("synthetic_echo", "hello");
        let status = ingest_pure_request(&mut db, owner, binding, &bytes).unwrap();
        assert_eq!(status.state, OperationState::Validated);
        drop(db);
        let mut db = Database::open(&path).unwrap();
        assert_eq!(
            ingest_pure_request(&mut db, owner, binding, &bytes).unwrap(),
            status
        );
        assert_eq!(
            db.replay_operation_events(owner, binding.session, 0, 10)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn invalid_tool_does_not_create_operation() {
        let directory = tempfile::tempdir().unwrap();
        let mut db = Database::open(directory.path().join("runtime.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let binding = bind(&mut db, owner, "a");
        assert!(
            ingest_pure_request(&mut db, owner, binding, &request("run_command", "test")).is_err()
        );
        assert!(
            db.replay_operation_events(owner, binding.session, 0, 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn changed_request_semantics_are_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let mut db = Database::open(directory.path().join("runtime.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let binding = bind(&mut db, owner, "a");
        ingest_pure_request(&mut db, owner, binding, &request("synthetic_echo", "first")).unwrap();
        assert!(
            ingest_pure_request(
                &mut db,
                owner,
                binding,
                &request("synthetic_echo", "second")
            )
            .is_err()
        );
    }

    #[test]
    fn independent_sessions_receive_distinct_operations() {
        let directory = tempfile::tempdir().unwrap();
        let mut db = Database::open(directory.path().join("runtime.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let a = bind(&mut db, owner, "a");
        let b = bind(&mut db, owner, "b");
        let bytes = request("synthetic_echo", "hello");
        let first = ingest_pure_request(&mut db, owner, a, &bytes).unwrap();
        let second = ingest_pure_request(&mut db, owner, b, &bytes).unwrap();
        assert_ne!(first.intent.id, second.intent.id);
    }

    #[test]
    fn revoked_binding_and_wrong_owner_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let mut db = Database::open(directory.path().join("runtime.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let other = db.provision_owner().unwrap();
        let binding = bind(&mut db, owner, "a");
        let bytes = request("synthetic_echo", "hello");
        assert!(ingest_pure_request(&mut db, other, binding, &bytes).is_err());
        db.revoke_binding(owner, binding).unwrap();
        assert!(ingest_pure_request(&mut db, owner, binding, &bytes).is_err());
    }
}
