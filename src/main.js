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
  sound: false,
  menubarRetractable: false,
  find: { hits: [], index: -1, caseSensitive: false },
  wikiCurrentId: null,
  charEditingId: null,
};

const $ = (sel) => document.querySelector(sel);

document.execCommand("defaultParagraphSeparator", false, "p");

/* ---------- Thème ---------- */

async function applyTheme(theme) {
  document.documentElement.dataset.theme = theme;
  $("#theme-select").value = theme;
  markCurrentTheme(theme);
  await invoke("set_theme", { theme });
}

/* ---------- Accueil ---------- */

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
    const del = document.createElement("button");
    del.className = "btn small";
    del.textContent = "🗑";
    del.title = "Supprimer ce projet du disque";
    del.onclick = async (e) => {
      e.stopPropagation();
      if (!confirm(`Supprimer définitivement le projet « ${r.name} » (${r.path}) ?\nCette action est irréversible.`)) return;
      try {
        const msg = await invoke("delete_project", { path: r.path });
        alert(msg);
      } catch (err) {
        alert("Suppression impossible : " + err);
      }
      refreshRecents();
    };
    li.append(name, path, del);
    li.onclick = () => openProject(r.path);
    ul.appendChild(li);
  }
}

async function newProject() {
  $("#np-name").value = "";
  $("#new-project-dialog").classList.remove("hidden");
  $("#np-name").focus();
}

$("#np-create").onclick = async () => {
  const name = $("#np-name").value.trim() || "Nouveau cocon";
  $("#new-project-dialog").classList.add("hidden");
  try {
    const parentDir = await open({ directory: true, title: "Choisir le dossier racine du cocon" });
    if (!parentDir) return;
    const result = await invoke("create_project", { parentDir, name, language: "fr" });
    await openProject(result.root);
  } catch (e) {
    alert("Erreur lors de la création du projet : " + e);
  }
};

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
    setNoProject(false);
    applyWarmthFromData();
    renderTree();
    renderTrash();
    renderCharacters();
    renderGlossary();
    renderWiki();
    const first = firstLeaf(state.data.tree);
    if (first) selectNode(first);
    else {
      $("#editor").innerHTML = "";
      $("#notes-node").textContent = "";
      $("#node-notes").value = "";
    }
  } catch (e) {
    alert("Erreur lors de l'ouverture du cocon « " + root + " » : " + e);
  }
}

async function reloadProject() {
  state.data = await invoke("get_project", { path: state.root });
  renderTree();
  renderTrash();
  renderCharacters();
  renderGlossary();
  renderWiki();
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
  title.ondblclick = (e) => { e.stopPropagation(); clearTimeout(row._clickTimer); startInlineRename(row, node, title); };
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
  row.onclick = () => {
    if (row.querySelector(".node-title-input")) return;
    clearTimeout(row._clickTimer);
    row._clickTimer = setTimeout(() => selectNode(node), 220);
  };
  row.addEventListener("contextmenu", (e) => showContextMenu(e, node));
  setupDragDrop(row, node);
  li.appendChild(row);
  if (node.children && node.children.length) {
    const sub = document.createElement("ul");
    for (const child of node.children) sub.appendChild(renderNode(child));
    li.appendChild(sub);
  }
  return li;
}

function setupDragDrop(row, node) {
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
  row.addEventListener("dragleave", () => row.classList.remove("drop-before", "drop-after"));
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
    const draggedLoc = findParent(state.data.tree, draggedId);
    if (draggedLoc && draggedLoc.parent === loc.parent && draggedLoc.index < index) index -= 1;
    await invoke("move_node", { path: state.root, id: draggedId, newParentId: parentId, index });
    await reloadProject();
  });
}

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

/* ---------- Nodes ---------- */

async function addChildNode(parentId, title) {
  return await invoke("add_node", { path: state.root, parentId, title });
}

async function addChild(parent) {
  const node = await addChildNode(parent.id, "Nouveau node");
  await reloadProject();
  const fresh = findNode(state.data.tree, node.id);
  if (fresh) selectNode(fresh);
}

async function renameNode(node, newTitle) {
  if (newTitle === null || newTitle === undefined || newTitle === node.title) return;
  await invoke("rename_node", { path: state.root, id: node.id, title: newTitle });
  await reloadProject();
}

/* Renommage inline : le titre devient un champ éditable */
function startInlineRename(row, node, titleEl) {
  if (node.root) return;
  const input = document.createElement("input");
  input.className = "node-title-input";
  input.value = node.title || "";
  titleEl.replaceWith(input);
  input.focus();
  input.select();
  const commit = () => renameNode(node, input.value.trim());
  input.addEventListener("blur", commit);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); input.blur(); }
    if (e.key === "Escape") { input.value = node.title || ""; input.blur(); }
    e.stopPropagation();
  });
  row.onclick = (e) => e.stopPropagation();
}

/* ---------- Menu contextuel (clic droit sur un node) ---------- */

let ctxNode = null;

function showContextMenu(e, node) {
  e.preventDefault();
  ctxNode = node;
  const menu = $("#context-menu");
  menu.classList.remove("hidden");
  menu.style.left = Math.min(e.clientX, window.innerWidth - 200) + "px";
  menu.style.top = Math.min(e.clientY, window.innerHeight - 220) + "px";
}

document.addEventListener("click", () => $("#context-menu").classList.add("hidden"));
$("#context-menu").addEventListener("click", async (e) => {
  const action = e.target.dataset.ctx;
  if (!action || !ctxNode) return;
  $("#context-menu").classList.add("hidden");
  const node = ctxNode;
  if (action === "add-child") await addChild(node);
  else if (action === "rename") {
    const row = document.querySelector(`.node-row[data-id="${node.id}"] .node-title`);
    if (row) startInlineRename(row.closest(".node-row"), node, row);
  } else if (action === "delete") await deleteNode(node);
  else if (action === "add-before" || action === "add-after") {
    const loc = findParent(state.data.tree, node.id);
    const parentId = loc && loc.parent ? loc.parent.id : null;
    const newNode = await addChildNode(parentId, "Nouveau node");
    let index = loc ? loc.index : 0;
    if (action === "add-after") index += 1;
    await invoke("move_node", { path: state.root, id: newNode.id, newParentId: parentId, index });
    await reloadProject();
    const fresh = findNode(state.data.tree, newNode.id);
    if (fresh) selectNode(fresh);
  }
});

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
  if (typeof node === "string") node = findNode(state.data.tree, node);
  if (!node || node.type !== "node") return;
  await saveCurrent();
  await saveNodeNotes();
  clearFindHits();
  state.currentDocId = node.id;
  const html = await invoke("read_document", { path: state.root, docId: node.id });
  $("#editor").innerHTML = html;
  state.dirty = false;
  $("#notes-node").textContent = node.title || "(sans titre)";
  $("#node-notes").value = (state.data.notes || {})[node.id] || "";
  highlightGlossary();
  updateStatus();
  renderTree();
}

/* Notes (commentaires) attachées au node courant — autosave */
let notesTimer = null;
async function saveNodeNotes() {
  if (!state.root || !state.currentDocId) return;
  const notes = state.data.notes || {};
  notes[state.currentDocId] = $("#node-notes").value;
  await invoke("set_project_field", { path: state.root, key: "notes", value: notes });
  state.data.notes = notes;
}
$("#node-notes").addEventListener("input", () => {
  clearTimeout(notesTimer);
  notesTimer = setTimeout(saveNodeNotes, 600);
});

async function saveCurrent() {
  if (!state.currentDocId || !state.dirty) return;
  await invoke("write_document", { path: state.root, docId: state.currentDocId, html: $("#editor").innerHTML });
  await invoke("record_stats_snapshot", { path: state.root });
  state.dirty = false;
  updateStatus();
}

function updateStatus() {
  const text = $("#editor").textContent || "";
  const words = text.trim() ? text.trim().split(/\s+/).length : 0;
  $("#word-count").textContent = `${words} mot${words > 1 ? "s" : ""}`;
  $("#save-indicator").textContent = state.dirty ? "● non sauvegardé" : "";
}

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

/* Sons de machine à écrire (WebAudio) */
let audioCtx = null;
function typewriterClick(kind) {
  if (!state.sound) return;
  try {
    audioCtx = audioCtx || new (window.AudioContext || window.webkitAudioContext)();
    const osc = audioCtx.createOscillator();
    const gain = audioCtx.createGain();
    osc.type = "square";
    osc.frequency.value = kind === "enter" ? 180 : kind === "space" ? 320 : 520;
    gain.gain.setValueAtTime(0.04, audioCtx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.0001, audioCtx.currentTime + 0.06);
    osc.connect(gain).connect(audioCtx.destination);
    osc.start();
    osc.stop(audioCtx.currentTime + 0.07);
  } catch (e) { /* audio indisponible */ }
}

let saveTimer = null;
$("#editor").addEventListener("input", () => {
  applyTypographicShortcuts();
  highlightGlossary();
  state.dirty = true;
  updateStatus();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveCurrent, 800);
});
$("#editor").addEventListener("keydown", (e) => {
  if (e.key === "Enter") typewriterClick("enter");
  else if (e.key === " ") typewriterClick("space");
  else typewriterClick("key");
});

document.querySelectorAll("#toolbar button[data-cmd]").forEach((btn) => {
  btn.addEventListener("mousedown", (e) => e.preventDefault());
  btn.addEventListener("click", () => {
    document.execCommand(btn.dataset.cmd, false, null);
    $("#editor").focus();
  });
});

/* ---------- Surlignage du glossaire ---------- */

function highlightGlossary() {
  const terms = (state.data.glossary || []).filter((t) => t && t.length >= 2);
  if (!terms.length) return;
  const editor = $("#editor");
  const walker = document.createTreeWalker(editor, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      if (!node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
      if (node.parentElement.closest(".glossary-term")) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  for (const node of nodes) {
    const text = node.nodeValue;
    const lower = text.toLowerCase();
    let frag = null;
    let last = 0;
    const matches = [];
    for (const term of terms) {
      const t = term.toLowerCase();
      let i = 0;
      while ((i = lower.indexOf(t, i)) !== -1) {
        const before = i === 0 ? " " : text[i - 1];
        const after = text[i + t.length] || " ";
        if (!/[\p{L}\p{N}]/u.test(before) && !/[\p{L}\p{N}]/u.test(after)) {
          matches.push([i, i + t.length, term]);
        }
        i += t.length;
      }
    }
    matches.sort((a, b) => a[0] - b[0]);
    for (const [s, e, term] of matches) {
      if (s < last) continue;
      frag = frag || document.createDocumentFragment();
      frag.appendChild(document.createTextNode(text.slice(last, s)));
      const span = document.createElement("span");
      span.className = "glossary-term";
      span.title = `« ${term} » — terme du glossaire`;
      span.textContent = text.slice(s, e);
      frag.appendChild(span);
      last = e;
    }
    if (frag) {
      frag.appendChild(document.createTextNode(text.slice(last)));
      node.parentNode.replaceChild(frag, node);
    }
  }
}

/* ---------- Recherche dans l'éditeur (Ctrl+F) ---------- */

function clearFindHits() {
  const editor = $("#editor");
  editor.querySelectorAll(".search-hit").forEach((el) => {
    el.replaceWith(document.createTextNode(el.textContent));
  });
  editor.normalize();
  state.find = { hits: [], index: -1, caseSensitive: false };
  $("#find-count").textContent = "";
}

function collectFindHits() {
  clearFindHitsKeepQuery();
  const query = $("#find-input").value;
  if (!query) return;
  const cs = state.find.caseSensitive;
  const editor = $("#editor");
  const walker = document.createTreeWalker(editor, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      if (!node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
      if (node.parentElement.closest(".search-hit")) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  const hits = [];
  for (const node of nodes) {
    const text = node.nodeValue;
    const hay = cs ? text : text.toLowerCase();
    const needle = cs ? query : query.toLowerCase();
    let i = 0;
    while ((i = hay.indexOf(needle, i)) !== -1) {
      const range = document.createRange();
      range.setStart(node, i);
      range.setEnd(node, i + needle.length);
      const span = document.createElement("span");
      span.className = "search-hit";
      try { range.surroundContents(span); hits.push(span); } catch (e) { /* chevauchement */ }
      i += needle.length;
    }
  }
  state.find.hits = hits;
  state.find.index = hits.length ? 0 : -1;
  updateFindUI();
}

function clearFindHitsKeepQuery() {
  const editor = $("#editor");
  editor.querySelectorAll(".search-hit").forEach((el) => el.replaceWith(document.createTextNode(el.textContent)));
  editor.normalize();
  state.find.hits = [];
  state.find.index = -1;
}

function updateFindUI() {
  const { hits, index } = state.find;
  hits.forEach((h, i) => h.classList.toggle("current", i === index));
  $("#find-count").textContent = hits.length ? `${index + 1}/${hits.length}` : "0/0";
  if (index >= 0 && hits[index]) hits[index].scrollIntoView({ block: "center" });
}

function findStep(dir) {
  const { hits } = state.find;
  if (!hits.length) return;
  state.find.index = (state.find.index + dir + hits.length) % hits.length;
  updateFindUI();
}

function findReplaceOne() {
  const { hits, index } = state.find;
  if (index < 0 || !hits[index]) return;
  const span = hits[index];
  span.replaceWith(document.createTextNode($("#find-replace").value));
  $("#editor").dispatchEvent(new Event("input"));
  collectFindHits();
}

function findReplaceAll() {
  const q = $("#find-input").value;
  if (!q) return;
  const r = $("#find-replace").value;
  const cs = state.find.caseSensitive;
  let html = $("#editor").innerHTML;
  // remplace hors balises via une passe texte simple sur le HTML (les hits sont dans le texte)
  const re = new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), cs ? "g" : "gi");
  html = html.replace(/(<[^>]*>)|([^<]+)/g, (m, tag, text) => tag || text.replace(re, r));
  $("#editor").innerHTML = html;
  $("#editor").dispatchEvent(new Event("input"));
  collectFindHits();
}

$("#find-input").addEventListener("input", collectFindHits);
$("#find-next").onclick = () => findStep(1);
$("#find-prev").onclick = () => findStep(-1);
$("#find-case").onclick = () => { state.find.caseSensitive = !state.find.caseSensitive; collectFindHits(); };
$("#find-replace-one").onclick = findReplaceOne;
$("#find-replace-all").onclick = findReplaceAll;
$("#find-close").onclick = () => { $("#find-bar").classList.add("hidden"); clearFindHits(); };

function openFindBar() {
  $("#find-bar").classList.remove("hidden");
  const sel = window.getSelection().toString().trim();
  if (sel && sel.length < 60) $("#find-input").value = sel;
  $("#find-input").focus();
  $("#find-input").select();
  collectFindHits();
}

/* ---------- Recherche dans le projet (Ctrl+Maj+F) ---------- */

async function runProjectSearch() {
  const q = $("#search-query").value;
  const results = q ? await invoke("search_project", { path: state.root, query: q, caseSensitive: false }) : [];
  const ul = $("#search-results");
  ul.innerHTML = "";
  for (const hit of results) {
    const li = document.createElement("li");
    li.innerHTML = `<b>${escapeHtml(hit.node_title)}</b> (${hit.count})<br><span class="excerpt">${escapeHtml(hit.excerpt)}</span>`;
    li.onclick = () => selectNode(hit.node_id);
    ul.appendChild(li);
  }
  if (q && !results.length) ul.innerHTML = '<li class="empty">Aucun résultat</li>';
}

function escapeHtml(s) {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

$("#search-query").addEventListener("input", runProjectSearch);
$("#btn-replace-all").onclick = async () => {
  const q = $("#search-query").value;
  const r = $("#search-replace").value;
  if (!q) return;
  if (!confirm(`Remplacer toutes les occurrences de « ${q} » par « ${r} » dans tout le projet ?`)) return;
  const n = await invoke("replace_in_project", { path: state.root, query: q, replacement: r, caseSensitive: false });
  alert(`${n} remplacement(s) effectué(s).`);
  await reloadProject();
  if (state.currentDocId) await selectNode(state.currentDocId);
  runProjectSearch();
};
$("#btn-search-project").onclick = () => {
  $("#search-panel").classList.toggle("hidden");
  if (!$("#search-panel").classList.contains("hidden")) { $("#search-query").focus(); runProjectSearch(); }
};

/* ---------- Personnages ---------- */

function renderCharacters() {
  const ul = $("#characters-list");
  ul.innerHTML = "";
  for (const c of state.data.characters || []) {
    const li = document.createElement("li");
    const label = document.createElement("span");
    label.innerHTML = `<b>${escapeHtml(c.firstname || "")} ${escapeHtml(c.lastname || "")}</b> <span class="sub">${escapeHtml(c.age || "")}</span>`;
    label.onclick = () => editCharacter(c);
    const del = document.createElement("button");
    del.textContent = "✕";
    del.title = "Supprimer";
    del.onclick = async (e) => {
      e.stopPropagation();
      if (!confirm(`Supprimer la fiche de ${c.firstname || ""} ${c.lastname || ""} ?`)) return;
      const chars = (state.data.characters || []).filter((x) => x.id !== c.id);
      await invoke("set_project_field", { path: state.root, key: "characters", value: chars });
      state.data.characters = chars;
      renderCharacters();
    };
    li.append(label, del);
    ul.appendChild(li);
  }
}

$("#btn-add-character").onclick = () => {
  state.charEditingId = null;
  $("#char-dialog-title").textContent = "Nouveau personnage";
  $("#char-firstname").value = "";
  $("#char-lastname").value = "";
  $("#char-age").value = "";
  $("#char-desc").value = "";
  $("#char-dialog").classList.remove("hidden");
};

function editCharacter(c) {
  state.charEditingId = c.id;
  $("#char-dialog-title").textContent = "Modifier le personnage";
  $("#char-firstname").value = c.firstname || "";
  $("#char-lastname").value = c.lastname || "";
  $("#char-age").value = c.age || "";
  $("#char-desc").value = c.description || "";
  $("#char-dialog").classList.remove("hidden");
}

$("#char-save").onclick = async () => {
  const chars = state.data.characters || [];
  const entry = {
    id: state.charEditingId || Math.random().toString(16).slice(2, 14),
    firstname: $("#char-firstname").value.trim(),
    lastname: $("#char-lastname").value.trim(),
    age: $("#char-age").value.trim(),
    description: $("#char-desc").value.trim(),
  };
  const i = chars.findIndex((c) => c.id === entry.id);
  if (i >= 0) chars[i] = entry;
  else chars.push(entry);
  await invoke("set_project_field", { path: state.root, key: "characters", value: chars });
  state.data.characters = chars;
  $("#char-dialog").classList.add("hidden");
  renderCharacters();
};

/* ---------- Glossaire ---------- */

function renderGlossary() {
  const ul = $("#glossary-list");
  ul.innerHTML = "";
  for (const term of state.data.glossary || []) {
    const li = document.createElement("li");
    const label = document.createElement("span");
    label.textContent = term;
    const del = document.createElement("button");
    del.textContent = "✕";
    del.onclick = async () => {
      const terms = (state.data.glossary || []).filter((t) => t !== term);
      await invoke("set_project_field", { path: state.root, key: "glossary", value: terms });
      state.data.glossary = terms;
      renderGlossary();
      clearFindHits();
      highlightGlossary();
    };
    li.append(label, del);
    ul.appendChild(li);
  }
}

$("#btn-add-term").onclick = async () => {
  const term = prompt("Nouveau terme du glossaire :");
  if (!term || !term.trim()) return;
  const terms = [...(state.data.glossary || []), term.trim()];
  await invoke("set_project_field", { path: state.root, key: "glossary", value: terms });
  state.data.glossary = terms;
  renderGlossary();
  highlightGlossary();
};

/* ---------- Wiki ---------- */

function renderWiki() {
  const ul = $("#wiki-list");
  ul.innerHTML = "";
  for (const w of state.data.wiki || []) {
    const li = document.createElement("li");
    const label = document.createElement("span");
    label.textContent = w.title || "(sans titre)";
    label.onclick = async () => {
      await saveWikiNote();
      state.wikiCurrentId = w.id;
      $("#wiki-editor").value = w.content || "";
    };
    const del = document.createElement("button");
    del.textContent = "✕";
    del.onclick = async () => {
      const wiki = (state.data.wiki || []).filter((x) => x.id !== w.id);
      await invoke("set_project_field", { path: state.root, key: "wiki", value: wiki });
      state.data.wiki = wiki;
      if (state.wikiCurrentId === w.id) { state.wikiCurrentId = null; $("#wiki-editor").value = ""; }
      renderWiki();
    };
    li.append(label, del);
    ul.appendChild(li);
  }
}

$("#btn-add-wiki").onclick = async () => {
  const title = prompt("Titre de la note wiki :", "Nouvelle note");
  if (title === null) return;
  const wiki = state.data.wiki || [];
  const note = { id: Math.random().toString(16).slice(2, 14), title, content: "" };
  wiki.push(note);
  await invoke("set_project_field", { path: state.root, key: "wiki", value: wiki });
  state.data.wiki = wiki;
  state.wikiCurrentId = note.id;
  $("#wiki-editor").value = "";
  renderWiki();
};

/* Wiki : autosave à la frappe, pas de bouton */
let wikiTimer = null;
async function saveWikiNote() {
  if (!state.root || !state.wikiCurrentId) return;
  const wiki = state.data.wiki || [];
  const note = wiki.find((w) => w.id === state.wikiCurrentId);
  if (note) note.content = $("#wiki-editor").value;
  await invoke("set_project_field", { path: state.root, key: "wiki", value: wiki });
  state.data.wiki = wiki;
}
$("#wiki-editor").addEventListener("input", () => {
  clearTimeout(wikiTimer);
  wikiTimer = setTimeout(saveWikiNote, 600);
});

document.querySelectorAll(".tab").forEach((tab) => {
  tab.onclick = () => {
    document.querySelectorAll(".tab").forEach((t) => t.classList.remove("active"));
    tab.classList.add("active");
    $("#wiki-pane").classList.toggle("hidden", tab.dataset.tab !== "wiki");
    $("#glossary-pane").classList.toggle("hidden", tab.dataset.tab !== "glossary");
    $("#chat-pane").classList.toggle("hidden", tab.dataset.tab !== "chat");
  };
});

/* ---------- Statistiques ---------- */

$("#btn-stats").onclick = async () => {
  const doc = await invoke("get_stats", { path: state.root, docId: state.currentDocId });
  const project = await invoke("get_stats", { path: state.root, docId: null });
  $("#stats-content").innerHTML = `
    <h3>Document courant</h3>
    ${statsHtml(doc)}
    <h3>Projet entier</h3>
    ${statsHtml(project)}
  `;
  $("#stats-dialog").classList.remove("hidden");
};

function statsHtml(s) {
  return `Mots : <b>${s.words}</b> · Caractères : <b>${s.chars}</b> · Phrases : <b>${s.sentences}</b><br>
    Long. moy. phrase : ${s.avg_sentence_len.toFixed(1)} mot(s) · Richesse lexicale : ${(s.lexical_richness * 100).toFixed(0)} %<br>
    Lisibilité (Flesch FR) : <b>${s.flesch_fr.toFixed(0)}</b>/100 · Dialogues : ${(s.dialogue_ratio * 100).toFixed(0)} %`;
}

/* ---------- Chaleur de page ---------- */

const WARMTH_COLORS = { orange: [255, 214, 150], green: [170, 225, 170] };

function applyWarmthFromData() {
  const w = state.data.editor_warmth || 0;
  const c = state.data.editor_warmth_color || "orange";
  $("#warmth").value = w;
  $("#warmth-color").value = c;
  applyWarmth(w, c);
}

function applyWarmth(w, color) {
  const [r, g, b] = WARMTH_COLORS[color] || WARMTH_COLORS.orange;
  const ratio = Math.min(w, 40) / 100;
  const paper = document.querySelector(".paper");
  if (!paper) return;
  if (ratio <= 0) {
    paper.style.backgroundColor = "";
    return;
  }
  paper.style.backgroundColor = `rgb(${Math.round(255 - (255 - r) * ratio)}, ${Math.round(255 - (255 - g) * ratio)}, ${Math.round(255 - (255 - b) * ratio)})`;
}

async function persistWarmth() {
  const w = Number($("#warmth").value);
  const c = $("#warmth-color").value;
  applyWarmth(w, c);
  await invoke("set_project_field", { path: state.root, key: "editor_warmth", value: w });
  await invoke("set_project_field", { path: state.root, key: "editor_warmth_color", value: c });
}
$("#warmth").addEventListener("input", persistWarmth);
$("#warmth-color").addEventListener("change", persistWarmth);

/* ---------- Export (menu Exporter) ---------- */

async function exportPdf() {
  await saveCurrent();
  const html = await invoke("manuscript_html", { path: state.root });
  $("#print-area").innerHTML = html;
  window.print();
}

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

/* ---------- Barre de menus ---------- */

document.querySelectorAll(".menu-btn").forEach((btn) => {
  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    const menu = btn.parentElement;
    const wasOpen = menu.classList.contains("open");
    document.querySelectorAll(".menu.open").forEach((m) => m.classList.remove("open"));
    if (!wasOpen) menu.classList.add("open");
  });
});
document.addEventListener("click", () => {
  document.querySelectorAll(".menu.open").forEach((m) => m.classList.remove("open"));
});
document.querySelectorAll(".dropdown").forEach((d) => d.addEventListener("click", (e) => e.stopPropagation()));

function markCurrentTheme(theme) {
  document.querySelectorAll(".theme-option").forEach((b) => {
    b.classList.toggle("current", b.dataset.action === "theme-" + theme);
  });
}

async function runMenuAction(action) {
  switch (action) {
    case "new-project": await newProject(); break;
    case "open-project": await openProjectDialog(); break;
    case "home": await goHome(); break;
    case "quit": {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await saveCurrent();
      getCurrentWindow().close();
      break;
    }
    case "rename-project": {
      const name = prompt("Nouveau nom du projet :", state.data.name || "");
      if (!name || !name.trim()) break;
      await invoke("set_project_field", { path: state.root, key: "name", value: name.trim() });
      state.data.name = name.trim();
      $("#project-name").textContent = state.data.name;
      break;
    }
    case "set-api-key": {
      const key = prompt("Clé API Mistral (stockée localement, jamais dans le cocon) :", await invoke("get_ai_key"));
      if (key !== null) await invoke("set_ai_key", { key });
      break;
    }
    case "stats": $("#btn-stats").click(); break;
    case "export-pdf": await exportPdf(); break;
    case "export-odt": await exportFile("odt", "odt"); break;
    case "export-docx": await exportFile("docx", "docx"); break;
    case "focus": document.body.classList.toggle("focus-mode"); break;
    case "toggle-sound":
      state.sound = !state.sound;
      $("#menu-sound").textContent = state.sound ? "Sons de machine à écrire ☑" : "Sons de machine à écrire ☐";
      break;
    case "export-encrypted": {
      const out = await save({ title: "Exporter le cocon chiffré", defaultPath: (state.data.name || "cocon") + ".bcco", filters: [{ name: "Cocon chiffré", extensions: ["bcco"] }] });
      if (!out) break;
      const pw = prompt("Mot de passe du chiffrement (min. 8 caractères) :");
      if (!pw) break;
      const pw2 = prompt("Confirmez le mot de passe :");
      if (pw !== pw2) { alert("Mots de passe différents."); break; }
      await invoke("export_encrypted", { path: state.root, outPath: out, password: pw });
      alert("Cocon exporté chiffré : " + out);
      break;
    }
    case "import-encrypted": {
      const file = await open({ title: "Importer un cocon chiffré", filters: [{ name: "Cocon chiffré", extensions: ["bcco"] }] });
      if (!file) break;
      const pw = prompt("Mot de passe du cocon chiffré :");
      if (!pw) break;
      const dest = await open({ directory: true, title: "Dossier de destination du cocon importé" });
      if (!dest) break;
      await invoke("import_encrypted", { filePath: file, destDir: dest, password: pw });
      alert("Cocon importé dans : " + dest);
      break;
    }
    case "create-backup": {
      const name = await invoke("create_backup", { path: state.root });
      alert(`Sauvegarde créée : ${name}`);
      break;
    }
    case "restore-backup": {
      const backups = await invoke("list_backups", { path: state.root });
      if (!backups.length) { alert("Aucune sauvegarde disponible."); break; }
      const choice = prompt("Sauvegardes disponibles (la plus récente en premier) :\n" +
        backups.map((b, i) => `${i + 1}. ${b[0]} (${(b[1] / 1024).toFixed(0)} Ko)`).join("\n") +
        "\n\nNuméro de la sauvegarde à restaurer :");
      const i = parseInt(choice || "", 10) - 1;
      if (isNaN(i) || !backups[i]) break;
      if (!confirm(`Restaurer la sauvegarde ${backups[i][0]} ? Le contenu actuel du cocon sera écrasé.`)) break;
      await invoke("restore_backup", { path: state.root, name: backups[i][0] });
      await openProject(state.root);
      alert("Sauvegarde restaurée.");
      break;
    }
    case "check-updates": $("#btn-check-updates").click(); break;
    case "about": {
      const v = await getVersion();
      alert(`BrowCocoon v${v}\nVersion Tauri de WorldCocoon — logiciel d'écriture longue 100 % local.`);
      break;
    }
    default:
      if (action.startsWith("theme-")) {
        const theme = action.slice(6);
        await applyTheme(theme);
        markCurrentTheme(theme);
      }
  }
}

document.querySelectorAll(".dropdown button[data-action]").forEach((btn) => {
  btn.addEventListener("click", () => runMenuAction(btn.dataset.action));
});

$("#menubar-toggle").onclick = () => {
  document.body.classList.toggle("menubar-hidden");
};
/* Barre rétractable : réapparaît quand la souris monte en haut de la fenêtre */
document.addEventListener("mousemove", (e) => {
  if (!state.menubarRetractable) return;
  if (document.body.classList.contains("focus-mode")) return;
  if (e.clientY < 10 || e.target.closest("#menubar")) document.body.classList.remove("menubar-hidden");
  else document.body.classList.add("menubar-hidden");
});

async function goHome() {
  await saveCurrent();
  await saveNodeNotes();
  await saveWikiNote();
  document.body.classList.remove("focus-mode");
  $("#project-screen").classList.add("hidden");
  $("#home-screen").classList.remove("hidden");
  setNoProject(true);
  refreshRecents();
}

/* Corbeille pliable comme un dossier */
$("#trash-toggle").onclick = () => {
  const ul = $("#trash");
  const hidden = ul.classList.toggle("hidden");
  $("#trash-chevron").textContent = hidden ? "▸" : "▾";
};

/* Menus Projet/Exporter désactivés sans projet ouvert */
function setNoProject(on) {
  document.body.classList.toggle("no-project", on);
}
document.querySelectorAll('.menu[data-menu="projet"] .menu-btn, .menu[data-menu="exporter"] .menu-btn').forEach((btn) => {
  btn.addEventListener("click", (e) => {
    if (document.body.classList.contains("no-project")) { e.stopPropagation(); e.preventDefault(); }
  });
});

/* ---------- Correcteur orthographique (Hunspell FR) ---------- */

function clearSpellMarks() {
  const editor = $("#editor");
  editor.querySelectorAll(".spell-error").forEach((el) => el.replaceWith(document.createTextNode(el.textContent)));
  editor.normalize();
}

$("#btn-spell").onclick = async () => {
  clearSpellMarks();
  const text = $("#editor").textContent || "";
  let misspellings = [];
  try {
    misspellings = await invoke("spellcheck_text", { text });
  } catch (e) {
    alert("Correcteur indisponible : " + e);
    return;
  }
  const bad = new Map();
  for (const m of misspellings) {
    if (!bad.has(m.word.toLowerCase())) bad.set(m.word.toLowerCase(), m.suggestions);
  }
  const editor = $("#editor");
  const walker = document.createTreeWalker(editor, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      if (!node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
      if (node.parentElement.closest(".spell-error, .search-hit, .glossary-term")) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  const wordRe = /[A-Za-zÀ-ÿœæŒÆ]+(?:['’\-][A-Za-zÀ-ÿ]+)*/g;
  let count = 0;
  for (const node of nodes) {
    const textNode = node.nodeValue;
    let frag = null;
    let last = 0;
    for (const m of textNode.matchAll(wordRe)) {
      const w = m[0];
      if (bad.has(w.toLowerCase())) {
        count++;
        frag = frag || document.createDocumentFragment();
        frag.appendChild(document.createTextNode(textNode.slice(last, m.index)));
        const span = document.createElement("span");
        span.className = "spell-error";
        span.textContent = w;
        span.dataset.suggestions = JSON.stringify(bad.get(w.toLowerCase()));
        frag.appendChild(span);
        last = m.index + w.length;
      }
    }
    if (frag) {
      frag.appendChild(document.createTextNode(textNode.slice(last)));
      node.parentNode.replaceChild(frag, node);
    }
  }
  alert(count ? `${count} faute(s) soulignée(s) — clic droit sur un mot pour les suggestions.` : "Aucune faute détectée.");
};

$("#editor").addEventListener("contextmenu", (e) => {
  const span = e.target.closest(".spell-error");
  if (!span) return;
  e.preventDefault();
  const menu = $("#spell-menu");
  $("#spell-menu-word").textContent = `« ${span.textContent} » →`;
  const items = $("#spell-menu-items");
  items.innerHTML = "";
  for (const s of JSON.parse(span.dataset.suggestions || "[]")) {
    const b = document.createElement("button");
    b.textContent = s;
    b.onclick = () => {
      span.replaceWith(document.createTextNode(s));
      $("#editor").dispatchEvent(new Event("input"));
      menu.classList.add("hidden");
    };
    items.appendChild(b);
  }
  menu.classList.remove("hidden");
  menu.style.left = Math.min(e.clientX, window.innerWidth - 200) + "px";
  menu.style.top = Math.min(e.clientY, window.innerHeight - 200) + "px";
});
document.addEventListener("click", () => $("#spell-menu").classList.add("hidden"));

/* ---------- Board façon Canva ---------- */

function boardCards() {
  return state.data.board || [];
}

async function saveBoard(cards) {
  await invoke("set_project_field", { path: state.root, key: "board", value: cards });
  state.data.board = cards;
}

function renderBoard() {
  const canvas = $("#board-canvas");
  canvas.innerHTML = "";
  for (const card of boardCards()) {
    const el = document.createElement("div");
    el.className = "board-card";
    el.style.left = card.x + "px";
    el.style.top = card.y + "px";
    if (card.color) el.style.borderLeftColor = card.color;
    el.dataset.id = card.id;
    const title = document.createElement("input");
    title.className = "card-title";
    title.value = card.title || "";
    title.placeholder = "Titre…";
    const body = document.createElement("textarea");
    body.className = "card-body";
    body.value = card.content || "";
    body.placeholder = "Note…";
    const del = document.createElement("button");
    del.className = "card-del";
    del.textContent = "✕";
    del.onclick = async () => {
      await saveBoard(boardCards().filter((c) => c.id !== card.id));
      renderBoard();
    };
    title.addEventListener("input", async () => { card.title = title.value; await saveBoard(boardCards()); });
    body.addEventListener("input", async () => { card.content = body.value; await saveBoard(boardCards()); });
    el.append(del, title, body);
    // déplacement par glisser-déposer
    el.addEventListener("pointerdown", (e) => {
      if (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA") return;
      e.preventDefault();
      const startX = e.clientX - el.offsetLeft;
      const startY = e.clientY - el.offsetTop;
      const move = (ev) => {
        el.style.left = Math.max(0, ev.clientX - startX) + "px";
        el.style.top = Math.max(0, ev.clientY - startY) + "px";
      };
      const up = async (ev) => {
        document.removeEventListener("pointermove", move);
        document.removeEventListener("pointerup", up);
        card.x = Math.max(0, ev.clientX - startX);
        card.y = Math.max(0, ev.clientY - startY);
        await saveBoard(boardCards());
      };
      document.addEventListener("pointermove", move);
      document.addEventListener("pointerup", up);
    });
    canvas.appendChild(el);
  }
}

$("#btn-add-card").onclick = async () => {
  const cards = boardCards();
  cards.push({ id: Math.random().toString(16).slice(2, 14), title: "Nouvelle carte", content: "", x: 40 + cards.length * 30, y: 40 + cards.length * 30, color: "#7c5cbf" });
  await saveBoard(cards);
  renderBoard();
};

$("#btn-board").onclick = () => {
  const toBoard = $("#board-pane").classList.contains("hidden");
  $("#board-pane").classList.toggle("hidden", !toBoard);
  $(".paper-scroll").classList.toggle("hidden", toBoard);
  $("#btn-board").textContent = toBoard ? "✏️" : "🗺";
  if (toBoard) renderBoard();
};

/* ---------- Chat IA Mistral ---------- */

const chatHistory = [];

function addChatMsg(role, content, isError = false) {
  const div = document.createElement("div");
  div.className = "chat-msg " + role + (isError ? " error" : "");
  div.textContent = content;
  const box = $("#chat-messages");
  box.appendChild(div);
  box.scrollTop = box.scrollHeight;
}

async function sendChat() {
  const input = $("#chat-input");
  const text = input.value.trim();
  if (!text) return;
  input.value = "";
  chatHistory.push(["user", text]);
  addChatMsg("user", text);
  addChatMsg("assistant", "…");
  const box = $("#chat-messages");
  const pending = box.lastChild;
  try {
    const apiKey = await invoke("get_ai_key");
    const reply = await invoke("ai_chat", { messages: chatHistory, context: null, apiKey });
    chatHistory.push(["assistant", reply.content]);
    pending.textContent = reply.content;
  } catch (e) {
    pending.textContent = String(e);
    pending.classList.add("error");
  }
  box.scrollTop = box.scrollHeight;
}

$("#chat-send").onclick = sendChat;
$("#chat-input").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); sendChat(); } });
$("#btn-chat-context").onclick = () => {
  const text = ($("#editor").textContent || "").trim();
  if (text) addChatMsg("assistant", `Contexte ajouté : extrait du node courant (${text.length} caractères).`);
  chatHistory.push(["system", `Contexte : ${text.slice(0, 6000)}`]);
};

/* ---------- Splitters (redimensionnement des panneaux) ---------- */

function makeSplitter(id, cssVar, min, max) {
  const el = $(id);
  el.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    el.classList.add("dragging");
    document.body.style.cursor = "col-resize";
    const move = (ev) => {
      const w = Math.min(max, Math.max(min, ev.clientX - (id === "#splitter-left" ? 0 : 0)));
      if (id === "#splitter-left") {
        const w2 = Math.min(max, Math.max(min, ev.clientX));
        document.documentElement.style.setProperty(cssVar, w2 + "px");
      } else {
        const w2 = Math.min(max, Math.max(min, window.innerWidth - ev.clientX));
        document.documentElement.style.setProperty(cssVar, w2 + "px");
      }
    };
    const up = () => {
      el.classList.remove("dragging");
      document.body.style.cursor = "";
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", up);
    };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", up);
  });
}
makeSplitter("#splitter-left", "--sidebar-w", 180, 420);
makeSplitter("#splitter-right", "--right-w", 200, 480);

/* ---------- Raccourcis clavier & navigation ---------- */
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && !e.shiftKey) {
    e.preventDefault();
    if (!state.root) return;
    openFindBar();
  }
  if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "f") {
    e.preventDefault();
    if (!state.root) return;
    $("#search-panel").classList.remove("hidden");
    $("#search-query").focus();
  }
  if (e.key === "Escape") {
    $("#find-bar").classList.add("hidden");
    clearFindHits();
    if (document.body.classList.contains("focus-mode")) document.body.classList.remove("focus-mode");
  }
  if (e.key === "F11") {
    e.preventDefault();
    if (state.root) document.body.classList.toggle("focus-mode");
  }
  if (e.key === "F2" && state.currentDocId) {
    e.preventDefault();
    const node = findNode(state.data.tree, state.currentDocId);
    if (node) {
      const row = document.querySelector(`.node-row[data-id="${node.id}"]`);
      const titleEl = row && row.querySelector(".node-title");
      if (row && titleEl) startInlineRename(row, node, titleEl);
    }
  }
});

$("#find-input").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); e.shiftKey ? findStep(-1) : findStep(1); }
});

$("#np-name").addEventListener("keydown", (e) => {
  if (e.key === "Enter") { e.preventDefault(); $("#np-create").click(); }
});
$("#btn-new-project").onclick = newProject;
$("#btn-open-project").onclick = openProjectDialog;
$("#menubar-home").onclick = goHome;
$("#theme-select").onchange = (e) => applyTheme(e.target.value);
$("#btn-add-root").onclick = async () => {
  const node = await addChildNode(null, "Nouveau node");
  await reloadProject();
  const fresh = findNode(state.data.tree, node.id);
  if (fresh) selectNode(fresh);
};
$("#btn-check-updates").onclick = async () => {
  try {
    const current = await getVersion();
    const update = await check();
    if (update && isNewer(update.version, current)) {
      $("#update-dialog-text").textContent = `La version ${update.version} est disponible (vous avez la ${current}). Télécharger et installer maintenant ? L'application redémarrera.`;
      $("#update-dialog").classList.remove("hidden");
      $("#update-install").onclick = async () => {
        $("#update-dialog").classList.add("hidden");
        try {
          await update.downloadAndInstall();
          await relaunch();
        } catch (e) {
          alert("Installation de la mise à jour échouée : " + e);
        }
      };
      $("#update-later").onclick = () => $("#update-dialog").classList.add("hidden");
    } else {
      alert(`BrowCocoon est à jour (version ${current}).`);
    }
  } catch (e) {
    alert("Vérification des mises à jour impossible : " + e);
  }
};

function isNewer(a, b) {
  const pa = a.replace(/^v/, "").split(".").map(Number);
  const pb = b.replace(/^v/, "").split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    if ((pa[i] || 0) !== (pb[i] || 0)) return (pa[i] || 0) > (pb[i] || 0);
  }
  return false;
}

/* ---------- Init ---------- */

setNoProject(true);
invoke("get_theme").then(applyTheme);
getVersion().then((v) => { $("#app-version").textContent = "v" + v; });
refreshRecents();
