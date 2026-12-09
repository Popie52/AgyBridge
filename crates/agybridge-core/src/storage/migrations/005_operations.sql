CREATE UNIQUE INDEX conversation_full_scope_idx ON conversation_bindings(installation_id,principal_id,session_id,id);
CREATE TABLE operations (
 id BLOB PRIMARY KEY NOT NULL CHECK(length(id)=16),
 installation_id BLOB NOT NULL,
 principal_id BLOB NOT NULL,
 session_id BLOB NOT NULL,
 binding_id BLOB NOT NULL,
 binding_revision INTEGER NOT NULL CHECK(binding_revision>=0),
 workspace_revision INTEGER,
 request_id TEXT NOT NULL CHECK(length(request_id) BETWEEN 1 AND 128),
 fingerprint BLOB NOT NULL CHECK(length(fingerprint)=32),
 state TEXT NOT NULL DEFAULT 'received' CHECK(state IN ('received','validated','authorized','awaiting_approval','accepted','queued','preparing','running','verifying','cancellation_requested','reconciliation_required','succeeded','failed','cancelled','timed_out','interrupted')),
 revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
 created_at INTEGER NOT NULL,
 FOREIGN KEY(installation_id,principal_id,session_id,binding_id) REFERENCES conversation_bindings(installation_id,principal_id,session_id,id),
 FOREIGN KEY(session_id,workspace_revision) REFERENCES workspace_bindings(session_id,revision),
 UNIQUE(session_id,request_id),
 UNIQUE(session_id,id)
) STRICT;
CREATE TABLE operation_events (
 sequence INTEGER PRIMARY KEY AUTOINCREMENT,
 session_id BLOB NOT NULL,
 operation_id BLOB NOT NULL,
 event_type TEXT NOT NULL,
 created_at INTEGER NOT NULL,
 FOREIGN KEY(session_id,operation_id) REFERENCES operations(session_id,id)
) STRICT;
CREATE INDEX operation_events_session_idx ON operation_events(session_id,sequence);
CREATE TRIGGER operation_identity_immutable BEFORE UPDATE OF id,installation_id,principal_id,session_id,binding_id,binding_revision,workspace_revision,request_id,fingerprint ON operations BEGIN SELECT RAISE(ABORT,'immutable operation identity'); END;
