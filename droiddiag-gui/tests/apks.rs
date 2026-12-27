use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "../../droiddiag/tests/commun/apk.rs"]
mod apk_fixture;

use droiddiag::adb::Adb;
use droiddiag::install::{self, Change};
use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;
use droiddiag_gui::controller::jobs::{JobCoordinator, Jobs};
use droiddiag_gui::controller::{Command, Controller, ControllerError};

#[cfg(unix)]
static NEXT_FAKE: AtomicU64 = AtomicU64::new(0);

#[test]
fn apk_scanning_requires_a_live_phone() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "droiddiag-apk-offline-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let snapshot = root.join("snapshot.txt");
    let mut saved = Snapshot::default();
    saved.system.insert("com.android.systemui".into());
    std::fs::write(&snapshot, saved.to_text()).unwrap();
    let mut controller = Controller::new(
        Adb::find(None),
        Store::new(Some(root.clone())),
        Rules::builtin(),
        false,
    );
    controller
        .dispatch(Command::OpenSnapshot(snapshot))
        .unwrap();

    let error = controller
        .dispatch(Command::ScanApks(root.clone()))
        .unwrap_err();
    assert!(matches!(error, ControllerError::Failed(_)));
    assert!(controller.state().apks().folder().is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[cfg(unix)]
fn apk_scanning_runs_through_controller_and_preserves_skipped_files() {
    let mut fake = FakePhone::new();
    let folder = fake.root.join("packages");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("not-an-apk.apk"), "not an apk").unwrap();

    fake.controller.dispatch(Command::ScanApks(folder)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while fake.controller.state().pending() && Instant::now() < deadline {
        fake.controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }

    let apks = fake.controller.state().apks();
    let folder = apks
        .folder()
        .unwrap_or_else(|| panic!("APK scan did not produce a folder: {:?}", apks.status()));
    assert!(folder.found().list.is_empty());
    assert_eq!(folder.found().skipped.len(), 1);
    assert!(apks.selection_open());
    let log = std::fs::read_to_string(fake.root.join("log")).unwrap();
    assert!(!log.lines().any(|line| {
        [
            "pm disable-user",
            "pm enable",
            "pm uninstall",
            " install",
            " push",
        ]
        .iter()
        .any(|command| line.contains(command))
    }));
}

#[test]
#[cfg(unix)]
fn saved_selection_keeps_missing_packages_and_excludes_same_version_apks() {
    let mut fake = FakePhone::new();
    std::fs::write(
        fake.root.join("user"),
        "org.example.app com.android.vending\norg.same null\n",
    )
    .unwrap();
    std::fs::write(
        fake.root.join("apps"),
        format!("org.same 1 {}\n", apk_fixture::hash("certificat A")),
    )
    .unwrap();
    let folder = fake.root.join("packages");
    apk_fixture::Fab {
        pkg: "org.new",
        ..Default::default()
    }
    .write(&folder.join("new.apk"));
    apk_fixture::Fab {
        pkg: "org.same",
        ..Default::default()
    }
    .write(&folder.join("same.apk"));
    install::save_list(
        &folder,
        &std::collections::BTreeMap::from([
            ("org.missing", String::new()),
            ("org.new", "1.0".into()),
            ("org.same", "1.0".into()),
        ]),
    )
    .unwrap();

    fake.controller
        .dispatch(Command::ScanApks(folder.clone()))
        .unwrap();
    settle(&mut fake.controller);
    let apks = fake.controller.state().apks();
    let folder_state = apks.folder().unwrap();
    assert_eq!(
        folder_state
            .found()
            .list
            .iter()
            .find(|candidate| candidate.pkg() == "org.same")
            .unwrap()
            .change,
        Change::Same
    );
    assert_eq!(
        folder_state.selected().iter().cloned().collect::<Vec<_>>(),
        ["org.new"]
    );
    assert_eq!(folder_state.found().missing(), ["org.missing"]);

    fake.controller.dispatch(Command::SaveApkSelection).unwrap();
    fake.controller
        .dispatch(Command::CloseApkSelection)
        .unwrap();
    fake.controller.dispatch(Command::ScanApks(folder)).unwrap();
    settle(&mut fake.controller);
    let folder_state = fake.controller.state().apks().folder().unwrap();
    assert_eq!(
        folder_state.selected().iter().cloned().collect::<Vec<_>>(),
        ["org.new"]
    );
    assert!(
        folder_state
            .found()
            .chosen
            .as_ref()
            .unwrap()
            .contains("org.missing")
    );
    assert!(
        folder_state
            .found()
            .chosen
            .as_ref()
            .unwrap()
            .contains("org.same")
    );
}

#[test]
#[cfg(unix)]
fn apk_install_and_send_results_stay_in_controller_state() {
    let mut fake = FakePhone::new();
    let folder = fake.root.join("packages");
    apk_fixture::Fab {
        pkg: "org.example.new",
        ..Default::default()
    }
    .write(&folder.join("new.apk"));

    fake.controller.dispatch(Command::ScanApks(folder)).unwrap();
    settle(&mut fake.controller);
    fake.controller
        .dispatch(Command::SetApkSelected {
            package: "org.example.new".into(),
            selected: true,
        })
        .unwrap();
    fake.controller.dispatch(Command::InstallApks).unwrap();
    settle(&mut fake.controller);
    match fake.controller.state().apks().operation().unwrap() {
        droiddiag_gui::controller::apks::ApkOperation::Installed {
            result: Ok(outcome),
            ..
        } => {
            assert_eq!(
                outcome
                    .done
                    .iter()
                    .map(|op| op.pkg.as_str())
                    .collect::<Vec<_>>(),
                ["org.example.new"]
            );
        }
        _ => panic!("APK install result missing"),
    }
    assert_eq!(
        fake.controller
            .state()
            .report()
            .unwrap()
            .report
            .get("org.example.new")
            .unwrap()
            .state,
        droiddiag::report::State::Active
    );
    let log = std::fs::read_to_string(fake.root.join("log")).unwrap();
    assert!(log.contains(" install -r --user 0 "));

    let folder = fake.root.join("packages-copy");
    apk_fixture::Fab {
        pkg: "org.example.copy",
        ..Default::default()
    }
    .write(&folder.join("copy.apk"));
    fake.controller.dispatch(Command::ScanApks(folder)).unwrap();
    settle(&mut fake.controller);
    fake.controller
        .dispatch(Command::SetApkSelected {
            package: "org.example.copy".into(),
            selected: true,
        })
        .unwrap();
    std::fs::write(fake.root.join("no-push"), "").unwrap();
    fake.controller.dispatch(Command::SendSelectedApks).unwrap();
    settle(&mut fake.controller);
    match fake.controller.state().apks().operation().unwrap() {
        droiddiag_gui::controller::apks::ApkOperation::Sent { results, .. } => {
            assert_eq!(results.len(), 1);
            assert!(results[0].1.is_err());
        }
        _ => panic!("APK send result missing"),
    }
    let log = std::fs::read_to_string(fake.root.join("log")).unwrap();
    assert!(
        !log.lines()
            .any(|line| line.contains("pm disable-user") || line.contains("pm uninstall"))
    );
}

#[test]
#[cfg(unix)]
fn refused_install_fallback_copies_and_send_can_stop_after_current_apk() {
    let mut fake = FakePhone::new();
    let folder = fake.root.join("packages");
    apk_fixture::Fab {
        pkg: "org.example.first",
        ..Default::default()
    }
    .write(&folder.join("first.apk"));
    apk_fixture::Fab {
        pkg: "org.example.second",
        ..Default::default()
    }
    .write(&folder.join("second.apk"));
    std::fs::write(fake.root.join("no-install"), "").unwrap();

    fake.controller
        .dispatch(Command::ScanApks(folder.clone()))
        .unwrap();
    settle(&mut fake.controller);
    fake.controller.dispatch(Command::SetAllApks(true)).unwrap();
    fake.controller.dispatch(Command::InstallApks).unwrap();
    settle(&mut fake.controller);
    match fake.controller.state().apks().operation().unwrap() {
        droiddiag_gui::controller::apks::ApkOperation::Installed {
            result: Ok(outcome),
            ..
        } => assert_eq!(outcome.refused.len(), 2),
        _ => panic!("refused installation result missing"),
    }
    assert_eq!(
        fake.controller
            .state()
            .apks()
            .refused_install_candidates()
            .len(),
        2
    );

    std::fs::remove_file(fake.root.join("no-install")).unwrap();
    fake.controller
        .dispatch(Command::SendRefusedInstallApks)
        .unwrap();
    settle(&mut fake.controller);
    match fake.controller.state().apks().operation().unwrap() {
        droiddiag_gui::controller::apks::ApkOperation::Sent { results, .. } => {
            assert!(results.iter().all(|(_, result)| result.is_ok()))
        }
        _ => panic!("refused installation copy result missing"),
    }

    std::fs::write(fake.root.join("slow-push-short"), "").unwrap();
    fake.controller.dispatch(Command::SendSelectedApks).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !fake.root.join("slow-push-active").exists() && Instant::now() < deadline {
        fake.controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        fake.root.join("slow-push-active").exists(),
        "fake ADB never entered the delayed push"
    );
    fake.controller.dispatch(Command::StopApkOperation).unwrap();
    settle(&mut fake.controller);
    match fake.controller.state().apks().operation().unwrap() {
        droiddiag_gui::controller::apks::ApkOperation::Sent { results, .. } => {
            assert_eq!(results.len(), 2);
            assert!(results.iter().all(|(_, result)| result.is_err()));
        }
        _ => panic!("stopped copy result missing"),
    }
}

#[test]
fn apk_scan_obeys_shared_job_exclusion() {
    let coordinator = JobCoordinator::default();
    let adb = Adb::find(Some(
        std::env::temp_dir().join(format!("droiddiag-no-adb-apk-{}", std::process::id())),
    ));
    let mut controller = Controller::with_coordinator(
        adb,
        Store::new(None),
        Rules::builtin(),
        false,
        coordinator.clone(),
    );
    let mut other_jobs = Jobs::<()>::with_coordinator(coordinator);
    let (release, wait) = std::sync::mpsc::channel();
    assert!(other_jobs.start(false, "other work", move |_| wait.recv().unwrap()));

    assert!(matches!(
        controller.dispatch(Command::ScanApks("apks".into())),
        Err(ControllerError::Busy)
    ));
    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while controller.busy() && Instant::now() < deadline {
        let _ = other_jobs.poll_event();
        std::thread::yield_now();
    }
    assert!(!controller.busy());
}

#[cfg(unix)]
struct FakePhone {
    root: std::path::PathBuf,
    controller: Controller,
}

#[cfg(unix)]
impl FakePhone {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;

        let nonce = NEXT_FAKE.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("droiddiag-gui-apks-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let adb_path = root.join("adb");
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../droiddiag/tests/faux-adb.sh"
            ),
            &adb_path,
        )
        .unwrap();
        std::fs::set_permissions(&adb_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (name, value) in [
            (
                "devices",
                "ABCD1234 device usb:1-1 product:ruby model:22101316G device:ruby\n",
            ),
            (
                "props",
                "ro.product.model=22101316G\nro.product.device=ruby\nro.build.version.release=14\nro.boot.flash.locked=1\nro.build.version.sdk=34\n",
            ),
            ("settings", ""),
            ("system", "com.miui.home\ncom.android.systemui\n"),
            ("user", "org.example.app com.android.vending\n"),
        ] {
            std::fs::write(root.join(name), value).unwrap();
        }
        let mut controller = Controller::new(
            Adb::find(Some(adb_path)),
            Store::new(Some(root.join("data"))),
            Rules::builtin(),
            false,
        );
        controller
            .dispatch(Command::OpenPhone("ABCD1234".into()))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while controller.state().pending() && Instant::now() < deadline {
            controller.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(controller.state().report().is_some());
        Self { root, controller }
    }
}

#[cfg(unix)]
fn settle(controller: &mut Controller) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while (controller.state().pending() || controller.busy()) && Instant::now() < deadline {
        controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        !controller.state().pending() && !controller.busy(),
        "controller job did not finish"
    );
}

#[cfg(unix)]
impl Drop for FakePhone {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}
