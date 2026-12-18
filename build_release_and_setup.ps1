<#
.SYNOPSIS
    Builds Reviva NexGen AtmosPlayer (Release), runs workspace tests,
    packages the Portable Win64 ZIP, and compiles the Inno Setup installer (.exe).
#>
param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $Root

Write-Host "=== Reviva NexGen AtmosPlayer - Release & Setup Builder ===" -ForegroundColor Cyan

# Locate Cargo
$Cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
if (-not (Test-Path $Cargo)) {
    $Cargo = "cargo"
}

# Ensure MSVC x64 linker environment is initialized if link.exe is missing
if (-not (Get-Command "link.exe" -ErrorAction SilentlyContinue)) {
    $Vcvars = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    if (-not (Test-Path $Vcvars)) {
        $Vcvars = "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
    }
    if (Test-Path $Vcvars) {
        Write-Host "Initializing MSVC x64 environment..." -ForegroundColor Yellow
        $envDump = cmd /c "`"$Vcvars`" && set"
        foreach ($line in $envDump) {
            if ($line -match "^([^=]+)=(.*)$") {
                [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2], "Process")
            }
        }
    }
}

if (-not $SkipTests) {
    Write-Host "`n[1/4] Running workspace tests..." -ForegroundColor Green
    & $Cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "Workspace tests failed." }
}

Write-Host "`n[2/4] Building release binary..." -ForegroundColor Green
& $Cargo build --workspace --release
if ($LASTEXITCODE -ne 0) { throw "Release build failed." }

$ExePath = Join-Path $Root "target\release\nexgen_desktop_rust.exe"
if (-not (Test-Path $ExePath)) {
    throw "Release executable not found at $ExePath"
}

# Package Portable Win64 ZIP
Write-Host "`n[3/4] Creating Portable Win64 ZIP..." -ForegroundColor Green
$OutputDir = Join-Path $Root "Output"
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$StageDir = Join-Path $OutputDir "Reviva-NexGen-AtmosPlayer-Portable-v1.0.1-win64"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "models") | Out-Null

Copy-Item $ExePath (Join-Path $StageDir "Reviva-NexGen-AtmosPlayer.exe")
Copy-Item (Join-Path $Root "assets\app_icon.ico") $StageDir
Copy-Item (Join-Path $Root "TERMS_OF_USE.txt") $StageDir
Copy-Item (Join-Path $Root "LICENSE") $StageDir
if (Test-Path (Join-Path $Root "models\deepfilternet3.onnx")) {
    Copy-Item (Join-Path $Root "models\deepfilternet3.onnx") (Join-Path $StageDir "models")
}
if (Test-Path (Join-Path $Root "models\IRC_1002_C.bin")) {
    Copy-Item (Join-Path $Root "models\IRC_1002_C.bin") (Join-Path $StageDir "models")
}
if (Test-Path (Join-Path $Root "models\README.md")) {
    Copy-Item (Join-Path $Root "models\README.md") (Join-Path $StageDir "models")
}

$ZipPath = Join-Path $OutputDir "Reviva-NexGen-AtmosPlayer-Portable-v1.0.1-win64.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath
Remove-Item -Recurse -Force $StageDir
Write-Host "Portable ZIP created: $ZipPath" -ForegroundColor Cyan

# Build Inno Setup Installer
Write-Host "`n[4/4] Building Windows Setup Installer (Inno Setup 6)..." -ForegroundColor Green
$IsccCandidates = @(
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe",
    (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
)
$Iscc = $IsccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $Iscc) {
    $cmdIscc = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($cmdIscc) { $Iscc = $cmdIscc.Source }
}

if ($Iscc) {
    & $Iscc (Join-Path $Root "installer.iss")
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed." }
    Write-Host "Setup EXE created in: $OutputDir\Reviva-NexGen-AtmosPlayer-Setup-v1.0.1.exe" -ForegroundColor Green
} else {
    Write-Warning "Inno Setup 6 (ISCC.exe) was not found. Portable ZIP was created, and you can install Inno Setup 6 with: winget install JRSoftware.InnoSetup"
}
