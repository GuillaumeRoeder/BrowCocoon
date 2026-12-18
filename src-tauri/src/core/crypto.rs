//! Chiffrement AES-256-GCM d'un cocon (export/import chiffré, mot de passe + Argon2).
//! Brique de base pour la synchro cloud chiffrée de bout en bout.
//!
//! Format du fichier `.bcco` : magic "BCCO" | sel(16) | nonce(12) | texte chiffré (le cocon zippé).

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::Argon2;
use std::fs;
use std::path::Path;

const MAGIC: &[u8; 4] = b"BCCO";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

fn derive_key(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .expect("argon2");
    key
}

/// Chiffre un cocon (zippé) dans `out_path` avec le mot de passe.
pub fn export_encrypted(root: &Path, out_path: &Path, password: &str) -> Result<(), String> {
    if password.len() < 8 {
        return Err("Le mot de passe doit faire au moins 8 caractères.".into());
    }
    // zip du cocon en mémoire (hors backups/)
    let mut zip_bytes: Vec<u8> = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut zip_bytes);
        let mut zip = zip::ZipWriter::new(cursor);
        let options: zip::write::FileOptions<'static, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        super::backup::zip_dir(root, root, &mut zip, &options)?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    aes_gcm::aead::rand_core::RngCore::fill_bytes(&mut OsRng, &mut salt);
    aes_gcm::aead::rand_core::RngCore::fill_bytes(&mut OsRng, &mut nonce_bytes);
    let key = derive_key(password, &salt);
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher.encrypt(nonce, zip_bytes.as_slice()).map_err(|_| "chiffrement échoué".to_string())?;
    let mut out = Vec::with_capacity(32 + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    fs::write(out_path, out).map_err(|e| e.to_string())
}

/// Déchiffre un fichier `.bcco` et extrait le cocon dans `dest_dir`.
pub fn import_encrypted(file_path: &Path, dest_dir: &Path, password: &str) -> Result<(), String> {
    let data = fs::read(file_path).map_err(|e| e.to_string())?;
    if data.len() < 4 + SALT_LEN + NONCE_LEN || &data[..4] != MAGIC {
        return Err("Fichier .bcco invalide (mauvais format ou mot de passe ?).".into());
    }
    let salt = &data[4..4 + SALT_LEN];
    let nonce_bytes = &data[4 + SALT_LEN..4 + SALT_LEN + NONCE_LEN];
    let ciphertext = &data[4 + SALT_LEN + NONCE_LEN..];
    let key = derive_key(password, salt);
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| e.to_string())?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let plain = cipher.decrypt(nonce, ciphertext).map_err(|_| "Mot de passe incorrect ou fichier corrompu.".to_string())?;
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let cursor = std::io::Cursor::new(plain);
    let mut zip = zip::ZipArchive::new(cursor).map_err(|e| e.to_string())?;
    zip.extract(dest_dir).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::storage;
    use super::*;

    #[test]
    fn encrypted_roundtrip() {
        let root = storage::tmp_root();
        fs::create_dir_all(&root).unwrap();
        storage::write_document(&root, "doc1", "<p>secret</p>").unwrap();
        let out = root.join("export.bcco");
        export_encrypted(&root, &out, "motdepasse12345").unwrap();
        let dest = storage::tmp_root();
        import_encrypted(&out, &dest, "motdepasse12345").unwrap();
        assert_eq!(storage::read_document(&dest, "doc1"), "<p>secret</p>");
        // mauvais mot de passe
        assert!(import_encrypted(&out, &storage::tmp_root(), "mauvaismotdepasse").is_err());
        fs::remove_dir_all(&root).ok();
        fs::remove_dir_all(&dest).ok();
    }
}
