@echo off
rem Bevel Frutivia - diagnostico em UM arquivo so.
rem Gera BevelFrutivia-DIAGNOSTICO.txt na Area de Trabalho, abre a
rem pasta com ele selecionado. Mande esse arquivo de volta.
title Bevel Frutivia - Diagnostico
cd /d "%~dp0"
set "OUT=%USERPROFILE%\Desktop\BevelFrutivia-DIAGNOSTICO.txt"
if not exist "%USERPROFILE%\Desktop" set "OUT=%USERPROFILE%\Documents\BevelFrutivia-DIAGNOSTICO.txt"
echo Bevel Frutivia - DIAGNOSTICO > "%OUT%"
echo Gerado em %DATE% %TIME% >> "%OUT%"
echo Pasta do Bevel: %CD% >> "%OUT%"
ver >> "%OUT%"
echo. >> "%OUT%"
echo [1] Arquivos na pasta: >> "%OUT%"
for %%F in (bevel95.exe bevel95.dat settings.txt restore-taskbar.exe wrp64.dll programs\notepad.exe programs\folders.exe) do (
  if exist %%F (echo   OK      %%F >> "%OUT%") else (echo   FALTA   %%F >> "%OUT%")
)
echo. >> "%OUT%"
echo [2] Desbloqueando arquivos (marca "veio da internet")... >> "%OUT%"
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -Recurse -File | Unblock-File -ErrorAction SilentlyContinue" >nul 2>&1
echo   feito. >> "%OUT%"
echo. >> "%OUT%"
echo [3] bevel95.exe --list-status: >> "%OUT%"
start /wait "" bevel95.exe --list-status
echo   codigo de saida: %ERRORLEVEL% >> "%OUT%"
echo. >> "%OUT%"
echo [4] Logs achaveis wrp64-*.log (pasta de dados / ao lado do bevel95.exe): >> "%OUT%"
powershell -NoProfile -Command "Get-ChildItem -Path '.' -File -Filter 'wrp64-*.log' -ErrorAction SilentlyContinue | ForEach-Object { Write-Host ('  --- ' + $_.FullName + ' ---'); Get-Content $_.FullName -Tail 120 }" >> "%OUT%"
powershell -NoProfile -Command "Get-ChildItem -Path \"$env:LOCALAPPDATA\Bevel95\" -File -Filter 'wrp64-*.log' -ErrorAction SilentlyContinue | ForEach-Object { Write-Host ('  --- ' + $_.FullName + ' ---'); Get-Content $_.FullName -Tail 120 }" >> "%OUT%"
echo. >> "%OUT%"
echo [5] wrp64.log dentro dos pacotes das eras: >> "%OUT%"
powershell -NoProfile -Command "Get-ChildItem -Path \"$env:LOCALAPPDATA\Bevel95\assets\",'.\assets' -Recurse -File -Include wrp64.log,explorer-manifest.txt,tray-manifest.txt -ErrorAction SilentlyContinue | Select-Object -First 20 | ForEach-Object { Write-Host ('  --- ' + $_.FullName + ' ---'); Get-Content $_.FullName -Tail 80 }" >> "%OUT%"
echo. >> "%OUT%"
echo [6] Ultimas linhas do bevel95.log: >> "%OUT%"
if exist bevel95.log powershell -NoProfile -Command "Get-Content bevel95.log -Tail 40" >> "%OUT%"
if exist "%LOCALAPPDATA%\Bevel95\bevel95.log" powershell -NoProfile -Command "Get-Content \"$env:LOCALAPPDATA\Bevel95\bevel95.log\" -Tail 40" >> "%OUT%"
echo. >> "%OUT%"
echo [7] Python e expand.exe: >> "%OUT%"
py -3-64 -c "import sys,platform;print('  py -3-64:',sys.version.split()[0],platform.architecture()[0])" >> "%OUT%" 2>nul || echo   py -3-64: nao encontrado >> "%OUT%"
where expand >> "%OUT%" 2>nul || echo   expand.exe: nao encontrado >> "%OUT%"
echo. >> "%OUT%"
echo [8] Logs de montagem das ISOs: >> "%OUT%"
for %%L in (iso-build-*.log) do (
  echo   --- %%L --- >> "%OUT%"
  powershell -NoProfile -Command "Get-Content '%%L' -Tail 30" >> "%OUT%"
)
echo. >> "%OUT%"
echo Fim. Mande este arquivo inteiro: BevelFrutivia-DIAGNOSTICO.txt >> "%OUT%"
echo ============================================================
echo  Diagnostico pronto em UM arquivo:
echo  %OUT%
echo  Mande esse arquivo de volta. A pasta dele vai abrir agora.
echo ============================================================
explorer /select,"%OUT%"
pause
