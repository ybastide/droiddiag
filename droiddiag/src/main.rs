//! droiddiag — diagnostic et débloat réversible d'un téléphone Android, en ligne de commande.
use droiddiag::action::{self, Event, Kind, Op};
use droiddiag::adb::{Adb, Phone};
use droiddiag::apk;
use droiddiag::lang::{self, english, fr_en};
use droiddiag::tr;
use droiddiag::install::{self, Change};
use droiddiag::report::{GROUPS, Report, Risk, View, analyse, summary};
use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::{self, Folder, Store};
use droiddiag::uad;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

const HELP_FR: &str = "droiddiag — diagnostic et débloat réversible d'un téléphone Android par adb

usage : droiddiag [options]

Sans option : lit le téléphone et écrit un rapport numéroté. Ne modifie rien.

Agir (montre la liste et demande confirmation)
  --apply CIBLE       enlève lot1, lot2 ou un paquet, de la façon que le téléphone permet :
                      désactivation, ou retrait si elle est interdite
  --disable CIBLE     désactive lot1, lot2 ou un paquet ; l'appli et ses données restent
  --uninstall CIBLE   retire l'appli, données gardées, réversible ; l'APK d'une appli
                      ordinaire est d'abord copié sur l'ordinateur
  --restore PAQUET    remet une appli désactivée ou retirée
  --install CHEMIN    installe un APK, ou ceux d'un dossier qui ne sont pas déjà à jour
                      (seulement la sélection, si le dossier contient droiddiag-liste.txt)
  --send-apk QUOI     dépose dans les téléchargements du téléphone, pour l'installer à la
                      main : la copie d'un PAQUET retiré, un fichier APK ou un dossier d'APK
  --undo [JOURNAL]    annule tout un journal (sans nom : le dernier annulable)
  --no-copy           avec --uninstall : sans copier l'APK ; l'outil ne pourra pas la remettre
  --wipe-data         avec --uninstall : efface aussi les données d'une appli ordinaire
  --dry-run           montre la liste et s'arrête là
  --yes               ne demande pas confirmation
  --force             déverrouille une appli dangereuse, à enlever seule : le téléphone
                      peut ne plus démarrer

Choisir
  --keep PAQUET       ne jamais proposer cette appli sur ce téléphone
  --unkeep PAQUET     la proposer de nouveau

Rapport
  --all               tout détailler
  --proposed          seulement ce qui est proposé
  --print             afficher le rapport au lieu de l'écrire
  --file RELEVE       étudier un relevé au lieu du téléphone
  --save FICHIER      enregistrer le relevé

Général
  --phones            liste les téléphones branchés
  --serial NUMERO     choisit le téléphone
  --dir DOSSIER       où ranger rapports et journaux (défaut : à côté du programme
                      s'il est portable, sinon le dossier de config du système)
  --adb PROGRAMME     adb à utiliser
  --lang fr|en        langue (défaut : le choix fait dans la fenêtre, sinon celle du système)
  --purge-logs [all]  efface les journaux qui ne servent plus à revenir en arrière
                      (all : tous, l'annulation d'un coup devient impossible)
  --update-uad        télécharge la dernière liste UAD-NG et la garde pour la suite
  --uad FICHIER       utilise une autre liste uad_lists.json
  --version, --help
";

const HELP_EN: &str = "droiddiag — check and reversibly debloat an Android phone over adb

usage: droiddiag [options]

Without options: reads the phone and writes a numbered report. Changes nothing.

Act (shows the list and asks for confirmation)
  --apply TARGET      takes out batch1, batch2 or a package, in the way the phone allows:
                      disabled, or removed if disabling is forbidden
  --disable TARGET    disables batch1, batch2 or a package; the app and its data stay
  --uninstall TARGET  removes the app, keeps its data, reversible; the APK of an ordinary
                      app is first copied to the computer
  --restore PACKAGE   puts back a disabled or removed app
  --install PATH      installs an APK, or those of a folder that are not up to date yet
                      (only the selection, if the folder contains droiddiag-liste.txt)
  --send-apk WHAT     puts into the phone's downloads, to be installed by hand: the copy
                      of a removed PACKAGE, an APK file or a folder of APKs
  --undo [JOURNAL]    undoes a whole journal (without a name: the latest that can be undone)
  --no-copy           with --uninstall: without copying the APK; this tool will not be able
                      to restore the app
  --wipe-data         with --uninstall: also erases the data of an ordinary app
  --dry-run           shows the list and stops there
  --yes               does not ask for confirmation
  --force             unlocks a dangerous app, to be taken out alone: the phone may no
                      longer start

Choose
  --keep PACKAGE      never propose this app on this phone
  --unkeep PACKAGE    propose it again

Report
  --all               full details
  --proposed          only what is proposed
  --print             show the report instead of writing it
  --file STATE        study a saved state instead of the phone
  --save FILE         save the state of the phone

General
  --phones            lists the connected phones
  --serial NUMBER     chooses the phone
  --dir FOLDER        where to store reports and journals (default: next to the program
                      if it is portable, otherwise the system's config folder)
  --adb PROGRAM       adb to use
  --lang fr|en        language (default: the one chosen in the window, else the system's)
  --purge-logs [all]  deletes the journals no longer needed to undo
                      (all: every one of them, undoing in one go becomes impossible)
  --update-uad        downloads the latest UAD-NG list and keeps it
  --uad FILE          uses another uad_lists.json list
  --version, --help
";

/// `… | head` ferme le tube : on s'arrête en silence, comme les outils Unix.
fn quiet_pipe() {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn signal(sig: i32, handler: usize) -> usize;
        }
        // SAFETY: SIGPIPE (13) → action par défaut (0)
        unsafe {
            signal(13, 0);
        }
    }
}

#[derive(Default)]
struct Args {
    /// Sans façon précise : au mieux, selon le téléphone.
    act: Option<(Option<Kind>, String)>,
    undo: Option<Option<String>>,
    send: Option<String>,
    install: Option<PathBuf>,
    keep: Option<(String, bool)>,
    view: View,
    dry: bool,
    yes: bool,
    print: bool,
    phones: bool,
    update: bool,
    force: bool,
    bare: bool,
    wipe: bool,
    /// Purge des journaux ; vrai : même ceux qui servent encore.
    purge: Option<bool>,
    file: Option<PathBuf>,
    save: Option<PathBuf>,
    serial: Option<String>,
    dir: Option<PathBuf>,
    adb: Option<PathBuf>,
    uad: Option<PathBuf>,
}

fn args() -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1).peekable();
    while let Some(o) = it.next() {
        let next_is_value = it.peek().is_some_and(|v| !v.starts_with("--"));
        let mut val = || if next_is_value { Ok(it.next().unwrap_or_default()) } else { Err(tr!("{o} attend une valeur", "{o} needs a value")) };
        match o.as_str() {
            "--apply" | "--disable" | "--uninstall" | "--restore" => {
                let kind = match o.as_str() {
                    "--apply" => None,
                    "--disable" => Some(Kind::Disable),
                    "--uninstall" => Some(Kind::Uninstall),
                    _ => Some(Kind::Restore),
                };
                if a.act.replace((kind, val()?)).is_some() {
                    return Err(fr_en("une seule action à la fois", "one action at a time").into());
                }
            }
            "--undo" => a.undo = Some(if next_is_value { Some(val()?) } else { None }),
            "--install" => a.install = Some(val()?.into()),
            "--send-apk" => a.send = Some(val()?),
            "--keep" => a.keep = Some((val()?, true)),
            "--unkeep" => a.keep = Some((val()?, false)),
            "--file" => a.file = Some(val()?.into()),
            "--save" => a.save = Some(val()?.into()),
            // lue par `lang::start`
            "--lang" => drop(val()?),
            "--serial" => a.serial = Some(val()?),
            "--dir" => a.dir = Some(val()?.into()),
            "--adb" => a.adb = Some(val()?.into()),
            "--uad" => a.uad = Some(val()?.into()),
            "--all" => a.view = View::All,
            "--proposed" => a.view = View::Proposed,
            "--print" => a.print = true,
            "--dry-run" => a.dry = true,
            "--yes" => a.yes = true,
            "--phones" => a.phones = true,
            "--update-uad" => a.update = true,
            "--force" => a.force = true,
            "--no-copy" => a.bare = true,
            "--wipe-data" => a.wipe = true,
            "--purge-logs" => {
                a.purge = Some(if next_is_value {
                    if val()? != "all" {
                        return Err(fr_en("--purge-logs accepte seulement « all »", "--purge-logs only accepts “all”").into());
                    }
                    true
                } else {
                    false
                });
            }
            "--version" => {
                println!("droiddiag {}", droiddiag::VERSION);
                std::process::exit(0);
            }
            "--help" | "-h" => {
                print!("{}", if english() { HELP_EN } else { HELP_FR });
                std::process::exit(0);
            }
            _ => return Err(tr!("option inconnue : {o} (voir --help)", "unknown option: {o} (see --help)")),
        }
    }
    let actions = [a.act.is_some(), a.undo.is_some(), a.keep.is_some(), a.send.is_some(), a.install.is_some()].iter().filter(|x| **x).count();
    if actions > 1 {
        return Err(fr_en("une seule action à la fois", "one action at a time").into());
    }
    if (a.bare || a.wipe) && !matches!(a.act, Some((Some(Kind::Uninstall), _))) {
        return Err(fr_en("--no-copy et --wipe-data vont avec --uninstall", "--no-copy and --wipe-data go with --uninstall").into());
    }
    if a.dry && a.act.is_none() && a.undo.is_none() && a.purge.is_none() && a.install.is_none() {
        return Err(fr_en("--dry-run va avec --apply, --disable, --uninstall, --restore, --undo, --install ou --purge-logs", "--dry-run goes with --apply, --disable, --uninstall, --restore, --undo, --install or --purge-logs").into());
    }
    if a.file.is_some() && (a.undo.is_some() || a.send.is_some() || a.install.is_some() || a.keep.is_some() || (a.act.is_some() && !a.dry)) {
        return Err(fr_en("un relevé ne peut qu'être étudié : ajouter --dry-run, ou brancher le téléphone", "a saved state can only be studied: add --dry-run, or connect the phone").into());
    }
    Ok(a)
}

/// Messages d'avancement : sur la sortie d'erreur, pour ne pas se mêler au rapport.
fn say(s: &str) {
    eprintln!("{s}");
}

fn connect(a: &Args) -> Result<(Phone, Snapshot), String> {
    let adb = Adb::find(a.adb.clone());
    say(fr_en("Démarrage d'adb…", "Starting adb…"));
    adb.start()?;
    let phone = adb.pick(a.serial.as_deref())?;
    say(&tr!("Téléphone {} : lecture…", "Phone {}: reading…", phone.serial));
    let s = phone.read(&mut |t| say(&format!("  {t}")))?;
    Ok((phone, s))
}

fn run() -> Result<(), String> {
    let a = args()?;
    if a.phones {
        let adb = Adb::find(a.adb.clone());
        adb.start()?;
        let l = adb.devices()?;
        if l.is_empty() {
            println!("{}", tr!("aucun téléphone branché", "no phone connected"));
        }
        for d in l {
            println!("{}  {}  {}", d.serial, d.model, d.ready.err().unwrap_or(fr_en("prêt", "ready").into()));
        }
        return Ok(());
    }
    let place = Store::new(a.dir.clone());
    if a.update {
        say(fr_en("Téléchargement de la liste UAD-NG…", "Downloading the UAD-NG list…"));
        let r = uad::update(uad::URL, &place.base)?;
        println!("{}", tr!("Liste du {} enregistrée : {}.", "List of {} saved: {}.", uad::show_date(&r.date), lang::counted(r.len(), "paquet", "paquets", "package", "packages")));
        return Ok(());
    }
    if let Some(all) = a.purge {
        return purge(&place, all, &a);
    }
    let rules = match &a.uad {
        Some(f) => Rules::with_list(&store::read(f)?, &f.display().to_string())?,
        None => {
            let (r, warn) = uad::load(&place.base);
            warn.iter().for_each(|w| say(&format!("[!] {w}")));
            r
        }
    };
    let (phone, snap) = match &a.file {
        Some(f) => (None, Snapshot::parse(&store::read(f)?)?),
        None => connect(&a).map(|(p, s)| (Some(p), s))?,
    };
    let folder = place.phone(&snap, phone.as_ref().map_or("", |p| &p.serial));
    if let Some(f) = &a.save {
        let p = store::write_new(f, &snap.to_text()).map_err(|e| tr!("écriture de {} impossible : {e}", "cannot write {}: {e}", f.display()))?;
        say(&tr!("Relevé enregistré : {}", "State saved: {}", p.display()));
    }
    if let (Some(what), Some(phone)) = (&a.send, &phone) {
        return send(phone, &snap, &folder, what);
    }
    if let (Some(path), Some(phone)) = (&a.install, &phone) {
        return install(phone, &snap, &folder, path, &a);
    }
    let mut choices = folder.choices()?;
    if let Some((pkg, keep)) = &a.keep {
        if !snap.installed(pkg) {
            return Err(tr!("{pkg} n'est pas sur ce téléphone", "{pkg} is not on this phone"));
        }
        choices.set(pkg, *keep);
        folder.save_choices(&choices)?;
        println!("{}", tr!("{pkg} : {}", "{pkg}: {}", if *keep { fr_en("gardée", "kept") } else { fr_en("peut de nouveau être proposée", "can be proposed again") }));
        return Ok(());
    }
    let r = analyse(snap, &rules, &choices).with_folder(&folder, &rules);
    for g in &r.snap.gaps {
        say(&format!("[!] {g}"));
    }
    let ops = if let Some((kind, target)) = &a.act {
        match kind {
            Some(k) => {
                let ops = action::select(&r, target, *k, a.force).map_err(hint)?;
                ops.into_iter().map(|o| Op { bare: a.bare, wipe: a.wipe, ..o }).collect()
            }
            None => action::select_best(&r, target, a.force).map_err(hint)?,
        }
    } else if let Some(j) = &a.undo {
        let serial = phone.as_ref().map_or("", |p| &p.serial);
        let (j, ops) = match j {
            Some(j) => (PathBuf::from(j), action::undo(j.as_ref(), serial, &r)?),
            None => action::last_undo(&folder, serial, &r).ok_or(fr_en("aucun journal à annuler pour ce téléphone", "no journal to undo for this phone"))?,
        };
        println!("{}", tr!("Journal : {}", "Journal: {}", j.display()));
        ops
    } else {
        return report(&r, &folder, &a);
    };
    act(phone.as_ref(), &r, &folder, &ops, &a)
}

fn hint(e: String) -> String {
    if e.ends_with(fr_en("À déverrouiller d'abord.", "Unlock it first.")) { tr!("{e} C'est toi qui décides : ajouter --force.", "{e} It is your call: add --force.") } else { e }
}

fn purge(place: &Store, all: bool, a: &Args) -> Result<(), String> {
    let l: Vec<(Folder, usize)> = place.folders().into_iter().map(|f| { let n = f.old_logs(all).len(); (f, n) }).filter(|(_, n)| *n > 0).collect();
    if l.is_empty() {
        println!("{}", tr!("Rien à effacer.", "Nothing to delete."));
        return Ok(());
    }
    for (f, n) in &l {
        println!("{}", tr!("  {} : {}", "  {}: {}", f.dir.display(), lang::counted(*n, "fichier", "fichiers", "file", "files")));
    }
    if all {
        println!("{}", tr!("--undo ne pourra plus rien annuler ; --restore PAQUET marchera toujours.", "--undo will have nothing left to undo; --restore PACKAGE will still work."));
    }
    if a.dry || (!a.yes && !confirm(fr_en("oui", "yes"))?) {
        println!("{}", tr!("Rien n'a été effacé.", "Nothing was deleted."));
        return Ok(());
    }
    for (f, _) in &l {
        f.purge(all)?;
    }
    println!("{}", tr!("Effacé.", "Deleted."));
    Ok(())
}

fn report(r: &Report, folder: &Folder, a: &Args) -> Result<(), String> {
    let text = r.to_text(a.view);
    if a.print {
        print!("{text}");
        return Ok(());
    }
    let f = folder.save_report(&text)?;
    println!("\n{} · Android {}\n", r.snap.model(), r.snap.prop("ro.build.version.release"));
    for g in GROUPS.into_iter().filter(|g| View::Normal.shows(*g)) {
        println!("  {:>4}  {:<26} {}", r.count(g), g.title(), g.legend());
    }
    println!("{}", tr!("\nRapport : {}\nRien n'a été modifié sur le téléphone.", "\nReport: {}\nNothing was changed on the phone.", f.display()));
    Ok(())
}

fn act(phone: Option<&Phone>, r: &Report, folder: &Folder, ops: &[Op], a: &Args) -> Result<(), String> {
    if ops.is_empty() {
        println!("{}", tr!("Rien à faire.", "Nothing to do."));
        return Ok(());
    }
    println!("{}", tr!("\nSur {} ({}) :\n", "\nOn {} ({}):\n", r.snap.model(), phone.map_or(fr_en("relevé", "saved state"), |p| &p.serial)));
    for op in ops {
        let Some(i) = r.get(&op.pkg) else { continue };
        println!("  {} {}\n      {}", op.kind.label(), op.pkg, summary(i));
        match i.risk() {
            _ if op.kind == Kind::Restore => i.restore_note().iter().for_each(|t| println!("      [!] {t}")),
            Risk::Danger(t) => println!("{}", tr!("      [!!] DANGER : {t} Le téléphone peut ne plus démarrer.", "      [!!] DANGER: {t} The phone may no longer start.")),
            Risk::Warn(t) => println!("      [!] {t}"),
            _ => {}
        }
    }
    println!("{}", tr!("\n{}.", "\n{}.", lang::counted(ops.len(), "appli", "applis", "app", "apps")));
    let plain = |o: &&Op| o.kind == Kind::Uninstall && r.get(&o.pkg).is_some_and(|i| !i.system);
    if let Some(o) = ops.iter().find(plain) {
        println!("{}", if o.bare { fr_en("[!] Sans copie de l'APK : l'outil ne pourra pas la remettre.", "[!] Without a copy of the APK: this tool will not be able to restore it.") } else { fr_en("L'APK des applis ordinaires sera copié sur l'ordinateur avant leur retrait.", "The APK of ordinary apps will be copied to the computer before they are removed.") });
        if o.wipe {
            println!("{}", tr!("[!] Leurs données seront effacées, définitivement.", "[!] Their data will be erased for good."));
        }
    }
    // --disable reste strict ; --apply fait au mieux
    let fallback = matches!(a.act, Some((None, _)));
    if fallback && ops.iter().any(|o| o.kind == Kind::Disable) {
        println!("{}", tr!("Si le téléphone interdit d'en désactiver une, elle sera retirée à la place (réversible).", "If the phone forbids disabling one of them, it will be removed instead (reversible)."));
    }
    let Some(phone) = phone.filter(|_| !a.dry) else {
        println!("{}", tr!("Essai à blanc : rien n'a été modifié.", "Dry run: nothing was changed."));
        return Ok(());
    };
    if !folder.used() {
        println!("{}", tr!("Première opération sur ce téléphone. Photos, contacts et messages doivent être sauvegardés avant de continuer.", "First operation on this phone. Photos, contacts and messages must be backed up before going on."));
    }
    // appli dangereuse : son nom à retaper, pas un simple oui
    let word = ops.iter().find(|o| o.forced && r.get(&o.pkg).is_some_and(|i| i.risk().danger())).map_or(fr_en("oui", "yes"), |o| &o.pkg);
    if !a.yes && !confirm(word)? {
        println!("{}", tr!("Annulé : rien n'a été modifié.", "Cancelled: nothing was changed."));
        return Ok(());
    }
    println!();
    let tty = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let o = action::apply(phone, r, folder, ops, fallback, &AtomicBool::new(false), &mut |e| {
        match e {
            Event::Start { n, total, op } => print!("  [{n}/{total}] {} {} … ", op.kind.label(), op.pkg),
            Event::Step(t) if tty => print!("\r      {t}      "),
            Event::Step(_) => {}
            Event::End { op, result: Ok(()) } => println!("{}", if op.kind == Kind::Uninstall { fr_en("retirée", "removed") } else { fr_en("fait", "done") }),
            Event::End { result: Err(e), .. } => println!("{}", tr!("sans effet\n        {e}", "no effect\n        {e}")),
        }
        let _ = std::io::stdout().flush();
    })?;
    println!("{}", tr!("\n{}.\nJournal : {}", "\n{}.\nJournal: {}", action::count_text(&o), o.journal.display()));
    if o.done.iter().any(|d| d.kind != Kind::Restore) {
        println!("{}", tr!("Pour annuler : droiddiag --undo \"{}\"", "To undo: droiddiag --undo \"{}\"", o.journal.display()));
        println!("{}", tr!("Pas besoin de redémarrer tout de suite ; le faire avant le lot suivant, pour vérifier que tout repart.", "No need to reboot right away; do it before the next batch, to check that everything still starts."));
    }
    let saved = apk::saved(folder);
    for (x, _) in o.refused.iter().filter(|(x, _)| x.kind == Kind::Restore && saved.iter().any(|s| s.pkg == x.pkg)) {
        println!("{}", tr!("Pour l'installer à la main depuis le téléphone : --send-apk {}", "To install it by hand from the phone: --send-apk {}", x.pkg));
    }
    if !o.uncopied.is_empty() {
        println!("{}", tr!("Pour retirer malgré tout une appli sans copie de son APK : --uninstall PAQUET --no-copy", "To remove an app anyway, without a copy of its APK: --uninstall PACKAGE --no-copy"));
    }
    if o.refused.iter().any(|(x, _)| x.kind == Kind::Disable) {
        println!("{}", tr!("Relancer avec --apply : les applis refusées seront retirées (réversible).", "Run again with --apply: the refused apps will be removed (reversible)."));
    }
    o.stopped.map_or(Ok(()), |s| Err(tr!("arrêt avant la fin : {s}", "stopped before the end: {s}")))
}

fn install(phone: &Phone, snap: &Snapshot, folder: &Folder, path: &std::path::Path, a: &Args) -> Result<(), String> {
    let (l, found) = selection(phone, snap, path)?;
    println!("{}", tr!("\nSur {} ({}) :\n", "\nOn {} ({}):\n", snap.model(), phone.serial));
    for c in &found.list {
        let b = c.app.base();
        let mark = if l.contains(c) { fr_en("installer", "install") } else { fr_en("laisser  ", "skip     ") };
        println!("  {mark} {} {}  [{}]", c.pkg(), c.versions(), c.change.label());
        let parts = if c.app.parts.len() > 1 { tr!(", {} morceaux", ", {} parts", c.app.parts.len()) } else { String::new() };
        println!("      {}{parts}\n      signature {}", b.file.display(), b.fingerprint().unwrap_or_default());
        c.notes.iter().for_each(|n| println!("      [!] {n}"));
    }
    for (f, why) in &found.skipped {
        println!("{}", tr!("  écarté    {}\n      {why}", "  set aside {}\n      {why}", f.display()));
    }
    found.missing().iter().for_each(|p| println!("{}", tr!("  [!] {p} : dans la sélection, mais son APK n'est pas dans le dossier", "  [!] {p}: in the selection, but its APK is not in the folder")));
    if l.is_empty() {
        println!("{}", tr!("\nRien à installer.", "\nNothing to install."));
        return Ok(());
    }
    println!("{}", tr!("\n{} à installer. Garder l'écran du téléphone allumé : il peut demander d'accepter.", "\n{} to install. Keep the phone's screen on: it may ask you to accept.", lang::counted(l.len(), "appli", "applis", "app", "apps")));
    if a.dry {
        println!("{}", tr!("Essai à blanc : rien n'a été modifié.", "Dry run: nothing was changed."));
        return Ok(());
    }
    if !a.yes && !confirm(fr_en("oui", "yes"))? {
        println!("{}", tr!("Annulé : rien n'a été modifié.", "Cancelled: nothing was changed."));
        return Ok(());
    }
    println!();
    let o = install::apply(phone, snap, folder, &l, &AtomicBool::new(false), &mut |e| {
        match e {
            Event::Start { n, total, op } => print!("  [{n}/{total}] {} {} … ", op.kind.label(), op.pkg),
            Event::Step(_) => {}
            Event::End { result: Ok(()), .. } => println!("{}", tr!("fait", "done")),
            Event::End { result: Err(e), .. } => println!("{}", tr!("sans effet\n        {e}", "no effect\n        {e}")),
        }
        let _ = std::io::stdout().flush();
    })?;
    println!("{}", tr!("\n{}.\nJournal : {}", "\n{}.\nJournal: {}", action::count_text(&o), o.journal.display()));
    if o.done.iter().any(|d| l.iter().any(|c| c.change == Change::New && c.pkg() == d.pkg)) {
        println!("{}", tr!("Pour retirer les nouvelles applis : droiddiag --undo \"{}\"", "To remove the new apps: droiddiag --undo \"{}\"", o.journal.display()));
    }
    if o.refused.iter().any(|(_, e)| install::cable_refused(e)) {
        println!("{}", tr!("Pour les installer à la main depuis le téléphone : --send-apk \"{}\"", "To install them by hand from the phone: --send-apk \"{}\"", path.display()));
    }
    o.stopped.map_or(Ok(()), |s| Err(tr!("arrêt avant la fin : {s}", "stopped before the end: {s}")))
}

/// Ce qu'il faut installer : un fichier donné tel quel, ou ce qui manque d'un dossier.
fn selection(phone: &Phone, snap: &Snapshot, path: &std::path::Path) -> Result<(Vec<install::Candidate>, install::Found), String> {
    let found = install::look(phone, snap, path, &mut |t| say(&format!("  {t}")))?;
    if found.list.is_empty() && found.skipped.is_empty() {
        return Err(tr!("aucun APK dans {}", "no APK in {}", path.display()));
    }
    let wanted = |c: &&install::Candidate| path.is_file() || (c.change != Change::Same && found.chosen.as_ref().is_none_or(|l| l.contains(c.pkg())));
    Ok((found.list.iter().filter(wanted).cloned().collect(), found))
}

fn send(phone: &Phone, snap: &Snapshot, folder: &Folder, what: &str) -> Result<(), String> {
    let path = std::path::Path::new(what);
    let l = if let Some(s) = apk::saved(folder).into_iter().find(|s| s.pkg == what) {
        vec![s]
    } else if path.exists() {
        selection(phone, snap, path)?.0.iter().map(|c| c.app.to_saved()).collect::<Result<_, _>>()?
    } else {
        return Err(tr!("{what} : ni un paquet copié sur cet ordinateur, ni un fichier, ni un dossier", "{what}: neither a package copied on this computer, nor a file, nor a folder"));
    };
    if l.is_empty() {
        println!("{}", tr!("Rien à copier : tout est déjà à jour.", "Nothing to copy: everything is up to date."));
    }
    let mut bad = 0;
    for s in &l {
        match apk::send(phone, s, &AtomicBool::new(false), &mut say) {
            Ok(t) => println!("{}", tr!("\n{} : copie déposée et vérifiée.\n{}", "\n{}: copied and verified.\n{}", s.pkg, t.todo())),
            Err(e) => {
                bad += 1;
                println!("{}", tr!("\n{} : {e}", "\n{}: {e}", s.pkg));
            }
        }
    }
    if bad > 0 { Err(tr!("{} en échec", "{} failed", lang::counted(bad, "copie", "copies", "copy", "copies"))) } else { Ok(()) }
}

fn confirm(word: &str) -> Result<bool, String> {
    print!("{}", tr!("Taper {word} pour continuer : ", "Type {word} to continue: "));
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).map_err(|e| e.to_string())?;
    Ok(s.trim().eq_ignore_ascii_case(word))
}

fn main() {
    quiet_pipe();
    if let Err(e) = lang::start().and_then(|_| run()) {
        eprintln!("{}", tr!("\nerreur : {e}", "\nerror: {e}"));
        std::process::exit(1);
    }
}
