pub mod actions;
pub mod apks;
pub mod device;
pub mod jobs;
pub mod report;
pub mod settings;

use std::path::PathBuf;
use std::sync::Arc;

use droiddiag::adb::{Adb, Device, Phone};
use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;

use actions::{ActionEvent, ActionJob, Actions};
use apks::{ApkEvent, Apks};
use device::{Discovery, discover, load_snapshot, read_phone};
use jobs::{JobCoordinator, JobPoll, Jobs};
use report::{LoadedReport, Reports};
use settings::Settings;

pub enum Command {
    Discover,
    RetryDiscovery,
    OpenPhone(String),
    OpenSnapshot(PathBuf),
    Close,
    ReplaceRules(Arc<Rules>),
    RebuildReport,
    SetKeep {
        package: String,
        keep: bool,
    },
    RefreshUndo,
    WorkerDisconnected,
    SetAction {
        package: String,
        kind: droiddiag::action::Kind,
        selected: bool,
    },
    SetActionKind {
        package: String,
        kind: droiddiag::action::Kind,
    },
    SetAllActions(bool),
    ClearActionPlan,
    RemoveAction(String),
    RemoveInstead,
    PrepareActionPreview,
    PrepareUndo,
    PrepareUncopiedRemoval,
    SetBackupAcknowledged(bool),
    SetWipe(bool),
    SetUnlockName(String),
    UnlockDangerous,
    ConfirmAction,
    CancelActionPrompt,
    StopAction,
    ShowLastActionResult,
    ScanApks(PathBuf),
    SetApkSelected {
        package: String,
        selected: bool,
    },
    SetAllApks(bool),
    SaveApkSelection,
    CloseApkSelection,
    InstallApks,
    SendSelectedApks,
    SendRefusedInstallApks,
    SendSavedApks(Vec<String>),
    StopApkOperation,
    SetPurgeAll(bool),
    RequestPurge(bool),
    CancelPurge,
    ConfirmPurge(bool),
    RequestDeleteCopies(bool),
    CancelDeleteCopies,
    ConfirmDeleteCopies(bool),
    SetLanguage(bool),
    UpdateUadList,
    ClearSettingsStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Discovery,
    PhoneRead,
    ActionApply,
    ApkScan,
    ApkInstall,
    ApkSend,
    UadUpdate,
}

impl Activity {
    fn label(self) -> &'static str {
        match self {
            Self::Discovery => {
                droiddiag::lang::fr_en("recherche des téléphones…", "looking for phones…")
            }
            Self::PhoneRead => {
                droiddiag::lang::fr_en("lecture du téléphone…", "reading the phone…")
            }
            Self::ActionApply => droiddiag::lang::fr_en("application…", "applying…"),
            Self::ApkScan => droiddiag::lang::fr_en("lecture des APK…", "reading the APKs…"),
            Self::ApkInstall => droiddiag::lang::fr_en("installation…", "installing…"),
            Self::ApkSend => {
                droiddiag::lang::fr_en("copie vers le téléphone…", "copying to the phone…")
            }
            Self::UadUpdate => droiddiag::lang::fr_en(
                "téléchargement de la liste UAD-NG…",
                "downloading the UAD-NG list…",
            ),
        }
    }
}

#[derive(Debug)]
pub enum ControllerError {
    Busy,
    Failed(String),
}

enum Event {
    Devices(Result<Vec<Device>, String>),
    Read(Result<(Phone, Snapshot), String>),
    Progress(String),
    Action(ActionEvent),
    Apk(ApkEvent),
    UadUpdated(Result<Rules, String>),
}

pub struct ControllerState {
    discovery: Discovery,
    reports: Reports,
    error: Option<String>,
    pending: bool,
    activity: Option<Activity>,
    progress: Option<String>,
    report_revision: u64,
    report_same: bool,
    actions: Actions,
    apks: Apks,
    settings: Settings,
}

impl ControllerState {
    pub fn devices(&self) -> &[Device] {
        self.discovery.devices()
    }
    pub fn report(&self) -> Option<&LoadedReport> {
        self.reports.state()
    }
    pub fn report_handle(&self) -> Option<Arc<LoadedReport>> {
        self.reports.handle()
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn activity(&self) -> Option<Activity> {
        self.activity
    }
    pub fn progress(&self) -> Option<&str> {
        self.progress.as_deref()
    }
    pub fn discovery_started(&self) -> bool {
        self.discovery.started()
    }
    pub fn should_retry_discovery(&self) -> bool {
        self.discovery.should_retry()
    }
    pub fn report_revision(&self) -> u64 {
        self.report_revision
    }
    pub fn report_same(&self) -> bool {
        self.report_same
    }
    pub fn actions(&self) -> &Actions {
        &self.actions
    }
    pub fn action_error(&self) -> Option<String> {
        self.reports
            .state()
            .and_then(|report| self.actions.validation_error(report))
    }
    pub fn apks(&self) -> &Apks {
        &self.apks
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn saved_apks_for_action(&self) -> Vec<droiddiag::apk::Saved> {
        match (self.reports.state(), self.actions.last_result()) {
            (Some(report), Some(result)) => self.apks.restore_apks(report, result),
            _ => Vec::new(),
        }
    }

    fn report_changed(&mut self, same: bool) {
        self.report_revision = self.report_revision.wrapping_add(1);
        self.report_same = same;
        self.apks.report_changed(same);
    }
}

pub struct Controller {
    adb: Adb,
    store: Store,
    rules: Arc<Rules>,
    jobs: Jobs<Event>,
    state: ControllerState,
}

impl Controller {
    pub fn new(adb: Adb, store: Store, rules: Rules, auto_open: bool) -> Self {
        Self::with_coordinator(adb, store, rules, auto_open, JobCoordinator::default())
    }

    pub fn with_coordinator(
        adb: Adb,
        store: Store,
        rules: Rules,
        auto_open: bool,
        coordinator: JobCoordinator,
    ) -> Self {
        Self::with_shared_rules(adb, store, Arc::new(rules), auto_open, coordinator)
    }

    pub fn with_shared_rules(
        adb: Adb,
        store: Store,
        rules: Arc<Rules>,
        auto_open: bool,
        coordinator: JobCoordinator,
    ) -> Self {
        let mut controller = Self {
            adb,
            store,
            rules,
            jobs: Jobs::with_coordinator(coordinator),
            state: ControllerState {
                discovery: Discovery::new(auto_open),
                reports: Reports::default(),
                error: None,
                pending: false,
                activity: None,
                progress: None,
                report_revision: 0,
                report_same: false,
                actions: Actions::default(),
                apks: Apks::default(),
                settings: Settings::default(),
            },
        };
        controller.refresh_settings();
        controller
    }

    pub fn state(&self) -> &ControllerState {
        &self.state
    }
    pub fn rules(&self) -> &Arc<Rules> {
        &self.rules
    }

    pub fn busy(&self) -> bool {
        self.jobs.busy()
    }

    pub fn visible_label(&self, delay: std::time::Duration) -> Option<&str> {
        self.jobs.visible_label(delay)
    }

    pub fn dispatch(&mut self, command: Command) -> Result<(), ControllerError> {
        if self.jobs.busy()
            && !matches!(
                &command,
                Command::StopAction
                    | Command::StopApkOperation
                    | Command::CancelActionPrompt
                    | Command::CancelPurge
                    | Command::CancelDeleteCopies
                    | Command::ClearSettingsStatus
            )
        {
            return Err(ControllerError::Busy);
        }
        let action_command = matches!(
            &command,
            Command::SetAction { .. }
                | Command::SetActionKind { .. }
                | Command::SetAllActions(_)
                | Command::ClearActionPlan
                | Command::RemoveAction(_)
                | Command::RemoveInstead
                | Command::PrepareActionPreview
                | Command::PrepareUndo
                | Command::PrepareUncopiedRemoval
                | Command::SetBackupAcknowledged(_)
                | Command::SetWipe(_)
                | Command::SetUnlockName(_)
                | Command::UnlockDangerous
                | Command::ConfirmAction
                | Command::CancelActionPrompt
                | Command::StopAction
                | Command::ShowLastActionResult
        );
        let apk_command = matches!(
            &command,
            Command::ScanApks(_)
                | Command::SetApkSelected { .. }
                | Command::SetAllApks(_)
                | Command::SaveApkSelection
                | Command::CloseApkSelection
                | Command::InstallApks
                | Command::SendSelectedApks
                | Command::SendRefusedInstallApks
                | Command::SendSavedApks(_)
                | Command::StopApkOperation
        );
        let settings_command = matches!(
            &command,
            Command::SetPurgeAll(_)
                | Command::RequestPurge(_)
                | Command::CancelPurge
                | Command::ConfirmPurge(_)
                | Command::RequestDeleteCopies(_)
                | Command::CancelDeleteCopies
                | Command::ConfirmDeleteCopies(_)
                | Command::SetLanguage(_)
                | Command::UpdateUadList
                | Command::ClearSettingsStatus
        );
        if action_command {
            self.state.settings.clear_status();
            self.state.apks.clear_status();
        }
        if apk_command {
            self.state.actions.clear_status();
            self.state.settings.clear_status();
        }
        if settings_command {
            self.state.actions.clear_status();
            self.state.apks.clear_status();
        }
        match command {
            Command::Discover => self.start_discovery(false)?,
            Command::RetryDiscovery => self.start_discovery(true)?,
            Command::OpenPhone(serial) => {
                let adb = self.adb.clone();
                self.state.actions.invalidate_confirmation();
                if self.state.reports.prepare_phone(&serial) {
                    self.report_changed(false);
                }
                self.state.error = None;
                if !self
                    .jobs
                    .start(false, Activity::PhoneRead.label(), move |tx| {
                        let result = read_phone(&adb, &serial, &mut |step| {
                            let _ = tx.send(Event::Progress(step.into()));
                        });
                        let _ = tx.send(Event::Read(result));
                    })
                {
                    return Err(ControllerError::Busy);
                }
                self.state.pending = true;
                self.state.activity = Some(Activity::PhoneRead);
                self.state.progress = None;
            }
            Command::OpenSnapshot(path) => {
                let snapshot = load_snapshot(&path).map_err(ControllerError::Failed)?;
                self.jobs.retire_quiet();
                self.state.pending = false;
                self.state.activity = None;
                self.state.progress = None;
                self.state.discovery.disable_auto_open();
                let result = self
                    .state
                    .reports
                    .show(&self.store, &self.rules, None, snapshot);
                self.report_changed(result.as_ref().copied().unwrap_or(false));
                self.state.error = result.as_ref().err().cloned();
                result.map_err(ControllerError::Failed)?;
            }
            Command::Close => {
                self.jobs.retire_quiet();
                self.state.pending = false;
                self.state.activity = None;
                self.state.progress = None;
                self.state.discovery.disable_auto_open();
                self.state.reports.clear();
                self.report_changed(false);
                self.state.error = None;
            }
            Command::ReplaceRules(rules) => {
                if let Some(report) = self.state.reports.state() {
                    let phone = report.phone.clone();
                    let snapshot = report.report.snap.clone();
                    let result = self
                        .state
                        .reports
                        .show(&self.store, &rules, phone, snapshot);
                    self.report_changed(result.as_ref().copied().unwrap_or(false));
                    self.state.error = result.as_ref().err().cloned();
                    result.map_err(ControllerError::Failed)?;
                }
                self.rules = rules;
            }
            Command::RebuildReport => {
                let Some(report) = self.state.reports.state() else {
                    return Err(ControllerError::Failed(
                        droiddiag::lang::fr_en("aucun relevé chargé", "no report loaded").into(),
                    ));
                };
                let phone = report.phone.clone();
                let snapshot = report.report.snap.clone();
                let result = self
                    .state
                    .reports
                    .show(&self.store, &self.rules, phone, snapshot);
                self.report_changed(result.as_ref().copied().unwrap_or(false));
                self.state.error = result.as_ref().err().cloned();
                result.map_err(ControllerError::Failed)?;
            }
            Command::SetKeep { package, keep } => {
                self.state
                    .reports
                    .set_keep(&self.rules, &package, keep)
                    .map_err(ControllerError::Failed)?;
                self.report_changed(true);
                self.state.error = None;
            }
            Command::RefreshUndo => {
                self.state.reports.refresh_undo(&self.rules);
                self.report_changed(true);
            }
            Command::WorkerDisconnected => {
                self.state.reports.clear();
                self.report_changed(false);
                self.state.error = Some(
                    droiddiag::lang::fr_en(
                        "le travail s'est interrompu (erreur interne) : relire le téléphone",
                        "the work was interrupted (internal error): read the phone again",
                    )
                    .into(),
                );
            }
            Command::SetAction {
                package,
                kind,
                selected,
            } => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_action(report, package, kind, selected)
                    .map_err(ControllerError::Failed)?;
            }
            Command::SetActionKind { package, kind } => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_kind(report, package, kind)
                    .map_err(ControllerError::Failed)?;
            }
            Command::SetAllActions(on) => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_all(report, on)
                    .map_err(ControllerError::Failed)?;
            }
            Command::ClearActionPlan => {
                Self::live_report(&self.state.reports)?;
                self.state.actions.clear();
            }
            Command::RemoveAction(package) => {
                Self::live_report(&self.state.reports)?;
                self.state.actions.remove(&package);
            }
            Command::RemoveInstead => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .remove_instead(report)
                    .map_err(ControllerError::Failed)?;
            }
            Command::PrepareActionPreview => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .prepare_plan(report, self.state.report_revision)
                    .map_err(ControllerError::Failed)?;
            }
            Command::PrepareUndo => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .prepare_undo(report, self.state.report_revision)
                    .map_err(ControllerError::Failed)?;
            }
            Command::PrepareUncopiedRemoval => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .prepare_uncopied(report, self.state.report_revision)
                    .map_err(ControllerError::Failed)?;
            }
            Command::SetBackupAcknowledged(acknowledged) => {
                Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_backup_acknowledged(acknowledged)
                    .map_err(ControllerError::Failed)?;
            }
            Command::SetWipe(wipe) => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_wipe(wipe, report)
                    .map_err(ControllerError::Failed)?;
            }
            Command::SetUnlockName(typed_name) => {
                Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .set_unlock_name(typed_name)
                    .map_err(ControllerError::Failed)?;
            }
            Command::UnlockDangerous => {
                let report = Self::live_report(&self.state.reports)?;
                self.state
                    .actions
                    .unlock_dangerous(report)
                    .map_err(ControllerError::Failed)?;
            }
            Command::ConfirmAction => self.confirm_action()?,
            Command::CancelActionPrompt => self.state.actions.cancel_prompt(),
            Command::StopAction => self.state.actions.request_stop(),
            Command::ShowLastActionResult => self
                .state
                .actions
                .show_last_result()
                .map_err(ControllerError::Failed)?,
            Command::ScanApks(path) => {
                let report = Self::live_report(&self.state.reports)?;
                let (phone, snapshot) = (report.phone.clone().unwrap(), report.report.snap.clone());
                self.state.apks.scan(
                    phone,
                    snapshot,
                    path,
                    self.state.report_revision,
                    &mut self.jobs,
                )?;
                self.state.pending = true;
                self.state.activity = Some(Activity::ApkScan);
                self.state.progress = None;
            }
            Command::SetApkSelected { package, selected } => self
                .state
                .apks
                .set_selected(package, selected)
                .map_err(ControllerError::Failed)?,
            Command::SetAllApks(selected) => self
                .state
                .apks
                .set_all_selected(selected)
                .map_err(ControllerError::Failed)?,
            Command::SaveApkSelection => {
                self.state
                    .apks
                    .save_selection()
                    .map_err(ControllerError::Failed)?;
            }
            Command::CloseApkSelection => self.state.apks.close_selection(),
            Command::InstallApks => {
                let report = Self::live_report(&self.state.reports)?;
                let (phone, snapshot, folder) = apks::install_folder_for_report(report);
                self.state
                    .apks
                    .start_install(phone, snapshot, folder, &mut self.jobs)?;
                self.state.pending = true;
                self.state.activity = Some(Activity::ApkInstall);
                self.state.progress = None;
            }
            Command::SendSelectedApks => {
                let phone = Self::live_report(&self.state.reports)?
                    .phone
                    .clone()
                    .unwrap();
                apks::start_send_candidates(&mut self.state.apks, phone, &mut self.jobs)?;
                self.state.pending = true;
                self.state.activity = Some(Activity::ApkSend);
                self.state.progress = None;
            }
            Command::SendRefusedInstallApks => {
                let phone = Self::live_report(&self.state.reports)?
                    .phone
                    .clone()
                    .unwrap();
                let candidates = self.state.apks.refused_install_candidates();
                if candidates.is_empty() {
                    return Err(ControllerError::Failed(
                        droiddiag::lang::fr_en(
                            "aucun APK refusé à copier",
                            "no refused APKs to copy",
                        )
                        .into(),
                    ));
                }
                self.state
                    .apks
                    .start_send_candidates(phone, candidates, &mut self.jobs)?;
                self.state.pending = true;
                self.state.activity = Some(Activity::ApkSend);
                self.state.progress = None;
            }
            Command::SendSavedApks(packages) => {
                let report = Self::live_report(&self.state.reports)?;
                let phone = report.phone.clone().unwrap();
                let saved = self.state.apks.saved_by_packages(report, &packages)?;
                self.state
                    .apks
                    .start_send_saved(phone, saved, &mut self.jobs)?;
                self.state.pending = true;
                self.state.activity = Some(Activity::ApkSend);
                self.state.progress = None;
            }
            Command::StopApkOperation => self
                .state
                .apks
                .request_stop()
                .map_err(ControllerError::Failed)?,
            Command::SetPurgeAll(all) => {
                self.state.settings.set_purge_all(all);
                self.refresh_settings();
            }
            Command::RequestPurge(all) => self
                .state
                .settings
                .request_purge(all)
                .map_err(ControllerError::Failed)?,
            Command::CancelPurge => self.state.settings.cancel_purge(),
            Command::ConfirmPurge(all) => {
                if self.state.settings.purge_confirmation() != Some(all) {
                    let error = droiddiag::lang::fr_en(
                        "la confirmation de purge a expiré",
                        "the purge confirmation has expired",
                    );
                    self.state.settings.set_status(error);
                    return Err(ControllerError::Failed(error.into()));
                }
                let result =
                    self.state
                        .settings
                        .confirm_purge(all, &self.store, self.state.reports.state());
                if self
                    .state
                    .reports
                    .state()
                    .is_some_and(|report| report.phone.is_some())
                {
                    self.state.reports.refresh_undo(&self.rules);
                    self.report_changed(true);
                } else {
                    self.refresh_settings();
                }
                match result {
                    Ok(status) => self.state.settings.set_status(status),
                    Err(error) => {
                        self.state.settings.set_status(error.clone());
                        return Err(ControllerError::Failed(error));
                    }
                }
            }
            Command::RequestDeleteCopies(all) => self
                .state
                .settings
                .request_delete_copies(all)
                .map_err(ControllerError::Failed)?,
            Command::CancelDeleteCopies => self.state.settings.cancel_delete_copies(),
            Command::ConfirmDeleteCopies(all) => {
                if self.state.settings.copies_confirmation() != Some(all) {
                    let error = droiddiag::lang::fr_en(
                        "la confirmation d'effacement a expiré",
                        "the deletion confirmation has expired",
                    );
                    self.state.settings.set_status(error);
                    return Err(ControllerError::Failed(error.into()));
                }
                let result = self
                    .state
                    .settings
                    .confirm_delete_copies(all, self.state.reports.state());
                if let Some(report) = self.state.reports.state() {
                    let phone = report.phone.clone();
                    let snapshot = report.report.snap.clone();
                    let refreshed =
                        self.state
                            .reports
                            .show(&self.store, &self.rules, phone, snapshot);
                    self.report_changed(refreshed.as_ref().copied().unwrap_or(false));
                    self.state.error = refreshed.err();
                } else {
                    self.refresh_settings();
                }
                match result {
                    Ok(status) => self.state.settings.set_status(status),
                    Err(error) => {
                        self.state.settings.set_status(error.clone());
                        return Err(ControllerError::Failed(error));
                    }
                }
            }
            Command::SetLanguage(english) => {
                droiddiag::lang::set(english);
                let status = self
                    .store
                    .save_setting("lang", if english { "en" } else { "fr" })
                    .err()
                    .unwrap_or_default();
                if let Some(report) = self.state.reports.state() {
                    let phone = report.phone.clone();
                    let snapshot = report.report.snap.clone();
                    let refreshed =
                        self.state
                            .reports
                            .show(&self.store, &self.rules, phone, snapshot);
                    self.report_changed(refreshed.as_ref().copied().unwrap_or(false));
                    self.state.error = refreshed.err();
                }
                self.state.settings.set_status(status);
            }
            Command::UpdateUadList => {
                let url = droiddiag::uad::URL;
                let dir = self.store.base.clone();
                if !self
                    .jobs
                    .start(false, Activity::UadUpdate.label(), move |tx| {
                        let _ = tx.send(Event::UadUpdated(droiddiag::uad::update(url, &dir)));
                    })
                {
                    return Err(ControllerError::Busy);
                }
                self.state.pending = true;
                self.state.activity = Some(Activity::UadUpdate);
                self.state.progress = None;
            }
            Command::ClearSettingsStatus => self.state.settings.clear_status(),
        }
        Ok(())
    }

    fn live_report(reports: &Reports) -> Result<&LoadedReport, ControllerError> {
        let report = reports.state().ok_or_else(|| {
            ControllerError::Failed(
                droiddiag::lang::fr_en("aucun relevé chargé", "no report loaded").into(),
            )
        })?;
        if report.phone.is_none() {
            return Err(ControllerError::Failed(
                droiddiag::lang::fr_en(
                    "connecter un téléphone avant de le modifier",
                    "connect a phone before changing it",
                )
                .into(),
            ));
        }
        Ok(report)
    }

    fn report_changed(&mut self, same: bool) {
        self.state.report_changed(same);
        let report = self.state.reports.handle();
        self.state.actions.report_changed(report.as_deref(), same);
        self.state.settings.report_changed();
        self.refresh_settings();
    }

    fn refresh_settings(&mut self) {
        let report = self.state.reports.handle();
        self.state.settings.refresh(&self.store, report.as_deref());
    }

    fn finish_uad_update(&mut self, result: Result<Rules, String>) {
        self.state.pending = false;
        self.state.activity = None;
        self.state.progress = None;
        match result {
            Err(error) => self.state.settings.set_status(droiddiag::tr!(
                "liste inchangée : {error}",
                "list unchanged: {error}"
            )),
            Ok(rules) => {
                let old = self.rules.clone();
                let rules = Arc::new(rules);
                let status = self.state.settings.uad_status(
                    &old,
                    &rules,
                    self.state.reports.state().map(|loaded| &loaded.report),
                );
                let current = self
                    .state
                    .reports
                    .state()
                    .map(|loaded| (loaded.phone.clone(), loaded.report.snap.clone()));
                self.rules = rules.clone();
                if let Some((phone, snapshot)) = current {
                    let refreshed = self
                        .state
                        .reports
                        .show(&self.store, &rules, phone, snapshot);
                    self.report_changed(refreshed.as_ref().copied().unwrap_or(false));
                    self.state.error = refreshed.err();
                }
                self.state.settings.set_status(status);
            }
        }
    }

    fn confirm_action(&mut self) -> Result<(), ControllerError> {
        let report = Self::live_report(&self.state.reports)?;
        let job = self
            .state
            .actions
            .confirm(report, self.state.report_revision, Arc::clone(&self.rules))
            .map_err(ControllerError::Failed)?;
        let ActionJob {
            phone,
            snapshot,
            choices,
            rules,
            folder,
            ops,
            stop,
        } = job;
        let phone_serial = phone.serial.clone();
        let running_ops = ops.clone();
        let running_stop = Arc::clone(&stop);
        if !self
            .jobs
            .start(false, Activity::ActionApply.label(), move |tx| {
                let report = droiddiag::report::analyse(snapshot, &rules, &choices)
                    .with_folder(&folder, &rules);
                let result = droiddiag::action::apply(
                    &phone,
                    &report,
                    &folder,
                    &ops,
                    true,
                    &stop,
                    &mut |event| {
                        let event = match event {
                            droiddiag::action::Event::Start { n, op, .. } => {
                                ActionEvent::Start { n, op: op.clone() }
                            }
                            droiddiag::action::Event::Step(step) => ActionEvent::Step(step.into()),
                            droiddiag::action::Event::End { op, result } => ActionEvent::End {
                                op: op.clone(),
                                result,
                            },
                        };
                        let _ = tx.send(Event::Action(event));
                    },
                );
                let _ = tx.send(Event::Action(ActionEvent::Finished(result)));
            })
        {
            return Err(ControllerError::Busy);
        }
        self.state
            .actions
            .started(running_ops, running_stop, phone_serial);
        self.state.pending = true;
        self.state.activity = Some(Activity::ActionApply);
        self.state.progress = None;
        Ok(())
    }

    fn start_discovery(&mut self, retry: bool) -> Result<(), ControllerError> {
        if retry {
            self.state.discovery.reset();
        }
        let first = self.state.discovery.begin();
        let adb = self.adb.clone();
        if !self
            .jobs
            .start(!first, Activity::Discovery.label(), move |tx| {
                let _ = tx.send(Event::Devices(discover(&adb, first)));
            })
        {
            return Err(ControllerError::Busy);
        }
        self.state.pending = true;
        self.state.activity = Some(Activity::Discovery);
        self.state.progress = None;
        self.state.error = None;
        Ok(())
    }

    pub fn poll(&mut self) {
        loop {
            match self.jobs.poll_classified(|event| {
                matches!(
                    event,
                    Event::Devices(_)
                        | Event::Read(_)
                        | Event::Action(ActionEvent::Finished(_))
                        | Event::Apk(
                            ApkEvent::Scanned { .. }
                                | ApkEvent::Installed { .. }
                                | ApkEvent::Sent { .. }
                        )
                        | Event::UadUpdated(_)
                )
            }) {
                JobPoll::Idle | JobPoll::Pending => break,
                JobPoll::Disconnected => {
                    let activity = self.state.activity;
                    if activity == Some(Activity::UadUpdate) {
                        self.state.pending = false;
                        self.state.activity = None;
                        self.state.progress = None;
                        self.state.settings.set_status(droiddiag::lang::fr_en(
                            "liste inchangée : la mise à jour s'est interrompue",
                            "list unchanged: the update was interrupted",
                        ));
                        break;
                    }
                    let reread = matches!(
                        self.state.activity,
                        Some(
                            Activity::ActionApply
                                | Activity::ApkScan
                                | Activity::ApkInstall
                                | Activity::ApkSend
                        )
                    );
                    let serial =
                        self.state.reports.state().and_then(|report| {
                            report.phone.as_ref().map(|phone| phone.serial.clone())
                        });
                    self.state.pending = false;
                    self.state.activity = None;
                    self.state.progress = None;
                    self.state.reports.clear();
                    self.report_changed(false);
                    if activity == Some(Activity::ActionApply) {
                        self.state.actions.disconnected();
                    }
                    if reread {
                        if let Some(serial) = serial {
                            let _ = self.dispatch(Command::OpenPhone(serial));
                        }
                    }
                    self.state.error = Some(
                        droiddiag::lang::fr_en(
                            "le travail s'est interrompu (erreur interne) : relire le téléphone",
                            "the work was interrupted (internal error): read the phone again",
                        )
                        .into(),
                    );
                    break;
                }
                JobPoll::Message(event) => match event {
                    Event::Progress(progress) => self.state.progress = Some(progress),
                    Event::Action(event) => {
                        if let Some(result) = self.state.actions.handle_event(event) {
                            let serial = self.state.reports.state().and_then(|report| {
                                report.phone.as_ref().map(|phone| phone.serial.clone())
                            });
                            self.state.pending = false;
                            self.state.activity = None;
                            self.state.progress = None;
                            self.state.actions.finish(result);
                            if let Some(serial) = serial {
                                let _ = self.dispatch(Command::OpenPhone(serial));
                            }
                        }
                    }
                    Event::Devices(result) => {
                        self.state.pending = false;
                        self.state.activity = None;
                        self.state.progress = None;
                        match self.state.discovery.complete(result) {
                            Ok(Some(serial)) => {
                                self.state.error = None;
                                if let Err(error) = self.dispatch(Command::OpenPhone(serial)) {
                                    self.state.error = Some(match error {
                                        ControllerError::Busy => droiddiag::lang::fr_en(
                                            "un travail est déjà en cours",
                                            "a job is already running",
                                        )
                                        .into(),
                                        ControllerError::Failed(error) => error,
                                    });
                                }
                            }
                            Ok(None) => self.state.error = None,
                            Err(error) => self.state.error = Some(error),
                        }
                    }
                    Event::Read(result) => {
                        self.state.pending = false;
                        self.state.activity = None;
                        self.state.progress = None;
                        let result =
                            self.state
                                .reports
                                .read_result(&self.store, &self.rules, result);
                        self.report_changed(result.as_ref().copied().unwrap_or(false));
                        self.state.error = result.err();
                    }
                    Event::Apk(event) => {
                        let terminal = matches!(
                            &event,
                            ApkEvent::Scanned { .. }
                                | ApkEvent::Installed { .. }
                                | ApkEvent::Sent { .. }
                        );
                        let report = self.state.reports.state();
                        let reread =
                            self.state
                                .apks
                                .handle_event(event, report, self.state.report_revision);
                        if terminal {
                            self.state.pending = false;
                            self.state.activity = None;
                            self.state.progress = None;
                        }
                        if let Some(serial) = reread {
                            let _ = self.dispatch(Command::OpenPhone(serial));
                        }
                    }
                    Event::UadUpdated(result) => self.finish_uad_update(result),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_uad_update_keeps_the_current_rules_and_surfaces_status() {
        let root = std::env::temp_dir().join(format!("droiddiag-uad-error-{}", std::process::id()));
        let mut controller = Controller::new(
            Adb::find(None),
            Store::new(Some(root.clone())),
            Rules::builtin(),
            false,
        );
        let date = controller.rules.date.clone();
        controller.state.pending = true;
        controller.state.activity = Some(Activity::UadUpdate);

        controller.finish_uad_update(Err("offline".into()));

        assert_eq!(controller.rules.date, date);
        assert!(!controller.state.pending());
        assert_eq!(controller.state.activity(), None);
        assert!(
            controller
                .state
                .settings()
                .status()
                .unwrap()
                .contains("offline")
        );
        std::fs::remove_dir_all(root)
            .unwrap_or_else(|error| assert_eq!(error.kind(), std::io::ErrorKind::NotFound));
    }
}
