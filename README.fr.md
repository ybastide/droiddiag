[English](README.md)

# droiddiag — diagnostic et débloat réversible d'un téléphone Android

Trie les applis d'un téléphone Android avec un avis en français, enlève celles dont on ne veut pas en pouvant
revenir en arrière, et installe des APK par lot. Le téléphone est branché en USB et piloté par `adb`, sans root.
Fonctionne sous Linux, Windows et macOS ; essayé surtout sur des Xiaomi.

En français ou en anglais : la langue suit celle du système, et se change dans Paramètres ou avec `--lang fr|en`.

| crate           | rôle                                                                 |
|-----------------|----------------------------------------------------------------------|
| `droiddiag`     | bibliothèque sans interface, et la commande `droiddiag`               |
| `droiddiag-gui` | fenêtre (egui)                                                       |

## Principe de sûreté

- **Lire ne modifie rien.** Les commandes qui modifient sont dans `action.rs` (`pm disable-user`, `pm uninstall`,
  `pm enable`, `cmd package install-existing`), `apk.rs` et `install.rs` (`adb install`, et
  `adb push` vers `Download`).
- **Réversible par défaut.** Une appli du système se remet sans APK. L'APK d'une appli ordinaire est copié sur
  l'ordinateur et vérifié (SHA-256) avant le retrait ; sans copie sûre, elle reste en place, sauf demande expresse.
  Les données sont gardées, sauf demande expresse.
- **Remise refusée par le téléphone** (Xiaomi sans « Installer via USB ») : la copie peut être déposée et vérifiée dans
  ses téléchargements, pour l'installer à la main (`--send-apk`, ou le bouton de la fenêtre).
- **Installation par lot** : pour chaque APK, la version et l'empreinte du certificat sont lues sur l'ordinateur et
  comparées à l'appli en place. L'outil prévient (signature différente, version plus ancienne, mauvais processeur…) et
  laisse choisir. Une nouvelle appli peut être retirée ensuite, une mise à jour ne s'annule pas.
- **Rien n'est coché d'office**, et rien ne part sans aperçu ni confirmation.
- **Journal écrit avant chaque action** : une coupure ne laisse rien d'inconnu.
- **L'état réel fait foi**, pas la réponse de `pm`, qui peut échouer sans erreur.
- **L'outil prévient, l'utilisateur décide.** Chaque appli en service peut être enlevée, avec un avertissement s'il
  y a un risque. Les plus dangereuses (indispensables, risque de boucle au démarrage, clavier ou lanceur en service)
  se déverrouillent une par une en retapant leur nom, et s'appliquent seules.
- **Les lots restent prudents** : seuls des paquets relus, jamais une appli à risque ou gardée.

## Fichiers

Un dossier par téléphone, par exemple `ruby-1a2b/`, rangé dans le premier qui convient :

1. `--dir` ;
2. le dossier du programme s'il est inscriptible et hors des dossiers système (version portable) ;
3. `~/.config/droiddiag`, ou `%APPDATA%\droiddiag` sous Windows (version installée).

Les emplacements de la 0.4 (`droiddiag-data` à côté du programme, `~/droiddiag`) sont encore reconnus.

- `choix.txt` : applis à garder. À défaut, `choix-MODELE.txt` posé à côté des dossiers.
- `rapport-001.txt`, `002`… : jamais écrasés.
- `etat-DATE.txt` : état complet avant chaque opération, relisible avec `--file`.
- `journal-DATE.txt` : ce qui a été fait, pour `--undo`. Se purge dans Paramètres ou avec `--purge-logs`.
- `apk/PAQUET/` : copie de l'APK des applis ordinaires retirées.
- `droiddiag-liste.txt`, dans un dossier d'APK : la sélection à installer, à rejouer sur un autre téléphone.
- `memo.txt` : ce qu'une purge ne doit pas faire oublier.
- `reglages.conf` : langue et disposition de la fenêtre.

**Sur une clé sans stockage permanent, ce dossier disparaît au redémarrage** : utiliser
`--dir` ou la version portable. Sans journal,
les applis peuvent toujours être remises une par une, depuis le groupe « Désactivées ou retirées ».

## Commande

    droiddiag                         rapport, ne modifie rien
    droiddiag --apply lot1 --dry-run
    droiddiag --apply lot1            désactive, ou retire si le téléphone l'impose
    droiddiag --undo                  annule la dernière opération
    droiddiag --send-apk PAQUET       dépose l'APK sauvegardé sur le téléphone
    droiddiag --install DOSSIER       installe les APK d'un dossier, compare d'abord
    droiddiag --help

## Installer

`adb` est nécessaire, et n'est pas fourni :

| système       | adb                                             | droiddiag, depuis la page Releases                   |
|---------------|-------------------------------------------------|------------------------------------------------------|
| Windows       | `winget install Google.PlatformTools`           | les deux `.exe`, rien à installer                    |
| Debian/Ubuntu | installé avec les paquets                       | `sudo apt install ./droiddiag*.deb`                  |
| macOS         | `brew install --cask android-platform-tools`    | `tar xzf droiddiag-*-macos.tar.gz` (Intel et Apple)  |

Les programmes ne sont pas signés. Sur macOS, si le système les bloque après un téléchargement :
`xattr -d com.apple.quarantine droiddiag droiddiag-gui`.

## Compiler, tester

    cargo build --release
    cargo test                        faux téléphone : droiddiag/tests/faux-adb.sh

GitHub compile et essaie chaque changement (`.github/workflows/build.yml`). Une étiquette `v1.2.3`, égale à la version
des deux `Cargo.toml`, prépare aussi un brouillon de Release avec tous les fichiers.

`adb` est cherché à côté du programme, puis dans le système. Sous Linux, le
paquet `android-sdk-platform-tools-common` donne l'accès USB sans root.

## Données

- `droiddiag/data/avis_fr.txt` : avis et raisons en français, à compléter (`paquet|avis|raison`).
- `droiddiag/data/avis_en.txt` : les mêmes raisons en anglais (`paquet|raison`). Un test vérifie qu'il n'en manque pas.
- Les textes du programme sont écrits dans les deux langues au même endroit, avec `fr_en` et `tr!` (`lang.rs`).
- `droiddiag/data/uad_lists.json` : liste d'Universal Android Debloater Next Generation, GPL-3,
  https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation.
  Mise à jour sur demande : Paramètres ou `--update-uad`. La liste téléchargée est vérifiée puis
  gardée avec les données ; sans internet, celle du programme sert toujours. En changeant ce fichier, changer
  aussi la date `BUILTIN` dans `uad.rs`.

## Licence

Copyright (C) 2026 Steph. Code sous GPL-3.0-or-later. Le programme contient la liste d'UAD-NG, sous GPL-3.0 :
l'ensemble se distribue donc sous GPL version 3 (`LICENSE`). Bibliothèques et polices : `LICENCES-TIERCES.txt`,
refait par `python3 outils/licences.py`.

`adb` n'est pas inclus. Projet indépendant, sans lien avec Google, Xiaomi ni UAD-NG. Fourni sans garantie :
retirer des applis du système comporte un risque, sauvegarder le téléphone avant.
