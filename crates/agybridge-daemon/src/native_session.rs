use agybridge_core::{
    protocol::ToolRequest,
    session::SessionState,
    storage::{
        Database, StorageError,
        conversations::{BindingRecord, ConversationKey},
        sessions::OwnerScope,
    },
};
use serde_json::{Value, json};
use std::path::Path;

// Local development transport. Not a browser identity or authorization boundary.
pub(crate) struct NativeSession {
    db: Database,
    owner: OwnerScope,
    binding: BindingRecord,
}

impl NativeSession {
    pub(crate) fn create(path: &Path) -> Result<Self, StorageError> {
        let mut db = Database::open(path)?;
        let owner = db.provision_owner()?;
        let session = db.create_session(owner)?;
        let session =
            db.transition_session(owner, session.id, session.revision, SessionState::Active)?;
        let binding = db.bind_conversation(
            owner,
            session.id,
            &ConversationKey {
                provider: "native-local".into(),
                account_scope: "development".into(),
                locator: session.id.to_string(),
            },
        )?;
        Ok(Self { db, owner, binding })
    }

    pub(crate) fn handle(&mut self, bytes: &[u8]) -> Value {
        let request = match ToolRequest::parse(bytes) {
            Ok(value) => value,
            Err(_) => {
                return json!({"version":1,"message_type":"tool_response","status":"rejected","error":"invalid_request"});
            }
        };
        match self
            .db
            .execute_pure_request(self.owner, self.binding, bytes)
        {
            Ok(result) => match serde_json::from_slice::<Value>(&result.payload) {
                Ok(payload) => {
                    json!({"version":1,"message_type":"tool_response","request_id":request.request_id,"status":"completed","result":payload,"operation_id":result.operation.to_string(),"replayed":result.replayed,"execution_mode":"persistent_native_demo"})
                }
                Err(_) => {
                    json!({"version":1,"message_type":"tool_response","request_id":request.request_id,"status":"failed","error":"invalid_stored_result"})
                }
            },
            Err(error) => {
                let (status, code) = match error {
                    StorageError::Conflict => ("rejected", "request_conflict"),
                    StorageError::InvalidData(_) => ("rejected", "invalid_tool_request"),
                    StorageError::NotFound | StorageError::InvalidTransition => {
                        ("rejected", "inactive_session")
                    }
                    _ => ("failed", "storage_failure"),
                };
                json!({"version":1,"message_type":"tool_response","request_id":request.request_id,"status":status,"error":code})
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(message: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"version":1,"message_type":"tool_request","request_id":"native-test","tool":"synthetic_echo","schema_version":1,"arguments":{"message":message}})).unwrap()
    }
    #[test]
    fn duplicate_request_replays_same_operation() {
        let directory = tempfile::tempdir().unwrap();
        let mut session = NativeSession::create(&directory.path().join("native.sqlite")).unwrap();
        let first = session.handle(&request("hello"));
        let second = session.handle(&request("hello"));
        assert_eq!(first["status"], "completed");
        assert_eq!(first["result"]["message"], "hello");
        assert_eq!(first["operation_id"], second["operation_id"]);
        assert_eq!(first["replayed"], false);
        assert_eq!(second["replayed"], true);
    }
    #[test]
    fn changed_request_with_same_id_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let mut session = NativeSession::create(&directory.path().join("native.sqlite")).unwrap();
        assert_eq!(session.handle(&request("first"))["status"], "completed");
        assert_eq!(
            session.handle(&request("second"))["error"],
            "request_conflict"
        );
    }
    #[test]
    fn malformed_request_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let mut session = NativeSession::create(&directory.path().join("native.sqlite")).unwrap();
        assert_eq!(session.handle(b"invalid")["error"], "invalid_request");
    }
    #[test]
    fn unsupported_local_tool_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let mut session = NativeSession::create(&directory.path().join("native.sqlite")).unwrap();
        let bytes = serde_json::to_vec(&json!({"version":1,"message_type":"tool_request","request_id":"test","tool":"run_command","schema_version":1,"arguments":{}})).unwrap();
        assert_eq!(session.handle(&bytes)["status"], "rejected");
    }
}
