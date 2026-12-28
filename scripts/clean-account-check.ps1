# Clean-account Windows release verification (T10h.9, Q6).
# Usage: pwsh scripts/clean-account-check.ps1 -ZipPath <Yori-windows-x86_64.zip>
param(
    [Parameter(Mandatory = $true)]
    [string]$ZipPath
)

$ErrorActionPreference = 'Stop'
$CleanRoot = Join-Path $env:TEMP ("yori clean check " + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $CleanRoot | Out-Null

try {
    Expand-Archive -Path $ZipPath -DestinationPath $CleanRoot -Force

    $YoriExe = Join-Path $CleanRoot 'Yori.exe'
    $HelperDll = Join-Path $CleanRoot 'YoriBrowser.dll'
    foreach ($req in @($YoriExe, $HelperDll, (Join-Path $CleanRoot 'LICENSE-MIT'), (Join-Path $CleanRoot 'THIRD_PARTY_NOTICES.md'))) {
        if (-not (Test-Path $req)) {
            throw "Release archive missing required file: $req"
        }
    }

    $env:YORI_APP_HOME = Join-Path $CleanRoot 'app-home'
    $env:YORI_CONFIG_HOME = Join-Path $CleanRoot 'config-home'
    $ver = (& $YoriExe --version | Out-String).Trim()
    Write-Host "Yori.exe --version: $ver"
    if (-not $ver.StartsWith('yori-app ')) {
        throw "Unexpected Yori.exe --version output: $ver"
    }
    Write-Host "Clean-account Windows check passed."
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $CleanRoot
}
