# BrowCocoon

Version **Tauri** de [WorldCocoon](https://github.com/GuillaumeRoeder/WorldCocoon) — logiciel d'écriture longue façon Scrivener, **100 % local**, pour Linux et Windows.

> Créer son monde dans un cocon : chaque projet est un dossier autonome, lisible et versionnable, qui vous appartient entièrement.

## Stack technique

| Choix | Valeur |
|---|---|
| Backend | **Rust** (`src-tauri/`) — cœur métier porté de `cocoon/core/` de WorldCocoon |
| Interface | Webview **Tauri v2** — HTML/CSS/JS vanilla + Vite (pas de framework) |
| Exécution | Application desktop autonome ; aucune donnée n'est transmise |
| Stockage | **Même format que WorldCocoon** : un dossier « cocon » par projet (`project.json` + `documents/<id>.html` + `board/` + `backups/`) — les cocons existants s'ouvrent tels quels |
| Langues d'interface | Français + anglais |

## Architecture

Deux couches, comme WorldCocoon :

- **`src-tauri/src/core/`** = backend Rust sans UI (projet, stockage, récents), testable avec `cargo test` ;
- **`src/`** = frontend web (page d'accueil, arborescence, éditeur) qui appelle le backend via des commandes Tauri (`invoke`).

## Lancer en développement

Prérequis : Node.js 20+, Rust (stable), et les dépendances Linux de Tauri :
`sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libayatana-appindicator3-dev librsvg2-dev` (Debian/Ubuntu).

```bash
npm install
npx tauri dev      # lance Vite + l'app avec rechargement à chaud
```

## Tester et builder

```bash
cd src-tauri && cargo test        # tests du cœur Rust
npm run build                     # build du frontend
npx tauri build                   # binaire + paquets (deb, rpm, AppImage, MSI…)
```

## Feuille de route

Voir [docs/ROADMAP.md](docs/ROADMAP.md) : port progressif des fonctionnalités de WorldCocoon (v0 → v2.2).
