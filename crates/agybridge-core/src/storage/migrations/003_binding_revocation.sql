CREATE TRIGGER session_binding_revocation
AFTER UPDATE OF state ON sessions
WHEN NEW.state IN ('archived','deleted') AND OLD.state <> NEW.state
BEGIN
    UPDATE conversation_bindings SET active=0, revision=revision+1
    WHERE session_id=NEW.id AND installation_id=NEW.installation_id AND principal_id=NEW.principal_id AND active=1;
END;
UPDATE conversation_bindings SET active=0, revision=revision+1
WHERE active=1 AND EXISTS (SELECT 1 FROM sessions s WHERE s.id=conversation_bindings.session_id AND s.state IN ('archived','deleted'));
