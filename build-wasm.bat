@echo off
setlocal enabledelayedexpansion
set "ROOT_DIR=%~dp0"
if "%ROOT_DIR:~-1%"=="\" set "ROOT_DIR=%ROOT_DIR:~0,-1%"

powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT_DIR%\wasm\setup-horizon.ps1" %* || exit /b 1

where cargo >nul 2>&1 || (
  echo ERROR: Rust/Cargo not found. Install Rust 1.95+ from https://rustup.rs
  exit /b 1
)

where rustup >nul 2>&1 && (
  rustup target list --installed | findstr /x "wasm32-unknown-unknown" >nul 2>&1 || (
    echo [MAUVE-WEB] Installing wasm32-unknown-unknown target...
    rustup target add wasm32-unknown-unknown || exit /b 1
  )
)

echo [MAUVE-WEB] Building web\wasm\mauve-worldgen.wasm (SIMD128 + bulk-memory)...
pushd "%ROOT_DIR%\wasm"
set "RUSTFLAGS=-C target-feature=+simd128,+bulk-memory"
cargo build --target wasm32-unknown-unknown --release || (popd & exit /b 1)
popd

if not exist "%ROOT_DIR%\web\wasm" mkdir "%ROOT_DIR%\web\wasm"
copy /y "%ROOT_DIR%\wasm\target\wasm32-unknown-unknown\release\mauve_worldgen.wasm" "%ROOT_DIR%\web\wasm\mauve-worldgen.wasm" >nul
echo [MAUVE-WEB] Build complete: web\wasm\mauve-worldgen.wasm
exit /b 0
