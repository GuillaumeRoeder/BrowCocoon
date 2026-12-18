//! Backups du cocon : archive ZIP horodatée dans `<cocon>/backups/`, avec rétention.
//! Port du mécanisme `auto_backup_every` / `auto_backup_max` de WorldCocoon.

use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const BACKUPS_DIR: &str = "backups";
pub const DEFAULT_MAX_BACKUPS: usize = 10;

fn backups_dir(root: &Path) -> PathBuf {
    root.join(BACKUPS_DIR)
}

/// Crée une archive ZIP du cocon (hors dossier backups/) dans `backups/`.
/// Retourne le nom du fichier créé.
pub fn create_backup(root: &Path) -> Result<String, String> {
    let dir = backups_dir(root);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let name = format!("backup_{stamp}.zip");
    let file_path = dir.join(&name);
    let file = fs::File::create(&file_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options: zip::write::FileOptions<'static, ()> =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip_dir(root, root, &mut zip, &options)?;
    zip.finish().map_err(|e| e.to_string())?;
    prune(root, max_backups(root));
    Ok(name)
}

fn max_backups(root: &Path) -> usize {
    let data = super::storage::load_project(root).unwrap_or(Value::Null);
    data.get("auto_backup_max").and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(DEFAULT_MAX_BACKUPS)
}

pub fn zip_dir<W: std::io::Write + std::io::Seek>(
    root: &Path,
    dir: &Path,
    zip: &mut zip::ZipWriter<W>,
    options: &zip::write::FileOptions<'static, ()>,
) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let rel = path.strip_prefix(root).map_err(|e| e.to_string())?;
        if rel.starts_with(BACKUPS_DIR) {
            continue;
        }
        let name = rel.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            zip.add_directory(name.clone() + "/", *options).map_err(|e| e.to_string())?;
            zip_dir(root, &path, zip, options)?;
        } else {
            zip.start_file(name, *options).map_err(|e| e.to_string())?;
            let mut f = fs::File::open(&path).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Supprime les backups les plus anciens au-delà de `max`.
fn prune(root: &Path, max: usize) {
    if let Ok(entries) = fs::read_dir(backups_dir(root)) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map(|e| e == "zip").unwrap_or(false))
            .collect();
        files.sort();
        while files.len() > max {
            let oldest = files.remove(0);
            fs::remove_file(oldest).ok();
        }
    }
}

/// Liste les backups disponibles (nom + taille), du plus récent au plus ancien.
pub fn list_backups(root: &Path) -> Result<Vec<(String, u64)>, String> {
    let dir = backups_dir(root);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out: Vec<(String, u64)> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "zip").unwrap_or(false))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()).map(|n| {
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            (n, size)
        }))
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(out)
}

/// Restaure un backup : le contenu du ZIP est extrait dans le cocon (écrase les fichiers existants).
pub fn restore_backup(root: &Path, name: &str) -> Result<(), String> {
    if !name.ends_with(".zip") || name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err("nom de backup invalide".into());
    }
    let file_path = backups_dir(root).join(name);
    let file = fs::File::open(&file_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.name().contains("..") {
            return Err("archive invalide".into());
        }
        let out_path = root.join(entry.name());
        if entry.name().ends_with('/') {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::storage;
    use super::*;
    use serde_json::json;

    #[test]
    fn backup_then_restore() {
        let root = storage::tmp_root();
        storage::write_document(&root, "doc1", "<p>contenu test</p>").unwrap();
        let name = create_backup(&root).unwrap();
        assert!(backups_dir(&root).join(&name).exists());
        // modifie puis restaure
        storage::write_document(&root, "doc1", "<p>modifié</p>").unwrap();
        restore_backup(&root, &name).unwrap();
        assert_eq!(storage::read_document(&root, "doc1"), "<p>contenu test</p>");
        let backups = list_backups(&root).unwrap();
        assert_eq!(backups.len(), 1);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn prune_keeps_max() {
        let root = storage::tmp_root();
        fs::create_dir_all(&root).unwrap();
        fs::write(storage::project_file(&root), json!({"name":"t","auto_backup_max":2}).to_string()).unwrap();
        for _ in 0..4 {
            create_backup(&root).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1100));
        }
        assert!(list_backups(&root).unwrap().len() <= 2);
        fs::remove_dir_all(&root).ok();
    }
}
