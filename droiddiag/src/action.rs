//! Modifie le téléphone. Tout est réversible, vérifié après coup, et noté dans un
//! journal avant même d'agir.
use crate::lang::{counted, fr_en};
use crate::tr;
use crate::adb::Phone;
use crate::apk;
use crate::report::{Group, Item, Report, State};
use crate::store::Folder;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Disable,
    /// Retrait pour l'utilisateur, données gardées : seulement si la désactivation est refusée.
    Uninstall,
    Restore,
    /// Pose d'un APK : passe par `install::apply`.
    Install,
}

impl Kind {
    fn code(self) -> &'static str {
        match self {
            Kind::Disable => "disable",
            Kind::Uninstall => "uninstall",
            Kind::Restore => "restore",
            Kind::Install => "install",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Disable => fr_en("désactiver", "disable"),
            Kind::Uninstall => fr_en("retirer", "remove"),
            Kind::Restore => fr_en("remettre", "restore"),
            Kind::Install => fr_en("installer", "install"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Op {
    pub kind: Kind,
    pub pkg: String,
    /// L'utilisateur a confirmé une appli dangereuse, en connaissance de cause.
    pub forced: bool,
    /// Retrait d'une appli ordinaire sans copier son APK : l'outil ne pourra pas la remettre.
    pub bare: bool,
    /// Retrait d'une appli ordinaire avec ses données.
    pub wipe: bool,
}

impl Op {
    pub fn new(kind: Kind, pkg: &str) -> Op {
        Op { kind, pkg: pkg.into(), forced: false, bare: false, wipe: false }
    }
}

/// « 10 applis désactivées, 8 retirées, aucun échec ».
pub fn count_text(o: &Outcome) -> String {
    let words = [
        (Kind::Disable, "appli désactivée", "applis désactivées", "app disabled", "apps disabled"),
        (Kind::Uninstall, "appli retirée", "applis retirées", "app removed", "apps removed"),
        (Kind::Restore, "appli remise", "applis remises", "app restored", "apps restored"),
        (Kind::Install, "appli installée", "applis installées", "app installed", "apps installed"),
    ];
    let mut l: Vec<String> = words
        .iter()
        .filter_map(|(kind, fr_one, fr_many, en_one, en_many)| {
            let count = o.done.iter().filter(|done| done.kind == *kind).count();
            (count > 0).then(|| counted(count, fr_one, fr_many, en_one, en_many))
        })
        .collect();
    l.push(if o.refused.is_empty() {
        fr_en("aucun échec", "no failures").into()
    } else {
        counted(o.refused.len(), "échec", "échecs", "failure", "failures")
    });
    l.join(", ")
}

/// Contrôle une liste d'actions. Une seule refusée, et rien ne part.
pub fn check(r: &Report, ops: &[Op]) -> Result<(), String> {
    for (n, op) in ops.iter().enumerate() {
        let i = r.get(&op.pkg).ok_or(tr!("{} n'est pas sur ce téléphone", "{} is not on this phone", op.pkg))?;
        match op.kind {
            Kind::Disable => i.can_disable(),
            Kind::Uninstall => i.can_uninstall(),
            Kind::Restore => i.can_restore(),
            Kind::Install => Err(fr_en("ne s'installe pas d'ici", "cannot be installed from here").into()),
        }
        .map_err(|e| tr!("{} : {e}", "{}: {e}", op.pkg))?;
        if ops[..n].iter().any(|o| o.pkg == op.pkg) {
            return Err(tr!("{} figure deux fois", "{} is listed twice", op.pkg));
        }
        if op.kind != Kind::Restore && i.risk().danger() {
            if !op.forced {
                return Err(tr!("{} : {} À déverrouiller d'abord.", "{}: {} Unlock it first.", op.pkg, i.risk().text()));
            }
            // seule, on sait laquelle remettre si le téléphone va mal
            if ops.len() > 1 {
                return Err(tr!("{} est dangereuse : l'appliquer seule, puis redémarrer", "{} is dangerous: apply it alone, then reboot", op.pkg));
            }
        }
    }
    Ok(())
}

/// Actions pour `lot1`, `lot2` ou un paquet précis.
pub fn select(r: &Report, target: &str, kind: Kind, forced: bool) -> Result<Vec<Op>, String> {
    let group = match target {
        "lot1" | "batch1" => Some(Group::First),
        "lot2" | "batch2" => Some(Group::Second),
        _ => None,
    };
    let Some(g) = group.filter(|_| kind != Kind::Restore) else {
        let ops = vec![Op { forced, ..Op::new(kind, target) }];
        check(r, &ops)?;
        return Ok(ops);
    };
    let ok = |i: &&Item| i.group == g && if kind == Kind::Uninstall { i.can_uninstall() } else { i.can_disable() }.is_ok();
    Ok(r.items.iter().filter(ok).map(|i| Op::new(kind, &i.pkg)).collect())
}

/// Comme `select`, avec pour chaque appli ce que le téléphone permet : désactiver ou retirer.
pub fn select_best(r: &Report, target: &str, forced: bool) -> Result<Vec<Op>, String> {
    let l = select(r, target, Kind::Disable, forced)?;
    Ok(l.into_iter().map(|o| Op { kind: r.get(&o.pkg).map_or(o.kind, |i| r.best(i)), ..o }).collect())
}

pub enum Event<'a> {
    Start { n: usize, total: usize, op: &'a Op },
    /// `op` dit ce qui a été fait au final : un retrait peut remplacer une désactivation.
    /// Avancement d'une étape longue (copie d'un APK).
    Step(&'a str),
    End { op: &'a Op, result: Result<(), String> },
}

#[derive(Debug, Default, Clone)]
pub struct Outcome {
    pub journal: PathBuf,
    pub done: Vec<Op>,
    pub refused: Vec<(Op, String)>,
    /// Applis ordinaires laissées en place, faute de copie de leur APK.
    pub uncopied: Vec<Op>,
    /// Arrêt demandé ou téléphone perdu avant la fin.
    pub stopped: Option<String>,
}

/// Applique les actions. Avec `fallback`, une appli du système que le téléphone interdit de
/// désactiver est retirée à la place. Une erreur avant la première action ne modifie rien.
pub fn apply(phone: &Phone, r: &Report, folder: &Folder, ops: &[Op], fallback: bool, stop: &AtomicBool, on: &mut dyn FnMut(Event)) -> Result<Outcome, String> {
    check(r, ops)?;
    // Le téléphone a pu changer depuis la lecture affichée.
    let (off, all) = (phone.names(&["-d"])?, phone.names(&[])?);
    for op in ops {
        if state_of(&off, &all, &op.pkg) != r.get(&op.pkg).map_or(State::Removed, |i| i.state) {
            return Err(tr!("{} a changé d'état depuis la lecture : relire le téléphone", "{} has changed since the phone was read: read it again", op.pkg));
        }
    }
    let when = phone.clock()?;
    folder.save_snapshot(&when, &r.snap)?;
    let (journal, mut h) = folder.new_journal(&when)?;
    let mut note = |l: String| {
        writeln!(h, "{l}").and_then(|_| h.sync_data()).map_err(|e| tr!("journal impossible à écrire, arrêt : {e}", "cannot write the journal, stopping: {e}"))
    };
    note(format!("droiddiag {}\nserial {}\ndevice {}", crate::VERSION, phone.serial, r.snap.device()))?;
    let mut out = Outcome { journal, ..Default::default() };
    let mut locked = r.locked;
    'ops: for (n, op) in ops.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            out.stopped = Some(fr_en("arrêt demandé", "stop requested").into());
            break;
        }
        on(Event::Start { n: n + 1, total: ops.len(), op });
        let mut op = op.clone();
        let item = r.get(&op.pkg);
        let removable = fallback && item.is_some_and(|i| i.system);
        if locked && removable && op.kind == Kind::Disable {
            op.kind = Kind::Uninstall;
        }
        if op.kind == Kind::Uninstall && !op.bare && item.is_some_and(|i| !i.system) {
            // pas de copie sûre, pas de retrait : c'est l'utilisateur qui tranchera
            if let Err(e) = apk::copy(phone, &op.pkg, folder, stop, &mut |t| on(Event::Step(t))) {
                let why = tr!("laissée en place, copie de l'APK impossible : {e}", "left in place, its APK could not be copied: {e}");
                let _ = note(format!("no uninstall {} {why}", op.pkg));
                on(Event::End { op: &op, result: Err(why.clone()) });
                out.uncopied.push(op.clone());
                out.refused.push((op, why));
                continue;
            }
        }
        let result = loop {
            let (code, pkg) = (op.kind.code(), &op.pkg);
            // Noté avant d'agir : une coupure ne laisse rien d'inconnu.
            if let Err(e) = note(format!("try {code} {pkg}")) {
                on(Event::End { op: &op, result: Err(e.clone()) });
                out.stopped = Some(e);
                break 'ops;
            }
            let answer = one(phone, &op, item, folder);
            // On croit l'état réel, pas la réponse de `pm`.
            let state = match status(phone, pkg) {
                Ok(s) => s,
                Err(e) => {
                    on(Event::End { op: &op, result: Err(e.clone()) });
                    out.stopped = Some(tr!("téléphone perdu pendant {pkg} : {e}", "phone lost during {pkg}: {e}"));
                    break 'ops;
                }
            };
            let ok = match op.kind {
                Kind::Disable => state == State::Disabled,
                Kind::Uninstall => state == State::Removed,
                Kind::Restore | Kind::Install => state == State::Active,
            };
            let answer = answer.unwrap_or_else(|e| e);
            let result = if ok { Ok(()) } else { Err(explain(&answer)) };
            let line = match &result {
                Ok(()) => format!("ok {code} {pkg}"),
                Err(why) => format!("no {code} {pkg} {why}"),
            };
            if let Err(e) = note(line) {
                on(Event::End { op: &op, result });
                out.stopped = Some(e);
                break 'ops;
            }
            // désactivation interdite sur ce téléphone : retirer à la place, comme annoncé
            if !ok && op.kind == Kind::Disable && answer.contains(LOCKED) {
                locked = true;
                if removable {
                    op.kind = Kind::Uninstall;
                    continue;
                }
            }
            break result;
        };
        on(Event::End { op: &op, result: result.clone() });
        match result {
            Ok(()) => out.done.push(op),
            Err(why) => out.refused.push((op, why)),
        }
    }
    Ok(out)
}

/// Les seules commandes de l'outil qui modifient le téléphone, avec `apk::restore`.
fn one(phone: &Phone, op: &Op, item: Option<&Item>, folder: &Folder) -> Result<String, String> {
    let p = op.pkg.as_str();
    let enable = || phone.shell(&["pm", "enable", "--user", "0", p]);
    match op.kind {
        Kind::Disable => phone.shell(&["pm", "disable-user", "--user", "0", p]),
        // -k garde les données
        Kind::Uninstall if op.wipe && item.is_some_and(|i| !i.system) => phone.shell(&["pm", "uninstall", "--user", "0", p]),
        Kind::Uninstall => phone.shell(&["pm", "uninstall", "-k", "--user", "0", p]),
        Kind::Install => Err(fr_en("ne s'installe pas d'ici", "cannot be installed from here").into()),
        Kind::Restore if item.is_some_and(|i| i.state == State::Disabled) => enable(),
        Kind::Restore => {
            let r = if item.is_some_and(|i| !i.system) {
                let s = apk::saved(folder).into_iter().find(|s| s.pkg == p).ok_or(fr_en("pas de copie de son APK sur cet ordinateur", "no copy of its APK on this computer"))?;
                apk::restore(phone, &s)?
            } else {
                phone.shell(&["cmd", "package", "install-existing", "--user", "0", p])?
            };
            // elle était désactivée avant d'être retirée : le téléphone s'en souvient
            if status(phone, p)? == State::Disabled { enable() } else { Ok(r) }
        }
    }
}

fn status(phone: &Phone, pkg: &str) -> Result<State, String> {
    // le nom sert de filtre : la réponse contient aussi les noms plus longs
    Ok(state_of(&phone.names(&["-d", pkg])?, &phone.names(&[pkg])?, pkg))
}

fn state_of(disabled: &BTreeSet<String>, all: &BTreeSet<String>, pkg: &str) -> State {
    if disabled.contains(pkg) {
        State::Disabled
    } else if all.contains(pkg) {
        State::Active
    } else {
        State::Removed
    }
}

/// Réponse d'un téléphone qui interdit de désactiver les applis du système.
pub(crate) const LOCKED: &str = "Cannot disable system packages";

/// Refus courants, en clair.
pub(crate) fn explain(raw: &str) -> String {
    let raw = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let has = |s: &str| raw.contains(s);
    if has(LOCKED) {
        return tr!("interdit par le fabricant ({LOCKED})", "forbidden by the manufacturer ({LOCKED})");
    }
    let msg = if has("SecurityException") {
        fr_en("le fabricant interdit cette action, l'appli reste en place", "the manufacturer forbids this action, the app stays in place")
    } else if has("DELETE_FAILED_USER_RESTRICTED") {
        fr_en("refusé par le téléphone : activer « Débogage USB (paramètres de sécurité) » dans les options développeur", "refused by the phone: turn on “USB debugging (Security settings)” in the developer options")
    } else if has("INSTALL_FAILED_USER_RESTRICTED") {
        fr_en("refusé par le téléphone : activer « Installer via USB » dans les options développeur, et accepter la demande à l'écran", "refused by the phone: turn on “Install via USB” in the developer options, and accept the request on screen")
    } else if has("INSTALL_FAILED_VERIFICATION_FAILURE") {
        fr_en("refusé par Google Play Protect : accepter à l'écran du téléphone, puis recommencer", "refused by Google Play Protect: accept on the phone's screen, then try again")
    } else if has("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        fr_en("signature différente de l'appli en place : la retirer d'abord avec ses données, si c'est bien voulu", "signature differs from the installed app: remove that one first along with its data, if you really mean to")
    } else if has("INSTALL_FAILED_VERSION_DOWNGRADE") {
        fr_en("une version plus récente est déjà en place", "a newer version is already installed")
    } else if has("INSTALL_FAILED_OLDER_SDK") {
        fr_en("demande un Android plus récent", "needs a newer Android")
    } else if has("INSTALL_FAILED_NO_MATCHING_ABIS") || has("INSTALL_FAILED_CPU_ABI_INCOMPATIBLE") {
        fr_en("pas prévue pour le processeur de ce téléphone", "not made for this phone's processor")
    } else if has("INSTALL_FAILED_MISSING_SPLIT") {
        fr_en("il manque des morceaux de l'appli", "parts of the app are missing")
    } else if has("INSTALL_PARSE_FAILED") || has("INSTALL_FAILED_INVALID_APK") {
        fr_en("APK refusé : fichier abîmé, ou signature invalide", "APK refused: damaged file, or invalid signature")
    } else if has("INSTALL_FAILED_INSUFFICIENT_STORAGE") {
        fr_en("plus assez de place sur le téléphone", "not enough space left on the phone")
    } else if has("DELETE_FAILED_DEVICE_POLICY_MANAGER") {
        fr_en("appli administratrice de l'appareil : retirer d'abord ce droit dans les paramètres", "device administrator app: take that right away first in the phone's settings")
    } else if raw.is_empty() {
        fr_en("aucun effet, sans explication du téléphone", "no effect, and no explanation from the phone")
    } else {
        return raw.chars().take(200).collect();
    };
    format!("{msg} ({})", raw.chars().take(140).collect::<String>())
}

/// Ce qu'un journal permet d'annuler, d'après l'état actuel du téléphone.
pub fn undo(journal: &Path, phone_serial: &str, r: &Report) -> Result<Vec<Op>, String> {
    let text = crate::store::read(journal)?;
    let (serial, pkgs) = parse_journal(&text)?;
    if serial != phone_serial {
        return Err(fr_en("ce journal vient d'un autre téléphone", "this journal comes from another phone").into());
    }
    let back = |p: &String| r.get(p).is_some_and(|i| i.can_restore().is_ok());
    let mut l: Vec<Op> = pkgs.into_iter().filter(back).map(|p| Op::new(Kind::Restore, &p)).collect();
    // applis que ce journal a installées, et toujours là : les retirer
    let here = |p: &String| r.get(p).is_some_and(|i| i.state == State::Active && i.can_uninstall().is_ok());
    l.extend(installs(&text).into_iter().filter(here).map(|p| Op::new(Kind::Uninstall, &p)));
    Ok(l)
}

/// Applis nouvelles installées par ce journal. Une mise à jour ne s'annule pas.
pub(crate) fn installs(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.strip_prefix("ok install ")?.split_whitespace().next().map(String::from)).collect()
}

/// Le journal le plus récent qui laisse encore quelque chose à annuler.
pub fn last_undo(folder: &Folder, serial: &str, r: &Report) -> Option<(PathBuf, Vec<Op>)> {
    folder.journals().into_iter().find_map(|j| {
        let ops = undo(&j, serial, r).ok().filter(|o| !o.is_empty())?;
        Some((j, ops))
    })
}

/// Numéro de série, et applis retirées par ce journal.
pub fn parse_journal(text: &str) -> Result<(String, Vec<String>), String> {
    let mut serial = None;
    let mut l: Vec<String> = Vec::new();
    for line in text.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.as_slice() {
            ["serial", s] => serial = Some(s.to_string()),
            // « try » sans suite : coupure pendant l'action, à annuler aussi
            ["try", "disable" | "uninstall", p] => l.push(p.to_string()),
            ["no", "disable" | "uninstall", p, ..] => l.retain(|x| x != p),
            _ => {}
        }
    }
    Ok((serial.ok_or(fr_en("ce fichier n'est pas un journal de droiddiag", "this file is not a droiddiag journal"))?, l))
}
