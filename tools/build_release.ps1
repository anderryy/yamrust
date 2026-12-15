# Windows x64. Use MSVC or LLVM-MinGW (LLD supports --delayload).
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$priorLoader = $env:YAMRUST_WEBVIEW2_LOADER
$priorPayload = $env:YAMRUST_SETUP_PAYLOAD
Push-Location -LiteralPath $root
try {
    $hostLine = rustc -vV | Select-String '^host: '
    $triple = "$hostLine" -replace '^host: ', ''
    if ($triple -notin 'x86_64-pc-windows-gnu','x86_64-pc-windows-msvc') {
        throw "Expected a Windows x64 Rust host, got $triple"
    }
    $metadata = cargo metadata --format-version 1 --locked --filter-platform $triple
    if ($LASTEXITCODE) {throw 'Could not resolve locked dependencies'}
    $workspace = $metadata | ConvertFrom-Json
    $packages = $workspace.packages
    if ($triple.EndsWith('-gnu')) {
        $sdk = @($packages | Where-Object name -eq 'webview2-com-sys')
        if ($sdk.Count -ne 1) {throw 'Expected one WebView2 SDK version'}
        $loader = Join-Path (Split-Path -Parent $sdk[0].manifest_path) 'x64\WebView2Loader.dll'
        $signature = Get-AuthenticodeSignature -LiteralPath $loader
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(^|, )CN=Microsoft Corporation(,|$)') {
            throw 'Microsoft WebView2 loader signature check failed'
        }
        $env:YAMRUST_WEBVIEW2_LOADER = $loader
    }

    $env:YAMRUST_SETUP_PAYLOAD = $null
    cargo build --locked --release --bin yamrust
    if ($LASTEXITCODE) {throw 'Client build failed'}
    $release = Join-Path $workspace.target_directory 'release'
    Copy-Item -Recurse -Force ui,assets $release
    $payload = Join-Path $release 'yamrust_payload.bin'
    & "$PSScriptRoot\pack_payload.ps1" -OutFile $payload -ClientExe (Join-Path $release 'yamrust.exe')
    $env:YAMRUST_SETUP_PAYLOAD = $payload
    cargo build --locked --release --bin yamrust-setup
    if ($LASTEXITCODE) {throw 'Installer build failed'}

    # An external DLL left in target/release must not hide a broken package.
    $check = Join-Path $root ('target\verify-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $check | Out-Null
    foreach ($name in 'yamrust.exe','yamrust-setup.exe') {
        $exe = Join-Path $check $name
        Copy-Item -LiteralPath (Join-Path $release $name) -Destination $exe
        $proc = Start-Process -FilePath $exe -ArgumentList '--check-webview' -WorkingDirectory $check -WindowStyle Hidden -PassThru
        if (-not $proc.WaitForExit(20000) -or $proc.ExitCode -ne 0) {
            throw "Standalone WebView2 check failed for $name"
        }
        Write-Host "Standalone WebView2 check passed for $name"
        Remove-Item -LiteralPath $exe
    }
    [IO.Directory]::Delete($check)
} finally {
    $env:YAMRUST_WEBVIEW2_LOADER = $priorLoader
    $env:YAMRUST_SETUP_PAYLOAD = $priorPayload
    Pop-Location
}
