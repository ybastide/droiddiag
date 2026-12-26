use std::time::{Duration, Instant};
use std::sync::Arc;

use droiddiag::adb::Adb;
use droiddiag::action::Kind;
use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;
use droiddiag_gui::controller::actions::ActionPrompt;
use droiddiag_gui::controller::{Command, Controller, ControllerError};
use droiddiag_gui::controller::jobs::{JobCoordinator, Jobs};

#[test]
fn controller_and_gui_workers_exclude_each_other() {
    let coordinator = JobCoordinator::default();
    let path = std::env::temp_dir().join(format!("droiddiag-no-adb-shared-{}", std::process::id()));
    let mut controller = Controller::with_coordinator(Adb::find(Some(path)), Store::new(None), Rules::builtin(), true, coordinator.clone());
    let mut gui_jobs = Jobs::<()>::with_coordinator(coordinator);
    let (release, wait) = std::sync::mpsc::channel();
    assert!(gui_jobs.start(false, "operation", move |_| { wait.recv().unwrap(); }));
    assert!(controller.busy());
    assert!(matches!(controller.dispatch(Command::Discover), Err(ControllerError::Busy)));
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match gui_jobs.poll_event() {
            droiddiag_gui::controller::jobs::JobPoll::Disconnected => break,
            droiddiag_gui::controller::jobs::JobPoll::Pending if Instant::now() < deadline => std::thread::yield_now(),
            _ => panic!("GUI worker did not disconnect"),
        }
    }
    assert!(!controller.busy());
    controller.dispatch(Command::Discover).unwrap();
    assert!(controller.busy());
    assert!(!gui_jobs.start(false, "operation", |_| {}));
}

#[test]
fn discovery_failure_is_delivered_by_nonblocking_poll() {
    let path = std::env::temp_dir().join(format!("droiddiag-no-adb-controller-{}", std::process::id()));
    let mut controller = Controller::new(Adb::find(Some(path)), Store::new(None), Rules::builtin(), true);
    controller.dispatch(Command::Discover).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.state().pending() && Instant::now() < deadline {
        controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!controller.state().pending());
    assert!(controller.state().error().is_some());
    assert!(controller.state().devices().is_empty());
}

#[test]
#[cfg(unix)]
fn controller_auto_opens_one_ready_phone_without_mutating_it() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("droiddiag-controller-fake-phone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let adb_path = dir.join("adb");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../droiddiag/tests/faux-adb.sh"), &adb_path).unwrap();
    std::fs::set_permissions(&adb_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    for (name, value) in [
        ("devices", "ABCD1234 device usb:1-1 product:ruby model:22101316G device:ruby\n"),
        ("props", "ro.product.model=22101316G\nro.product.device=ruby\nro.build.version.release=14\nro.boot.flash.locked=1\nro.build.version.sdk=34\n"),
        ("settings", ""),
        ("system", "com.miui.home\ncom.android.systemui\n"),
        ("user", "org.example.app com.android.vending\n"),
    ] {
        std::fs::write(dir.join(name), value).unwrap();
    }
    let mut controller = Controller::new(Adb::find(Some(adb_path)), Store::new(Some(dir.join("data"))), Rules::builtin(), true);
    controller.dispatch(Command::Discover).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.state().pending() && Instant::now() < deadline {
        controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }

    let report = controller.state().report().unwrap();
    assert_eq!(report.phone.as_ref().unwrap().serial, "ABCD1234");
    assert_eq!(controller.state().devices().len(), 1);
    let log = std::fs::read_to_string(dir.join("log")).unwrap();
    assert!(!log.lines().any(|line| ["pm disable-user", "pm enable", "pm uninstall", " install", " push"].iter().any(|command| line.contains(command))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn active_discovery_rejects_device_changes_until_polled() {
    let path = std::env::temp_dir().join(format!("droiddiag-no-adb-busy-{}", std::process::id()));
    let mut controller = Controller::new(Adb::find(Some(path)), Store::new(None), Rules::builtin(), true);
    controller.dispatch(Command::Discover).unwrap();
    assert!(matches!(controller.dispatch(Command::Close), Err(ControllerError::Busy)));
}

#[test]
fn offline_snapshot_is_loaded_and_can_be_closed() {
    let dir = std::env::temp_dir().join(format!("droiddiag-controller-offline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.example.app".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    let mut controller = Controller::new(Adb::find(None), Store::new(Some(dir.clone())), Rules::builtin(), false);
    controller.dispatch(Command::OpenSnapshot(path)).unwrap();
    let report = controller.state().report().unwrap();
    assert!(report.phone.is_none());
    assert!(report.report.snap.system.contains("com.example.app"));
    controller.dispatch(Command::Close).unwrap();
    assert!(controller.state().report().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replacing_rules_reanalyses_the_open_report() {
    let dir = std::env::temp_dir().join(format!("droiddiag-controller-rules-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.example.app".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    let empty = Rules::with_list("{}", "old").unwrap();
    let mut controller = Controller::new(Adb::find(None), Store::new(Some(dir.clone())), empty, false);
    controller.dispatch(Command::OpenSnapshot(path)).unwrap();
    assert!(controller.state().report().unwrap().report.get("com.example.app").unwrap().advice.uad.is_none());
    let rules = Rules::with_list(r#"{"com.example.app":{"description":"new advice","removal":"Recommended"}}"#, "new").unwrap();
    controller.dispatch(Command::ReplaceRules(Arc::new(rules))).unwrap();
    assert!(controller.state().report().unwrap().report.get("com.example.app").unwrap().advice.uad.is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn report_commands_reload_and_persist_choices_without_mutable_state_access() {
    let dir = std::env::temp_dir().join(format!("droiddiag-controller-report-commands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.props.insert("ro.product.device".into(), "testphone".into());
    snapshot.system.insert("com.miui.analytics".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    let mut controller = Controller::new(Adb::find(None), Store::new(Some(dir.clone())), Rules::builtin(), false);
    controller.dispatch(Command::OpenSnapshot(path)).unwrap();
    let old_report = controller.state().report_handle().unwrap();
    let folder = old_report.folder.dir.clone();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("choix.txt"), "com.miui.analytics\n").unwrap();
    let revision = controller.state().report_revision();

    controller.dispatch(Command::RebuildReport).unwrap();
    assert!(controller.state().report().unwrap().report.get("com.miui.analytics").unwrap().kept);
    assert!(controller.state().report_revision() > revision);
    assert!(controller.state().report_same());
    assert!(!old_report.report.get("com.miui.analytics").unwrap().kept);

    controller.dispatch(Command::SetKeep { package: "com.miui.analytics".into(), keep: false }).unwrap();
    assert!(!controller.state().report().unwrap().report.get("com.miui.analytics").unwrap().kept);
    assert!(!controller.state().report().unwrap().folder.choices().unwrap().keeps("com.miui.analytics"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opening_a_phone_invalidates_an_offline_report_immediately() {
    let dir = std::env::temp_dir().join(format!("droiddiag-controller-switch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.example.app".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    let mut controller = Controller::new(Adb::find(None), Store::new(Some(dir.clone())), Rules::builtin(), false);
    controller.dispatch(Command::OpenSnapshot(path)).unwrap();
    assert!(controller.state().report().is_some());
    controller.dispatch(Command::OpenPhone("another-phone".into())).unwrap();
    assert!(controller.state().report().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn offline_reports_cannot_stage_or_preview_phone_actions() {
    let dir = std::env::temp_dir().join(format!("droiddiag-controller-actions-offline-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("snapshot.txt");
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.example.app".into());
    std::fs::write(&path, snapshot.to_text()).unwrap();
    let mut controller = Controller::new(Adb::find(None), Store::new(Some(dir.clone())), Rules::builtin(), false);
    controller.dispatch(Command::OpenSnapshot(path)).unwrap();

    assert!(matches!(
        controller.dispatch(Command::SetAction { package: "com.example.app".into(), kind: Kind::Disable, selected: true }),
        Err(ControllerError::Failed(_))
    ));
    assert!(controller.state().actions().plan().is_empty());
    assert!(matches!(controller.dispatch(Command::PrepareActionPreview), Err(ControllerError::Failed(_))));
    assert!(controller.state().actions().prompt().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn action_gate_errors_follow_the_selected_language() {
    struct RestoreLanguage(bool);
    impl Drop for RestoreLanguage {
        fn drop(&mut self) {
            droiddiag::lang::set(self.0);
        }
    }

    let restore = RestoreLanguage(droiddiag::lang::english());
    droiddiag::lang::set(false);
    let mut controller = Controller::new(Adb::find(None), Store::new(None), Rules::builtin(), false);
    match controller.dispatch(Command::PrepareActionPreview) {
        Err(ControllerError::Failed(error)) => assert_eq!(error, "aucun relevé chargé"),
        _ => panic!("a preview without a report should fail"),
    }
    drop(restore);
}

#[cfg(unix)]
struct ActionPhone {
    dir: std::path::PathBuf,
    controller: Controller,
}

#[cfg(unix)]
impl ActionPhone {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("droiddiag-controller-actions-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let adb_path = dir.join("adb");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../droiddiag/tests/faux-adb.sh"), &adb_path).unwrap();
        std::fs::set_permissions(&adb_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (name, value) in [
            ("devices", "ABCD1234 device usb:1-1 product:ruby model:22101316G device:ruby\n"),
            ("props", "ro.product.model=22101316G\nro.product.device=ruby\nro.build.version.release=14\nro.boot.flash.locked=1\nro.build.version.sdk=34\n"),
            ("settings", ""),
            ("system", "com.miui.home\ncom.android.systemui\norg.example.system\n"),
            ("user", "org.example.app com.android.vending\n"),
        ] {
            std::fs::write(dir.join(name), value).unwrap();
        }
        let mut controller = Controller::new(Adb::find(Some(adb_path)), Store::new(Some(dir.join("data"))), Rules::builtin(), false);
        controller.dispatch(Command::OpenPhone("ABCD1234".into())).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while controller.state().pending() && Instant::now() < deadline {
            controller.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(controller.state().report().is_some(), "phone report was not loaded: {:?}", controller.state().error());
        Self { dir, controller }
    }

    fn has_mutation(&self) -> bool {
        std::fs::read_to_string(self.dir.join("log")).unwrap_or_default().lines().any(|line| {
            ["pm disable-user", "pm enable", "pm uninstall", " install", " push"].iter().any(|command| line.contains(command))
        })
    }

    fn wait_for_action(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !matches!(self.controller.state().actions().prompt(), Some(ActionPrompt::Finished)) && Instant::now() < deadline {
            self.controller.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(self.controller.state().actions().prompt(), Some(ActionPrompt::Finished)), "action did not finish");
        while self.controller.state().pending() && Instant::now() < deadline {
            self.controller.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn wait_for_idle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.controller.state().pending() && Instant::now() < deadline {
            self.controller.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!self.controller.state().pending(), "controller did not become idle");
    }
}

#[cfg(unix)]
impl Drop for ActionPhone {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn dangerous_unlock_requires_exact_name_and_isolates_the_action() {
    let mut fake = ActionPhone::new("danger");
    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Disable, selected: true }).unwrap();
    fake.controller.dispatch(Command::SetAction { package: "com.android.systemui".into(), kind: Kind::Disable, selected: true }).unwrap();
    assert!(matches!(fake.controller.state().actions().prompt(), Some(ActionPrompt::Unlock { .. })));
    assert!(matches!(fake.controller.dispatch(Command::PrepareActionPreview), Err(ControllerError::Failed(_))));
    assert!(matches!(fake.controller.state().actions().prompt(), Some(ActionPrompt::Unlock { .. })));
    fake.controller.dispatch(Command::SetUnlockName("wrong".into())).unwrap();
    assert!(matches!(fake.controller.dispatch(Command::UnlockDangerous), Err(ControllerError::Failed(_))));
    assert!(!fake.controller.state().actions().plan().contains_key("com.android.systemui"));

    fake.controller.dispatch(Command::SetUnlockName("  com.android.systemui  ".into())).unwrap();
    fake.controller.dispatch(Command::UnlockDangerous).unwrap();
    let plan = fake.controller.state().actions().plan();
    assert!(!plan["org.example.app"].on);
    assert!(plan["com.android.systemui"].on);
    assert!(plan["com.android.systemui"].forced);
    assert!(!fake.has_mutation());

    fake.controller.dispatch(Command::SetActionKind { package: "com.android.systemui".into(), kind: Kind::Uninstall }).unwrap();
    match fake.controller.state().actions().prompt() {
        Some(ActionPrompt::Unlock { op, .. }) => assert_eq!(op.kind, Kind::Uninstall),
        _ => panic!("changing a dangerous action kind must require a fresh unlock"),
    }
    assert!(fake.controller.state().actions().plan()["com.android.systemui"].on);
    fake.controller.dispatch(Command::SetUnlockName("com.android.systemui".into())).unwrap();
    fake.controller.dispatch(Command::UnlockDangerous).unwrap();
    assert_eq!(fake.controller.state().actions().plan()["com.android.systemui"].kind, Kind::Uninstall);
    assert!(fake.controller.state().actions().plan()["com.android.systemui"].forced);
    assert!(!fake.has_mutation());
}

#[cfg(unix)]
#[test]
fn preview_requires_backup_ack_and_limits_wipe_to_ordinary_apps() {
    let mut fake = ActionPhone::new("preview");
    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Uninstall, selected: true }).unwrap();
    fake.controller.dispatch(Command::SetAction { package: "org.example.system".into(), kind: Kind::Uninstall, selected: true }).unwrap();
    assert!(!fake.controller.state().report().unwrap().folder.used());
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    match fake.controller.state().actions().prompt().unwrap() {
        ActionPrompt::Preview { first_use, .. } => assert!(*first_use),
        ActionPrompt::Unlock { op, .. } => panic!("unlock prompt remained for {}", op.pkg),
        _ => panic!("preview command did not create an action preview"),
    }
    fake.controller.dispatch(Command::SetWipe(true)).unwrap();
    match fake.controller.state().actions().prompt().unwrap() {
        ActionPrompt::Preview { ops, first_use: true, backups_acknowledged: false, .. } => {
            assert!(ops.iter().find(|op| op.pkg == "org.example.app").unwrap().wipe);
            assert!(!ops.iter().find(|op| op.pkg == "org.example.system").unwrap().wipe);
        }
        _ => panic!("expected a first-use preview"),
    }
    assert!(matches!(fake.controller.dispatch(Command::ConfirmAction), Err(ControllerError::Failed(_))));
    assert!(!fake.has_mutation());

    fake.controller.dispatch(Command::SetBackupAcknowledged(true)).unwrap();
    fake.controller.dispatch(Command::ConfirmAction).unwrap();
    fake.wait_for_action();
    assert!(fake.controller.state().actions().last_result().unwrap().outcome.refused.is_empty());
    assert!(fake.has_mutation());
    let log = std::fs::read_to_string(fake.dir.join("log")).unwrap();
    assert!(log.lines().any(|line| line.contains("pm uninstall --user 0 org.example.app")));
    assert_eq!(fake.controller.state().report().unwrap().report.get("org.example.app").unwrap().state, droiddiag::report::State::Removed);
}

#[cfg(unix)]
#[test]
fn live_phone_rejects_empty_previews_and_busy_action_commands() {
    let mut fake = ActionPhone::new("empty-busy");
    assert!(matches!(fake.controller.dispatch(Command::PrepareActionPreview), Err(ControllerError::Failed(_))));
    assert!(fake.controller.state().actions().prompt().is_none());

    fake.controller.dispatch(Command::OpenPhone("ABCD1234".into())).unwrap();
    assert!(fake.controller.busy());
    assert!(matches!(
        fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Disable, selected: true }),
        Err(ControllerError::Busy)
    ));
    fake.wait_for_idle();
    assert!(!fake.has_mutation());
}

#[cfg(unix)]
#[test]
fn failed_apk_backup_needs_explicit_no_copy_preview_before_removal() {
    let mut fake = ActionPhone::new("no-copy");
    std::fs::write(fake.dir.join("no-pull"), "").unwrap();
    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Uninstall, selected: true }).unwrap();
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    fake.controller.dispatch(Command::SetBackupAcknowledged(true)).unwrap();
    fake.controller.dispatch(Command::ConfirmAction).unwrap();
    fake.wait_for_action();
    let outcome = &fake.controller.state().actions().last_result().unwrap().outcome;
    assert_eq!(outcome.uncopied.len(), 1);
    assert!(fake.controller.state().report().unwrap().report.get("org.example.app").unwrap().state != droiddiag::report::State::Removed);
    assert!(!fake.has_mutation());

    fake.controller.dispatch(Command::OpenPhone("WXYZ9876".into())).unwrap();
    fake.wait_for_idle();
    assert!(matches!(fake.controller.dispatch(Command::PrepareUncopiedRemoval), Err(ControllerError::Failed(_))));
    assert!(!fake.has_mutation());
    fake.controller.dispatch(Command::OpenPhone("ABCD1234".into())).unwrap();
    fake.wait_for_idle();

    fake.controller.dispatch(Command::PrepareUncopiedRemoval).unwrap();
    match fake.controller.state().actions().prompt().unwrap() {
        ActionPrompt::Preview { ops, first_use: false, .. } => {
            assert_eq!(ops.len(), 1);
            assert!(ops[0].bare);
            assert_eq!(ops[0].kind, Kind::Uninstall);
        }
        _ => panic!("expected a bare-removal preview"),
    }
    assert!(!fake.has_mutation());
    fake.controller.dispatch(Command::ConfirmAction).unwrap();
    assert!(fake.controller.busy());
    fake.controller.dispatch(Command::CancelActionPrompt).unwrap();
    assert!(matches!(fake.controller.state().actions().prompt(), Some(ActionPrompt::Running { .. })));
    fake.wait_for_action();
    assert_eq!(fake.controller.state().actions().last_result().unwrap().outcome.done.len(), 1);
    assert!(fake.has_mutation());
    assert!(std::fs::read_to_string(fake.dir.join("removed")).unwrap().lines().any(|package| package == "org.example.app"));
}

#[cfg(unix)]
#[test]
fn stop_finishes_the_current_app_before_skipping_the_next_one() {
    let mut fake = ActionPhone::new("stop");
    std::fs::write(fake.dir.join("slow-disable"), "").unwrap();
    for package in ["org.example.app", "org.example.system"] {
        fake.controller.dispatch(Command::SetAction { package: package.into(), kind: Kind::Disable, selected: true }).unwrap();
    }
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    fake.controller.dispatch(Command::SetBackupAcknowledged(true)).unwrap();
    fake.controller.dispatch(Command::ConfirmAction).unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !fake.dir.join("slow-disable-active").exists() && Instant::now() < deadline {
        fake.controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(fake.dir.join("slow-disable-active").exists(), "fake phone never entered the in-progress disable");
    fake.controller.dispatch(Command::StopAction).unwrap();
    fake.wait_for_action();

    let result = fake.controller.state().actions().last_result().unwrap();
    assert_eq!(result.outcome.done.len(), 1);
    assert!(result.outcome.stopped.is_some());
    assert_eq!(fake.controller.state().report().unwrap().report.get("org.example.app").unwrap().state, droiddiag::report::State::Disabled);
    assert_eq!(fake.controller.state().report().unwrap().report.get("org.example.system").unwrap().state, droiddiag::report::State::Active);
}

#[cfg(unix)]
#[test]
fn undo_is_prepared_and_confirmed_against_the_current_phone_report() {
    let mut fake = ActionPhone::new("undo");
    fake.controller.dispatch(Command::SetAction { package: "org.example.system".into(), kind: Kind::Uninstall, selected: true }).unwrap();
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    fake.controller.dispatch(Command::SetBackupAcknowledged(true)).unwrap();
    fake.controller.dispatch(Command::ConfirmAction).unwrap();
    fake.wait_for_action();
    assert_eq!(fake.controller.state().report().unwrap().report.get("org.example.system").unwrap().state, droiddiag::report::State::Removed);

    fake.controller.dispatch(Command::PrepareUndo).unwrap();
    match fake.controller.state().actions().prompt().unwrap() {
        ActionPrompt::Preview { ops, first_use: false, .. } => {
            assert_eq!(ops.len(), 1);
            assert_eq!(ops[0].pkg, "org.example.system");
            assert_eq!(ops[0].kind, Kind::Restore);
        }
        _ => panic!("expected an undo preview"),
    }
    fake.controller.dispatch(Command::ConfirmAction).unwrap();
    fake.wait_for_action();
    assert_eq!(fake.controller.state().report().unwrap().report.get("org.example.system").unwrap().state, droiddiag::report::State::Active);
    let log = std::fs::read_to_string(fake.dir.join("log")).unwrap();
    assert!(log.lines().any(|line| line.contains("pm uninstall -k --user 0 org.example.system")));
    assert!(log.lines().any(|line| line.contains("cmd package install-existing --user 0 org.example.system")));
}

#[cfg(unix)]
#[test]
fn plan_or_report_changes_invalidate_an_action_preview() {
    let mut fake = ActionPhone::new("stale");
    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Disable, selected: true }).unwrap();
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Disable, selected: false }).unwrap();
    assert!(fake.controller.state().actions().prompt().is_none());
    assert!(matches!(fake.controller.dispatch(Command::ConfirmAction), Err(ControllerError::Failed(_))));

    fake.controller.dispatch(Command::SetAction { package: "org.example.app".into(), kind: Kind::Disable, selected: true }).unwrap();
    fake.controller.dispatch(Command::PrepareActionPreview).unwrap();
    fake.controller.dispatch(Command::RebuildReport).unwrap();
    assert!(fake.controller.state().actions().prompt().is_none());
    assert!(matches!(fake.controller.dispatch(Command::ConfirmAction), Err(ControllerError::Failed(_))));
    assert!(!fake.has_mutation());
}