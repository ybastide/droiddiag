use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use droiddiag::action::{self, Kind, Op, Outcome};
use droiddiag::report::{Item, Report};
use droiddiag::store::Folder;

use super::report::LoadedReport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedAction {
    pub kind: Kind,
    pub on: bool,
    pub forced: bool,
}

pub type ActionLines = Vec<(Op, Option<Result<(), String>>)>;

#[derive(Clone)]
pub enum ActionPrompt {
    Unlock {
        op: Op,
        reason: String,
        typed_name: String,
    },
    Preview {
        ops: Vec<Op>,
        first_use: bool,
        backups_acknowledged: bool,
        wipe: bool,
        report_revision: u64,
        plan_revision: u64,
    },
    Running {
        ops: Vec<Op>,
        current: usize,
        lines: ActionLines,
        step: String,
        stop_requested: bool,
    },
    Finished,
}

#[derive(Clone)]
pub struct ActionResult {
    pub outcome: Outcome,
    pub lines: ActionLines,
    pub since: Instant,
    pub phone_serial: String,
}

pub struct Actions {
    plan: BTreeMap<String, PlannedAction>,
    prompt: Option<ActionPrompt>,
    last_result: Option<ActionResult>,
    status: Option<String>,
    plan_revision: u64,
    stop: Option<Arc<AtomicBool>>,
    active_serial: Option<String>,
}

pub(super) struct ActionJob {
    pub phone: droiddiag::adb::Phone,
    pub snapshot: droiddiag::snapshot::Snapshot,
    pub choices: droiddiag::rules::Choices,
    pub rules: Arc<droiddiag::rules::Rules>,
    pub folder: Folder,
    pub ops: Vec<Op>,
    pub stop: Arc<AtomicBool>,
}

pub(super) enum ActionEvent {
    Start { n: usize, op: Op },
    Step(String),
    End { op: Op, result: Result<(), String> },
    Finished(Result<Outcome, String>),
}

impl Default for Actions {
    fn default() -> Self {
        Self {
            plan: BTreeMap::new(),
            prompt: None,
            last_result: None,
            status: None,
            plan_revision: 0,
            stop: None,
            active_serial: None,
        }
    }
}

impl Actions {
    pub fn plan(&self) -> &BTreeMap<String, PlannedAction> {
        &self.plan
    }

    pub fn prompt(&self) -> Option<&ActionPrompt> {
        self.prompt.as_ref()
    }

    pub fn last_result(&self) -> Option<&ActionResult> {
        self.last_result.as_ref()
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub(super) fn clear_status(&mut self) {
        self.status = None;
    }

    pub fn planned(&self, package: &str) -> bool {
        self.plan.get(package).is_some_and(|action| action.on)
    }

    pub(super) fn validation_error(&self, loaded: &LoadedReport) -> Option<String> {
        action::check(&loaded.report, &self.checked_ops()).err()
    }

    pub(super) fn set_action(
        &mut self,
        loaded: &LoadedReport,
        package: String,
        kind: Kind,
        selected: bool,
    ) -> Result<(), String> {
        let item = loaded.report.get(&package).ok_or_else(|| {
            format!(
                "{} {package}",
                droiddiag::lang::fr_en("paquet absent du relevé :", "package not in report:")
            )
        })?;
        if !selected {
            if let Some(action) = self.plan.get_mut(&package) {
                action.on = false;
                self.changed();
            }
            return Ok(());
        }
        allowed(item, kind)?;
        let forced = self
            .plan
            .get(&package)
            .is_some_and(|action| action.forced && action.kind == kind);
        let risk = item.risk();
        if kind != Kind::Restore && risk.danger() && !forced {
            self.prompt = Some(ActionPrompt::Unlock {
                op: Op {
                    forced: true,
                    ..Op::new(kind, &package)
                },
                reason: risk.text().into(),
                typed_name: String::new(),
            });
            return Ok(());
        }
        self.plan.insert(
            package,
            PlannedAction {
                kind,
                on: true,
                forced,
            },
        );
        self.changed();
        Ok(())
    }

    pub(super) fn set_unlock_name(&mut self, typed_name: String) -> Result<(), String> {
        match self.prompt.as_mut() {
            Some(ActionPrompt::Unlock {
                typed_name: current,
                ..
            }) => {
                *current = typed_name;
                Ok(())
            }
            _ => Err(droiddiag::lang::fr_en(
                "aucune action dangereuse à déverrouiller",
                "no dangerous action is waiting to be unlocked",
            )
            .into()),
        }
    }

    pub(super) fn unlock_dangerous(&mut self, loaded: &LoadedReport) -> Result<(), String> {
        let Some(ActionPrompt::Unlock { op, typed_name, .. }) = &self.prompt else {
            return Err(droiddiag::lang::fr_en(
                "aucune action dangereuse à déverrouiller",
                "no dangerous action is waiting to be unlocked",
            )
            .into());
        };
        if typed_name.trim() != op.pkg {
            return Err(droiddiag::lang::fr_en(
                "le nom du paquet ne correspond pas",
                "the package name does not match",
            )
            .into());
        }
        let op = op.clone();
        let item = loaded.report.get(&op.pkg).ok_or_else(|| {
            format!(
                "{} {}",
                droiddiag::lang::fr_en("paquet absent du relevé :", "package not in report:"),
                op.pkg
            )
        })?;
        allowed(item, op.kind)?;
        if op.kind == Kind::Restore || !item.risk().danger() {
            return Err(droiddiag::lang::fr_en(
                "l'action n'est plus considérée comme dangereuse",
                "the action is no longer dangerous",
            )
            .into());
        }
        self.plan.values_mut().for_each(|action| action.on = false);
        self.plan.insert(
            op.pkg.clone(),
            PlannedAction {
                kind: op.kind,
                on: true,
                forced: true,
            },
        );
        self.changed();
        Ok(())
    }

    pub(super) fn set_kind(
        &mut self,
        loaded: &LoadedReport,
        package: String,
        kind: Kind,
    ) -> Result<(), String> {
        self.set_action(loaded, package, kind, true)
    }

    pub(super) fn set_all(&mut self, loaded: &LoadedReport, on: bool) -> Result<(), String> {
        if !on {
            if self.plan.values().any(|action| action.on) {
                self.plan.values_mut().for_each(|action| action.on = false);
                self.changed();
            }
            return Ok(());
        }
        for (package, action) in &self.plan {
            if action.forced || action.on {
                continue;
            }
            let item = loaded.report.get(package).ok_or_else(|| {
                format!(
                    "{} {package}",
                    droiddiag::lang::fr_en("paquet absent du relevé :", "package not in report:")
                )
            })?;
            allowed(item, action.kind)?;
            let risk = item.risk();
            if action.kind != Kind::Restore && risk.danger() {
                self.prompt = Some(ActionPrompt::Unlock {
                    op: Op {
                        forced: true,
                        ..Op::new(action.kind, package)
                    },
                    reason: risk.text().into(),
                    typed_name: String::new(),
                });
                return Ok(());
            }
        }
        if self
            .plan
            .values()
            .any(|action| !action.on && !action.forced)
        {
            self.plan
                .values_mut()
                .filter(|action| !action.forced)
                .for_each(|action| action.on = true);
            self.changed();
        }
        Ok(())
    }

    pub(super) fn clear(&mut self) {
        if !self.plan.is_empty() {
            self.plan.clear();
            self.changed();
        }
    }

    pub(super) fn remove(&mut self, package: &str) {
        if self.plan.remove(package).is_some() {
            self.changed();
        }
    }

    pub(super) fn remove_instead(&mut self, loaded: &LoadedReport) -> Result<(), String> {
        let targets: Vec<_> = self
            .plan
            .iter()
            .filter(|(_, action)| action.on && action.kind == Kind::Disable)
            .map(|(package, _)| package.clone())
            .collect();
        for package in &targets {
            let item = loaded.report.get(package).ok_or_else(|| {
                format!(
                    "{} {package}",
                    droiddiag::lang::fr_en("paquet absent du relevé :", "package not in report:")
                )
            })?;
            allowed(item, Kind::Uninstall)?;
            let risk = item.risk();
            if risk.danger() {
                self.prompt = Some(ActionPrompt::Unlock {
                    op: Op {
                        forced: true,
                        ..Op::new(Kind::Uninstall, package)
                    },
                    reason: risk.text().into(),
                    typed_name: String::new(),
                });
                return Ok(());
            }
        }
        if !targets.is_empty() {
            for package in targets {
                self.plan.get_mut(&package).unwrap().kind = Kind::Uninstall;
            }
            self.changed();
        }
        Ok(())
    }

    pub(super) fn prepare_plan(
        &mut self,
        loaded: &LoadedReport,
        report_revision: u64,
    ) -> Result<(), String> {
        let ops = self.checked_ops();
        self.prepare(loaded, report_revision, ops, !loaded.folder.used())
    }

    pub(super) fn prepare_undo(
        &mut self,
        loaded: &LoadedReport,
        report_revision: u64,
    ) -> Result<(), String> {
        let (_, ops) = loaded.undo.as_ref().ok_or_else(|| {
            droiddiag::lang::fr_en(
                "rien à annuler sur ce téléphone",
                "nothing to undo on this phone",
            )
            .to_string()
        })?;
        self.prepare(loaded, report_revision, ops.clone(), false)
    }

    pub(super) fn prepare_uncopied(
        &mut self,
        loaded: &LoadedReport,
        report_revision: u64,
    ) -> Result<(), String> {
        let result = self.last_result.as_ref().ok_or_else(|| {
            droiddiag::lang::fr_en(
                "aucune copie d'APK échouée à retenter",
                "there is no failed APK backup to retry",
            )
            .to_string()
        })?;
        let phone = loaded.phone.as_ref().ok_or_else(|| {
            droiddiag::lang::fr_en(
                "connecter un téléphone avant de le modifier",
                "connect a phone before changing it",
            )
            .to_string()
        })?;
        if result.phone_serial != phone.serial {
            return Err(droiddiag::lang::fr_en(
                "la copie échouée concerne un autre téléphone",
                "the failed backup belongs to a different phone",
            )
            .into());
        }
        let ops = result
            .outcome
            .uncopied
            .iter()
            .map(|op| Op {
                bare: true,
                ..op.clone()
            })
            .collect();
        self.prepare(loaded, report_revision, ops, false)
    }

    pub(super) fn set_backup_acknowledged(&mut self, acknowledged: bool) -> Result<(), String> {
        match self.prompt.as_mut() {
            Some(ActionPrompt::Preview {
                backups_acknowledged,
                ..
            }) => {
                *backups_acknowledged = acknowledged;
                Ok(())
            }
            _ => Err(
                droiddiag::lang::fr_en("aucun aperçu d'action", "there is no action preview")
                    .into(),
            ),
        }
    }

    pub(super) fn set_wipe(&mut self, wipe: bool, loaded: &LoadedReport) -> Result<(), String> {
        let Some(ActionPrompt::Preview {
            ops, wipe: current, ..
        }) = &mut self.prompt
        else {
            return Err(droiddiag::lang::fr_en(
                "aucun aperçu d'action",
                "there is no action preview",
            )
            .into());
        };
        if ops.iter().any(|op| {
            op.kind == Kind::Uninstall
                && loaded.report.get(&op.pkg).is_some_and(|item| !item.system)
        }) {
            *current = wipe;
            for op in ops {
                op.wipe = wipe
                    && op.kind == Kind::Uninstall
                    && loaded.report.get(&op.pkg).is_some_and(|item| !item.system);
            }
        }
        Ok(())
    }

    pub(super) fn confirm(
        &self,
        loaded: &LoadedReport,
        report_revision: u64,
        rules: Arc<droiddiag::rules::Rules>,
    ) -> Result<ActionJob, String> {
        let Some(ActionPrompt::Preview {
            ops,
            first_use,
            backups_acknowledged,
            report_revision: preview_report,
            plan_revision,
            ..
        }) = &self.prompt
        else {
            return Err(droiddiag::lang::fr_en(
                "aucun aperçu d'action",
                "there is no action preview",
            )
            .into());
        };
        if *preview_report != report_revision || *plan_revision != self.plan_revision {
            return Err(droiddiag::lang::fr_en(
                "l'aperçu a changé ; prépare-le de nouveau",
                "the action preview is stale; prepare it again",
            )
            .into());
        }
        if *first_use && !*backups_acknowledged {
            return Err(droiddiag::lang::fr_en(
                "confirmer la sauvegarde des photos, contacts et messages du téléphone",
                "confirm that the phone's photos, contacts and messages are backed up",
            )
            .into());
        }
        action::check(&loaded.report, ops)?;
        let phone = loaded
            .phone
            .clone()
            .ok_or_else(|| "connect a phone before changing it".to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        Ok(ActionJob {
            phone,
            snapshot: loaded.report.snap.clone(),
            choices: loaded.choices.clone(),
            rules,
            folder: loaded.folder.clone(),
            ops: ops.clone(),
            stop,
        })
    }

    pub(super) fn started(&mut self, ops: Vec<Op>, stop: Arc<AtomicBool>, phone_serial: String) {
        self.stop = Some(stop);
        self.active_serial = Some(phone_serial);
        self.prompt = Some(ActionPrompt::Running {
            ops,
            current: 0,
            lines: Vec::new(),
            step: String::new(),
            stop_requested: false,
        });
        self.status = None;
    }

    pub(super) fn handle_event(&mut self, event: ActionEvent) -> Option<Result<Outcome, String>> {
        match event {
            ActionEvent::Start { n, op } => {
                if let Some(ActionPrompt::Running { current, lines, .. }) = &mut self.prompt {
                    *current = n;
                    lines.push((op, None));
                }
                None
            }
            ActionEvent::Step(step) => {
                if let Some(ActionPrompt::Running { step: current, .. }) = &mut self.prompt {
                    *current = step;
                }
                None
            }
            ActionEvent::End { op, result } => {
                if let Some(ActionPrompt::Running { lines, step, .. }) = &mut self.prompt {
                    if let Some(line) = lines.last_mut() {
                        *line = (op, Some(result));
                    }
                    step.clear();
                }
                None
            }
            ActionEvent::Finished(result) => Some(result),
        }
    }

    pub(super) fn finish(&mut self, result: Result<Outcome, String>) {
        self.stop = None;
        match result {
            Ok(outcome) => {
                let lines = match self.prompt.take() {
                    Some(ActionPrompt::Running { lines, .. }) => lines,
                    _ => Vec::new(),
                };
                self.status = Some(format!(
                    "{} {}",
                    droiddiag::lang::fr_en("dernière opération :", "last operation:"),
                    action::count_text(&outcome)
                ));
                self.plan.values_mut().for_each(|action| action.on = false);
                self.last_result = Some(ActionResult {
                    outcome,
                    lines,
                    since: Instant::now(),
                    phone_serial: self.active_serial.take().unwrap_or_default(),
                });
                self.prompt = Some(ActionPrompt::Finished);
            }
            Err(error) => {
                self.active_serial = None;
                self.plan.values_mut().for_each(|action| action.on = false);
                self.prompt = None;
                self.status = Some(format!(
                    "{} {error}",
                    droiddiag::lang::fr_en("rien n'a été modifié :", "nothing was changed:")
                ));
            }
        }
    }

    pub(super) fn request_stop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(ActionPrompt::Running { stop_requested, .. }) = &mut self.prompt {
            *stop_requested = true;
        }
    }

    pub(super) fn cancel_prompt(&mut self) {
        if !matches!(self.prompt, Some(ActionPrompt::Running { .. })) {
            self.prompt = None;
        }
    }

    pub(super) fn show_last_result(&mut self) -> Result<(), String> {
        if self.last_result.is_none() {
            return Err(droiddiag::lang::fr_en(
                "aucun résultat d'action",
                "there is no action result",
            )
            .into());
        }
        self.prompt = Some(ActionPrompt::Finished);
        Ok(())
    }

    pub(super) fn disconnected(&mut self) {
        self.stop = None;
        self.active_serial = None;
        self.plan.values_mut().for_each(|action| action.on = false);
        self.prompt = None;
        self.status = Some(
            droiddiag::lang::fr_en(
                "le travail s'est interrompu (erreur interne) : relire le téléphone",
                "the action worker disconnected: read the phone again",
            )
            .into(),
        );
    }

    pub(super) fn report_changed(&mut self, loaded: Option<&LoadedReport>, same: bool) {
        self.plan.retain(|package, action| {
            let Some(item) = loaded
                .and_then(|report| report.report.get(package))
                .filter(|_| same)
            else {
                return false;
            };
            if action.kind == Kind::Disable {
                action.kind = loaded.unwrap().report.best(item);
            }
            if allowed(item, action.kind).is_err() {
                return false;
            }
            if action.forced && item.risk().danger() {
                action.forced = false;
                action.on = false;
            }
            true
        });
        self.invalidate_confirmation();
    }

    pub(super) fn invalidate_confirmation(&mut self) {
        if matches!(
            self.prompt,
            Some(ActionPrompt::Unlock { .. } | ActionPrompt::Preview { .. })
        ) {
            self.prompt = None;
        }
        for action in self.plan.values_mut() {
            if action.forced {
                action.forced = false;
                action.on = false;
            }
        }
    }

    fn prepare(
        &mut self,
        loaded: &LoadedReport,
        report_revision: u64,
        mut ops: Vec<Op>,
        first_use: bool,
    ) -> Result<(), String> {
        if matches!(self.prompt, Some(ActionPrompt::Unlock { .. })) {
            return Err(droiddiag::lang::fr_en(
                "déverrouiller ou annuler l'action dangereuse d'abord",
                "unlock or cancel the dangerous action first",
            )
            .into());
        }
        if loaded.phone.is_none() {
            return Err(droiddiag::lang::fr_en(
                "connecter un téléphone avant de le modifier",
                "connect a phone before changing it",
            )
            .into());
        }
        if ops.is_empty() {
            return Err(droiddiag::lang::fr_en(
                "aucune action sélectionnée",
                "no actions selected",
            )
            .into());
        }
        for op in &mut ops {
            op.wipe = false;
        }
        action::check(&loaded.report, &ops)?;
        self.prompt = Some(ActionPrompt::Preview {
            ops,
            first_use,
            backups_acknowledged: !first_use,
            wipe: false,
            report_revision,
            plan_revision: self.plan_revision,
        });
        Ok(())
    }

    fn checked_ops(&self) -> Vec<Op> {
        self.plan
            .iter()
            .filter(|(_, action)| action.on)
            .map(|(package, action)| Op {
                forced: action.forced,
                ..Op::new(action.kind, package)
            })
            .collect()
    }

    fn changed(&mut self) {
        self.plan_revision = self.plan_revision.wrapping_add(1);
        self.prompt = None;
    }
}

pub(super) fn allowed(item: &Item, kind: Kind) -> Result<(), String> {
    match kind {
        Kind::Disable => item.can_disable(),
        Kind::Uninstall => item.can_uninstall(),
        Kind::Restore => item.can_restore(),
        Kind::Install => Err(droiddiag::lang::fr_en(
            "ne peut pas être installé d'ici",
            "cannot be installed from here",
        )
        .into()),
    }
}

pub fn kinds(report: &Report, item: &Item) -> Vec<Kind> {
    use droiddiag::report::State;
    match item.state {
        State::Active if report.best(item) == Kind::Uninstall => vec![Kind::Uninstall],
        State::Active => vec![Kind::Disable, Kind::Uninstall],
        State::Disabled => vec![Kind::Restore, Kind::Uninstall],
        State::Removed => vec![Kind::Restore],
    }
}
