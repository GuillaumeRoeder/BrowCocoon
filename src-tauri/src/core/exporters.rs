//! Export du manuscrit : ODT et DOCX générés en Rust (zips OOXML/ODF minimaux),
//! HTML combiné pour l'export PDF (impression webview côté frontend).
//! Port de `cocoon/core/exporters.py` (version allégée : texte avec paragraphes et titres).

use super::{project, storage};
use std::fs;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

/// Convertit du HTML simple (éditeur contenteditable) en paragraphes de texte brut.
pub fn html_to_paragraphs(html: &str) -> Vec<String> {
    let mut text = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::from("<");
            while let Some(&c2) = chars.peek() {
                tag.push(c2);
                chars.next();
                if c2 == '>' {
                    break;
                }
            }
            let lower = tag.to_lowercase();
            if lower.starts_with("<br")
                || lower.starts_with("</p")
                || lower.starts_with("</div")
                || lower.starts_with("</h")
                || lower.starts_with("</li")
            {
                text.push('\n');
            }
            continue;
        }
        text.push(c);
    }
    text.lines()
        .map(|l| decode_entities(l.trim()))
        .filter(|l| !l.is_empty())
        .collect()
}

/// Décode les entités HTML les plus courantes.
pub fn decode_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Échappe le texte pour l'inclure dans du XML.
pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Collecte les documents du manuscrit : Vec de (titre, html).
pub fn manuscript_documents(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut data = storage::load_project(root)
        .ok_or_else(|| format!("« {} » n'est pas un cocon", root.display()))?;
    project::ensure_root(&mut data);
    let mut ids = Vec::new();
    if let Some(tree) = data.get("tree").and_then(|t| t.as_array()) {
        project::collect_documents(tree, &mut ids);
    }
    Ok(ids
        .into_iter()
        .map(|(title, id)| (title, storage::read_document(root, &id)))
        .collect())
}

/// Construit le HTML combiné du manuscrit (pour l'export PDF par impression).
pub fn manuscript_html(root: &Path) -> Result<String, String> {
    let docs = manuscript_documents(root)?;
    let project_name = storage::load_project(root)
        .and_then(|d| d.get("name").and_then(|n| n.as_str()).map(String::from))
        .unwrap_or_else(|| "Manuscrit".to_string());
    let mut html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body>",
        escape_xml(&project_name)
    );
    html.push_str(&format!("<h1>{}</h1>", escape_xml(&project_name)));
    for (title, doc_html) in docs {
        if !title.is_empty() {
            html.push_str(&format!("<h2>{}</h2>", escape_xml(&title)));
        }
        html.push_str(&doc_html);
    }
    html.push_str("</body></html>");
    Ok(html)
}

fn write_zip_entry<W: Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, name: &str, content: &[u8], stored: bool) -> Result<(), String> {
    let method = if stored { CompressionMethod::Stored } else { CompressionMethod::Deflated };
    let options = SimpleFileOptions::default().compression_method(method);
    zip.start_file(name, options).map_err(|e| e.to_string())?;
    zip.write_all(content).map_err(|e| e.to_string())
}

/// Génère un fichier ODT minimal (mimetype + manifest + content.xml).
pub fn export_odt(root: &Path, out: &Path) -> Result<(), String> {
    let docs = manuscript_documents(root)?;
    let mut body = String::new();
    for (title, html) in &docs {
        if !title.is_empty() {
            body.push_str(&format!(
                "<text:h text:outline-level=\"1\">{}</text:h>",
                escape_xml(title)
            ));
        }
        for para in html_to_paragraphs(html) {
            body.push_str(&format!("<text:p>{}</text:p>", escape_xml(&para)));
        }
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\"><office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>";
    let file = fs::File::create(out).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    write_zip_entry(&mut zip, "mimetype", b"application/vnd.oasis.opendocument.text", true)?;
    write_zip_entry(&mut zip, "META-INF/manifest.xml", manifest.as_bytes(), false)?;
    write_zip_entry(&mut zip, "content.xml", content.as_bytes(), false)?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Génère un fichier DOCX minimal ([Content_Types].xml + rels + word/document.xml).
pub fn export_docx(root: &Path, out: &Path) -> Result<(), String> {
    let docs = manuscript_documents(root)?;
    let mut body = String::new();
    for (title, html) in &docs {
        if !title.is_empty() {
            body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                escape_xml(title)
            ));
        }
        for para in html_to_paragraphs(html) {
            body.push_str(&format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                escape_xml(&para)
            ));
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}</w:body></w:document>"
    );
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>";
    let file = fs::File::create(out).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    write_zip_entry(&mut zip, "[Content_Types].xml", content_types.as_bytes(), false)?;
    write_zip_entry(&mut zip, "_rels/.rels", rels.as_bytes(), false)?;
    write_zip_entry(&mut zip, "word/document.xml", document.as_bytes(), false)?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Exporte le manuscrit complet dans `out` au format `odt` ou `docx`.
pub fn export_manuscript(root: &Path, format: &str, out: &Path) -> Result<(), String> {
    match format {
        "odt" => export_odt(root, out),
        "docx" => export_docx(root, out),
        other => Err(format!("format d'export inconnu : {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn tmp_root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("browcocoon-export-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn paragraphs_extraction() {
        let paras = html_to_paragraphs("<p>Bonjour <b>le</b> monde</p><p>Deuxième &amp; ligne<br>suite</p>");
        assert_eq!(paras, vec!["Bonjour le monde", "Deuxième & ligne", "suite"]);
    }

    #[test]
    fn odt_and_docx_are_valid_zips() {
        let root = tmp_root();
        let mut data = storage::create_project(&root, "Export", "fr").unwrap();
        project::ensure_root(&mut data);
        let node = project::add_node(&mut data, None, "Chapitre 1").unwrap();
        storage::save_project(&root, &mut data).unwrap();
        storage::write_document(&root, node["id"].as_str().unwrap(), "<p>Il était une fois</p>").unwrap();

        let odt = root.join("out.odt");
        let docx = root.join("out.docx");
        export_manuscript(&root, "odt", &odt).unwrap();
        export_manuscript(&root, "docx", &docx).unwrap();

        for (path, entries) in [
            (&odt, vec!["mimetype", "META-INF/manifest.xml", "content.xml"]),
            (&docx, vec!["[Content_Types].xml", "_rels/.rels", "word/document.xml"]),
        ] {
            let file = fs::File::open(path).unwrap();
            let mut zip = zip::ZipArchive::new(file).unwrap();
            for entry in entries {
                assert!(zip.by_name(entry).is_ok(), "entrée {entry} manquante dans {}", path.display());
            }
        }
        // le contenu ODT contient le titre et le paragraphe
        let file = fs::File::open(&odt).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut content = String::new();
        zip.by_name("content.xml").unwrap().read_to_string(&mut content).unwrap();
        assert!(content.contains("Chapitre 1"));
        assert!(content.contains("Il était une fois"));

        fs::remove_dir_all(&root).ok();
    }
}
