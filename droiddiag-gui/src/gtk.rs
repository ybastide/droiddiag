use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char};
use std::ptr;
use std::rc::{Rc, Weak};
use std::time::Duration;

use droiddiag::action::Kind;
use droiddiag::install::{Candidate, Change};
use droiddiag::report::State;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Dialog,
    Entry, EventControllerKey, Expander, FileChooserAction, FileChooserNative, Label, Orientation,
    Paned, ProgressBar, ScrolledWindow, TextView, Window,
};

use crate::controller::Command;
use crate::native::{self, ModelStorage, NativeApp, NativeModel, PromptResponse};

pub fn run() {
    let application = Application::builder()
        .application_id("org.droiddiag.gui")
        .build();
    application.connect_activate(|application| {
        let ui = Rc::new(RefCell::new(GtkUi::new(application)));
        GtkUi::connect(&ui);
        ui.borrow_mut().refresh();
        GtkUi::schedule_refresh(&ui);
    });
    application.run_with_args(&["droiddiag-gui-gtk"]);
}

struct GtkUi {
    native: Rc<RefCell<NativeApp>>,
    window: ApplicationWindow,
    title: Label,
    report_header: Label,
    welcome: Label,
    status: Label,
    error: Label,
    progress: ProgressBar,
    devices: ComboBoxText,
    device_labels: Vec<String>,
    discover: Button,
    open_snapshot: Button,
    read_again: Button,
    scan_apks: Button,
    settings_button: Button,
    filter: Entry,
    report_controls: GtkBox,
    scope: ComboBoxText,
    scope_labels: [String; 3],
    save_report: Button,
    copy_report: Button,
    report_folder: Button,
    report_area: Paned,
    groups: GtkBox,
    detail: TextView,
    detail_actions: GtkBox,
    disable: Button,
    remove: Button,
    restore: Button,
    keep: Button,
    copy_name: Button,
    send_saved: Button,
    action_panel: GtkBox,
    plan_label: Label,
    plan_controls: GtkBox,
    plan_rows: GtkBox,
    plan_signature: String,
    plan_select_all: Button,
    plan_unselect_all: Button,
    plan_remove_instead: Button,
    preview: Button,
    undo: Button,
    clear_plan: Button,
    result: Button,
    stop: Button,
    apk_panel: GtkBox,
    settings: Rc<RefCell<Option<SettingsWidgets>>>,
    rows_signature: String,
    apk_signature: String,
    prompt_id: u64,
    updating: Rc<Cell<bool>>,
    self_weak: Weak<RefCell<Self>>,
}

struct SettingsWidgets {
    window: Window,
    status: Label,
    language: Button,
    update_uad: Button,
    open_data_folder: Button,
    include_undo: CheckButton,
    purge_phone: Button,
    purge_all: Button,
    delete_unneeded: Button,
    delete_all: Button,
    close: Button,
}

impl GtkUi {
    fn new(application: &Application) -> Self {
        Self::with_native(application, NativeApp::new())
    }

    fn with_native(application: &Application, native_app: NativeApp) -> Self {
        let native = Rc::new(RefCell::new(native_app));
        let window = ApplicationWindow::builder()
            .application(application)
            .title("DroidDiag")
            .default_width(1150)
            .default_height(760)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 8);
        root.set_margin_top(10);
        root.set_margin_bottom(10);
        root.set_margin_start(10);
        root.set_margin_end(10);
        let title = Label::new(None);
        title.set_xalign(0.0);
        title.add_css_class("title-2");
        root.append(&title);

        let toolbar = GtkBox::new(Orientation::Horizontal, 6);
        let devices = ComboBoxText::new();
        devices.set_hexpand(true);
        let discover = Button::with_label("Look again");
        let open_snapshot = Button::with_label("Open report…");
        let read_again = Button::with_label("Read again");
        let scan_apks = Button::with_label("Install APKs…");
        let settings_button = Button::with_label("Settings…");
        for widget in [
            devices.upcast_ref::<gtk4::Widget>(),
            discover.upcast_ref(),
            open_snapshot.upcast_ref(),
            read_again.upcast_ref(),
            scan_apks.upcast_ref(),
            settings_button.upcast_ref(),
        ] {
            toolbar.append(widget);
        }
        root.append(&toolbar);

        let report_header = Label::new(None);
        report_header.set_xalign(0.0);
        report_header.set_wrap(true);
        root.append(&report_header);

        let welcome = Label::new(None);
        welcome.set_xalign(0.0);
        welcome.set_wrap(true);
        welcome.set_selectable(true);
        welcome.add_css_class("card");
        root.append(&welcome);

        let report_controls = GtkBox::new(Orientation::Horizontal, 6);
        let scope = ComboBoxText::new();
        let save_report = Button::with_label("Save");
        let copy_report = Button::with_label("Copy");
        let report_folder = Button::with_label("Folder");
        let filter = Entry::new();
        filter.set_hexpand(true);
        for widget in [
            scope.upcast_ref::<gtk4::Widget>(),
            save_report.upcast_ref(),
            copy_report.upcast_ref(),
            report_folder.upcast_ref(),
            filter.upcast_ref(),
        ] {
            report_controls.append(widget);
        }
        root.append(&report_controls);

        let split = Paned::new(Orientation::Horizontal);
        split.set_position(410);
        let groups = GtkBox::new(Orientation::Vertical, 2);
        let list_scroll = ScrolledWindow::new();
        list_scroll.set_min_content_width(330);
        list_scroll.set_child(Some(&groups));
        split.set_start_child(Some(&list_scroll));

        let right = GtkBox::new(Orientation::Vertical, 6);
        let detail = TextView::new();
        detail.set_editable(false);
        detail.set_cursor_visible(false);
        detail.set_wrap_mode(gtk4::WrapMode::WordChar);
        let detail_scroll = ScrolledWindow::new();
        detail_scroll.set_vexpand(true);
        detail_scroll.set_child(Some(&detail));
        right.append(&detail_scroll);

        let detail_actions = GtkBox::new(Orientation::Horizontal, 6);
        let disable = Button::with_label("Disable…");
        let remove = Button::with_label("Remove…");
        let restore = Button::with_label("Restore…");
        let keep = Button::with_label("Keep");
        let copy_name = Button::with_label("Copy name");
        let send_saved = Button::with_label("Send saved APK…");
        for button in [&disable, &remove, &restore, &keep, &copy_name, &send_saved] {
            detail_actions.append(button);
        }
        right.append(&detail_actions);
        split.set_end_child(Some(&right));
        split.set_vexpand(true);
        root.append(&split);

        let action_panel = GtkBox::new(Orientation::Vertical, 4);
        let plan_label = Label::new(None);
        plan_label.set_xalign(0.0);
        plan_label.set_wrap(true);
        action_panel.append(&plan_label);
        let plan_controls = GtkBox::new(Orientation::Horizontal, 5);
        let plan_select_all = Button::with_label("Select all");
        let plan_unselect_all = Button::with_label("Unselect all");
        let plan_remove_instead = Button::with_label("Remove instead");
        plan_controls.append(&plan_select_all);
        plan_controls.append(&plan_unselect_all);
        plan_controls.append(&plan_remove_instead);
        action_panel.append(&plan_controls);
        let plan_rows = GtkBox::new(Orientation::Vertical, 2);
        action_panel.append(&plan_rows);
        let action_buttons = GtkBox::new(Orientation::Horizontal, 6);
        let preview = Button::with_label("Review…");
        let undo = Button::with_label("Undo…");
        let clear_plan = Button::with_label("Clear plan");
        let result = Button::with_label("Result…");
        let stop = Button::with_label("Stop");
        for button in [&preview, &undo, &clear_plan, &result, &stop] {
            action_buttons.append(button);
        }
        action_panel.append(&action_buttons);
        root.append(&action_panel);

        let apk_panel = GtkBox::new(Orientation::Horizontal, 6);
        root.append(&apk_panel);
        let progress = ProgressBar::new();
        progress.set_show_text(true);
        root.append(&progress);
        let status = Label::new(None);
        status.set_xalign(0.0);
        root.append(&status);
        let error = Label::new(None);
        error.set_xalign(0.0);
        error.set_wrap(true);
        error.add_css_class("error");
        root.append(&error);
        window.set_child(Some(&root));

        let ui = Self {
            native,
            window,
            title,
            report_header,
            welcome,
            status,
            error,
            progress,
            devices,
            device_labels: Vec::new(),
            discover,
            open_snapshot,
            read_again,
            scan_apks,
            settings_button,
            filter,
            report_controls,
            scope,
            scope_labels: [String::new(), String::new(), String::new()],
            save_report,
            copy_report,
            report_folder,
            report_area: split,
            groups,
            detail,
            detail_actions,
            disable,
            remove,
            restore,
            keep,
            copy_name,
            send_saved,
            action_panel,
            plan_label,
            plan_controls,
            plan_rows,
            plan_signature: String::new(),
            plan_select_all,
            plan_unselect_all,
            plan_remove_instead,
            preview,
            undo,
            clear_plan,
            result,
            stop,
            apk_panel,
            settings: Rc::new(RefCell::new(None)),
            rows_signature: String::new(),
            apk_signature: String::new(),
            prompt_id: 0,
            updating: Rc::new(Cell::new(false)),
            self_weak: Weak::new(),
        };
        ui.window.present();
        ui
    }

    fn connect(ui: &Rc<RefCell<Self>>) {
        install_group_colors();
        ui.borrow_mut().self_weak = Rc::downgrade(ui);
        let weak = Rc::downgrade(ui);
        connect_action(&weak, &ui.borrow().discover, native::DISCOVER);
        connect_action(&weak, &ui.borrow().read_again, native::READ_AGAIN);
        connect_action(&weak, &ui.borrow().save_report, native::SAVE_REPORT);
        connect_action(
            &weak,
            &ui.borrow().report_folder,
            native::OPEN_REPORT_FOLDER,
        );
        connect_action(&weak, &ui.borrow().disable, native::PREPARE_DISABLE);
        connect_action(&weak, &ui.borrow().remove, native::PREPARE_REMOVE);
        connect_action(&weak, &ui.borrow().restore, native::PREPARE_RESTORE);
        connect_action(&weak, &ui.borrow().keep, native::TOGGLE_KEEP);
        connect_action(&weak, &ui.borrow().preview, native::PREPARE_PREVIEW);
        connect_action(&weak, &ui.borrow().undo, native::PREPARE_UNDO);
        connect_action(&weak, &ui.borrow().clear_plan, native::CLEAR_PLAN);
        connect_action(&weak, &ui.borrow().result, native::SHOW_LAST_ACTION_RESULT);
        connect_plan_bulk_action(&ui.borrow().plan_select_all, &ui.borrow().native, true);
        connect_plan_bulk_action(&ui.borrow().plan_unselect_all, &ui.borrow().native, false);
        connect_remove_instead(&ui.borrow().plan_remove_instead, &ui.borrow().native);

        let weak = Rc::downgrade(ui);
        let updating = ui.borrow().updating.clone();
        ui.borrow().devices.connect_changed(move |selector| {
            if updating.get() {
                return;
            }
            let Some(ui) = weak.upgrade() else { return };
            let Some(index) = selector.active() else {
                return;
            };
            let view = ui.borrow();
            view.native
                .borrow_mut()
                .action(native::OPEN_DEVICE, index as i32, 0, String::new());
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().filter.connect_changed(move |entry| {
            let Some(ui) = weak.upgrade() else { return };
            if let Ok(view) = ui.try_borrow() {
                view.native.borrow_mut().action(
                    native::FILTER_ROWS,
                    0,
                    0,
                    entry.text().to_string(),
                );
            }
        });

        let weak = Rc::downgrade(ui);
        let updating = ui.borrow().updating.clone();
        ui.borrow().scope.connect_changed(move |selector| {
            if updating.get() {
                return;
            }
            let Some(ui) = weak.upgrade() else { return };
            if let Some(index) = selector.active() {
                ui.borrow().native.borrow_mut().action(
                    native::SET_REPORT_VIEW,
                    index as i32,
                    0,
                    String::new(),
                );
            }
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().copy_report.connect_clicked(move |_| {
            let Some(ui) = weak.upgrade() else { return };
            let view = ui.borrow();
            let model = view.native.borrow_mut().model();
            let report = text(model.values.report_text);
            gtk4::prelude::RootExt::display(&view.window)
                .clipboard()
                .set_text(&report);
            view.native
                .borrow_mut()
                .action(native::COPY_REPORT, 0, 0, String::new());
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().copy_name.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                let view = ui.borrow();
                let model = view.native.borrow_mut().model();
                let package = text(model.values.selected_package);
                gtk4::prelude::RootExt::display(&view.window)
                    .clipboard()
                    .set_text(&package);
                view.native
                    .borrow_mut()
                    .action(native::COPY_PACKAGE_NAME, 0, 0, String::new());
            }
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().send_saved.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.borrow_mut().native.borrow_mut().action(
                    native::SEND_SAVED_APK,
                    0,
                    0,
                    String::new(),
                );
            }
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().stop.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                let view = ui.borrow();
                let stop_apk = view
                    .native
                    .borrow()
                    .controller_state()
                    .apks()
                    .operation()
                    .is_some();
                view.native.borrow_mut().action(
                    if stop_apk {
                        native::STOP_APK_OPERATION
                    } else {
                        native::STOP_ACTION
                    },
                    0,
                    0,
                    String::new(),
                );
            }
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().settings_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                GtkUi::open_settings(&ui);
            }
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().open_snapshot.connect_clicked(move |_| {
            GtkUi::choose_path(&weak, FileChooserAction::Open, native::OPEN_SNAPSHOT);
        });
        let weak = Rc::downgrade(ui);
        ui.borrow().scan_apks.connect_clicked(move |_| {
            GtkUi::choose_path(&weak, FileChooserAction::SelectFolder, native::SCAN_APKS);
        });

        let weak = Rc::downgrade(ui);
        ui.borrow().window.connect_close_request(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.borrow()
                    .native
                    .borrow_mut()
                    .action(native::CLOSE_APKS, 0, 0, String::new());
            }
            gtk4::glib::Propagation::Proceed
        });

        let keys = EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let weak = Rc::downgrade(ui);
        keys.connect_key_pressed(move |_, key, _, _| {
            let step = match key {
                gtk4::gdk::Key::Down => 1,
                gtk4::gdk::Key::Up => -1,
                _ => return gtk4::glib::Propagation::Proceed,
            };
            let Some(ui) = weak.upgrade() else {
                return gtk4::glib::Propagation::Proceed;
            };
            let mut view = ui.borrow_mut();
            let model = view.native.borrow_mut().model();
            if !should_navigate_report(
                view.filter.has_focus(),
                model.values.prompt_kind != 0,
                model.values.mode != 0,
                model.values.prompt_kind == 6,
            ) {
                return gtk4::glib::Propagation::Proceed;
            }
            let selected =
                (model.values.selected_row >= 0).then_some(model.values.selected_row as usize);
            let Some(index) = next_report_row(selected, model.rows.len(), step) else {
                return gtk4::glib::Propagation::Proceed;
            };
            view.native
                .borrow_mut()
                .action(native::SELECT_ROW, index as i32, 0, String::new());
            view.refresh();
            gtk4::glib::Propagation::Stop
        });
        ui.borrow().window.add_controller(keys);
    }

    fn schedule_refresh(ui: &Rc<RefCell<Self>>) {
        let ui = ui.clone();
        gtk4::glib::timeout_add_local(Duration::from_millis(150), move || {
            let mut view = ui.borrow_mut();
            if !view.window.is_visible() {
                return gtk4::glib::ControlFlow::Break;
            }
            view.refresh();
            gtk4::glib::ControlFlow::Continue
        });
    }

    fn refresh(&mut self) {
        let model = self.native.borrow_mut().refresh_model();
        let values = &model.values;
        self.window.set_title(Some(&text(values.title)));
        self.title.set_text(&text(values.title));
        self.discover.set_label(&text(values.discover));
        self.open_snapshot.set_label(&text(values.open_snapshot));
        self.read_again.set_label(&text(values.read_again));
        self.scan_apks.set_label(&text(values.scan_apks));
        self.settings_button.set_label(&text(values.settings));
        self.report_header.set_visible(values.has_report != 0);
        self.report_header.set_text(&text(values.report_header));
        self.welcome
            .set_text(&welcome_text(values.english != 0, values.device_count != 0));
        self.welcome.set_visible(values.has_report == 0);
        self.report_controls.set_visible(values.has_report != 0);
        self.report_area.set_visible(values.has_report != 0);
        self.status.set_text(&text(values.status));
        self.error.set_text(&text(values.error));
        self.error.set_visible(!text(values.error).is_empty());
        self.filter
            .set_placeholder_text(Some(&text(values.filter_placeholder)));
        self.progress.set_visible(values.busy != 0);
        self.progress.set_text(Some(&text(values.status)));
        if values.busy != 0 {
            self.progress.pulse();
        } else {
            self.progress.set_fraction(0.0);
        }
        self.devices.set_sensitive(values.busy == 0);
        self.discover.set_sensitive(values.busy == 0);
        self.open_snapshot.set_sensitive(values.busy == 0);
        self.read_again
            .set_sensitive(values.live_phone != 0 && values.busy == 0);
        self.scan_apks
            .set_sensitive(values.live_phone != 0 && values.busy == 0);
        self.settings_button.set_sensitive(values.busy == 0);
        self.save_report
            .set_sensitive(values.has_report != 0 && values.busy == 0);
        self.copy_report
            .set_sensitive(values.has_report != 0 && values.busy == 0);
        self.report_folder
            .set_sensitive(values.has_report != 0 && values.busy == 0);
        self.report_folder
            .set_tooltip_text(Some(&text(values.report_folder)));
        self.save_report.set_label(&text(values.save_report));
        self.copy_report.set_label(&text(values.copy_report));
        self.report_folder
            .set_label(&text(values.open_report_folder));
        self.scope
            .set_sensitive(values.has_report != 0 && values.busy == 0);
        set_text_buffer_if_changed(&self.detail.buffer(), &text(values.detail));
        self.plan_label.set_text(&text(values.plan));
        self.preview.set_label(&text(values.preview));
        self.undo.set_label(&text(values.undo));
        self.clear_plan.set_label(&text(values.clear));
        self.result.set_label(&text(values.last_result));
        self.stop.set_label(&text(values.stop));
        self.preview.set_sensitive(values.can_preview != 0);
        self.undo.set_sensitive(values.can_undo != 0);
        self.clear_plan
            .set_sensitive(values.has_report != 0 && values.busy == 0);
        self.result.set_sensitive(
            values.has_last_action_result != 0 && values.busy == 0 && values.mode == 0,
        );
        self.stop.set_sensitive(values.can_stop != 0);
        self.update_devices(&model);
        self.update_scope(values);
        self.update_detail_actions(values);
        self.update_rows(&model);
        self.update_plan_rows(values);
        self.update_apk_detail(&model);
        self.update_apk_panel(values);
        self.update_settings(values);
        self.show_prompt(values);
    }

    fn update_devices(&mut self, model: &ModelStorage) {
        let was_updating = self.updating.replace(true);
        let labels = model
            .devices
            .iter()
            .map(|device| text(device.label))
            .collect::<Vec<_>>();
        let selected = model.values.selected_device;
        if self.device_labels != labels {
            self.devices.remove_all();
            for label in &labels {
                self.devices.append_text(label);
            }
            self.device_labels = labels;
        }
        self.devices
            .set_active((selected >= 0).then_some(selected as u32));
        self.updating.set(was_updating);
    }

    fn update_scope(&mut self, values: &NativeModel) {
        let was_updating = self.updating.replace(true);
        let labels = [
            text(values.scope_essentials),
            text(values.scope_proposed),
            text(values.scope_all),
        ];
        if self.scope_labels != labels {
            self.scope.remove_all();
            for label in &labels {
                self.scope.append_text(label);
            }
            self.scope_labels = labels;
        }
        self.scope.set_active(Some(values.view as u32));
        self.updating.set(was_updating);
    }

    fn update_detail_actions(&self, values: &NativeModel) {
        let show = values.has_report != 0 && values.mode == 0;
        self.detail_actions.set_visible(show);
        self.disable.set_visible(values.can_disable != 0);
        self.remove.set_visible(values.can_remove != 0);
        self.restore.set_visible(values.can_restore != 0);
        self.keep.set_visible(values.can_keep != 0);
        self.copy_name
            .set_visible(!text(values.selected_package).is_empty());
        self.send_saved.set_visible(values.can_send_saved_apk != 0);
        for button in [&self.disable, &self.remove, &self.restore, &self.keep] {
            button.set_sensitive(values.busy == 0);
        }
        self.copy_name.set_sensitive(values.busy == 0);
        self.send_saved.set_sensitive(values.busy == 0);
        self.disable.set_label(&text(values.disable));
        self.remove.set_label(&text(values.remove));
        self.restore.set_label(&text(values.restore));
        self.keep.set_label(&text(values.keep));
        self.copy_name.set_label(&text(values.copy_package_name));
        self.send_saved.set_label(&text(values.send_saved_apk));
    }

    fn update_rows(&mut self, model: &ModelStorage) {
        let values = &model.values;
        let rows = model
            .rows
            .iter()
            .map(|row| {
                let label = text(row.label);
                let package = label.split(" · ").next().unwrap_or(&label);
                let planned = values.mode == 0
                    && self
                        .native
                        .borrow()
                        .controller_state()
                        .actions()
                        .planned(package);
                (row.group, label, row.selected, planned)
            })
            .collect::<Vec<_>>();
        let signature = format!("{}:{:?}:{}", values.mode, rows, values.selected_row);
        if self.rows_signature == signature {
            return;
        }
        self.rows_signature = signature;
        while let Some(child) = self.groups.first_child() {
            self.groups.remove(&child);
        }
        let mut grouped: BTreeMap<i32, Vec<(usize, String, i32, bool)>> = BTreeMap::new();
        for (index, row) in rows.into_iter().enumerate() {
            grouped
                .entry(row.0)
                .or_default()
                .push((index, row.1, row.2, row.3));
        }
        let apk_mode = values.mode != 0;
        for (group, rows) in grouped {
            let heading = rows
                .first()
                .map(|(_, label, _, _)| {
                    if apk_mode {
                        text(values.app_header)
                    } else {
                        label.split(" · ").nth(1).unwrap_or(label).to_owned()
                    }
                })
                .unwrap_or_default();
            let expander = Expander::new(Some(&heading));
            expander.set_expanded(true);
            let contents = GtkBox::new(Orientation::Vertical, 2);
            if !apk_mode && matches!(group, 1 | 2) {
                let bulk = GtkBox::new(Orientation::Horizontal, 4);
                let choose = Button::with_label(if values.english != 0 {
                    "Select eligible"
                } else {
                    "Cocher les éléments admissibles"
                });
                let clear = Button::with_label(if values.english != 0 {
                    "Clear group"
                } else {
                    "Vider le groupe"
                });
                let packages = rows
                    .iter()
                    .map(|(index, label, _, _)| {
                        (
                            *index as i32,
                            label.split(" · ").next().unwrap_or(label).to_owned(),
                        )
                    })
                    .collect::<Vec<_>>();
                connect_bulk_action(&choose, &self.native, packages.clone(), true);
                connect_bulk_action(&clear, &self.native, packages, false);
                bulk.append(&choose);
                bulk.append(&clear);
                contents.append(&bulk);
            }
            for (index, label, selected, planned) in rows {
                let row = GtkBox::new(Orientation::Horizontal, 5);
                let package = label.split(" · ").next().unwrap_or(&label).to_owned();
                if apk_mode {
                    let check = CheckButton::new();
                    check.set_active(selected != 0);
                    check.set_tooltip_text(Some(&label));
                    let actionable = self
                        .native
                        .borrow()
                        .controller_state()
                        .apks()
                        .folder()
                        .and_then(|folder| {
                            folder
                                .found()
                                .list
                                .iter()
                                .find(|candidate| candidate.pkg() == package)
                        })
                        .is_some_and(|candidate| candidate.change != Change::Same);
                    check.set_sensitive(values.busy == 0 && actionable);
                    connect_apk_toggle(&check, &self.native, index as i32);
                    row.append(&check);
                } else {
                    let check = CheckButton::new();
                    check.set_active(planned);
                    check.set_tooltip_text(Some(if values.english != 0 {
                        "Add or remove this app from the action plan"
                    } else {
                        "Ajouter ou retirer cette appli du plan d’action"
                    }));
                    let can_select = self
                        .native
                        .borrow()
                        .controller_state()
                        .report()
                        .and_then(|report| report.report.get(&package))
                        .is_some_and(|item| {
                            if item.state == State::Active {
                                item.can_disable().is_ok()
                            } else {
                                item.can_restore().is_ok()
                            }
                        });
                    check.set_sensitive(values.live_phone != 0 && values.busy == 0 && can_select);
                    connect_plan_toggle(&check, &self.native, package.clone());
                    row.append(&check);
                }
                let open = Button::new();
                let row_label = Label::new(Some(&label));
                row_label.set_xalign(0.0);
                open.set_hexpand(true);
                open.set_halign(gtk4::Align::Start);
                if selected != 0 {
                    open.add_css_class("suggested-action");
                }
                match group {
                    1 => row_label.add_css_class("first-group"),
                    3..=6 => row_label.add_css_class("muted-group"),
                    _ => {}
                }
                open.set_child(Some(&row_label));
                connect_row_open(&open, &self.native, index as i32);
                row.append(&open);
                contents.append(&row);
            }
            expander.set_child(Some(&contents));
            self.groups.append(&expander);
        }
    }

    fn update_apk_detail(&self, model: &ModelStorage) {
        if model.values.mode == 0 {
            return;
        }
        let package = model
            .values
            .selected_row
            .try_into()
            .ok()
            .and_then(|index: usize| model.rows.get(index))
            .and_then(|row| {
                let label = text(row.label);
                Some(label.split(" · ").next().unwrap_or(&label).to_owned())
            });
        let app = self.native.borrow();
        let found = app
            .controller_state()
            .apks()
            .folder()
            .map(|folder| folder.found());
        let mut detail = found
            .and_then(|found| {
                found
                    .list
                    .iter()
                    .find(|candidate| package.as_deref() == Some(candidate.pkg()))
            })
            .map(candidate_summary)
            .unwrap_or_else(|| text(model.values.detail));
        if let Some(found) = found {
            let missing = found.missing();
            if !missing.is_empty() {
                detail.push_str(&droiddiag::tr!(
                    "\n\nSélections enregistrées absentes :\n{}",
                    "\n\nSaved selections missing from this folder:\n{}",
                    missing.join("\n")
                ));
            }
            if !found.skipped.is_empty() {
                let skipped = found
                    .skipped
                    .iter()
                    .map(|(path, reason)| format!("{}: {reason}", path.display()))
                    .collect::<Vec<_>>()
                    .join("\n");
                detail.push_str(&droiddiag::tr!(
                    "\n\nFichiers ignorés :\n{}",
                    "\n\nSkipped files:\n{}",
                    skipped
                ));
            }
        }
        set_text_buffer_if_changed(&self.detail.buffer(), &detail);
    }

    fn update_plan_rows(&mut self, values: &NativeModel) {
        let entries = {
            let app = self.native.borrow();
            let state = app.controller_state();
            state
                .actions()
                .plan()
                .iter()
                .map(|(package, planned)| {
                    let kinds = state
                        .report()
                        .and_then(|report| {
                            report
                                .report
                                .get(package)
                                .map(|item| crate::controller::actions::kinds(&report.report, item))
                        })
                        .unwrap_or_default();
                    (package.clone(), *planned, kinds)
                })
                .collect::<Vec<_>>()
        };
        self.plan_select_all.set_label(if values.english != 0 {
            "Select all"
        } else {
            "Tout cocher"
        });
        self.plan_unselect_all.set_label(if values.english != 0 {
            "Unselect all"
        } else {
            "Tout décocher"
        });
        self.plan_remove_instead.set_label(if values.english != 0 {
            "Remove instead"
        } else {
            "Retirer plutôt"
        });
        let has_checked_disable = entries
            .iter()
            .any(|(_, planned, _)| planned.on && planned.kind == Kind::Disable);
        let signature = format!("{}:{entries:?}", values.busy);
        self.plan_controls
            .set_visible(values.has_report != 0 && !entries.is_empty() && values.mode == 0);
        self.plan_select_all
            .set_sensitive(values.busy == 0 && values.live_phone != 0);
        self.plan_unselect_all
            .set_sensitive(values.busy == 0 && values.live_phone != 0);
        self.plan_remove_instead
            .set_sensitive(values.busy == 0 && values.live_phone != 0 && has_checked_disable);
        if self.plan_signature == signature {
            return;
        }
        self.plan_signature = signature;
        while let Some(child) = self.plan_rows.first_child() {
            self.plan_rows.remove(&child);
        }
        self.plan_rows
            .set_visible(values.has_report != 0 && !entries.is_empty() && values.mode == 0);
        for (package, planned, kinds) in entries {
            let row = GtkBox::new(Orientation::Horizontal, 5);
            let enabled = CheckButton::with_label(&package);
            enabled.set_active(planned.on);
            enabled.set_sensitive(values.busy == 0 && values.live_phone != 0);
            connect_plan_toggle(&enabled, &self.native, package.clone());
            row.append(&enabled);

            let selector = ComboBoxText::new();
            for kind in &kinds {
                selector.append_text(&plan_kind_label(*kind));
            }
            selector.set_active(
                kinds
                    .iter()
                    .position(|kind| *kind == planned.kind)
                    .map(|index| index as u32),
            );
            selector.set_sensitive(values.busy == 0 && values.live_phone != 0 && planned.on);
            let native = self.native.clone();
            let package_for_kind = package.clone();
            let kinds_for_choice = kinds.clone();
            selector.connect_changed(move |selector| {
                let Some(kind) = plan_kind_for_index(selector.active(), &kinds_for_choice) else {
                    return;
                };
                native.borrow_mut().dispatch(Command::SetActionKind {
                    package: package_for_kind.clone(),
                    kind,
                });
            });
            row.append(&selector);

            let remove = Button::with_label(droiddiag::lang::fr_en(
                "Retirer du plan",
                "Remove from plan",
            ));
            remove.set_sensitive(values.busy == 0);
            connect_remove_plan_action(&remove, &self.native, package);
            row.append(&remove);
            self.plan_rows.append(&row);
        }
    }

    fn update_apk_panel(&mut self, values: &NativeModel) {
        let visible = values.mode != 0;
        self.apk_panel.set_visible(visible);
        self.action_panel
            .set_visible(values.has_report != 0 && !visible);
        let labels = [
            text(values.apk_select_all),
            text(values.apk_clear),
            text(values.apk_save),
            text(values.apk_install),
            text(values.apk_send),
            text(values.apk_close),
        ];
        let selected = self
            .native
            .borrow()
            .controller_state()
            .apks()
            .folder()
            .is_some_and(|folder| !folder.selected().is_empty());
        let signature = format!("{visible}:{}:{selected}:{labels:?}", values.busy);
        if self.apk_signature == signature {
            return;
        }
        self.apk_signature = signature;
        while let Some(child) = self.apk_panel.first_child() {
            self.apk_panel.remove(&child);
        }
        if !visible {
            return;
        }
        for (index, (label, action)) in labels
            .into_iter()
            .zip([
                native::SELECT_ALL_APKS,
                native::CLEAR_APKS,
                native::SAVE_APKS,
                native::INSTALL_APKS,
                native::SEND_APKS,
                native::CLOSE_APKS,
            ])
            .enumerate()
        {
            let button = Button::with_label(&label);
            button.set_sensitive(values.busy == 0 && (index < 3 || index == 5 || selected));
            connect_action(&self.self_weak, &button, action);
            self.apk_panel.append(&button);
        }
        if values.can_stop != 0 {
            let stop = Button::with_label(&text(values.stop));
            connect_action(&self.self_weak, &stop, native::STOP_APK_OPERATION);
            self.apk_panel.append(&stop);
        }
    }

    fn update_settings(&mut self, values: &NativeModel) {
        if let Some(settings) = self.settings.borrow().as_ref() {
            settings
                .window
                .set_title(Some(&text(values.settings_header)));
            settings.status.set_text(&text(values.settings_status));
            settings.language.set_label(&text(values.language));
            settings.update_uad.set_label(&text(values.update_uad));
            settings
                .open_data_folder
                .set_label(&text(values.open_data_folder));
            settings
                .include_undo
                .set_label(Some(&text(values.toggle_purge_all)));
            if settings.include_undo.is_active() != (values.purge_all_checked != 0) {
                settings
                    .include_undo
                    .set_active(values.purge_all_checked != 0);
            }
            settings.purge_phone.set_label(&text(values.purge_phone));
            settings.purge_all.set_label(&text(values.purge_all));
            settings
                .delete_unneeded
                .set_label(&text(values.delete_unneeded));
            settings.delete_all.set_label(&text(values.delete_all));
            settings.close.set_label(if values.english != 0 {
                "Close"
            } else {
                "Fermer"
            });
            settings.language.set_sensitive(values.busy == 0);
            settings.update_uad.set_sensitive(values.busy == 0);
            settings.open_data_folder.set_sensitive(values.busy == 0);
            settings.include_undo.set_sensitive(values.busy == 0);
            settings
                .purge_phone
                .set_sensitive(values.busy == 0 && values.live_phone != 0);
            settings.purge_all.set_sensitive(values.busy == 0);
            settings
                .delete_unneeded
                .set_sensitive(values.busy == 0 && values.live_phone != 0);
            settings.delete_all.set_sensitive(values.busy == 0);
        }
    }

    fn show_prompt(&mut self, values: &NativeModel) {
        if values.prompt_kind == 0 || values.prompt_id == 0 || values.prompt_id == self.prompt_id {
            return;
        }
        self.prompt_id = values.prompt_id;
        let kind = values.prompt_kind;
        let parent = if matches!(kind, 4 | 5) {
            self.settings
                .borrow()
                .as_ref()
                .map(|settings| settings.window.clone())
                .unwrap_or_else(|| self.window.clone().upcast())
        } else {
            self.window.clone().upcast()
        };
        let dialog = Dialog::new();
        dialog.set_title(Some(&text(values.prompt_title)));
        dialog.set_transient_for(Some(&parent));
        dialog.set_modal(true);
        dialog.set_destroy_with_parent(true);
        let content = dialog.content_area();
        let message = Label::new(Some(&text(values.prompt_text)));
        message.set_xalign(0.0);
        message.set_wrap(true);
        message.set_selectable(true);
        content.append(&message);

        let unlock = (kind == 1).then(Entry::new);
        if let Some(entry) = &unlock {
            entry.set_placeholder_text(Some(&text(values.selected_package)));
            content.append(entry);
        }
        let backup = (kind == 2 && values.prompt_first_use != 0)
            .then(|| CheckButton::with_label(&text(values.prompt_backup)));
        let wipe = (kind == 2 && values.prompt_wipe_allowed != 0)
            .then(|| CheckButton::with_label(&text(values.prompt_wipe)));
        if let Some(backup) = &backup {
            backup.set_active(values.prompt_backup_acknowledged != 0);
            content.append(backup);
        }
        if let Some(wipe) = &wipe {
            wipe.set_active(values.prompt_wipe_checked != 0);
            content.append(wipe);
        }

        if kind == 3 {
            if values.prompt_has_uncopied != 0 {
                dialog.add_button(&text(values.prompt_no_copy), gtk4::ResponseType::Other(1));
            }
            if values.prompt_has_refused != 0 {
                dialog.add_button(&text(values.prompt_copy_apks), gtk4::ResponseType::Other(2));
            }
            if values.prompt_has_saved_apks != 0 {
                dialog.add_button(
                    &text(values.prompt_saved_apks),
                    gtk4::ResponseType::Other(3),
                );
            }
            dialog.add_button(&text(values.prompt_confirm), gtk4::ResponseType::Other(0));
        } else if kind == 6 {
            if values.prompt_has_refused != 0 {
                dialog.add_button(&text(values.prompt_copy_apks), gtk4::ResponseType::Other(1));
            }
            if values.prompt_has_reread != 0 {
                dialog.add_button(
                    &text(values.prompt_read_again),
                    gtk4::ResponseType::Other(1),
                );
            }
            dialog.add_button(&text(values.prompt_confirm), gtk4::ResponseType::Other(0));
        } else {
            dialog.add_button(&text(values.prompt_cancel), gtk4::ResponseType::Cancel);
            let apply = dialog.add_button(&text(values.prompt_confirm), gtk4::ResponseType::Accept);
            if let Some(backup) = &backup {
                apply.set_sensitive(values.prompt_backup_acknowledged != 0 || backup.is_active());
                let apply = apply.clone();
                backup.connect_toggled(move |backup| {
                    apply.set_sensitive(backup.is_active());
                });
            }
        }

        let native = self.native.clone();
        let settings = self.settings.clone();
        let prompt_all = values.prompt_all != 0;
        dialog.connect_response(move |dialog, gtk_response| {
            let choice = match gtk_response {
                gtk4::ResponseType::Other(choice) => i32::from(choice),
                _ => 0,
            };
            let all = prompt_all;
            let backup_acknowledged = backup.as_ref().is_some_and(CheckButton::is_active);
            let wipe = wipe.as_ref().is_some_and(CheckButton::is_active);
            let response =
                prompt_response(kind, gtk_response, choice, all, backup_acknowledged, wipe);
            let text = unlock
                .as_ref()
                .map_or_else(String::new, |entry| entry.text().to_string());
            native.borrow_mut().handle_prompt_response(response, text);
            if matches!(kind, 4 | 5) && gtk_response != gtk4::ResponseType::Accept {
                if let Some(settings) = settings.borrow().as_ref() {
                    settings.window.present();
                }
            }
            dialog.close();
        });
        dialog.present();
    }

    fn choose_path(ui: &Weak<RefCell<Self>>, action: FileChooserAction, native_action: i32) {
        let Some(ui) = ui.upgrade() else { return };
        let view = ui.borrow();
        let model = view.native.borrow_mut().model();
        let title = if native_action == native::OPEN_SNAPSHOT {
            text(model.values.open_snapshot)
        } else {
            text(model.values.scan_apks)
        };
        let cancel = text(model.values.prompt_cancel);
        let dialog = FileChooserNative::new(
            Some(&title),
            Some(&view.window),
            action,
            Some(&title),
            Some(&cancel),
        );
        let native = view.native.clone();
        dialog.connect_response(move |dialog, response| {
            if response == gtk4::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    native
                        .borrow_mut()
                        .action(native_action, 0, 0, path.display().to_string());
                }
            }
        });
        dialog.show();
    }

    fn open_settings(ui: &Rc<RefCell<Self>>) {
        let view = ui.borrow();
        if let Some(settings) = view.settings.borrow().as_ref() {
            settings.window.present();
            return;
        }
        let model = view.native.borrow_mut().model();
        let values = &model.values;
        let application = view
            .window
            .application()
            .expect("main GTK window has an application");
        let window = Window::builder()
            .application(&application)
            .transient_for(&view.window)
            .modal(true)
            .title(&text(values.settings_header))
            .default_width(620)
            .build();
        let content = GtkBox::new(Orientation::Vertical, 8);
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);
        let status = Label::new(Some(&text(values.settings_status)));
        status.set_xalign(0.0);
        status.set_wrap(true);
        content.append(&status);
        let controls = GtkBox::new(Orientation::Horizontal, 6);
        let mut setting_buttons = Vec::new();
        for (label, action) in [
            (text(values.language), native::TOGGLE_LANGUAGE),
            (text(values.update_uad), native::UPDATE_UAD),
            (text(values.open_data_folder), native::OPEN_DATA_FOLDER),
        ] {
            let button = Button::with_label(&label);
            controls.append(&button);
            connect_settings_action(&button, &view.native, action);
            setting_buttons.push(button);
        }
        content.append(&controls);
        let include_undo = CheckButton::with_label(&text(values.toggle_purge_all));
        include_undo.set_active(values.purge_all_checked != 0);
        let native = view.native.clone();
        include_undo.connect_toggled(move |check| {
            native.borrow_mut().action(
                native::TOGGLE_PURGE_ALL,
                0,
                if check.is_active() { 0 } else { 1 },
                String::new(),
            );
        });
        content.append(&include_undo);
        let cleanups = GtkBox::new(Orientation::Vertical, 4);
        let mut cleanup_buttons = Vec::new();
        for (label, action) in [
            (text(values.purge_phone), native::PURGE_PHONE),
            (text(values.purge_all), native::PURGE_ALL),
            (text(values.delete_unneeded), native::DELETE_UNNEEDED),
            (text(values.delete_all), native::DELETE_ALL),
        ] {
            let button = Button::with_label(&label);
            let phone_specific = matches!(action, native::PURGE_PHONE | native::DELETE_UNNEEDED);
            button.set_sensitive(values.busy == 0 && (!phone_specific || values.live_phone != 0));
            connect_settings_action(&button, &view.native, action);
            cleanups.append(&button);
            cleanup_buttons.push(button);
        }
        content.append(&cleanups);
        let close = Button::with_label(if values.english != 0 {
            "Close"
        } else {
            "Fermer"
        });
        let close_window = window.clone();
        close.connect_clicked(move |_| close_window.close());
        content.append(&close);
        window.set_child(Some(&content));
        let settings_widgets = SettingsWidgets {
            window: window.clone(),
            status,
            language: setting_buttons[0].clone(),
            update_uad: setting_buttons[1].clone(),
            open_data_folder: setting_buttons[2].clone(),
            include_undo,
            purge_phone: cleanup_buttons[0].clone(),
            purge_all: cleanup_buttons[1].clone(),
            delete_unneeded: cleanup_buttons[2].clone(),
            delete_all: cleanup_buttons[3].clone(),
            close,
        };
        let weak = Rc::downgrade(ui);
        window.connect_close_request(move |_| {
            if let Some(ui) = weak.upgrade() {
                let view = ui.borrow();
                *view.settings.borrow_mut() = None;
            }
            gtk4::glib::Propagation::Proceed
        });
        *view.settings.borrow_mut() = Some(settings_widgets);
        window.present();
    }
}

fn plan_kind_for_index(index: Option<u32>, kinds: &[Kind]) -> Option<Kind> {
    index.and_then(|index| kinds.get(index as usize).copied())
}

fn next_report_row(selected: Option<usize>, row_count: usize, step: i32) -> Option<usize> {
    if row_count == 0 {
        return None;
    }
    let Some(selected) = selected else {
        return Some(0);
    };
    let selected = selected.min(row_count - 1);
    Some(if step < 0 {
        selected.saturating_sub(step.unsigned_abs() as usize)
    } else {
        selected.saturating_add(step as usize).min(row_count - 1)
    })
}

fn should_navigate_report(
    filter_focused: bool,
    prompt_open: bool,
    apk_selection_open: bool,
    apk_result_open: bool,
) -> bool {
    !(filter_focused || prompt_open || apk_selection_open || apk_result_open)
}

fn plan_bulk_command(checked: bool) -> Command {
    Command::SetAllActions(checked)
}

fn plan_kind_label(kind: Kind) -> String {
    droiddiag::lang::fr_en(
        match kind {
            Kind::Disable => "Désactiver",
            Kind::Uninstall => "Retirer",
            Kind::Restore => "Restaurer",
            Kind::Install => "Installer",
        },
        match kind {
            Kind::Disable => "Disable",
            Kind::Uninstall => "Remove",
            Kind::Restore => "Restore",
            Kind::Install => "Install",
        },
    )
    .into()
}

fn connect_remove_plan_action(button: &Button, native: &Rc<RefCell<NativeApp>>, package: String) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        native
            .borrow_mut()
            .dispatch(Command::RemoveAction(package.clone()));
    });
}

fn connect_plan_bulk_action(button: &Button, native: &Rc<RefCell<NativeApp>>, checked: bool) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        native.borrow_mut().dispatch(plan_bulk_command(checked));
    });
}

fn connect_remove_instead(button: &Button, native: &Rc<RefCell<NativeApp>>) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        native.borrow_mut().dispatch(Command::RemoveInstead);
    });
}

fn connect_action(ui: &Weak<RefCell<GtkUi>>, button: &Button, action: i32) {
    let weak = ui.clone();
    button.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            let mut view = ui.borrow_mut();
            view.native.borrow_mut().action(action, 0, 0, String::new());
            view.refresh();
        }
    });
}

fn connect_settings_action(button: &Button, native: &Rc<RefCell<NativeApp>>, action: i32) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        native.borrow_mut().action(action, 0, 0, String::new());
    });
}

fn connect_row_open(button: &Button, native: &Rc<RefCell<NativeApp>>, index: i32) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        native
            .borrow_mut()
            .action(native::SELECT_ROW, index, 0, String::new());
    });
}

fn connect_apk_toggle(check: &CheckButton, native: &Rc<RefCell<NativeApp>>, index: i32) {
    let native = native.clone();
    check.connect_toggled(move |_| {
        native
            .borrow_mut()
            .action(native::TOGGLE_APK, index, 0, String::new());
    });
}

fn connect_plan_toggle(check: &CheckButton, native: &Rc<RefCell<NativeApp>>, package: String) {
    let native = native.clone();
    check.connect_toggled(move |check| {
        let kind = {
            let app = native.borrow();
            let state = app.controller_state();
            let Some(item) = state
                .report()
                .and_then(|report| report.report.get(&package))
            else {
                return;
            };
            state
                .actions()
                .plan()
                .get(&package)
                .map(|action| action.kind)
                .unwrap_or(if item.state == State::Active {
                    Kind::Disable
                } else {
                    Kind::Restore
                })
        };
        native.borrow_mut().dispatch(Command::SetAction {
            package: package.clone(),
            kind,
            selected: check.is_active(),
        });
    });
}

fn connect_bulk_action(
    button: &Button,
    native: &Rc<RefCell<NativeApp>>,
    packages: Vec<(i32, String)>,
    select: bool,
) {
    let native = native.clone();
    button.connect_clicked(move |_| {
        for (_, package) in &packages {
            let kind = {
                let app = native.borrow();
                let state = app.controller_state();
                let Some(item) = state.report().and_then(|report| report.report.get(package))
                else {
                    continue;
                };
                if select
                    && (item.state != State::Active
                        || item.risk().danger()
                        || item.can_disable().is_err())
                {
                    continue;
                }
                state
                    .actions()
                    .plan()
                    .get(package)
                    .map(|action| action.kind)
                    .unwrap_or(Kind::Disable)
            };
            if native
                .borrow()
                .controller_state()
                .report()
                .is_some_and(|report| report.report.get(package).is_some())
            {
                native.borrow_mut().dispatch(Command::SetAction {
                    package: package.clone(),
                    kind,
                    selected: select,
                });
            }
        }
    });
}

fn install_group_colors() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(".first-group { color: #c56a00; } .muted-group { color: #777777; }");
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn text(value: *const c_char) -> String {
    if value.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(value).to_string_lossy().into_owned() }
    }
}

fn set_text_buffer_if_changed(buffer: &gtk4::TextBuffer, text: &str) -> bool {
    let start = buffer.start_iter();
    let end = buffer.end_iter();
    if buffer.text(&start, &end, false).as_str() == text {
        false
    } else {
        buffer.set_text(text);
        true
    }
}

fn welcome_text(english: bool, connected_devices: bool) -> &'static str {
    match (english, connected_devices) {
        (false, false) => {
            "Aucun téléphone trouvé\n\nSur le téléphone :\n  1. Paramètres > À propos du téléphone : appuyer 7 fois sur le numéro de version (sur Xiaomi, la version MIUI ou HyperOS).\n  2. Options pour les développeurs : activer « Débogage USB ».\n  3. Brancher le câble, déverrouiller l'écran et accepter la demande.\n\nToujours rien : essayer un autre câble, puis le mode « Transfert de fichiers »."
        }
        (true, false) => {
            "No phone found\n\nOn the phone:\n  1. Settings > About phone: tap the build number 7 times (on Xiaomi, the MIUI or HyperOS version).\n  2. Developer options: turn on “USB debugging”.\n  3. Plug in the cable, unlock the screen and accept the request.\n\nStill nothing: try another cable, then the “File transfer” mode."
        }
        (false, true) => {
            "Téléphones branchés\nChoisis un téléphone prêt dans la liste, ou ouvre un relevé enregistré."
        }
        (true, true) => {
            "Connected phones\nChoose a ready phone from the device menu, or open a saved report."
        }
    }
}

fn candidate_summary(candidate: &Candidate) -> String {
    let files = candidate
        .app
        .parts
        .iter()
        .map(|part| {
            format!(
                "{} ({} bytes)",
                part.file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_else(|| part.file.to_str().unwrap_or("?")),
                part.bytes
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let fingerprint = candidate
        .app
        .base()
        .fingerprint()
        .unwrap_or_else(|| droiddiag::lang::fr_en("indisponible", "unavailable").into());
    let notes = candidate.notes.join("\n");
    format!(
        "{}\n\n{}\n{}\n{}\n{}\n{}{}",
        candidate.pkg(),
        droiddiag::tr!("Changement : {}", "Change: {}", candidate.change.label()),
        droiddiag::tr!("Version : {}", "Version: {}", candidate.versions()),
        droiddiag::tr!("Fichiers APK :\n{}", "APK files:\n{}", files),
        droiddiag::tr!("Morceaux : {}", "APK parts: {}", candidate.app.parts.len()),
        droiddiag::tr!(
            "Empreinte du certificat SHA-256 : {}",
            "SHA-256 certificate fingerprint: {}",
            fingerprint
        ),
        if notes.is_empty() {
            String::new()
        } else {
            droiddiag::tr!("\n\nÀ savoir :\n{}", "\n\nNotes:\n{}", notes)
        }
    )
}

fn prompt_response(
    kind: i32,
    response: gtk4::ResponseType,
    choice: i32,
    all: bool,
    backup_acknowledged: bool,
    wipe: bool,
) -> PromptResponse {
    PromptResponse {
        ready: 1,
        accepted: i32::from(response == gtk4::ResponseType::Accept),
        choice,
        kind,
        all: i32::from(all),
        backup_acknowledged: i32::from(backup_acknowledged),
        wipe: i32::from(wipe),
        text: ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_response_preserves_preview_acknowledgement_and_wipe() {
        let response = prompt_response(2, gtk4::ResponseType::Accept, 0, false, true, true);

        assert_eq!(response.ready, 1);
        assert_eq!(response.accepted, 1);
        assert_eq!(response.kind, 2);
        assert_eq!(response.backup_acknowledged, 1);
        assert_eq!(response.wipe, 1);
    }

    #[test]
    fn cleanup_prompt_cancel_is_a_cancelled_controller_response() {
        let response = prompt_response(4, gtk4::ResponseType::Cancel, 0, true, false, false);

        assert_eq!(response.ready, 1);
        assert_eq!(response.accepted, 0);
        assert_eq!(response.kind, 4);
        assert_eq!(response.all, 1);
    }

    #[test]
    fn gtk_window_keeps_ui_alive_until_close_and_polls_controller() {
        gtk4::init().expect("GTK must initialize with a display");
        let application = Application::builder()
            .application_id("org.droiddiag.gui.test")
            .build();
        let _hold = application.hold();
        let data_dir =
            std::env::temp_dir().join(format!("droiddiag-gtk-window-{}", std::process::id()));
        let adb = droiddiag::adb::Adb::find(Some(
            std::env::temp_dir().join(format!("droiddiag-gtk-missing-adb-{}", std::process::id())),
        ));
        let controller = crate::controller::Controller::new(
            adb,
            droiddiag::store::Store::new(Some(data_dir.clone())),
            droiddiag::rules::Rules::builtin(),
            false,
        );
        let controller = Rc::new(RefCell::new(Some(controller)));
        let controller_for_activate = controller.clone();
        let data_dir_for_activate = data_dir.clone();
        let ui = Rc::new(RefCell::new(None));
        let ui_for_activate = ui.clone();
        let ui_survived_activation = Rc::new(Cell::new(false));
        let ui_survived_for_check = ui_survived_activation.clone();
        let controller_polled = Rc::new(Cell::new(false));
        let controller_polled_for_check = controller_polled.clone();
        let control_worked = Rc::new(Cell::new(false));
        let control_worked_for_check = control_worked.clone();
        let ui_released = Rc::new(Cell::new(false));
        let ui_released_for_check = ui_released.clone();
        application.connect_activate(move |application| {
            let controller = controller_for_activate
                .borrow_mut()
                .take()
                .expect("test application activates once");
            let mut native = NativeApp::from_controller(controller, data_dir_for_activate.clone());
            native.action(native::DISCOVER, 0, 0, String::new());
            let ui = Rc::new(RefCell::new(GtkUi::with_native(application, native)));
            GtkUi::connect(&ui);
            ui.borrow_mut().refresh();
            let view = ui.borrow();
            assert!(view.window.child().is_some());
            assert!(view.title.text().contains("droiddiag"));
            assert!(view.window.is_visible());
            let buffer = view.detail.buffer();
            buffer.set_text("selectable advice");
            let start = buffer.start_iter();
            let end = buffer.end_iter();
            buffer.select_range(&start, &end);
            assert!(!set_text_buffer_if_changed(&buffer, "selectable advice"));
            assert!(buffer.selection_bounds().is_some());
            drop(view);
            ui_for_activate.replace(Some(Rc::downgrade(&ui)));
            GtkUi::schedule_refresh(&ui);
        });

        let application_for_check = application.clone();
        let ui_for_check = ui.clone();
        gtk4::glib::timeout_add_local(Duration::from_millis(25), move || {
            let Some(ui) = ui_for_check.borrow().as_ref().and_then(Weak::upgrade) else {
                if ui_for_check.borrow().is_some() {
                    application_for_check.quit();
                    return gtk4::glib::ControlFlow::Break;
                }
                return gtk4::glib::ControlFlow::Continue;
            };
            ui_survived_for_check.set(true);
            let model = ui.borrow().native.borrow_mut().model();
            if text(model.values.error).is_empty() {
                return gtk4::glib::ControlFlow::Continue;
            }
            controller_polled_for_check.set(true);
            drop(model);
            let (scope, window) = {
                let view = ui.borrow();
                (view.scope.clone(), view.window.clone())
            };
            scope.set_active(Some(1));
            let model = ui.borrow().native.borrow_mut().model();
            control_worked_for_check.set(model.values.view == 1);
            drop(model);
            window.close();
            drop(ui);

            let weak = ui_for_check
                .borrow()
                .as_ref()
                .expect("activation stores the UI weak reference")
                .clone();
            let application = application_for_check.clone();
            let ui_released = ui_released_for_check.clone();
            gtk4::glib::timeout_add_local(Duration::from_millis(350), move || {
                ui_released.set(weak.upgrade().is_none());
                application.quit();
                gtk4::glib::ControlFlow::Break
            });
            gtk4::glib::ControlFlow::Break
        });

        let application_for_timeout = application.clone();
        gtk4::glib::timeout_add_local(Duration::from_secs(5), move || {
            application_for_timeout.quit();
            gtk4::glib::ControlFlow::Break
        });
        application.run_with_args(&["droiddiag-gui-test"]);
        assert!(
            ui_survived_activation.get(),
            "the UI must survive activation"
        );
        assert!(
            controller_polled.get(),
            "the refresh timer must poll the discovery job"
        );
        assert!(
            control_worked.get(),
            "user controls must still dispatch after activation"
        );
        assert!(ui_released.get(), "closing the window must release the UI");
    }

    #[test]
    fn candidate_details_include_change_versions_files_certificate_and_notes() {
        let base = droiddiag::pack::Apk {
            file: "sample.apk".into(),
            bytes: 4096,
            pkg: "org.example.app".into(),
            version: "1.2".into(),
            certs: vec![vec![1, 2, 3]],
            ..Default::default()
        };
        let fingerprint = base.fingerprint().unwrap();
        let candidate = droiddiag::install::Candidate {
            app: droiddiag::pack::App {
                parts: vec![
                    base,
                    droiddiag::pack::Apk {
                        file: "config.en.apk".into(),
                        split: "config.en".into(),
                        ..Default::default()
                    },
                ],
            },
            change: droiddiag::install::Change::Update,
            now: "1.1".into(),
            notes: vec!["backup before update".into()],
        };
        let version = candidate.versions();

        let detail = candidate_summary(&candidate);

        for expected in [
            candidate.pkg().to_string(),
            candidate.change.label().to_string(),
            version,
            "sample.apk".into(),
            "config.en.apk".into(),
            "4096".into(),
            fingerprint,
            "backup before update".into(),
        ] {
            assert!(
                detail.contains(&expected),
                "missing {expected:?} in {detail:?}"
            );
        }
    }

    #[test]
    fn plan_kind_selection_maps_only_an_available_combo_choice() {
        let choices = [Kind::Restore, Kind::Uninstall];

        assert_eq!(plan_kind_for_index(Some(0), &choices), Some(Kind::Restore));
        assert_eq!(
            plan_kind_for_index(Some(1), &choices),
            Some(Kind::Uninstall)
        );
        assert_eq!(plan_kind_for_index(Some(2), &choices), None);
        assert_eq!(plan_kind_for_index(None, &choices), None);
    }

    #[test]
    fn bulk_plan_buttons_dispatch_typed_controller_commands() {
        assert!(matches!(
            plan_bulk_command(true),
            Command::SetAllActions(true)
        ));
        assert!(matches!(
            plan_bulk_command(false),
            Command::SetAllActions(false)
        ));
    }

    #[test]
    fn arrow_navigation_starts_at_first_row_and_clamps_at_each_end() {
        assert_eq!(next_report_row(None, 3, 1), Some(0));
        assert_eq!(next_report_row(Some(0), 3, -1), Some(0));
        assert_eq!(next_report_row(Some(1), 3, 1), Some(2));
        assert_eq!(next_report_row(Some(2), 3, 1), Some(2));
        assert_eq!(next_report_row(None, 0, 1), None);
    }

    #[test]
    fn arrow_navigation_is_suppressed_while_typing_or_during_modal_workflows() {
        assert!(!should_navigate_report(true, false, false, false));
        assert!(!should_navigate_report(false, true, false, false));
        assert!(!should_navigate_report(false, false, true, false));
        assert!(!should_navigate_report(false, false, false, true));
        assert!(should_navigate_report(false, false, false, false));
    }

    #[test]
    fn no_phone_welcome_guidance_covers_setup_and_connection_troubleshooting() {
        let french = welcome_text(false, false);
        assert!(french.contains("Options pour les développeurs"));
        assert!(french.contains("Débogage USB"));
        assert!(french.contains("accepter la demande"));
        assert!(french.contains("autre câble"));
        assert!(french.contains("Transfert de fichiers"));

        let english = welcome_text(true, false);
        assert!(english.contains("Developer options"));
        assert!(english.contains("USB debugging"));
        assert!(english.contains("accept the request"));
        assert!(english.contains("another cable"));
        assert!(english.contains("File transfer"));
    }

    #[test]
    fn connected_device_welcome_guides_phone_selection_in_both_languages() {
        assert!(welcome_text(false, true).contains("Choisis un téléphone prêt"));
        assert!(welcome_text(true, true).contains("Choose a ready phone"));
    }
}
