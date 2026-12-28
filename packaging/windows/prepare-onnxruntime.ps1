param([switch]$Cuda)

$ErrorActionPreference = 'Stop'

$runtimeName = 'onnxruntime-win-x64-1.24.2'
$sha256 = '8e3e9c826375352e29cb2614fe44f3d7a4b0ff7b8028ad7a456af9d949a7e8b0'
if ($Cuda) {
    $runtimeName = 'onnxruntime-win-x64-gpu-1.24.2'
    $sha256 = '4152b67ea67405cf642fdc484a4e24fb1d9bfda7a78dfd5f756c73812a40bdcd'
}
$archive = Join-Path $env:RUNNER_TEMP "$runtimeName.zip"
Invoke-WebRequest -Uri "https://github.com/microsoft/onnxruntime/releases/download/v1.24.2/$runtimeName.zip" -OutFile $archive
if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $sha256) {
    throw 'ONNX Runtime archive checksum mismatch'
}

Expand-Archive -LiteralPath $archive -DestinationPath $env:RUNNER_TEMP
$runtime = Join-Path $env:RUNNER_TEMP $runtimeName
$libDir = Join-Path $runtime 'lib'
"ORT_LIB_LOCATION=$libDir" >> $env:GITHUB_ENV
'ORT_PREFER_DYNAMIC_LINK=1' >> $env:GITHUB_ENV
