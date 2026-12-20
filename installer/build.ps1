[CmdletBinding()]
param(
    [switch]$Portable
)

$ErrorActionPreference = 'Stop'

function Get-AppVersion {
    param([string]$ManifestPath)

    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        throw "Workspace manifest not found at '$ManifestPath'."
    }

    $content = Get-Content -LiteralPath $ManifestPath -Raw
    if ($content -match '(?m)^\s*version\s*=\s*"([^"]+)"') {
        return $Matches[1]
    }

    throw "Could not parse package version from '$ManifestPath'."
}

function Find-Iscc {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }

    $candidates = @()
    if ($env:LOCALAPPDATA) {
        $candidates += (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    }
    if (${env:ProgramFiles(x86)}) {
        $candidates += (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
    }
    if ($env:ProgramFiles) {
        $candidates += (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    }

    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) {
            return $candidate
        }
    }

    throw "Inno Setup 6 compiler (ISCC.exe) was not found. Install it with:`n  winget install -e --id JRSoftware.InnoSetup"
}

function Write-ArtifactSummary {
    param(
        [string]$Label,
        [string]$ArtifactPath
    )

    $item = Get-Item -LiteralPath $ArtifactPath
    $hash = (Get-FileHash -LiteralPath $ArtifactPath -Algorithm SHA256).Hash
    $sizeMb = [math]::Round($item.Length / 1MB, 2)

    Write-Host ""
    Write-Host "[$Label]" -ForegroundColor Green
    Write-Host "  Path:   $($item.FullName)"
    Write-Host "  Size:   $($item.Length) bytes ($sizeMb MB)"
    Write-Host "  SHA256: $hash"
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $repoRoot 'Cargo.toml'
$issPath = Join-Path $PSScriptRoot 'app.iss'
$outputDir = Join-Path $PSScriptRoot 'output'

$appVersion = Get-AppVersion -ManifestPath $manifestPath
Write-Host "Building Familion v$appVersion for Windows..." -ForegroundColor Cyan

Push-Location $repoRoot
try {
    & cargo build -p umuryango-app --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build -p umuryango-app --release failed with exit code $LASTEXITCODE."
    }
}
finally {
    Pop-Location
}

$releaseExe = Join-Path $repoRoot 'target\release\familion.exe'
if (-not (Test-Path -LiteralPath $releaseExe)) {
    throw "Expected release binary not found at '$releaseExe'."
}

$isccPath = Find-Iscc
Write-Host "Using Inno Setup compiler: $isccPath" -ForegroundColor Cyan

if (-not (Test-Path -LiteralPath $outputDir)) {
    New-Item -ItemType Directory -Path $outputDir | Out-Null
}

& $isccPath "/DAppVersion=$appVersion" $issPath
if ($LASTEXITCODE -ne 0) {
    throw "ISCC.exe failed with exit code $LASTEXITCODE."
}

$setupExe = Join-Path $outputDir "familion-$appVersion-windows-setup.exe"
if (-not (Test-Path -LiteralPath $setupExe)) {
    throw "Expected installer executable not found at '$setupExe'."
}
Write-ArtifactSummary -Label 'Windows Installer' -ArtifactPath $setupExe

if ($Portable) {
    $portableZip = Join-Path $outputDir "familion-$appVersion-windows-portable.zip"
    $stagingDir = Join-Path $outputDir "_portable_staging_$appVersion"

    if (Test-Path -LiteralPath $stagingDir) {
        Remove-Item -LiteralPath $stagingDir -Recurse -Force
    }

    New-Item -ItemType Directory -Path $stagingDir | Out-Null
    try {
        Copy-Item -LiteralPath $releaseExe -Destination (Join-Path $stagingDir 'familion.exe')

        $faLicense = Join-Path $repoRoot 'assets\fontawesome\LICENSE.txt'
        if (Test-Path -LiteralPath $faLicense) {
            $licensesDir = Join-Path $stagingDir 'licenses'
            New-Item -ItemType Directory -Path $licensesDir | Out-Null
            Copy-Item -LiteralPath $faLicense -Destination (Join-Path $licensesDir 'FONTAWESOME-LICENSE.txt')
        }

        if (Test-Path -LiteralPath $portableZip) {
            Remove-Item -LiteralPath $portableZip -Force
        }

        Compress-Archive -Path (Join-Path $stagingDir '*') -DestinationPath $portableZip -CompressionLevel Optimal -Force
    }
    finally {
        if (Test-Path -LiteralPath $stagingDir) {
            Remove-Item -LiteralPath $stagingDir -Recurse -Force
        }
    }

    Write-ArtifactSummary -Label 'Windows Portable ZIP' -ArtifactPath $portableZip
}
