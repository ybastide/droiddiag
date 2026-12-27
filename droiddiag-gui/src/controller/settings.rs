use std::path::PathBuf;

use droiddiag::apk::{self, Saved};
use droiddiag::report::{Report, State};
use droiddiag::rules::Rules;
use droiddiag::store::{Folder, Store};

use super::report::LoadedReport;

#[derive(Default)]
pub struct Settings {
    purge_all: bool,
    purge_confirmation: Option<bool>,
    copies_confirmation: Option<bool>,
    journal_this_phone: Vec<PathBuf>,
    journal_all: Vec<PathBuf>,
    copies: Vec<Saved>,
    unneeded_copies: Vec<Saved>,
    status: Option<String>,
}

impl Settings {
    pub fn purge_all(&self) -> bool {
        self.purge_all
    }
    pub fn purge_confirmation(&self) -> Option<bool> {
        self.purge_confirmation
    }
    pub fn copies_confirmation(&self) -> Option<bool> {
        self.copies_confirmation
    }
    pub fn journal_this_phone(&self) -> &[PathBuf] {
        &self.journal_this_phone
    }
    pub fn journal_all(&self) -> &[PathBuf] {
        &self.journal_all
    }
    pub fn copies(&self) -> &[Saved] {
        &self.copies
    }
    pub fn unneeded_copies(&self) -> &[Saved] {
        &self.unneeded_copies
    }
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub(super) fn refresh(&mut self, store: &Store, report: Option<&LoadedReport>) {
        let folders = store.folders();
        self.journal_this_phone = report
            .filter(|loaded| loaded.phone.is_some())
            .map_or_else(Vec::new, |loaded| loaded.folder.old_logs(self.purge_all));
        self.journal_all = folders
            .iter()
            .flat_map(|folder| folder.old_logs(self.purge_all))
            .collect();
        self.copies = folders.iter().flat_map(apk::saved).collect();
        self.unneeded_copies =
            report
                .filter(|loaded| loaded.phone.is_some())
                .map_or_else(Vec::new, |loaded| {
                    apk::saved(&loaded.folder)
                        .into_iter()
                        .filter(|saved| {
                            loaded
                                .report
                                .get(&saved.pkg)
                                .is_some_and(|item| item.state != State::Removed)
                        })
                        .collect()
                });
    }

    pub(super) fn report_changed(&mut self) {
        self.purge_confirmation = None;
        self.copies_confirmation = None;
    }

    pub(super) fn set_purge_all(&mut self, all: bool) {
        if self.purge_all != all {
            self.purge_all = all;
            self.purge_confirmation = None;
        }
    }

    pub(super) fn request_purge(&mut self, all: bool) -> Result<(), String> {
        let files = if all {
            &self.journal_all
        } else {
            &self.journal_this_phone
        };
        if files.is_empty() {
            return Err(droiddiag::lang::fr_en("rien à purger", "nothing to purge").into());
        }
        self.purge_confirmation = Some(all);
        Ok(())
    }

    pub(super) fn cancel_purge(&mut self) {
        self.purge_confirmation = None;
    }

    pub(super) fn confirm_purge(
        &mut self,
        all: bool,
        store: &Store,
        report: Option<&LoadedReport>,
    ) -> Result<String, String> {
        if self.purge_confirmation != Some(all) {
            return Err(droiddiag::lang::fr_en(
                "la confirmation de purge a expiré",
                "the purge confirmation has expired",
            )
            .into());
        }
        let folders: Vec<Folder> = if all {
            store.folders()
        } else {
            vec![
                report
                    .filter(|loaded| loaded.phone.is_some())
                    .ok_or_else(|| {
                        droiddiag::lang::fr_en(
                            "il faut connecter le téléphone",
                            "connect the phone first",
                        )
                    })?
                    .folder
                    .clone(),
            ]
        };
        let results: Result<Vec<_>, _> = folders
            .iter()
            .map(|folder| folder.purge(self.purge_all))
            .collect();
        let count = results?.iter().sum::<usize>();
        self.purge_confirmation = None;
        Ok(droiddiag::lang::counted(
            count,
            "fichier effacé",
            "fichiers effacés",
            "file deleted",
            "files deleted",
        ))
    }

    pub(super) fn request_delete_copies(&mut self, all: bool) -> Result<(), String> {
        let copies = if all {
            &self.copies
        } else {
            &self.unneeded_copies
        };
        if copies.is_empty() {
            return Err(droiddiag::lang::fr_en(
                "aucune copie à effacer",
                "no APK copies to delete",
            )
            .into());
        }
        self.copies_confirmation = Some(all);
        Ok(())
    }

    pub(super) fn cancel_delete_copies(&mut self) {
        self.copies_confirmation = None;
    }

    pub(super) fn confirm_delete_copies(
        &mut self,
        all: bool,
        report: Option<&LoadedReport>,
    ) -> Result<String, String> {
        if self.copies_confirmation != Some(all) {
            return Err(droiddiag::lang::fr_en(
                "la confirmation d'effacement a expiré",
                "the deletion confirmation has expired",
            )
            .into());
        }
        if !all && report.is_none_or(|loaded| loaded.phone.is_none()) {
            return Err(droiddiag::lang::fr_en(
                "il faut connecter le téléphone",
                "connect the phone first",
            )
            .into());
        }
        let copies = if all {
            &self.copies
        } else {
            &self.unneeded_copies
        };
        let count = copies.len();
        for saved in copies {
            apk::delete(saved)?;
        }
        self.copies_confirmation = None;
        Ok(droiddiag::lang::counted(
            count,
            "copie d'APK effacée",
            "copies d'APK effacées",
            "saved APK copy deleted",
            "saved APK copies deleted",
        ))
    }

    pub(super) fn set_status(&mut self, status: impl Into<String>) {
        self.status = Some(status.into());
    }

    pub(super) fn clear_status(&mut self) {
        self.status = None;
    }

    pub(super) fn uad_status(
        &mut self,
        old: &Rules,
        new: &Rules,
        report: Option<&Report>,
    ) -> String {
        let mut status = droiddiag::tr!(
            "liste UAD-NG du {} : {}",
            "UAD-NG list of {}: {}",
            droiddiag::uad::show_date(&new.date),
            droiddiag::lang::counted(new.len(), "paquet", "paquets", "package", "packages")
        );
        if let Some(report) = report {
            let changes = droiddiag::uad::changes(
                old,
                new,
                report.items.iter().map(|item| item.pkg.as_str()),
            );
            status += &match changes.as_slice() {
                [] => droiddiag::lang::fr_en(
                    ", aucun avis changé pour ce téléphone",
                    ", no change of advice for this phone",
                )
                .to_string(),
                [(package, ..)] => droiddiag::tr!(
                    ", un avis changé pour ce téléphone : {package}",
                    ", one change of advice for this phone: {package}"
                ),
                _ => droiddiag::tr!(
                    ", {} avis changés pour ce téléphone, dont {}",
                    ", {} changes of advice for this phone, including {}",
                    changes.len(),
                    changes[0].0
                ),
            };
        }
        self.status = Some(status.clone());
        status
    }
}
