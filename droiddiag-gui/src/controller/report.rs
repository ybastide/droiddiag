use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

use droiddiag::action::{self, Op};
use droiddiag::adb::Phone;
use droiddiag::report::{Report, analyse};
use droiddiag::rules::{Choices, Rules};
use droiddiag::snapshot::Snapshot;
use droiddiag::store::{Folder, Store};

pub struct LoadedReport {
    pub phone: Option<Phone>,
    pub folder: Folder,
    pub choices: Choices,
    pub report: Report,
    pub undo: Option<(PathBuf, Vec<Op>)>,
}

#[derive(Default)]
pub struct Reports {
    state: Option<Arc<LoadedReport>>,
}

impl Deref for Reports {
    type Target = Option<Arc<LoadedReport>>;

    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl Reports {
    pub fn state(&self) -> Option<&LoadedReport> {
        self.state.as_deref()
    }

    pub fn handle(&self) -> Option<Arc<LoadedReport>> {
        self.state.clone()
    }

    pub fn clear(&mut self) {
        self.state = None;
    }

    pub fn prepare_phone(&mut self, serial: &str) -> bool {
        if self.state.as_ref().is_some_and(|report| {
            report
                .phone
                .as_ref()
                .is_none_or(|phone| phone.serial != serial)
        }) {
            self.clear();
            true
        } else {
            false
        }
    }

    pub fn refresh_undo(&mut self, rules: &Rules) {
        if let Some(state) = self.state.as_deref() {
            let phone = state.phone.clone();
            let folder = state.folder.clone();
            let choices = state.choices.clone();
            let report =
                analyse(state.report.snap.clone(), rules, &choices).with_folder(&folder, rules);
            let undo = phone
                .as_ref()
                .and_then(|p| action::last_undo(&folder, &p.serial, &report));
            self.state = Some(Arc::new(LoadedReport {
                phone,
                folder,
                choices,
                report,
                undo,
            }));
        }
    }

    pub fn set_keep(&mut self, rules: &Rules, pkg: &str, keep: bool) -> Result<(), String> {
        let state = self
            .state
            .as_deref()
            .ok_or_else(|| "no report loaded".to_string())?;
        let mut choices = state.choices.clone();
        choices.set(pkg, keep);
        state.folder.save_choices(&choices)?;
        let phone = state.phone.clone();
        let folder = state.folder.clone();
        let report =
            analyse(state.report.snap.clone(), rules, &choices).with_folder(&folder, rules);
        let undo = phone
            .as_ref()
            .and_then(|p| action::last_undo(&folder, &p.serial, &report));
        self.state = Some(Arc::new(LoadedReport {
            phone,
            folder,
            choices,
            report,
            undo,
        }));
        Ok(())
    }

    pub fn read_result(
        &mut self,
        store: &Store,
        rules: &Rules,
        result: Result<(Phone, Snapshot), String>,
    ) -> Result<bool, String> {
        match result {
            Ok((phone, snapshot)) => self.show(store, rules, Some(phone), snapshot),
            Err(error) => {
                self.state = None;
                Err(error)
            }
        }
    }

    pub fn show(
        &mut self,
        store: &Store,
        rules: &Rules,
        phone: Option<Phone>,
        snapshot: Snapshot,
    ) -> Result<bool, String> {
        let serial = phone.as_ref().map_or("", |p| p.serial.as_str());
        let (folder, choices, report) = match crate::build_report(store, rules, snapshot, serial) {
            Ok(result) => result,
            Err(error) => {
                self.state = None;
                return Err(error);
            }
        };
        let same = self
            .state
            .as_ref()
            .is_some_and(|old| old.folder.dir == folder.dir);
        let undo = phone
            .as_ref()
            .and_then(|p| action::last_undo(&folder, &p.serial, &report));
        self.state = Some(Arc::new(LoadedReport {
            phone,
            folder,
            choices,
            report,
            undo,
        }));
        Ok(same)
    }
}
