@echo off
rem Lance BrowCocoon en mode developpement.
rem Prerequis a installer soi-meme : Node.js 20+ et Rust, avec leurs dossiers ajoutes au PATH.
cd /d "%~dp0"

rem Detection dans les dossiers d'installation standard si absents du PATH
where node >nul 2>nul || if exist "%ProgramFiles%\nodejs\node.exe" set "PATH=%ProgramFiles%\nodejs;%PATH%"
where node >nul 2>nul || if exist "%LOCALAPPDATA%\Programs\nodejs\node.exe" set "PATH=%LOCALAPPDATA%\Programs\nodejs;%PATH%"
where cargo >nul 2>nul || if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where node >nul 2>nul || goto no_node
where npm >nul 2>nul || goto no_node
where cargo >nul 2>nul || goto no_cargo

npm ci --no-audit --no-fund
echo Premiere compilation Rust : patientez quelques minutes...
npx tauri dev
goto fin

:no_node
echo Node.js 20+ introuvable - installez-le depuis https://nodejs.org/ avec Add to PATH, ouvrez un nouveau terminal, relancez run.bat
pause
exit /b 1

:no_cargo
echo Rust introuvable - installez-le depuis https://rustup.rs/ , ouvrez un nouveau terminal, relancez run.bat
pause
exit /b 1

:fin
