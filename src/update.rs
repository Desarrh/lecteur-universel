//! Mise à jour automatique depuis les releases GitHub, par le socle (`socle::update`) :
//! au plus une fois par 24 h, en arrière-plan, `curl.exe` interroge l'API GitHub ; si la version
//! est plus récente, bandeau « Installer » ; l'exe en cours est renommé `.old`, le nouveau prend
//! sa place, puis relance avec `--apres-maj`. Le `.old` est supprimé au démarrage suivant.


pub use socle::update::{Release, cleanup_old};

pub const REPO: &str = "Desarrh/viewer";

pub fn updater() -> socle::update::Updater {
    socle::update::Updater { repo: REPO, current: env!("CARGO_PKG_VERSION"), asset_suffix: "windows-x64.zip", exe_name: Some("Viewer.exe") }
}

pub fn check() -> Result<Option<Release>, String> {
    updater().check()
}

// L'installation (téléchargement, remplacement, essai, relance vérifiée) est faite par
// `socle::update::Installation`, qui affiche aussi le bandeau d'avancement et les erreurs.
