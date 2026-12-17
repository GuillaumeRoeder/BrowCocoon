@echo off
rem Lance BrowCocoon en mode developpement (ou "build" : run.bat build)
rem Verifie Node.js, npm et Rust, installe les dependances JS, puis lance l'app.
cd /d "%~dp0"

where node >nul 2>nul || (
    echo [ERREUR] Node.js 20+ introuvable - installez-le depuis https://nodejs.org/ puis relancez run.bat
    pause
    exit /b 1
)
where npm >nul 2>nul || (
    echo [ERREUR] npm introuvable - reinstallez Node.js depuis https://nodejs.org/ puis relancez run.bat
    pause
    exit /b 1
)
where cargo >nul 2>nul || (
    echo [ERREUR] Rust introuvable - installez rustup (https://rustup.rs/) puis relancez run.bat
    pause
    exit /b 1
)
echo [OK] Node :
node --version
echo [OK] Rust :
cargo --version

rem --- Dependances JS ---
if exist package-lock.json (
    npm ci --no-audit --no-fund
) else (
    npm install --no-audit --no-fund
)

rem --- Lancement (aucune dependance systeme requise sur Windows) ---
if "%~1"=="build" (
    echo [INFO] Build release (binaire + paquets dans src-tauri\target\release\bundle\)
    npx tauri build
) else (
    echo [INFO] Lancement en mode developpement
    npx tauri dev
)
