@echo off
rem Lance BrowCocoon en mode developpement - ou "build" : run.bat build
rem Installe automatiquement Node.js et Rust si absents, puis les dependances JS, puis lance l'app.
setlocal EnableDelayedExpansion
cd /d "%~dp0"

rem Version LTS de secours pour le telechargement manuel de Node - winget est tente d'abord
set "NODE_MSI_VERSION=22.14.0"

call :ensure_node
if errorlevel 1 goto erreur_node
call :ensure_cargo
if errorlevel 1 goto erreur_rust

echo [OK] Node :
node --version
for /f "delims=." %%v in ('node -p "process.versions.node.split('.')[0]"') do set "NODE_MAJOR=%%v"
if %NODE_MAJOR% LSS 20 goto erreur_node_version
echo [OK] Rust :
cargo --version

rem --- Dependances JS ---
if exist package-lock.json goto avec_lock
npm install --no-audit --no-fund
goto apres_npm
:avec_lock
npm ci --no-audit --no-fund
:apres_npm

rem --- Lancement - aucune dependance systeme requise sur Windows ---
echo [INFO] Premiere compilation Rust : quelques minutes, patientez...
if "%~1"=="build" goto build
npx tauri dev
goto fin
:build
npx tauri build
goto fin

:erreur_node_version
echo [ERREUR] Node.js 20+ requis - version detectee : %NODE_MAJOR%
echo Mettez a jour depuis https://nodejs.org/ puis relancez run.bat
pause
exit /b 1

rem ============================================================
:ensure_node
rem Cherche node dans le PATH puis dans les dossiers d'installation standard
where node >nul 2>nul && exit /b 0
if exist "%ProgramFiles%\nodejs\node.exe" set "PATH=%ProgramFiles%\nodejs;%PATH%"
if exist "%ProgramW6432%\nodejs\node.exe" set "PATH=%ProgramW6432%\nodejs;%PATH%"
if exist "%LOCALAPPDATA%\Programs\nodejs\node.exe" set "PATH=%LOCALAPPDATA%\Programs\nodejs;%PATH%"
where node >nul 2>nul && exit /b 0
where npm >nul 2>nul && exit /b 0

echo [INFO] Node.js introuvable - tentative d'installation automatique...
winget install --id OpenJS.NodeJS.LTS --silent --accept-source-agreements --accept-package-agreements >nul 2>nul
if exist "%ProgramFiles%\nodejs\node.exe" set "PATH=%ProgramFiles%\nodejs;%PATH%"
if exist "%LOCALAPPDATA%\Programs\nodejs\node.exe" set "PATH=%LOCALAPPDATA%\Programs\nodejs;%PATH%"
where node >nul 2>nul && where npm >nul 2>nul && exit /b 0

echo [INFO] winget indisponible ou insuffisant - telechargement du MSI Node %NODE_MSI_VERSION%...
powershell -Command "Invoke-WebRequest -Uri 'https://nodejs.org/dist/v%NODE_MSI_VERSION%/node-v%NODE_MSI_VERSION%-x64.msi' -OutFile '%TEMP%\nodejs.msi'"
if not exist "%TEMP%\nodejs.msi" exit /b 1
msiexec /i "%TEMP%\nodejs.msi" /qn
if exist "%ProgramFiles%\nodejs\node.exe" set "PATH=%ProgramFiles%\nodejs;%PATH%"
if exist "%LOCALAPPDATA%\Programs\nodejs\node.exe" set "PATH=%LOCALAPPDATA%\Programs\nodejs;%PATH%"
where node >nul 2>nul && where npm >nul 2>nul && exit /b 0
exit /b 1

rem ============================================================
:ensure_cargo
where cargo >nul 2>nul && exit /b 0
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul && exit /b 0

echo [INFO] Rust introuvable - tentative d'installation automatique...
winget install --id Rustlang.Rustup --silent --accept-source-agreements --accept-package-agreements >nul 2>nul
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul && exit /b 0

echo [INFO] winget indisponible ou insuffisant - telechargement de rustup-init...
powershell -Command "Invoke-WebRequest -Uri 'https://win.rustup.rs/x86_64' -OutFile '%TEMP%\rustup-init.exe'"
if not exist "%TEMP%\rustup-init.exe" exit /b 1
"%TEMP%\rustup-init.exe" -y --default-toolchain stable --profile minimal
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul && exit /b 0
exit /b 1

rem ============================================================
:erreur_node
echo [ERREUR] Node.js 20+ n'a pas pu etre installe automatiquement.
echo Installez-le manuellement depuis https://nodejs.org/ en cochant "Add to PATH",
echo puis OUVREZ UN NOUVEAU terminal et relancez run.bat
pause
exit /b 1

:erreur_rust
echo [ERREUR] Rust n'a pas pu etre installe automatiquement.
echo Installez-le manuellement depuis https://rustup.rs/ ,
echo puis OUVREZ UN NOUVEAU terminal et relancez run.bat
pause
exit /b 1

:fin
pause
endlocal
