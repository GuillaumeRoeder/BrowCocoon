//! Chat IA Mistral : appel à l'API chat completions (clé fournie par l'utilisateur,
//! stockée hors du cocon, jamais dans project.json).

use serde::Serialize;
use serde_json::{json, Value};

const API_URL: &str = "https://api.mistral.ai/v1/chat/completions";
const MODEL: &str = "mistral-small-latest";

#[derive(Serialize)]
pub struct ChatReply {
    pub content: String,
}

/// Envoie la conversation à Mistral. `context` = texte du document courant (optionnel).
pub async fn chat(messages: Vec<(String, String)>, context: Option<String>, api_key: &str) -> Result<ChatReply, String> {
    if api_key.trim().is_empty() {
        return Err("Aucune clé API Mistral configurée (Projet → Clé API Mistral…).".into());
    }
    let mut msgs: Vec<Value> = Vec::new();
    msgs.push(json!({"role": "system", "content": "Tu es l'assistant d'écriture de BrowCocoon, un logiciel de rédaction de romans 100 % local. Réponds en français, de façon concise et utile pour un auteur."}));
    if let Some(ctx) = context {
        if !ctx.trim().is_empty() {
            let excerpt: String = ctx.chars().take(6000).collect();
            msgs.push(json!({"role": "system", "content": format!("Contexte (extrait du manuscrit en cours) :\n{excerpt}")}));
        }
    }
    for (role, content) in messages {
        msgs.push(json!({"role": role, "content": content}));
    }
    let body = json!({ "model": MODEL, "messages": msgs });
    let client = reqwest::Client::new();
    let resp = client
        .post(API_URL)
        .bearer_auth(api_key.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("appel API Mistral échoué : {e}"))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("API Mistral a répondu {status} : {}", &text[..text.len().min(300)]));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let content = v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    Ok(ChatReply { content })
}
