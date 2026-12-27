//! Lecture, désactivation, retrait et retour arrière sur un faux téléphone.
#![cfg(unix)]
mod commun;
use commun::Fake;
use droiddiag::action::{Event, Kind, count_text, Op, apply, select, last_undo, select_best, undo};
use droiddiag::report::{Group, Report, Risk, State, View};
use std::sync::atomic::AtomicBool;

static GO: AtomicBool = AtomicBool::new(false);

fn op(kind: Kind, pkg: &str) -> Op {
    Op::new(kind, pkg)
}

fn names(ops: &[Op]) -> Vec<&str> {
    ops.iter().map(|o| o.pkg.as_str()).collect()
}

#[test]
fn lire_ne_modifie_rien() {
    let f = Fake::new("lecture");
    let (r, _) = f.read("");
    assert_eq!(r.get("com.miui.analytics").unwrap().group, Group::First);
    assert_eq!(r.get("org.pyclip3").unwrap().group, Group::Manual);
    assert_eq!(r.get("com.google.android.apps.messaging").unwrap().roles, ["SMS"]);
    assert_eq!(r.snap.gaps, Vec::<String>::new());
    for mot in ["disable", "enable ", "uninstall", "install-existing", " put ", "pm clear"] {
        assert!(!f.log().contains(mot), "{mot}");
    }
}

#[test]
fn aller_retour_complet() {
    let f = Fake::new("retour");
    let (r, d) = f.read("");
    let avant = r.snap.clone();
    let ops = select(&r, "lot1", Kind::Disable, false).unwrap();
    assert_eq!(names(&ops), ["com.miui.analytics", "com.miui.msa.global", "com.opera.preinstall"]);
    f.put("refuse", "com.miui.msa.global\n");
    let o = apply(&f.phone(), &r, &d, &ops, false, &GO, &mut |_| {}).unwrap();
    assert_eq!((o.done.len(), o.refused.len()), (2, 1));
    assert!(o.refused[0].1.contains("interdit par le fabricant"));

    // le refus est retenu : les applis système seront retirées, les autres désactivées
    assert_eq!(select_best(&r, "com.miui.daemon", false).unwrap(), [op(Kind::Disable, "com.miui.daemon")]);
    let (r, _) = f.read("");
    assert!(d.locked() && r.locked);
    assert_eq!(select_best(&r, "com.miui.daemon", false).unwrap(), [op(Kind::Uninstall, "com.miui.daemon")]);
    assert_eq!(r.best(r.get("com.opera.preinstall").unwrap()), Kind::Disable);
    assert_eq!(r.get("com.miui.analytics").unwrap().state, State::Disabled);
    // le refus se contourne par un retrait, réversible lui aussi
    let o2 = apply(&f.phone(), &r, &d, &select(&r, "com.miui.msa.global", Kind::Uninstall, false).unwrap(), false, &GO, &mut |_| {}).unwrap();
    assert_eq!(o2.done.len(), 1);
    assert!(f.log().contains("pm uninstall -k --user 0 com.miui.msa.global"));

    // sans précision, c'est la dernière action encore annulable
    assert_eq!(last_undo(&d, "ABCD1234", &f.read("").0).unwrap().0, o2.journal);

    for j in [&o2.journal, &o.journal] {
        let (r, _) = f.read("");
        let back = undo(j, "ABCD1234", &r).unwrap();
        assert!(!back.is_empty());
        assert!(apply(&f.phone(), &r, &d, &back, false, &GO, &mut |_| {}).unwrap().refused.is_empty());
    }
    let (r, _) = f.read("");
    assert_eq!(r.snap, avant);
    assert!(last_undo(&d, "ABCD1234", &r).is_none());
    assert_eq!(d.journals().len(), 4);
    assert!(undo(&o.journal, "AUTRE", &r).is_err());
}

#[test]
fn telephone_perdu_en_route() {
    let f = Fake::new("perdu");
    let (r, d) = f.read("");
    f.put("lose-after", "com.miui.msa.global\n");
    let ops = select(&r, "lot1", Kind::Disable, false).unwrap();
    let o = apply(&f.phone(), &r, &d, &ops, false, &GO, &mut |_| {}).unwrap();
    assert!(o.stopped.unwrap().contains("téléphone perdu"));
    std::fs::remove_file(f.dir.join("lost")).unwrap();
    // l'action dont on ignore la fin est annulable aussi
    let (r, _) = f.read("");
    assert_eq!(names(&undo(&o.journal, "ABCD1234", &r).unwrap()), ["com.miui.analytics", "com.miui.msa.global"]);
}

#[test]
fn l_outil_previent_l_utilisateur_decide() {
    let f = Fake::new("decide");
    let (r, d) = f.read("com.miui.player\n");
    let risk = |p: &str| r.get(p).unwrap().risk();
    // tout ce qui est en service peut être enlevé, avec l'avertissement qui convient
    for p in ["com.google.android.apps.messaging", "com.miui.player", "net.bnpparibas.mescomptes", "com.whatsapp", "com.longcheertel.cit"] {
        assert!(select(&r, p, Kind::Disable, false).is_ok(), "{p}");
    }
    assert!(matches!(risk("com.google.android.apps.messaging"), Risk::Warn(_)));
    assert!(matches!(risk("net.bnpparibas.mescomptes"), Risk::Warn(_)));
    assert_eq!(risk("com.longcheertel.cit"), Risk::None);
    // garder : hors des lots, mais jamais bloquant
    assert!(!names(&select(&r, "lot2", Kind::Disable, false).unwrap()).contains(&"com.miui.player"));
    // dangereuses : seulement déverrouillées, et seules
    for p in ["com.miui.home", "com.android.systemui"] {
        assert!(risk(p).danger());
        assert!(select(&r, p, Kind::Disable, false).unwrap_err().contains("déverrouiller"), "{p}");
        assert!(select(&r, p, Kind::Disable, true).is_ok(), "{p}");
    }
    let forced = Op { forced: true, ..op(Kind::Uninstall, "com.miui.home") };
    let n = f.log().len();
    for l in [vec![forced.clone(), op(Kind::Disable, "com.miui.analytics")], vec![op(Kind::Disable, "com.miui.analytics"), op(Kind::Disable, "com.miui.home")]] {
        assert!(apply(&f.phone(), &r, &d, &l, false, &GO, &mut |_| {}).is_err());
    }
    assert!(!f.log()[n..].contains("disable") && !f.log()[n..].contains("uninstall"));
    let o = apply(&f.phone(), &r, &d, &[forced], false, &GO, &mut |_| {}).unwrap();
    assert_eq!(o.done.len(), 1);
    // et elle se remet
    let back = undo(&o.journal, "ABCD1234", &f.read("").0).unwrap();
    assert_eq!(names(&back), ["com.miui.home"]);
    // seuls des faits empêchent d'agir
    assert!(select(&r, "com.google.android.devicelockcontroller", Kind::Disable, false).is_err()); // déjà désactivée
    assert!(select(&r, "absent.du.telephone", Kind::Disable, true).is_err());
    assert!(r.get("com.google.android.devicelockcontroller").unwrap().restore_note().is_some());
    // une appli changée depuis la lecture : il faut relire
    f.put("disabled", "com.miui.analytics\n");
    assert!(apply(&f.phone(), &r, &d, &[op(Kind::Disable, "com.miui.analytics")], false, &GO, &mut |_| {}).unwrap_err().contains("relire"));
}

#[test]
fn purge_des_journaux() {
    let f = Fake::new("purge");
    f.put("refuse", "com.miui.msa.global\n");
    let go = |p: &str, k| {
        let (r, d) = f.read("");
        apply(&f.phone(), &r, &d, &[op(k, p)], false, &GO, &mut |_| {}).unwrap();
        d
    };
    let d = go("com.miui.msa.global", Kind::Disable); // refusée
    go("com.miui.analytics", Kind::Disable);
    go("com.miui.analytics", Kind::Restore);
    go("com.miui.daemon", Kind::Disable); // reste désactivée
    std::fs::write(d.dir.join("rapport-001.txt"), "").unwrap();
    std::fs::write(d.dir.join("choix.txt"), "").unwrap();
    assert_eq!(d.purge(false).unwrap(), 6);
    let (r, _) = f.read("");
    assert_eq!(d.journals().len(), 1);
    assert_eq!(names(&last_undo(&d, "ABCD1234", &r).unwrap().1), ["com.miui.daemon"]);
    assert_eq!(d.purge(true).unwrap(), 2);
    assert!(last_undo(&d, "ABCD1234", &r).is_none());
    // ce que les journaux ont appris reste connu, et le reste du dossier est intact
    assert!(d.locked() && d.used());
    assert!(d.dir.join("rapport-001.txt").exists() && d.dir.join("choix.txt").exists());
    assert_eq!(d.purge(true).unwrap(), 0);
}

#[test]
fn arret_demande() {
    let f = Fake::new("arret");
    let (r, d) = f.read("");
    let o = apply(&f.phone(), &r, &d, &select(&r, "lot1", Kind::Disable, false).unwrap(), false, &AtomicBool::new(true), &mut |_| {}).unwrap();
    assert!(o.done.is_empty() && o.stopped.is_some());
}

#[test]
fn choix_du_telephone() {
    let f = Fake::new("choix");
    f.put("devices", "");
    assert!(f.adb().pick(None).unwrap_err().contains("aucun téléphone"));
    f.put("devices", "A unauthorized usb:1\n");
    assert!(f.adb().pick(None).unwrap_err().contains("autorisé"));
    f.put("devices", "A no permissions (missing udev rules?); see [http://x] usb:1\n");
    assert!(f.adb().pick(None).unwrap_err().contains("platform-tools-common"));
    f.put("devices", "A device model:Un\nB device model:Deux\n");
    assert!(f.adb().pick(None).is_err());
    assert_eq!(f.adb().pick(Some("B")).unwrap().serial, "B");
    let absent = droiddiag::adb::Adb::find(Some(f.dir.join("rien")));
    assert!(absent.start().unwrap_err().contains("introuvable"));
}

#[test]
fn dossier_du_telephone() {
    let f = Fake::new("dossier");
    let (r, d) = f.read("");
    assert!(d.dir.ends_with("ruby-1234"));
    let t = r.to_text(View::All);
    assert!(d.save_report(&t).unwrap().ends_with("rapport-001.txt"));
    std::fs::write(d.dir.join("rapport-007.txt"), "").unwrap();
    assert!(d.save_report(&t).unwrap().ends_with("rapport-008.txt"));
    // choix du modèle, puis choix propres au téléphone
    std::fs::write(d.dir.parent().unwrap().join("choix-ruby.txt"), "com.google.*  # tout Google\n").unwrap();
    let mut c = d.choices().unwrap();
    assert!(c.keeps("com.google.android.gm"));
    c.set("com.google.android.gm", false);
    c.set("com.miui.player", true);
    d.save_choices(&c).unwrap();
    let c = d.choices().unwrap();
    assert!(!c.keeps("com.google.android.gm") && c.keeps("com.google.android.youtube") && c.keeps("com.miui.player"));
}

#[test]
fn emplacement_des_donnees() {
    use droiddiag::store::locate;
    let f = Fake::new("lieu");
    let (exe, conf, home) = (f.dir.join("exe"), f.dir.join("home/.config"), f.dir.join("home"));
    std::fs::create_dir_all(&exe).unwrap();
    let at = |e: &std::path::Path| locate(Some(e), Some(&conf), Some(&home));
    assert_eq!(at(&exe), exe); // portable
    assert_eq!(std::fs::read_dir(&exe).unwrap().count(), 0, "l'essai d'écriture ne laisse rien");
    assert_eq!(at("/usr/bin".as_ref()), conf.join("droiddiag")); // installé, même en root
    assert_eq!(at("/dossier/absent".as_ref()), conf.join("droiddiag")); // pas inscriptible
    // emplacements de la 0.4
    std::fs::create_dir_all(home.join("droiddiag")).unwrap();
    assert_eq!(at("/usr/bin".as_ref()), home.join("droiddiag"));
    std::fs::create_dir_all(conf.join("droiddiag")).unwrap();
    assert_eq!(at("/usr/bin".as_ref()), conf.join("droiddiag"));
    std::fs::create_dir_all(exe.join("droiddiag-data")).unwrap();
    assert_eq!(at(&exe), exe.join("droiddiag-data"));
}

#[test]
fn refus_puis_retrait_automatique() {
    let f = Fake::new("auto");
    f.put("refuse", &std::fs::read_to_string(f.dir.join("system")).unwrap());
    let (r, d) = f.read("");
    let ops = select(&r, "lot1", Kind::Disable, false).unwrap();
    let mut seen = Vec::new();
    let o = apply(&f.phone(), &r, &d, &ops, true, &GO, &mut |e| if let Event::End { op, result } = e { seen.push((op.kind, result.is_ok())) }).unwrap();
    assert_eq!(count_text(&o), "1 appli désactivée, 2 applis retirées, aucun échec");
    assert_eq!(seen, [(Kind::Uninstall, true), (Kind::Uninstall, true), (Kind::Disable, true)]);
    // un seul essai refusé : la suite va droit au retrait
    assert_eq!(f.log().matches("disable-user --user 0 com.miui").count(), 1);
    assert!(d.locked());
    let (r, _) = f.read("");
    let back = undo(&o.journal, "ABCD1234", &r).unwrap();
    assert_eq!(back.len(), 3);
    assert_eq!(count_text(&apply(&f.phone(), &r, &d, &back, true, &GO, &mut |_| {}).unwrap()), "3 applis remises, aucun échec");
}

#[test]
fn appli_ordinaire_retiree_puis_remise() {
    let f = Fake::new("ordinaire");
    let (r, d) = f.read("");
    let avant = r.snap.clone();
    let go = |ops: &[Op]| apply(&f.phone(), &f.read("").0, &d, ops, true, &GO, &mut |_| {}).unwrap();
    let rm = op(Kind::Uninstall, "com.whatsapp");
    let o = go(std::slice::from_ref(&rm));
    assert_eq!(o.done.len(), 1, "{:?}", o.refused);
    assert!(f.log().contains("pm uninstall -k --user 0 com.whatsapp"), "données gardées");
    let copy = &droiddiag::apk::saved(&d)[0];
    assert_eq!((copy.pkg.as_str(), copy.files.len()), ("com.whatsapp", 2));
    // le téléphone ne la cite plus, la copie la rappelle
    let (r, _) = f.read("");
    let i = r.get("com.whatsapp").unwrap();
    assert!(i.state == State::Removed && i.group == Group::Off && i.can_restore().is_ok());
    // téléphone qui refuse l'installation : le réglage à activer est dit, la copie reste
    f.put("no-install", "");
    let back = undo(&o.journal, "ABCD1234", &r).unwrap();
    assert!(go(&back).refused[0].1.contains("Installer via USB"));
    std::fs::remove_file(f.dir.join("no-install")).unwrap();
    assert_eq!(go(&back).done.len(), 1);
    assert!(f.log().contains("install-multiple -r --user 0"));
    assert_eq!(f.read("").0.snap, avant);

    // copie abîmée après coup : pas d'installation
    let o = go(&[rm]);
    std::fs::write(copy.dir.join("base.apk"), "autre").unwrap();
    assert!(go(&undo(&o.journal, "ABCD1234", &f.read("").0).unwrap()).refused[0].1.contains("abîmée"));
}

#[test]
fn pas_de_copie_pas_de_retrait() {
    let f = Fake::new("sanscopie");
    let (r, d) = f.read("");
    let run = |ops: &[Op], stop: &AtomicBool| apply(&f.phone(), &r, &d, ops, true, stop, &mut |_| {}).unwrap();
    let rm = op(Kind::Uninstall, "com.whatsapp");
    for panne in ["no-pull", "bad-pull"] {
        f.put(panne, "");
        let o = run(std::slice::from_ref(&rm), &GO);
        assert_eq!((o.done.len(), o.uncopied.len()), (0, 1), "{panne}");
        std::fs::remove_file(f.dir.join(panne)).unwrap();
    }
    assert!(!f.log().contains("pm uninstall"));
    assert!(droiddiag::apk::saved(&d).is_empty());
    assert_eq!(std::fs::read_dir(d.dir.join("apk")).unwrap().count(), 0, "rien d'incomplet ne traîne");
    // l'utilisateur passe outre : sans copie, et avec les données
    let o = run(&[Op { bare: true, wipe: true, ..rm }], &GO);
    assert_eq!(o.done.len(), 1);
    assert!(f.log().contains("pm uninstall --user 0 com.whatsapp"));
    assert!(undo(&o.journal, "ABCD1234", &f.read("").0).unwrap().is_empty());
}

#[test]
fn desactivee_puis_retiree() {
    let f = Fake::new("deuxtemps");
    let d = f.read("").1;
    let go = |k| apply(&f.phone(), &f.read("").0, &d, &[op(k, "com.whatsapp")], true, &GO, &mut |_| {}).unwrap();
    for k in [Kind::Disable, Kind::Uninstall] {
        assert_eq!(go(k).done.len(), 1);
    }
    // remise vraiment en service, pas seulement réinstallée
    assert_eq!(go(Kind::Restore).done.len(), 1);
    assert_eq!(f.read("").0.get("com.whatsapp").unwrap().state, State::Active);
}

#[test]
fn arret_pendant_la_copie() {
    let f = Fake::new("arretcopie");
    f.put("slow-pull", "");
    let (r, d) = f.read("");
    let stop = AtomicBool::new(false);
    let t = std::time::Instant::now();
    let o = apply(&f.phone(), &r, &d, &[op(Kind::Uninstall, "com.whatsapp"), op(Kind::Disable, "com.miui.analytics")], true, &stop, &mut |e| {
        if let Event::Step(_) = e {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(t.elapsed().as_secs() < 15 && o.done.is_empty() && o.stopped.is_some());
    assert!(!f.log().contains("pm uninstall") && !f.log().contains("disable-user"));
}

#[test]
fn copie_deposee_sur_le_telephone() {
    use droiddiag::apk::{saved, send};
    let f = Fake::new("depot");
    f.put("one-apk", "");
    let (r, d) = f.read("");
    let rm = |r: &Report, p: &str| apply(&f.phone(), r, &d, &[op(Kind::Uninstall, p)], true, &GO, &mut |_| {}).unwrap();
    rm(&r, "com.whatsapp");
    let s = saved(&d).remove(0);
    let there = f.dir.join("apks/sdcard/Download/droiddiag-com.whatsapp.apk");
    let go = |stop: &AtomicBool| send(&f.phone(), &s, stop, &mut |_| {});
    // rien d'incomplet ni d'abîmé ne reste sur le téléphone
    for panne in ["no-push", "bad-push"] {
        f.put(panne, "");
        assert!(go(&GO).is_err() && !there.exists(), "{panne}");
        std::fs::remove_file(f.dir.join(panne)).unwrap();
    }
    f.put("slow-push", "");
    assert!(go(&AtomicBool::new(true)).unwrap_err().contains("arrêtée") && !there.exists());
    std::fs::remove_file(f.dir.join("slow-push")).unwrap();
    let sent = go(&GO).unwrap();
    assert_eq!((sent.name.as_str(), sent.parts), ("droiddiag-com.whatsapp.apk", 1));
    assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(s.dir.join("base.apk")).unwrap());

    // en plusieurs morceaux : un dossier, et l'avertissement qui va avec
    std::fs::remove_file(f.dir.join("one-apk")).unwrap();
    rm(&f.read("").0, "org.pyclip3");
    let s = saved(&d).into_iter().find(|s| s.pkg == "org.pyclip3").unwrap();
    let sent = send(&f.phone(), &s, &GO, &mut |_| {}).unwrap();
    assert!(sent.parts == 2 && sent.todo().contains("plusieurs morceaux"));
    assert_eq!(std::fs::read_dir(f.dir.join("apks/sdcard/Download/droiddiag-org.pyclip3")).unwrap().count(), 2);

    // copie abîmée sur l'ordinateur : rien n'est envoyé
    std::fs::write(s.dir.join("base.apk"), "autre").unwrap();
    assert!(send(&f.phone(), &s, &GO, &mut |_| {}).unwrap_err().contains("abîmée"));
}
