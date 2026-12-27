use std::ffi::OsString;
use std::path::PathBuf;

pub mod controller;

#[cfg(all(target_os = "macos", feature = "appkit"))]
pub mod appkit;

#[cfg(all(target_os = "linux", feature = "gtk"))]
#[path = "appkit.rs"]
pub(crate) mod native;

#[cfg(all(target_os = "linux", feature = "gtk"))]
pub mod gtk;

pub fn build_report(
    store: &droiddiag::store::Store,
    rules: &droiddiag::rules::Rules,
    snapshot: droiddiag::snapshot::Snapshot,
    serial: &str,
) -> Result<
    (
        droiddiag::store::Folder,
        droiddiag::rules::Choices,
        droiddiag::report::Report,
    ),
    String,
> {
    let folder = store.phone(&snapshot, serial);
    let choices = folder.choices()?;
    let report = droiddiag::report::analyse(snapshot, rules, &choices).with_folder(&folder, rules);
    Ok((folder, choices, report))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct StartupOptions {
    pub file: Option<PathBuf>,
    pub dir: Option<PathBuf>,
    pub adb: Option<PathBuf>,
    pub apks: Option<PathBuf>,
}

impl StartupOptions {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Self {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--dir") => options.dir = args.next().map(PathBuf::from),
                Some("--install") => options.apks = args.next().map(PathBuf::from),
                Some("--lang") => drop(args.next()),
                Some("--adb") => options.adb = args.next().map(PathBuf::from),
                _ => options.file = Some(PathBuf::from(arg)),
            }
        }
        options
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_options_preserve_existing_argument_handling() {
        let args = [
            "first.txt",
            "--dir",
            "data",
            "--install",
            "apks",
            "--lang",
            "en",
            "--adb",
            "adb-custom",
            "last.txt",
        ];
        let options = StartupOptions::parse(args.into_iter().map(OsString::from));
        assert_eq!(
            options,
            StartupOptions {
                file: Some("last.txt".into()),
                dir: Some("data".into()),
                adb: Some("adb-custom".into()),
                apks: Some("apks".into()),
            }
        );
    }
}
