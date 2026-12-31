@echo off
title Tokenling
cd /d "%~dp0"
rem The Rust version, when it is built or can be built here. Otherwise the Electron one.
set "RUST=rust\app\target\release\tokenling.exe"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
if defined TOKENLING_ELECTRON goto electron
where cargo >nul 2>nul
if errorlevel 1 goto built
if not exist "%RUST%" echo First start: building Tokenling. This takes a few minutes, and only happens once.
if exist "%RUST%" (cargo build --release --quiet --manifest-path rust\app\Cargo.toml) else (cargo build --release --manifest-path rust\app\Cargo.toml)
:built
if not exist "%RUST%" goto electron
start "" "%RUST%" %*
exit /b 0
:electron
set "APP=node_modules\electron\dist\electron.exe"
if exist "%APP%" if exist "node_modules\node-pty" if exist "node_modules\pg" goto start
echo First start: getting Electron and the terminal part for calls. This takes a minute or two.
call npm install --no-fund --no-audit
if not exist "%APP%" if exist "node_modules\electron\install.js" node "node_modules\electron\install.js"
if exist "%APP%" goto start
echo.
echo Could not get Electron. Check the internet and try again.
pause
exit /b 1
:start
start "" "%APP%" . %*
