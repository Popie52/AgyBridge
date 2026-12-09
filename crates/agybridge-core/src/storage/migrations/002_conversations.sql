CREATE UNIQUE INDEX sessions_full_owner_idx ON sessions(installation_id, principal_id, id);
CREATE TABLE conversation_bindings (
    id BLOB PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    installation_id BLOB NOT NULL,
    principal_id BLOB NOT NULL,
    session_id BLOB NOT NULL,
    provider TEXT NOT NULL CHECK(length(provider) BETWEEN 1 AND 64),
    account_scope TEXT NOT NULL CHECK(length(account_scope) BETWEEN 1 AND 512),
    conversation_locator TEXT NOT NULL CHECK(length(conversation_locator) BETWEEN 1 AND 2048),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0),
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
    created_at INTEGER NOT NULL,
    FOREIGN KEY(installation_id, principal_id, session_id) REFERENCES sessions(installation_id, principal_id, id)
) STRICT;
CREATE UNIQUE INDEX conversation_active_idx ON conversation_bindings(installation_id,provider,account_scope,conversation_locator) WHERE active=1;
CREATE UNIQUE INDEX session_writable_binding_idx ON conversation_bindings(session_id) WHERE active=1;
CREATE INDEX conversation_session_idx ON conversation_bindings(session_id);
