@echo off
setlocal
rem Parakeet int8 ONNX Runtime CUDA build with automatic CPU fallback.
rem Requires Visual Studio Build Tools/Windows SDK for the GPUI application.
rem At runtime ONNX Runtime CUDA also needs compatible NVIDIA CUDA and cuDNN
rem libraries on PATH.

call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 exit /b %errorlevel%

rem Prefer the user's current Rustup toolchain over an older system-wide Rust.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
set "RUSTC=%USERPROFILE%\.cargo\bin\rustc.exe"
set "RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc"

cd /d "%~dp0"
cargo build --release --features gpu
if errorlevel 1 exit /b %errorlevel%

echo Built: %~dp0target\release\grunt-bone-rs.exe
echo Run GPU: bench-gpu.bat
echo Run CPU: target\release\grunt-bone-rs.exe bench --cpu
