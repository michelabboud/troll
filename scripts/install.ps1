# Install troll (Windows x86_64) from GitHub Releases with mandatory SHA-256 verification.
#
# Usage:
#   irm https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.ps1 | iex
#
# Optional environment variables:
#   TROLL_VERSION         Tag to install (e.g. v0.3.2). Defaults to latest release.
#   TROLL_INSTALL_DIR     Destination directory. Defaults to "$env:LOCALAPPDATA\Programs\troll".
#   TROLL_NO_PATH_MODIFY  Set to "1" to skip adding the install directory to user PATH.

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'michelabboud/troll'
$InstallDir = if ($env:TROLL_INSTALL_DIR) { $env:TROLL_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\troll' }

if ($env:TROLL_VERSION) {
    $Tag = $env:TROLL_VERSION
    if (-not $Tag.StartsWith('v')) { $Tag = "v$Tag" }
} else {
    $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ 'User-Agent' = 'troll-installer' }
    $Tag = $Release.tag_name
    if (-not $Tag) {
        throw "Could not resolve latest release tag for $Repo"
    }
}

$Archive = "troll-$Tag-x86_64-windows.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("troll-install-" + [System.Guid]::NewGuid().ToString('N'))

New-Item -ItemType Directory -Force -Path $TempDir | Out-Null
try {
    $ArchivePath = Join-Path $TempDir $Archive
    $SumsPath = Join-Path $TempDir 'SHA256SUMS.txt'

    Write-Host "Downloading $Archive..."
    Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath
    Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath

    $ExpectedLine = Get-Content -LiteralPath $SumsPath | Where-Object { $_ -match "\s+$([regex]::Escape($Archive))$" } | Select-Object -First 1
    if (-not $ExpectedLine) {
        throw "Checksum for $Archive not found in SHA256SUMS.txt"
    }
    $Expected = ($ExpectedLine -split '\s+')[0].ToLowerInvariant()
    $Actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $ArchivePath).Hash.ToLowerInvariant()
    if ($Actual -ne $Expected) {
        throw "SHA-256 mismatch for $Archive`n  expected: $Expected`n  actual:   $Actual"
    }
    Write-Host "Verified SHA-256: $Actual"

    $ExtractDir = Join-Path $TempDir 'pkg'
    Expand-Archive -LiteralPath $ArchivePath -DestinationPath $ExtractDir -Force

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $Dest = Join-Path $InstallDir 'troll.exe'
    $Candidate = Join-Path $ExtractDir 'troll.exe'
    $Version = & $Candidate --version
    if ($LASTEXITCODE -ne 0 -or "$Version".Trim() -cne "troll $($Tag.Substring(1))") {
        throw "Downloaded troll.exe failed the version check for $Tag"
    }
    $Staged = Join-Path $InstallDir ('.troll-' + [System.Guid]::NewGuid().ToString('N') + '.exe')
    Copy-Item -LiteralPath $Candidate -Destination $Staged
    try {
        if ([System.IO.File]::Exists($Dest)) {
            [System.IO.File]::Replace($Staged, $Dest, [System.Management.Automation.Language.NullString]::Value)
        } else {
            [System.IO.File]::Move($Staged, $Dest)
        }
    } catch {
        throw "Could not replace $Dest. If Troll is running, use troll upgrade. $($_.Exception.Message)"
    } finally {
        if (Test-Path -LiteralPath $Staged) { Remove-Item -LiteralPath $Staged -Force }
    }

    if ($env:TROLL_NO_PATH_MODIFY -ne '1') {
        $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        $Entries = if ($UserPath) { $UserPath -split ';' } else { @() }
        if ($Entries -notcontains $InstallDir) {
            $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
            [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
            $env:Path = "$env:Path;$InstallDir"
            Write-Host "Added $InstallDir to your user PATH (open a new terminal if needed)."
        }
    }

    Write-Host "Installed $Dest ($Version)"
} finally {
    Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
}
