#import <AppKit/AppKit.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *label;
    int32_t group;
    int32_t selected;
} DdNativeRow;

typedef struct {
    const char *label;
} DdNativeDevice;

typedef struct {
    const char *title;
    const char *status;
    const char *error;
    const char *report_header;
    const char *report_text;
    const char *report_folder;
    const char *detail;
    const char *selected_package;
    const char *plan;
    const char *last_result;
    const char *discover;
    const char *open_snapshot;
    const char *read_again;
    const char *scan_apks;
    const char *filter_placeholder;
    const char *app_header;
    const char *scope_essentials;
    const char *scope_proposed;
    const char *scope_all;
    const char *save_report;
    const char *copy_report;
    const char *open_report_folder;
    const char *open_data_folder;
    const char *send_saved_apk;
    const char *copy_package_name;
    const char *disable;
    const char *remove;
    const char *restore;
    const char *keep;
    const char *preview;
    const char *undo;
    const char *clear;
    const char *stop;
    const char *settings;
    const char *language;
    const char *update_uad;
    const char *purge_phone;
    const char *purge_all;
    const char *delete_unneeded;
    const char *delete_all;
    const char *toggle_purge_all;
    const char *apk_toggle;
    const char *apk_select_all;
    const char *apk_clear;
    const char *apk_save;
    const char *apk_install;
    const char *apk_send;
    const char *apk_close;
    const char *prompt_title;
    const char *prompt_text;
    const char *prompt_confirm;
    const char *prompt_cancel;
    const char *prompt_backup;
    const char *prompt_wipe;
    const char *prompt_no_copy;
    const char *prompt_copy_apks;
    const char *prompt_saved_apks;
    const char *prompt_read_again;
    const char *settings_header;
    const char *settings_status;
    const DdNativeDevice *devices;
    size_t device_count;
    int32_t selected_device;
    const DdNativeRow *rows;
    size_t row_count;
    int32_t selected_row;
    int32_t view;
    int32_t mode;
    int32_t has_report;
    int32_t has_last_action_result;
    int32_t can_send_saved_apk;
    int32_t live_phone;
    int32_t busy;
    int32_t can_disable;
    int32_t can_remove;
    int32_t can_restore;
    int32_t can_keep;
    int32_t keep_checked;
    int32_t can_preview;
    int32_t can_undo;
    int32_t can_stop;
    int32_t prompt_kind;
    int32_t prompt_all;
    int32_t prompt_first_use;
    int32_t prompt_wipe_allowed;
    int32_t prompt_backup_acknowledged;
    int32_t prompt_wipe_checked;
    int32_t prompt_has_uncopied;
    int32_t prompt_has_refused;
    int32_t prompt_has_saved_apks;
    int32_t prompt_has_reread;
    uint64_t prompt_id;
    int32_t english;
    int32_t purge_all_checked;
    size_t phone_journal_count;
    size_t all_journal_count;
    size_t apk_copy_count;
    size_t unneeded_copy_count;
} DdNativeModel;

typedef struct {
    int32_t ready;
    int32_t accepted;
    int32_t choice;
    int32_t kind;
    int32_t all;
    int32_t backup_acknowledged;
    int32_t wipe;
    char *text;
} DdPromptResponse;

typedef void (*DdTick)(void *);
typedef void (*DdAction)(void *, int32_t, int32_t, int32_t, const char *);

enum {
    DdDiscover = 1,
    DdOpenSnapshot = 2,
    DdReadAgain = 3,
    DdOpenDevice = 4,
    DdSelectRow = 5,
    DdFilterRows = 6,
    DdPrepareDisable = 7,
    DdPrepareRemove = 8,
    DdPrepareRestore = 9,
    DdToggleKeep = 10,
    DdPreparePreview = 11,
    DdClearPlan = 12,
    DdPrepareUndo = 13,
    DdStopAction = 14,
    DdScanApks = 15,
    DdToggleApk = 16,
    DdSelectAllApks = 17,
    DdClearApks = 18,
    DdSaveApks = 19,
    DdInstallApks = 20,
    DdSendApks = 21,
    DdCloseApks = 22,
    DdToggleLanguage = 23,
    DdUpdateUad = 24,
    DdPurgePhone = 25,
    DdPurgeAll = 26,
    DdDeleteUnneeded = 27,
    DdDeleteAll = 28,
    DdTogglePurgeAll = 29,
    DdStopApkOperation = 30,
    DdSetReportView = 31,
    DdSaveReport = 32,
    DdCopyReport = 33,
    DdOpenReportFolder = 34,
    DdShowLastActionResult = 35,
    DdSendSavedApk = 36,
    DdCopyPackageName = 37,
    DdOpenDataFolder = 38
};

int32_t droiddiag_appkit_cleanup_enabled(int32_t action, int32_t busy, int32_t live_phone) {
    if (busy) return 0;
    switch (action) {
        case DdPurgePhone:
        case DdDeleteUnneeded: return live_phone != 0;
        case DdPurgeAll:
        case DdDeleteAll: return 1;
        default: return 0;
    }
}

@interface DdAppDelegate : NSObject <NSApplicationDelegate, NSTableViewDataSource, NSTableViewDelegate, NSSearchFieldDelegate>
@property (nonatomic, strong) NSWindow *window;
@property (nonatomic, strong) NSWindow *settingsWindow;
@property (nonatomic, strong) NSTableView *table;
@property (nonatomic, strong) NSPopUpButton *devices;
@property (nonatomic, strong) NSSearchField *filter;
@property (nonatomic, strong) NSSegmentedControl *scope;
@property (nonatomic, strong) NSTextField *header;
@property (nonatomic, strong) NSTextField *status;
@property (nonatomic, strong) NSTextField *error;
@property (nonatomic, strong) NSTextView *detail;
@property (nonatomic, strong) NSTextView *plan;
@property (nonatomic, strong) NSTextField *settingsStatus;
@property (nonatomic, strong) NSTextField *appHeader;
@property (nonatomic, copy) NSString *reportText;
@property (nonatomic, copy) NSString *reportFolder;
@property (nonatomic, copy) NSString *selectedPackage;
@property (nonatomic, strong) NSMenuItem *quitItem;
@property (nonatomic, strong) NSMenuItem *fileItem;
@property (nonatomic, strong) NSMenuItem *closeItem;
@property (nonatomic, strong) NSMutableArray<NSDictionary *> *rows;
@property (nonatomic, strong) NSMutableArray<NSButton *> *buttons;
@property (nonatomic, strong) NSArray<NSString *> *labels;
@property (nonatomic, strong) NSButton *backupCheckbox;
@property (nonatomic, strong) NSButton *wipeCheckbox;
@property (nonatomic, strong) NSTextField *unlockField;
@property (nonatomic, assign) void *context;
@property (nonatomic, assign) DdTick tick;
@property (nonatomic, assign) DdAction action;
@property (nonatomic, assign) BOOL updating;
@property (nonatomic, assign) BOOL promptVisible;
@property (nonatomic, assign) BOOL purgeAllChecked;
@property (nonatomic, assign) uint64_t shownPrompt;
@property (nonatomic, assign) DdPromptResponse pendingResponse;
@end

static NSString *DdText(const char *text) {
    return text ? [NSString stringWithUTF8String:text] : @"";
}

static NSTextField *DdLabel(NSRect frame, BOOL bold) {
    NSTextField *field = [[NSTextField alloc] initWithFrame:frame];
    field.editable = NO;
    field.selectable = YES;
    field.bezeled = NO;
    field.drawsBackground = NO;
    if (bold) {
        field.font = [NSFont boldSystemFontOfSize:[NSFont systemFontSize]];
    }
    return field;
}

static NSScrollView *DdScroll(NSView *view, NSRect frame) {
    NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:frame];
    scroll.hasVerticalScroller = YES;
    scroll.autohidesScrollers = YES;
    scroll.documentView = view;
    return scroll;
}

int32_t droiddiag_appkit_prompt_uses_settings_window(int32_t kind) {
    return kind == 4 || kind == 5;
}

@implementation DdAppDelegate

- (void)sendAction:(int32_t)action first:(int32_t)first second:(int32_t)second value:(NSString *)value {
    if (self.action) {
        self.action(self.context, action, first, second, value.UTF8String);
    }
}

- (NSButton *)button:(NSString *)title frame:(NSRect)frame tag:(NSInteger)tag {
    NSButton *button = [[NSButton alloc] initWithFrame:frame];
    button.title = title;
    button.bezelStyle = NSBezelStyleRounded;
    button.target = self;
    button.action = @selector(buttonAction:);
    button.tag = tag;
    [self.window.contentView addSubview:button];
    [self.buttons addObject:button];
    return button;
}

- (NSButton *)settingsButton:(NSString *)title frame:(NSRect)frame tag:(NSInteger)tag {
    NSButton *button = [[NSButton alloc] initWithFrame:frame];
    button.title = title;
    button.bezelStyle = NSBezelStyleRounded;
    button.target = self;
    button.action = @selector(buttonAction:);
    button.tag = tag;
    [self.settingsWindow.contentView addSubview:button];
    [self.buttons addObject:button];
    return button;
}

- (void)buildWindow {
    self.rows = [NSMutableArray array];
    self.buttons = [NSMutableArray array];
    self.window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 1150, 760)
                                               styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable
                                                 backing:NSBackingStoreBuffered
                                                   defer:NO];
    self.window.minSize = NSMakeSize(900, 600);
    self.window.title = @"droiddiag";
    [self.window center];
    NSPoint pointer = NSEvent.mouseLocation;
    NSScreen *screen = NSScreen.mainScreen;
    for (NSScreen *candidate in NSScreen.screens) {
        if (NSMouseInRect(pointer, candidate.frame, NO)) {
            screen = candidate;
            break;
        }
    }
    NSRect frame = self.window.frame;
    frame.origin.x = NSMidX(screen.frame) - NSWidth(frame) / 2;
    frame.origin.y = NSMidY(screen.frame) - NSHeight(frame) / 2;
    [self.window setFrame:frame display:NO];
    NSView *content = self.window.contentView;

    self.header = DdLabel(NSMakeRect(16, 710, 1118, 28), YES);
    self.header.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    [content addSubview:self.header];
    self.status = DdLabel(NSMakeRect(16, 682, 1118, 22), NO);
    self.status.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    [content addSubview:self.status];
    self.error = DdLabel(NSMakeRect(16, 658, 1118, 20), NO);
    self.error.textColor = NSColor.systemRedColor;
    self.error.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    [content addSubview:self.error];

    self.devices = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(16, 620, 280, 28) pullsDown:NO];
    self.devices.target = self;
    self.devices.action = @selector(deviceChanged:);
    self.devices.autoresizingMask = NSViewMaxYMargin;
    [content addSubview:self.devices];
    [self button:@"Look again" frame:NSMakeRect(304, 620, 110, 28) tag:DdDiscover];
    [self button:@"Open report…" frame:NSMakeRect(420, 620, 155, 28) tag:DdOpenSnapshot];
    [self button:@"Read again" frame:NSMakeRect(581, 620, 110, 28) tag:DdReadAgain];
    [self button:@"Choose folder…" frame:NSMakeRect(697, 620, 145, 28) tag:DdScanApks];
    self.scope = [NSSegmentedControl segmentedControlWithLabels:@[@"Essentials", @"Proposals", @"Everything"] trackingMode:NSSegmentSwitchTrackingSelectOne target:self action:@selector(scopeChanged:)];
    self.scope.frame = NSMakeRect(850, 620, 140, 28);
    [content addSubview:self.scope];
    [self button:@"Settings…" frame:NSMakeRect(1000, 620, 134, 28) tag:0];

    self.filter = [[NSSearchField alloc] initWithFrame:NSMakeRect(16, 584, 398, 26)];
    self.filter.delegate = self;
    self.filter.autoresizingMask = NSViewMaxYMargin;
    [content addSubview:self.filter];
    [self button:@"Save" frame:NSMakeRect(430, 584, 92, 26) tag:DdSaveReport];
    [self button:@"Copy" frame:NSMakeRect(528, 584, 92, 26) tag:DdCopyReport];
    [self button:@"Folder" frame:NSMakeRect(626, 584, 92, 26) tag:DdOpenReportFolder];
    [self button:@"Send saved APK…" frame:NSMakeRect(726, 584, 150, 26) tag:DdSendSavedApk];
    [self button:@"Copy name" frame:NSMakeRect(884, 584, 100, 26) tag:DdCopyPackageName];
    self.appHeader = DdLabel(NSMakeRect(16, 558, 398, 20), YES);
    self.appHeader.autoresizingMask = NSViewMaxYMargin;
    [content addSubview:self.appHeader];

    self.table = [[NSTableView alloc] initWithFrame:NSMakeRect(0, 0, 398, 420)];
    NSTableColumn *column = [[NSTableColumn alloc] initWithIdentifier:@"package"];
    column.width = 380;
    column.headerCell.stringValue = @"Applications";
    [self.table addTableColumn:column];
    self.table.dataSource = self;
    self.table.delegate = self;
    self.table.usesAlternatingRowBackgroundColors = YES;
    self.table.rowHeight = 23;
    NSScrollView *tableScroll = DdScroll(self.table, NSMakeRect(16, 144, 398, 408));
    tableScroll.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [content addSubview:tableScroll];

    NSTextView *detailText = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 690, 420)];
    detailText.editable = NO;
    detailText.selectable = YES;
    detailText.textContainerInset = NSMakeSize(10, 8);
    self.detail = detailText;
    NSScrollView *detailScroll = DdScroll(detailText, NSMakeRect(430, 144, 704, 408));
    detailScroll.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [content addSubview:detailScroll];

    [self button:@"Disable…" frame:NSMakeRect(16, 104, 120, 30) tag:DdPrepareDisable];
    [self button:@"Remove…" frame:NSMakeRect(142, 104, 122, 30) tag:DdPrepareRemove];
    [self button:@"Restore…" frame:NSMakeRect(270, 104, 122, 30) tag:DdPrepareRestore];
    [self button:@"Keep" frame:NSMakeRect(16, 68, 120, 30) tag:DdToggleKeep];
    [self button:@"Review…" frame:NSMakeRect(142, 68, 150, 30) tag:DdPreparePreview];
    [self button:@"Undo…" frame:NSMakeRect(298, 68, 94, 30) tag:DdPrepareUndo];
    [self button:@"Clear plan" frame:NSMakeRect(16, 32, 120, 30) tag:DdClearPlan];
    [self button:@"Stop" frame:NSMakeRect(142, 32, 180, 30) tag:DdStopAction];
    [self button:@"Result…" frame:NSMakeRect(326, 32, 118, 30) tag:DdShowLastActionResult];
    [self button:@"Toggle selection" frame:NSMakeRect(16, 104, 150, 30) tag:DdToggleApk];
    [self button:@"Select all" frame:NSMakeRect(172, 104, 100, 30) tag:DdSelectAllApks];
    [self button:@"Clear" frame:NSMakeRect(278, 104, 120, 30) tag:DdClearApks];
    [self button:@"Save" frame:NSMakeRect(16, 68, 120, 30) tag:DdSaveApks];
    [self button:@"Install" frame:NSMakeRect(142, 68, 122, 30) tag:DdInstallApks];
    [self button:@"Send" frame:NSMakeRect(270, 68, 128, 30) tag:DdSendApks];
    [self button:@"Close" frame:NSMakeRect(16, 32, 150, 30) tag:DdCloseApks];

    NSTextView *planText = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 690, 92)];
    planText.editable = NO;
    planText.selectable = YES;
    planText.textContainerInset = NSMakeSize(10, 8);
    self.plan = planText;
    NSScrollView *planScroll = DdScroll(planText, NSMakeRect(430, 32, 704, 92));
    planScroll.autoresizingMask = NSViewWidthSizable | NSViewMinYMargin;
    [content addSubview:planScroll];

    [self buildSettingsWindow];
    [self buildMenu];
    [self.window makeKeyAndOrderFront:nil];
}

- (void)buildMenu {
    NSMenu *mainMenu = [[NSMenu alloc] init];
    NSMenuItem *appItem = [[NSMenuItem alloc] init];
    [mainMenu addItem:appItem];
    NSMenu *appMenu = [[NSMenu alloc] init];
    self.quitItem = [[NSMenuItem alloc] initWithTitle:@"Quit DroidDiag" action:@selector(terminate:) keyEquivalent:@"q"];
    [appMenu addItem:self.quitItem];
    appItem.submenu = appMenu;
    self.fileItem = [[NSMenuItem alloc] initWithTitle:@"File" action:nil keyEquivalent:@""];
    [mainMenu addItem:self.fileItem];
    NSMenu *fileMenu = [[NSMenu alloc] initWithTitle:@"File"];
    self.closeItem = [[NSMenuItem alloc] initWithTitle:@"Close" action:@selector(performClose:) keyEquivalent:@"w"];
    [fileMenu addItem:self.closeItem];
    self.fileItem.submenu = fileMenu;
    [NSApp setMainMenu:mainMenu];
}

- (void)buildSettingsWindow {
    self.settingsWindow = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 720, 360)
                                                       styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
                                                         backing:NSBackingStoreBuffered
                                                           defer:NO];
    self.settingsWindow.title = @"Settings";
    self.settingsStatus = DdLabel(NSMakeRect(20, 320, 680, 24), YES);
    [self.settingsWindow.contentView addSubview:self.settingsStatus];
    [self settingsButton:@"Switch to French" frame:NSMakeRect(20, 275, 240, 32) tag:DdToggleLanguage];
    [self settingsButton:@"Update UAD" frame:NSMakeRect(270, 275, 240, 32) tag:DdUpdateUad];
    [self settingsButton:@"Phone journals…" frame:NSMakeRect(20, 230, 240, 32) tag:DdPurgePhone];
    [self settingsButton:@"All journals…" frame:NSMakeRect(270, 230, 240, 32) tag:DdPurgeAll];
    [self settingsButton:@"Delete unused APK copies…" frame:NSMakeRect(20, 185, 240, 32) tag:DdDeleteUnneeded];
    [self settingsButton:@"Delete all APK copies…" frame:NSMakeRect(270, 185, 240, 32) tag:DdDeleteAll];
    [self settingsButton:@"Undo journals" frame:NSMakeRect(20, 140, 240, 32) tag:DdTogglePurgeAll];
    [self settingsButton:@"Open data folder" frame:NSMakeRect(20, 95, 240, 32) tag:DdOpenDataFolder];
}

- (NSInteger)numberOfRowsInTableView:(NSTableView *)tableView {
    return self.rows.count;
}

- (id)tableView:(NSTableView *)tableView objectValueForTableColumn:(NSTableColumn *)column row:(NSInteger)row {
    NSDictionary *entry = self.rows[(NSUInteger)row];
    NSString *prefix = [entry[@"selected"] boolValue] && [entry[@"mode"] intValue] == 1 ? @"☑  " : ([entry[@"mode"] intValue] == 1 ? @"☐  " : @"");
    return [prefix stringByAppendingString:entry[@"label"]];
}

- (void)tableView:(NSTableView *)tableView willDisplayCell:(id)cell forTableColumn:(NSTableColumn *)column row:(NSInteger)row {
    NSInteger group = [self.rows[(NSUInteger)row][@"group"] integerValue];
    if (group == 1) {
        [cell setTextColor:NSColor.systemOrangeColor];
    } else if (group >= 3 && group <= 6) {
        [cell setTextColor:NSColor.secondaryLabelColor];
    } else {
        [cell setTextColor:NSColor.labelColor];
    }
}

- (void)tableViewSelectionDidChange:(NSNotification *)notification {
    if (!self.updating && self.table.selectedRow >= 0) {
        [self sendAction:DdSelectRow first:(int32_t)self.table.selectedRow second:0 value:@""];
    }
}

- (void)controlTextDidChange:(NSNotification *)notification {
    if (!self.updating && notification.object == self.filter) {
        [self sendAction:DdFilterRows first:0 second:0 value:self.filter.stringValue];
    }
}

- (void)deviceChanged:(id)sender {
    if (!self.updating && self.devices.indexOfSelectedItem >= 0) {
        [self sendAction:DdOpenDevice first:(int32_t)self.devices.indexOfSelectedItem second:0 value:@""];
    }
}

- (void)scopeChanged:(NSSegmentedControl *)sender {
    if (!self.updating) {
        [self sendAction:DdSetReportView first:(int32_t)sender.selectedSegment second:0 value:@""];
    }
}

- (void)buttonAction:(NSButton *)sender {
    switch (sender.tag) {
        case DdOpenSnapshot:
            [self choosePathForDirectory:NO];
            break;
        case DdScanApks:
            [self choosePathForDirectory:YES];
            break;
        case DdCopyReport: {
            NSPasteboard *pasteboard = [NSPasteboard generalPasteboard];
            [pasteboard clearContents];
            [pasteboard setString:self.reportText ?: @"" forType:NSPasteboardTypeString];
            [self sendAction:DdCopyReport first:0 second:0 value:@""];
            break;
        }
        case DdCopyPackageName: {
            NSPasteboard *pasteboard = [NSPasteboard generalPasteboard];
            [pasteboard clearContents];
            [pasteboard setString:self.selectedPackage ?: @"" forType:NSPasteboardTypeString];
            [self sendAction:DdCopyPackageName first:0 second:0 value:@""];
            break;
        }
        case 0:
            [self.settingsWindow center];
            [self.settingsWindow makeKeyAndOrderFront:nil];
            break;
        default:
            [self sendAction:(int32_t)sender.tag first:(int32_t)self.table.selectedRow second:self.purgeAllState value:@""];
            break;
    }
}

- (int32_t)purgeAllState {
    return self.purgeAllChecked ? 1 : 0;
}

- (void)choosePathForDirectory:(BOOL)directory {
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.canChooseFiles = !directory;
    panel.canChooseDirectories = directory;
    panel.allowsMultipleSelection = NO;
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse result) {
        if (result == NSModalResponseOK && panel.URL.path) {
            [self sendAction:directory ? DdScanApks : DdOpenSnapshot first:0 second:0 value:panel.URL.path];
        }
    }];
}

- (void)showPrompt:(const DdNativeModel *)model {
    if (model->prompt_kind == 0 || model->prompt_id == 0 || model->prompt_id == self.shownPrompt || self.promptVisible) {
        return;
    }
    self.shownPrompt = model->prompt_id;
    self.promptVisible = YES;
    NSInteger kind = model->prompt_kind;
    NSInteger all = model->prompt_all;
    NSMutableArray<NSNumber *> *choices = [NSMutableArray array];
    NSAlert *alert = [[NSAlert alloc] init];
    alert.alertStyle = kind == 1 ? NSAlertStyleCritical : ((kind == 3 || kind == 6) ? NSAlertStyleInformational : NSAlertStyleWarning);
    alert.messageText = DdText(model->prompt_title);
    alert.informativeText = DdText(model->prompt_text);
    alert.window.title = DdText(model->prompt_title);
    [alert addButtonWithTitle:DdText(model->prompt_confirm)];
    [choices addObject:@0];
    if (kind == 3) {
        if (model->prompt_has_uncopied) {
            [alert addButtonWithTitle:DdText(model->prompt_no_copy)];
            [choices addObject:@1];
        }
        if (model->prompt_has_refused) {
            [alert addButtonWithTitle:DdText(model->prompt_copy_apks)];
            [choices addObject:@2];
        }
        if (model->prompt_has_saved_apks) {
            [alert addButtonWithTitle:DdText(model->prompt_saved_apks)];
            [choices addObject:@3];
        }
    } else if (kind == 6) {
        if (model->prompt_has_refused) {
            [alert addButtonWithTitle:DdText(model->prompt_copy_apks)];
            [choices addObject:@1];
        }
        if (model->prompt_has_reread) {
            [alert addButtonWithTitle:DdText(model->prompt_read_again)];
            [choices addObject:@1];
        }
    } else {
        [alert addButtonWithTitle:DdText(model->prompt_cancel)];
        [choices addObject:@(-1)];
    }
    NSView *accessory = nil;
    if (kind == 1) {
        accessory = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, 360, 28)];
        self.unlockField = [[NSTextField alloc] initWithFrame:NSMakeRect(0, 0, 360, 26)];
        self.unlockField.placeholderString = @"com.example.package";
        [accessory addSubview:self.unlockField];
    } else if (kind == 2 && (model->prompt_first_use || model->prompt_wipe_allowed)) {
        accessory = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, 400, 60)];
        if (model->prompt_first_use) {
            self.backupCheckbox = [[NSButton alloc] initWithFrame:NSMakeRect(0, 32, 400, 24)];
            self.backupCheckbox.buttonType = NSButtonTypeSwitch;
            self.backupCheckbox.title = DdText(model->prompt_backup);
            self.backupCheckbox.state = model->prompt_backup_acknowledged ? NSControlStateValueOn : NSControlStateValueOff;
            [accessory addSubview:self.backupCheckbox];
        }
        if (model->prompt_wipe_allowed) {
            self.wipeCheckbox = [[NSButton alloc] initWithFrame:NSMakeRect(0, 2, 400, 24)];
            self.wipeCheckbox.buttonType = NSButtonTypeSwitch;
            self.wipeCheckbox.title = DdText(model->prompt_wipe);
            self.wipeCheckbox.state = model->prompt_wipe_checked ? NSControlStateValueOn : NSControlStateValueOff;
            [accessory addSubview:self.wipeCheckbox];
        }
    }
    alert.accessoryView = accessory;
    NSWindow *parent = droiddiag_appkit_prompt_uses_settings_window((int32_t)kind)
        ? self.settingsWindow
        : self.window;
    [alert beginSheetModalForWindow:parent completionHandler:^(NSModalResponse response) {
        NSInteger buttonIndex = response - NSAlertFirstButtonReturn;
        NSInteger choice = buttonIndex >= 0 && buttonIndex < (NSInteger)choices.count ? choices[(NSUInteger)buttonIndex].integerValue : -1;
        BOOL accepted = (kind == 3 || kind == 6) ? buttonIndex >= 0 : choice == 0;
        NSString *typed = kind == 1 ? self.unlockField.stringValue : @"";
        self.pendingResponse = (DdPromptResponse){
            .ready = 1,
            .accepted = accepted,
            .choice = (int32_t)choice,
            .kind = (int32_t)kind,
            .all = (int32_t)all,
            .backup_acknowledged = self.backupCheckbox.state == NSControlStateValueOn,
            .wipe = self.wipeCheckbox.state == NSControlStateValueOn,
            .text = strdup(typed.UTF8String ?: "")
        };
        self.unlockField = nil;
        self.backupCheckbox = nil;
        self.wipeCheckbox = nil;
        self.promptVisible = NO;
    }];
}

- (void)update:(const DdNativeModel *)model {
    self.updating = YES;
    self.labels = @[
        DdText(model->disable), DdText(model->remove), DdText(model->restore), DdText(model->keep),
        DdText(model->preview), DdText(model->undo), DdText(model->clear), DdText(model->stop),
        DdText(model->apk_toggle), DdText(model->apk_select_all), DdText(model->apk_clear), DdText(model->apk_save),
        DdText(model->apk_install), DdText(model->apk_send), DdText(model->apk_close), DdText(model->discover),
        DdText(model->open_snapshot), DdText(model->read_again), DdText(model->scan_apks), DdText(model->settings),
        DdText(model->language), DdText(model->update_uad), DdText(model->purge_phone), DdText(model->purge_all),
        DdText(model->delete_unneeded), DdText(model->delete_all), DdText(model->toggle_purge_all), DdText(model->app_header)
    ];
    self.window.title = DdText(model->title);
    self.header.stringValue = DdText(model->report_header);
    self.reportText = DdText(model->report_text);
    self.reportFolder = DdText(model->report_folder);
    self.selectedPackage = DdText(model->selected_package);
    self.status.stringValue = DdText(model->status);
    self.error.stringValue = DdText(model->error);
    self.appHeader.stringValue = DdText(model->app_header);
    self.detail.string = DdText(model->detail);
    self.plan.string = DdText(model->plan);
    self.filter.placeholderString = DdText(model->filter_placeholder);
    [self.scope setLabel:DdText(model->scope_essentials) forSegment:0];
    [self.scope setLabel:DdText(model->scope_proposed) forSegment:1];
    [self.scope setLabel:DdText(model->scope_all) forSegment:2];
    self.scope.selectedSegment = model->view;
    self.scope.enabled = model->has_report && !model->busy;
    self.purgeAllChecked = model->purge_all_checked;
    self.table.tableColumns.firstObject.headerCell.stringValue = DdText(model->app_header);
    for (NSButton *button in self.buttons) {
        switch (button.tag) {
            case DdPrepareDisable:
                button.title = self.labels[0];
                button.toolTip = model->english ? @"Adds disable to the plan." : @"Ajoute la désactivation au plan.";
                button.hidden = model->mode;
                button.enabled = model->can_disable && !model->busy;
                break;
            case DdPrepareRemove:
                button.title = self.labels[1];
                button.toolTip = model->english ? @"Adds removal to the plan; ordinary APKs are backed up first." : @"Ajoute le retrait au plan ; l'APK des applis ordinaires est d'abord copié.";
                button.hidden = model->mode;
                button.enabled = model->can_remove && !model->busy;
                break;
            case DdPrepareRestore:
                button.title = self.labels[2];
                button.toolTip = model->english ? @"Adds restore to the plan." : @"Ajoute la restauration au plan.";
                button.hidden = model->mode;
                button.enabled = model->can_restore && !model->busy;
                break;
            case DdToggleKeep: button.title = self.labels[3]; button.hidden = model->mode; button.enabled = model->can_keep && !model->busy; break;
            case DdPreparePreview:
                button.title = self.labels[4];
                button.toolTip = model->english ? @"Review the plan; this does not apply it." : @"Vérifie le plan ; rien n'est appliqué.";
                button.hidden = model->mode;
                button.enabled = model->can_preview;
                break;
            case DdPrepareUndo: button.title = self.labels[5]; button.hidden = model->mode; button.enabled = model->can_undo; break;
            case DdClearPlan: button.title = self.labels[6]; button.hidden = model->mode; button.enabled = !model->busy; break;
            case DdStopAction:
            case DdStopApkOperation:
                button.tag = model->mode ? DdStopApkOperation : DdStopAction;
                button.title = self.labels[7];
                button.toolTip = model->english ? @"Stops after the current app or APK." : @"Arrête après l'appli ou l'APK en cours.";
                button.hidden = !model->can_stop;
                button.enabled = model->can_stop;
                break;
            case DdToggleApk: button.title = self.labels[8]; button.hidden = !model->mode; button.enabled = model->selected_row >= 0 && !model->busy; break;
            case DdSelectAllApks: button.title = self.labels[9]; button.hidden = !model->mode; button.enabled = !model->busy; break;
            case DdClearApks: button.title = self.labels[10]; button.hidden = !model->mode; button.enabled = !model->busy; break;
            case DdSaveApks: button.title = self.labels[11]; button.hidden = !model->mode; button.enabled = !model->busy; break;
            case DdInstallApks: button.title = self.labels[12]; button.hidden = !model->mode; button.enabled = model->live_phone && !model->busy; break;
            case DdSendApks: button.title = self.labels[13]; button.hidden = !model->mode; button.enabled = model->live_phone && !model->busy; break;
            case DdCloseApks: button.title = self.labels[14]; button.hidden = !model->mode; button.enabled = !model->busy; break;
            case DdDiscover: button.title = self.labels[15]; button.enabled = !model->busy; break;
            case DdOpenSnapshot: button.title = self.labels[16]; button.enabled = !model->busy; break;
            case DdReadAgain: button.title = self.labels[17]; button.enabled = model->live_phone && !model->busy; break;
            case DdScanApks: button.title = self.labels[18]; button.enabled = model->live_phone && !model->busy; break;
            case DdSaveReport: button.title = DdText(model->save_report); button.enabled = model->has_report && !model->busy; break;
            case DdCopyReport: button.title = DdText(model->copy_report); button.enabled = model->has_report && !model->busy; break;
            case DdOpenReportFolder: button.title = DdText(model->open_report_folder); button.enabled = model->has_report && !model->busy; break;
            case DdSendSavedApk: button.title = DdText(model->send_saved_apk); button.enabled = model->can_send_saved_apk && !model->busy; break;
            case DdCopyPackageName:
                button.title = DdText(model->copy_package_name);
                button.toolTip = model->english ? @"Copy the selected package name." : @"Copie le nom du paquet sélectionné.";
                button.enabled = model->selected_row >= 0 && !model->mode;
                break;
            case DdShowLastActionResult: button.title = DdText(model->last_result); button.hidden = model->mode; button.enabled = model->has_last_action_result && !model->busy; break;
            case 0: button.title = self.labels[19]; break;
            default: break;
        }
    }
    self.devices.menu = [[NSMenu alloc] init];
    for (size_t index = 0; index < model->device_count; index++) {
        NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:DdText(model->devices[index].label) action:nil keyEquivalent:@""];
        [self.devices.menu addItem:item];
    }
    if (model->device_count == 0) {
        [self.devices addItemWithTitle:DdText(model->discover)];
        self.devices.enabled = NO;
    } else {
        self.devices.enabled = !model->busy;
        if (model->selected_device >= 0 && (size_t)model->selected_device < model->device_count) {
            [self.devices selectItemAtIndex:model->selected_device];
        } else {
            [self.devices selectItemAtIndex:0];
        }
    }
    [self.rows removeAllObjects];
    for (size_t index = 0; index < model->row_count; index++) {
        DdNativeRow row = model->rows[index];
        [self.rows addObject:@{@"label": DdText(row.label), @"group": @(row.group), @"selected": @(row.selected), @"mode": @(model->mode)}];
    }
    [self.table reloadData];
    if (model->selected_row >= 0 && (size_t)model->selected_row < model->row_count) {
        [self.table selectRowIndexes:[NSIndexSet indexSetWithIndex:(NSUInteger)model->selected_row] byExtendingSelection:NO];
    }
    self.updating = NO;
    if (model->prompt_kind == 1 || model->prompt_kind == 2 || model->prompt_kind == 3 || model->prompt_kind == 4 || model->prompt_kind == 5) {
        [self showPrompt:model];
    }
    self.settingsWindow.title = DdText(model->settings_header);
    self.settingsStatus.stringValue = DdText(model->settings_status);
    self.settingsStatus.toolTip = self.settingsStatus.stringValue;
    self.quitItem.title = model->english ? @"Quit DroidDiag" : @"Quitter DroidDiag";
    self.fileItem.title = model->english ? @"File" : @"Fichier";
    self.closeItem.title = model->english ? @"Close" : @"Fermer";
    for (NSButton *button in self.buttons) {
        switch (button.tag) {
            case DdToggleLanguage: button.title = self.labels[20]; break;
            case DdUpdateUad: button.title = self.labels[21]; button.enabled = !model->busy; break;
            case DdPurgePhone: button.title = self.labels[22]; button.enabled = droiddiag_appkit_cleanup_enabled((int32_t)button.tag, model->busy, model->live_phone); break;
            case DdPurgeAll: button.title = self.labels[23]; button.enabled = droiddiag_appkit_cleanup_enabled((int32_t)button.tag, model->busy, model->live_phone); break;
            case DdDeleteUnneeded: button.title = self.labels[24]; button.enabled = droiddiag_appkit_cleanup_enabled((int32_t)button.tag, model->busy, model->live_phone); break;
            case DdDeleteAll: button.title = self.labels[25]; button.enabled = droiddiag_appkit_cleanup_enabled((int32_t)button.tag, model->busy, model->live_phone); break;
            case DdTogglePurgeAll: button.title = [NSString stringWithFormat:@"%@ %@", self.labels[26], model->purge_all_checked ? @"✓" : @"○"]; button.enabled = !model->busy; break;
            case DdOpenDataFolder: button.title = DdText(model->open_data_folder); button.enabled = !model->busy; break;
            default: break;
        }
    }
}

- (void)tick:(NSTimer *)timer {
    if (self.tick) {
        self.tick(self.context);
    }
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)sender {
    return YES;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    [self.window orderFrontRegardless];
    [[NSRunningApplication currentApplication] activateWithOptions:NSApplicationActivateAllWindows];
}

@end

void droiddiag_appkit_run(void *context, DdTick tick, DdAction action) {
    @autoreleasepool {
        NSApplication *application = [NSApplication sharedApplication];
        [application setActivationPolicy:NSApplicationActivationPolicyRegular];
        DdAppDelegate *delegate = [[DdAppDelegate alloc] init];
        delegate.context = context;
        delegate.tick = tick;
        delegate.action = action;
        application.delegate = delegate;
        [delegate buildWindow];
        [NSTimer scheduledTimerWithTimeInterval:0.2 target:delegate selector:@selector(tick:) userInfo:nil repeats:YES];
        [application run];
    }
}

void droiddiag_appkit_update(const DdNativeModel *model) {
    DdAppDelegate *delegate = (DdAppDelegate *)NSApp.delegate;
    if (delegate && model) {
        [delegate update:model];
    }
}

int32_t droiddiag_appkit_take_prompt_response(DdPromptResponse *response) {
    DdAppDelegate *delegate = (DdAppDelegate *)NSApp.delegate;
    if (!delegate || !response || !delegate.pendingResponse.ready) {
        return 0;
    }
    *response = delegate.pendingResponse;
    delegate.pendingResponse = (DdPromptResponse){0};
    return 1;
}

void droiddiag_appkit_free_string(char *value) {
    free(value);
}

const size_t *droiddiag_appkit_layout(void) {
    static const size_t layout[] = {
        sizeof(DdNativeModel),
        offsetof(DdNativeModel, devices),
        offsetof(DdNativeModel, view),
        offsetof(DdNativeModel, prompt_kind),
        offsetof(DdNativeModel, prompt_id),
        sizeof(DdPromptResponse),
        offsetof(DdPromptResponse, choice),
        offsetof(DdPromptResponse, text)
    };
    return layout;
}

int32_t droiddiag_appkit_open_folder(const char *path) {
    if (!path) {
        return 0;
    }
    NSString *folder = [NSString stringWithUTF8String:path];
    if (!folder) {
        return 0;
    }
    return [[NSWorkspace sharedWorkspace] openURL:[NSURL fileURLWithPath:folder]] ? 1 : 0;
}