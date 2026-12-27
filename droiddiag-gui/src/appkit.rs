use std::ffi::{CString, c_char};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[cfg(all(target_os = "macos", feature = "appkit"))]
use std::ffi::{CStr, c_void};
#[cfg(all(target_os = "macos", feature = "appkit"))]
use std::ptr;

use droiddiag::action::Kind;
use droiddiag::adb::Adb;
use droiddiag::lang::{self, fr_en};
use droiddiag::report::{Group, Item, Risk, State, View};
use droiddiag::store::Store;
use droiddiag::{tr, uad};

use crate::StartupOptions;
use crate::controller::actions::ActionPrompt;
use crate::controller::apks::ApkOperation;
use crate::controller::{Command, Controller, ControllerError};

pub(crate) const DISCOVER: i32 = 1;
pub(crate) const OPEN_SNAPSHOT: i32 = 2;
pub(crate) const READ_AGAIN: i32 = 3;
pub(crate) const OPEN_DEVICE: i32 = 4;
pub(crate) const SELECT_ROW: i32 = 5;
pub(crate) const FILTER_ROWS: i32 = 6;
pub(crate) const PREPARE_DISABLE: i32 = 7;
pub(crate) const PREPARE_REMOVE: i32 = 8;
pub(crate) const PREPARE_RESTORE: i32 = 9;
pub(crate) const TOGGLE_KEEP: i32 = 10;
pub(crate) const PREPARE_PREVIEW: i32 = 11;
pub(crate) const CLEAR_PLAN: i32 = 12;
pub(crate) const PREPARE_UNDO: i32 = 13;
pub(crate) const STOP_ACTION: i32 = 14;
pub(crate) const SCAN_APKS: i32 = 15;
pub(crate) const TOGGLE_APK: i32 = 16;
pub(crate) const SELECT_ALL_APKS: i32 = 17;
pub(crate) const CLEAR_APKS: i32 = 18;
pub(crate) const SAVE_APKS: i32 = 19;
pub(crate) const INSTALL_APKS: i32 = 20;
pub(crate) const SEND_APKS: i32 = 21;
pub(crate) const CLOSE_APKS: i32 = 22;
pub(crate) const TOGGLE_LANGUAGE: i32 = 23;
pub(crate) const UPDATE_UAD: i32 = 24;
pub(crate) const PURGE_PHONE: i32 = 25;
pub(crate) const PURGE_ALL: i32 = 26;
pub(crate) const DELETE_UNNEEDED: i32 = 27;
pub(crate) const DELETE_ALL: i32 = 28;
pub(crate) const TOGGLE_PURGE_ALL: i32 = 29;
pub(crate) const STOP_APK_OPERATION: i32 = 30;
pub(crate) const SET_REPORT_VIEW: i32 = 31;
pub(crate) const SAVE_REPORT: i32 = 32;
pub(crate) const COPY_REPORT: i32 = 33;
pub(crate) const OPEN_REPORT_FOLDER: i32 = 34;
pub(crate) const SHOW_LAST_ACTION_RESULT: i32 = 35;
pub(crate) const SEND_SAVED_APK: i32 = 36;
pub(crate) const COPY_PACKAGE_NAME: i32 = 37;
pub(crate) const OPEN_DATA_FOLDER: i32 = 38;

#[repr(C)]
pub(crate) struct NativeRow {
    pub(crate) label: *const c_char,
    pub(crate) group: i32,
    pub(crate) selected: i32,
}

#[repr(C)]
pub(crate) struct NativeDevice {
    pub(crate) label: *const c_char,
}

#[repr(C)]
pub(crate) struct NativeModel {
    pub(crate) title: *const c_char,
    pub(crate) status: *const c_char,
    pub(crate) error: *const c_char,
    pub(crate) report_header: *const c_char,
    pub(crate) report_text: *const c_char,
    pub(crate) report_folder: *const c_char,
    pub(crate) detail: *const c_char,
    pub(crate) selected_package: *const c_char,
    pub(crate) plan: *const c_char,
    pub(crate) last_result: *const c_char,
    pub(crate) discover: *const c_char,
    pub(crate) open_snapshot: *const c_char,
    pub(crate) read_again: *const c_char,
    pub(crate) scan_apks: *const c_char,
    pub(crate) filter_placeholder: *const c_char,
    pub(crate) app_header: *const c_char,
    pub(crate) scope_essentials: *const c_char,
    pub(crate) scope_proposed: *const c_char,
    pub(crate) scope_all: *const c_char,
    pub(crate) save_report: *const c_char,
    pub(crate) copy_report: *const c_char,
    pub(crate) open_report_folder: *const c_char,
    pub(crate) open_data_folder: *const c_char,
    pub(crate) send_saved_apk: *const c_char,
    pub(crate) copy_package_name: *const c_char,
    pub(crate) disable: *const c_char,
    pub(crate) remove: *const c_char,
    pub(crate) restore: *const c_char,
    pub(crate) keep: *const c_char,
    pub(crate) preview: *const c_char,
    pub(crate) undo: *const c_char,
    pub(crate) clear: *const c_char,
    pub(crate) stop: *const c_char,
    pub(crate) settings: *const c_char,
    pub(crate) language: *const c_char,
    pub(crate) update_uad: *const c_char,
    pub(crate) purge_phone: *const c_char,
    pub(crate) purge_all: *const c_char,
    pub(crate) delete_unneeded: *const c_char,
    pub(crate) delete_all: *const c_char,
    pub(crate) toggle_purge_all: *const c_char,
    pub(crate) apk_toggle: *const c_char,
    pub(crate) apk_select_all: *const c_char,
    pub(crate) apk_clear: *const c_char,
    pub(crate) apk_save: *const c_char,
    pub(crate) apk_install: *const c_char,
    pub(crate) apk_send: *const c_char,
    pub(crate) apk_close: *const c_char,
    pub(crate) prompt_title: *const c_char,
    pub(crate) prompt_text: *const c_char,
    pub(crate) prompt_confirm: *const c_char,
    pub(crate) prompt_cancel: *const c_char,
    pub(crate) prompt_backup: *const c_char,
    pub(crate) prompt_wipe: *const c_char,
    pub(crate) prompt_no_copy: *const c_char,
    pub(crate) prompt_copy_apks: *const c_char,
    pub(crate) prompt_saved_apks: *const c_char,
    pub(crate) prompt_read_again: *const c_char,
    pub(crate) settings_header: *const c_char,
    pub(crate) settings_status: *const c_char,
    pub(crate) devices: *const NativeDevice,
    pub(crate) device_count: usize,
    pub(crate) selected_device: i32,
    pub(crate) rows: *const NativeRow,
    pub(crate) row_count: usize,
    pub(crate) selected_row: i32,
    pub(crate) view: i32,
    pub(crate) mode: i32,
    pub(crate) has_report: i32,
    pub(crate) has_last_action_result: i32,
    pub(crate) can_send_saved_apk: i32,
    pub(crate) live_phone: i32,
    pub(crate) busy: i32,
    pub(crate) can_disable: i32,
    pub(crate) can_remove: i32,
    pub(crate) can_restore: i32,
    pub(crate) can_keep: i32,
    pub(crate) keep_checked: i32,
    pub(crate) can_preview: i32,
    pub(crate) can_undo: i32,
    pub(crate) can_stop: i32,
    pub(crate) prompt_kind: i32,
    pub(crate) prompt_all: i32,
    pub(crate) prompt_first_use: i32,
    pub(crate) prompt_wipe_allowed: i32,
    pub(crate) prompt_backup_acknowledged: i32,
    pub(crate) prompt_wipe_checked: i32,
    pub(crate) prompt_has_uncopied: i32,
    pub(crate) prompt_has_refused: i32,
    pub(crate) prompt_has_saved_apks: i32,
    pub(crate) prompt_has_reread: i32,
    pub(crate) prompt_id: u64,
    pub(crate) english: i32,
    pub(crate) purge_all_checked: i32,
    pub(crate) phone_journal_count: usize,
    pub(crate) all_journal_count: usize,
    pub(crate) apk_copy_count: usize,
    pub(crate) unneeded_copy_count: usize,
}

#[repr(C)]
pub(crate) struct PromptResponse {
    pub(crate) ready: i32,
    pub(crate) accepted: i32,
    pub(crate) choice: i32,
    pub(crate) kind: i32,
    pub(crate) all: i32,
    pub(crate) backup_acknowledged: i32,
    pub(crate) wipe: i32,
    pub(crate) text: *mut c_char,
}

#[cfg(all(target_os = "macos", feature = "appkit"))]
type TickCallback = unsafe extern "C" fn(*mut c_void);
#[cfg(all(target_os = "macos", feature = "appkit"))]
type ActionCallback = unsafe extern "C" fn(*mut c_void, i32, i32, i32, *const c_char);

#[cfg(all(target_os = "macos", feature = "appkit"))]
unsafe extern "C" {
    fn droiddiag_appkit_run(context: *mut c_void, tick: TickCallback, action: ActionCallback);
    fn droiddiag_appkit_update(model: *const NativeModel);
    fn droiddiag_appkit_take_prompt_response(response: *mut PromptResponse) -> i32;
    fn droiddiag_appkit_free_string(value: *mut c_char);
    fn droiddiag_appkit_open_folder(path: *const c_char) -> i32;
    #[cfg(test)]
    fn droiddiag_appkit_prompt_uses_settings_window(kind: i32) -> i32;
    #[cfg(test)]
    fn droiddiag_appkit_layout() -> *const usize;
    #[cfg(test)]
    fn droiddiag_appkit_cleanup_enabled(action: i32, busy: i32, live_phone: i32) -> i32;
}

pub(crate) struct NativeApp {
    controller: Controller,
    data_dir: PathBuf,
    view: View,
    filter: String,
    selected_package: Option<String>,
    visible_packages: Vec<String>,
    first_apks: Option<PathBuf>,
    observed_revision: u64,
    error: Option<String>,
    status_message: Option<String>,
    prompt_key: Option<String>,
    prompt_id: u64,
    apk_result_seen: Option<std::time::Instant>,
}

pub(crate) struct ModelStorage {
    strings: Vec<CString>,
    pub(crate) rows: Vec<NativeRow>,
    pub(crate) devices: Vec<NativeDevice>,
    pub(crate) values: NativeModel,
}

struct PromptData {
    kind: i32,
    all: i32,
    first_use: i32,
    wipe_allowed: i32,
    backup_acknowledged: i32,
    wipe_checked: i32,
    has_uncopied: i32,
    has_refused: i32,
    has_saved_apks: i32,
    has_reread: i32,
    identity: String,
    title: String,
    text: String,
}

impl ModelStorage {
    fn new() -> Self {
        Self {
            strings: Vec::new(),
            rows: Vec::new(),
            devices: Vec::new(),
            values: unsafe { std::mem::zeroed() },
        }
    }

    fn text(&mut self, value: &str) -> *const c_char {
        let value = CString::new(value.replace('\0', "�")).unwrap_or_default();
        let pointer = value.as_ptr();
        self.strings.push(value);
        pointer
    }
}

fn localize(english: &'static str, french: &'static str) -> &'static str {
    fr_en(french, english)
}

fn group_code(group: Group) -> i32 {
    match group {
        Group::First => 1,
        Group::Second => 2,
        Group::Off => 3,
        Group::System => 4,
        Group::Never => 5,
        Group::Leave => 6,
        Group::Choice => 7,
        Group::Kept => 8,
        Group::Protected => 9,
        Group::Manual => 10,
        Group::Uad => 11,
        Group::User => 12,
    }
}

fn matches_filter(item: &Item, filter: &str) -> bool {
    filter.is_empty()
        || item.pkg.to_lowercase().contains(filter)
        || item.advice.why.to_lowercase().contains(filter)
        || item
            .advice
            .uad
            .as_ref()
            .is_some_and(|(_, text)| text.to_lowercase().contains(filter))
        || item.roles_text().to_lowercase().contains(filter)
}

fn uad_word(rating: &str) -> &str {
    match rating {
        "Recommended" => localize("removable (Recommended)", "retirable (Recommended)"),
        "Advanced" => localize("warned (Advanced)", "averti (Advanced)"),
        "Expert" => localize("expert (Expert)", "expert (Expert)"),
        "Unsafe" => localize("unsafe (Unsafe)", "dangereux (Unsafe)"),
        value => value,
    }
}

fn action_kind(action: i32) -> Option<Kind> {
    match action {
        PREPARE_DISABLE => Some(Kind::Disable),
        PREPARE_REMOVE => Some(Kind::Uninstall),
        PREPARE_RESTORE => Some(Kind::Restore),
        _ => None,
    }
}

fn view_for_segment(segment: i32) -> Option<View> {
    match segment {
        0 => Some(View::Normal),
        1 => Some(View::Proposed),
        2 => Some(View::All),
        _ => None,
    }
}

fn view_index(view: View) -> i32 {
    match view {
        View::Normal => 0,
        View::Proposed => 1,
        View::All => 2,
    }
}

impl NativeApp {
    pub(crate) fn new() -> Self {
        let _ = lang::start();
        let StartupOptions {
            file,
            dir,
            adb,
            apks,
        } = StartupOptions::parse(std::env::args_os().skip(1));
        let store = Store::new(dir);
        let data_dir = store.base.clone();
        let (rules, warning) = uad::load(&store.base);
        let rules = Arc::new(rules);
        let controller = Controller::with_shared_rules(
            Adb::find(adb),
            Store::new(Some(store.base.clone())),
            rules,
            file.is_none(),
            Default::default(),
        );
        let mut app = Self::from_controller(controller, data_dir);
        app.first_apks = apks;
        app.status_message = warning;
        match file {
            Some(path) => app.dispatch(Command::OpenSnapshot(path)),
            None => app.dispatch(Command::Discover),
        }
        app
    }

    pub(crate) fn from_controller(controller: Controller, data_dir: PathBuf) -> Self {
        Self {
            controller,
            data_dir,
            view: View::default(),
            filter: String::new(),
            selected_package: None,
            visible_packages: Vec::new(),
            first_apks: None,
            observed_revision: 0,
            error: None,
            status_message: None,
            prompt_key: None,
            prompt_id: 0,
            apk_result_seen: None,
        }
    }

    pub(crate) fn dispatch(&mut self, command: Command) {
        match self.controller.dispatch(command) {
            Ok(()) => self.error = None,
            Err(error) => self.error = Some(controller_error(error)),
        }
    }

    #[cfg(all(target_os = "macos", feature = "appkit"))]
    fn tick(&mut self) {
        let storage = self.refresh_model();
        unsafe {
            droiddiag_appkit_update(&storage.values);
            let mut response = PromptResponse {
                ready: 0,
                accepted: 0,
                choice: 0,
                kind: 0,
                all: 0,
                backup_acknowledged: 0,
                wipe: 0,
                text: ptr::null_mut(),
            };
            if droiddiag_appkit_take_prompt_response(&mut response) != 0 {
                let text = if response.text.is_null() {
                    String::new()
                } else {
                    let value = CStr::from_ptr(response.text).to_string_lossy().into_owned();
                    droiddiag_appkit_free_string(response.text);
                    value
                };
                self.handle_prompt_response(response, text);
            }
        }
        let _ = storage.strings.len();
    }

    pub(crate) fn refresh_model(&mut self) -> ModelStorage {
        self.controller.poll();
        let state = self.controller.state();
        if state.report().is_none() && !self.controller.busy() && state.should_retry_discovery() {
            self.dispatch(Command::RetryDiscovery);
        }
        let state = self.controller.state();
        if state.report_revision() != self.observed_revision {
            self.observed_revision = state.report_revision();
            self.selected_package = self.selected_package.take().filter(|package| {
                state
                    .report()
                    .is_some_and(|loaded| loaded.report.get(package).is_some())
            });
            if self.first_apks.is_some()
                && state.report().is_some_and(|loaded| loaded.phone.is_some())
                && !self.controller.busy()
            {
                if let Some(path) = self.first_apks.take() {
                    self.dispatch(Command::ScanApks(path));
                }
            }
        }
        self.model()
    }

    pub(crate) fn handle_prompt_response(&mut self, response: PromptResponse, text: String) {
        let response_kind = response.kind;
        self.prompt_response(response, text);
        if response_kind != 6 {
            self.prompt_key = None;
        }
    }

    fn prompt_response(&mut self, response: PromptResponse, text: String) {
        let accepted = response.accepted != 0;
        match response.kind {
            1 if accepted => {
                self.dispatch(Command::SetUnlockName(text));
                if self.error.is_none() {
                    self.dispatch(Command::UnlockDangerous);
                }
                if self.error.is_none() {
                    self.dispatch(Command::PrepareActionPreview);
                }
            }
            1 | 2 if !accepted => self.dispatch(Command::CancelActionPrompt),
            2 if accepted => {
                let prompt = self.controller.state().actions().prompt();
                let first_use = matches!(
                    prompt,
                    Some(ActionPrompt::Preview {
                        first_use: true,
                        ..
                    })
                );
                let can_wipe = matches!(prompt, Some(ActionPrompt::Preview { ops, .. }) if ops.iter().any(|op| op.kind == Kind::Uninstall && self.controller.state().report().is_some_and(|report| report.report.get(&op.pkg).is_some_and(|item| !item.system))));
                if first_use {
                    self.dispatch(Command::SetBackupAcknowledged(
                        response.backup_acknowledged != 0,
                    ));
                }
                if can_wipe && self.error.is_none() {
                    self.dispatch(Command::SetWipe(response.wipe != 0));
                }
                if self.error.is_none() {
                    self.dispatch(Command::ConfirmAction);
                }
            }
            3 => match response.choice {
                1 => self.dispatch(Command::PrepareUncopiedRemoval),
                2 | 3 => {
                    let saved = self
                        .controller
                        .state()
                        .saved_apks_for_action()
                        .into_iter()
                        .map(|saved| saved.pkg)
                        .collect::<Vec<_>>();
                    self.dispatch(Command::CancelActionPrompt);
                    if self.error.is_none() {
                        if response.choice == 2 {
                            self.dispatch(Command::SendRefusedInstallApks);
                        } else {
                            self.dispatch(Command::SendSavedApks(saved));
                        }
                    }
                }
                _ => self.dispatch(Command::CancelActionPrompt),
            },
            6 => {
                let operation = self.controller.state().apks().operation().cloned();
                self.apk_result_seen = match &operation {
                    Some(
                        ApkOperation::Installed { since, .. } | ApkOperation::Sent { since, .. },
                    ) => Some(*since),
                    _ => self.apk_result_seen,
                };
                if response.choice == 1 {
                    match operation {
                        Some(ApkOperation::Installed { .. }) => {
                            self.dispatch(Command::SendRefusedInstallApks)
                        }
                        Some(ApkOperation::Sent { phone_serial, .. }) => {
                            self.dispatch(Command::OpenPhone(phone_serial))
                        }
                        _ => {}
                    }
                }
            }
            4 if accepted => self.dispatch(Command::ConfirmPurge(response.all != 0)),
            4 => self.dispatch(Command::CancelPurge),
            5 if accepted => self.dispatch(Command::ConfirmDeleteCopies(response.all != 0)),
            5 => self.dispatch(Command::CancelDeleteCopies),
            _ => {}
        }
    }

    pub(crate) fn action(&mut self, action: i32, first: i32, second: i32, value: String) {
        self.status_message = None;
        match action {
            DISCOVER => self.dispatch(Command::RetryDiscovery),
            OPEN_SNAPSHOT => self.dispatch(Command::OpenSnapshot(value.into())),
            READ_AGAIN => {
                if let Some(serial) = self
                    .controller
                    .state()
                    .report()
                    .and_then(|report| report.phone.as_ref())
                    .map(|phone| phone.serial.clone())
                {
                    self.dispatch(Command::OpenPhone(serial));
                }
            }
            OPEN_DEVICE => {
                if let Some(device) = self
                    .controller
                    .state()
                    .devices()
                    .get(first as usize)
                    .filter(|device| device.ready.is_ok())
                {
                    self.dispatch(Command::OpenPhone(device.serial.clone()));
                }
            }
            SELECT_ROW => {
                self.selected_package = self.visible_packages.get(first as usize).cloned();
            }
            FILTER_ROWS => self.filter = value,
            PREPARE_DISABLE | PREPARE_REMOVE | PREPARE_RESTORE => {
                if let Some(kind) = action_kind(action) {
                    self.prepare_selected_action(kind);
                }
            }
            TOGGLE_KEEP => {
                if let Some(loaded) = self.controller.state().report() {
                    if let Some(item) = self
                        .selected_package
                        .as_ref()
                        .and_then(|package| loaded.report.get(package))
                    {
                        self.dispatch(Command::SetKeep {
                            package: item.pkg.clone(),
                            keep: !item.kept,
                        });
                    }
                }
            }
            PREPARE_PREVIEW => self.dispatch(Command::PrepareActionPreview),
            CLEAR_PLAN => self.dispatch(Command::ClearActionPlan),
            PREPARE_UNDO => self.dispatch(Command::PrepareUndo),
            STOP_ACTION => self.dispatch(Command::StopAction),
            SCAN_APKS => self.dispatch(Command::ScanApks(value.into())),
            TOGGLE_APK => {
                if let Some(package) = self.visible_packages.get(first as usize) {
                    let selected = !self
                        .controller
                        .state()
                        .apks()
                        .folder()
                        .is_some_and(|folder| folder.is_selected(package));
                    self.dispatch(Command::SetApkSelected {
                        package: package.clone(),
                        selected,
                    });
                }
            }
            SELECT_ALL_APKS => self.dispatch(Command::SetAllApks(true)),
            CLEAR_APKS => self.dispatch(Command::SetAllApks(false)),
            SAVE_APKS => self.dispatch(Command::SaveApkSelection),
            INSTALL_APKS => self.dispatch(Command::InstallApks),
            SEND_APKS => self.dispatch(Command::SendSelectedApks),
            CLOSE_APKS => self.dispatch(Command::CloseApkSelection),
            TOGGLE_LANGUAGE => self.dispatch(Command::SetLanguage(!lang::english())),
            UPDATE_UAD => self.dispatch(Command::UpdateUadList),
            PURGE_PHONE => self.dispatch(Command::RequestPurge(false)),
            PURGE_ALL => self.dispatch(Command::RequestPurge(true)),
            DELETE_UNNEEDED => self.dispatch(Command::RequestDeleteCopies(false)),
            DELETE_ALL => self.dispatch(Command::RequestDeleteCopies(true)),
            TOGGLE_PURGE_ALL => self.dispatch(Command::SetPurgeAll(second == 0)),
            STOP_APK_OPERATION => self.dispatch(Command::StopApkOperation),
            SET_REPORT_VIEW => {
                if let Some(view) = view_for_segment(first) {
                    self.view = view;
                }
            }
            SAVE_REPORT => self.save_report(),
            COPY_REPORT => {
                self.status_message = Some(localize("report copied", "rapport copié").into());
            }
            OPEN_REPORT_FOLDER => self.open_report_folder(),
            OPEN_DATA_FOLDER => self.open_data_folder(),
            SHOW_LAST_ACTION_RESULT => self.dispatch(Command::ShowLastActionResult),
            SEND_SAVED_APK => {
                if let Some(package) = self.selected_package.clone() {
                    self.dispatch(Command::SendSavedApks(vec![package]));
                }
            }
            COPY_PACKAGE_NAME => {
                self.status_message =
                    Some(localize("package name copied", "nom de paquet copié").into());
            }
            _ => {}
        }
    }

    fn save_report(&mut self) {
        let Some(report) = self.controller.state().report() else {
            self.error = Some(localize("No report is open.", "Aucun relevé n'est ouvert.").into());
            return;
        };
        match report.folder.save_report(&report.report.to_text(self.view)) {
            Ok(path) => {
                self.error = None;
                self.status_message = Some(tr!(
                    "rapport écrit : {}",
                    "report written: {}",
                    path.display()
                ));
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn open_report_folder(&mut self) {
        let Some(folder) = self
            .controller
            .state()
            .report()
            .map(|report| report.folder.dir.clone())
        else {
            self.error = Some(
                localize(
                    "No report folder is available.",
                    "Aucun dossier de relevé n'est disponible.",
                )
                .into(),
            );
            return;
        };
        self.open_folder(folder);
    }

    fn open_data_folder(&mut self) {
        self.open_folder(self.data_dir.clone());
    }

    fn open_folder(&mut self, folder: PathBuf) {
        if let Err(error) = std::fs::create_dir_all(&folder) {
            self.error = Some(error.to_string());
            return;
        }
        #[cfg(all(target_os = "macos", feature = "appkit"))]
        let opened = {
            let path = folder.to_string_lossy();
            let Ok(path) = CString::new(path.as_bytes()) else {
                self.error = Some(
                    localize(
                        "The folder path is invalid.",
                        "Le chemin du dossier est invalide.",
                    )
                    .into(),
                );
                return;
            };
            unsafe { droiddiag_appkit_open_folder(path.as_ptr()) != 0 }
        };
        #[cfg(target_os = "linux")]
        let opened = std::process::Command::new("xdg-open")
            .arg(folder)
            .spawn()
            .is_ok();
        if !opened {
            self.error = Some(
                localize(
                    "Could not open the folder.",
                    "Impossible d'ouvrir le dossier.",
                )
                .into(),
            );
        } else {
            self.error = None;
            self.status_message = Some(localize("folder opened", "dossier ouvert").into());
        }
    }

    fn prepare_selected_action(&mut self, kind: Kind) {
        let Some(package) = self.selected_package.clone() else {
            self.error = Some(localize("Select an app first", "Choisis d'abord une appli").into());
            return;
        };
        self.dispatch(Command::SetAction {
            package,
            kind,
            selected: true,
        });
        if self.error.is_none()
            && !matches!(
                self.controller.state().actions().prompt(),
                Some(ActionPrompt::Unlock { .. })
            )
        {
            self.dispatch(Command::PrepareActionPreview);
        }
    }

    pub(crate) fn model(&mut self) -> ModelStorage {
        let mut model = ModelStorage::new();
        let state = self.controller.state();
        let report = state.report();
        let apk_mode = state.apks().selection_open() && state.apks().folder().is_some();
        let filter = self.filter.to_lowercase();
        let mut packages = Vec::new();
        let mut devices = Vec::new();
        let mut device_serials = Vec::new();
        for device in state.devices() {
            let ready_note = device
                .ready
                .as_ref()
                .err()
                .map(|message| format!(" — {message}"))
                .unwrap_or_default();
            let label = format!(
                "{} ({}){}",
                if device.model.is_empty() {
                    &device.serial
                } else {
                    &device.model
                },
                device.serial,
                ready_note
            );
            devices.push(NativeDevice {
                label: model.text(&label),
            });
            device_serials.push(device.serial.clone());
        }
        let selected_device = report
            .and_then(|loaded| loaded.phone.as_ref())
            .and_then(|phone| {
                device_serials
                    .iter()
                    .position(|serial| serial == &phone.serial)
            })
            .map_or(-1, |index| index as i32);
        let selected_item = if apk_mode {
            if let Some(folder) = state.apks().folder() {
                for candidate in &folder.found().list {
                    let package = candidate.pkg();
                    if !filter.is_empty() && !package.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let label = format!("{} · {:?}", package, candidate.change);
                    let label = model.text(&label);
                    model.rows.push(NativeRow {
                        label,
                        group: 0,
                        selected: i32::from(folder.is_selected(package)),
                    });
                    packages.push(package.to_string());
                }
            }
            None
        } else if let Some(loaded) = report {
            for item in &loaded.report.items {
                if !self.view.shows(item.group) || !matches_filter(item, &filter) {
                    continue;
                }
                let label = format!(
                    "{} · {} · {}",
                    item.pkg,
                    item.group.title(),
                    item.state_text()
                );
                let label = model.text(&label);
                model.rows.push(NativeRow {
                    label,
                    group: group_code(item.group),
                    selected: 0,
                });
                packages.push(item.pkg.clone());
            }
            self.selected_package
                .as_ref()
                .and_then(|package| loaded.report.get(package))
        } else {
            None
        };
        let selected_row = self
            .selected_package
            .as_ref()
            .and_then(|selected| packages.iter().position(|package| package == selected))
            .map_or(-1, |index| index as i32);
        if selected_row >= 0 {
            model.rows[selected_row as usize].selected = 1;
        }
        self.visible_packages = packages;

        let (report_header, detail) = if let Some(loaded) = report {
            let snapshot = &loaded.report.snap;
            let proposed = loaded.report.count(Group::First) + loaded.report.count(Group::Second);
            let disabled = loaded.report.count(Group::Off);
            let proposed_count = lang::counted(
                proposed,
                "appli proposée",
                "applis proposées",
                "app proposed",
                "apps proposed",
            );
            let total_count =
                lang::counted(loaded.report.items.len(), "appli", "applis", "app", "apps");
            let disabled_count = lang::counted(
                disabled,
                "appli désactivée ou retirée",
                "applis désactivées ou retirées",
                "app disabled or removed",
                "apps disabled or removed",
            );
            let counts = tr!(
                "{} sur {} · {}",
                "{} out of {} · {}",
                proposed_count,
                total_count,
                disabled_count
            );
            let header = format!(
                "{} — {} · Android {} · {} · bootloader {}{} · {}{}",
                snapshot.model(),
                snapshot.prop("ro.product.device"),
                snapshot.prop("ro.build.version.release"),
                snapshot.prop("ro.build.version.security_patch"),
                loaded.report.lock_text(),
                if loaded.phone.is_none() {
                    localize(
                        " · saved state, no phone",
                        " · relevé enregistré, sans téléphone",
                    )
                } else {
                    ""
                },
                counts,
                if snapshot.gaps.is_empty() {
                    String::new()
                } else {
                    tr!(" · lacunes : {}", " · gaps: {}", snapshot.gaps.join(", "))
                },
            );
            let detail = selected_item.map_or_else(
                || {
                    localize(
                        "Select an app to see its details.",
                        "Sélectionne une appli pour afficher son détail.",
                    )
                    .to_string()
                },
                |item| {
                    let group = tr!("{} : {}", "{}: {}", item.group.title(), item.group.legend());
                    let mut detail = format!(
                        "{}\n\n{}\n\n{}\n\n{}\n{}\n{}{}",
                        item.pkg,
                        group,
                        item.advice.why,
                        tr!("État : {}", "State: {}", item.state_text()),
                        tr!("Origine : {}", "Origin: {}", item.origin()),
                        if item.roles.is_empty() {
                            String::new()
                        } else {
                            tr!("\nRôles : {}", "\nRoles: {}", item.roles_text())
                        },
                        item.advice.uad.as_ref().map_or_else(String::new, |(rating, _)| {
                            tr!("\nAvis UAD-NG : {}", "\nUAD-NG advice: {}", uad_word(rating))
                        }),
                    );
                    if item.state == State::Active {
                        match item.risk() {
                            Risk::Danger(text) if text != item.advice.why => {
                                detail.push_str(&format!("\n\n{text}"));
                            }
                            Risk::Danger(_) => detail.push_str(&format!("\n\n{}", localize("The phone may no longer start. Unlock this action first.", "Le téléphone peut ne plus démarrer. Déverrouille d'abord cette action."))),
                            Risk::Warn(text) => detail.push_str(&format!("\n\n{text}")),
                            Risk::Note(_) | Risk::None => {}
                        }
                    } else if let Some(note) = item.restore_note() {
                        detail.push_str(&format!("\n\n{note}"));
                    }
                    if let Some((_, text)) = item.advice.uad.as_ref().filter(|(_, text)| !text.is_empty()) {
                        detail.push_str(&tr!("\n\nTexte d'UAD-NG (en anglais) :\n{}", "\n\nUAD-NG text:\n{}", text));
                    }
                    if item.state == State::Removed && item.saved {
                        detail.push_str(&format!("\n\n{}", localize("A saved APK copy is available for manual installation.", "Une copie APK est disponible pour une installation manuelle.")));
                    }
                    detail
                },
            );
            (header, detail)
        } else {
            let header = if state.devices().is_empty() {
                localize("No phone report is open. Connect an Android phone with USB debugging enabled, then choose Look again.", "Aucun relevé ouvert. Branche un téléphone Android avec le débogage USB activé, puis choisis Rechercher.").to_string()
            } else {
                localize(
                    "Choose a ready phone from the device menu, or open a saved report.",
                    "Choisis un téléphone prêt dans la liste, ou ouvre un relevé enregistré.",
                )
                .to_string()
            };
            (header, String::new())
        };
        let mut plan = state
            .actions()
            .plan()
            .iter()
            .filter(|(_, action)| action.on)
            .map(|(package, action)| {
                let kind = match action.kind {
                    Kind::Disable => localize("Disable", "Désactiver"),
                    Kind::Uninstall => localize("Remove", "Retirer"),
                    Kind::Restore => localize("Restore", "Restaurer"),
                    Kind::Install => localize("Install", "Installer"),
                };
                format!("{kind}  {package}")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if plan.is_empty() {
            plan = localize("No actions prepared.", "Aucune action préparée.").into();
        }
        if apk_mode {
            if let Some(folder) = state.apks().folder() {
                let selected = lang::counted(
                    folder.selected().len(),
                    "APK sélectionné",
                    "APK sélectionnés",
                    "APK selected",
                    "APKs selected",
                );
                plan = tr!(
                    "Dossier : {} · {}",
                    "Folder: {} · {}",
                    folder.dir().display(),
                    selected
                );
            }
        }
        let operation_status =
            match state.apks().operation() {
                Some(
                    ApkOperation::Installing { step, .. } | ApkOperation::Sending { step, .. },
                ) if !step.is_empty() => Some(step.clone()),
                Some(ApkOperation::Installed {
                    result: Ok(outcome),
                    lines,
                    ..
                }) => {
                    let mut status = droiddiag::action::count_text(outcome);
                    let failures = lines
                        .iter()
                        .filter_map(|(op, result)| {
                            result
                                .as_ref()
                                .and_then(|result| result.as_ref().err())
                                .map(|error| format!("{}: {error}", op.pkg))
                        })
                        .collect::<Vec<_>>();
                    if !failures.is_empty() {
                        status.push_str("\n");
                        status.push_str(&failures.join("\n"));
                    }
                    Some(status)
                }
                Some(ApkOperation::Installed {
                    result: Err(error), ..
                }) => Some(error.clone()),
                Some(ApkOperation::Sent { results, .. }) => {
                    let failures = results
                        .iter()
                        .filter_map(|(package, result)| {
                            result
                                .as_ref()
                                .err()
                                .map(|error| format!("{package}: {error}"))
                        })
                        .collect::<Vec<_>>();
                    let successes = results.len().saturating_sub(failures.len());
                    let copied = lang::counted(
                        successes,
                        "APK copié sur le téléphone",
                        "APK copiés sur le téléphone",
                        "APK copied to phone",
                        "APKs copied to phone",
                    );
                    Some(if failures.is_empty() {
                        copied
                    } else {
                        format!("{copied}\n{}", failures.join("\n"))
                    })
                }
                _ => None,
            };
        let status = state
            .progress()
            .or(self.controller.visible_label(Duration::from_millis(400)))
            .or(operation_status.as_deref())
            .or(self.status_message.as_deref())
            .or(state.actions().status())
            .or(state.apks().status())
            .or(state.settings().status())
            .unwrap_or("");
        let mut prompt = prompt_data(state);
        if prompt.kind == 0 {
            if let Some(since) =
                apk_result_since(state).filter(|since| self.apk_result_seen != Some(*since))
            {
                prompt = apk_result_data(state, since);
            }
        }
        let signature = (prompt.kind != 0).then(|| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}:{}",
                prompt.kind,
                prompt.all,
                prompt.has_uncopied,
                prompt.has_refused,
                prompt.has_saved_apks,
                prompt.has_reread,
                prompt.identity,
                prompt.text
            )
        });
        if signature != self.prompt_key {
            self.prompt_key = signature;
            self.prompt_id = self.prompt_id.wrapping_add(1);
        }
        let live_phone = i32::from(report.is_some_and(|loaded| loaded.phone.is_some()));
        let selected_item = if apk_mode { None } else { selected_item };
        let has_checked_actions = state.actions().plan().values().any(|action| action.on);
        let action_error = state.action_error();
        let settings = state.settings();
        let labels = |english: &'static str, french: &'static str| localize(english, french);
        model.values = NativeModel {
            title: model.text(&tr!(
                "droiddiag {} — diagnostic et débloat d'un téléphone Android",
                "droiddiag {} — check and debloat an Android phone",
                droiddiag::VERSION
            )),
            status: model.text(status),
            error: model.text(
                self.error
                    .as_deref()
                    .or(state.error())
                    .or(action_error.as_deref())
                    .unwrap_or(""),
            ),
            report_header: model.text(&report_header),
            report_text: model
                .text(&report.map_or_else(String::new, |report| report.report.to_text(self.view))),
            report_folder: model.text(&report.map_or_else(String::new, |report| {
                report.folder.dir.display().to_string()
            })),
            detail: model.text(&detail),
            selected_package: model.text(self.selected_package.as_deref().unwrap_or("")),
            plan: model.text(&plan),
            last_result: model.text(labels("Result…", "Résultat…")),
            discover: model.text(labels("Look again", "Rechercher")),
            open_snapshot: model.text(labels("Open report…", "Ouvrir un relevé…")),
            read_again: model.text(labels("Read again", "Relire")),
            scan_apks: model.text(labels("Choose folder…", "Choisir dossier…")),
            filter_placeholder: model.text(labels(
                "Filter packages, advice and roles",
                "Filtrer les paquets, avis et rôles",
            )),
            app_header: model.text(if apk_mode {
                labels("APK candidates", "Candidats APK")
            } else {
                labels("Applications", "Applications")
            }),
            scope_essentials: model.text(labels("Essentials", "L'essentiel")),
            scope_proposed: model.text(labels("Proposals", "Propositions")),
            scope_all: model.text(labels("Everything", "Tout")),
            save_report: model.text(labels("Save", "Enregistrer")),
            copy_report: model.text(labels("Copy", "Copier")),
            open_report_folder: model.text(labels("Folder", "Dossier")),
            open_data_folder: model.text(labels("Open data folder", "Ouvrir le dossier")),
            send_saved_apk: model.text(labels("Send saved APK…", "Envoyer l'APK…")),
            copy_package_name: model.text(labels("Copy name", "Copier nom")),
            disable: model.text(labels("Disable…", "Désactiver…")),
            remove: model.text(labels("Remove…", "Retirer…")),
            restore: model.text(labels("Restore…", "Restaurer…")),
            keep: model.text(if selected_item.is_some_and(|item| item.kept) {
                labels("Unkeep", "Ne plus garder")
            } else {
                labels("Keep", "Garder")
            }),
            preview: model.text(labels("Review…", "Vérifier…")),
            undo: model.text(labels("Undo…", "Annuler…")),
            clear: model.text(labels("Clear plan", "Vider le plan")),
            stop: model.text(labels("Stop", "Arrêter")),
            settings: model.text(labels("Settings…", "Réglages…")),
            language: model.text(if lang::english() {
                "Switch to French"
            } else {
                "Passer en anglais"
            }),
            update_uad: model.text(labels("Update UAD", "Actualiser UAD")),
            purge_phone: model.text(labels("Phone journals…", "Journaux du téléphone…")),
            purge_all: model.text(labels("All journals…", "Tous les journaux…")),
            delete_unneeded: model.text(labels(
                "Delete unused APK copies…",
                "Effacer les APK inutiles…",
            )),
            delete_all: model.text(labels(
                "Delete all APK copies…",
                "Effacer toutes les copies…",
            )),
            toggle_purge_all: model.text(if lang::english() {
                "Undo journals"
            } else {
                "Journaux d'annulation"
            }),
            apk_toggle: model.text(labels("Toggle selection", "Inverser sélection")),
            apk_select_all: model.text(labels("Select all", "Tout cocher")),
            apk_clear: model.text(labels("Clear", "Vider")),
            apk_save: model.text(labels("Save", "Enregistrer")),
            apk_install: model.text(labels("Install", "Installer")),
            apk_send: model.text(labels("Send", "Envoyer")),
            apk_close: model.text(labels("Close", "Fermer")),
            prompt_title: model.text(&prompt.title),
            prompt_text: model.text(&prompt.text),
            prompt_confirm: model.text(match prompt.kind {
                2 => labels("Apply", "Appliquer"),
                3 | 6 => labels("Close", "Fermer"),
                4 | 5 => labels("Confirm", "Confirmer"),
                _ => labels("Continue", "Continuer"),
            }),
            prompt_cancel: model.text(labels("Cancel", "Annuler")),
            prompt_backup: model.text(labels(
                "I backed up photos, contacts and messages",
                "J'ai sauvegardé les photos, contacts et messages",
            )),
            prompt_wipe: model.text(labels(
                "Erase data permanently",
                "Effacer les données définitivement",
            )),
            prompt_no_copy: model.text(labels("Remove without a copy…", "Retirer sans copie…")),
            prompt_copy_apks: model.text(labels("Send refused APKs…", "Envoyer APK refusés…")),
            prompt_saved_apks: model.text(labels("Send saved APKs…", "Envoyer APK enregistrés…")),
            prompt_read_again: model.text(labels("Copied, read again", "Copié, relire")),
            settings_header: model.text(labels(
                "Settings and data cleanup",
                "Réglages et nettoyage des données",
            )),
            settings_status: model.text(self.error.as_deref().unwrap_or(&tr!(
                "Dossier : {} · {} · {} · {} · {}",
                "Data directory: {} · {} · {} · {} · {}",
                self.data_dir.display(),
                lang::counted(
                    settings.journal_this_phone().len(),
                    "journal sur ce téléphone",
                    "journaux sur ce téléphone",
                    "phone journal",
                    "phone journals"
                ),
                lang::counted(
                    settings.journal_all().len(),
                    "journal au total",
                    "journaux au total",
                    "journal in total",
                    "journals in total"
                ),
                lang::counted(
                    settings.copies().len(),
                    "copie APK",
                    "copies APK",
                    "APK copy",
                    "APK copies"
                ),
                lang::counted(
                    settings.unneeded_copies().len(),
                    "copie inutile",
                    "copies inutiles",
                    "unneeded APK copy",
                    "unneeded APK copies"
                )
            ))),
            devices: devices.as_ptr(),
            device_count: devices.len(),
            selected_device,
            rows: model.rows.as_ptr(),
            row_count: model.rows.len(),
            selected_row,
            view: view_index(self.view),
            mode: i32::from(apk_mode),
            has_report: i32::from(report.is_some()),
            has_last_action_result: i32::from(state.actions().last_result().is_some()),
            can_send_saved_apk: i32::from(
                selected_item.is_some_and(|item| item.state == State::Removed && item.saved)
                    && live_phone == 1
                    && !apk_mode,
            ),
            live_phone,
            busy: i32::from(self.controller.busy()),
            can_disable: i32::from(
                selected_item.is_some_and(|item| item.can_disable().is_ok())
                    && live_phone == 1
                    && !apk_mode,
            ),
            can_remove: i32::from(
                selected_item.is_some_and(|item| item.can_uninstall().is_ok())
                    && live_phone == 1
                    && !apk_mode,
            ),
            can_restore: i32::from(
                selected_item.is_some_and(|item| item.can_restore().is_ok())
                    && live_phone == 1
                    && !apk_mode,
            ),
            can_keep: i32::from(
                selected_item.is_some_and(|item| {
                    item.kept
                        || matches!(
                            item.group,
                            Group::First | Group::Second | Group::Choice | Group::Uad
                        )
                }) && !apk_mode,
            ),
            keep_checked: i32::from(selected_item.is_some_and(|item| item.kept)),
            can_preview: i32::from(
                has_checked_actions
                    && action_error.is_none()
                    && live_phone == 1
                    && !self.controller.busy(),
            ),
            can_undo: i32::from(
                report.is_some_and(|loaded| loaded.phone.is_some() && loaded.undo.is_some())
                    && !self.controller.busy(),
            ),
            can_stop: i32::from(
                matches!(state.actions().prompt(), Some(ActionPrompt::Running { .. }))
                    || matches!(
                        state.apks().operation(),
                        Some(ApkOperation::Installing { .. } | ApkOperation::Sending { .. })
                    ),
            ),
            prompt_kind: prompt.kind,
            prompt_all: prompt.all,
            prompt_first_use: prompt.first_use,
            prompt_wipe_allowed: prompt.wipe_allowed,
            prompt_backup_acknowledged: prompt.backup_acknowledged,
            prompt_wipe_checked: prompt.wipe_checked,
            prompt_has_uncopied: prompt.has_uncopied,
            prompt_has_refused: prompt.has_refused,
            prompt_has_saved_apks: prompt.has_saved_apks,
            prompt_has_reread: prompt.has_reread,
            prompt_id: if prompt.kind == 0 { 0 } else { self.prompt_id },
            english: i32::from(lang::english()),
            purge_all_checked: i32::from(settings.purge_all()),
            phone_journal_count: settings.journal_this_phone().len(),
            all_journal_count: settings.journal_all().len(),
            apk_copy_count: settings.copies().len(),
            unneeded_copy_count: settings.unneeded_copies().len(),
        };
        model.devices = devices;
        model
    }

    #[cfg(all(target_os = "linux", feature = "gtk"))]
    pub(crate) fn controller_state(&self) -> &crate::controller::ControllerState {
        self.controller.state()
    }
}

impl PromptData {
    fn empty() -> Self {
        Self {
            kind: 0,
            all: 0,
            first_use: 0,
            wipe_allowed: 0,
            backup_acknowledged: 0,
            wipe_checked: 0,
            has_uncopied: 0,
            has_refused: 0,
            has_saved_apks: 0,
            has_reread: 0,
            identity: String::new(),
            title: String::new(),
            text: String::new(),
        }
    }
}

fn prompt_data(state: &crate::controller::ControllerState) -> PromptData {
    if let Some(all) = state.settings().purge_confirmation() {
        let count = if all {
            state.settings().journal_all().len()
        } else {
            state.settings().journal_this_phone().len()
        };
        let includes_undo = localize("yes", "oui");
        let excludes_undo = localize("no", "non");
        return PromptData {
            kind: 4,
            all: i32::from(all),
            title: localize(
                "Confirm journal cleanup",
                "Confirmer le nettoyage des journaux",
            )
            .into(),
            text: tr!(
                "Effacer {} ? Les choix et relevés sont conservés. Journaux d'annulation inclus : {}.",
                "Delete {}? Choices and reports are preserved. Undo journals included: {}.",
                lang::counted(
                    count,
                    "fichier de journal",
                    "fichiers de journal",
                    "journal file",
                    "journal files"
                ),
                if state.settings().purge_all() {
                    includes_undo
                } else {
                    excludes_undo
                }
            ),
            ..PromptData::empty()
        };
    }
    if let Some(all) = state.settings().copies_confirmation() {
        let count = if all {
            state.settings().copies().len()
        } else {
            state.settings().unneeded_copies().len()
        };
        return PromptData {
            kind: 5,
            all: i32::from(all),
            title: localize("Confirm APK cleanup", "Confirmer le nettoyage des APK").into(),
            text: tr!(
                "Effacer {} ? Les applis ordinaires retirées ne seront peut-être plus restaurables par DroidDiag.",
                "Delete {}? Removed ordinary apps may no longer be restorable through DroidDiag.",
                lang::counted(
                    count,
                    "copie d'APK",
                    "copies d'APK",
                    "saved APK copy",
                    "saved APK copies"
                )
            ),
            ..PromptData::empty()
        };
    }
    match state.actions().prompt() {
        Some(ActionPrompt::Unlock { op, reason, .. }) => PromptData {
            kind: 1,
            title: localize("Dangerous action", "Action dangereuse").into(),
            text: tr!(
                "{} peut empêcher le téléphone de démarrer. Saisis exactement le nom de paquet pour déverrouiller l'action :\n{}\n\n{}",
                "{} may prevent the phone from booting. Type this exact package name to unlock the action:\n{}\n\n{}",
                op.pkg,
                op.pkg,
                reason
            ),
            ..PromptData::empty()
        },
        Some(ActionPrompt::Preview {
            ops,
            first_use,
            backups_acknowledged,
            wipe,
            ..
        }) => {
            let mut lines = Vec::new();
            for op in ops {
                let kind = match op.kind {
                    Kind::Disable => localize("Disable", "Désactiver"),
                    Kind::Uninstall => localize("Remove", "Retirer"),
                    Kind::Restore => localize("Restore", "Restaurer"),
                    Kind::Install => localize("Install", "Installer"),
                };
                lines.push(format!("{kind}  {}", op.pkg));
                if let Some(item) = state.report().and_then(|report| report.report.get(&op.pkg)) {
                    let risk = item.risk();
                    if !risk.text().is_empty() {
                        lines.push(format!("  {}", risk.text()));
                    }
                    if op.kind == Kind::Uninstall && item.system {
                        lines.push(localize("  System app removal follows the current bootloader-lock policy.", "  Le retrait d'une appli système dépend du verrouillage actuel du bootloader.").into());
                    } else if op.kind == Kind::Uninstall && !op.bare {
                        lines.push(localize("  DroidDiag saves the APK first; if that copy fails, the app is left in place.", "  DroidDiag sauvegarde d'abord l'APK ; si la copie échoue, l'appli reste en place.").into());
                    }
                    if op.kind == Kind::Restore
                        && item.state == droiddiag::report::State::Removed
                        && !item.system
                    {
                        lines.push(localize("  Android may ask you to approve installation; keep the phone screen on.", "  Android peut demander d'approuver l'installation ; garde l'écran du téléphone allumé.").into());
                    }
                }
                if op.bare {
                    lines.push(localize("  No APK copy will be made; DroidDiag may not be able to restore this app.", "  Aucune copie APK ne sera faite ; DroidDiag pourrait ne pas pouvoir restaurer cette appli.").into());
                }
                if op.wipe {
                    lines.push(
                        localize(
                            "  This permanently erases the app's data.",
                            "  Cette action efface définitivement les données de l'appli.",
                        )
                        .into(),
                    );
                }
            }
            if *first_use {
                lines.push(
                    localize(
                        "Back up photos, contacts and messages before continuing.",
                        "Sauvegarde tes photos, contacts et messages avant de continuer.",
                    )
                    .into(),
                );
            }
            PromptData {
                kind: 2,
                first_use: i32::from(*first_use),
                wipe_allowed: i32::from(ops.iter().any(|op| {
                    op.kind == Kind::Uninstall
                        && state.report().is_some_and(|report| {
                            report.report.get(&op.pkg).is_some_and(|item| !item.system)
                        })
                })),
                backup_acknowledged: i32::from(*backups_acknowledged),
                wipe_checked: i32::from(*wipe),
                title: localize("Action preview", "Aperçu des actions").into(),
                text: lines.join("\n"),
                ..PromptData::empty()
            }
        }
        Some(ActionPrompt::Finished) => action_result_data(state),
        _ => PromptData::empty(),
    }
}

fn action_result_data(state: &crate::controller::ControllerState) -> PromptData {
    let Some(result) = state.actions().last_result() else {
        return PromptData::empty();
    };
    let same_phone = state
        .report()
        .and_then(|report| report.phone.as_ref())
        .is_some_and(|phone| phone.serial == result.phone_serial);
    let saved_apks = state.saved_apks_for_action();
    let refused = state.apks().refused_install_candidates();
    let mut lines = vec![format!(
        "{}.",
        droiddiag::action::count_text(&result.outcome)
    )];
    if let Some(stopped) = &result.outcome.stopped {
        lines.push(stopped.clone());
    }
    for (op, outcome) in result
        .lines
        .iter()
        .filter(|(_, outcome)| !matches!(outcome, Some(Ok(()))))
    {
        lines.push(format!(
            "{} {} · {}",
            op.kind.label(),
            op.pkg,
            outcome
                .as_ref()
                .and_then(|outcome| outcome.as_ref().err())
                .map_or_else(
                    || localize("not completed", "non terminée").into(),
                    Clone::clone
                )
        ));
    }
    for (op, _outcome) in result
        .lines
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Some(Ok(()))))
    {
        lines.push(format!(
            "{} {} · {}",
            op.kind.label(),
            op.pkg,
            localize("done", "fait")
        ));
    }
    if result.outcome.done.iter().any(|op| op.forced) {
        lines.push(localize("Dangerous app removed. Check that the phone still responds before rebooting; undo promptly if it does not.", "Appli dangereuse retirée. Vérifie que le téléphone répond avant de redémarrer ; annule rapidement sinon.").into());
    } else if result
        .outcome
        .done
        .iter()
        .any(|op| matches!(op.kind, Kind::Disable | Kind::Uninstall))
    {
        lines.push(localize("No need to reboot immediately. Reboot before the next batch to check the phone still starts.", "Pas besoin de redémarrer tout de suite. Fais-le avant le lot suivant pour vérifier que le téléphone redémarre.").into());
    }
    if !saved_apks.is_empty() {
        lines.push(localize("Saved APK copies are available to copy to the phone for manual installation.", "Les copies APK enregistrées peuvent être copiées sur le téléphone pour une installation manuelle.").into());
    }
    if !refused.is_empty() {
        lines.push(localize("This phone refused installation by cable; these APKs can be copied to Downloads for manual installation.", "Ce téléphone a refusé l'installation par câble ; ces APK peuvent être copiés dans Téléchargements pour une installation manuelle.").into());
    }
    if !result.outcome.uncopied.is_empty() {
        lines.push(localize("No APK backup was made for these apps. Removing them without a copy is a separate, irreversible-risk confirmation.", "Aucune copie APK n'a été faite pour ces applis. Leur retrait sans copie nécessite une confirmation distincte et comporte un risque irréversible.").into());
    }
    lines.push(tr!(
        "Journal : {}",
        "Journal: {}",
        result.outcome.journal.display()
    ));
    PromptData {
        kind: 3,
        has_uncopied: i32::from(same_phone && !result.outcome.uncopied.is_empty()),
        has_refused: i32::from(!refused.is_empty()),
        has_saved_apks: i32::from(!saved_apks.is_empty()),
        identity: format!("{:?}", result.since),
        title: localize("Action result", "Résultat de l'action").into(),
        text: lines.join("\n\n"),
        ..PromptData::empty()
    }
}

fn apk_result_since(state: &crate::controller::ControllerState) -> Option<std::time::Instant> {
    match state.apks().operation() {
        Some(ApkOperation::Installed { since, .. } | ApkOperation::Sent { since, .. }) => {
            Some(*since)
        }
        _ => None,
    }
}

fn apk_result_data(
    state: &crate::controller::ControllerState,
    since: std::time::Instant,
) -> PromptData {
    match state.apks().operation() {
        Some(ApkOperation::Installed {
            result: Ok(outcome),
            lines,
            since: installed_at,
            ..
        }) if *installed_at == since => {
            if installed_at.elapsed() < Duration::from_secs(1) {
                return PromptData::empty();
            }
            let refused = state.apks().refused_install_candidates();
            let mut messages = vec![format!("{}.", droiddiag::action::count_text(outcome))];
            if let Some(stopped) = &outcome.stopped {
                messages.push(stopped.clone());
            }
            for (op, result) in lines {
                let result = result
                    .as_ref()
                    .and_then(|result| result.as_ref().err())
                    .map_or_else(|| localize("done", "fait").into(), Clone::clone);
                messages.push(format!("{} {} · {result}", op.kind.label(), op.pkg));
            }
            messages.push(tr!(
                "Journal : {}",
                "Journal: {}",
                outcome.journal.display()
            ));
            if !refused.is_empty() {
                messages.push(localize("Cable installation was refused; the APKs can be copied to phone Downloads for manual installation.", "L'installation par câble a été refusée ; les APK peuvent être copiés dans Téléchargements pour une installation manuelle.").into());
            }
            PromptData {
                kind: 6,
                has_refused: i32::from(!refused.is_empty()),
                identity: format!("{since:?}"),
                title: localize("APK installation result", "Résultat de l'installation APK").into(),
                text: messages.join("\n\n"),
                ..PromptData::empty()
            }
        }
        Some(ApkOperation::Installed {
            result: Err(error),
            lines,
            since: installed_at,
            ..
        }) if *installed_at == since => {
            let mut messages = vec![tr!(
                "rien n'a été modifié : {error}",
                "nothing was changed: {error}"
            )];
            messages.extend(lines.iter().filter_map(|(op, result)| {
                result
                    .as_ref()
                    .and_then(|result| result.as_ref().err())
                    .map(|error| format!("{} {} · {error}", op.kind.label(), op.pkg))
            }));
            PromptData {
                kind: 6,
                identity: format!("{since:?}"),
                title: localize("APK installation failed", "Échec de l'installation APK").into(),
                text: messages.join("\n"),
                ..PromptData::empty()
            }
        }
        Some(ApkOperation::Sent {
            results,
            since: sent_at,
            ..
        }) if *sent_at == since => {
            let succeeded = results.iter().any(|(_, result)| result.is_ok());
            let messages = results
                .iter()
                .map(|(package, result)| match result {
                    Ok(saved) => format!("{package} · {}", saved.todo()),
                    Err(error) => format!("{package} · {error}"),
                })
                .collect::<Vec<_>>();
            PromptData {
                kind: 6,
                has_reread: i32::from(succeeded),
                identity: format!("{since:?}"),
                title: localize(
                    if succeeded {
                        "Copied to phone"
                    } else {
                        "Copy failed"
                    },
                    if succeeded {
                        "Copié sur le téléphone"
                    } else {
                        "Échec de la copie"
                    },
                )
                .into(),
                text: messages.join("\n\n"),
                ..PromptData::empty()
            }
        }
        _ => PromptData::empty(),
    }
}

fn controller_error(error: ControllerError) -> String {
    match error {
        ControllerError::Busy => localize(
            "Another operation is already running.",
            "Une autre opération est déjà en cours.",
        )
        .into(),
        ControllerError::Failed(error) => error,
    }
}

#[cfg(all(target_os = "macos", feature = "appkit"))]
unsafe extern "C" fn tick_callback(context: *mut c_void) {
    if let Some(app) = unsafe { (context as *mut NativeApp).as_mut() } {
        app.tick();
    }
}

#[cfg(all(target_os = "macos", feature = "appkit"))]
unsafe extern "C" fn action_callback(
    context: *mut c_void,
    action: i32,
    first: i32,
    second: i32,
    value: *const c_char,
) {
    if let Some(app) = unsafe { (context as *mut NativeApp).as_mut() } {
        let value = if value.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(value) }
                .to_string_lossy()
                .into_owned()
        };
        app.action(action, first, second, value);
    }
}

#[cfg(all(target_os = "macos", feature = "appkit"))]
pub fn run() {
    let mut app = Box::new(NativeApp::new());
    let context = (&mut *app as *mut NativeApp).cast::<c_void>();
    unsafe { droiddiag_appkit_run(context, tick_callback, action_callback) };
}

#[cfg(test)]
mod native_tests {
    use super::*;

    #[test]
    fn shared_bridge_refresh_returns_a_model_without_rendering_appkit() {
        let data_dir =
            std::env::temp_dir().join(format!("droiddiag-native-bridge-{}", std::process::id()));
        let mut app = NativeApp {
            controller: Controller::new(
                Adb::find(None),
                Store::new(Some(data_dir.clone())),
                droiddiag::rules::Rules::builtin(),
                false,
            ),
            data_dir,
            view: View::default(),
            filter: String::new(),
            selected_package: None,
            visible_packages: Vec::new(),
            first_apks: None,
            observed_revision: 0,
            error: None,
            status_message: None,
            prompt_key: None,
            prompt_id: 0,
            apk_result_seen: None,
        };

        let model = app.refresh_model();

        assert_eq!(model.values.has_report, 0);
        assert_eq!(model.values.busy, 0);
        assert_eq!(model.values.prompt_kind, 0);
    }

    #[test]
    fn prompt_response_retires_de_duplication_key_except_for_apk_results() {
        let data_dir =
            std::env::temp_dir().join(format!("droiddiag-native-prompt-{}", std::process::id()));
        let controller = Controller::new(
            Adb::find(None),
            Store::new(Some(data_dir.clone())),
            droiddiag::rules::Rules::builtin(),
            false,
        );
        let mut app = NativeApp::from_controller(controller, data_dir);

        app.prompt_key = Some("action-prompt".into());
        app.handle_prompt_response(
            PromptResponse {
                ready: 1,
                accepted: 0,
                choice: 0,
                kind: 1,
                all: 0,
                backup_acknowledged: 0,
                wipe: 0,
                text: std::ptr::null_mut(),
            },
            String::new(),
        );
        assert_eq!(app.prompt_key, None);

        app.prompt_key = Some("apk-result".into());
        app.handle_prompt_response(
            PromptResponse {
                ready: 1,
                accepted: 0,
                choice: 0,
                kind: 6,
                all: 0,
                backup_acknowledged: 0,
                wipe: 0,
                text: std::ptr::null_mut(),
            },
            String::new(),
        );
        assert_eq!(app.prompt_key.as_deref(), Some("apk-result"));
    }
}

#[cfg(all(test, target_os = "macos", feature = "appkit"))]
mod tests {
    use super::*;

    #[test]
    fn cleanup_buttons_require_idle_and_phone_for_phone_specific_operations() {
        for action in [PURGE_PHONE, PURGE_ALL, DELETE_UNNEEDED, DELETE_ALL] {
            assert_eq!(unsafe { droiddiag_appkit_cleanup_enabled(action, 0, 1) }, 1);
            assert_eq!(unsafe { droiddiag_appkit_cleanup_enabled(action, 1, 1) }, 0);
            let expected = i32::from(matches!(action, PURGE_ALL | DELETE_ALL));
            assert_eq!(
                unsafe { droiddiag_appkit_cleanup_enabled(action, 0, 0) },
                expected
            );
        }
        assert_eq!(unsafe { droiddiag_appkit_cleanup_enabled(0, 0, 1) }, 0);
    }

    #[test]
    fn cleanup_prompts_are_parented_to_settings() {
        for kind in [1, 2, 3, 6] {
            assert_eq!(
                unsafe { droiddiag_appkit_prompt_uses_settings_window(kind) },
                0
            );
        }
        for kind in [4, 5] {
            assert_eq!(
                unsafe { droiddiag_appkit_prompt_uses_settings_window(kind) },
                1
            );
        }
    }

    #[test]
    fn empty_cleanup_requests_are_visible_in_settings() {
        let data_dir =
            std::env::temp_dir().join(format!("droiddiag-appkit-empty-{}", std::process::id()));
        let controller = Controller::new(
            Adb::find(None),
            Store::new(Some(data_dir.clone())),
            droiddiag::rules::Rules::builtin(),
            false,
        );
        let mut app = NativeApp {
            controller,
            data_dir,
            view: View::default(),
            filter: String::new(),
            selected_package: None,
            visible_packages: Vec::new(),
            first_apks: None,
            observed_revision: 0,
            error: None,
            status_message: None,
            prompt_key: None,
            prompt_id: 0,
            apk_result_seen: None,
        };
        for action in [PURGE_ALL, DELETE_ALL] {
            app.action(action, 0, 0, String::new());
            let error = app
                .error
                .as_deref()
                .expect("empty cleanup must be rejected")
                .to_owned();
            let model = app.model();
            let status = unsafe { CStr::from_ptr(model.values.settings_status) }
                .to_str()
                .unwrap();
            assert_eq!(status, error);
            assert_eq!(model.values.prompt_kind, 0);
        }
    }

    #[test]
    fn cleanup_prompts_follow_the_selected_language() {
        struct RestoreLanguage(bool);
        impl Drop for RestoreLanguage {
            fn drop(&mut self) {
                droiddiag::lang::set(self.0);
            }
        }

        let restore = RestoreLanguage(droiddiag::lang::english());
        let data_dir = std::env::temp_dir().join(format!(
            "droiddiag-appkit-localization-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = Store::new(Some(data_dir.clone()));
        let snapshot = droiddiag::snapshot::Snapshot::default();
        let folder = store.phone(&snapshot, "ABCD1234");
        let (_, journal) = folder.new_journal("20261226-010203").unwrap();
        drop(journal);
        let apk_dir = folder.dir.join("apk/org.example.saved");
        std::fs::create_dir_all(&apk_dir).unwrap();
        std::fs::write(apk_dir.join("base.apk"), "fake apk bytes").unwrap();
        std::fs::write(
            apk_dir.join("copie.txt"),
            format!("{} base.apk\n", "0".repeat(64)),
        )
        .unwrap();
        let controller = Controller::new(
            Adb::find(None),
            store,
            droiddiag::rules::Rules::builtin(),
            false,
        );
        let mut app = NativeApp {
            controller,
            data_dir: data_dir.clone(),
            view: View::default(),
            filter: String::new(),
            selected_package: None,
            visible_packages: Vec::new(),
            first_apks: None,
            observed_revision: 0,
            error: None,
            status_message: None,
            prompt_key: None,
            prompt_id: 0,
            apk_result_seen: None,
        };
        let native_text = |value| unsafe { CStr::from_ptr(value).to_str().unwrap().to_owned() };

        for (english, journal_title, apk_title) in [
            (true, "Confirm journal cleanup", "Confirm APK cleanup"),
            (
                false,
                "Confirmer le nettoyage des journaux",
                "Confirmer le nettoyage des APK",
            ),
        ] {
            droiddiag::lang::set(english);
            let labels = app.model();
            for (value, english_label, french_label) in [
                (
                    labels.values.open_data_folder,
                    "Open data folder",
                    "Ouvrir le dossier",
                ),
                (
                    labels.values.send_saved_apk,
                    "Send saved APK…",
                    "Envoyer l'APK…",
                ),
                (labels.values.copy_package_name, "Copy name", "Copier nom"),
                (labels.values.disable, "Disable…", "Désactiver…"),
                (labels.values.remove, "Remove…", "Retirer…"),
                (labels.values.restore, "Restore…", "Restaurer…"),
                (labels.values.preview, "Review…", "Vérifier…"),
                (labels.values.stop, "Stop", "Arrêter"),
                (
                    labels.values.delete_unneeded,
                    "Delete unused APK copies…",
                    "Effacer les APK inutiles…",
                ),
                (
                    labels.values.delete_all,
                    "Delete all APK copies…",
                    "Effacer toutes les copies…",
                ),
                (
                    labels.values.apk_toggle,
                    "Toggle selection",
                    "Inverser sélection",
                ),
                (labels.values.apk_clear, "Clear", "Vider"),
                (labels.values.apk_save, "Save", "Enregistrer"),
                (labels.values.apk_install, "Install", "Installer"),
                (labels.values.apk_send, "Send", "Envoyer"),
                (labels.values.apk_close, "Close", "Fermer"),
            ] {
                assert_eq!(
                    native_text(value),
                    if english { english_label } else { french_label }
                );
            }
            for include_undo in [false, true] {
                app.controller
                    .dispatch(Command::SetPurgeAll(include_undo))
                    .unwrap();
                app.controller
                    .dispatch(Command::RequestPurge(true))
                    .unwrap();
                let prompt = app.model();
                assert_eq!(native_text(prompt.values.prompt_title), journal_title);
                assert_eq!(
                    native_text(prompt.values.prompt_confirm),
                    if english { "Confirm" } else { "Confirmer" }
                );
                assert_eq!(
                    native_text(prompt.values.prompt_cancel),
                    if english { "Cancel" } else { "Annuler" }
                );
                let undo_label = match (english, include_undo) {
                    (true, false) => "no",
                    (true, true) => "yes",
                    (false, false) => "non",
                    (false, true) => "oui",
                };
                let prompt_text = native_text(prompt.values.prompt_text);
                assert!(prompt_text.contains(undo_label));
                assert!(prompt_text.starts_with(if english {
                    "Delete 1 journal file?"
                } else {
                    "Effacer 1 fichier de journal ?"
                }));
                app.controller.dispatch(Command::CancelPurge).unwrap();
            }

            app.controller
                .dispatch(Command::RequestDeleteCopies(true))
                .unwrap();
            let prompt = app.model();
            assert_eq!(native_text(prompt.values.prompt_title), apk_title);
            assert_eq!(
                native_text(prompt.values.prompt_confirm),
                if english { "Confirm" } else { "Confirmer" }
            );
            assert_eq!(
                native_text(prompt.values.prompt_cancel),
                if english { "Cancel" } else { "Annuler" }
            );
            assert!(
                native_text(prompt.values.prompt_text).starts_with(if english {
                    "Delete 1 saved APK copy?"
                } else {
                    "Effacer 1 copie d'APK ?"
                })
            );
            app.controller
                .dispatch(Command::CancelDeleteCopies)
                .unwrap();
        }

        drop(app);
        drop(restore);
        std::fs::remove_dir_all(data_dir).unwrap();
    }

    #[test]
    fn action_buttons_map_to_guarded_controller_commands() {
        assert_eq!(action_kind(PREPARE_DISABLE), Some(Kind::Disable));
        assert_eq!(action_kind(PREPARE_REMOVE), Some(Kind::Uninstall));
        assert_eq!(action_kind(PREPARE_RESTORE), Some(Kind::Restore));
        assert_eq!(action_kind(PREPARE_PREVIEW), None);
    }

    #[test]
    fn report_scope_buttons_map_to_report_views() {
        assert_eq!(view_for_segment(0), Some(View::Normal));
        assert_eq!(view_for_segment(1), Some(View::Proposed));
        assert_eq!(view_for_segment(2), Some(View::All));
        assert_eq!(view_for_segment(-1), None);
        assert_eq!(view_index(View::Normal), 0);
        assert_eq!(view_index(View::Proposed), 1);
        assert_eq!(view_index(View::All), 2);
    }

    #[test]
    fn group_codes_keep_the_selected_color_categories() {
        assert_eq!(group_code(Group::First), 1);
        assert_eq!(group_code(Group::Second), 2);
        assert_eq!(group_code(Group::Off), 3);
        assert_eq!(group_code(Group::System), 4);
        assert_eq!(group_code(Group::Never), 5);
        assert_eq!(group_code(Group::Leave), 6);
        assert_eq!(group_code(Group::Uad), 11);
    }

    #[test]
    fn native_model_and_prompt_match_the_appkit_abi() {
        let expected = [
            std::mem::size_of::<NativeModel>(),
            std::mem::offset_of!(NativeModel, devices),
            std::mem::offset_of!(NativeModel, view),
            std::mem::offset_of!(NativeModel, prompt_kind),
            std::mem::offset_of!(NativeModel, prompt_id),
            std::mem::size_of::<PromptResponse>(),
            std::mem::offset_of!(PromptResponse, choice),
            std::mem::offset_of!(PromptResponse, text),
        ];
        let actual =
            unsafe { std::slice::from_raw_parts(droiddiag_appkit_layout(), expected.len()) };
        assert_eq!(actual, expected.as_slice());
    }
}
