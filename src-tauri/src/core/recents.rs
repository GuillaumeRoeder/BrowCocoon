//! Liste des projets récents, stockée hors du cocon dans la config utilisateur.
//! Port de `cocoon/core/recents.py`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Recent {
    pub path: String,
    pub name: String,
}

/// Dossier de config de BrowCocoon (`~/.config/browcocoon` ou `%APPDATA%\browcocoon`).
pub fn config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("browcocoon")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join("browcocoon")
    } else {
        PathBuf::from(".")
    }
}

fn recents_file() -> PathBuf {
    config_dir().join("recents.json")
}

/// Lit la liste des récents (la plus récente en premier).
pub fn list_recents() -> Vec<Recent> {
    let content = fs::read_to_string(recents_file()).unwrap_or_default();
    serde_json::from_str(&content).unwrap_or_default()
}

fn write_recents(recents: &[Recent]) -> Result<(), String> {
    fs::create_dir_all(config_dir()).map_err(|e| e.to_string())?;
    let content = serde_json::to_string_pretty(recents).map_err(|e| e.to_string())?;
    fs::write(recents_file(), content).map_err(|e| e.to_string())
}

/// Ajoute un projet en tête des récents (doublons retirés).
pub fn add_recent(path: &str, name: &str) -> Result<(), String> {
    let mut recents = list_recents();
    recents.retain(|r| r.path != path);
    recents.insert(0, Recent { path: path.to_string(), name: name.to_string() });
    recents.truncate(10);
    write_recents(&recents)
}

/// Retire un projet des récents.
pub fn remove_recent(path: &str) -> Result<(), String> {
    let mut recents = list_recents();
    recents.retain(|r| r.path != path);
    write_recents(&recents)
}

/// Charge le dict du projet d'un chemin de cocon (helper pour les commandes).
pub fn load_data(root: &str) -> Result<Value, String> {
    let path = PathBuf::from(root);
    crate::core::storage::load_project(&path)
        .ok_or_else(|| format!("« {root} » n'est pas un cocon (project.json introuvable)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_struct_serializes() {
        let r = Recent { path: "/tmp/x".into(), name: "X".into() };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["path"], "/tmp/x");
    }
}
