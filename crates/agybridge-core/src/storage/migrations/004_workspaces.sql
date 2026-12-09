CREATE TABLE workspaces (
    id BLOB PRIMARY KEY NOT NULL CHECK(length(id)=16),
    installation_id BLOB NOT NULL,
    principal_id BLOB NOT NULL,
    resource_locator TEXT NOT NULL CHECK(length(resource_locator) BETWEEN 1 AND 4096),
    created_at INTEGER NOT NULL,
    FOREIGN KEY(installation_id,principal_id) REFERENCES principals(installation_id,id),
    UNIQUE(installation_id,principal_id,id),
    UNIQUE(installation_id,principal_id,resource_locator)
) STRICT;
CREATE TABLE workspace_bindings (
    installation_id BLOB NOT NULL,
    principal_id BLOB NOT NULL,
    session_id BLOB NOT NULL,
    revision INTEGER NOT NULL CHECK(revision>0),
    workspace_id BLOB,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(session_id,revision),
    FOREIGN KEY(installation_id,principal_id,session_id) REFERENCES sessions(installation_id,principal_id,id),
    FOREIGN KEY(installation_id,principal_id,workspace_id) REFERENCES workspaces(installation_id,principal_id,id)
) STRICT;
CREATE INDEX workspace_bindings_owner_idx ON workspace_bindings(installation_id,principal_id,session_id,revision);
