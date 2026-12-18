//! Point d'entrée Tauri de BrowCocoon : enregistre les commandes du cœur métier.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;

use core::{ai, backup, crypto, exporters, project, recents, search, spell, stats, storage};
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
/// Si `path` n'est pas un cocon mais contient un unique sous-dossier cocon, on descend dedans
/// (cas fréquent : l'utilisateur sélectionne le dossier parent créé par WorldCocoon).
#[tauri::command]
fn open_project(path: String) -> Result<Value, String> {
    let mut root = Path::new(&path).to_path_buf();
    if !root.exists() {
        let _ = recents::remove_recent(&path);
        return Err(format!(
            "« {path} » est introuvable (dossier déplacé ou supprimé). Le projet a été retiré de la liste des récents."
        ));
    }
    if storage::load_project(&root).is_none() {
        let children: Vec<_> = std::fs::read_dir(&root)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir() && storage::load_project(p).is_some())
            .collect();
        if children.len() == 1 {
            root = children.into_iter().next().unwrap();
        } else if children.len() > 1 {
            return Err(format!(
                "« {path} » contient plusieurs cocons ({}). Sélectionne le dossier du cocon lui-même (celui qui contient project.json).",
                children.iter().filter_map(|p| p.file_name()).filter_map(|n| n.to_str()).collect::<Vec<_>>().join(", ")
            ));
        } else {
            return Err(format!(
                "« {path} » n'est pas un cocon : sélectionne le dossier du projet lui-même (celui qui contient project.json, ex. <racine>/<nom du projet>)."
            ));
        }
    }
    let mut data = storage::load_project(&root)
        .ok_or_else(|| format!("« {} » n'est pas un cocon (project.json introuvable)", root.display()))?;
    project::normalize(&mut data);
    project::ensure_root(&mut data);
    if let Some(name) = data.get("name").and_then(Value::as_str) {
        let _ = recents::add_recent(&root.to_string_lossy(), name);
    }
    Ok(json!({ "root": root.to_string_lossy(), "data": data }))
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
/// Sauvegarde le document et déclenche une backup auto tous les `auto_backup_every` sauvegardes (défaut 50).
#[tauri::command]
fn write_document(path: String, doc_id: String, html: String) -> Result<(), String> {
    let root = Path::new(&path);
    storage::write_document(root, &doc_id, &html)?;
    let mut data = recents::load_data(&path)?;
    let count = data.get("save_count").and_then(Value::as_u64).unwrap_or(0) + 1;
    project::set_field(&mut data, "save_count", json!(count));
    let every = data.get("auto_backup_every").and_then(Value::as_u64).unwrap_or(50);
    if every > 0 && count % every == 0 {
        let _ = backup::create_backup(root);
    }
    storage::save_project(root, &mut data)
}

/// Vérifie l'orthographe d'un texte (hunspell FR) : liste des fautes avec suggestions.
#[tauri::command]
fn spellcheck_text(text: String) -> Result<Vec<spell::Misspelling>, String> {
    spell::check_text(&text)
}

/// Chat IA Mistral. La clé API est fournie par le frontend (stockée hors du cocon).
#[tauri::command]
async fn ai_chat(messages: Vec<(String, String)>, context: Option<String>, api_key: String) -> Result<ai::ChatReply, String> {
    ai::chat(messages, context, &api_key).await
}

/// Clé API Mistral stockée localement (hors cocon).
#[tauri::command]
fn get_ai_key() -> Result<String, String> {
    let file = recents::config_dir().join("mistral_api_key.txt");
    Ok(std::fs::read_to_string(file).unwrap_or_default().trim().to_string())
}

#[tauri::command]
fn set_ai_key(key: String) -> Result<(), String> {
    std::fs::create_dir_all(recents::config_dir()).map_err(|e| e.to_string())?;
    std::fs::write(recents::config_dir().join("mistral_api_key.txt"), key).map_err(|e| e.to_string())
}

/// Exporte le cocon chiffré (AES-256-GCM, mot de passe) vers un fichier .bcco.
#[tauri::command]
fn export_encrypted(path: String, out_path: String, password: String) -> Result<(), String> {
    crypto::export_encrypted(Path::new(&path), Path::new(&out_path), &password)
}

/// Importe un cocon chiffré (.bcco) dans `dest_dir`.
#[tauri::command]
fn import_encrypted(file_path: String, dest_dir: String, password: String) -> Result<(), String> {
    crypto::import_encrypted(Path::new(&file_path), Path::new(&dest_dir), &password)
}

/// Crée une sauvegarde manuelle du cocon.
#[tauri::command]
fn create_backup(path: String) -> Result<String, String> {
    backup::create_backup(Path::new(&path))
}

/// Liste les backups du cocon (nom, taille), plus récent d'abord.
#[tauri::command]
fn list_backups(path: String) -> Result<Vec<(String, u64)>, String> {
    backup::list_backups(Path::new(&path))
}

/// Restaure un backup dans le cocon (écrase les fichiers actuels).
#[tauri::command]
fn restore_backup(path: String, name: String) -> Result<(), String> {
    backup::restore_backup(Path::new(&path), &name)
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
        .plugin(tauri_plugin_process::init())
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
            search_project,
            replace_in_project,
            get_stats,
            record_stats_snapshot,
            set_project_field,
            get_theme,
            set_theme,
            list_recents,
            remove_recent,
            delete_project,
            spellcheck_text,
            ai_chat,
            get_ai_key,
            set_ai_key,
            export_encrypted,
            import_encrypted,
            create_backup,
            list_backups,
            restore_backup,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de BrowCocoon");
}

/// Retire un projet de la liste des récents ; supprime le dossier du disque uniquement s'il contient
/// bien un project.json (sinon le dossier était déjà déplacé/supprimé : on nettoie juste le récent).
#[tauri::command]
fn delete_project(path: String) -> Result<String, String> {
    let root = Path::new(&path);
    let _ = recents::remove_recent(&path);
    if storage::load_project(root).is_none() {
        return Ok(format!("« {path} » ne contient plus de cocon : retiré de la liste des récents (dossier inchangé)."));
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    Ok(format!("Projet « {path} » supprimé du disque et des récents."))
}

/// Recherche dans tout le projet : liste des nodes avec nombre d'occurrences et extrait.
#[tauri::command]
fn search_project(path: String, query: String, case_sensitive: bool) -> Result<Vec<search::SearchHit>, String> {
    let root = Path::new(&path);
    let data = recents::load_data(&path)?;
    let tree = data.get("tree").cloned().unwrap_or(Value::Array(vec![]));
    let tree_ref = tree.as_array().cloned().unwrap_or_default();
    Ok(search::search_project(
        &tree_ref,
        &|id| storage::read_document(root, id),
        &stats::html_to_text,
        &query,
        case_sensitive,
    ))
}

/// Remplace dans tous les documents du projet. Retourne le nombre total de remplacements.
#[tauri::command]
fn replace_in_project(path: String, query: String, replacement: String, case_sensitive: bool) -> Result<usize, String> {
    let root = Path::new(&path);
    let data = recents::load_data(&path)?;
    let mut ids = Vec::new();
    if let Some(tree) = data.get("tree").and_then(Value::as_array) {
        project::collect_documents(tree, &mut ids);
    }
    let mut total = 0;
    for (_title, id) in ids {
        let html = storage::read_document(root, &id);
        let (new_html, n) = search::replace_in_html(&html, &query, &replacement, case_sensitive);
        if n > 0 {
            storage::write_document(root, &id, &new_html)?;
            total += n;
        }
    }
    Ok(total)
}

/// Statistiques d'un document (doc_id) ou du projet entier (None).
#[tauri::command]
fn get_stats(path: String, doc_id: Option<String>) -> Result<stats::Stats, String> {
    let root = Path::new(&path);
    let text = match doc_id {
        Some(id) => stats::html_to_text(&storage::read_document(root, &id)),
        None => {
            let data = recents::load_data(&path)?;
            let mut ids = Vec::new();
            if let Some(tree) = data.get("tree").and_then(Value::as_array) {
                project::collect_documents(tree, &mut ids);
            }
            ids.iter()
                .map(|(_t, id)| stats::html_to_text(&storage::read_document(root, id)))
                .collect::<Vec<_>>()
                .join("\n")
        }
    };
    Ok(stats::compute_stats(&text))
}

/// Enregistre un snapshot de stats dans stats.json (au plus un par minute).
#[tauri::command]
fn record_stats_snapshot(path: String) -> Result<(), String> {
    let root = Path::new(&path);
    let data = recents::load_data(&path)?;
    let mut ids = Vec::new();
    if let Some(tree) = data.get("tree").and_then(Value::as_array) {
        project::collect_documents(tree, &mut ids);
    }
    let text = ids
        .iter()
        .map(|(_t, id)| stats::html_to_text(&storage::read_document(root, id)))
        .collect::<Vec<_>>()
        .join("\n");
    let s = stats::compute_stats(&text);
    stats::append_snapshot(root, &s)
}

/// Met à jour un champ du projet (characters, glossary, wiki, editor_warmth, editor_warmth_color, save_mode…).
#[tauri::command]
fn set_project_field(path: String, key: String, value: Value) -> Result<(), String> {
    let root = Path::new(&path);
    let mut data = recents::load_data(&path)?;
    project::set_field(&mut data, &key, value);
    storage::save_project(root, &mut data)
}

/// Thème global de l'interface (persisté hors du cocon).
#[tauri::command]
fn get_theme() -> Result<String, String> {
    let file = recents::config_dir().join("theme.txt");
    Ok(fs_read(&file).unwrap_or_else(|| "clair".to_string()))
}

#[tauri::command]
fn set_theme(theme: String) -> Result<(), String> {
    std::fs::create_dir_all(recents::config_dir()).map_err(|e| e.to_string())?;
    std::fs::write(recents::config_dir().join("theme.txt"), theme).map_err(|e| e.to_string())
}

fn fs_read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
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
