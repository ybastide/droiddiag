//! Lecture d'APK, comparaison et installation par lot sur un faux téléphone.
#![cfg(unix)]
mod commun;
use commun::Fake;
use commun::apk::{Fab, hash};
use droiddiag::action::{self, Event, Kind, Outcome, last_undo};
use droiddiag::install::{self, Candidate, Change, Found, look, save_list};
use droiddiag::pack;
use droiddiag::report::State;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static GO: AtomicBool = AtomicBool::new(false);

fn see(f: &Fake, dir: &PathBuf) -> Found {
    look(&f.phone(), &f.read("").0.snap, dir, &mut |_| {}).unwrap()
}

fn put(f: &Fake, l: &[Candidate]) -> Outcome {
    let (r, d) = f.read("");
    install::apply(&f.phone(), &r.snap, &d, l, &GO, &mut |_| {}).unwrap()
}

fn get<'a>(l: &'a Found, p: &str) -> &'a Candidate {
    l.list.iter().find(|c| c.pkg() == p).unwrap_or_else(|| panic!("{p} absent"))
}

#[test]
fn lecture_d_un_dossier() {
    let f = Fake::new("lecture");
    let d = f.dir.join("Mes APK d'été");
    Fab { pkg: "org.un", code: 7, ..Fab::default() }.write(&d.join("un 7.apk"));
    Fab { pkg: "org.un", code: 6, ..Fab::default() }.write(&d.join("un 6.apk"));
    Fab { pkg: "org.lot", ..Fab::default() }.write(&d.join("lot/base.apk"));
    Fab { pkg: "org.lot", split: "config.fr", ..Fab::default() }.write(&d.join("lot/fr.apk"));
    Fab { pkg: "org.seul", split: "config.fr", ..Fab::default() }.write(&d.join("seul.apk"));
    Fab { pkg: "org.nu", cert: "", ..Fab::default() }.write(&d.join("nu.apk"));
    std::fs::write(d.join("abime.APK"), "PK pas un zip").unwrap();
    std::fs::write(d.join("groupe.xapk"), "PK").unwrap();
    std::fs::write(d.join("notes.txt"), "rien").unwrap();
    let s = pack::scan(&d, &mut |_| {}).unwrap();
    let l: Vec<(&str, u64, usize)> = s.apps.iter().map(|a| (a.base().pkg.as_str(), a.base().code, a.parts.len())).collect();
    assert_eq!(l, [("org.lot", 1, 2), ("org.un", 7, 1)]);
    assert_eq!(s.apps[1].base().version, "7.0");
    let mut why: Vec<String> = s.skipped.iter().map(|(p, _)| p.file_name().unwrap().to_str().unwrap().into()).collect();
    why.sort();
    assert_eq!(why, ["abime.APK", "groupe.xapk", "nu.apk", "seul.apk", "un 6.apk"]);
}

/// Un fichier coupé ou abîmé, à n'importe quel endroit, ne fait jamais planter la lecture.
#[test]
fn fichiers_pieges() {
    let f = Fake::new("pieges");
    let p = f.dir.join("a.apk");
    Fab { abi: "arm64-v8a", split: "x", ..Fab::default() }.write(&p);
    let good = std::fs::read(&p).unwrap();
    for i in 0..good.len() {
        for v in [0u8, 0x7f, 0xff] {
            let mut b = good.clone();
            b[i] = v;
            std::fs::write(&p, &b).unwrap();
            let _ = pack::read(&p);
        }
        std::fs::write(&p, &good[..i]).unwrap();
        assert!(pack::read(&p).is_err());
    }
}

#[test]
fn comparaison_et_avertissements() {
    let f = Fake::new("comparaison");
    let (a, b) = (hash("certificat A"), hash("certificat B"));
    f.put("user", "org.vieux null\norg.pareil null\norg.recent null\norg.autre null\n");
    f.put("apps", &format!("org.vieux 1 {a}\norg.pareil 5 {a}\norg.recent 9 {a}\norg.autre 1 {b}\norg.donnees 1 {b}\n"));
    let d = f.dir.join("lot");
    for p in ["org.neuf", "org.vieux", "org.pareil", "org.recent", "org.autre", "org.donnees"] {
        Fab { pkg: p, code: 5, ..Fab::default() }.write(&d.join(format!("{p}.apk")));
    }
    Fab { pkg: "org.intel", abi: "x86", ..Fab::default() }.write(&d.join("intel.apk"));
    Fab { pkg: "org.futur", sdk: (99, 99), ..Fab::default() }.write(&d.join("futur.apk"));
    Fab { pkg: "org.ancien", sdk: (9, 19), ..Fab::default() }.write(&d.join("ancien.apk"));
    // morceaux par processeur : celui de l'autre processeur est laissé de côté
    Fab { pkg: "org.lot", ..Fab::default() }.write(&d.join("lot/base.apk"));
    Fab { pkg: "org.lot", split: "config.arm64_v8a", abi: "arm64-v8a", ..Fab::default() }.write(&d.join("lot/arm.apk"));
    Fab { pkg: "org.lot", split: "config.x86", abi: "x86", ..Fab::default() }.write(&d.join("lot/x86.apk"));
    let l = see(&f, &d);
    for (p, c, note) in [
        ("org.neuf", Change::New, ""),
        ("org.vieux", Change::Update, ""),
        ("org.pareil", Change::Same, ""),
        ("org.recent", Change::Older, "plus ancienne"),
        ("org.autre", Change::Update, "différente de celle de l'appli"),
        ("org.donnees", Change::New, "différente de celle des données"),
        ("org.intel", Change::New, "processeur"),
        ("org.futur", Change::New, "plus récent"),
        ("org.ancien", Change::New, "ancien"),
        ("org.lot", Change::New, ""),
    ] {
        let x = get(&l, p);
        assert_eq!(x.change, c, "{p}");
        let t = x.notes.join(" ");
        assert!(if note.is_empty() { t.is_empty() } else { t.contains(note) }, "{p} : {t}");
    }
    assert_eq!(get(&l, "org.lot").app.parts.len(), 2);
    assert_eq!(get(&l, "org.vieux").versions(), "1.0 → 5.0");
    assert!(!f.log().contains("install "), "lire ne modifie rien");
}

#[test]
fn installation_puis_retour() {
    let f = Fake::new("pose");
    let a = hash("certificat A");
    f.put("user", "org.vieux null\norg.autre null\n");
    f.put("apps", &format!("org.vieux 1 {a}\norg.autre 1 {}\n", hash("certificat B")));
    let d = f.dir.join("lot");
    for p in ["org.neuf", "org.vieux", "org.autre"] {
        Fab { pkg: p, code: 5, ..Fab::default() }.write(&d.join(format!("{p}.apk")));
    }
    Fab { pkg: "org.lot", ..Fab::default() }.write(&d.join("lot/base.apk"));
    Fab { pkg: "org.lot", split: "config.fr", ..Fab::default() }.write(&d.join("lot/fr.apk"));
    let o = put(&f, &see(&f, &d).list);
    let done: Vec<&str> = o.done.iter().map(|x| x.pkg.as_str()).collect();
    assert_eq!(done, ["org.lot", "org.neuf", "org.vieux"], "{:?}", o.refused);
    assert!(o.refused.len() == 1 && o.refused[0].1.contains("signature différente"), "{:?}", o.refused);
    assert!(f.log().contains("install-multiple -r --user 0"));
    assert_eq!(get(&see(&f, &d), "org.vieux").change, Change::Same);

    // une purge prudente garde ce journal : il sert encore
    let (r, folder) = f.read("");
    assert!(!folder.old_logs(false).contains(&o.journal));
    // le retour retire les nouvelles, pas la mise à jour
    let (_, ops) = last_undo(&folder, "ABCD1234", &r).unwrap();
    let l: Vec<(&str, Kind)> = ops.iter().map(|x| (x.pkg.as_str(), x.kind)).collect();
    assert_eq!(l, [("org.lot", Kind::Uninstall), ("org.neuf", Kind::Uninstall)]);
    let back = action::apply(&f.phone(), &r, &folder, &ops, true, &GO, &mut |_| {}).unwrap();
    assert_eq!(back.done.len(), 2, "{:?}", back.refused);
    let (r, folder) = f.read("");
    assert!(r.get("org.neuf").is_none_or(|i| i.state == State::Removed));
    assert!(r.get("org.vieux").is_some());
    assert!(folder.old_logs(false).contains(&o.journal));
}

#[test]
fn refus_du_cable_et_arret() {
    let f = Fake::new("cable");
    let d = f.dir.join("lot");
    for p in ["org.a", "org.b"] {
        Fab { pkg: p, ..Fab::default() }.write(&d.join(format!("Appli été ({p}).apk")));
    }
    f.put("no-install", "");
    let l = see(&f, &d).list;
    let o = put(&f, &l);
    assert!(o.done.is_empty() && o.refused.iter().all(|(_, e)| install::cable_refused(e) && e.contains("Installer via USB")));
    // reste la copie dans les téléchargements, sous un nom sans surprise
    let s = l[0].app.to_saved().unwrap();
    let sent = droiddiag::apk::send(&f.phone(), &s, &GO, &mut |_| {}).unwrap();
    assert_eq!(sent.name, "droiddiag-org.a.apk");
    assert!(f.dir.join("apks/sdcard/Download/droiddiag-org.a.apk").exists());
    std::fs::remove_file(f.dir.join("no-install")).unwrap();

    let stop = AtomicBool::new(false);
    let (r, folder) = f.read("");
    let o = install::apply(&f.phone(), &r.snap, &folder, &l, &stop, &mut |e| {
        if let Event::End { .. } = e {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(o.done.len() == 1 && o.stopped.is_some());
}

#[test]
fn selection_rejouable() {
    let f = Fake::new("selection");
    let d = f.dir.join("lot");
    for p in ["org.a", "org.b"] {
        Fab { pkg: p, ..Fab::default() }.write(&d.join(format!("{p}.apk")));
    }
    assert_eq!(see(&f, &d).chosen, None);
    for l in [BTreeMap::from([("org.a", "1.0".to_string())]), BTreeMap::from([("org.b", "1.0".to_string()), ("org.c", String::new())])] {
        save_list(&d, &l).unwrap();
        let s = see(&f, &d);
        assert_eq!(s.chosen.clone().unwrap().iter().map(String::as_str).collect::<Vec<_>>(), l.keys().copied().collect::<Vec<_>>());
        assert_eq!(s.missing(), if l.contains_key("org.c") { vec!["org.c"] } else { vec![] });
    }
}
