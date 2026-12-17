//! Point d'entrée Tauri de BrowCocoon : enregistre les commandes du cœur métier.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;

use core::{exporters, project, recents, storage};
use serde_json::{json, Value};
use std::path::Path;

/// Crée un nouveau cocon dans `<parent_dir>/<nom nettoyé>` avec racine « Livre » + « Première note ».
#[tauri::command]
fn create_project(parent_dir: String, name: String, language: String) -> Result<Value, String> {
    let root = Path::new(&parent_dir).join(storage::sanitize_folder_name(&name));
    let mut data = storage::create_project(&root, &name, &language)?;
    project::ensure_root(&mut data);
    let first_title = if language == "fr" { "Première note" } else { "First note" };
    project::add_node(&mut data, None, first_title);
    storage::save_project(&root, &mut data)?;
    // récents en « best effort » : un échec ne doit pas empêcher la création du projet
    let _ = recents::add_recent(root.to_str().unwrap_or_default(), &name);
    Ok(json!({ "root": root.to_string_lossy(), "data": data }))
}

/// Ouvre un cocon existant (crée la racine « Livre » si absente) et l'ajoute aux récents.
#[tauri::command]
fn open_project(path: String) -> Result<Value, String> {
    let root = Path::new(&path);
    let mut data = storage::load_project(root)
        .ok_or_else(|| format!("« {path} » n'est pas un cocon (project.json introuvable)"))?;
    project::ensure_root(&mut data);
    if let Some(name) = data.get("name").and_then(Value::as_str) {
        let _ = recents::add_recent(&path, name);
    }
    Ok(json!({ "root": path, "data": data }))
}

/// Persiste l'arbre des nodes envoyé par le frontend.
#[tauri::command]
fn save_tree(path: String, tree: Value) -> Result<(), String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    data["tree"] = tree;
    storage::save_project(root, &mut data)
}

/// Ajoute un node sous `parent_id` (racine « Livre » si null).
#[tauri::command]
fn add_node(path: String, parent_id: Option<String>, title: String) -> Result<Value, String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    let node = project::add_node(&mut data, parent_id.as_deref(), &title)
        .ok_or_else(|| "parent introuvable".to_string())?;
    storage::save_project(root, &mut data)?;
    Ok(node)
}

/// Renomme un node.
#[tauri::command]
fn rename_node(path: String, id: String, title: String) -> Result<bool, String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    let ok = project::rename_node(&mut data, &id, &title);
    storage::save_project(root, &mut data)?;
    Ok(ok)
}

/// Envoie un node à la corbeille.
#[tauri::command]
fn delete_node(path: String, id: String) -> Result<bool, String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    let ok = project::delete_node(&mut data, &id);
    storage::save_project(root, &mut data)?;
    Ok(ok)
}

/// Lit le HTML d'un document.
#[tauri::command]
fn read_document(path: String, doc_id: String) -> Result<String, String> {
    Ok(storage::read_document(Path::new(&path), &doc_id))
}

/// Écrit le HTML d'un document.
#[tauri::command]
fn write_document(path: String, doc_id: String, html: String) -> Result<(), String> {
    storage::write_document(Path::new(&path), &doc_id, &html)
}

/// Déplace un node (glisser-déposer) sous un nouveau parent, à l'index donné.
#[tauri::command]
fn move_node(path: String, id: String, new_parent_id: Option<String>, index: Option<usize>) -> Result<bool, String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    let ok = project::move_node(&mut data, &id, new_parent_id.as_deref(), index);
    storage::save_project(root, &mut data)?;
    Ok(ok)
}

/// Restaure un node de la corbeille vers la racine.
#[tauri::command]
fn restore_node(path: String, id: String) -> Result<bool, String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    let ok = project::restore_node(&mut data, &id);
    storage::save_project(root, &mut data)?;
    Ok(ok)
}

/// Recharge le dict du projet sans toucher aux récents.
#[tauri::command]
fn get_project(path: String) -> Result<Value, String> {
    recents::load_data(&path)
}

/// HTML combiné du manuscrit (export PDF par impression de la webview).
#[tauri::command]
fn manuscript_html(path: String) -> Result<String, String> {
    exporters::manuscript_html(Path::new(&path))
}

/// Exporte le manuscrit en ODT ou DOCX.
#[tauri::command]
fn export_manuscript(path: String, format: String, out_path: String) -> Result<(), String> {
    exporters::export_manuscript(Path::new(&path), &format, Path::new(&out_path))
}

/// Liste les projets récents.
#[tauri::command]
fn list_recents() -> Result<Vec<recents::Recent>, String> {
    Ok(recents::list_recents())
}

/// Retire un projet des récents.
#[tauri::command]
fn remove_recent(path: String) -> Result<(), String> {
    recents::remove_recent(&path)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            create_project,
            open_project,
            save_tree,
            add_node,
            rename_node,
            delete_node,
            read_document,
            write_document,
            move_node,
            restore_node,
            get_project,
            manuscript_html,
            export_manuscript,
            list_recents,
            remove_recent,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de BrowCocoon");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_then_open_project_roundtrip() {
        let parent = std::env::temp_dir().join(format!("browcocoon-cmd-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&parent).unwrap();
        let created = create_project(parent.to_string_lossy().to_string(), "Mon test".into(), "fr".into())
            .expect("create_project doit réussir");
        let root = created["root"].as_str().unwrap().to_string();
        assert!(std::path::Path::new(&root).join("project.json").exists());
        let opened = open_project(root.clone()).expect("open_project doit réussir");
        assert_eq!(opened["root"], root);
        let tree = opened["data"]["tree"].as_array().unwrap();
        assert_eq!(tree[0]["title"], "Livre");
        assert_eq!(tree[0]["children"][0]["title"], "Première note");
        std::fs::remove_dir_all(&parent).ok();
    }
}
