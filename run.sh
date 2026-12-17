#!/bin/sh
# Lance BrowCocoon en mode développement (ou "build" : ./run.sh build)
# Gère la vérification des outils, des dépendances système et des dépendances JS.
set -e
cd "$(dirname "$0")"

# --- Node.js 20+ ---
if ! command -v node >/dev/null 2>&1; then
    echo "[ERREUR] Node.js 20+ requis - installez-le depuis https://nodejs.org/ puis relancez ./run.sh"
    exit 1
fi
NODE_MAJOR=$(node -p 'process.versions.node.split(".")[0]')
if [ "$NODE_MAJOR" -lt 20 ]; then
    echo "[ERREUR] Node.js 20+ requis (détecté : $(node --version)) - mettez à jour puis relancez ./run.sh"
    exit 1
fi
echo "[OK] $(node --version) / npm $(npm --version)"

# --- Rust ---
if ! command -v cargo >/dev/null 2>&1; then
    echo "[ERREUR] Rust requis - installez rustup (https://rustup.rs/) puis relancez ./run.sh"
    exit 1
fi
echo "[OK] $(cargo --version)"

# --- Dépendances système du webview (Linux uniquement ; rien à installer sur macOS) ---
if [ "$(uname -s)" = "Linux" ] && command -v pkg-config >/dev/null 2>&1; then
    if ! pkg-config --exists webkit2gtk-4.1; then
        echo "[INFO] webkit2gtk-4.1 introuvable : installation des dépendances système..."
        if command -v apt-get >/dev/null 2>&1; then
            sudo apt-get update -qq
            sudo apt-get install -y -qq pkg-config build-essential libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libayatana-appindicator3-dev librsvg2-dev
        else
            echo "[ERREUR] Distribution non Debian/Ubuntu : installez manuellement libwebkit2gtk-4.1, gtk3, libsoup-3.0, libayatana-appindicator3, librsvg2 (voir README)"
            exit 1
        fi
    fi
    echo "[OK] webkit2gtk-4.1 présent"
fi

# --- Dépendances JS ---
if [ -f package-lock.json ]; then
    npm ci --no-audit --no-fund
else
    npm install --no-audit --no-fund
fi

# --- Lancement ---
if [ "$1" = "build" ]; then
    echo "[INFO] Build release (binaire + paquets dans src-tauri/target/release/bundle/)"
    npx tauri build
else
    echo "[INFO] Lancement en mode développement (Ctrl+C pour quitter)"
    npx tauri dev
fi
