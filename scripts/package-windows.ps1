[CmdletBinding()]
param(
    [string]$Version = "",
    [string]$Arch = "x64",
    [switch]$DebugBuild,
    [switch]$Build,
    [switch]$SkipInstaller,
    [string]$BinaryPath = ""
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$DistDir = Join-Path $RepoRoot "dist"

function Resolve-WorkspaceVersion {
    param([string]$CargoTomlPath)
    $inWorkspacePackage = $false
    foreach ($line in Get-Content -Path $CargoTomlPath) {
        if ($line -match '^\s*\[workspace\.package\]\s*$') {
            $inWorkspacePackage = $true
            continue
        }
        if ($inWorkspacePackage -and $line -match '^\s*\[') {
            break
        }
        if ($inWorkspacePackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
            return $Matches[1]
        }
    }
    return "0.1.0"
}

function Write-Sha256File {
    param([string]$FilePath)
    $hash = (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $fileName = Split-Path -Path $FilePath -Leaf
    $shaPath = "$FilePath.sha256"
    $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    [System.IO.File]::WriteAllText($shaPath, "$hash  $fileName`n", $utf8NoBom)
    return $shaPath
}

function Find-MakeNsis {
    $cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }
    $candidates = @(
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
        "${env:ProgramFiles}\NSIS\makensis.exe"
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -Path $candidate -PathType Leaf)) {
            return $candidate
        }
    }
    return $null
}

if ([string]::IsNullOrWhiteSpace($Version)) {
    $Version = Resolve-WorkspaceVersion -CargoTomlPath (Join-Path $RepoRoot "Cargo.toml")
}
$Version = $Version.TrimStart("v")

$Profile = if ($DebugBuild) { "debug" } else { "release" }
if ([string]::IsNullOrWhiteSpace($BinaryPath)) {
    $BinaryPath = Join-Path $RepoRoot "target\$Profile\openmath-desktop.exe"
}

if ($Build -or -not (Test-Path -Path $BinaryPath -PathType Leaf)) {
    Write-Host "Building openmath-desktop ($Profile)..."
    Push-Location $RepoRoot
    try {
        if ($DebugBuild) {
            & cargo build -p openmath-desktop
        } else {
            & cargo build --release -p openmath-desktop
        }
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "Using existing binary: $BinaryPath"
}

if (-not (Test-Path -Path $BinaryPath -PathType Leaf)) {
    throw "Expected binary not found at $BinaryPath"
}

New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

$BaseName = "OpenMathWord-$Version-windows-$Arch"
$StandaloneExe = Join-Path $DistDir "$BaseName.exe"
$PortableZip = Join-Path $DistDir "$BaseName.zip"
$SetupExe = Join-Path $DistDir "$BaseName-setup.exe"

Copy-Item -Path $BinaryPath -Destination $StandaloneExe -Force
$StandaloneSha = Write-Sha256File -FilePath $StandaloneExe

$TempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("openmathword-pkg-" + [System.Guid]::NewGuid().ToString("N"))
$ZipStage = Join-Path $TempRoot "zip"
New-Item -ItemType Directory -Path $ZipStage -Force | Out-Null

try {
    Copy-Item -Path $StandaloneExe -Destination (Join-Path $ZipStage "OpenMathWord.exe") -Force
    $ReadmePath = Join-Path $RepoRoot "README.md"
    if (Test-Path -Path $ReadmePath -PathType Leaf) {
        Copy-Item -Path $ReadmePath -Destination (Join-Path $ZipStage "README.md") -Force
    }
    if (Test-Path -Path $PortableZip) {
        Remove-Item -Path $PortableZip -Force
    }
    Compress-Archive -Path (Join-Path $ZipStage "*") -DestinationPath $PortableZip -Force
    $ZipSha = Write-Sha256File -FilePath $PortableZip

    $SetupSha = $null
    if (-not $SkipInstaller) {
        $MakeNsis = Find-MakeNsis
        if ($MakeNsis) {
            Write-Host "Building NSIS installer with $MakeNsis..."
            $IconPath = Join-Path $RepoRoot "assets\brand\icon.ico"
            $IconLines = ""
            if (Test-Path -Path $IconPath -PathType Leaf) {
                $IconLines = "Icon `"$IconPath`"`r`nUninstallIcon `"$IconPath`""
            }

            $NsiScript = @"
Unicode true
Name "OpenMathWord"
OutFile "$SetupExe"
InstallDir "`$LOCALAPPDATA\Programs\OpenMathWord"
InstallDirRegKey HKCU "Software\OpenMathWord" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
$IconLines

Page directory
Page instfiles
UninstPage confirm
UninstPage instfiles

Section "OpenMathWord" SecMain
    SetOutPath "`$INSTDIR"
    File "/oname=OpenMathWord.exe" "$StandaloneExe"

    WriteRegStr HKCU "Software\OpenMathWord" "InstallDir" "`$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "DisplayName" "OpenMathWord"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "DisplayVersion" "$Version"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "Publisher" "Nam088"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "DisplayIcon" "`$INSTDIR\OpenMathWord.exe"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "UninstallString" '"`$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord" "NoRepair" 1

    CreateDirectory "`$SMPROGRAMS\OpenMathWord"
    CreateShortcut "`$SMPROGRAMS\OpenMathWord\OpenMathWord.lnk" "`$INSTDIR\OpenMathWord.exe"
    CreateShortcut "`$SMPROGRAMS\OpenMathWord\Uninstall OpenMathWord.lnk" "`$INSTDIR\Uninstall.exe"
    CreateShortcut "`$DESKTOP\OpenMathWord.lnk" "`$INSTDIR\OpenMathWord.exe"

    WriteUninstaller "`$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
    Delete "`$SMPROGRAMS\OpenMathWord\OpenMathWord.lnk"
    Delete "`$SMPROGRAMS\OpenMathWord\Uninstall OpenMathWord.lnk"
    RMDir "`$SMPROGRAMS\OpenMathWord"
    Delete "`$DESKTOP\OpenMathWord.lnk"
    Delete "`$INSTDIR\OpenMathWord.exe"
    Delete "`$INSTDIR\Uninstall.exe"
    RMDir "`$INSTDIR"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenMathWord"
    DeleteRegKey HKCU "Software\OpenMathWord"
SectionEnd
"@
            $NsiPath = Join-Path $TempRoot "installer.nsi"
            $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
            [System.IO.File]::WriteAllText($NsiPath, $NsiScript, $utf8NoBom)

            & $MakeNsis /V2 $NsiPath
            if ($LASTEXITCODE -ne 0) {
                throw "makensis failed with exit code $LASTEXITCODE"
            }
            $SetupSha = Write-Sha256File -FilePath $SetupExe
        } else {
            Write-Host "Notice: makensis not found; skipping optional NSIS setup installer."
        }
    }
} finally {
    if (Test-Path -Path $TempRoot) {
        Remove-Item -Path $TempRoot -Recurse -Force
    }
}

Write-Host "Packaged Windows artifacts:"
Write-Host "  EXE:      $StandaloneExe"
Write-Host "  EXE SHA:  $StandaloneSha"
Write-Host "  ZIP:      $PortableZip"
Write-Host "  ZIP SHA:  $ZipSha"
if ($SetupSha) {
    Write-Host "  SETUP:    $SetupExe"
    Write-Host "  SETUP SHA:$SetupSha"
}
