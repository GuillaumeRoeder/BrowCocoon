//! Recherche et remplacement dans le projet (texte brut, hors balises HTML).
//! Port de `cocoon/core/search.py`.

use super::project;
use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct SearchHit {
    pub node_title: String,
    pub node_id: String,
    pub count: usize,
    pub excerpt: String,
}

/// Positions (en octets) des occurrences de `query` dans `text`.
pub fn find_positions(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let hay = if case_sensitive { text.to_string() } else { text.to_lowercase() };
    let needle = if case_sensitive { query.to_string() } else { query.to_lowercase() };
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(pos) = hay[start..].find(&needle) {
        let abs = start + pos;
        out.push((abs, abs + needle.len()));
        start = abs + needle.len().max(1);
    }
    out
}

/// Extrait un aperçu autour de [start, end[.
pub fn excerpt_around(text: &str, start: usize, end: usize, radius: usize) -> String {
    let s = start.saturating_sub(radius);
    let e = (end + radius).min(text.len());
    let mut ex = text[s..e].split_whitespace().collect::<Vec<_>>().join(" ");
    if s > 0 {
        ex = format!("…{ex}");
    }
    if e < text.len() {
        ex = format!("{ex}…");
    }
    ex
}

/// Remplace les occurrences de `query` dans le HTML en ignorant le contenu des balises.
/// Retourne (nouveau_html, nombre de remplacements).
pub fn replace_in_html(html: &str, query: &str, replacement: &str, case_sensitive: bool) -> (String, usize) {
    if query.is_empty() {
        return (html.to_string(), 0);
    }
    let mut out = String::with_capacity(html.len());
    let mut count = 0;
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        let (text, after) = rest.split_at(lt);
        let gt = after.find('>').map(|i| i + 1).unwrap_or(after.len());
        let (tag, tail) = after.split_at(gt);
        // remplace dans le segment texte
        if case_sensitive {
            out.push_str(&text.replace(query, replacement));
            count += text.matches(query).count();
        } else {
            let lower_text = text.to_lowercase();
            let needle = query.to_lowercase();
            let mut last = 0;
            for m in lower_text.match_indices(&needle) {
                out.push_str(&text[last..m.0]);
                out.push_str(replacement);
                last = m.0 + m.1.len();
                count += 1;
            }
            out.push_str(&text[last..]);
        }
        out.push_str(tag);
        rest = tail;
    }
    out.push_str(rest);
    (out, count)
}

/// Recherche dans tous les documents du manuscrit. Retourne les hits par node.
pub fn search_project(
    tree: &[serde_json::Value],
    read_doc: &dyn Fn(&str) -> String,
    html_to_text: &dyn Fn(&str) -> String,
    query: &str,
    case_sensitive: bool,
) -> Vec<SearchHit> {
    let mut docs = Vec::new();
    project::collect_documents(tree, &mut docs);
    let mut hits = Vec::new();
    for (title, id) in docs {
        let text = html_to_text(&read_doc(&id));
        let positions = find_positions(&text, query, case_sensitive);
        if !positions.is_empty() {
            let excerpt = positions
                .first()
                .map(|(s, e)| excerpt_around(&text, *s, *e, 40))
                .unwrap_or_default();
            hits.push(SearchHit { node_title: title, node_id: id, count: positions.len(), excerpt });
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_case_insensitive() {
        let p = find_positions("Bonjour bonjour BONJOUR", "bonjour", false);
        assert_eq!(p.len(), 3);
        let p = find_positions("Bonjour bonjour", "bonjour", true);
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn replace_preserves_tags() {
        let (out, n) = replace_in_html("<p>chat <b>chien</b> chat</p>", "chat", "chien", false);
        assert_eq!(n, 2);
        assert_eq!(out, "<p>chien <b>chien</b> chien</p>");
    }
}
