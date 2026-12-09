use agybridge_core::session::SessionState;
use agybridge_core::storage::{Database, conversations::ConversationKey};
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_sessions_preserve_operations_events_and_cursors() {
    const SESSIONS: usize = 8;
    const OPERATIONS: usize = 100;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("concurrent.sqlite");
    let mut db = Database::open(&path).unwrap();
    let owner = db.provision_owner().unwrap();
    let mut bindings = Vec::new();
    for index in 0..SESSIONS {
        let session = db.create_session(owner).unwrap();
        db.transition_session(owner, session.id, 0, SessionState::Active)
            .unwrap();
        let binding = db
            .bind_conversation(
                owner,
                session.id,
                &ConversationKey {
                    provider: "synthetic-provider".into(),
                    account_scope: "synthetic-account".into(),
                    locator: format!("conversation-{index}"),
                },
            )
            .unwrap();
        bindings.push(binding);
    }
    drop(db);
    let barrier = Arc::new(Barrier::new(SESSIONS));
    let handles: Vec<_> = bindings
        .iter()
        .copied()
        .map(|binding| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                let mut db = Database::open(path).unwrap();
                let mut ids = Vec::new();
                for index in 0..OPERATIONS {
                    let request = format!("request-{index}");
                    let fingerprint = [index as u8; 32];
                    let intent = db
                        .record_intent(owner, binding, &request, fingerprint)
                        .unwrap();
                    assert_eq!(
                        db.record_intent(owner, binding, &request, fingerprint)
                            .unwrap(),
                        intent
                    );
                    db.persist_intent_validation(owner, binding.session, intent.id, 0, true)
                        .unwrap();
                    ids.push(intent.id);
                }
                let events = db
                    .replay_operation_events(owner, binding.session, 0, 500)
                    .unwrap();
                assert_eq!(events.len(), OPERATIONS * 2);
                assert!(events.iter().all(|event| ids.contains(&event.operation)));
                let last = events.last().unwrap().sequence;
                assert_eq!(db.acknowledge_events(owner, binding, last).unwrap(), last);
                (binding, ids, last)
            })
        })
        .collect();
    let outcomes: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    let mut db = Database::open(&path).unwrap();
    let mut all_ids = std::collections::HashSet::new();
    for (binding, ids, last) in &outcomes {
        assert_eq!(db.event_cursor(owner, *binding).unwrap(), *last);
        assert_eq!(
            db.replay_operation_events(owner, binding.session, *last, 500)
                .unwrap()
                .len(),
            0
        );
        for id in ids {
            assert!(all_ids.insert(*id));
            assert!(
                db.get_intent(owner, binding.session, *id)
                    .unwrap()
                    .is_some()
            );
        }
        for (other, other_ids, _) in &outcomes {
            if other.session != binding.session {
                assert!(
                    db.get_intent(owner, binding.session, other_ids[0])
                        .unwrap()
                        .is_none()
                );
            }
        }
    }
    assert_eq!(all_ids.len(), SESSIONS * OPERATIONS);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM operation_events", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, (SESSIONS * OPERATIONS * 2) as i64);
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
}
