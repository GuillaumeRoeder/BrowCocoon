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
cd src-tauri && cargo test        # tests du cœur Rust (15 tests)
npm run build                     # build du frontend
npx tauri build                   # binaire + paquets (deb, rpm, AppImage, MSI…)
```

### Checklist de test manuel (à chaque évolution)

1. **Accueil** : créer un projet (dossier racine choisi d'abord, nom du projet → sous-dossier créé), le retrouver dans les récents, le rouvrir
2. **Arbre** : ajouter un node racine / un enfant, renommer (double-clic), envoyer à la corbeille, restaurer depuis la corbeille, réorganiser par glisser-déposer
3. **Éditeur** : gras/italique/souligné/alignements, `---` devient `—`, Entrée crée un nouveau paragraphe, compteur de mots, sauvegarde auto (indicateur « non sauvegardé »)
4. **Export** : PDF (bouton PDF → « Enregistrer en PDF »), ODT et DOCX (boutons dédiés → ouvrables dans LibreOffice)
5. **Compatibilité** : ouvrir avec BrowCocoon un cocon créé par WorldCocoon (Python) — il doit s'ouvrir tel quel

## Feuille de route

Voir [docs/ROADMAP.md](docs/ROADMAP.md) : port progressif des fonctionnalités de WorldCocoon (v0 → v2.2).
