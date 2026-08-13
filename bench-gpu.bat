@echo off
setlocal
rem Benchmark Parakeet int8 with the ONNX Runtime CUDA provider.
rem CUDA_PATH is normally set by the NVIDIA CUDA Toolkit installer.
rem A project-local cuDNN wheel can be installed with:
rem   py -m pip install --no-deps --target runtime nvidia-cudnn-cu12

if not defined CUDA_PATH (
    for /f "delims=" %%D in ('dir /b /ad /o-n "%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\v12.*" 2^>nul') do if not defined CUDA_PATH set "CUDA_PATH=%ProgramFiles%\NVIDIA GPU Computing Toolkit\CUDA\%%D"
)

if not defined CUDA_PATH (
    echo CUDA_PATH is not set. Install the CUDA 12 toolkit or set CUDA_PATH.
    exit /b 1
)

rem NVIDIA's Windows installer uses:
rem   %ProgramFiles%\NVIDIA\CUDNN\v9.x\bin\12.x\x64
set "CUDNN_BIN="
for /f "delims=" %%V in ('dir /b /ad /o-n "%ProgramFiles%\NVIDIA\CUDNN\v9.*" 2^>nul') do if not defined CUDNN_ROOT set "CUDNN_ROOT=%ProgramFiles%\NVIDIA\CUDNN\%%V"
if defined CUDNN_ROOT (
    for /f "delims=" %%V in ('dir /b /ad /o-n "%CUDNN_ROOT%\bin\12.*" 2^>nul') do if not defined CUDNN_BIN set "CUDNN_BIN=%CUDNN_ROOT%\bin\%%V\x64"
)
if defined CUDNN_BIN if not exist "%CUDNN_BIN%\cudnn64_9.dll" set "CUDNN_BIN="

rem Fall back to the optional project-local Python wheel.
if not defined CUDNN_BIN set "CUDNN_BIN=%~dp0runtime\nvidia\cudnn\bin"
if not exist "%CUDNN_BIN%\cudnn64_9.dll" set "CUDNN_BIN="

if not defined CUDNN_BIN (
    echo cuDNN 9 was not found in the project runtime or NVIDIA setup folders.
    echo Install the NVIDIA cuDNN 9 setup, or run:
    echo   py -m pip install --no-deps --target runtime nvidia-cudnn-cu12
    exit /b 1
)

set "PATH=%CUDA_PATH%\bin;%CUDNN_BIN%;%PATH%"
set "RUST_LOG=grunt_bone_rs=info,transcribe_rs=warn,ort=warn"
cd /d "%~dp0"

if not exist "target\release\grunt-bone-rs.exe" (
    echo The release executable is missing. Run build-gpu.bat first.
    exit /b 1
)

target\release\grunt-bone-rs.exe bench --gpu
