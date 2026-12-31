param(
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$Destination
)

if (-not (Test-Path -LiteralPath $Binary)) {
    throw "Binary not found: $Binary"
}

$stage = Join-Path $env:RUNNER_TEMP "sotto-portable-$([guid]::NewGuid().ToString('n'))"
New-Item -ItemType Directory -Path $stage -Force | Out-Null

try {
    Copy-Item -LiteralPath $Binary -Destination (Join-Path $stage "Sotto.exe") -Force
    @"
Sotto (portable)

Run Sotto.exe from any folder. Requires Microsoft Edge WebView2
(usually already installed on Windows 10/11).

App data (settings, models cache) uses the same locations as the
installer build (%APPDATA% / LocalAppData), not the folder next to the exe.
"@ | Set-Content -Path (Join-Path $stage "PORTABLE.txt") -Encoding utf8

    if (Test-Path -LiteralPath $Destination) {
        Remove-Item -LiteralPath $Destination -Force
    }
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $Destination -CompressionLevel Optimal
}
finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}