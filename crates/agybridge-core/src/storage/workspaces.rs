use super::sessions::OwnerScope;
use super::{Database, StorageError};
use crate::identity::{SessionId, WorkspaceId};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceSelection {
    pub session: SessionId,
    pub workspace: Option<WorkspaceId>,
    pub revision: i64,
}

fn decode_workspace(raw: Option<Vec<u8>>) -> Result<Option<WorkspaceId>, StorageError> {
    raw.map(|bytes| {
        let bytes: [u8; 16] = bytes
            .try_into()
            .map_err(|_| StorageError::InvalidData("workspace identifier"))?;
        WorkspaceId::from_bytes(bytes).ok_or(StorageError::InvalidData("workspace identifier"))
    })
    .transpose()
}

impl Database {
    // Internal metadata registration only. Does not authorize filesystem access.
    pub fn register_workspace(
        &mut self,
        owner: OwnerScope,
        locator: &str,
    ) -> Result<WorkspaceId, StorageError> {
        if locator.trim().is_empty()
            || locator.len() > 4096
            || locator.chars().any(char::is_control)
        {
            return Err(StorageError::InvalidData("workspace locator"));
        }
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing:Option<Vec<u8>>=tx.query_row("SELECT id FROM workspaces WHERE installation_id=? AND principal_id=? AND resource_locator=?",params![owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),locator],|r|r.get(0)).optional()?;
        if let Some(raw) = existing {
            let id = decode_workspace(Some(raw))?
                .ok_or(StorageError::InvalidData("workspace identifier"))?;
            tx.commit()?;
            return Ok(id);
        }
        let id = WorkspaceId::from_bytes(*Uuid::now_v7().as_bytes())
            .ok_or(StorageError::InvalidData("workspace identifier"))?;
        tx.execute(
            "INSERT INTO workspaces VALUES (?,?,?,?,unixepoch()*1000)",
            params![
                id.as_bytes().as_slice(),
                owner.installation.as_bytes().as_slice(),
                owner.principal.as_bytes().as_slice(),
                locator
            ],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn select_workspace(
        &mut self,
        owner: OwnerScope,
        session: SessionId,
        expected_revision: i64,
        workspace: Option<WorkspaceId>,
    ) -> Result<WorkspaceSelection, StorageError> {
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
        let current: i64 = tx.query_row(
            "SELECT COALESCE(MAX(revision),0) FROM workspace_bindings WHERE session_id=?",
            [session.as_bytes().as_slice()],
            |r| r.get(0),
        )?;
        if current != expected_revision {
            return Err(StorageError::Conflict);
        }
        if let Some(id) = workspace {
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=? AND installation_id=? AND principal_id=?)",params![id.as_bytes().as_slice(),owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice()],|r|r.get(0))?;
            if !exists {
                return Err(StorageError::NotFound);
            }
        }
        let revision = current
            .checked_add(1)
            .ok_or(StorageError::InvalidData("workspace revision overflow"))?;
        tx.execute(
            "INSERT INTO workspace_bindings VALUES (?,?,?,?,?,unixepoch()*1000)",
            params![
                owner.installation.as_bytes().as_slice(),
                owner.principal.as_bytes().as_slice(),
                session.as_bytes().as_slice(),
                revision,
                workspace.as_ref().map(|id| id.as_bytes().as_slice())
            ],
        )?;
        tx.commit()?;
        Ok(WorkspaceSelection {
            session,
            workspace,
            revision,
        })
    }

    pub fn workspace_at_revision(
        &self,
        owner: OwnerScope,
        session: SessionId,
        revision: i64,
    ) -> Result<Option<WorkspaceSelection>, StorageError> {
        let row:Option<Option<Vec<u8>>>=self.connection.query_row("SELECT workspace_id FROM workspace_bindings WHERE installation_id=? AND principal_id=? AND session_id=? AND revision=?",params![owner.installation.as_bytes().as_slice(),owner.principal.as_bytes().as_slice(),session.as_bytes().as_slice(),revision],|r|r.get(0)).optional()?;
        row.map(|raw| {
            Ok(WorkspaceSelection {
                session,
                workspace: decode_workspace(raw)?,
                revision,
            })
        })
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionState;
    fn active(db: &mut Database, owner: OwnerScope) -> SessionId {
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        session.id
    }
    #[test]
    fn switching_preserves_historical_binding() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let s = active(&mut db, owner);
        let a = db
            .register_workspace(owner, "synthetic-workspace-a")
            .unwrap();
        let b = db
            .register_workspace(owner, "synthetic-workspace-b")
            .unwrap();
        let first = db.select_workspace(owner, s, 0, Some(a)).unwrap();
        let second = db.select_workspace(owner, s, 1, Some(b)).unwrap();
        assert_eq!(db.workspace_at_revision(owner, s, 1).unwrap(), Some(first));
        assert_eq!(db.workspace_at_revision(owner, s, 2).unwrap(), Some(second));
    }
    #[test]
    fn workspace_registration_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let a = db.register_workspace(owner, "synthetic-a").unwrap();
        assert_eq!(db.register_workspace(owner, "synthetic-a").unwrap(), a);
    }
    #[test]
    fn wrong_owner_and_stale_revision_are_rejected() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let a = db.provision_owner().unwrap();
        let b = db.provision_owner().unwrap();
        let s = active(&mut db, a);
        let wa = db.register_workspace(a, "synthetic-a").unwrap();
        let wb = db.register_workspace(b, "synthetic-b").unwrap();
        assert!(db.select_workspace(a, s, 0, Some(wb)).is_err());
        assert!(db.select_workspace(b, s, 0, Some(wb)).is_err());
        db.select_workspace(a, s, 0, Some(wa)).unwrap();
        assert!(matches!(
            db.select_workspace(a, s, 0, None),
            Err(StorageError::Conflict)
        ));
        assert_eq!(db.workspace_at_revision(b, s, 1).unwrap(), None);
    }
    #[test]
    fn independent_sessions_keep_separate_revisions() {
        let d = tempfile::tempdir().unwrap();
        let mut db = Database::open(d.path().join("state.sqlite")).unwrap();
        let owner = db.provision_owner().unwrap();
        let a = active(&mut db, owner);
        let b = active(&mut db, owner);
        let w = db.register_workspace(owner, "synthetic-a").unwrap();
        db.select_workspace(owner, a, 0, Some(w)).unwrap();
        assert_eq!(db.workspace_at_revision(owner, b, 1).unwrap(), None);
        assert_eq!(
            db.select_workspace(owner, b, 0, Some(w)).unwrap().revision,
            1
        );
    }
    #[test]
    fn unbinding_and_history_survive_reopen() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("state.sqlite");
        let mut db = Database::open(&path).unwrap();
        let owner = db.provision_owner().unwrap();
        let s = active(&mut db, owner);
        let w = db.register_workspace(owner, "synthetic-a").unwrap();
        let first = db.select_workspace(owner, s, 0, Some(w)).unwrap();
        let unbound = db.select_workspace(owner, s, 1, None).unwrap();
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.workspace_at_revision(owner, s, 1).unwrap(), Some(first));
        assert_eq!(
            db.workspace_at_revision(owner, s, 2).unwrap(),
            Some(unbound)
        );
    }
}
