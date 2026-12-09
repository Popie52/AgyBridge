use agybridge_core::session::SessionState;
use agybridge_core::storage::{Database, conversations::ConversationKey};
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_identical_requests_publish_one_result() {
    const WORKERS: usize = 16;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("execution.sqlite");
    let mut db = Database::open(&path).unwrap();
    let owner = db.provision_owner().unwrap();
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
                locator: "concurrent-pure-demo".into(),
            },
        )
        .unwrap();
    drop(db);
    let request = br#"{"version":1,"message_type":"tool_request","request_id":"shared-request","tool":"synthetic_echo","schema_version":1,"arguments":{"message":"hello"}}"#;
    let barrier = Arc::new(Barrier::new(WORKERS));
    let handles: Vec<_> = (0..WORKERS)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                let mut db = Database::open(path).unwrap();
                barrier.wait();
                db.execute_pure_request(owner, binding, request).unwrap()
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| !r.replayed).count(), 1);
    assert!(
        results
            .iter()
            .all(|r| r.operation == results[0].operation && r.payload == results[0].payload)
    );
    let db = Database::open(&path).unwrap();
    assert_eq!(db.pending_deliveries(owner, binding, 100).unwrap().len(), 1);
    assert_eq!(
        db.replay_operation_events(owner, binding.session, 0, 100)
            .unwrap()
            .len(),
        9
    );
    let connection = rusqlite::Connection::open(&path).unwrap();
    for table in ["operations", "pure_results", "deliveries"] {
        let count: i64 = connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
}
