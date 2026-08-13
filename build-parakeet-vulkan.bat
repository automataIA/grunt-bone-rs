@echo off
rem Parakeet ONNX su GPU via il Vulkan EP plugin (onnx-vulkan-rs).
rem App completa (feature `ui`: tray/daemon) — al doppio-click usa la GPU senza
rem env vars. load-dynamic: nessun download ORT, carica onnxruntime.dll a runtime.
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
set "PROJECT_DIR=%~dp0"
set "TOOLS_DIR=%PROJECT_DIR%tools"
set "TARGET_DIR=%TEMP%\grunt-bone-rs-parakeet-vulkan-target"
set "PATH=%TOOLS_DIR%\cmake-4.3.3-windows-x86_64\bin;%TOOLS_DIR%;%PATH%"
set "LIBCLANG_PATH=%TOOLS_DIR%"
set "RUSTC=%USERPROFILE%\.cargo\bin\rustc.exe"
set "RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc"
cd /d "%PROJECT_DIR%"
cargo build --release --features parakeet-vulkan --target-dir "%TARGET_DIR%"
if %errorlevel% neq 0 exit /b %errorlevel%
copy /y "%TARGET_DIR%\release\grunt-bone-rs.exe" "%PROJECT_DIR%grunt-bone-rs-parakeet-vulkan.exe"
echo Built: %PROJECT_DIR%grunt-bone-rs-parakeet-vulkan.exe
