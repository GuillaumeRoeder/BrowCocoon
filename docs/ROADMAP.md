# Roadmap du port Tauri — BrowCocoon

Port de WorldCocoon (Python/PySide6) vers Tauri v2 (Rust + webview). Le format de stockage
du « cocon » est identique : les projets WorldCocoon s'ouvrent directement dans BrowCocoon.

## Phase 0 — Socle ✅

- [x] Scaffold Tauri v2 (Vite + JS vanilla, aucune framework) dans ce dépôt
- [x] Cœur Rust `src-tauri/src/core/` : `storage` (project.json, documents/*.html), `project` (arbre de nodes, racine « Livre », corbeille), `recents`
- [x] Commandes Tauri : créer/ouvrir un projet, arbre (ajouter/renommer/supprimer), lire/écrire un document, récents
- [x] Page d'accueil (Nouveau / Ouvrir / Récents) + écran projet (arborescence + éditeur)
- [x] Tests `cargo test` + build binaire vérifié
- [x] Déploiement par release : tag `v*` → binaires publiés dans les GitHub Releases (pas de scripts de lancement)

## Phase 1 — Cœur v0 ✅

- [x] Éditeur WYSIWYG `contenteditable` + barre de formatage (gras/italique/souligné/alignements)
- [x] Sauvegarde dynamique (debounce) + indicateur « non sauvegardé » + compteur de mots
- [x] Glisser-déposer dans l'arbre (avant/après un node, ou à la racine), corbeille visible avec restauration
- [x] Raccourcis typographiques (`---` → —), Entrée = nouveau paragraphe `<p>`
- [x] Export PDF (impression webview, zone d'impression dédiée), ODT/DOCX (zips générés en Rust, testés)

## Phase 1.5 — Polish accueil & updater ✅

- [x] Version courante affichée sur l'accueil (`getVersion()`), plus d'offre de mise à jour si version identique
- [x] Correction bascule accueil↔projet (spécificité CSS `.hidden !important`)
- [x] Illustration d'accueil `home_decor.png` (reprise de WorldCocoon), ancrée en bas à gauche
- [x] Updater signé fonctionnel : `createUpdaterArtifacts`, secrets CI, `latest.json` avec signatures Windows/Linux

## Phase 2 — Confort v1

- [ ] Personnages (fiches nom/âge/description), mini-wiki latéral, glossaire avec surlignage
- [ ] Recherche/remplacement (Ctrl+F éditeur + projet entier)
- [ ] Statistiques de lisibilité (port de `core/stats.py`), thèmes clair/sombre/sépia/océan
- [ ] Mode sans distraction, slider de « chaleur », sons de machine à écrire

## Phase 3 — Avancé v1.5–v2.2

- [ ] Board façon Canva (canvas HTML), correcteur Hunspell (crate Rust `hunspell-rs`)
- [ ] Chat IA Mistral, synchro cloud chiffrée AES-256-GCM, backups

## En continu

- Tests : `cargo test` + `cargo clippy -D warnings` pour le cœur + checklist manuel (voir README)
- CI GitHub Actions ✅ : `tests.yml` (build frontend + clippy + cargo test à chaque PR) et `release.yml` (tag `v*` → binaires Windows/Linux publiés dans la Release)
