@echo off
setlocal enabledelayedexpansion

set SCRIPT_DIR=%~dp0
pushd %SCRIPT_DIR%

echo Building the Tauri app...
npm run tauri:build
if errorlevel 1 (
  echo Build failed.
  popd
  exit /b 1
)

echo Build succeeded.
popd
endlocal
