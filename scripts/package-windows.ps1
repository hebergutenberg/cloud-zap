# Packages Cloud Zap for Windows:
# 1. Portable ZIP: dist\CloudZap-Portable-win64.zip (includes cloud-zap-portable.txt)
# 2. Inno Setup Installer: dist\CloudZap-Setup.exe (if Inno Setup iscc.exe is installed)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root 'target\release'
$exe = Join-Path $release 'cloud-zap.exe'
if (-not (Test-Path $exe)) {
    throw "Release binary not found at $exe. Run 'cargo build --release' first."
}

$dist = Join-Path $root 'dist'
$portableDir = Join-Path $dist 'CloudZap-Portable-win64'
New-Item -ItemType Directory -Force $dist | Out-Null
if (Test-Path $portableDir) { Remove-Item $portableDir -Recurse -Force }
New-Item -ItemType Directory -Force $portableDir | Out-Null

Copy-Item $exe (Join-Path $portableDir 'cloud-zap.exe')
Set-Content -Encoding ascii (Join-Path $portableDir 'cloud-zap-portable.txt') "Cloud Zap Portable Mode`r`n"

$ct2 = Join-Path $root 'vendor\ctranslate2-4.8.4'
foreach ($dll in 'ctranslate2.dll', 'libiomp5md.dll') {
    $src = Join-Path $ct2 $dll
    if (Test-Path $src) {
        Copy-Item $src (Join-Path $portableDir $dll)
    }
}
$pdfium = Join-Path $root 'vendor\pdfium\pdfium.dll'
if (Test-Path $pdfium) {
    Copy-Item $pdfium (Join-Path $portableDir 'pdfium.dll')
}

$zipPath = Join-Path $dist 'CloudZap-Portable-win64.zip'
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$portableDir\*" -DestinationPath $zipPath -CompressionLevel Optimal
Write-Host "Portable package created: $zipPath"

$iscc = Get-Command iscc -ErrorAction SilentlyContinue
if (-not $iscc) {
    foreach ($candidate in @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )) {
        if (Test-Path $candidate) { $iscc = Get-Item $candidate; break }
    }
}
if ($iscc) {
    $iss = Join-Path $root 'packaging\windows\cloud-zap.iss'
    & $iscc $iss
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup build failed with exit code $LASTEXITCODE" }
    Write-Host "Installer created: $(Join-Path $dist 'CloudZap-Setup.exe')"
} else {
    Write-Host "Inno Setup (iscc.exe) not installed — skipped CloudZap-Setup.exe (script ready at packaging\windows\cloud-zap.iss)."
}
