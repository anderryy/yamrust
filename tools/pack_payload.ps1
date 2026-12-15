param(
  [string]$OutFile = (Join-Path $PSScriptRoot "..\target\release\yamrust_payload.bin"),
  [string]$ClientExe = (Join-Path $PSScriptRoot "..\target\release\yamrust.exe")
)

$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$files = @(
  @{ Src = $ClientExe; Rel = "yamrust.exe" },
  @{ Src = "$root\ui\index.html"; Rel = "ui/index.html" },
  @{ Src = "$root\ui\tokens.css"; Rel = "ui/tokens.css" },
  @{ Src = "$root\ui\base.css"; Rel = "ui/base.css" },
  @{ Src = "$root\ui\app.css"; Rel = "ui/app.css" },
  @{ Src = "$root\ui\app.js"; Rel = "ui/app.js" },
  @{ Src = "$root\assets\icon.ico"; Rel = "assets/icon.ico" },
  @{ Src = "$root\assets\icon_64.png"; Rel = "assets/icon_64.png" },
  @{ Src = "$root\assets\icon_64.rgba"; Rel = "assets/icon_64.rgba" },
  @{ Src = "$root\assets\icon_256.png"; Rel = "assets/icon_256.png" },
  @{ Src = "$root\assets\logo.svg"; Rel = "assets/logo.svg" }
)

$rawStream = [System.IO.MemoryStream]::new()
$bw = [System.IO.BinaryWriter]::new($rawStream)
$bw.Write([uint32]$files.Count)

foreach ($f in $files) {
  if (-not (Test-Path $f.Src)) {
    throw "Missing file for installer payload: $($f.Src)"
  }
  $pathBytes = [System.Text.Encoding]::UTF8.GetBytes($f.Rel)
  $data = [System.IO.File]::ReadAllBytes($f.Src)
  $bw.Write([uint16]$pathBytes.Length)
  $bw.Write($pathBytes)
  $bw.Write([uint64]$data.LongLength)
  $bw.Write($data)
}
$bw.Flush()
$rawBytes = $rawStream.ToArray()
$bw.Dispose()
$rawStream.Dispose()

$outDir = Split-Path -Parent $OutFile
if ($outDir) { New-Item -ItemType Directory -Force -Path $outDir | Out-Null }

$fs = [System.IO.File]::Create($OutFile)
$ds = [System.IO.Compression.DeflateStream]::new($fs, [System.IO.Compression.CompressionLevel]::Optimal)
$ds.Write($rawBytes, 0, $rawBytes.Length)
$ds.Dispose()
$fs.Dispose()

$packedLen = (Get-Item $OutFile).Length
Write-Host ("Packed {0} files ({1} raw -> {2} deflated bytes) to {3}" -f $files.Count, $rawBytes.Length, $packedLen, $OutFile)
