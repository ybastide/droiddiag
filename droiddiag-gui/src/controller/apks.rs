use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use droiddiag::action::{Event, Kind, Op, Outcome};
use droiddiag::adb::Phone;
use droiddiag::apk;
use droiddiag::install::{self, Candidate, Change, Found};
use droiddiag::snapshot::Snapshot;
use droiddiag::store::Folder;

use super::actions::ActionLines;

pub type Sends = Vec<(String, Result<apk::Sent, String>)>;

pub struct ApkFolder {
    dir: PathBuf,
    found: Found,
    selected: BTreeSet<String>,
}

impl ApkFolder {
    fn new(dir: PathBuf, found: Found, previous: Option<&Self>) -> Self {
        let selected = match previous.filter(|previous| previous.dir == dir) {
            Some(previous) => previous.selected.clone(),
            None => found.chosen.clone().unwrap_or_default(),
        };
        let actionable = |package: &String| {
            found
                .list
                .iter()
                .any(|candidate| candidate.pkg() == package && candidate.change != Change::Same)
        };
        let selected = selected.into_iter().filter(actionable).collect();
        Self {
            dir,
            found,
            selected,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
    pub fn found(&self) -> &Found {
        &self.found
    }
    pub fn selected(&self) -> &BTreeSet<String> {
        &self.selected
    }
    pub fn is_selected(&self, package: &str) -> bool {
        self.selected.contains(package)
    }
    pub fn kept(&self) -> BTreeSet<String> {
        let actionable = |package: &String| {
            self.found
                .list
                .iter()
                .any(|candidate| candidate.pkg() == package && candidate.change != Change::Same)
        };
        self.found
            .chosen
            .iter()
            .flatten()
            .filter(|package| !actionable(package))
            .cloned()
            .collect()
    }
}

#[derive(Clone)]
pub enum ApkOperation {
    Installing {
        ops: Vec<Op>,
        current: usize,
        lines: ActionLines,
        step: String,
        stop_requested: bool,
    },
    Installed {
        result: Result<Outcome, String>,
        lines: ActionLines,
        since: Instant,
        phone_serial: String,
    },
    Sending {
        step: String,
        stop_requested: bool,
    },
    Sent {
        results: Sends,
        phone_serial: String,
        since: Instant,
    },
}

#[derive(Default)]
pub struct Apks {
    folder: Option<ApkFolder>,
    selection_open: bool,
    operation: Option<ApkOperation>,
    status: Option<String>,
    stop: Option<Arc<AtomicBool>>,
}

pub(super) enum ApkEvent {
    Scanned {
        dir: PathBuf,
        phone_serial: String,
        report_revision: u64,
        result: Result<Found, String>,
    },
    Install(EventOwned),
    Installed {
        result: Result<Outcome, String>,
        phone_serial: String,
    },
    SendProgress(String),
    Sent {
        results: Sends,
        phone_serial: String,
        since: Instant,
    },
}

pub(super) enum EventOwned {
    Start { n: usize, op: Op },
    Step(String),
    End { op: Op, result: Result<(), String> },
}

enum SendApk {
    Candidate(Candidate),
    Saved(apk::Saved),
}

impl Apks {
    pub fn folder(&self) -> Option<&ApkFolder> {
        self.folder.as_ref()
    }
    pub fn selection_open(&self) -> bool {
        self.selection_open
    }
    pub fn operation(&self) -> Option<&ApkOperation> {
        self.operation.as_ref()
    }
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub(super) fn clear_status(&mut self) {
        self.status = None;
    }
    pub fn refused_install_candidates(&self) -> Vec<Candidate> {
        let (
            Some(folder),
            Some(ApkOperation::Installed {
                result: Ok(outcome),
                ..
            }),
        ) = (&self.folder, &self.operation)
        else {
            return Vec::new();
        };
        let refused = |package: &str| {
            outcome.refused.iter().any(|(op, error)| {
                op.kind == Kind::Install && op.pkg == package && install::cable_refused(error)
            })
        };
        folder
            .found
            .list
            .iter()
            .filter(|candidate| refused(candidate.pkg()))
            .cloned()
            .collect()
    }

    pub(super) fn report_changed(&mut self, same: bool) {
        if !same {
            *self = Self::default();
        }
    }

    pub(super) fn scan(
        &mut self,
        phone: Phone,
        snapshot: Snapshot,
        dir: PathBuf,
        report_revision: u64,
        jobs: &mut super::jobs::Jobs<super::Event>,
    ) -> Result<(), super::ControllerError> {
        self.selection_open = false;
        self.status = None;
        let phone_serial = phone.serial.clone();
        if !jobs.start(false, super::Activity::ApkScan.label(), move |tx| {
            let result = install::look(&phone, &snapshot, &dir, &mut |progress| {
                let _ = tx.send(super::Event::Progress(progress.into()));
            });
            let _ = tx.send(super::Event::Apk(ApkEvent::Scanned {
                dir,
                phone_serial,
                report_revision,
                result,
            }));
        }) {
            return Err(super::ControllerError::Busy);
        }
        Ok(())
    }

    pub(super) fn scanned(&mut self, dir: PathBuf, result: Result<Found, String>) {
        match result {
            Ok(found) if found.list.is_empty() && found.skipped.is_empty() => {
                self.status = Some(droiddiag::tr!(
                    "aucun APK dans {}",
                    "no APK in {}",
                    dir.display()
                ));
                self.selection_open = false;
            }
            Ok(found) => {
                self.folder = Some(ApkFolder::new(dir, found, self.folder.as_ref()));
                self.selection_open = true;
                self.status = None;
            }
            Err(error) => self.status = Some(error),
        }
    }

    pub(super) fn set_selected(&mut self, package: String, selected: bool) -> Result<(), String> {
        let folder = self.folder.as_mut().ok_or_else(|| {
            droiddiag::lang::fr_en("aucun dossier d'APK ouvert", "no APK folder is open")
                .to_string()
        })?;
        let candidate = folder
            .found
            .list
            .iter()
            .find(|candidate| candidate.pkg() == package)
            .ok_or_else(|| {
                droiddiag::tr!(
                    "paquet absent du dossier : {package}",
                    "package not in folder: {package}"
                )
            })?;
        if selected && candidate.change == Change::Same {
            return Err(droiddiag::tr!(
                "{package} est déjà à jour",
                "{package} is already up to date"
            ));
        }
        if selected {
            folder.selected.insert(package);
        } else {
            folder.selected.remove(&package);
        }
        Ok(())
    }

    pub(super) fn set_all_selected(&mut self, selected: bool) -> Result<(), String> {
        let folder = self.folder.as_mut().ok_or_else(|| {
            droiddiag::lang::fr_en("aucun dossier d'APK ouvert", "no APK folder is open")
                .to_string()
        })?;
        if selected {
            folder.selected.extend(
                folder
                    .found
                    .list
                    .iter()
                    .filter(|candidate| candidate.change != Change::Same)
                    .map(|candidate| candidate.pkg().to_string()),
            );
        } else {
            folder.selected.clear();
        }
        Ok(())
    }

    pub(super) fn save_selection(&mut self) -> Result<String, String> {
        let folder = self.folder.as_mut().ok_or_else(|| {
            droiddiag::lang::fr_en("aucun dossier d'APK ouvert", "no APK folder is open")
                .to_string()
        })?;
        if folder.selected.is_empty() {
            return Err(droiddiag::lang::fr_en(
                "cocher au moins une appli",
                "select at least one app",
            )
            .into());
        }
        let saved = folder.kept();
        let version = |package: &str| {
            folder
                .found
                .list
                .iter()
                .find(|candidate| candidate.pkg() == package)
                .map_or(String::new(), |candidate| {
                    candidate.app.base().version.clone()
                })
        };
        let versions: BTreeMap<&str, String> = folder
            .selected
            .iter()
            .chain(&saved)
            .map(|package| (package.as_str(), version(package)))
            .collect();
        let path = install::save_list(&folder.dir, &versions)?;
        folder.found.chosen = Some(folder.selected.union(&saved).cloned().collect());
        let status = droiddiag::tr!(
            "sélection enregistrée : {}",
            "selection saved: {}",
            path.display()
        );
        self.status = Some(status.clone());
        Ok(status)
    }

    pub(super) fn close_selection(&mut self) {
        self.selection_open = false;
    }

    pub(super) fn start_install(
        &mut self,
        phone: Phone,
        snapshot: Snapshot,
        folder: Folder,
        jobs: &mut super::jobs::Jobs<super::Event>,
    ) -> Result<(), super::ControllerError> {
        let candidates = self.selected_candidates()?;
        let ops = candidates
            .iter()
            .map(|candidate| Op::new(Kind::Install, candidate.pkg()))
            .collect::<Vec<_>>();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let phone_serial = phone.serial.clone();
        if !jobs.start(false, super::Activity::ApkInstall.label(), move |tx| {
            let result = install::apply(
                &phone,
                &snapshot,
                &folder,
                &candidates,
                &worker_stop,
                &mut |event| {
                    let event = match event {
                        Event::Start { n, op, .. } => EventOwned::Start { n, op: op.clone() },
                        Event::Step(step) => EventOwned::Step(step.into()),
                        Event::End { op, result } => EventOwned::End {
                            op: op.clone(),
                            result,
                        },
                    };
                    let _ = tx.send(super::Event::Apk(ApkEvent::Install(event)));
                },
            );
            let _ = tx.send(super::Event::Apk(ApkEvent::Installed {
                result,
                phone_serial,
            }));
        }) {
            return Err(super::ControllerError::Busy);
        }
        self.stop = Some(stop);
        self.operation = Some(ApkOperation::Installing {
            ops,
            current: 0,
            lines: Vec::new(),
            step: String::new(),
            stop_requested: false,
        });
        self.selection_open = false;
        self.status = None;
        Ok(())
    }

    pub(super) fn start_send_candidates(
        &mut self,
        phone: Phone,
        candidates: Vec<Candidate>,
        jobs: &mut super::jobs::Jobs<super::Event>,
    ) -> Result<(), super::ControllerError> {
        let selected = candidates.into_iter().map(SendApk::Candidate).collect();
        self.start_send(phone, selected, jobs)
    }

    pub(super) fn start_send_saved(
        &mut self,
        phone: Phone,
        saved: Vec<apk::Saved>,
        jobs: &mut super::jobs::Jobs<super::Event>,
    ) -> Result<(), super::ControllerError> {
        self.start_send(phone, saved.into_iter().map(SendApk::Saved).collect(), jobs)
    }

    fn start_send(
        &mut self,
        phone: Phone,
        items: Vec<SendApk>,
        jobs: &mut super::jobs::Jobs<super::Event>,
    ) -> Result<(), super::ControllerError> {
        if items.is_empty() {
            return Err(super::ControllerError::Failed(
                droiddiag::lang::fr_en("cocher au moins une appli", "select at least one app")
                    .into(),
            ));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let phone_serial = phone.serial.clone();
        if !jobs.start(false, super::Activity::ApkSend.label(), move |tx| {
            let mut results = Vec::new();
            for item in items {
                let (package, result) = match item {
                    SendApk::Candidate(candidate) => {
                        let package = candidate.pkg().to_string();
                        let result = if worker_stop.load(Ordering::Relaxed) {
                            Err(droiddiag::lang::fr_en(
                                "pas copiée : arrêt demandé",
                                "not copied: stop requested",
                            )
                            .into())
                        } else {
                            candidate.app.to_saved().and_then(|saved| {
                                apk::send(&phone, &saved, &worker_stop, &mut |progress| {
                                    let _ = tx.send(super::Event::Apk(ApkEvent::SendProgress(
                                        progress.into(),
                                    )));
                                })
                            })
                        };
                        (package, result)
                    }
                    SendApk::Saved(saved) => {
                        let package = saved.pkg.clone();
                        let result = if worker_stop.load(Ordering::Relaxed) {
                            Err(droiddiag::lang::fr_en(
                                "pas copiée : arrêt demandé",
                                "not copied: stop requested",
                            )
                            .into())
                        } else {
                            apk::send(&phone, &saved, &worker_stop, &mut |progress| {
                                let _ = tx.send(super::Event::Apk(ApkEvent::SendProgress(
                                    progress.into(),
                                )));
                            })
                        };
                        (package, result)
                    }
                };
                results.push((package, result));
            }
            let _ = tx.send(super::Event::Apk(ApkEvent::Sent {
                results,
                phone_serial,
                since: Instant::now(),
            }));
        }) {
            return Err(super::ControllerError::Busy);
        }
        self.stop = Some(stop);
        self.operation = Some(ApkOperation::Sending {
            step: String::new(),
            stop_requested: false,
        });
        self.selection_open = false;
        self.status = None;
        Ok(())
    }

    pub(super) fn request_stop(&mut self) -> Result<(), String> {
        match &self.operation {
            Some(ApkOperation::Installing { .. } | ApkOperation::Sending { .. }) => {
                if let Some(stop) = &self.stop {
                    stop.store(true, Ordering::Relaxed);
                }
                if let Some(
                    ApkOperation::Installing { stop_requested, .. }
                    | ApkOperation::Sending { stop_requested, .. },
                ) = &mut self.operation
                {
                    *stop_requested = true;
                }
                Ok(())
            }
            _ => Err(droiddiag::lang::fr_en(
                "aucune copie d'APK en cours",
                "no APK operation is running",
            )
            .into()),
        }
    }

    pub(super) fn handle_event(
        &mut self,
        event: ApkEvent,
        current_report: Option<&super::report::LoadedReport>,
        report_revision: u64,
    ) -> Option<String> {
        match event {
            ApkEvent::Scanned {
                dir,
                phone_serial,
                report_revision: scanned_revision,
                result,
            } => {
                let current_serial = current_report
                    .and_then(|report| report.phone.as_ref())
                    .map(|phone| phone.serial.as_str());
                if scanned_revision == report_revision
                    && current_serial == Some(phone_serial.as_str())
                {
                    self.scanned(dir, result);
                }
                None
            }
            ApkEvent::Install(EventOwned::Start { n, op }) => {
                if let Some(ApkOperation::Installing { current, lines, .. }) = &mut self.operation {
                    *current = n;
                    lines.push((op, None));
                }
                None
            }
            ApkEvent::Install(EventOwned::Step(step)) => {
                if let Some(ApkOperation::Installing { step: current, .. }) = &mut self.operation {
                    *current = step;
                }
                None
            }
            ApkEvent::Install(EventOwned::End { op, result }) => {
                if let Some(ApkOperation::Installing { lines, step, .. }) = &mut self.operation {
                    if let Some(line) = lines.last_mut() {
                        *line = (op, Some(result));
                    }
                    step.clear();
                }
                None
            }
            ApkEvent::Installed {
                result,
                phone_serial,
            } => {
                let lines = match self.operation.take() {
                    Some(ApkOperation::Installing { lines, .. }) => lines,
                    _ => Vec::new(),
                };
                self.operation = Some(ApkOperation::Installed {
                    result,
                    lines,
                    since: Instant::now(),
                    phone_serial: phone_serial.clone(),
                });
                self.stop = None;
                Some(phone_serial)
            }
            ApkEvent::SendProgress(progress) => {
                if let Some(ApkOperation::Sending { step, .. }) = &mut self.operation {
                    *step = progress;
                }
                None
            }
            ApkEvent::Sent {
                results,
                phone_serial,
                since,
            } => {
                self.operation = Some(ApkOperation::Sent {
                    results,
                    phone_serial,
                    since,
                });
                self.stop = None;
                None
            }
        }
    }

    fn selected_candidates(&self) -> Result<Vec<Candidate>, super::ControllerError> {
        let folder = self.folder.as_ref().ok_or_else(|| {
            super::ControllerError::Failed(
                droiddiag::lang::fr_en("aucun dossier d'APK ouvert", "no APK folder is open")
                    .into(),
            )
        })?;
        let candidates: Vec<_> = folder
            .found
            .list
            .iter()
            .filter(|candidate| {
                folder.selected.contains(candidate.pkg()) && candidate.change != Change::Same
            })
            .cloned()
            .collect();
        if candidates.is_empty() {
            return Err(super::ControllerError::Failed(
                droiddiag::lang::fr_en("cocher au moins une appli", "select at least one app")
                    .into(),
            ));
        }
        Ok(candidates)
    }

    pub(super) fn selected_candidates_for_send(
        &self,
    ) -> Result<Vec<Candidate>, super::ControllerError> {
        self.selected_candidates()
    }

    pub(super) fn restore_apks(
        &self,
        loaded: &super::report::LoadedReport,
        action_result: &super::actions::ActionResult,
    ) -> Vec<apk::Saved> {
        let same_phone = loaded
            .phone
            .as_ref()
            .is_some_and(|phone| phone.serial == action_result.phone_serial);
        let refused_restore = action_result
            .outcome
            .refused
            .iter()
            .any(|(op, _)| op.kind == Kind::Restore);
        if !same_phone || !refused_restore {
            return Vec::new();
        }
        let bad = |package: &str| {
            action_result
                .outcome
                .refused
                .iter()
                .any(|(op, _)| op.kind == Kind::Restore && op.pkg == package)
                && loaded
                    .report
                    .get(package)
                    .is_some_and(|item| item.state == droiddiag::report::State::Removed)
        };
        apk::saved(&loaded.folder)
            .into_iter()
            .filter(|saved| bad(&saved.pkg))
            .collect()
    }

    pub(super) fn saved_by_packages(
        &self,
        loaded: &super::report::LoadedReport,
        packages: &[String],
    ) -> Result<Vec<apk::Saved>, super::ControllerError> {
        let available = apk::saved(&loaded.folder);
        let mut requested = BTreeSet::new();
        for package in packages {
            if !requested.insert(package.as_str()) {
                return Err(super::ControllerError::Failed(droiddiag::tr!(
                    "{package} figure plusieurs fois",
                    "{package} is listed more than once"
                )));
            }
        }
        requested
            .into_iter()
            .map(|package| {
                available
                    .iter()
                    .find(|saved| saved.pkg == package)
                    .cloned()
                    .ok_or_else(|| {
                        super::ControllerError::Failed(droiddiag::tr!(
                            "copie d'APK absente : {package}",
                            "APK copy not found: {package}"
                        ))
                    })
            })
            .collect()
    }
}

pub(super) fn start_send_candidates(
    apks: &mut Apks,
    phone: Phone,
    jobs: &mut super::jobs::Jobs<super::Event>,
) -> Result<(), super::ControllerError> {
    let candidates = apks.selected_candidates_for_send()?;
    apks.start_send_candidates(phone, candidates, jobs)
}

pub(super) fn install_folder_for_report(
    loaded: &super::report::LoadedReport,
) -> (Phone, Snapshot, Folder) {
    (
        loaded.phone.clone().unwrap(),
        loaded.report.snap.clone(),
        loaded.folder.clone(),
    )
}
