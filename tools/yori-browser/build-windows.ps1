# Build YoriBrowser.dll for Windows x86_64 against pinned CEF 156 minimal.
# Usage: pwsh tools/yori-browser/build-windows.ps1 -OutDir <dir>
param(
    [Parameter(Mandatory = $true)]
    [string]$OutDir
)

$ErrorActionPreference = 'Stop'
$CefVersion = '156.0.35%2Bgee5e2fa%2Bchromium-156.0.8078.149'
$CefUrl = "https://cef-builds.spotifycdn.com/cef_binary_${CefVersion}_windows64_minimal.tar.xz"
$CefSha256 = '4220c0606d745d0b1e2f0e268dedb98843137e22466efde4e190094d9ea89699'
$CacheRoot = Join-Path $env:LOCALAPPDATA 'yori\cef-156.0.35-windows64'

if (-not (Test-Path (Join-Path $CacheRoot 'Release\libcef.lib'))) {
    $tmp = Join-Path $env:TEMP ("yori-cef-win-" + [System.Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    try {
        $tarball = Join-Path $tmp 'cef.tar.xz'
        curl.exe -fsSL $CefUrl -o $tarball
        $got = (Get-FileHash -Algorithm SHA256 $tarball).Hash.ToLowerInvariant()
        if ($got -ne $CefSha256) {
            throw "CEF Windows SHA-256 mismatch: got $got, expected $CefSha256"
        }
        New-Item -ItemType Directory -Force -Path $CacheRoot | Out-Null
        tar.exe -xJf $tarball -C $CacheRoot --strip-components=1
    } finally {
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $tmp
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$OutDll = Join-Path $OutDir 'YoriBrowser.dll'

& cl.exe /nologo /LD /O2 /EHsc /std:c++17 `
    /DWIN32 /D_WINDOWS /DUNICODE /D_UNICODE `
    "/I$ScriptDir" "/I$CacheRoot" `
    (Join-Path $ScriptDir 'win_main.cpp') `
    "/Fe:$OutDll" `
    /link "/LIBPATH:$(Join-Path $CacheRoot 'Release')" `
    libcef.lib user32.lib shell32.lib advapi32.lib bcrypt.lib

if ($LASTEXITCODE -ne 0) {
    throw "cl.exe failed with exit code $LASTEXITCODE"
}
Write-Host "Built $OutDll"
