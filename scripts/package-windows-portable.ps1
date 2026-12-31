param(
    [Parameter(Mandatory = $true)][string]$ReleaseDir,
    [Parameter(Mandatory = $true)][string]$Destination,
    [string]$ProductName = "Sotto"
)

$ErrorActionPreference = "Stop"
$releaseDir = (Resolve-Path -LiteralPath $ReleaseDir).Path

$binary = Join-Path $releaseDir "sotto.exe"
if (-not (Test-Path -LiteralPath $binary)) {
    throw "Release binary not found: $binary"
}

$stage = Join-Path $env:RUNNER_TEMP "sotto-portable-$([guid]::NewGuid().ToString('n'))"
New-Item -ItemType Directory -Path $stage -Force | Out-Null

try {
    Copy-Item -LiteralPath $binary -Destination (Join-Path $stage "$ProductName.exe") -Force
    $dlls = Get-ChildItem -LiteralPath $releaseDir -Filter "*.dll" -ErrorAction SilentlyContinue
    foreach ($dll in $dlls) {
        Copy-Item -LiteralPath $dll.FullName -Destination $stage -Force
    }

    @"
Sotto (portable)

Run $ProductName.exe from this folder. Requires Microsoft Edge WebView2
(usually already installed on Windows 10/11). If the app does not start,
install the Evergreen runtime:
https://go.microsoft.com/fwlink/p/?LinkId=2124703

Keep all files from this zip together ($ProductName.exe plus any .dll).

App data (settings, models) uses %APPDATA%\Sotto, same as the installer build.
"@ | Set-Content -Path (Join-Path $stage "PORTABLE.txt") -Encoding utf8

    if (Test-Path -LiteralPath $Destination) {
        Remove-Item -LiteralPath $Destination -Force
    }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $Destination -CompressionLevel Optimal
}
finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}