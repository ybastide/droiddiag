use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use droiddiag::adb::Adb;
use droiddiag::lang;
use droiddiag::rules::{Choices, Rules};
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;
use droiddiag_gui::controller::{Command, Controller, ControllerError};

static LANGUAGE_LOCK: Mutex<()> = Mutex::new(());
static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

fn temp_store() -> (std::path::PathBuf, Store) {
    let nonce = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "droiddiag-gui-settings-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let store = Store::new(Some(root.clone()));
    (root, store)
}

fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.system.insert("com.android.systemui".into());
    snapshot
}

fn offline_controller(root: &std::path::Path, store: Store) -> (Controller, std::path::PathBuf) {
    let file = root.join("snapshot.txt");
    std::fs::write(&file, snapshot().to_text()).unwrap();
    let controller = Controller::new(Adb::find(None), store, Rules::builtin(), false);
    (controller, file)
}

fn save_copy(folder: &droiddiag::store::Folder, package: &str) -> std::path::PathBuf {
    let dir = folder.dir.join("apk").join(package);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("base.apk"), "fake apk bytes").unwrap();
    std::fs::write(
        dir.join("copie.txt"),
        format!("{} base.apk\n", "0".repeat(64)),
    )
    .unwrap();
    dir
}

#[test]
fn journal_purge_requires_confirmation_and_preserves_choices() {
    let (root, store) = temp_store();
    let folder = store.phone(&snapshot(), "ABCD1234");
    folder
        .save_choices(&Choices::parse("org.example.keep").unwrap())
        .unwrap();
    let (journal, mut file) = folder.new_journal("20261226-010203").unwrap();
    std::io::Write::write_all(
        &mut file,
        b"serial ABCD1234\ntry uninstall org.example.app\n",
    )
    .unwrap();
    drop(file);

    let mut controller = Controller::new(Adb::find(None), store, Rules::builtin(), false);
    assert!(matches!(
        controller.dispatch(Command::RequestPurge(true)),
        Err(ControllerError::Failed(_))
    ));
    controller.dispatch(Command::SetPurgeAll(true)).unwrap();
    controller.dispatch(Command::RequestPurge(true)).unwrap();
    assert_eq!(
        controller.state().settings().purge_confirmation(),
        Some(true)
    );
    controller.dispatch(Command::ConfirmPurge(true)).unwrap();

    assert!(!journal.exists());
    assert_eq!(
        folder.choices().unwrap(),
        Choices::parse("org.example.keep").unwrap()
    );
    assert!(controller.state().settings().journal_all().is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn report_change_invalidates_pending_cleanup_confirmations() {
    let (root, store) = temp_store();
    let folder = store.phone(&snapshot(), "ABCD1234");
    let (journal, _) = folder.new_journal("20261226-010203").unwrap();
    let saved = save_copy(&folder, "org.example.saved");
    let (mut controller, report_path) = offline_controller(&root, store);
    controller.dispatch(Command::RequestPurge(true)).unwrap();
    controller
        .dispatch(Command::RequestDeleteCopies(true))
        .unwrap();
    controller
        .dispatch(Command::OpenSnapshot(report_path))
        .unwrap();

    assert_eq!(controller.state().settings().purge_confirmation(), None);
    assert_eq!(controller.state().settings().copies_confirmation(), None);
    let revision = controller.state().report_revision();
    assert!(matches!(
        controller.dispatch(Command::ConfirmPurge(true)),
        Err(ControllerError::Failed(_))
    ));
    assert!(matches!(
        controller.dispatch(Command::ConfirmDeleteCopies(true)),
        Err(ControllerError::Failed(_))
    ));
    assert_eq!(controller.state().report_revision(), revision);
    assert!(journal.exists());
    assert!(saved.exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn apk_copy_deletion_requires_confirmation_and_refreshes_inventory() {
    let (root, store) = temp_store();
    let folder = store.phone(&snapshot(), "ABCD1234");
    let saved = save_copy(&folder, "org.example.saved");
    let mut controller = Controller::new(Adb::find(None), store, Rules::builtin(), false);
    assert_eq!(controller.state().settings().copies().len(), 1);
    controller
        .dispatch(Command::RequestDeleteCopies(true))
        .unwrap();
    assert!(saved.exists());
    controller
        .dispatch(Command::ConfirmDeleteCopies(true))
        .unwrap();
    assert!(!saved.exists());
    assert!(controller.state().settings().copies().is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn cleanup_result_counts_are_grammatical_in_both_languages() {
    let _guard: MutexGuard<'_, ()> = LANGUAGE_LOCK.lock().unwrap();
    struct RestoreLanguage(bool);
    impl Drop for RestoreLanguage {
        fn drop(&mut self) {
            lang::set(self.0);
        }
    }
    let restore = RestoreLanguage(lang::english());

    for (english, count) in [(true, 1), (true, 2), (false, 1), (false, 2)] {
        lang::set(english);
        let (root, store) = temp_store();
        let folder = store.phone(&snapshot(), "ABCD1234");
        for index in 0..count {
            let (_, journal) = folder
                .new_journal(&format!("20261226-01020{index}"))
                .unwrap();
            drop(journal);
            save_copy(&folder, &format!("org.example.copy{index}"));
        }

        let mut controller = Controller::new(Adb::find(None), store, Rules::builtin(), false);
        controller.dispatch(Command::SetPurgeAll(true)).unwrap();
        controller.dispatch(Command::RequestPurge(true)).unwrap();
        controller.dispatch(Command::ConfirmPurge(true)).unwrap();
        assert_eq!(
            controller.state().settings().status(),
            Some(if english {
                if count == 1 {
                    "1 file deleted"
                } else {
                    "2 files deleted"
                }
            } else if count == 1 {
                "1 fichier effacé"
            } else {
                "2 fichiers effacés"
            })
        );

        controller
            .dispatch(Command::RequestDeleteCopies(true))
            .unwrap();
        controller
            .dispatch(Command::ConfirmDeleteCopies(true))
            .unwrap();
        assert_eq!(
            controller.state().settings().status(),
            Some(if english {
                if count == 1 {
                    "1 saved APK copy deleted"
                } else {
                    "2 saved APK copies deleted"
                }
            } else if count == 1 {
                "1 copie d'APK effacée"
            } else {
                "2 copies d'APK effacées"
            })
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    drop(restore);
}

#[test]
fn language_change_persists_and_rebuilds_the_current_report() {
    let _guard: MutexGuard<'_, ()> = LANGUAGE_LOCK.lock().unwrap();
    let previous = lang::english();
    let (root, store) = temp_store();
    let (mut controller, report_path) = offline_controller(&root, store);
    controller
        .dispatch(Command::OpenSnapshot(report_path))
        .unwrap();
    let revision = controller.state().report_revision();
    let next = !previous;
    controller.dispatch(Command::SetLanguage(next)).unwrap();

    assert_eq!(lang::english(), next);
    assert_eq!(
        std::fs::read_to_string(root.join("reglages.conf")).unwrap(),
        format!("lang={}\n", if next { "en" } else { "fr" })
    );
    assert!(controller.state().report().is_some());
    assert!(controller.state().report_revision() > revision);
    assert!(controller.state().settings().status().is_some());
    lang::set(previous);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn unneeded_copy_cleanup_is_unavailable_without_a_live_phone() {
    let (root, store) = temp_store();
    let folder = store.phone(&snapshot(), "ABCD1234");
    let _ = save_copy(&folder, "org.example.saved");
    let mut controller = Controller::new(Adb::find(None), store, Rules::builtin(), false);
    assert!(matches!(
        controller.dispatch(Command::RequestDeleteCopies(false)),
        Err(ControllerError::Failed(_))
    ));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[cfg(unix)]
fn unneeded_copy_cleanup_only_removes_copies_for_active_packages() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let (root, store) = temp_store();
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
    let mut controller = Controller::new(Adb::find(Some(adb_path)), store, Rules::builtin(), false);
    controller
        .dispatch(Command::OpenPhone("ABCD1234".into()))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while (controller.state().pending() || controller.busy()) && Instant::now() < deadline {
        controller.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(controller.state().report().unwrap().phone.is_some());

    let report_folder = controller.state().report().unwrap().folder.clone();
    let active_copy = save_copy(&report_folder, "org.example.app");
    let unknown_copy = save_copy(&report_folder, "org.example.notinreport");
    controller.dispatch(Command::RebuildReport).unwrap();
    assert_eq!(controller.state().settings().unneeded_copies().len(), 1);
    assert_eq!(
        controller.state().settings().unneeded_copies()[0].pkg,
        "org.example.app"
    );

    controller
        .dispatch(Command::RequestDeleteCopies(false))
        .unwrap();
    assert_eq!(
        controller.state().settings().copies_confirmation(),
        Some(false)
    );
    controller
        .dispatch(Command::ConfirmDeleteCopies(false))
        .unwrap();

    assert!(!active_copy.exists());
    assert!(unknown_copy.exists());
    assert_eq!(controller.state().settings().copies().len(), 1);
    std::fs::remove_dir_all(root).unwrap();
}
