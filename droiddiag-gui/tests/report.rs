use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;
use droiddiag_gui::build_report;
use droiddiag_gui::controller::report::Reports;

#[test]
fn starting_a_different_phone_read_discards_the_old_report() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-switch-report-{}", std::process::id()));
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let adb = droiddiag::adb::Adb::find(None);
    let mut reports = Reports::default();
    reports.show(&store, &rules, Some(adb.phone("first")), Snapshot::default()).unwrap();
    reports.prepare_phone("first");
    assert!(reports.state().is_some());
    reports.prepare_phone("second");
    assert!(reports.state().is_none());
    if dir.exists() { std::fs::remove_dir_all(dir).unwrap(); }
}

#[test]
fn closing_a_report_discards_it_before_reopening() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-close-{}", std::process::id()));
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let mut reports = Reports::default();
    reports.show(&store, &rules, None, Snapshot::default()).unwrap();
    assert!(reports.state().is_some());
    reports.clear();
    assert!(reports.state().is_none());
    assert!(!reports.show(&store, &rules, None, Snapshot::default()).unwrap());
    if dir.exists() { std::fs::remove_dir_all(dir).unwrap(); }
}

#[test]
fn failed_keep_save_does_not_change_report() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-keep-error-{}", std::process::id()));
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let mut snapshot = Snapshot::default();
    snapshot.props.insert("ro.product.device".into(), "testphone".into());
    snapshot.system.insert("com.miui.analytics".into());
    let mut reports = Reports::default();
    reports.show(&store, &rules, None, snapshot).unwrap();
    let folder = reports.state().unwrap().folder.dir.clone();
    std::fs::create_dir_all(folder.join("choix.tmp")).unwrap();
    assert!(reports.set_keep(&rules, "com.miui.analytics", true).is_err());
    assert!(!reports.state().unwrap().report.get("com.miui.analytics").unwrap().kept);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keep_choice_is_persisted_and_updates_report() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-keep-{}", std::process::id()));
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let mut snapshot = Snapshot::default();
    snapshot.props.insert("ro.product.device".into(), "testphone".into());
    snapshot.system.insert("com.miui.analytics".into());
    let mut reports = Reports::default();
    reports.show(&store, &rules, None, snapshot.clone()).unwrap();
    reports.set_keep(&rules, "com.miui.analytics", true).unwrap();
    assert!(reports.state().unwrap().report.get("com.miui.analytics").unwrap().kept);
    let mut reopened = Reports::default();
    reopened.show(&store, &rules, None, snapshot).unwrap();
    assert!(reopened.state().unwrap().report.get("com.miui.analytics").unwrap().kept);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_phone_read_discards_previous_report() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-read-error-{}", std::process::id()));
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let mut reports = Reports::default();
    reports.show(&store, &rules, None, Snapshot::default()).unwrap();
    assert!(reports.state().is_some());
    let error = reports.read_result(&store, &rules, Err("phone disconnected".into())).unwrap_err();
    assert_eq!(error, "phone disconnected");
    assert!(reports.state().is_none());
    if dir.exists() { std::fs::remove_dir_all(dir).unwrap(); }
}

#[test]
fn report_transition_refreshes_and_clears_state_on_invalid_choices() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-report-transition-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::new(Some(dir.clone()));
    let rules = Rules::builtin();
    let mut snapshot = Snapshot::default();
    snapshot.props.insert("ro.product.device".into(), "testphone".into());
    snapshot.system.insert("com.miui.analytics".into());
    let folder = store.phone(&snapshot, "");
    std::fs::create_dir_all(&folder.dir).unwrap();
    let mut reports = Reports::default();
    assert!(!reports.show(&store, &rules, None, snapshot.clone()).unwrap());
    assert!(reports.state().unwrap().phone.is_none());
    std::fs::write(folder.dir.join("choix.txt"), "com.miui.analytics\n").unwrap();
    assert!(reports.show(&store, &rules, None, snapshot.clone()).unwrap());
    assert!(reports.state().unwrap().report.get("com.miui.analytics").unwrap().kept);
    let mut other = snapshot.clone();
    other.props.insert("ro.product.device".into(), "anotherphone".into());
    assert!(!reports.show(&store, &rules, None, other).unwrap());
    assert!(!reports.show(&store, &rules, None, snapshot.clone()).unwrap());
    std::fs::write(folder.dir.join("choix.txt"), "not a valid package!\n").unwrap();
    assert!(reports.show(&store, &rules, None, snapshot).is_err());
    assert!(reports.state().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn report_loads_choices_and_rejects_invalid_choices() {
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::new(Some(dir.clone()));
    let mut snapshot = Snapshot::default();
    snapshot.props.insert("ro.product.device".into(), "testphone".into());
    snapshot.system.insert("com.miui.analytics".into());
    let folder = store.phone(&snapshot, "1234");
    std::fs::create_dir_all(&folder.dir).unwrap();
    std::fs::write(folder.dir.join("choix.txt"), "com.miui.analytics\n").unwrap();

    let (_, choices, report) = build_report(&store, &Rules::builtin(), snapshot.clone(), "1234").unwrap();
    assert!(choices.keeps("com.miui.analytics"));
    assert!(report.get("com.miui.analytics").unwrap().kept);

    std::fs::write(folder.dir.join("choix.txt"), "not a valid package!\n").unwrap();
    assert!(build_report(&store, &Rules::builtin(), snapshot, "1234").is_err());
    std::fs::remove_dir_all(dir).unwrap();
}