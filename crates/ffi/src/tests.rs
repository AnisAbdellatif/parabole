use super::*;
use std::sync::Mutex;
use std::sync::mpsc;

#[test]
fn version_is_cargo_version() {
    assert_eq!(core_version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn db_roundtrip_returns_inserted_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("stub.db").to_string_lossy().into_owned();
    assert_eq!(db_roundtrip(path).expect("roundtrip"), "hello");
}

#[test]
fn fetch_text_rejects_non_http() {
    let err = fetch_text("file:///etc/passwd".into()).expect_err("must reject");
    assert!(matches!(err, CoreError::Invalid { .. }));
}

struct Counter(Mutex<mpsc::Sender<String>>);

impl EventListener for Counter {
    fn on_event(&self, text: String) {
        let _ = self.0.lock().expect("lock").send(text);
    }
}

#[test]
fn emit_from_thread_calls_listener_count_times() {
    let (tx, rx) = mpsc::channel();
    emit_from_thread(Arc::new(Counter(Mutex::new(tx))), 3);
    let got: Vec<String> = (0..3)
        .map(|_| rx.recv_timeout(Duration::from_secs(5)).expect("event"))
        .collect();
    assert_eq!(got, ["event 0", "event 1", "event 2"]);
}
