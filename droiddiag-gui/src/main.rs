//! `droiddiag-gui` — fenêtre du diagnostic Android (egui / eframe 0.38).
//!
//! À gauche les applis par groupe, à droite le détail
//! et, dessous, les actions préparées. Rien n'est coché d'office, rien ne part sans
//! aperçu. Toute la logique vit dans `droiddiag` ; ici, que de l'affichage.
//!   droiddiag-gui [relevé.txt] [--dir DOSSIER] [--adb PROGRAMME] [--lang fr|en]

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use droiddiag::action::{self, Kind, Op};
use droiddiag::apk;
use droiddiag::lang::{self, english, fr_en};
use droiddiag::tr;
use droiddiag::adb::Adb;
use droiddiag::install::{self, Change};
use droiddiag::report::{GROUPS, Group, Item, Report, Risk, State, View, summary};
use droiddiag::rules::Rules;
use droiddiag::store::Store;
use droiddiag::uad;
use droiddiag_gui::controller::actions::{ActionLines, ActionPrompt};
use droiddiag_gui::controller::apks::ApkOperation;
use droiddiag_gui::controller::report::LoadedReport as Done;
use droiddiag_gui::controller::{Command, Controller, ControllerError};
use droiddiag_gui::StartupOptions;
use eframe::egui::{self, Color32, RichText};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const RED: Color32 = Color32::from_rgb(225, 85, 85);
const ORANGE: Color32 = Color32::from_rgb(220, 150, 0);
/// « Retirer » : le rouge est réservé aux échecs et aux applis dangereuses.
const BLUE: Color32 = Color32::from_rgb(95, 165, 235);
const GREEN: Color32 = Color32::from_rgb(90, 180, 90);

fn send_label() -> &'static str {
    fr_en("Envoyer l'APK…", "Send APK…")
}
fn send_hint() -> &'static str {
    fr_en("dans ses téléchargements, pour l'installer à la main quand le téléphone refuse l'installation par câble", "into its downloads, to install it by hand when the phone refuses installation by cable")
}

fn main() -> eframe::Result {
    // une valeur de --lang inconnue laisse la langue du système
    let _ = lang::start();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 760.0]).with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    let title = title();
    eframe::run_native(&title, opts, Box::new(|_cc| Ok(Box::new(App::from_args()))))
}

fn title() -> String {
    tr!("droiddiag {} — diagnostic et débloat d'un téléphone Android", "droiddiag {} — check and debloat an Android phone", droiddiag::VERSION)
}


#[derive(Clone)]
enum Row {
    Head(Group, usize, usize),
    Line(usize),
}

struct App {
    /// Partagées avec le travail en arrière-plan : mêmes règles à l'écran et à l'action.
    rules: Arc<Rules>,
    store: Store,
    controller: Controller,
    report_revision: u64,
    view: View,
    filter: String,
    folded: HashSet<Group>,
    sel: Option<String>,
    status: String,
    error: Option<String>,
    scroll_to_sel: bool,
    /// Le curseur est dans le filtre.
    typing: bool,
    /// « Garder » coché pendant l'affichage, enregistré juste après.
    ask_keep: Option<(String, bool)>,
    /// Copie d'APK à déposer sur le téléphone, demandée pendant l'affichage.
    ask_send: Option<String>,
    show_apk_result: bool,
    apk_result_seen: Option<Instant>,
    /// Dossier d'APK donné au lancement.
    first_apks: Option<PathBuf>,
    show_settings: bool,
    /// Part de la hauteur donnée aux actions.
    split: f32,
    split_moved: bool,
}

impl App {
    fn from_args() -> App {
        let StartupOptions { file, dir, adb, apks } = StartupOptions::parse(std::env::args_os().skip(1));
        let store = Store::new(dir);
        let (rules, warn) = uad::load(&store.base);
        let split = store.split();
        let rules = Arc::new(rules);
        let adb = Adb::find(adb);
        let controller = Controller::with_shared_rules(adb.clone(), Store::new(Some(store.base.clone())), rules.clone(), file.is_none(), Default::default());
        let mut app = App {
            rules,
            store,
            controller,
            report_revision: 0,
            view: View::Normal,
            filter: String::new(),
            folded: HashSet::new(),
            sel: None,
            status: warn.unwrap_or_default(),
            error: None,
            scroll_to_sel: false,
            typing: false,
            ask_keep: None,
            ask_send: None,
            show_apk_result: false,
            apk_result_seen: None,
            first_apks: apks,
            show_settings: false,
            split,
            split_moved: false,
        };
        match file {
            Some(f) => app.open_file(f),
            None => app.look(),
        }
        app
    }


    fn look(&mut self) {
        if let Err(error) = self.controller.dispatch(Command::Discover) {
            self.error = Some(Self::controller_error(error));
        }
    }

    fn retry_discovery(&mut self) {
        if let Err(error) = self.controller.dispatch(Command::RetryDiscovery) {
            self.error = Some(Self::controller_error(error));
        }
    }

    fn open(&mut self, serial: &str) {
        match self.controller.dispatch(Command::OpenPhone(serial.into())) {
            Ok(()) => {
                self.error = None;
                self.sync_report_change();
            }
            Err(error) => self.error = Some(Self::controller_error(error)),
        }
    }

    fn open_file(&mut self, f: PathBuf) {
        match self.controller.dispatch(Command::OpenSnapshot(f.clone())) {
            Ok(()) => {
                self.sync_report_change();
                self.status = tr!("relevé {} : sans téléphone, rien ne peut être modifié", "saved state {}: without a phone, nothing can be changed", f.display());
            }
            Err(e) => {
                self.sync_report_change();
                self.error = Some(tr!("{} : {}", "{}: {}", f.display(), Self::controller_error(e)));
            }
        }
    }

    fn pick_file(&mut self) {
        if let Some(f) = rfd::FileDialog::new().set_title(fr_en("Relevé à étudier", "Saved state to study")).add_filter(fr_en("texte", "text"), &["txt"]).pick_file() {
            self.error = None;
            self.open_file(f);
        }
    }

    fn report(&self) -> Option<Arc<Done>> {
        self.controller.state().report_handle()
    }

    fn sync_report_change(&mut self) -> bool {
        let state = self.controller.state();
        if state.report_revision() == self.report_revision {
            return false;
        }
        self.report_revision = state.report_revision();
        let Some(loaded) = state.report_handle() else {
            self.sel = None;
            return false;
        };
        let report = &loaded.report;
        self.sel = self.sel.take().filter(|p| report.get(p).is_some());
        true
    }

    fn controller_error(error: ControllerError) -> String {
        match error {
            ControllerError::Busy => fr_en("un travail est déjà en cours", "a job is already running").into(),
            ControllerError::Failed(error) => error,
        }
    }

    fn close(&mut self) {
        if let Err(error) = self.controller.dispatch(Command::Close) {
            self.error = Some(Self::controller_error(error));
            return;
        }
        self.sync_report_change();
        self.sel = None;
        self.show_apk_result = false;
        self.status.clear();
        self.look();
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.controller.poll();
        let updated_rules = self.controller.rules().clone();
        if !Arc::ptr_eq(&self.rules, &updated_rules) {
            self.rules = updated_rules;
        }
        if self.controller.state().pending() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        let loaded = self.sync_report_change();
        if loaded && self.report().is_some_and(|report| report.phone.is_some())
            && let Some(dir) = self.first_apks.take()
        {
            self.scan_apks(dir);
        }
        let latest_apk_result = match self.controller.state().apks().operation() {
            Some(ApkOperation::Installed { since, .. } | ApkOperation::Sent { since, .. }) => Some(*since),
            _ => None,
        };
        if latest_apk_result.is_some() && latest_apk_result != self.apk_result_seen {
            self.apk_result_seen = latest_apk_result;
            self.show_apk_result = true;
        }
        // sur l'écran d'accueil, un téléphone branché apparaît tout seul
        if self.report().is_none() && self.controller.state().should_retry_discovery() {
            self.look();
        }
        if self.report().is_none() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn busy(&self) -> bool {
        self.controller.busy()
    }


    /// Dossier d'APK à installer : celui déjà ouvert, relu, sinon celui que l'utilisateur choisit.
    fn open_apks(&mut self, other: bool) {
        let current = self.controller.state().apks().folder().map(|folder| folder.dir().to_path_buf());
        let dir = match current {
            Some(dir) if !other => Some(dir),
            a => {
                let d = rfd::FileDialog::new().set_title(fr_en("Dossier d'APK à installer", "Folder of APKs to install"));
                a.iter().fold(d, |d, dir| d.set_directory(dir)).pick_folder()
            }
        };
        if let Some(d) = dir {
            self.scan_apks(d);
        }
    }

    fn scan_apks(&mut self, dir: PathBuf) {
        self.show_apk_result = false;
        if let Err(error) = self.controller.dispatch(Command::ScanApks(dir)) {
            self.status = Self::controller_error(error);
        }
    }

    /// Liste des APK d'un dossier : à cocher, avec les avertissements. Sert aussi d'aperçu.
    fn apks_window(&mut self, ctx: &egui::Context) {
        if !self.controller.state().apks().selection_open() || self.controller.state().actions().prompt().is_some() || self.report().is_none_or(|d| d.phone.is_none()) {
            return;
        }
        let Some(a) = self.controller.state().apks().folder() else { return };
        let (mut close, mut other, mut go) = (false, false, false);
        let mut send = false;
        let mut commands = Vec::new();
        let busy = self.busy();
        let xiaomi = self.xiaomi();
        let saved = a.found().chosen.as_ref().is_some_and(|chosen| *chosen == a.selected().union(&a.kept()).cloned().collect());
        egui::Modal::new(egui::Id::unique("apks")).show(ctx, |ui| {
            let screen = ctx.content_rect().size();
            ui.set_width((screen.x - 80.0).min(860.0));
            ui.heading(fr_en("Installer des APK", "Install APKs"));
            ui.horizontal(|ui| {
                other = ui.add_enabled(!busy, egui::Button::new(fr_en("Choisir dossier…", "Choose folder…"))).clicked();
                ui.add(egui::Label::new(RichText::new(a.dir().display().to_string()).weak()).truncate());
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height((screen.y - 290.0).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
                for c in &a.found().list {
                    ui.horizontal(|ui| {
                        let mut on = a.is_selected(c.pkg());
                        if ui.checkbox(&mut on, "").changed() {
                            commands.push(Command::SetApkSelected { package: c.pkg().into(), selected: on });
                        }
                        let col = match c.change {
                            Change::New => GREEN,
                            Change::Update => BLUE,
                            Change::Older => ORANGE,
                            Change::Same | Change::Unknown => ui.visuals().weak_text_color(),
                        };
                        ui.colored_label(col, c.change.label());
                        ui.label(c.pkg());
                        ui.weak(c.versions());
                    });
                    ui.indent(("apk", c.pkg()), |ui| {
                        let b = c.app.base();
                        let n = c.app.parts.len();
                        let parts = if n > 1 { tr!(", {n} morceaux", ", {n} parts") } else { String::new() };
                        let f = b.fingerprint().unwrap_or_default();
                        ui.weak(tr!("{}{parts} · {} Mo · signature {}…", "{}{parts} · {} MB · signature {}…", file_name(&b.file), apk::mb(c.app.parts.iter().map(|p| p.bytes).sum()), f.get(..16).unwrap_or_default()))
                            .on_hover_text(tr!("{}\n\nEmpreinte SHA-256 du certificat, à comparer avec celle publiée par le projet :\n{f}", "{}\n\nSHA-256 fingerprint of the certificate, to compare with the one published by the project:\n{f}", b.file.display()));
                        for t in &c.notes {
                            warn(ui, ORANGE, t);
                        }
                    });
                }
                for p in a.found().missing() {
                    warn(ui, ORANGE, &tr!("{p} : dans la sélection enregistrée, mais son APK n'est pas dans ce dossier", "{p}: in the saved selection, but its APK is not in this folder"));
                }
                if !a.found().skipped.is_empty() {
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(tr!("{}", "{}", droiddiag::lang::counted(a.found().skipped.len(), "fichier écarté", "fichiers écartés", "file set aside", "files set aside"))).default_open(a.found().list.is_empty()).show(ui, |ui| {
                        for (f, why) in &a.found().skipped {
                            ui.add(egui::Label::new(tr!("{} : {why}", "{}: {why}", file_name(f))).wrap()).on_hover_text(f.display().to_string());
                        }
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let todo = || a.found().list.iter().filter(|c| c.change != Change::Same).map(|c| c.pkg().to_string());
                if ui.add_enabled(todo().any(|p| !a.is_selected(&p)), egui::Button::new(fr_en("Tout cocher", "Tick all"))).on_hover_text(fr_en("sauf ce qui est déjà à jour", "except what is already up to date")).clicked() {
                    commands.push(Command::SetAllApks(true));
                }
                if ui.add_enabled(!a.selected().is_empty(), egui::Button::new(fr_en("Tout décocher", "Untick all"))).clicked() {
                    commands.push(Command::SetAllApks(false));
                }
                let hint = tr!("note ce qui est coché dans {}, à côté des APK : la sélection sera reprise sur un autre téléphone", "writes what is ticked to {}, next to the APKs: the selection will be used again on another phone", install::LIST);
                if ui.add_enabled(a.dir().is_dir() && !a.selected().is_empty(), egui::Button::new(fr_en("Enregistrer", "Save"))).on_hover_text(hint).clicked() {
                    commands.push(Command::SaveApkSelection);
                }
                if saved {
                    ui.weak(fr_en("sélection enregistrée", "selection saved"));
                }
            });
            ui.add_space(4.0);
            ui.label(fr_en("Garde l'écran du téléphone allumé : il peut demander d'accepter chaque installation.", "Keep the phone's screen on: it may ask you to accept each installation."));
            if xiaomi {
                ui.weak(fr_en("Xiaomi exige l'option « Installer via USB ». Sans elle, copie les APK sur le téléphone et ouvre-les un par un.", "Xiaomi requires the “Install via USB” option. Without it, copy the APKs to the phone and open them one by one."));
            }
            ui.weak(fr_en("Une nouvelle appli peut être retirée ensuite avec « Revenir en arrière ». Une mise à jour ne s'annule pas.", "A new app can be removed afterwards with “Undo”. An update cannot be undone."));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let some = !busy && !a.selected().is_empty();
                go = ui.add_enabled(some, egui::Button::new(tr!("Installer ({})", "Install ({})", a.selected().len()))).clicked();
                send = ui.add_enabled(some, egui::Button::new(fr_en("Envoyer", "Send"))).on_hover_text(send_hint()).clicked();
                close = ui.button(fr_en("Fermer", "Close")).on_hover_text(fr_en("ce qui est coché le reste", "what is ticked stays ticked")).clicked();
            });
        });
        for command in commands {
            if let Err(error) = self.controller.dispatch(command) {
                self.status = Self::controller_error(error);
                return;
            }
        }
        if go {
            if let Err(error) = self.controller.dispatch(Command::InstallApks) {
                self.error = Some(Self::controller_error(error));
            } else {
                self.show_apk_result = true;
            }
        } else if send {
            if let Err(error) = self.controller.dispatch(Command::SendSelectedApks) {
                self.error = Some(Self::controller_error(error));
            } else {
                self.show_apk_result = true;
            }
        } else if other {
            self.open_apks(true);
        } else if close {
            if let Err(error) = self.controller.dispatch(Command::CloseApkSelection) {
                self.error = Some(Self::controller_error(error));
            }
        }
    }

    fn xiaomi(&self) -> bool {
        self.report().is_some_and(|d| d.report.snap.prop("ro.product.manufacturer").eq_ignore_ascii_case("xiaomi"))
    }

    fn send_saved(&mut self, packages: Vec<String>) {
        if let Err(error) = self.controller.dispatch(Command::SendSavedApks(packages)) {
            self.error = Some(Self::controller_error(error));
        }
    }

    fn keep(&mut self, pkg: &str, keep: bool) {
        if let Err(e) = self.controller.dispatch(Command::SetKeep { package: pkg.into(), keep }) {
            self.status = Self::controller_error(e);
            return;
        }
        self.sync_report_change();
        if keep {
            if let Err(error) = self.controller.dispatch(Command::RemoveAction(pkg.into())) {
                self.status = Self::controller_error(error);
            }
        }
        self.status = tr!("{pkg} : {}", "{pkg}: {}", if keep { fr_en("gardée", "kept") } else { fr_en("peut de nouveau être proposée", "can be proposed again") });
    }

    fn rows(&self, r: &Report) -> Vec<Row> {
        let f = self.filter.trim().to_lowercase();
        let mut out = Vec::new();
        for g in GROUPS.into_iter().filter(|g| self.view.shows(*g)) {
            let total = r.count(g);
            let l: Vec<usize> = (0..r.items.len()).filter(|&n| r.items[n].group == g && matches_filter(&r.items[n], &f)).collect();
            if l.is_empty() {
                continue;
            }
            out.push(Row::Head(g, l.len(), total));
            if !self.folded.contains(&g) {
                out.extend(l.into_iter().map(Row::Line));
            }
        }
        out
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let (mut reread, mut leave, mut file, mut apks) = (None, false, false, false);
            ui.add_enabled_ui(!self.busy(), |ui| {
                ui.menu_button(fr_en("Ouvrir…", "Open…"), |ui| {
                    if ui.button(fr_en("Un autre téléphone…", "Another phone…")).clicked() {
                        leave = true;
                        ui.close();
                    }
                    if ui.button(fr_en("Un relevé enregistré…", "A saved state…")).clicked() {
                        file = true;
                        ui.close();
                    }
                });
                if let Some(p) = self.report().and_then(|d| d.phone.clone())
                    && ui.button(fr_en("Relire", "Read again")).on_hover_text(fr_en("relit le téléphone", "reads the phone again")).clicked()
                {
                    reread = Some(p.serial.clone());
                }
                if self.report().is_some_and(|d| d.phone.is_some())
                    && ui.button(fr_en("Installer des APK…", "Install APKs…")).on_hover_text(fr_en("choisir un dossier d'APK, comparer au téléphone, cocher", "choose a folder of APKs, compare with the phone, tick")).clicked()
                {
                    apks = true;
                }
            });
            if let Some(d) = self.report() {
                let s = &d.report.snap;
                ui.label(RichText::new(s.model()).strong()).on_hover_text(tr!("nom de code : {}", "code name: {}", s.prop("ro.product.device")));
                ui.label(tr!(
                    "Android {} · {} · correctifs {} · bootloader {}",
                    "Android {} · {} · patches {} · bootloader {}",
                    s.prop("ro.build.version.release"),
                    s.prop("ro.build.version.incremental"),
                    s.prop("ro.build.version.security_patch"),
                    d.report.lock_text()
                ));
                if d.phone.is_none() {
                    ui.colored_label(ORANGE, fr_en("relevé, sans téléphone", "saved state, no phone"));
                }
            }
            self.spinner(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.selectable_label(self.show_settings, fr_en("⚙ Paramètres", "⚙ Settings")).clicked() {
                    self.show_settings = !self.show_settings;
                    let _ = self.controller.dispatch(Command::CancelPurge);
                    let _ = self.controller.dispatch(Command::CancelDeleteCopies);
                }
            });
            if leave {
                self.close();
            } else if apks {
                self.open_apks(false);
            } else if file {
                self.pick_file();
            } else if let Some(s) = reread {
                self.open(&s);
            }
        });
        if let Some(d) = self.report() {
            ui.horizontal(|ui| {
                ui.label(fr_en("Montrer :", "Show:"));
                ui.selectable_value(&mut self.view, View::Normal, fr_en("l'essentiel", "essentials")).on_hover_text(fr_en("ce qui appelle une décision, et ce qui est déjà fait", "what needs a decision, and what is already done"));
                ui.selectable_value(&mut self.view, View::Proposed, fr_en("les propositions", "proposals")).on_hover_text(fr_en("premier et deuxième lot", "first and second batch"));
                ui.selectable_value(&mut self.view, View::All, fr_en("tout", "everything")).on_hover_text(fr_en("applis du système comprises", "including system apps"));
                ui.separator();
                let n = d.report.count(Group::First) + d.report.count(Group::Second);
                let proposed = droiddiag::lang::counted(n, "appli proposée", "applis proposées", "app proposed", "apps proposed");
                let total = droiddiag::lang::counted(d.report.items.len(), "appli", "applis", "app", "apps");
                let disabled = droiddiag::lang::counted(d.report.count(Group::Off), "appli désactivée ou retirée", "applis désactivées ou retirées", "app disabled or removed", "apps disabled or removed");
                ui.label(tr!("{} sur {}", "{} out of {}", proposed, total));
                ui.weak(tr!("· {}", "· {}", disabled));
            });
            for g in &d.report.snap.gaps {
                ui.colored_label(ORANGE, format!("[!] {g}"));
            }
        }
        ui.add_space(3.0);
    }

    fn spinner(&self, ui: &mut egui::Ui) {
        if let Some(label) = self.controller.visible_label(Duration::from_millis(400)) {
            ui.add(egui::Spinner::new());
            let progress = self.controller.state().progress().map(|step| tr!("lecture : {step}…", "reading: {step}…"));
            ui.label(progress.as_deref().unwrap_or(label));
        }
    }

    fn list(&mut self, ui: &mut egui::Ui, d: &Done, rows: &[Row]) {
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.label(fr_en("Filtre :", "Filter:"));
            let w = ui.available_width() - 32.0;
            let edit = egui::TextEdit::singleline(&mut self.filter).desired_width(w).hint_text(fr_en("nom ou raison…", "name or reason…"));
            self.typing = ui.add(edit).has_focus();
            if ui.button("x").on_hover_text(fr_en("effacer le filtre", "clear the filter")).clicked() {
                self.filter.clear();
            }
        });
        ui.separator();
        if rows.is_empty() {
            ui.weak(if self.filter.trim().is_empty() { fr_en("rien à montrer ici", "nothing to show here") } else { fr_en("rien ne correspond au filtre", "nothing matches the filter") });
        }
        let row_h = ui.spacing().interact_size.y;
        let mut area = egui::ScrollArea::vertical().id_salt("lignes").auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_to_sel)
            && let Some(n) = rows.iter().position(|x| matches!(x, Row::Line(k) if Some(&d.report.items[*k].pkg) == self.sel.as_ref()))
        {
            area = area.vertical_scroll_offset(((n as f32 + 0.5) * (row_h + ui.spacing().item_spacing.y) - ui.available_height() / 2.0).max(0.0));
        }
        let live = d.phone.is_some();
        area.show_rows(ui, row_h, rows.len(), |ui, range| {
            for row in &rows[range] {
                match row {
                    Row::Head(g, n, total) => self.head(ui, d, *g, *n, *total),
                    Row::Line(k) => self.line(ui, &d.report, &d.report.items[*k], live),
                }
            }
        });
    }

    fn head(&mut self, ui: &mut egui::Ui, d: &Done, g: Group, n: usize, total: usize) {
        ui.horizontal(|ui| {
            let mut toggle = ui.small_button(if self.folded.contains(&g) { "[+]" } else { "[-]" }).clicked();
            let count = if n == total { total.to_string() } else { tr!("{n} sur {total}", "{n} of {total}") };
            let t = RichText::new(format!("{} ({count})", g.title())).strong();
            toggle |= ui.add(egui::Label::new(t).sense(egui::Sense::click())).on_hover_text(g.legend()).clicked();
            if toggle && !self.folded.remove(&g) {
                self.folded.insert(g);
            }
            // seuls les lots vérifiés se cochent d'un coup
            if d.phone.is_some() && matches!(g, Group::First | Group::Second) {
                let l: Vec<&Item> = d.report.items.iter().filter(|i| i.group == g && i.can_disable().is_ok()).collect();
                let all = l.iter().all(|i| self.planned(&i.pkg));
                if ui.small_button(if all { fr_en("tout décocher", "untick all") } else { fr_en("tout cocher", "tick all") }).clicked() {
                    for i in l {
                        self.tick(i, d.report.best(i), !all);
                        if matches!(self.controller.state().actions().prompt(), Some(ActionPrompt::Unlock { .. })) {
                            break;
                        }
                    }
                }
            }
        });
    }

    fn line(&mut self, ui: &mut egui::Ui, r: &Report, i: &Item, live: bool) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            let (kind, allowed) = match i.state {
                State::Active => (r.best(i), i.can_disable()),
                _ => (Kind::Restore, i.can_restore()),
            };
            let allowed = if live { allowed } else { Err(fr_en("brancher le téléphone pour agir", "connect the phone to act").into()) };
            let mut on = self.planned(&i.pkg);
            let cb = ui.add_enabled(allowed.is_ok(), egui::Checkbox::without_text(&mut on));
            let cb = match &allowed {
                Ok(()) if kind != Kind::Restore && !i.risk().text().is_empty() => cb.on_hover_text(tr!("{} : {}", "{}: {}", kind.label(), i.risk().text())),
                Ok(()) => cb.on_hover_text(kind.label()),
                Err(e) => cb.on_disabled_hover_text(e),
            };
            if cb.changed() {
                self.tick(i, kind, on);
            }
            let sel = self.sel.as_deref() == Some(&i.pkg);
            // sur la ligne choisie, le gris serait illisible
            let text = if sel { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
            let weak = if sel { text } else { ui.visuals().weak_text_color() };
            let font = egui::TextStyle::Button.resolve(ui.style());
            let mut job = egui::text::LayoutJob::default();
            let fmt = |c| egui::TextFormat { font_id: font.clone(), color: c, ..Default::default() };
            job.append(&i.pkg, 0.0, fmt(color(i, text, weak)));
            job.append(&summary(i), 12.0, fmt(weak.lerp_to_gamma(text, 0.45)));
            if ui.add(egui::Button::selectable(sel, job).truncate()).clicked() {
                self.sel = Some(i.pkg.clone());
            }
        });
    }

    fn detail(&mut self, ui: &mut egui::Ui, d: &Done) {
        let Some(i) = self.sel.as_deref().and_then(|p| d.report.get(p)) else {
            ui.heading(fr_en("Détail", "Details"));
            ui.label(fr_en("Choisis une appli à gauche (clic, ou flèches ↑ ↓).", "Choose an app on the left (click, or ↑ ↓ keys)."));
            ui.weak(fr_en("Coche ce que tu veux changer. Rien n'est coché d'avance, et rien ne part sans aperçu.", "Tick what you want to change. Nothing is ticked in advance, and nothing happens without a preview."));
            return;
        };
        let live = d.phone.is_some();
        egui::ScrollArea::vertical().id_salt("detail").auto_shrink([false, false]).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(&i.pkg).heading()).wrap());
            ui.weak(tr!("{} : {}", "{}: {}", i.group.title(), i.group.legend()));
            ui.add_space(6.0);
            ui.add(egui::Label::new(&i.advice.why).wrap());
            if !i.roles.is_empty() {
                ui.colored_label(ORANGE, tr!("En service comme : {}", "In use as: {}", i.roles_text()));
            }
            ui.add_space(6.0);
            let mut fields = vec![(fr_en("État", "State"), i.state_text().to_string()), (fr_en("Origine", "Origin"), i.origin())];
            if let Some((r, _)) = &i.advice.uad {
                fields.push((fr_en("Avis d'UAD-NG", "UAD-NG advice"), uad_word(r).into()));
            }
            grid(ui, &i.pkg, &fields);
            ui.add_space(8.0);
            if i.state == State::Active {
                // l'outil prévient, l'utilisateur décide
                match i.risk() {
                    Risk::Danger(t) if t != i.advice.why => warn(ui, RED, &t),
                    Risk::Danger(_) => warn(ui, RED, fr_en("Le téléphone peut ne plus démarrer. À déverrouiller d'abord.", "The phone may no longer start. Unlock it first.")),
                    Risk::Warn(t) => warn(ui, ORANGE, &t),
                    Risk::Note(_) | Risk::None => {}
                }
                // inutile de proposer ce que ce téléphone refuse toujours
                if d.report.best(i) == Kind::Disable {
                    self.plan_box(ui, i, Kind::Disable, live, fr_en("Désactiver", "Disable"), fr_en("l'appli et ses données restent sur le téléphone", "the app and its data stay on the phone"));
                }
                self.uninstall_box(ui, d, i, live);
                let mut kept = i.kept;
                let can_keep = i.kept || matches!(i.group, Group::First | Group::Second | Group::Choice | Group::Uad);
                if can_keep && ui.checkbox(&mut kept, fr_en("Garder", "Keep")).on_hover_text(fr_en("ne plus la proposer sur ce téléphone", "no longer propose it on this phone")).changed() {
                    self.ask_keep = Some((i.pkg.clone(), kept));
                }
            } else {
                if let Some(t) = i.restore_note() {
                    warn(ui, ORANGE, t);
                }
                self.plan_box(ui, i, Kind::Restore, live, fr_en("Restaurer", "Restore"), "");
                if i.state == State::Removed && i.saved {
                    let b = ui.add_enabled(live && !self.busy(), egui::Button::new(send_label())).on_hover_text(send_hint());
                    if b.clicked() {
                        self.ask_send = Some(i.pkg.clone());
                    }
                }
                if i.state == State::Disabled {
                    self.uninstall_box(ui, d, i, live);
                }
            }
            if let Some((_, t)) = i.advice.uad.as_ref().filter(|(_, t)| !t.is_empty()) {
                ui.add_space(8.0);
                ui.label(RichText::new(fr_en("Texte d'UAD-NG (en anglais)", "UAD-NG text")).strong());
                ui.add(egui::Label::new(t).wrap().selectable(true));
            }
            ui.add_space(8.0);
            if ui.button(fr_en("Copier", "Copy")).on_hover_text(fr_en("copier le nom du paquet", "copy package name")).clicked() {
                ui.ctx().copy_text(i.pkg.clone());
                self.status = fr_en("nom copié", "name copied").into();
            }
        });
    }

    fn planned(&self, pkg: &str) -> bool {
        self.controller.state().actions().planned(pkg)
    }

    fn tick(&mut self, i: &Item, kind: Kind, on: bool) {
        if let Err(error) = self.controller.dispatch(Command::SetAction { package: i.pkg.clone(), kind, selected: on }) {
            self.error = Some(Self::controller_error(error));
        }
    }

    fn uninstall_box(&mut self, ui: &mut egui::Ui, d: &Done, i: &Item, live: bool) {
        let (label, hint) = if !i.system {
            (fr_en("Retirer (garder l'APK)", "Remove (save APK)"), fr_en("l'APK est copié sur l'ordinateur pour pouvoir la remettre ; ses données sont gardées, sauf choix contraire dans l'aperçu", "the APK is backed up to the computer so it can be restored; its data is kept unless you choose otherwise in the preview"))
        } else if d.report.locked {
            (fr_en("Retirer", "Remove"), fr_en("l'appli peut être remise, ses données sont gardées", "the app can be restored, its data is kept"))
        } else {
            (fr_en("Retirer si besoin", "Remove if needed"), fr_en("si la désactivation est refusée ; l'appli peut être remise, ses données sont gardées", "if disabling is refused; the app can be restored, its data is kept"))
        };
        self.plan_box(ui, i, Kind::Uninstall, live, label, hint);
    }

    fn plan_box(&mut self, ui: &mut egui::Ui, i: &Item, kind: Kind, live: bool, label: &str, hint: &str) {
        let mut on = self.controller.state().actions().plan().get(&i.pkg).is_some_and(|a| a.on && a.kind == kind);
        let r = ui.add_enabled(live, egui::Checkbox::new(&mut on, label));
        if !hint.is_empty() {
            r.clone().on_hover_text(hint);
        }
        if r.changed() {
            self.tick(i, kind, on);
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui, d: &Done) {
        // garde sa hauteur même vide
        ui.set_min_height(ui.available_height());
        ui.add_space(4.0);
        let plan = self.controller.state().actions().plan().clone();
        let problem = self.controller.state().action_error();
        let apk_result_time = match self.controller.state().apks().operation() {
            Some(ApkOperation::Installed { since, .. } | ApkOperation::Sent { since, .. }) => Some(*since),
            _ => None,
        };
        let action_result_time = self.controller.state().actions().last_result().map(|result| result.since);
        let has_result = apk_result_time.is_some() || action_result_time.is_some();
        let show_apk_result = apk_result_time.is_some_and(|since| action_result_time.is_none_or(|action_since| since > action_since));
        let mut commands = Vec::new();
        let mut show_install_result = false;
        ui.horizontal_wrapped(|ui| {
            let n = plan.values().filter(|a| a.on).count();
            ui.label(RichText::new(fr_en("Actions préparées", "Planned actions")).strong());
            let selected = droiddiag::lang::counted(n, "action cochée", "actions cochées", "action selected", "actions selected");
            let total = droiddiag::lang::counted(plan.len(), "action prévue", "actions prévues", "planned action", "planned actions");
            ui.label(tr!("{} sur {}", "{} out of {}", selected, total));
            let ready = d.phone.is_some() && !self.busy();
            if ui.add_enabled(ready && n > 0 && problem.is_none(), egui::Button::new(fr_en("Appliquer…", "Apply…"))).on_hover_text(fr_en("montre d'abord un aperçu", "shows a preview first")).clicked() {
                commands.push(Command::PrepareActionPreview);
            }
            let all = plan.values().all(|a| a.on || a.forced);
            if ui.add_enabled(!plan.is_empty() && !all, egui::Button::new(fr_en("Tout cocher", "Tick all"))).clicked() {
                commands.extend(plan.iter().filter(|(_, a)| !a.forced).map(|(package, action)| Command::SetAction { package: package.clone(), kind: action.kind, selected: true }));
            }
            if ui.add_enabled(n > 0, egui::Button::new(fr_en("Tout décocher", "Untick all"))).on_hover_text(fr_en("les applis restent dans la liste", "the apps stay in the list")).clicked() {
                commands.push(Command::SetAllActions(false));
            }
            if ui.add_enabled(!plan.is_empty(), egui::Button::new(fr_en("Vider", "Clear"))).on_hover_text(fr_en("enlève tout de cette liste, sans toucher au téléphone", "takes everything off this list, without touching the phone")).clicked() {
                commands.push(Command::ClearActionPlan);
            }
            let to_remove = |p: &String, a: &droiddiag_gui::controller::actions::PlannedAction| a.on && a.kind == Kind::Disable && d.report.get(p).is_some_and(|i| i.can_uninstall().is_ok());
            if plan.iter().any(|(p, a)| to_remove(p, a))
                && ui.button(fr_en("Retirer plutôt", "Remove instead")).on_hover_text(fr_en("passe de « désactiver » à « retirer » tout ce qui est coché", "switches everything ticked from “disable” to “remove”")).clicked()
            {
                commands.push(Command::RemoveInstead);
            }
            ui.separator();
            if has_result && ui.button(fr_en("Résultat…", "Result…")).on_hover_text(fr_en("ce que la dernière opération a fait, appli par appli", "what the last operation did, app by app")).clicked() {
                if show_apk_result { show_install_result = true; } else { commands.push(Command::ShowLastActionResult); }
            }
            let b = ui.add_enabled(ready && d.undo.is_some(), egui::Button::new(fr_en("Annuler…", "Undo…")));
            let b = b.on_hover_text(d.undo.as_ref().map_or(String::new(), |(j, l)| tr!("annule la dernière opération : {}, {}", "undoes the last operation: {}, {}", droiddiag::lang::counted(l.len(), "appli", "applis", "app", "apps"), file_name(j))));
            if b.on_disabled_hover_text(fr_en("rien à annuler sur ce téléphone", "nothing to undo on this phone")).clicked() {
                commands.push(Command::PrepareUndo);
            }
        });
        if let Some(e) = &problem {
            warn(ui, RED, e);
        }
        ui.separator();
        if plan.is_empty() {
            ui.weak(fr_en("Aucune. Coche des applis dans la liste de gauche.", "None. Tick apps in the list on the left."));
        }
        let mut changed_plan = Vec::new();
        let mut removed = Vec::new();
        egui::ScrollArea::vertical().id_salt("actions").auto_shrink([false, false]).show(ui, |ui| {
            for (p, a) in &plan {
                ui.horizontal(|ui| {
                    let mut on = a.on;
                    if ui.checkbox(&mut on, "").changed() {
                        changed_plan.push(Command::SetAction { package: p.clone(), kind: a.kind, selected: on });
                    }
                    let c = if on { kind_color(a.kind) } else { ui.visuals().weak_text_color() };
                    let available = d.report.get(p).map_or(Vec::new(), |i| droiddiag_gui::controller::actions::kinds(&d.report, i));
                    let mut kind = a.kind;
                    if available.len() > 1 {
                        let text = RichText::new(a.kind.label()).color(c);
                        egui::ComboBox::from_id_salt(("action", p)).width(90.0).selected_text(text).show_ui(ui, |ui| {
                            for k in available {
                                ui.selectable_value(&mut kind, k, k.label());
                            }
                        });
                    } else {
                        ui.colored_label(c, a.kind.label());
                    }
                    if ui.small_button("x").on_hover_text(fr_en("enlever de cette liste", "take off this list")).clicked() {
                        removed.push(Command::RemoveAction(p.clone()));
                    }
                    if kind != a.kind {
                        changed_plan.push(Command::SetActionKind { package: p.clone(), kind });
                    }
                    let name = if on { RichText::new(p) } else { RichText::new(p).weak() };
                    if ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click())).on_hover_text(fr_en("voir le détail", "see the details")).clicked() {
                        self.sel = Some(p.clone());
                    }
                });
            }
        });
        commands.extend(changed_plan);
        commands.extend(removed);
        if show_install_result {
            self.show_apk_result = true;
        }
        for command in commands {
            if let Err(error) = self.controller.dispatch(command) {
                self.status = Self::controller_error(error);
                break;
            }
            if matches!(self.controller.state().actions().prompt(), Some(ActionPrompt::Unlock { .. })) {
                break;
            }
        }
    }

    fn bottom(&mut self, ui: &mut egui::Ui, d: &Done) {
        ui.horizontal(|ui| {
            ui.label(fr_en("Rapport :", "Report:"));
            if ui.button(fr_en("Enregistrer", "Save")).on_hover_text(fr_en("ce qui est affiché en ce moment (essentiel, propositions ou tout), sans le filtre", "what is shown right now (essentials, proposals or everything), without the filter")).clicked() {
                self.status = match d.folder.save_report(&d.report.to_text(self.view)) {
                    Ok(p) => tr!("rapport écrit : {}", "report written: {}", p.display()),
                    Err(e) => e,
                };
            }
            if ui.button(fr_en("Copier", "Copy")).on_hover_text(fr_en("pour le coller sur un forum", "to paste it on a forum")).clicked() {
                ui.ctx().copy_text(d.report.to_text(self.view));
                self.status = fr_en("rapport copié", "report copied").into();
            }
            if ui.button(fr_en("Dossier", "Folder")).on_hover_text(tr!("rapports, journaux et choix : {}", "reports, journals and choices: {}", d.folder.dir.display())).clicked() {
                self.status = open_folder(&d.folder.dir).err().unwrap_or_default();
            }
            ui.separator();
            let status = self.controller.state().actions().status().or_else(|| self.controller.state().settings().status()).or_else(|| self.controller.state().apks().status()).unwrap_or(&self.status);
            ui.add(egui::Label::new(status).truncate()).on_hover_text(status);
        });
    }

    /// Écran d'accueil : téléphones branchés, ou quoi faire s'il n'y en a pas.
    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        if let Some(e) = self.error.as_deref().or(self.controller.state().error()) {
            ui.add(egui::Label::new(RichText::new(tr!("erreur : {e}", "error: {e}")).color(RED)).wrap());
            ui.add_space(10.0);
        }
        if self.busy() {
            return;
        }
        if !self.status.is_empty() {
            ui.label(&self.status);
            ui.add_space(10.0);
        }
        let mut go = None;
        if self.controller.state().devices().is_empty() {
            ui.heading(fr_en("Aucun téléphone trouvé", "No phone found"));
            ui.label(fr_en("Sur le téléphone :", "On the phone:"));
            ui.label(fr_en("  1. Paramètres > À propos du téléphone : appuyer 7 fois sur le numéro de version (sur Xiaomi, la version MIUI ou HyperOS).", "  1. Settings > About phone: tap the build number 7 times (on Xiaomi, the MIUI or HyperOS version)."));
            ui.label(fr_en("  2. Options pour les développeurs : activer « Débogage USB ».", "  2. Developer options: turn on “USB debugging”."));
            ui.label(fr_en("  3. Brancher le câble, déverrouiller l'écran et accepter la demande.", "  3. Plug in the cable, unlock the screen and accept the request."));
            ui.weak(fr_en("Toujours rien : essayer un autre câble, puis le mode « Transfert de fichiers ».", "Still nothing: try another cable, then the “File transfer” mode."));
        } else {
            ui.heading(fr_en("Téléphones branchés", "Connected phones"));
            for d in self.controller.state().devices() {
                ui.horizontal(|ui| {
                    let name = if d.model.is_empty() { d.serial.clone() } else { format!("{}  ({})", d.model, d.serial) };
                    if ui.add_enabled(d.ready.is_ok(), egui::Button::new(name)).clicked() {
                        go = Some(d.serial.clone());
                    }
                    if let Err(e) = &d.ready {
                        ui.colored_label(ORANGE, e);
                    }
                });
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(fr_en("Chercher de nouveau", "Look again")).clicked() {
                self.error = None;
                self.retry_discovery();
            }
            if ui.button(fr_en("Ouvrir un relevé…", "Open a saved state…")).on_hover_text(fr_en("étudier un relevé enregistré, sans téléphone", "study a saved state, without a phone")).clicked() {
                self.pick_file();
            }
        });
        if let Some(s) = go {
            self.open(&s);
        }
    }

    /// Retient la hauteur choisie à la souris, une fois le bouton relâché.
    fn follow_split(&mut self, ui: &egui::Ui, got: f32) {
        let down = ui.input(|i| i.pointer.primary_down());
        if down && (got - self.split).abs() > 0.01 {
            (self.split, self.split_moved) = (got.clamp(0.2, 0.85), true);
        } else if !down && std::mem::take(&mut self.split_moved)
            && let Err(e) = self.store.save_split(self.split)
        {
            self.status = e;
        }
    }

    /// Fenêtre « Paramètres ».
    fn settings(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let (mut open, mut list, mut show) = (true, false, false);
        let mut speak: Option<bool> = None;
        let mut commands = Vec::new();
        let busy = self.busy();
        let settings = self.controller.state().settings();
        let mut purge_all = settings.purge_all();
        let purge_confirmation = settings.purge_confirmation();
        let copies_confirmation = settings.copies_confirmation();
        let journal_this_phone = settings.journal_this_phone().to_vec();
        let journal_all = settings.journal_all().to_vec();
        let copies = settings.copies().to_vec();
        let unneeded_copies = settings.unneeded_copies().to_vec();
        egui::Window::new(fr_en("⚙ Paramètres", "⚙ Settings")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::RIGHT_TOP, [-8.0, 34.0]).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(fr_en("Langue", "Language")).strong());
                for (en, name) in [(false, "Français"), (true, "English")] {
                    if ui.add_enabled(!busy, egui::Button::selectable(english() == en, name)).clicked() {
                        speak = Some(en);
                    }
                }
            });
            ui.separator();
            ui.label(RichText::new(fr_en("Données", "Data")).strong());
            ui.add(egui::Label::new(self.store.base.display().to_string()).wrap());
            show = ui.button(fr_en("Ouvrir dossier", "Open folder")).clicked();
            ui.separator();
            ui.label(RichText::new(fr_en("Journaux", "Journals")).strong());
            ui.weak(fr_en("Les choix et les rapports ne sont pas effacés.", "Choices and reports are not deleted."));
            if ui.add_enabled(!busy, egui::Checkbox::new(&mut purge_all, fr_en("inclure les journaux d'annulation", "include undo journals"))).changed() {
                commands.push(Command::SetPurgeAll(purge_all));
            }
            if purge_all {
                warn(ui, ORANGE, fr_en("« Revenir en arrière… » sera perdu. Les applis pourront toujours être remises une par une.", "“Undo…” will be lost. Apps can still be restored one by one."));
            }
            let mut row = |ui: &mut egui::Ui, name: &str, files: &[PathBuf], all: bool| {
                ui.horizontal(|ui| {
                    let kb = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>().div_ceil(1024);
                    ui.label(tr!("{name} : {}, {kb} Ko", "{name}: {}, {kb} KB", droiddiag::lang::counted(files.len(), "fichier", "fichiers", "file", "files")));
                    if purge_confirmation == Some(all) {
                        if ui.button(RichText::new(fr_en("Confirmer", "Confirm")).color(RED)).clicked() {
                            commands.push(Command::ConfirmPurge(all));
                        }
                        if ui.button(fr_en("Annuler", "Cancel")).clicked() {
                            commands.push(Command::CancelPurge);
                        }
                    } else if ui.add_enabled(!busy && !files.is_empty(), egui::Button::new(fr_en("Purger…", "Delete…"))).clicked() {
                        commands.push(Command::RequestPurge(all));
                    }
                });
            };
            if self.report().is_some_and(|report| report.phone.is_some()) {
                row(ui, fr_en("Ce téléphone", "This phone"), &journal_this_phone, false);
            }
            row(ui, fr_en("Tous les téléphones", "All phones"), &journal_all, true);
            ui.separator();
            ui.label(RichText::new(fr_en("Copies d'APK", "APK copies")).strong());
            let size = apk::mb(copies.iter().map(|saved| saved.bytes).sum());
            ui.label(tr!("{} · {size} Mo, pour restaurer des applis retirées.", "{} · {size} MB, used to restore removed apps.", droiddiag::lang::counted(copies.len(), "copie APK", "copies APK", "saved APK copy", "saved APK copies")));
            ui.horizontal(|ui| {
                for (all, name, selected) in [(false, fr_en("Effacer inutiles…", "Delete unused…"), &unneeded_copies), (true, fr_en("Tout effacer…", "Delete all…"), &copies)] {
                    if copies_confirmation == Some(all) {
                        if ui.button(RichText::new(tr!("Confirmer ({})", "Confirm ({})", selected.len())).color(RED)).clicked() {
                            commands.push(Command::ConfirmDeleteCopies(all));
                        }
                        if ui.button(fr_en("Annuler", "Cancel")).clicked() {
                            commands.push(Command::CancelDeleteCopies);
                        }
                    } else if ui.add_enabled(!busy && !selected.is_empty(), egui::Button::new(name)).clicked() {
                        commands.push(Command::RequestDeleteCopies(all));
                    }
                }
            });
            if copies_confirmation == Some(true) {
                warn(ui, ORANGE, fr_en("Les applis ordinaires encore retirées ne pourront plus être remises par l'outil.", "This tool will no longer be able to restore the ordinary apps that are still removed."));
            } else {
                ui.weak(fr_en("« Inutiles » : l'appli est de nouveau sur le téléphone branché.", "“Unneeded”: the app is back on the connected phone."));
            }
            ui.separator();
            ui.label(RichText::new(fr_en("Liste UAD-NG", "UAD-NG list")).strong());
            ui.horizontal(|ui| {
                ui.label(tr!("du {}, {}", "of {}, {}", uad::show_date(&self.rules.date), droiddiag::lang::counted(self.rules.len(), "paquet", "paquets", "package", "packages")));
                list = ui.add_enabled(!busy, egui::Button::new(fr_en("Mettre à jour", "Update"))).on_hover_text(fr_en("télécharge la dernière liste depuis GitHub ; sans internet, celle-ci reste en service", "downloads the latest list from GitHub; without internet, this one stays in use")).clicked();
            });
        });
        self.show_settings = open;
        if let Some(en) = speak.filter(|en| *en != english()) {
            if let Err(error) = self.controller.dispatch(Command::SetLanguage(en)) {
                self.error = Some(Self::controller_error(error));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title()));
                self.sync_report_change();
            }
        }
        if show {
            let _ = self.controller.dispatch(Command::ClearSettingsStatus);
            self.status = open_folder(&self.store.base).err().unwrap_or_default();
        }
        if list {
            commands.push(Command::UpdateUadList);
        }
        for command in commands {
            if let Err(error) = self.controller.dispatch(command) {
                self.error = Some(Self::controller_error(error));
                break;
            }
        }
    }

    fn action_dialog(&mut self, ctx: &egui::Context) -> bool {
        let Some(prompt) = self.controller.state().actions().prompt().cloned() else { return false };
        let report = self.report();
        let last = self.controller.state().actions().last_result().cloned();
        let busy = self.busy();
        let xiaomi = self.xiaomi();
        let item = |package: &str| report.as_deref().and_then(|d| d.report.get(package));
        let system = |package: &str| item(package).is_none_or(|i| i.system);
        let removed = |package: &str| item(package).is_some_and(|i| i.state == State::Removed);
        let note = |op: &Op| {
            let Some(i) = item(&op.pkg) else { return (String::new(), ORANGE) };
            match i.risk() {
                _ if op.kind == Kind::Restore => (i.restore_note().unwrap_or_default().to_string(), ORANGE),
                Risk::Danger(text) => (tr!("{} Le téléphone peut ne plus démarrer.", "{} The phone may no longer start.", text), RED),
                _ if op.bare => (fr_en("sans copie : l'outil ne pourra pas la remettre", "without a copy: this tool will not be able to restore it").into(), RED),
                Risk::Warn(text) => (text, ORANGE),
                Risk::Note(_) | Risk::None => (String::new(), ORANGE),
            }
        };
        let mut command = None;
        let mut cancel = false;
        let mut typed_update = None;
        let mut send = None;
        let mut bare = false;
        egui::Modal::new(egui::Id::unique("action-dialog")).show(ctx, |ui| {
            ui.set_width(620.0);
            match prompt {
                ActionPrompt::Unlock { op, reason, mut typed_name } => {
                    ui.heading(fr_en("Appli dangereuse", "Dangerous app"));
                    ui.label(RichText::new(&op.pkg).strong());
                    warn(ui, RED, &reason);
                    ui.label(fr_en("Si le téléphone ne démarre plus, l'annulation risque d'être impossible : il ne resterait que la réinitialisation, qui efface tout.", "If the phone no longer starts, undoing may be impossible: only a factory reset would remain, and it erases everything."));
                    ui.label(fr_en("Elle s'applique seule, suivie d'un redémarrage. C'est toi qui décides.", "It is applied alone, followed by a reboot. It is your call."));
                    ui.add_space(6.0);
                    ui.label(fr_en("Pour la déverrouiller, retape son nom :", "To unlock it, type its name:"));
                    let response = ui.add(egui::TextEdit::singleline(&mut typed_name).desired_width(f32::INFINITY));
                    response.request_focus();
                    if response.changed() {
                        typed_update = Some(typed_name.clone());
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(typed_name.trim() == op.pkg, egui::Button::new(fr_en("Déverrouiller", "Unlock"))).clicked() {
                            command = Some(Command::UnlockDangerous);
                        }
                        cancel = ui.button(fr_en("Annuler", "Cancel")).clicked();
                    });
                }
                ActionPrompt::Preview { ops, first_use, backups_acknowledged, wipe, .. } => {
                    let mut saved = backups_acknowledged;
                    let mut wipe = wipe;
                    ui.heading(tr!("Aperçu : {}", "Preview: {}", droiddiag::lang::counted(ops.len(), "action", "actions", "action", "actions")));
                    ui.add_space(4.0);
                    op_list(ui, false, ops.iter().map(|op| { let (text, color) = note(op); (op, text, color) }));
                    if ops.iter().any(|op| op.forced && op.kind != Kind::Restore) {
                        ui.label(fr_en("Noté dans un journal. Réversible seulement tant que le téléphone démarre.", "Written to a journal. Reversible only as long as the phone starts."));
                    } else if ops.iter().any(|op| op.bare) || wipe {
                        ui.label(fr_en("Noté dans un journal, mais pas entièrement réversible.", "Written to a journal, but not fully reversible."));
                    } else if ops.iter().any(|op| op.kind != Kind::Restore) {
                        ui.label(fr_en("Tout est réversible, et noté dans un journal.", "Everything is reversible, and written to a journal."));
                    }
                    let plain = |kind: Kind| ops.iter().filter(|op| op.kind == kind && !system(&op.pkg)).count();
                    if plain(Kind::Uninstall) > 0 {
                        if ops.iter().any(|op| !op.bare && op.kind == Kind::Uninstall && !system(&op.pkg)) {
                            let count = plain(Kind::Uninstall);
                            let heading = droiddiag::lang::counted(count, "appli ordinaire à retirer", "applis ordinaires à retirer", "ordinary app to remove", "ordinary apps to remove");
                            let explanation = if count == 1 {
                                tr!("L'APK est copié d'abord ; si la copie échoue, l'appli reste en place.", "Its APK is copied first; if that fails, the app stays in place.")
                            } else {
                                tr!("Les APK sont copiés d'abord ; si une copie échoue, l'appli concernée reste en place.", "APKs are copied first; if a copy fails, that app stays in place.")
                            };
                            ui.label(format!("{heading} : {explanation}"));
                            if xiaomi {
                                ui.weak(fr_en("Pour les remettre, un Xiaomi demandera l'option « Installer via USB », qui exige une carte SIM et un compte Mi.", "To restore them, a Xiaomi phone will require the “Install via USB” option, which needs a SIM card and a Mi account."));
                            }
                        }
                        if ui.checkbox(&mut wipe, fr_en("Effacer aussi leurs données (définitif)", "Also erase their data (for good)")).changed() {
                            command = Some(Command::SetWipe(wipe));
                        }
                    }
                    if ops.iter().any(|op| op.kind == Kind::Restore && removed(&op.pkg) && !system(&op.pkg)) {
                        ui.label(fr_en("Garde l'écran du téléphone allumé : il peut demander d'accepter l'installation.", "Keep the phone's screen on: it may ask you to accept the installation."));
                    }
                    if first_use && ui.checkbox(&mut saved, fr_en("Photos, contacts et messages de ce téléphone sont sauvegardés", "The photos, contacts and messages of this phone are backed up")).changed() {
                        command = Some(Command::SetBackupAcknowledged(saved));
                    }
                    if ops.iter().any(|op| op.kind == Kind::Disable) && !report.as_deref().is_some_and(|d| d.report.locked) {
                        ui.weak(fr_en("Si le téléphone interdit de désactiver une appli du système, elle sera retirée à la place.", "If the phone forbids disabling a system app, it will be removed instead."));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(saved || !first_use, egui::Button::new(fr_en("Appliquer", "Apply"))).clicked() {
                            command = Some(Command::ConfirmAction);
                        }
                        cancel = ui.button(fr_en("Annuler", "Cancel")).clicked();
                    });
                }
                ActionPrompt::Running { ops, current, lines, step, stop_requested } => {
                    ui.heading(fr_en("Application en cours", "Working"));
                    ui.weak(if current == 0 { fr_en("Vérification du téléphone avant d'agir… Laisser le câble branché.", "Checking the phone before acting… Leave the cable plugged in.") } else { fr_en("Laisser le câble branché.", "Leave the cable plugged in.") });
                    let finished = lines.iter().filter(|line| line.1.is_some()).count();
                    ui.add(egui::ProgressBar::new(finished as f32 / ops.len().max(1) as f32).text(tr!("{} sur {}", "{} of {}", current, ops.len())));
                    result_list(ui, true, &lines);
                    ui.weak(if step.is_empty() { " " } else { &step });
                    if ui.add_enabled(!stop_requested, egui::Button::new(fr_en("Arrêter", "Stop"))).on_hover_text(fr_en("après l'appli en cours", "after the current app")).clicked() {
                        command = Some(Command::StopAction);
                    }
                }
                ActionPrompt::Finished => {
                    let Some(result) = &last else {
                        cancel = true;
                        return;
                    };
                    let outcome = &result.outcome;
                    let lines = &result.lines;
                    let same_phone = report.as_deref().and_then(|d| d.phone.as_ref()).is_some_and(|phone| phone.serial == result.phone_serial);
                    let by_hand = self.controller.state().saved_apks_for_action();
                    ui.heading(if outcome.stopped.is_some() { fr_en("Arrêté avant la fin", "Stopped before the end") } else { fr_en("Terminé", "Finished") });
                    if let Some(stopped) = &outcome.stopped {
                        warn(ui, RED, stopped);
                    }
                    ui.label(RichText::new(format!("{}.", action::count_text(outcome))).strong());
                    let (bad, good): (ActionLines, ActionLines) = lines.iter().cloned().partition(|(_, result)| !matches!(result, Some(Ok(()))));
                    result_list(ui, false, &[bad, good].concat());
                    if outcome.done.iter().any(|op| op.forced) {
                        warn(ui, ORANGE, fr_en("Appli dangereuse enlevée. Avant de redémarrer, vérifie que le téléphone répond bien ; sinon, reviens en arrière tout de suite.", "Dangerous app removed. Before rebooting, check that the phone still responds well; if not, undo right away."));
                    } else if outcome.done.iter().any(|op| matches!(op.kind, Kind::Disable | Kind::Uninstall)) {
                        ui.label(fr_en("Pas besoin de redémarrer tout de suite. Fais-le avant le lot suivant, pour vérifier que tout repart bien.", "No need to reboot right away. Do it before the next batch, to check that everything still starts."));
                    }
                    if !by_hand.is_empty() {
                        ui.label(fr_en("La copie de l'APK est toujours sur l'ordinateur. Elle peut être déposée sur le téléphone, pour l'installer à la main.", "The copy of the APK is still on the computer. It can be put on the phone, to be installed by hand."));
                    }
                    ui.weak(tr!("Journal : {}", "Journal: {}", outcome.journal.display()));
                    ui.add_space(6.0);
                    let ready = result.since.elapsed() > Duration::from_secs(1);
                    if !ready {
                        ui.ctx().request_repaint_after(Duration::from_millis(200));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        cancel = ui.add_enabled(ready, egui::Button::new(fr_en("Fermer", "Close"))).clicked();
                        if !by_hand.is_empty() && ui.add_enabled(ready && !busy, egui::Button::new(send_label())).on_hover_text(send_hint()).clicked() {
                            send = Some(by_hand.iter().map(|saved| saved.pkg.clone()).collect::<Vec<_>>());
                        }
                        if same_phone && !outcome.uncopied.is_empty() && ui.add_enabled(ready && !busy, egui::Button::new(fr_en("Retirer sans copie…", "Remove without a copy…"))).on_hover_text(fr_en("montre d'abord un aperçu ; l'outil ne pourra pas les remettre", "shows a preview first; this tool will not be able to restore them")).clicked() {
                            bare = true;
                        }
                    });
                }
            }
        });
        if let Some(name) = typed_update {
            if let Err(error) = self.controller.dispatch(Command::SetUnlockName(name)) {
                self.error = Some(Self::controller_error(error));
            }
        }
        let confirm_action = matches!(command.as_ref(), Some(Command::ConfirmAction));
        if let Some(command) = command {
            match self.controller.dispatch(command) {
                Ok(()) => {
                    if confirm_action {
                        self.show_apk_result = false;
                    }
                }
                Err(error) => self.error = Some(Self::controller_error(error)),
            }
        }
        if cancel {
            if let Err(error) = self.controller.dispatch(Command::CancelActionPrompt) {
                self.error = Some(Self::controller_error(error));
            }
        } else if let Some(packages) = send {
            if let Err(error) = self.controller.dispatch(Command::CancelActionPrompt) {
                self.error = Some(Self::controller_error(error));
            } else {
                self.send_saved(packages);
                self.show_apk_result = true;
            }
        } else if bare {
            if let Err(error) = self.controller.dispatch(Command::PrepareUncopiedRemoval) {
                self.error = Some(Self::controller_error(error));
            }
        }
        true
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.show_apk_result {
            self.apk_dialog(ctx);
        } else {
            self.action_dialog(ctx);
        }
    }

    fn apk_dialog(&mut self, ctx: &egui::Context) {
        let Some(operation) = self.controller.state().apks().operation().cloned() else {
            self.show_apk_result = false;
            return;
        };
        let mut close = false;
        let mut stop = false;
        let mut send_refused = false;
        let mut reread = None;
        let busy = self.busy();
        let refused = self.controller.state().apks().refused_install_candidates();
        egui::Modal::new(egui::Id::unique("apk-result")).show(ctx, |ui| {
            ui.set_width(620.0);
            match &operation {
                ApkOperation::Installing { ops, current, lines, step, stop_requested } => {
                    ui.heading(fr_en("Installation en cours", "Installing"));
                    ui.weak(fr_en("Garde l'écran du téléphone allumé et laisse le câble branché.", "Keep the phone's screen on and leave the cable plugged in."));
                    let finished = lines.iter().filter(|line| line.1.is_some()).count();
                    ui.add(egui::ProgressBar::new(finished as f32 / ops.len().max(1) as f32).text(tr!("{} sur {}", "{} of {}", current, ops.len())));
                    result_list(ui, true, lines);
                    ui.weak(if step.is_empty() { " " } else { step });
                    if ui.add_enabled(!stop_requested, egui::Button::new(fr_en("Arrêter", "Stop"))).on_hover_text(fr_en("après l'appli en cours", "after the current app")).clicked() {
                        stop = true;
                    }
                }
                ApkOperation::Installed { result, lines, since, .. } => {
                    match result {
                        Ok(outcome) => {
                            ui.heading(if outcome.stopped.is_some() { fr_en("Arrêté avant la fin", "Stopped before the end") } else { fr_en("Terminé", "Finished") });
                            if let Some(stopped) = &outcome.stopped { warn(ui, RED, stopped); }
                            ui.label(RichText::new(format!("{}.", action::count_text(outcome))).strong());
                            let (bad, good): (ActionLines, ActionLines) = lines.iter().cloned().partition(|(_, result)| !matches!(result, Some(Ok(()))));
                            result_list(ui, false, &[bad, good].concat());
                            ui.weak(tr!("Journal : {}", "Journal: {}", outcome.journal.display()));
                            if !refused.is_empty() {
                                ui.label(fr_en("Ce téléphone refuse l'installation par câble. Les APK peuvent être déposés dans ses téléchargements, pour les installer à la main.", "This phone refuses installation by cable. The APKs can be put in its downloads, to install by hand."));
                            }
                            ui.add_space(6.0);
                            let ready = since.elapsed() > Duration::from_secs(1);
                            if !ready { ui.ctx().request_repaint_after(Duration::from_millis(200)); }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                close = ui.add_enabled(ready, egui::Button::new(fr_en("Fermer", "Close"))).clicked();
                                if !refused.is_empty() && ui.add_enabled(ready && !busy, egui::Button::new(fr_en("Envoyer", "Send"))).on_hover_text(send_hint()).clicked() {
                                    send_refused = true;
                                }
                            });
                        }
                        Err(error) => {
                            ui.heading(fr_en("Installation impossible", "Installation failed"));
                            warn(ui, RED, &tr!("rien n'a été modifié : {error}", "nothing was changed: {error}"));
                            result_list(ui, false, lines);
                            close = ui.button(fr_en("Fermer", "Close")).clicked();
                        }
                    }
                }
                ApkOperation::Sending { step, stop_requested } => {
                    ui.heading(fr_en("Copie vers le téléphone", "Copying to the phone"));
                    ui.weak(fr_en("Laisser le câble branché.", "Leave the cable plugged in."));
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.add(egui::Label::new(step.as_str()).wrap());
                    });
                    ui.add_space(6.0);
                    if ui.add_enabled(!stop_requested, egui::Button::new(fr_en("Arrêter", "Stop"))).clicked() { stop = true; }
                }
                ApkOperation::Sent { results, phone_serial, .. } => {
                    let ok = results.iter().any(|(_, result)| result.is_ok());
                    ui.heading(if ok { fr_en("Copié sur le téléphone", "Copied to the phone") } else { fr_en("Copie impossible", "Copy failed") });
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (package, result) in results {
                            ui.add_space(4.0);
                            ui.label(RichText::new(package).strong());
                            match result {
                                Ok(saved) => drop(ui.add(egui::Label::new(saved.todo()).wrap())),
                                Err(error) => warn(ui, RED, error),
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ok { reread = ui.button(fr_en("Relire", "Read again")).on_hover_text(fr_en("relit le téléphone pour vérifier", "reads the phone again to check")).clicked().then(|| phone_serial.clone()); }
                        close = ui.button(fr_en("Fermer", "Close")).clicked() || reread.is_some();
                    });
                }
            }
        });
        if stop {
            if let Err(error) = self.controller.dispatch(Command::StopApkOperation) { self.error = Some(Self::controller_error(error)); }
        }
        if send_refused {
            if let Err(error) = self.controller.dispatch(Command::SendRefusedInstallApks) {
                self.error = Some(Self::controller_error(error));
            }
        }
        if let Some(serial) = reread {
            if let Err(error) = self.controller.dispatch(Command::OpenPhone(serial)) { self.error = Some(Self::controller_error(error)); }
        }
        if close { self.show_apk_result = false; }
    }

    /// ↑ ↓ : appli précédente ou suivante (sauf pendant la saisie du filtre).
    fn keys(&mut self, ctx: &egui::Context, d: &Done, rows: &[Row]) {
        if self.typing || self.controller.state().actions().prompt().is_some() || self.controller.state().apks().selection_open() || self.show_apk_result {
            return;
        }
        let step = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) as i32 - i.key_pressed(egui::Key::ArrowUp) as i32);
        if step == 0 {
            return;
        }
        // sinon egui promène aussi son propre focus de bouton en bouton
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        let l: Vec<&String> = rows.iter().filter_map(|r| if let Row::Line(k) = r { Some(&d.report.items[*k].pkg) } else { None }).collect();
        if l.is_empty() {
            return;
        }
        let next = match self.sel.as_ref().and_then(|s| l.iter().position(|x| *x == s)) {
            Some(p) => (p as i32 + step).clamp(0, l.len() as i32 - 1) as usize,
            None => 0,
        };
        self.sel = Some(l[next].clone());
        self.scroll_to_sel = true;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll(ui.ctx());
        egui::Panel::top("haut").show(ui, |ui| self.top(ui));
        let report = self.report();
        if let Some(d) = report.as_deref() {
            egui::Panel::bottom("bas").show(ui, |ui| self.bottom(ui, d));
            let rows = self.rows(&d.report);
            self.keys(ui.ctx(), d, &rows);
            egui::Panel::left("liste").resizable(true).default_size(580.0).show(ui, |ui| self.list(ui, d, &rows));
            // part de hauteur réglable à la souris, gardée quand la fenêtre change et au lancement suivant
            let h = ui.available_height();
            let got = egui::Panel::bottom(egui::Id::unique(("actions", h as i32))).resizable(true).default_size(h * self.split).min_size(150.0).show(ui, |ui| self.actions(ui, d)).response.rect.height();
            self.follow_split(ui, got / h);
            egui::CentralPanel::default().show(ui, |ui| self.detail(ui, d));
        } else {
            egui::CentralPanel::default().show(ui, |ui| self.welcome(ui));
        }
        if let Some((p, k)) = self.ask_keep.take() {
            self.keep(&p, k);
        }
        if let Some(package) = self.ask_send.take() {
            self.send_saved(vec![package]);
            self.show_apk_result = true;
        }
        let ctx = ui.ctx().clone();
        self.settings(&ctx);
        self.apks_window(&ctx);
        self.dialogs(&ctx);
    }
}

fn matches_filter(i: &Item, f: &str) -> bool {
    let has = |s: &str| s.to_lowercase().contains(f);
    f.is_empty() || has(&i.pkg) || has(&i.advice.why) || i.advice.uad.as_ref().is_some_and(|(_, t)| has(t)) || i.roles.iter().any(|r| has(r))
}

fn color(i: &Item, text: Color32, weak: Color32) -> Color32 {
    match i.group {
        Group::First => ORANGE,
        Group::Off | Group::System | Group::Never | Group::Leave => weak,
        _ => text,
    }
}


fn warn(ui: &mut egui::Ui, c: Color32, t: &str) {
    ui.add(egui::Label::new(RichText::new(t).color(c)).wrap());
}

fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Disable => ORANGE,
        Kind::Uninstall => BLUE,
        Kind::Restore | Kind::Install => GREEN,
    }
}

fn uad_word(r: &str) -> &str {
    match r {
        "Recommended" => fr_en("retirable (Recommended)", "removable (Recommended)"),
        "Advanced" => fr_en("averti (Advanced)", "warned (Advanced)"),
        "Expert" => fr_en("expert (Expert)", "expert (Expert)"),
        "Unsafe" => fr_en("dangereux (Unsafe)", "unsafe (Unsafe)"),
        r => r,
    }
}

fn result_list(ui: &mut egui::Ui, follow: bool, lines: &ActionLines) {
    op_list(ui, follow, lines.iter().map(|(o, r)| match r {
        None => (o, "…".to_string(), Color32::GRAY),
        Some(Ok(())) => (o, fr_en("fait", "done").into(), GREEN),
        Some(Err(e)) => (o, tr!("échec : {e}", "failed: {e}"), RED),
    }));
}

/// `follow` : garder la dernière ligne visible pendant l'application.
fn op_list<'a>(ui: &mut egui::Ui, follow: bool, l: impl Iterator<Item = (&'a Op, String, Color32)>) {
    egui::ScrollArea::vertical().id_salt(("ops", follow)).max_height(300.0).stick_to_bottom(follow).auto_shrink([false, true]).show(ui, |ui| {
        for (o, note, c) in l {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(kind_color(o.kind), o.kind.label());
                ui.label(&o.pkg);
                if !note.is_empty() {
                    ui.colored_label(c, note);
                }
            });
        }
    });
}

/// Tableau « champ : valeur ». `id` change avec l'appli : egui garderait sinon les
/// hauteurs de la précédente.
fn grid(ui: &mut egui::Ui, id: &str, fields: &[(&str, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([12.0, 4.0]).min_col_width(100.0).show(ui, |ui| {
        for (k, v) in fields {
            ui.weak(*k);
            ui.add(egui::Label::new(v).selectable(true));
            ui.end_row();
        }
    });
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| tr!("dossier {} : {e}", "folder {}: {e}", dir.display()))?;
    let prog = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let mut c = std::process::Command::new(prog).arg(dir).spawn().map_err(|e| tr!("ouverture impossible ({e}) : {}", "cannot open ({e}): {}", dir.display()))?;
    std::thread::spawn(move || c.wait());
    Ok(())
}
