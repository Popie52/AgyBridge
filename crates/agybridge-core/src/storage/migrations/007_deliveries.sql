CREATE TABLE deliveries (
 id BLOB PRIMARY KEY NOT NULL CHECK(length(id)=16),
 session_id BLOB NOT NULL,
 operation_id BLOB NOT NULL,
 binding_id BLOB NOT NULL REFERENCES conversation_bindings(id),
 binding_revision INTEGER NOT NULL CHECK(binding_revision>=0),
 payload BLOB NOT NULL CHECK(length(payload) BETWEEN 1 AND 65536),
 state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','in_flight','acknowledged','uncertain','failed','reconciliation_required','revoked')),
 revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
 created_at INTEGER NOT NULL,
 UNIQUE(operation_id),
 FOREIGN KEY(session_id,operation_id) REFERENCES operations(session_id,id)
) STRICT;
CREATE INDEX deliveries_recipient_idx ON deliveries(binding_id,binding_revision,state);
CREATE TRIGGER delivery_identity_immutable BEFORE UPDATE OF id,session_id,operation_id,binding_id,binding_revision,payload ON deliveries BEGIN SELECT RAISE(ABORT,'immutable delivery identity'); END;
CREATE TRIGGER delivery_origin_check BEFORE INSERT ON deliveries WHEN NOT EXISTS(SELECT 1 FROM operations o WHERE o.id=NEW.operation_id AND o.session_id=NEW.session_id AND o.binding_id=NEW.binding_id AND o.binding_revision=NEW.binding_revision) BEGIN SELECT RAISE(ABORT,'delivery origin mismatch'); END;
