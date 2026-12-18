//! Stockage disque d'un cocon : `project.json` + `documents/<id>.html`.
//! Port de `cocoon/core/storage.py` — même format de fichiers que WorldCocoon.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const PROJECT_FILE: &str = "project.json";
pub const DOCUMENTS_DIR: &str = "documents";
pub const FORMAT_VERSION: u32 = 1;

const INVALID_FOLDER_CHARS: &str = "<>:\"/\\|?*";

/// Nettoie un nom de projet pour en faire un nom de dossier sûr.
pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if INVALID_FOLDER_CHARS.contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "Cocoon".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Chemin du fichier `project.json` à la racine du cocon.
pub fn project_file(root: &Path) -> PathBuf {
    root.join(PROJECT_FILE)
}

/// Chemin du dossier `documents/` du cocon.
pub fn documents_dir(root: &Path) -> PathBuf {
    root.join(DOCUMENTS_DIR)
}

/// Dossier temporaire unique pour les tests.
#[cfg(test)]
pub fn tmp_root() -> PathBuf {
    std::env::temp_dir().join(format!("browcocoon-test-{}", uuid::Uuid::new_v4()))
}

/// Chemin du fichier HTML d'un document.
pub fn document_path(root: &Path, doc_id: &str) -> PathBuf {
    documents_dir(root).join(format!("{doc_id}.html"))
}

/// Charge le dict du projet, ou `None` si le dossier n'est pas un cocon.
pub fn load_project(root: &Path) -> Option<Value> {
    let path = project_file(root);
    if !path.exists() {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

/// Écrit `project.json` (avec le numéro de format) à la racine du cocon.
pub fn save_project(root: &Path, data: &mut Value) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    fs::create_dir_all(documents_dir(root)).map_err(|e| e.to_string())?;
    data["format"] = json!(FORMAT_VERSION);
    let content = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    fs::write(project_file(root), content).map_err(|e| e.to_string())
}

/// Crée la structure d'un nouveau cocon et retourne le dict initial.
pub fn create_project(root: &Path, name: &str, language: &str) -> Result<Value, String> {
    let mut data = json!({
        "name": name,
        "language": language,
        "save_mode": "auto",
        "stickers": [],
        "tree": [],
        "trash": [],
        "notes": {},
        "wiki": [],
        "wiki_trash": [],
    });
    save_project(root, &mut data)?;
    Ok(data)
}

/// Lit le HTML d'un document ; chaîne vide si le fichier n'existe pas.
pub fn read_document(root: &Path, doc_id: &str) -> String {
    let path = document_path(root, doc_id);
    fs::read_to_string(path).unwrap_or_default()
}

/// Écrit le HTML d'un document sur le disque.
pub fn write_document(root: &Path, doc_id: &str, html: &str) -> Result<(), String> {
    fs::create_dir_all(documents_dir(root)).map_err(|e| e.to_string())?;
    fs::write(document_path(root, doc_id), html).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_replaces_invalid_chars() {
        assert_eq!(sanitize_folder_name("a/b:c*d"), "a_b_c_d");
        assert_eq!(sanitize_folder_name("..."), "Cocoon");
        assert_eq!(sanitize_folder_name("Mon roman"), "Mon roman");
    }

    #[test]
    fn create_then_load_roundtrip() {
        let root = tmp_root();
        let data = create_project(&root, "Test", "fr").unwrap();
        assert_eq!(data["name"], "Test");
        assert_eq!(data["format"], json!(FORMAT_VERSION));
        let loaded = load_project(&root).unwrap();
        assert_eq!(loaded["name"], "Test");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn load_project_returns_none_without_file() {
        let root = tmp_root();
        assert!(load_project(&root).is_none());
    }

    #[test]
    fn loads_worldcocoon_python_project() {
        // Exemple de project.json exactement comme l'écrit la version Python (WorldCocoon)
        let root = tmp_root();
        let py_json = json!({
            "format": 1,
            "name": "Mon roman",
            "language": "fr",
            "save_mode": "auto",
            "stickers": ["#ffeb3b"],
            "editor_warmth": 12,
            "tree": [
                {"id": "root01", "type": "node", "title": "Livre", "root": true, "sticker": null, "children": [
                    {"id": "chap01", "type": "node", "title": "Chapitre 1", "sticker": "#ffeb3b", "children": []}
                ]}
            ],
            "trash": [],
            "notes": {"chap01": ["Ancienne note"]},
            "wiki": [{"id": "w1", "type": "wiki", "title": "Lore", "content": "<p>Monde</p>", "children": []}],
            "wiki_trash": [],
            "characters": [{"id": "c1", "firstname": "Alice", "lastname": "Durand", "age": "28", "description": "Héroïne", "sticker": null}],
            "glossary": ["Aethelgard"]
        });
        fs::create_dir_all(documents_dir(&root)).unwrap();
        fs::write(project_file(&root), serde_json::to_string_pretty(&py_json).unwrap()).unwrap();
        fs::write(document_path(&root, "chap01"), "<p>Il était une fois…</p>").unwrap();

        let data = load_project(&root).expect("le cocon Python doit s'ouvrir");
        assert_eq!(data["name"], "Mon roman");
        assert_eq!(data["tree"][0]["children"][0]["title"], "Chapitre 1");
        assert_eq!(data["characters"][0]["firstname"], "Alice");
        assert_eq!(data["glossary"][0], "Aethelgard");
        assert_eq!(read_document(&root, "chap01"), "<p>Il était une fois…</p>");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn document_roundtrip() {
        let root = tmp_root();
        let mut data = create_project(&root, "Doc", "fr").unwrap();
        save_project(&root, &mut data).unwrap();
        assert_eq!(read_document(&root, "abc"), "");
        write_document(&root, "abc", "<p>Bonjour</p>").unwrap();
        assert_eq!(read_document(&root, "abc"), "<p>Bonjour</p>");
        fs::remove_dir_all(&root).ok();
    }
}
