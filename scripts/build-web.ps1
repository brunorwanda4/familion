#!/usr/bin/env pwsh
$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$RuntimeDir = Join-Path $RootDir "web\public\runtime"
$TempDir = Join-Path $RootDir "target\wasm-web-dist"
$MaxTotalBytes = 32 * 1024 * 1024 # 32 MB budget

Write-Host "==> Building umuryango-app for wasm32-unknown-unknown (profile: web)..."
Push-Location $RootDir
try {
    # gpui-pre-web pulls wasm_thread which uses #![feature(stdarch_wasm_atomic_wait)]
    $env:RUSTC_BOOTSTRAP = "1"
    cargo rustc --package umuryango-app --no-default-features --lib `
        --target wasm32-unknown-unknown --profile web `
        -- -C link-arg=-zstack-size=8388608
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
finally {
    Pop-Location
}

$RawWasm = Join-Path $RootDir "target\wasm32-unknown-unknown\web\umuryango_app.wasm"
if (-not (Test-Path $RawWasm)) {
    throw "Expected WASM artifact not found at $RawWasm"
}

if (Test-Path $TempDir) { Remove-Item -Recurse -Force $TempDir }
New-Item -ItemType Directory -Path $TempDir -Force | Out-Null

Write-Host "==> Running wasm-bindgen..."
wasm-bindgen $RawWasm --out-dir $TempDir --target web --no-typescript
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$BindgenWasm = Join-Path $TempDir "umuryango_app_bg.wasm"
$BindgenJs = Join-Path $TempDir "umuryango_app.js"

if (Get-Command wasm-opt -ErrorAction SilentlyContinue) {
    Write-Host "==> Optimizing WASM with wasm-opt -Oz --all-features..."
    $OptWasm = Join-Path $TempDir "umuryango_app_bg.opt.wasm"
    wasm-opt -Oz --all-features $BindgenWasm -o $OptWasm
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Move-Item -Force $OptWasm $BindgenWasm
}
else {
    Write-Host "==> wasm-opt not found; skipping Binaryen optimization."
}

# Compute 8-char SHA-256 hash of final .wasm
$HashHex = (Get-FileHash -Path $BindgenWasm -Algorithm SHA256).Hash.ToLowerInvariant().Substring(0, 8)
$HashedWasmName = "web_${HashHex}_bg.wasm"
$HashedJsName = "web_${HashHex}.js"

# Rewrite internal .wasm reference in generated JS glue
$JsContent = Get-Content -Path $BindgenJs -Raw -Encoding UTF8
$JsContent = $JsContent.Replace("umuryango_app_bg.wasm", $HashedWasmName)
Set-Content -Path $BindgenJs -Value $JsContent -NoNewline -Encoding UTF8

# Prepare output directory and remove stale hashed artifacts
New-Item -ItemType Directory -Path $RuntimeDir -Force | Out-Null
Get-ChildItem -Path $RuntimeDir -Filter "web_*" -ErrorAction SilentlyContinue | Remove-Item -Force

$OutWasm = Join-Path $RuntimeDir $HashedWasmName
$OutJs = Join-Path $RuntimeDir $HashedJsName
Copy-Item -Force $BindgenWasm $OutWasm
Copy-Item -Force $BindgenJs $OutJs

# Read workspace version from Cargo.toml
$CargoToml = Get-Content -Path (Join-Path $RootDir "Cargo.toml") -Raw
$Version = "0.1.0"
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
}

$WasmBytes = (Get-Item $OutWasm).Length
$JsBytes = (Get-Item $OutJs).Length
$TotalBytes = $WasmBytes + $JsBytes

# Measure gzip and brotli sizes using .NET compression streams
$RawData = [System.IO.File]::ReadAllBytes($OutWasm)
$GzStream = New-Object System.IO.MemoryStream
$Gzip = New-Object System.IO.Compression.GZipStream($GzStream, [System.IO.Compression.CompressionLevel]::Optimal)
$Gzip.Write($RawData, 0, $RawData.Length)
$Gzip.Close()
$GzipBytes = $GzStream.ToArray().Length
$GzStream.Dispose()

$BrotliBytes = $null
if ([Type]::GetType("System.IO.Compression.BrotliStream, System.IO.Compression.Brotli")) {
    $BrStream = New-Object System.IO.MemoryStream
    $Brotli = New-Object System.IO.Compression.BrotliStream($BrStream, [System.IO.Compression.CompressionLevel]::Optimal)
    $Brotli.Write($RawData, 0, $RawData.Length)
    $Brotli.Close()
    $BrotliBytes = $BrStream.ToArray().Length
    $BrStream.Dispose()
}

# Write build.json manifest
$BuildInfo = [ordered]@{
    version   = $Version
    js        = $HashedJsName
    wasm      = $HashedWasmName
    wasmBytes = $WasmBytes
    builtAt   = (Get-Date).ToUniversalTime().ToString("o")
}
$BuildJsonPath = Join-Path $RuntimeDir "build.json"
$BuildInfo | ConvertTo-Json | Set-Content -Path $BuildJsonPath -Encoding UTF8

Write-Host ""
Write-Host "==> Web runtime built successfully:"
Write-Host ("    JS:     {0} ({1:N2} KB)" -f $HashedJsName, ($JsBytes / 1KB))
Write-Host ("    WASM:   {0} ({1:N2} MB raw)" -f $HashedWasmName, ($WasmBytes / 1MB))
Write-Host ("    Gzip:   {0:N2} MB" -f ($GzipBytes / 1MB))
if ($null -ne $BrotliBytes) {
    Write-Host ("    Brotli: {0:N2} MB" -f ($BrotliBytes / 1MB))
}
Write-Host ("    Manifest: {0}" -f $BuildJsonPath)

if ($TotalBytes -gt $MaxTotalBytes) {
    throw ("Runtime assets ({0:N2} MB) exceed size budget of {1:N2} MB!" -f ($TotalBytes / 1MB), ($MaxTotalBytes / 1MB))
}
