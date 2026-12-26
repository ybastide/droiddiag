[Français](README.fr.md)

# droiddiag — check and reversibly debloat an Android phone

Sorts the apps of an Android phone with plain-language advice, takes out the ones you do not want while keeping a way
back, and installs APKs in batches. The phone is plugged in over USB and driven through `adb`, without root.
Runs on Linux, Windows and macOS; tested mostly on Xiaomi phones.

In English or French: it follows the system language, and can be changed in Settings or with `--lang en|fr`.
Comments in the source code are in French.

| crate           | role                                                                 |
|-----------------|----------------------------------------------------------------------|
| `droiddiag`     | library without an interface, and the `droiddiag` command            |
| `droiddiag-gui` | window (egui)                                                        |

## Safety principles

- **Reading changes nothing.** The commands that change something live in `action.rs` (`pm disable-user`,
  `pm uninstall`, `pm enable`, `cmd package install-existing`), `apk.rs` and `install.rs` (`adb install`, and
  `adb push` to `Download`).
- **Reversible by default.** A system app can be restored without its APK. The APK of an ordinary app is copied to the
  computer and verified (SHA-256) before removal; without a sound copy the app stays in place, unless you insist.
  Data is kept, unless you ask otherwise.
- **When the phone refuses to restore an app** (Xiaomi without “Install via USB”): the copy can be put into its
  downloads and verified, to be installed by hand (`--send-apk`, or the button in the window).
- **Batch installation**: for each APK, the version and the certificate fingerprint are read on the computer and compared
  with the installed app. The tool warns you (different signature, older version, wrong processor…) and lets you choose.
  A new app can be removed afterwards; an update cannot be undone.
- **Nothing is ticked in advance**, and nothing happens without a preview and a confirmation.
- **The journal is written before each action**: an interruption leaves nothing unknown.
- **The actual state is what counts**, not the answer of `pm`, which can fail without an error.
- **The tool warns, you decide.** Any app in use can be taken out, with a warning when there is a risk. The most dangerous
  ones (essential, boot loop risk, keyboard or launcher in use) are unlocked one at a time by typing their name, and are
  applied alone.
- **Batches stay cautious**: only reviewed packages, never a risky app or one you chose to keep.

## Files

One folder per phone, for example `ruby-1a2b/`, stored in the first place that fits:

1. `--dir`;
2. the program's folder, if it is writable and outside the system folders (portable version);
3. `~/.config/droiddiag`, or `%APPDATA%\droiddiag` on Windows (installed version).

File names are in French whatever the language, so that one folder works with both.

- `choix.txt`: apps to keep. Failing that, `choix-MODEL.txt` placed next to the folders.
- `rapport-001.txt`, `002`…: reports, never overwritten.
- `etat-DATE.txt`: full state before each operation, can be read again with `--file`.
- `journal-DATE.txt`: what was done, for `--undo`. Can be deleted from Settings or with `--purge-logs`.
- `apk/PACKAGE/`: copy of the APK of the ordinary apps you removed.
- `droiddiag-liste.txt`, in a folder of APKs: the selection to install, to be used again on another phone.
- `memo.txt`: what must be remembered after journals are deleted.
- `reglages.conf`: language and layout of the window.

**On a live USB stick without persistent storage, this folder disappears at reboot**: use `--dir` or the portable
version. Without a journal, apps can still be restored one by one, from the “Disabled or removed” group.

## Command

    droiddiag                         report, changes nothing
    droiddiag --apply batch1 --dry-run
    droiddiag --apply batch1          disables, or removes if the phone requires it
    droiddiag --undo                  undoes the last operation
    droiddiag --send-apk PACKAGE      puts the saved APK on the phone
    droiddiag --install FOLDER        installs the APKs of a folder, compares first
    droiddiag --help

## Install

`adb` is needed, and is not included:

| system        | adb                                             | droiddiag, from the Releases page                    |
|---------------|-------------------------------------------------|------------------------------------------------------|
| Windows       | `winget install Google.PlatformTools`           | the two `.exe` files, nothing to install             |
| Debian/Ubuntu | installed along with the packages               | `sudo apt install ./droiddiag*.deb`                  |
| macOS         | `brew install --cask android-platform-tools`    | `tar xzf droiddiag-*-macos.tar.gz` (Intel and Apple) |

The programs are not signed. On macOS, if the system blocks them after a download:
`xattr -d com.apple.quarantine droiddiag droiddiag-gui`.

## Build and test

    cargo build --release
    cargo test                        fake phone: droiddiag/tests/faux-adb.sh

GitHub builds and tests every change (`.github/workflows/build.yml`). A `v1.2.3` tag, equal to the version in both
`Cargo.toml` files, also prepares a draft release with all the files.

`adb` is looked for next to the program, then in the system. On Linux, the
`android-sdk-platform-tools-common` package gives USB access without root.

## Data

- `droiddiag/data/avis_fr.txt`: verdicts and reasons in French (`package|verdict|reason`).
- `droiddiag/data/avis_en.txt`: the same reasons in English (`package|reason`). A test checks that none is missing.
- The program's texts are written in both languages in the same place, with `fr_en` and `tr!` (`lang.rs`).
- `droiddiag/data/uad_lists.json`: list from Universal Android Debloater Next Generation, GPL-3,
  https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation.
  Updated on request: Settings or `--update-uad`. The downloaded list is checked, then kept with the data; without
  internet, the built-in one is still used. When changing this file, also change the `BUILTIN` date in `uad.rs`.

## License

Copyright (C) 2026 Steph. Code under GPL-3.0-or-later. The program contains the UAD-NG list, under GPL-3.0: the whole is
therefore distributed under GPL version 3 (`LICENSE`). Libraries and fonts: `LICENCES-TIERCES.txt`, rebuilt with
`python3 outils/licences.py`.

`adb` is not included. Independent project, not affiliated with Google, Xiaomi or UAD-NG. Provided without warranty:
removing system apps carries a risk, back up your phone first.
