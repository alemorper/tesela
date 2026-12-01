@echo off
rem Lanza Tesela. Si aun no esta compilado (o hay codigo nuevo), lo construye primero.
setlocal
cd /d "%~dp0"

set EXE=target\release\tesela-app.exe

if not exist "%EXE%" goto build
if "%1"=="--rebuild" goto build
goto run

:build
echo Construyendo Tesela (la primera vez tarda unos minutos)...
call npm --prefix ui install --no-audit --no-fund || goto fail
call npm --prefix ui run build || goto fail
cargo build --release -p tesela-app || goto fail

:run
start "" "%EXE%"
exit /b 0

:fail
echo.
echo Error al construir Tesela. Revisa los mensajes de arriba.
pause
exit /b 1
