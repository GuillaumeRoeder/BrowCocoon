import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

const state = {
  root: null,
  data: null,
  currentDocId: null,
  dirty: false,
};

const $ = (sel) => document.querySelector(sel);

/* ---------- Écran d'accueil ---------- */

async function refreshRecents() {
  const recents = await invoke("list_recents");
  const ul = $("#recents-list");
  ul.innerHTML = "";
  if (!recents.length) {
    ul.innerHTML = '<li class="empty">Aucun projet récent</li>';
    return;
  }
  for (const r of recents) {
    const li = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = r.name;
    const path = document.createElement("span");
    path.className = "path";
    path.textContent = r.path;
    li.append(name, path);
    li.onclick = () => openProject(r.path);
    ul.appendChild(li);
  }
}

async function newProject() {
  const parentDir = await open({ directory: true, title: "Choisir le dossier racine du cocon" });
  if (!parentDir) return;
  const name = $("#new-project-name").value.trim() || "Nouveau cocon";
  const result = await invoke("create_project", {
    parentDir,
    name,
    language: "fr",
  });
  await openProject(result.root);
}

async function openProjectDialog() {
  const dir = await open({ directory: true, title: "Ouvrir un cocon" });
  if (dir) await openProject(dir);
}

/* ---------- Projet ---------- */

async function openProject(root) {
  const result = await invoke("open_project", { path: root });
  state.root = result.root;
  state.data = result.data;
  state.currentDocId = null;
  $("#project-name").textContent = state.data.name;
  $("#home-screen").classList.add("hidden");
  $("#project-screen").classList.remove("hidden");
  renderTree();
  await refreshRecents();
  const first = firstLeaf(state.data.tree);
  if (first) selectNode(first.id);
  else $("#editor").innerHTML = "";
}

function firstLeaf(tree) {
  for (const node of tree || []) {
    if (node.children && node.children.length) {
      const found = firstLeaf(node.children);
      if (found) return found;
    } else if (node.type === "node") {
      return node;
    }
  }
  return null;
}

function findNode(tree, id) {
  for (const node of tree || []) {
    if (node.id === id) return node;
    const found = findNode(node.children, id);
    if (found) return found;
  }
  return null;
}

/* ---------- Arborescence ---------- */

function renderTree() {
  const ul = $("#tree");
  ul.innerHTML = "";
  for (const node of state.data.tree || []) ul.appendChild(renderNode(node));
}

function renderNode(node) {
  const li = document.createElement("li");
  const row = document.createElement("div");
  row.className = "node-row" + (node.id === state.currentDocId ? " active" : "");
  const title = document.createElement("span");
  title.className = "node-title";
  title.textContent = node.title || "(sans titre)";
  title.ondblclick = () => renameNode(node);
  row.appendChild(title);
  if (node.type === "node" && !node.root) {
    const actions = document.createElement("span");
    actions.className = "node-actions";
    const add = document.createElement("button");
    add.textContent = "＋";
    add.title = "Ajouter un enfant";
    add.onclick = (e) => { e.stopPropagation(); addChild(node); };
    const del = document.createElement("button");
    del.textContent = "🗑";
    del.title = "Envoyer à la corbeille";
    del.onclick = (e) => { e.stopPropagation(); deleteNode(node); };
    actions.append(add, del);
    row.appendChild(actions);
  }
  row.onclick = () => selectNode(node);
  li.appendChild(row);
  if (node.children && node.children.length) {
    const sub = document.createElement("ul");
    for (const child of node.children) sub.appendChild(renderNode(child));
    li.appendChild(sub);
  }
  return li;
}

async function persistTree() {
  await invoke("save_tree", { path: state.root, tree: state.data.tree });
}

async function addChild(parent) {
  const node = await invoke("add_node", {
    path: state.root,
    parentId: parent.id,
    title: "Nouveau node",
  });
  const found = findNode(state.data.tree, parent.id);
  if (found) {
    found.children = found.children || [];
    found.children.push(node);
  }
  await persistTree();
  renderTree();
  selectNode(node);
}

async function renameNode(node) {
  const title = window.prompt ? null : null;
  const newTitle = prompt("Nouveau titre :", node.title || "");
  if (newTitle === null || newTitle === node.title) return;
  await invoke("rename_node", { path: state.root, id: node.id, title: newTitle });
  node.title = newTitle;
  renderTree();
}

async function deleteNode(node) {
  if (!confirm(`Envoyer « ${node.title} » à la corbeille ?`)) return;
  await invoke("delete_node", { path: state.root, id: node.id });
  removeFromTree(state.data.tree, node.id);
  await persistTree();
  if (state.currentDocId === node.id || isInSubtree(node, state.currentDocId)) {
    state.currentDocId = null;
    $("#editor").innerHTML = "";
  }
  renderTree();
}

function removeFromTree(tree, id) {
  const i = (tree || []).findIndex((n) => n.id === id);
  if (i >= 0) { tree.splice(i, 1); return true; }
  for (const n of tree || []) if (removeFromTree(n.children, id)) return true;
  return false;
}

function isInSubtree(node, id) {
  if (!id) return false;
  if (node.id === id) return true;
  return (node.children || []).some((c) => isInSubtree(c, id));
}

/* ---------- Éditeur ---------- */

async function selectNode(node) {
  if (node.type !== "node") return;
  await saveCurrent();
  state.currentDocId = node.id;
  const html = await invoke("read_document", { path: state.root, docId: node.id });
  $("#editor").innerHTML = html;
  state.dirty = false;
  updateStatus();
  renderTree();
}

async function saveCurrent() {
  if (!state.currentDocId || !state.dirty) return;
  await invoke("write_document", {
    path: state.root,
    docId: state.currentDocId,
    html: $("#editor").innerHTML,
  });
  state.dirty = false;
  updateStatus();
}

function updateStatus() {
  const text = $("#editor").textContent || "";
  const words = text.trim() ? text.trim().split(/\s+/).length : 0;
  $("#word-count").textContent = `${words} mot${words > 1 ? "s" : ""}`;
  $("#save-indicator").textContent = state.dirty ? "● non sauvegardé" : "";
}

let saveTimer = null;
$("#editor").addEventListener("input", () => {
  state.dirty = true;
  updateStatus();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveCurrent, 800);
});

document.querySelectorAll("#toolbar button[data-cmd]").forEach((btn) => {
  btn.addEventListener("mousedown", (e) => e.preventDefault());
  btn.addEventListener("click", () => {
    document.execCommand(btn.dataset.cmd, false, null);
    $("#editor").focus();
  });
});

/* ---------- Navigation ---------- */

$("#btn-new-project").onclick = newProject;
$("#btn-open-project").onclick = openProjectDialog;
$("#btn-home").onclick = async () => {
  await saveCurrent();
  $("#project-screen").classList.add("hidden");
  $("#home-screen").classList.remove("hidden");
  refreshRecents();
};
$("#btn-add-root").onclick = async () => {
  const node = await invoke("add_node", { path: state.root, parentId: null, title: "Nouveau node" });
  state.data.tree.push(node);
  await persistTree();
  renderTree();
  selectNode(node);
};

refreshRecents();
