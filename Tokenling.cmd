@echo off
title Tokenling
cd /d "%~dp0"
set "APP=node_modules\electron\dist\electron.exe"
if exist "%APP%" if exist "node_modules\@huggingface\transformers" goto start
echo First start: getting Electron and the speech library. This takes a minute or two.
call npm install --no-fund --no-audit
if not exist "%APP%" if exist "node_modules\electron\install.js" node "node_modules\electron\install.js"
if exist "%APP%" goto start
echo.
echo Could not get Electron. Check the internet and try again.
pause
exit /b 1
:start
start "" "%APP%" . %*
