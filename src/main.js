import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { open, save } from "@tauri-apps/plugin-dialog";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

const state = {
  root: null,
  data: null,
  currentDocId: null,
  dirty: false,
};

const $ = (sel) => document.querySelector(sel);

// Entrée = nouveau paragraphe <p> (et non <div>/<br>)
document.execCommand("defaultParagraphSeparator", false, "p");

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
  try {
    const parentDir = await open({ directory: true, title: "Choisir le dossier racine du cocon" });
    if (!parentDir) return;
    const name = $("#new-project-name").value.trim() || "Nouveau cocon";
    const result = await invoke("create_project", {
      parentDir,
      name,
      language: "fr",
    });
    await openProject(result.root);
  } catch (e) {
    alert("Erreur lors de la création du projet : " + e);
  }
}

async function openProjectDialog() {
  try {
    const dir = await open({ directory: true, title: "Ouvrir un cocon" });
    if (dir) await openProject(dir);
  } catch (e) {
    alert("Erreur lors de l'ouverture du projet : " + e);
  }
}

/* ---------- Projet ---------- */

async function openProject(root) {
  try {
    const result = await invoke("open_project", { path: root });
    state.root = result.root;
    state.data = result.data;
    state.currentDocId = null;
    state.dirty = false;
    $("#project-name").textContent = state.data.name;
    $("#home-screen").classList.add("hidden");
    $("#project-screen").classList.remove("hidden");
    renderTree();
    renderTrash();
    const first = firstLeaf(state.data.tree);
    if (first) selectNode(first);
    else $("#editor").innerHTML = "";
  } catch (e) {
    alert("Erreur lors de l'ouverture du cocon « " + root + " » : " + e);
  }
}

async function reloadProject() {
  state.data = await invoke("get_project", { path: state.root });
  renderTree();
  renderTrash();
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

/// Retourne { parent, index } du node d'id donné (parent = null si à la racine de l'arbre).
function findParent(tree, id, parent = null) {
  for (let i = 0; i < (tree || []).length; i++) {
    if (tree[i].id === id) return { parent, index: i };
    const found = findParent(tree[i].children, id, tree[i]);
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
  row.dataset.id = node.id;
  if (node.type === "node" && !node.root) row.draggable = true;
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
  setupDragDrop(row, node, li);
  li.appendChild(row);
  if (node.children && node.children.length) {
    const sub = document.createElement("ul");
    for (const child of node.children) sub.appendChild(renderNode(child));
    li.appendChild(sub);
  }
  return li;
}

/* ---------- Glisser-déposer ---------- */

function setupDragDrop(row, node, li) {
  row.addEventListener("dragstart", (e) => {
    e.dataTransfer.setData("text/plain", node.id);
    e.dataTransfer.effectAllowed = "move";
  });
  row.addEventListener("dragover", (e) => {
    e.preventDefault();
    const rect = row.getBoundingClientRect();
    const before = e.clientY - rect.top < rect.height / 2;
    row.classList.toggle("drop-before", before);
    row.classList.toggle("drop-after", !before);
  });
  row.addEventListener("dragleave", () => {
    row.classList.remove("drop-before", "drop-after");
  });
  row.addEventListener("drop", async (e) => {
    e.preventDefault();
    row.classList.remove("drop-before", "drop-after");
    const draggedId = e.dataTransfer.getData("text/plain");
    if (!draggedId || draggedId === node.id) return;
    const rect = row.getBoundingClientRect();
    const before = e.clientY - rect.top < rect.height / 2;
    const loc = findParent(state.data.tree, node.id);
    if (!loc) return;
    const parentId = loc.parent ? loc.parent.id : null;
    let index = before ? loc.index : loc.index + 1;
    // si on déplace vers le haut dans la même liste, l'index final est décalé
    const draggedLoc = findParent(state.data.tree, draggedId);
    if (draggedLoc && draggedLoc.parent === loc.parent && draggedLoc.index < index) index -= 1;
    await invoke("move_node", { path: state.root, id: draggedId, newParentId: parentId, index });
    await reloadProject();
  });
}

// Déposer dans la zone vide de l'arbre = déplacer à la racine
$("#tree").addEventListener("dragover", (e) => e.preventDefault());
$("#tree").addEventListener("drop", async (e) => {
  if (e.target.id !== "tree") return;
  const draggedId = e.dataTransfer.getData("text/plain");
  if (!draggedId) return;
  await invoke("move_node", { path: state.root, id: draggedId, newParentId: null, index: null });
  await reloadProject();
});

/* ---------- Corbeille ---------- */

function renderTrash() {
  const ul = $("#trash");
  ul.innerHTML = "";
  for (const node of state.data.trash || []) {
    const li = document.createElement("li");
    const row = document.createElement("div");
    row.className = "node-row trash-row";
    const title = document.createElement("span");
    title.className = "node-title";
    title.textContent = node.title || "(sans titre)";
    const restore = document.createElement("button");
    restore.textContent = "↩";
    restore.title = "Restaurer à la racine";
    restore.onclick = async () => {
      await invoke("restore_node", { path: state.root, id: node.id });
      await reloadProject();
    };
    row.append(title, restore);
    li.appendChild(row);
    ul.appendChild(li);
  }
}

/* ---------- Opérations sur les nodes ---------- */

async function addChildNode(parentId, title) {
  return await invoke("add_node", { path: state.root, parentId, title });
}

async function addChild(parent) {
  const node = await addChildNode(parent.id, "Nouveau node");
  await reloadProject();
  const fresh = findNode(state.data.tree, node.id);
  if (fresh) selectNode(fresh);
}

async function renameNode(node) {
  const newTitle = prompt("Nouveau titre :", node.title || "");
  if (newTitle === null || newTitle === node.title) return;
  await invoke("rename_node", { path: state.root, id: node.id, title: newTitle });
  await reloadProject();
}

async function deleteNode(node) {
  if (!confirm(`Envoyer « ${node.title} » à la corbeille ?`)) return;
  await invoke("delete_node", { path: state.root, id: node.id });
  if (state.currentDocId === node.id || isInSubtree(node, state.currentDocId)) {
    state.currentDocId = null;
    $("#editor").innerHTML = "";
  }
  await reloadProject();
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

/// Remplace « --- » tapé en fin de mot par un tiret cadratin « — ».
function applyTypographicShortcuts() {
  const sel = window.getSelection();
  if (!sel.rangeCount) return;
  const node = sel.anchorNode;
  if (!node || node.nodeType !== Node.TEXT_NODE) return;
  const offset = sel.anchorOffset;
  const text = node.nodeValue;
  if (offset >= 3 && text.slice(offset - 3, offset) === "---") {
    node.nodeValue = text.slice(0, offset - 3) + "—" + text.slice(offset);
    sel.collapse(node, offset - 2);
  }
}

let saveTimer = null;
$("#editor").addEventListener("input", () => {
  applyTypographicShortcuts();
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

/* ---------- Export ---------- */

$("#btn-export-pdf").onclick = async () => {
  await saveCurrent();
  const html = await invoke("manuscript_html", { path: state.root });
  $("#print-area").innerHTML = html;
  window.print();
};

async function exportFile(format, extension) {
  await saveCurrent();
  const out = await save({
    title: "Exporter le manuscrit",
    defaultPath: `${state.data.name || "manuscrit"}.${extension}`,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
  if (!out) return;
  await invoke("export_manuscript", { path: state.root, format, outPath: out });
  alert(`Manuscrit exporté : ${out}`);
}
$("#btn-export-odt").onclick = () => exportFile("odt", "odt");
$("#btn-export-docx").onclick = () => exportFile("docx", "docx");

/* ---------- Navigation ---------- */

$("#btn-new-project").onclick = newProject;
$("#btn-open-project").onclick = openProjectDialog;
function isNewer(a, b) {
  const pa = a.replace(/^v/, "").split(".").map(Number);
  const pb = b.replace(/^v/, "").split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    if ((pa[i] || 0) !== (pb[i] || 0)) return (pa[i] || 0) > (pb[i] || 0);
  }
  return false;
}

$("#btn-check-updates").onclick = async () => {
  try {
    const current = await getVersion();
    const update = await check();
    if (update && isNewer(update.version, current)) {
      if (confirm(`Mise à jour ${update.version} disponible (version actuelle : ${current}). Télécharger et installer maintenant ?`)) {
        await update.downloadAndInstall();
        await relaunch();
      }
    } else {
      alert(`BrowCocoon est à jour (version ${current}).`);
    }
  } catch (e) {
    alert("Vérification des mises à jour impossible : " + e);
  }
};
$("#btn-home").onclick = async () => {
  await saveCurrent();
  $("#project-screen").classList.add("hidden");
  $("#home-screen").classList.remove("hidden");
  refreshRecents();
};
$("#btn-add-root").onclick = async () => {
  const node = await addChildNode(null, "Nouveau node");
  await reloadProject();
  const fresh = findNode(state.data.tree, node.id);
  if (fresh) selectNode(fresh);
};

getVersion().then((v) => { $("#app-version").textContent = "v" + v; });
refreshRecents();
