@echo off
rem Lance BrowCocoon en mode developpement (ou "build" : run.bat build)
rem Verifie Node.js, npm et Rust, installe les dependances JS, puis lance l'app.
cd /d "%~dp0"

rem --- Detection de node/npm dans les emplacements d'installation standard ---
where node >nul 2>nul || if exist "%ProgramFiles%\nodejs\node.exe" set "PATH=%ProgramFiles%\nodejs;%PATH%"
where node >nul 2>nul || if exist "%LOCALAPPDATA%\Programs\nodejs\node.exe" set "PATH=%LOCALAPPDATA%\Programs\nodejs;%PATH%"
where node >nul 2>nul || if exist "%ProgramW6432%\nodejs\node.exe" set "PATH=%ProgramW6432%\nodejs;%PATH%"

where node >nul 2>nul || (
    echo [ERREUR] Node.js 20+ introuvable - installez-le depuis https://nodejs.org/ (cochez "Add to PATH") puis OUVREZ UN NOUVEAU terminal et relancez run.bat
    pause
    exit /b 1
)
where npm >nul 2>nul || (
    echo [ERREUR] npm introuvable - reinstallez Node.js depuis https://nodejs.org/ puis relancez run.bat
    pause
    exit /b 1
)
rem --- Detection de cargo dans le dossier standard de rustup ---
where cargo >nul 2>nul || if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where cargo >nul 2>nul || (
    echo [ERREUR] Rust introuvable - installez rustup (https://rustup.rs/) puis OUVREZ UN NOUVEAU terminal et relancez run.bat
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
