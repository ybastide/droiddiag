//! Langue de l'interface : français ou anglais. Chaque texte est écrit dans les deux langues au
//! même endroit (`fr_en` et `tr!`), pour que l'une ne soit pas oubliée quand l'autre change.
//! Les fichiers et leur contenu ne changent pas de nom : un dossier sert dans les deux langues.
use crate::store::Store;
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn set(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
}

/// Texte sans paramètre.
pub fn fr_en(fr: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { fr }
}

pub fn counted(count: usize, fr_one: &str, fr_many: &str, en_one: &str, en_many: &str) -> String {
    counted_for(english(), count, fr_one, fr_many, en_one, en_many)
}

fn counted_for(
    english: bool,
    count: usize,
    fr_one: &str,
    fr_many: &str,
    en_one: &str,
    en_many: &str,
) -> String {
    let one = count == 1 || (!english && count == 0);
    let word = match (english, one) {
        (true, true) => en_one,
        (true, false) => en_many,
        (false, true) => fr_one,
        (false, false) => fr_many,
    };
    format!("{count} {word}")
}

/// Comme `format!`, avec un modèle par langue.
#[macro_export]
macro_rules! tr {
    ($fr:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::lang::english() { format!($en $(, $a)*) } else { format!($fr $(, $a)*) }
    };
}

/// Au lancement : `--lang fr|en`, sinon le choix enregistré, sinon la langue du système.
pub fn start() -> Result<(), String> {
    set(system() != "fr");
    let l: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let after = |o: &str| l.iter().position(|a| a == o).map(|n| l.get(n + 1).cloned().unwrap_or_default());
    let lang = after("--lang").or_else(|| Store::new(after("--dir").map(Into::into)).setting("lang").filter(|v| v == "fr" || v == "en"));
    match lang.as_deref() {
        Some("fr") => set(false),
        Some("en") => set(true),
        Some(_) => return Err(fr_en("--lang accepte « fr » ou « en »", "--lang accepts “fr” or “en”").into()),
        None => {}
    }
    Ok(())
}

#[cfg(windows)]
fn system() -> &'static str {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: sans paramètre ni effet
    let id = unsafe { GetUserDefaultUILanguage() };
    // les dix bits bas donnent la langue, sans le pays ; 0x0c : français
    if id & 0x3ff == 0x0c { "fr" } else { "en" }
}

#[cfg(not(windows))]
fn system() -> &'static str {
    // macOS : la langue est dans les réglages, `LANG` peut manquer ou dire autre chose
    if cfg!(target_os = "macos")
        && let Ok(o) = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLanguages"]).output()
        && let Some(l) = first_language(&String::from_utf8_lossy(&o.stdout))
    {
        return if l.starts_with("fr") { "fr" } else { "en" };
    }
    let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
    let l = var("LC_ALL").or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG")).unwrap_or_default();
    if l.starts_with("fr") { "fr" } else { "en" }
}

/// Première langue de la liste écrite par `defaults` : « ( "fr-FR", "en-FR" ) », une par ligne.
#[cfg(not(windows))]
fn first_language(t: &str) -> Option<&str> {
    t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).find(|w| !w.is_empty())
}

#[cfg(test)]
mod tests {
    use super::counted_for;
    #[cfg(not(windows))]
    use super::first_language;

    #[test]
    fn counted_text_uses_singular_for_one_and_french_zero() {
        assert_eq!(
            counted_for(false, 0, "fichier", "fichiers", "file", "files"),
            "0 fichier"
        );
        assert_eq!(
            counted_for(false, 1, "fichier", "fichiers", "file", "files"),
            "1 fichier"
        );
        assert_eq!(
            counted_for(false, 2, "fichier", "fichiers", "file", "files"),
            "2 fichiers"
        );
        assert_eq!(
            counted_for(true, 0, "fichier", "fichiers", "file", "files"),
            "0 files"
        );
        assert_eq!(
            counted_for(true, 1, "fichier", "fichiers", "file", "files"),
            "1 file"
        );
        assert_eq!(
            counted_for(true, 2, "fichier", "fichiers", "file", "files"),
            "2 files"
        );
        assert_eq!(
            counted_for(true, 100, "fichier", "fichiers", "file", "files"),
            "100 files"
        );
    }

    #[test]
    fn counted_text_uses_explicit_irregular_plural_forms() {
        assert_eq!(
            counted_for(false, 1, "journal", "journaux", "child", "children"),
            "1 journal"
        );
        assert_eq!(
            counted_for(false, 2, "journal", "journaux", "child", "children"),
            "2 journaux"
        );
        assert_eq!(
            counted_for(true, 1, "journal", "journaux", "child", "children"),
            "1 child"
        );
        assert_eq!(
            counted_for(true, 2, "journal", "journaux", "child", "children"),
            "2 children"
        );
        assert_eq!(
            counted_for(false, 100, "journal", "journaux", "child", "children"),
            "100 journaux"
        );
        assert_eq!(
            counted_for(true, 100, "journal", "journaux", "child", "children"),
            "100 children"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn langue_de_macos() {
        assert_eq!(first_language("(\n    \"fr-FR\",\n    \"en-FR\"\n)\n"), Some("fr-FR"));
        assert_eq!(first_language("(\n    en,\n    fr\n)\n"), Some("en"));
        assert_eq!(first_language("(\n)\n"), None);
    }
}
