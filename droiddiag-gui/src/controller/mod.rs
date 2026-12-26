pub mod actions;
pub mod device;
pub mod jobs;
pub mod report;

use std::path::PathBuf;
use std::sync::Arc;

use droiddiag::adb::{Adb, Device, Phone};
use droiddiag::rules::Rules;
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Store;

use actions::{ActionEvent, ActionJob, Actions};
use device::{Discovery, discover, load_snapshot, read_phone};
use jobs::{JobCoordinator, JobPoll, Jobs};
use report::{LoadedReport, Reports};

pub enum Command {
    Discover,
    RetryDiscovery,
    OpenPhone(String),
    OpenSnapshot(PathBuf),
    Close,
    ReplaceRules(Arc<Rules>),
    RebuildReport,
    SetKeep { package: String, keep: bool },
    RefreshUndo,
    WorkerDisconnected,
    SetAction { package: String, kind: droiddiag::action::Kind, selected: bool },
    SetActionKind { package: String, kind: droiddiag::action::Kind },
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Discovery,
    PhoneRead,
    ActionApply,
}

impl Activity {
    fn label(self) -> &'static str {
        match self {
            Self::Discovery => droiddiag::lang::fr_en("recherche des téléphones…", "looking for phones…"),
            Self::PhoneRead => droiddiag::lang::fr_en("lecture du téléphone…", "reading the phone…"),
            Self::ActionApply => droiddiag::lang::fr_en("application…", "applying…"),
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
}

impl ControllerState {
    pub fn devices(&self) -> &[Device] { self.discovery.devices() }
    pub fn report(&self) -> Option<&LoadedReport> { self.reports.state() }
    pub fn report_handle(&self) -> Option<Arc<LoadedReport>> { self.reports.handle() }
    pub fn error(&self) -> Option<&str> { self.error.as_deref() }
    pub fn pending(&self) -> bool { self.pending }
    pub fn activity(&self) -> Option<Activity> { self.activity }
    pub fn progress(&self) -> Option<&str> { self.progress.as_deref() }
    pub fn discovery_started(&self) -> bool { self.discovery.started() }
    pub fn should_retry_discovery(&self) -> bool { self.discovery.should_retry() }
    pub fn report_revision(&self) -> u64 { self.report_revision }
    pub fn report_same(&self) -> bool { self.report_same }
    pub fn actions(&self) -> &Actions { &self.actions }
    pub fn action_error(&self) -> Option<String> { self.reports.state().and_then(|report| self.actions.validation_error(report)) }

    fn report_changed(&mut self, same: bool) {
        self.report_revision = self.report_revision.wrapping_add(1);
        self.report_same = same;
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

    pub fn with_coordinator(adb: Adb, store: Store, rules: Rules, auto_open: bool, coordinator: JobCoordinator) -> Self {
        Self::with_shared_rules(adb, store, Arc::new(rules), auto_open, coordinator)
    }

    pub fn with_shared_rules(adb: Adb, store: Store, rules: Arc<Rules>, auto_open: bool, coordinator: JobCoordinator) -> Self {
        Self {
            adb, store, rules, jobs: Jobs::with_coordinator(coordinator),
            state: ControllerState { discovery: Discovery::new(auto_open), reports: Reports::default(), error: None, pending: false, activity: None, progress: None, report_revision: 0, report_same: false, actions: Actions::default() },
        }
    }

    pub fn state(&self) -> &ControllerState { &self.state }

    pub fn busy(&self) -> bool { self.jobs.busy() }

    pub fn visible_label(&self, delay: std::time::Duration) -> Option<&str> { self.jobs.visible_label(delay) }

    pub fn dispatch(&mut self, command: Command) -> Result<(), ControllerError> {
        if self.jobs.busy() && !matches!(&command, Command::StopAction | Command::CancelActionPrompt) { return Err(ControllerError::Busy); }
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
                if !self.jobs.start(false, Activity::PhoneRead.label(), move |tx| {
                    let result = read_phone(&adb, &serial, &mut |step| { let _ = tx.send(Event::Progress(step.into())); });
                    let _ = tx.send(Event::Read(result));
                }) {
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
                let result = self.state.reports.show(&self.store, &self.rules, None, snapshot);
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
                    let result = self.state.reports.show(&self.store, &rules, phone, snapshot);
                    self.report_changed(result.as_ref().copied().unwrap_or(false));
                    self.state.error = result.as_ref().err().cloned();
                    result.map_err(ControllerError::Failed)?;
                }
                self.rules = rules;
            }
            Command::RebuildReport => {
                let Some(report) = self.state.reports.state() else {
                    return Err(ControllerError::Failed(droiddiag::lang::fr_en("aucun relevé chargé", "no report loaded").into()));
                };
                let phone = report.phone.clone();
                let snapshot = report.report.snap.clone();
                let result = self.state.reports.show(&self.store, &self.rules, phone, snapshot);
                self.report_changed(result.as_ref().copied().unwrap_or(false));
                self.state.error = result.as_ref().err().cloned();
                result.map_err(ControllerError::Failed)?;
            }
            Command::SetKeep { package, keep } => {
                self.state.reports.set_keep(&self.rules, &package, keep).map_err(ControllerError::Failed)?;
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
                self.state.error = Some(droiddiag::lang::fr_en("le travail s'est interrompu (erreur interne) : relire le téléphone", "the work was interrupted (internal error): read the phone again").into());
            }
            Command::SetAction { package, kind, selected } => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.set_action(report, package, kind, selected).map_err(ControllerError::Failed)?;
            }
            Command::SetActionKind { package, kind } => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.set_kind(report, package, kind).map_err(ControllerError::Failed)?;
            }
            Command::SetAllActions(on) => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.set_all(report, on).map_err(ControllerError::Failed)?;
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
                self.state.actions.remove_instead(report).map_err(ControllerError::Failed)?;
            }
            Command::PrepareActionPreview => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.prepare_plan(report, self.state.report_revision).map_err(ControllerError::Failed)?;
            }
            Command::PrepareUndo => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.prepare_undo(report, self.state.report_revision).map_err(ControllerError::Failed)?;
            }
            Command::PrepareUncopiedRemoval => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.prepare_uncopied(report, self.state.report_revision).map_err(ControllerError::Failed)?;
            }
            Command::SetBackupAcknowledged(acknowledged) => {
                Self::live_report(&self.state.reports)?;
                self.state.actions.set_backup_acknowledged(acknowledged).map_err(ControllerError::Failed)?;
            }
            Command::SetWipe(wipe) => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.set_wipe(wipe, report).map_err(ControllerError::Failed)?;
            }
            Command::SetUnlockName(typed_name) => {
                Self::live_report(&self.state.reports)?;
                self.state.actions.set_unlock_name(typed_name).map_err(ControllerError::Failed)?;
            }
            Command::UnlockDangerous => {
                let report = Self::live_report(&self.state.reports)?;
                self.state.actions.unlock_dangerous(report).map_err(ControllerError::Failed)?;
            }
            Command::ConfirmAction => self.confirm_action()?,
            Command::CancelActionPrompt => self.state.actions.cancel_prompt(),
            Command::StopAction => self.state.actions.request_stop(),
            Command::ShowLastActionResult => self.state.actions.show_last_result().map_err(ControllerError::Failed)?,
        }
        Ok(())
    }

    fn live_report(reports: &Reports) -> Result<&LoadedReport, ControllerError> {
        let report = reports.state().ok_or_else(|| ControllerError::Failed(droiddiag::lang::fr_en("aucun relevé chargé", "no report loaded").into()))?;
        if report.phone.is_none() {
            return Err(ControllerError::Failed(droiddiag::lang::fr_en("connecter un téléphone avant de le modifier", "connect a phone before changing it").into()));
        }
        Ok(report)
    }

    fn report_changed(&mut self, same: bool) {
        self.state.report_changed(same);
        let report = self.state.reports.handle();
        self.state.actions.report_changed(report.as_deref(), same);
    }

    fn confirm_action(&mut self) -> Result<(), ControllerError> {
        let report = Self::live_report(&self.state.reports)?;
        let job = self.state.actions.confirm(report, self.state.report_revision, Arc::clone(&self.rules)).map_err(ControllerError::Failed)?;
        let ActionJob { phone, snapshot, choices, rules, folder, ops, stop } = job;
        let phone_serial = phone.serial.clone();
        let running_ops = ops.clone();
        let running_stop = Arc::clone(&stop);
        if !self.jobs.start(false, Activity::ActionApply.label(), move |tx| {
            let report = droiddiag::report::analyse(snapshot, &rules, &choices).with_folder(&folder, &rules);
            let result = droiddiag::action::apply(&phone, &report, &folder, &ops, true, &stop, &mut |event| {
                let event = match event {
                    droiddiag::action::Event::Start { n, op, .. } => ActionEvent::Start { n, op: op.clone() },
                    droiddiag::action::Event::Step(step) => ActionEvent::Step(step.into()),
                    droiddiag::action::Event::End { op, result } => ActionEvent::End { op: op.clone(), result },
                };
                let _ = tx.send(Event::Action(event));
            });
            let _ = tx.send(Event::Action(ActionEvent::Finished(result)));
        }) {
            return Err(ControllerError::Busy);
        }
        self.state.actions.started(running_ops, running_stop, phone_serial);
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
        if !self.jobs.start(!first, Activity::Discovery.label(), move |tx| { let _ = tx.send(Event::Devices(discover(&adb, first))); }) {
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
            match self.jobs.poll_classified(|event| matches!(event, Event::Devices(_) | Event::Read(_) | Event::Action(ActionEvent::Finished(_)))) {
                JobPoll::Idle | JobPoll::Pending => break,
                JobPoll::Disconnected => {
                    let action_job = self.state.activity == Some(Activity::ActionApply);
                    let serial = self.state.reports.state().and_then(|report| report.phone.as_ref().map(|phone| phone.serial.clone()));
                    self.state.pending = false;
                    self.state.activity = None;
                    self.state.progress = None;
                    self.state.reports.clear();
                    self.report_changed(false);
                    if action_job {
                        self.state.actions.disconnected();
                        if let Some(serial) = serial {
                            let _ = self.dispatch(Command::OpenPhone(serial));
                        }
                    }
                    self.state.error = Some(droiddiag::lang::fr_en("le travail s'est interrompu (erreur interne) : relire le téléphone", "the work was interrupted (internal error): read the phone again").into());
                    break;
                }
                JobPoll::Message(event) => {
                    match event {
                        Event::Progress(progress) => self.state.progress = Some(progress),
                        Event::Action(event) => {
                            if let Some(result) = self.state.actions.handle_event(event) {
                                let serial = self.state.reports.state().and_then(|report| report.phone.as_ref().map(|phone| phone.serial.clone()));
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
                                            ControllerError::Busy => droiddiag::lang::fr_en("un travail est déjà en cours", "a job is already running").into(),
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
                            let result = self.state.reports.read_result(&self.store, &self.rules, result);
                            self.report_changed(result.as_ref().copied().unwrap_or(false));
                            self.state.error = result.err();
                        }
                    }
                }
            }
        }
    }
}