use droiddiag::snapshot::Snapshot;
use droiddiag_gui::controller::device::load_snapshot;

#[test]
fn saved_snapshot_round_trip_and_invalid_file() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-offline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.example.app".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    assert_eq!(load_snapshot(&path).unwrap(), snapshot);
    std::fs::write(&path, "invalid snapshot").unwrap();
    assert!(load_snapshot(&path).is_err());
    assert!(load_snapshot(&dir.join("missing.txt")).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}