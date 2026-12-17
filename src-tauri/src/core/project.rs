//! Modèle du projet : arborescence de nodes, racine « Livre », corbeille.
//! Port des parties cœur de `cocoon/core/project.py`.

use serde_json::{json, Value};

/// Génère un identifiant court (12 caractères hexadécimaux) pour un node.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

/// Titre du node racine selon la langue (« Livre » en FR, « Book » sinon).
pub fn root_title(language: &str) -> &'static str {
    if language == "fr" {
        "Livre"
    } else {
        "Book"
    }
}

/// Crée le dict du node racine « Livre » (root = true).
pub fn new_root_node(language: &str) -> Value {
    json!({
        "id": new_id(),
        "type": "node",
        "title": root_title(language),
        "root": true,
        "sticker": null,
        "children": [],
    })
}

/// Crée un node éditable standard.
pub fn new_node(title: &str) -> Value {
    json!({
        "id": new_id(),
        "type": "node",
        "title": title,
        "sticker": null,
        "children": [],
    })
}

/// Retourne l'id du node racine, en le créant si absent (les nodes existants passent dessous).
pub fn ensure_root(data: &mut Value) -> String {
    let language = data["language"].as_str().unwrap_or("fr").to_string();
    let tree = data.as_object_mut().expect("project.json doit être un objet");
    let nodes = tree.entry("tree").or_insert(Value::Array(vec![]));
    let arr = nodes.as_array_mut().expect("tree doit être un tableau");
    if let Some(root) = arr.iter().find(|n| n.get("root").and_then(Value::as_bool).unwrap_or(false)) {
        return root["id"].as_str().unwrap_or_default().to_string();
    }
    let mut root = new_root_node(&language);
    root["children"] = Value::Array(std::mem::take(arr));
    let id = root["id"].as_str().unwrap().to_string();
    arr.push(root);
    id
}

/// Recherche un node par id dans l'arbre (retourne une référence mutable).
pub fn find_node_mut<'a>(tree: &'a mut [Value], id: &str) -> Option<&'a mut Value> {
    for node in tree.iter_mut() {
        if node.get("id").and_then(Value::as_str) == Some(id) {
            return Some(node);
        }
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            if let Some(found) = find_node_mut(children, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Recherche un node par id (lecture seule).
#[allow(dead_code)]
pub fn find_node<'a>(tree: &'a [Value], id: &str) -> Option<&'a Value> {
    for node in tree {
        if node.get("id").and_then(Value::as_str) == Some(id) {
            return Some(node);
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            if let Some(found) = find_node(children, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Ajoute un node sous le parent donné (la racine si `None`) et le retourne.
pub fn add_node(data: &mut Value, parent_id: Option<&str>, title: &str) -> Option<Value> {
    let root_id = ensure_root(data);
    let parent = parent_id.unwrap_or(&root_id);
    let node = new_node(title);
    let tree = data.get_mut("tree")?.as_array_mut()?;
    let target = find_node_mut(tree, parent)?;
    target
        .as_object_mut()?
        .entry("children")
        .or_insert(Value::Array(vec![]))
        .as_array_mut()?
        .push(node.clone());
    Some(node)
}

/// Renomme un node. Retourne true si trouvé.
pub fn rename_node(data: &mut Value, id: &str, title: &str) -> bool {
    let tree = match data.get_mut("tree").and_then(Value::as_array_mut) {
        Some(t) => t,
        None => return false,
    };
    match find_node_mut(tree, id) {
        Some(node) => {
            node["title"] = json!(title);
            true
        }
        None => false,
    }
}

/// Envoie un node (et son sous-arbre) à la corbeille. Retourne true si trouvé.
pub fn delete_node(data: &mut Value, id: &str) -> bool {
    let tree = match data.get_mut("tree").and_then(Value::as_array_mut) {
        Some(t) => t,
        None => return false,
    };
    if let Some(pos) = tree.iter().position(|n| n.get("id").and_then(Value::as_str) == Some(id)) {
        let node = tree.remove(pos);
        data.as_object_mut()
            .expect("project.json doit être un objet")
            .entry("trash")
            .or_insert(Value::Array(vec![]))
            .as_array_mut()
            .expect("trash doit être un tableau")
            .push(node);
        return true;
    }
    for node in tree.iter_mut() {
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            if let Some(pos) = children.iter().position(|n| n.get("id").and_then(Value::as_str) == Some(id)) {
                let removed = children.remove(pos);
                data.as_object_mut()
                    .expect("project.json doit être un objet")
                    .entry("trash")
                    .or_insert(Value::Array(vec![]))
                    .as_array_mut()
                    .expect("trash doit être un tableau")
                    .push(removed);
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({
            "name": "Test",
            "language": "fr",
            "tree": [],
            "trash": [],
        })
    }

    #[test]
    fn ensure_root_creates_livre() {
        let mut data = sample();
        let id = ensure_root(&mut data);
        let tree = data["tree"].as_array().unwrap();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0]["title"], "Livre");
        assert_eq!(tree[0]["id"], json!(id));
        assert_eq!(tree[0]["root"], json!(true));
    }

    #[test]
    fn add_node_under_root_by_default() {
        let mut data = sample();
        let node = add_node(&mut data, None, "Chapitre 1").unwrap();
        let tree = data["tree"].as_array().unwrap();
        assert_eq!(tree[0]["children"].as_array().unwrap().len(), 1);
        assert_eq!(tree[0]["children"][0]["title"], "Chapitre 1");
        assert_eq!(tree[0]["children"][0]["id"], node["id"]);
    }

    #[test]
    fn add_node_nested_and_rename() {
        let mut data = sample();
        let parent = add_node(&mut data, None, "Partie").unwrap();
        let child = add_node(&mut data, Some(parent["id"].as_str().unwrap()), "Scène").unwrap();
        assert!(rename_node(&mut data, child["id"].as_str().unwrap(), "Scène 1"));
        let tree = data["tree"].as_array().unwrap();
        assert_eq!(tree[0]["children"][0]["children"][0]["title"], "Scène 1");
    }

    #[test]
    fn delete_moves_to_trash() {
        let mut data = sample();
        let node = add_node(&mut data, None, "À jeter").unwrap();
        assert!(delete_node(&mut data, node["id"].as_str().unwrap()));
        let tree = data["tree"].as_array().unwrap();
        assert_eq!(tree[0]["children"].as_array().unwrap().len(), 0);
        assert_eq!(data["trash"].as_array().unwrap().len(), 1);
    }
}
