CREATE TABLE installations (
    id BLOB PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE principals (
    id BLOB PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    installation_id BLOB NOT NULL REFERENCES installations(id),
    created_at INTEGER NOT NULL,
    UNIQUE(installation_id, id)
) STRICT;
CREATE TABLE sessions (
    id BLOB PRIMARY KEY NOT NULL CHECK(length(id) = 16),
    installation_id BLOB NOT NULL,
    principal_id BLOB NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('created','active','suspended','archived','deleted')),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(installation_id, principal_id) REFERENCES principals(installation_id, id),
    UNIQUE(installation_id, id)
) STRICT;
CREATE INDEX sessions_owner_idx ON sessions(installation_id, principal_id, state);
