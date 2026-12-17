//! Statistiques de complexité de l'écriture + historique `stats.json` dans le cocon.
//! Port de `cocoon/core/stats.py` (Flesch adapté au français).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub const STATS_FILE: &str = "stats.json";
const MIN_SNAPSHOT_INTERVAL_SECONDS: u64 = 60;
const MAX_HISTORY: usize = 500;

const VOWELS: &str = "aeiouyàâäéèêëîïôöùûüÿœæ";

/// Convertit un fragment HTML en texte brut.
pub fn html_to_text(html: &str) -> String {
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
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Compte les syllabes d'un mot français (groupes de voyelles, « e » muet final et « -ent » ignorés).
pub fn count_syllables_fr(word: &str) -> usize {
    let w: String = word
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect();
    let w = w
        .chars()
        .filter(|c| VOWELS.contains(*c) || c.is_ascii_alphabetic())
        .collect::<String>();
    if w.is_empty() {
        return 0;
    }
    let mut groups = 0;
    let mut prev_vowel = false;
    for ch in w.chars() {
        let is_vowel = VOWELS.contains(ch);
        if is_vowel && !prev_vowel {
            groups += 1;
        }
        prev_vowel = is_vowel;
    }
    let mut g = groups;
    if g > 1 && w.ends_with('e') {
        g -= 1;
    }
    if g > 1 && w.ends_with("ent") {
        g -= 1;
    }
    g.max(1)
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Stats {
    pub words: usize,
    pub chars: usize,
    pub sentences: usize,
    pub avg_sentence_len: f64,
    pub lexical_richness: f64,
    pub flesch_fr: f64,
    pub dialogue_ratio: f64,
}

/// Calcule les statistiques d'un texte brut.
pub fn compute_stats(text: &str) -> Stats {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .collect();
    let n_words = words.len();
    let n_chars = text.chars().count();
    let sentences: Vec<&str> = text
        .split(['.', '!', '?', '…'])
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().any(|c| c.is_alphanumeric()))
        .collect();
    let n_sent = sentences.len().max(1);
    let syllables: usize = words.iter().map(|w| count_syllables_fr(w)).sum();
    let unique: std::collections::HashSet<String> =
        words.iter().map(|w| w.to_lowercase()).collect();
    let dialogue_segments = text
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("— ") || t.starts_with("- ") || t.contains('«') || t.contains('»')
        })
        .count();
    Stats {
        words: n_words,
        chars: n_chars,
        sentences: n_sent,
        avg_sentence_len: if n_words > 0 { n_words as f64 / n_sent as f64 } else { 0.0 },
        lexical_richness: if n_words > 0 { unique.len() as f64 / n_words as f64 } else { 0.0 },
        flesch_fr: if n_words > 0 {
            let f = 207.0 - 1.015 * (n_words as f64 / n_sent as f64) - 84.6 * (syllables as f64 / n_words as f64);
            f.clamp(0.0, 100.0)
        } else {
            0.0
        },
        dialogue_ratio: dialogue_segments as f64 / n_sent as f64,
    }
}

/// Ajoute un snapshot horodaté dans `stats.json` (au plus un par minute, 500 max).
pub fn append_snapshot(root: &Path, stats: &Stats) -> Result<(), String> {
    let file = root.join(STATS_FILE);
    let mut history: Vec<Value> = fs::read_to_string(&file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let recent = history
        .last()
        .and_then(|h| h["ts"].as_u64())
        .map(|ts| now - ts < MIN_SNAPSHOT_INTERVAL_SECONDS)
        .unwrap_or(false);
    if !recent {
        history.push(json!({
            "ts": now,
            "words": stats.words,
            "chars": stats.chars,
            "flesch_fr": stats.flesch_fr,
        }));
        if history.len() > MAX_HISTORY {
            history = history[history.len() - MAX_HISTORY..].to_vec();
        }
        let content = serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?;
        fs::write(&file, content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_to_text_strips_tags() {
        assert_eq!(html_to_text("<p>Bonjour <b>le</b> monde</p><p>Deuxième</p>"), "Bonjour le monde\nDeuxième");
    }

    #[test]
    fn syllables_fr_basics() {
        assert_eq!(count_syllables_fr("chat"), 1);
        assert_eq!(count_syllables_fr("maison"), 2);
        assert_eq!(count_syllables_fr("parlent"), 1); // -ent muet
    }

    #[test]
    fn stats_computation() {
        let s = compute_stats("Il était une fois. Un petit chat noir.");
        assert_eq!(s.words, 8);
        assert_eq!(s.sentences, 2);
        assert!(s.flesch_fr > 0.0 && s.flesch_fr <= 100.0);
        assert!(s.lexical_richness > 0.0 && s.lexical_richness <= 1.0);
    }
}
