//! Correcteur orthographique Hunspell (dictionnaire français système),
//! via bindings FFI minimaux sur la libhunspell C (`hunspell.h`).
//! Port du rôle de `hunspell` dans WorldCocoon v2.2.

use serde::Serialize;
use std::ffi::{c_char, c_int, CStr, CString};
use std::sync::Mutex;

#[derive(Serialize, Clone)]
pub struct Misspelling {
    pub word: String,
    pub start: usize,
    pub end: usize,
    pub suggestions: Vec<String>,
}

#[allow(non_camel_case_types)]
type HunspellHandle = *mut std::ffi::c_void;

#[cfg(target_os = "linux")]
extern "C" {
    fn Hunspell_create(affpath: *const c_char, dicpath: *const c_char) -> HunspellHandle;
    fn Hunspell_destroy(h: HunspellHandle);
    fn Hunspell_spell(h: HunspellHandle, word: *const c_char) -> c_int;
    fn Hunspell_suggest(h: HunspellHandle, slst: *mut *mut *mut c_char, word: *const c_char) -> c_int;
    fn Hunspell_free_list(h: HunspellHandle, slst: *mut *mut *mut c_char, n: c_int);
}

#[cfg(target_os = "linux")]
struct Speller {
    handle: HunspellHandle,
}

// Le handle C n'est utilisé que derrière le Mutex global.
#[cfg(target_os = "linux")]
unsafe impl Send for Speller {}

#[cfg(target_os = "linux")]
impl Speller {
    fn new() -> Result<Speller, String> {
        let aff = CString::new("/usr/share/hunspell/fr.aff").unwrap();
        let dic = CString::new("/usr/share/hunspell/fr.dic").unwrap();
        let handle = unsafe { Hunspell_create(aff.as_ptr(), dic.as_ptr()) };
        if handle.is_null() {
            return Err("dictionnaire hunspell introuvable (/usr/share/hunspell/fr.{aff,dic})".into());
        }
        Ok(Speller { handle })
    }

    fn spell(&self, word: &str) -> bool {
        let c = CString::new(word).unwrap_or_default();
        unsafe { Hunspell_spell(self.handle, c.as_ptr()) != 0 }
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let c = CString::new(word).unwrap_or_default();
        let mut list: *mut *mut c_char = std::ptr::null_mut();
        let n = unsafe { Hunspell_suggest(self.handle, &mut list, c.as_ptr()) };
        let mut out = Vec::new();
        if n > 0 && !list.is_null() {
            for i in 0..n as isize {
                let p = unsafe { *list.offset(i) };
                if !p.is_null() {
                    if let Ok(s) = unsafe { CStr::from_ptr(p) }.to_str() {
                        out.push(s.to_string());
                    }
                }
            }
            unsafe { Hunspell_free_list(self.handle, &mut list, n) };
        }
        out
    }
}

#[cfg(target_os = "linux")]
impl Drop for Speller {
    fn drop(&mut self) {
        unsafe { Hunspell_destroy(self.handle) };
    }
}

#[cfg(target_os = "linux")]
static SPELLER: Mutex<Option<Speller>> = Mutex::new(None);

/// Vérifie un texte brut ; retourne les fautes avec suggestions.
#[cfg(not(target_os = "linux"))]
pub fn check_text(_text: &str) -> Result<Vec<Misspelling>, String> {
    Err("Correcteur Hunspell disponible sous Linux uniquement pour l'instant (bundling Windows à venir).".into())
}

#[cfg(target_os = "linux")]
pub fn check_text(text: &str) -> Result<Vec<Misspelling>, String> {
    let mut guard = SPELLER.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        *guard = Some(Speller::new()?);
    }
    let h = guard.as_ref().unwrap();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut start = 0;
    let mut iter = text.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let is_word = c.is_alphabetic()
            || c == '\''
            || c == '’'
            || (c == '-'
                && cur.chars().last().map(|p| p.is_alphabetic()).unwrap_or(false)
                && iter.peek().map(|(_, n)| n.is_alphabetic()).unwrap_or(false));
        if is_word {
            if cur.is_empty() {
                start = i;
            }
            cur.push(c);
        } else if !cur.is_empty() {
            let word = std::mem::take(&mut cur);
            if !h.spell(&word) {
                out.push(Misspelling { suggestions: h.suggest(&word), word, start, end: i });
            }
        }
    }
    if !cur.is_empty() && !h.spell(&cur) {
        let suggestions = h.suggest(&cur);
        out.push(Misspelling { word: cur, start, end: text.len(), suggestions });
    }
    Ok(out)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn detects_french_misspelling() {
        let out = check_text("Bonjour le monde, ceci est un tessst.").unwrap();
        assert!(out.iter().any(|m| m.word == "tessst"));
        assert!(!out.iter().any(|m| m.word == "Bonjour"));
    }

    #[test]
    fn suggests_corrections() {
        let out = check_text("tessst").unwrap();
        assert_eq!(out.len(), 1);
        assert!(!out[0].suggestions.is_empty());
    }
}
