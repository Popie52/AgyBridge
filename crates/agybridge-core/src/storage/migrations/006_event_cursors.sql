CREATE TABLE event_cursors (
 installation_id BLOB NOT NULL,
 principal_id BLOB NOT NULL,
 session_id BLOB NOT NULL,
 binding_id BLOB NOT NULL,
 binding_revision INTEGER NOT NULL CHECK(binding_revision>=0),
 acknowledged_sequence INTEGER NOT NULL CHECK(acknowledged_sequence>0),
 updated_at INTEGER NOT NULL,
 PRIMARY KEY(binding_id,binding_revision),
 FOREIGN KEY(installation_id,principal_id,session_id,binding_id) REFERENCES conversation_bindings(installation_id,principal_id,session_id,id),
 FOREIGN KEY(acknowledged_sequence) REFERENCES operation_events(sequence)
) STRICT;
