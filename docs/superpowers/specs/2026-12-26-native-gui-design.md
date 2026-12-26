# Native GUI conversion

## Goal and scope

Replace the `egui` interface with distinct native-widget frontends for Linux, macOS and Windows. Preserve all existing GUI functionality and safety workflows, English and French, the `droiddiag` library and CLI, and existing device data. Linux uses GTK; macOS uses AppKit and Windows uses Win32 controls. macOS is an additional target, not a platform currently claimed as supported in the README.

## Architecture

Extract toolkit-independent GUI state and orchestration from `droiddiag-gui/src/main.rs` into shared Rust modules. These own device discovery, report and selection state, background jobs, progress, errors, persistence, and transitions through previews and confirmations. The existing `droiddiag` library remains responsible for phone operations, analysis, journals, APKs and storage. Each platform frontend renders the shared state using its own native controls and translates user events into shared commands. Frontends must not independently implement safety policy or call destructive operations around the shared confirmation flow.

Use conditional compilation to select the frontend for each target. Select Rust bindings only after checking their actual source and supported APIs for the controls, events, dialogs, clipboard, accessibility and threading needed by these workflows. Keep platform-specific dependencies conditional. GTK, AppKit and Win32 are the required platform APIs; the particular bindings are implementation decisions, subject to that verification and license compatibility.

Worker threads perform ADB, filesystem and network operations without blocking the UI. Workers send progress and results to the shared controller; each frontend dispatches updates on its UI thread. Cancellation remains cooperative and stops after the current app where the existing interface promises that behavior. Preserve mutual exclusion of non-quiet jobs and revalidate actions immediately before execution.

## Feature parity

Preserve startup arguments, automatic and manual device discovery, device readiness errors, opening saved snapshots offline, rereading phones, and the USB troubleshooting screen. Preserve report scopes, grouped and collapsible app lists, filtering, keyboard navigation, detailed advice and risks, per-device keep choices, and report saving and copying.

Preserve prepared actions, their checked and unchecked states, applicable action choices, bulk selection restrictions, previews, and individual results. Dangerous actions require the exact package name and run alone. Preserve the first-operation backup acknowledgement, optional data deletion, explicit warnings about irreversibility, journaling, undo preview, stop behavior, result details and rereading the actual phone state. Preserve the separate confirmation for removal without a sound APK copy and the manual APK-copy recovery path. Nothing is selected by default except previously saved APK-folder selections, and no phone mutation runs without its existing preview and confirmation.

Preserve APK-folder scanning, compatibility and signature information, saved selections, installation, copying to the phone, per-file failures and warnings about irreversible updates. Preserve settings for language, window layout, journal and saved-APK cleanup, and UAD list update, including confirmations and failure reporting. Preserve accessible progress, cancellation and completion feedback and the ability to open the data folder using each platform's appropriate mechanism.

The current GUI is the reference for detailed behavior, including the scope of each confirmation, enabled states, text and persisted choices. Native presentation may differ; safety guarantees and available workflows must not regress. The existing README safety principles remain requirements, including default reversibility, actual-state verification and journals written before actions.

## Errors and compatibility

Surface device, ADB, filesystem, network and platform errors to the user; failed operations must not be reported as successes. Preserve offline saved-state operation and the built-in UAD list when updates fail. Continue using existing data directories and file formats; do not silently migrate or delete user data. Document platform-specific build and runtime prerequisites and any verified macOS limitations rather than claiming untested support.

## Verification

Add automated tests for shared controller transitions and safety gates, including offline state, dangerous-action isolation, backup acknowledgement, cancellation, failure, undo and APK selection. Use the existing fake-ADB tests for integration coverage where applicable; retain the existing library and CLI test suite. Exercise each native frontend on its actual OS: discovery and offline reports, navigation, language switching, confirmation and cancellation, progress and errors, APK workflow, and settings. Verify Linux, macOS and Windows builds and document exact commands and results. A platform without an available runner remains explicitly unverified rather than being represented as passing.

## Delivery

Develop the shared controller and platform frontends incrementally without discarding the existing GUI until each workflow has a replacement. Remove `eframe` and update build documentation and third-party license notices only when conversion is complete. Validate the final application rather than treating successful compilation as evidence of feature parity.