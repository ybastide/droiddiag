//! Dialogue avec le téléphone par le programme `adb`. Lecture seule : les commandes
//! qui modifient sont toutes dans `action`.
use crate::lang::fr_en;
use crate::tr;
use crate::Steps;
use crate::snapshot::{Snapshot, installer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(30);
const PROPS: [&str; 7] = [
    "ro.product.manufacturer",
    "ro.product.model",
    "ro.product.device",
    "ro.build.version.release",
    "ro.build.version.incremental",
    "ro.build.version.security_patch",
    "ro.boot.flash.locked",
];

/// Le programme `adb` à utiliser.
#[derive(Debug, Clone)]
pub struct Adb {
    prog: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub serial: String,
    pub model: String,
    /// Err : pourquoi il n'est pas utilisable, et quoi faire.
    pub ready: Result<(), String>,
}

impl Adb {
    /// `adb` choisi, sinon celui posé à côté du programme, sinon celui du système.
    pub fn find(chosen: Option<PathBuf>) -> Adb {
        let name = if cfg!(windows) { "adb.exe" } else { "adb" };
        let beside = || std::env::current_exe().ok()?.parent().map(|d| d.join(name)).filter(|p| p.is_file());
        Adb { prog: chosen.or_else(beside).unwrap_or_else(|| name.into()) }
    }

    fn command(&self) -> Command {
        #[allow(unused_mut)]
        let mut c = Command::new(&self.prog);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de fenêtre noire qui clignote
        }
        c
    }

    fn missing(&self, e: std::io::Error) -> String {
        if e.kind() != std::io::ErrorKind::NotFound {
            return tr!("adb ne démarre pas : {e}", "adb does not start: {e}");
        }
        if cfg!(windows) {
            fr_en("adb est introuvable. L'installer avec « winget install Google.PlatformTools », puis relancer.", "adb was not found. Install it with “winget install Google.PlatformTools”, then start again.").into()
        } else if cfg!(target_os = "macos") {
            fr_en("adb est introuvable. L'installer avec « brew install --cask android-platform-tools », puis relancer.", "adb was not found. Install it with “brew install --cask android-platform-tools”, then start again.").into()
        } else {
            fr_en("adb est introuvable. L'installer avec « sudo apt install adb », puis relancer.", "adb was not found. Install it with “sudo apt install adb”, then start again.").into()
        }
    }

    /// Démarre le service adb à part et sans lire sa sortie : le service peut garder
    /// le canal ouvert, et la lecture n'en finirait jamais.
    pub fn start(&self) -> Result<(), String> {
        let hint = fr_en("Essayer « adb kill-server », puis recommencer.", "Try “adb kill-server”, then start again.");
        let mut c = self
            .command()
            .arg("start-server")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| self.missing(e))?;
        let t = Instant::now();
        loop {
            match c.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(Some(_)) => return Err(tr!("le service adb ne démarre pas. {hint}", "the adb service does not start. {hint}")),
                Err(e) => return Err(tr!("service adb : {e}", "adb service: {e}")),
                Ok(None) if t.elapsed() > TIMEOUT => {
                    let _ = c.kill();
                    return Err(tr!("le service adb ne répond pas. {hint}", "the adb service does not respond. {hint}"));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        self.run_for(args, TIMEOUT)
    }

    fn run_for(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let (ok, out, err) = self.output(args, limit)?;
        // `pm` peut échouer sans code d'erreur : le texte compte aussi.
        if !ok || out.trim_start().starts_with("Failure") || out.contains("Exception") {
            let msg = format!("{} {}", out.trim(), err.trim());
            return Err(msg.split_whitespace().collect::<Vec<_>>().join(" "));
        }
        Ok(out)
    }

    fn output(&self, args: &[&str], limit: Duration) -> Result<(bool, String, String), String> {
        let mut c = self.command();
        c.args(args).stdin(Stdio::null());
        let (tx, rx) = channel();
        std::thread::spawn(move || tx.send(c.output()));
        let o = rx
            .recv_timeout(limit)
            .map_err(|_| tr!("le téléphone ne répond pas depuis {} secondes. Déverrouiller l'écran et rebrancher le câble.", "the phone has not responded for {} seconds. Unlock the screen and plug the cable back in.", limit.as_secs()))?
            .map_err(|e| self.missing(e))?;
        let out = String::from_utf8_lossy(&o.stdout).replace('\r', "");
        Ok((o.status.success(), out, String::from_utf8_lossy(&o.stderr).into_owned()))
    }

    pub fn devices(&self) -> Result<Vec<Device>, String> {
        Ok(parse_devices(&self.run(&["devices", "-l"])?))
    }

    /// Le téléphone demandé, ou le seul branché.
    pub fn pick(&self, serial: Option<&str>) -> Result<Phone, String> {
        let all = self.devices()?;
        let d = match (serial, all.as_slice()) {
            (Some(s), l) => l.iter().find(|d| d.serial == s).ok_or(tr!("le téléphone {s} n'est pas branché", "phone {s} is not connected"))?,
            (None, []) => {
                return Err(fr_en("aucun téléphone trouvé. Vérifier le câble, le débogage USB et le mode « Transfert de fichiers ».", "no phone found. Check the cable, USB debugging and the “File transfer” mode.").into());
            }
            (None, [d]) => d,
            (None, _) => return Err(fr_en("plusieurs téléphones branchés : en débrancher un, ou choisir avec --serial.", "several phones are connected: unplug one, or choose with --serial.").into()),
        };
        d.ready.clone()?;
        Ok(self.phone(&d.serial))
    }

    pub fn phone(&self, serial: &str) -> Phone {
        Phone { adb: self.clone(), serial: serial.into() }
    }
}

pub fn parse_devices(out: &str) -> Vec<Device> {
    let mut v = Vec::new();
    for l in out.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("List of") && !l.starts_with('*')) {
        let mut w = l.split_whitespace();
        let (Some(serial), Some(state)) = (w.next(), w.next()) else { continue };
        let ready = match state {
            "device" => Ok(()),
            "unauthorized" => Err(fr_en("non autorisé : déverrouiller l'écran et accepter la demande", "not authorised: unlock the screen and accept the request").to_string()),
            "offline" => Err(fr_en("hors ligne : débrancher puis rebrancher le câble", "offline: unplug the cable, then plug it back in").into()),
            "no" => Err(fr_en("Linux refuse l'accès USB : « sudo apt install android-sdk-platform-tools-common », puis rebrancher", "Linux denies USB access: “sudo apt install android-sdk-platform-tools-common”, then plug the phone back in").into()),
            s => Err(tr!("état inattendu : {s}", "unexpected state: {s}")),
        };
        let model = w.find_map(|x| x.strip_prefix("model:")).unwrap_or("").replace('_', " ");
        v.push(Device { serial: serial.into(), model, ready });
    }
    v
}

/// Un téléphone, toujours visé par son numéro de série.
#[derive(Debug, Clone)]
pub struct Phone {
    adb: Adb,
    pub serial: String,
}

impl Phone {
    pub(crate) fn shell(&self, cmd: &[&str]) -> Result<String, String> {
        let mut a = vec!["-s", &self.serial, "shell"];
        a.extend(cmd);
        self.adb.run(&a)
    }

    /// Pour un texte libre, où le mot « Exception » ne signale pas un échec.
    pub(crate) fn shell_text(&self, cmd: &[&str]) -> Result<String, String> {
        let mut a = vec!["-s", &self.serial, "shell"];
        a.extend(cmd);
        let (ok, out, err) = self.adb.output(&a, TIMEOUT)?;
        if ok { Ok(out) } else { Err(err.trim().into()) }
    }

    /// Pour ce qui peut durer sur un gros fichier.
    pub(crate) fn shell_long(&self, cmd: &[&str]) -> Result<String, String> {
        let mut a = vec!["-s", &self.serial, "shell"];
        a.extend(cmd);
        self.adb.run_for(&a, Duration::from_secs(300))
    }

    /// Copie un fichier du téléphone. `go` reçoit les octets déjà copiés et rend faux pour
    /// arrêter. Abandonne si rien n'avance pendant une minute.
    pub(crate) fn pull(&self, from: &str, to: &Path, go: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        let mut c = self
            .adb
            .command()
            .args(["-s", &self.serial, "pull", from])
            .arg(to)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| self.adb.missing(e))?;
        let (mut last, mut moved) = (0, Instant::now());
        let why = loop {
            match c.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(Some(_)) => return Err(fr_en("la copie a échoué : câble débranché, ou disque plein ?", "the copy failed: cable unplugged, or disk full?").into()),
                Err(e) => break tr!("copie : {e}", "copy: {e}"),
                Ok(None) => {}
            }
            let n = to.metadata().map_or(0, |m| m.len());
            if n != last {
                (last, moved) = (n, Instant::now());
            }
            if !go(n) {
                break fr_en("copie arrêtée à ta demande", "copy stopped at your request").into();
            }
            if moved.elapsed() > Duration::from_secs(60) {
                break fr_en("la copie n'avance plus depuis une minute", "the copy has made no progress for a minute").into();
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let _ = c.kill();
        let _ = c.wait();
        Err(why)
    }

    /// Copie un fichier vers le téléphone. `go` est appelé pendant l'attente et rend faux pour arrêter.
    pub(crate) fn push(&self, from: &Path, to: &str, go: &mut dyn FnMut() -> bool) -> Result<(), String> {
        let mut c = self
            .adb
            .command()
            .args(["-s", &self.serial, "push"])
            .args([from.as_os_str(), to.as_ref()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| self.adb.missing(e))?;
        let t = Instant::now();
        let why = loop {
            match c.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(Some(_)) => return Err(fr_en("la copie a échoué : câble débranché, ou téléphone plein ?", "the copy failed: cable unplugged, or phone full?").into()),
                Err(e) => break tr!("copie : {e}", "copy: {e}"),
                Ok(None) => {}
            }
            if !go() {
                break fr_en("copie arrêtée à ta demande", "copy stopped at your request").into();
            }
            if t.elapsed() > Duration::from_secs(900) {
                break fr_en("la copie n'est pas finie au bout d'un quart d'heure", "the copy is still not finished after fifteen minutes").into();
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let _ = c.kill();
        let _ = c.wait();
        Err(why)
    }

    /// Installe des APK ; le téléphone peut demander une confirmation à l'écran.
    pub(crate) fn install(&self, files: &[PathBuf], opts: &[&str]) -> Result<String, String> {
        let mut a = vec!["-s", &self.serial, if files.len() > 1 { "install-multiple" } else { "install" }, "-r", "--user", "0"];
        a.extend(opts);
        for f in files {
            a.push(f.to_str().ok_or(fr_en("chemin de la copie illisible", "unreadable path for the copy"))?);
        }
        self.adb.run_for(&a, Duration::from_secs(600))
    }

    fn packages(&self, opts: &[&str]) -> Result<Vec<String>, String> {
        // `pm` ignore toute option placée après le nom qui sert de filtre
        let mut a = vec!["pm", "list", "packages", "--user", "0"];
        a.extend(opts);
        Ok(self.shell(&a)?.lines().filter_map(|l| l.trim().strip_prefix("package:")).map(String::from).collect())
    }

    pub(crate) fn names(&self, opts: &[&str]) -> Result<BTreeSet<String>, String> {
        Ok(self.packages(opts)?.iter().filter_map(|l| l.split_whitespace().next()).map(String::from).collect())
    }

    /// Horloge du téléphone, pour nommer les fichiers : celle d'une clé peut être fausse.
    pub fn clock(&self) -> Result<String, String> {
        let h = self.shell(&["date", "+%Y%m%d-%H%M%S"])?.trim().to_string();
        let ok = h.len() == 15 && h.chars().all(|c| c.is_ascii_digit() || c == '-');
        if ok { Ok(h) } else { Err(tr!("date du téléphone illisible : {h}", "unreadable date from the phone: {h}")) }
    }

    pub fn read(&self, step: Steps) -> Result<Snapshot, String> {
        let mut s = Snapshot::default();
        step(fr_en("modèle et version", "model and version"));
        let mut props = BTreeMap::new();
        for p in PROPS {
            props.insert(p.to_string(), self.shell(&["getprop", p])?.trim().to_string());
        }
        s.props = props;
        step(fr_en("applis du système", "system apps"));
        s.system = self.names(&["-s"])?;
        if s.system.is_empty() {
            return Err(fr_en("le téléphone n'a donné aucune appli système", "the phone did not list any system app").into());
        }
        step(fr_en("applis désactivées", "disabled apps"));
        s.disabled = self.names(&["-d"])?;
        step(fr_en("applis installées", "installed apps"));
        for l in self.packages(&["-3", "-i"])? {
            if let Some(p) = l.split_whitespace().next() {
                s.user.insert(p.into(), installer(&l));
            }
        }
        step(fr_en("applis retirées", "removed apps"));
        match self.names(&["-s", "-u"]) {
            Ok(all) => s.removed = all.into_iter().filter(|p| !s.installed(p)).collect(),
            Err(_) => s.gaps.push(fr_en("applis retirées : lecture refusée", "removed apps: reading denied").into()),
        }
        step(fr_en("applis en service", "apps in use"));
        self.roles(&mut s);
        Ok(s)
    }

    /// Clavier, lanceur, téléphone, SMS… en service : à ne jamais retirer.
    fn roles(&self, s: &mut Snapshot) {
        let home = ["cmd", "package", "resolve-activity", "--brief", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.HOME"];
        match self.shell(&home).ok().as_deref().and_then(component) {
            Some(p) => s.roles.push(("écran d'accueil".into(), p)),
            None => s.gaps.push(fr_en("écran d'accueil en service : lecture impossible", "home screen in use: cannot be read").into()),
        }
        for (role, key, needed) in [
            ("clavier", "default_input_method", true),
            ("téléphone", "dialer_default_application", false),
            ("SMS", "sms_default_application", false),
            ("accessibilité", "enabled_accessibility_services", false),
            ("lecture des notifications", "enabled_notification_listeners", false),
        ] {
            let v = self.shell(&["settings", "get", "secure", key]).unwrap_or_default();
            let l: Vec<String> = v.trim().split(':').filter_map(package).collect();
            if l.is_empty() && needed {
                let r = crate::report::role(role);
                s.gaps.push(tr!("{r} en service : lecture impossible", "{r} in use: cannot be read"));
            }
            s.roles.extend(l.into_iter().map(|p| (role.to_string(), p)));
        }
    }
}

/// Dernière ligne « paquet/activité » de `resolve-activity --brief`.
fn component(out: &str) -> Option<String> {
    out.lines().rev().find(|l| l.contains('/')).and_then(package).filter(|p| p != "android")
}

/// « paquet/.Classe » → « paquet ».
fn package(s: &str) -> Option<String> {
    let p = s.trim().split('/').next()?.trim();
    (p.contains('.') && valid(p)).then(|| p.to_string())
}

/// Un nom de paquet correct ne contient rien que le shell du téléphone interpréterait.
pub fn valid(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}
