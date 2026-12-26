use droiddiag::adb::{Adb, Device};
use droiddiag_gui::controller::device::{AutoOpen, Discovery, discover, read_phone};

#[test]
fn discovery_tracks_startup_devices_errors_and_retry() {
    let mut discovery = Discovery::new(true);
    assert!(discovery.begin());
    assert!(!discovery.should_retry());
    let phone = Device { serial: "phone".into(), model: "model".into(), ready: Ok(()) };
    assert_eq!(discovery.complete(Ok(vec![phone.clone()])).unwrap(), Some("phone".into()));
    assert_eq!(discovery.devices().len(), 1);
    assert!(!discovery.begin());
    assert_eq!(discovery.complete(Ok(vec![phone])).unwrap(), None);
    assert_eq!(discovery.complete(Err("adb failed".into())), Err("adb failed".into()));
    assert!(discovery.devices().is_empty());
    assert!(discovery.begin());
    discovery.disable_auto_open();
    discovery.reset();
    assert!(discovery.begin());
}

#[test]
fn auto_open_waits_for_one_ready_device_and_only_opens_once() {
    let mut auto = AutoOpen::new(true);
    let ready = Device { serial: "phone".into(), model: "model".into(), ready: Ok(()) };
    let unavailable = Device { ready: Err("unauthorized".into()), ..ready.clone() };
    assert_eq!(auto.choose(&[]), None);
    assert_eq!(auto.choose(&[unavailable]), None);
    assert_eq!(auto.choose(&[ready.clone(), ready.clone()]), None);
    assert_eq!(auto.choose(std::slice::from_ref(&ready)), Some("phone".into()));
    assert_eq!(auto.choose(&[ready]), None);
}

#[test]
fn auto_open_can_be_disabled_for_offline_or_closed_reports() {
    let ready = Device { serial: "phone".into(), model: "model".into(), ready: Ok(()) };
    let mut offline = AutoOpen::new(false);
    assert_eq!(offline.choose(std::slice::from_ref(&ready)), None);
    let mut closed = AutoOpen::new(true);
    closed.disable();
    assert_eq!(closed.choose(&[ready]), None);
}

#[test]
fn missing_adb_errors_are_reported_for_discovery_and_read() {
    let path = std::env::temp_dir().join(format!("droiddiag-missing-adb-{}", std::process::id()));
    let adb = Adb::find(Some(path));
    assert!(discover(&adb, true).is_err());
    assert!(discover(&adb, false).is_err());
    assert!(read_phone(&adb, "serial", &mut |_| {}).is_err());
}

#[cfg(unix)]
#[test]
fn fake_phone_discovery_and_read_do_not_mutate_packages() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("droiddiag-gui-device-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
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
    let adb = Adb::find(Some(adb_path));
    let devices = discover(&adb, true).unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(AutoOpen::new(true).choose(&devices).as_deref(), Some("ABCD1234"));
    let (phone, snapshot) = read_phone(&adb, "ABCD1234", &mut |_| {}).unwrap();
    assert_eq!(phone.serial, "ABCD1234");
    assert!(snapshot.system.contains("com.miui.home"));
    let log = std::fs::read_to_string(dir.join("log")).unwrap();
    assert!(!log.lines().any(|line| ["pm disable-user", "pm enable", "pm uninstall", " install", " push"].iter().any(|command| line.contains(command))));
    std::fs::remove_dir_all(dir).unwrap();
}