---
sessionId: session-261226-153549-eims
---

# Requirements

### Goal
Extract the current GUI’s toolkit-independent state and orchestration into a shared controller, keeping the existing `egui` GUI functional throughout. This is the first of the separately planned phases in `docs/superpowers/specs/2026-12-26-native-gui-design.md`.

### Scope
- Preserve existing command-line options, English/French behavior, saved data formats, device and offline-report workflows, actions, APK workflows, settings, and safety confirmations.
- The existing GUI must use the extracted controller, not a second implementation of its safety logic.
- Do not implement GTK, AppKit, or Win32 frontends, remove `eframe`, or claim new platform support in this phase.

# Technical Design

### Current implementation
`droiddiag-gui/src/main.rs` combines `App`, `Job`, `Msg`, `Dialog`, prepared actions and APK selections with `egui` widgets. It calls the existing `droiddiag` library for ADB, reports, actions, storage, APKs and UAD updates. `App::poll` currently couples job completion to `egui::Context`; `App::show` loads choices and rejects a report if those choices cannot be read.

### Controller boundary
Create a library within `droiddiag-gui`, independent of `eframe` and `rfd`, and retain `main.rs` as the existing GUI adapter. The controller owns operational state, worker channels, progress, errors, dialogs, confirmation and selection transitions; the adapter owns widgets, native file/folder pickers, clipboard, repaint scheduling and purely visual layout. Pass chosen paths into the controller. Expose read-only state plus typed commands rather than mutable fields or a public direct-apply entry point.

Use a `Controller` with `dispatch(Command) -> Result<(), ControllerError>`, `state() -> &ControllerState`, and nonblocking `poll()`; define command and state variants alongside the functionality they expose. The adapter requests repaints while work or discovery is pending. Workers use existing `std::thread` and `mpsc` patterns; reject conflicting jobs, ignore or retire superseded quiet discovery safely, and treat a disconnected worker as an error requiring a reread. Keep cancellation cooperative.

All mutation commands must require a live phone, the appropriate current confirmation state, and a non-busy controller. Preparing a preview does not execute it; confirmation validates the preview again against the current report and `action::check`, and `action::apply` retains its existing backend validation. Invalidate stale confirmations when the phone, report or selection changes. Preserve exact-name dangerous unlock, isolation, first-use backup acknowledgement, removal-without-copy confirmation, undo and data-wipe semantics; preserve APK selection as the existing install preview. Do not expose a path that skips these gates.

### File structure
- Add `droiddiag-gui/src/lib.rs` and focused `controller` modules for state/commands, jobs and device/report handling, actions, APKs, and settings; test their public behavior in `droiddiag-gui/tests/`.
- Modify `droiddiag-gui/src/main.rs` to render controller state and dispatch user intent; keep `droiddiag-gui/Cargo.toml` dependencies and workspace layout unless an actual test need requires a change.
- Reuse the Unix fake phone in `droiddiag/tests/commun/mod.rs` and `droiddiag/tests/faux-adb.sh` through a shared or explicitly adapted test fixture; its `CARGO_MANIFEST_DIR`-relative path must resolve correctly for the GUI crate. Keep controller transition tests platform-independent.

### Data flow
```mermaid
graph LR
    UI[Existing egui adapter] -->|commands and paths| C[Shared controller]
    C -->|state and progress| UI
    C -->|jobs| W[Worker threads]
    W -->|events and results| C
    W --> L[droiddiag library]
```

### Risks
The existing `App::spawn` replaces its single job slot; extraction must not lose a live worker or allow overlapping destructive jobs. GUI polling and native callbacks have different timing, so stale messages and confirmations must not authorize work on another phone. Preserve observable current behavior, but never preserve a safety bypass simply for parity.

# Testing

### Automated validation
- Add headless controller tests for device discovery and single-device auto-open, offline snapshots, choice-load failures, report refresh and per-device plan retention; verify read-only flows produce no mutation commands.
- Exercise exact-name dangerous unlock and single-action isolation, backup acknowledgement, empty/invalid/stale previews, wipe only for ordinary packages, undo, failed APK backup and explicit no-copy confirmation. Assert rejected paths cause no fake-ADB mutation.
- Cover non-quiet job exclusion, quiet-discovery replacement, worker disconnection, progress, stop-after-current-app, errors and reread after apply. Check phone changes invalidate stale work.
- Cover APK selection persistence, same-version exclusion, install/copy results and failures; cover language, UAD update failure, journal and saved-APK deletion confirmations.
- Run `cargo test -p droiddiag-gui` and `cargo test --workspace`; fake-ADB integration tests run only on Unix, so keep state-machine coverage independent of the shell fixture. Record actual results and any unavailable platform verification.
- Check the retained GUI manually for discovery, offline report, preview/cancel, progress and settings when a graphical environment is available; explicitly report if unavailable.

# Delivery Steps

### ✓ Step 1: Extract controller state and device lifecycle
The existing GUI uses a toolkit-independent controller for startup, discovery and reports.

- Create the GUI crate library and controller state, command and job modules; move startup options, report construction, device selection and offline snapshot handling out of `main.rs`.
- Connect the existing GUI to controller state and nonblocking polling while keeping pickers and repaint requests in the adapter.
- Test discovery, auto-open, offline state, choice-load failures, device changes and worker errors; retain the Unix fake-ADB fixture with a correctly resolved script path.

### ✓ Step 2: Move action planning and guarded execution
The controller owns prepared actions and enforces every action confirmation before execution.

- Move plan selection, keep choices, exact-name dangerous unlock, preview, backup acknowledgement, wipe selection, undo and no-copy recovery into typed controller transitions.
- Route the existing action widgets through those transitions; revalidate before execution and reject stale confirmations or conflicting jobs.
- Test denied and confirmed paths, dangerous isolation, cancellation, per-app results and reread, including assertions that rejected requests never mutate the fake phone.

### * Step 3: Move APK workflows and worker progress
APK scans, saved selections, installation and copy-to-phone flows run through the controller.

- Extract APK folder state, selection retention, scanning, installation and send workflows; leave folder picking to the GUI adapter.
- Preserve progress events, cooperative stopping, failure details and post-operation reread behavior using the shared job lifecycle.
- Test unchanged and missing candidates, saved selections, install/copy failures, busy rejection and stop behavior.

###   Step 4: Move settings and complete parity validation
Settings operations and the retained GUI use the shared controller without duplicating safety decisions.

- Extract language changes, UAD updates, journal and APK-copy cleanup decisions and persistence; keep platform folder opening and visual layout in the adapter.
- Test confirmation and failure paths, preserved data and language/report refresh; run GUI-crate and workspace tests.
- Exercise the retained GUI when a graphical environment is available and record actual results and any unverified scenarios.