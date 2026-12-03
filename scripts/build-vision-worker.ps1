param(
  [Parameter(Mandatory = $true)][string]$PythonExecutable,
  [Parameter(Mandatory = $true)][string]$ModelRoot,
  [string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$sidecarRoot = Join-Path $projectRoot 'sidecars/vision'
$sourceHashes = [ordered]@{}
foreach ($source in @('worker.py', 'self_test.py', 'worker.spec', 'requirements-build.txt', 'smoke_test.py', 'build_inventory.py', 'models.json')) {
  $sourceHashes[$source] = (Get-FileHash -LiteralPath (Join-Path $sidecarRoot $source) -Algorithm SHA256).Hash.ToLowerInvariant()
}
$models = Get-Content -LiteralPath (Join-Path $sidecarRoot 'models.json') -Raw | ConvertFrom-Json
$modelPath = (Resolve-Path -LiteralPath $ModelRoot).Path
foreach ($component in $models.PSObject.Properties) {
  foreach ($file in $component.Value.files.PSObject.Properties) {
    $path = Join-Path (Join-Path $modelPath $component.Name) $file.Name
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $file.Value) { throw "OCR artifact checksum mismatch: $($component.Name)/$($file.Name)" }
  }
}
$destination = if ($OutputDirectory) { [System.IO.Path]::GetFullPath($OutputDirectory) } else { Join-Path $projectRoot 'src-tauri/resources/vision' }
if (Test-Path -LiteralPath $destination) { throw 'A vision bundle already exists. Preserve it and choose an explicit replacement workflow.' }
# Paddle includes deeply nested assets; avoid Windows MAX_PATH failures when
# contributors check out under long OneDrive/project paths.
$buildRoot = Join-Path ([System.IO.Path]::GetTempPath()) ('arthai-ocr-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $buildRoot | Out-Null
$env:PADDLE_PDX_DISABLE_MODEL_SOURCE_CHECK = 'True'
$env:HF_HUB_OFFLINE = '1'
& $PythonExecutable -m pip check
if ($LASTEXITCODE -ne 0) { throw 'The contributor runtime has inconsistent dependencies.' }
& $PythonExecutable -m PyInstaller --noconfirm --distpath (Join-Path $buildRoot 'dist') --workpath (Join-Path $buildRoot 'build') (Join-Path $sidecarRoot 'worker.spec')
if ($LASTEXITCODE -ne 0) { throw 'Vision bundle build failed.' }
foreach ($source in $sourceHashes.Keys) {
  if ((Get-FileHash -LiteralPath (Join-Path $sidecarRoot $source) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sourceHashes[$source]) { throw 'Worker source changed during the build. Rebuild before installing resources.' }
}
$bundle = Join-Path $buildRoot 'dist/arthai-vision-worker'
$workerName = if ($IsWindows) { 'arthai-vision-worker.exe' } else { 'arthai-vision-worker' }
& $PythonExecutable (Join-Path $sidecarRoot 'smoke_test.py') --models $modelPath --worker (Join-Path $bundle $workerName)
if ($LASTEXITCODE -ne 0) { throw 'Packaged OCR failed its real-image smoke test. Nothing was installed into app resources.' }
& $PythonExecutable (Join-Path $sidecarRoot 'build_inventory.py') --output (Join-Path $bundle 'attribution')
if ($LASTEXITCODE -ne 0) { throw 'Dependency inventory failed. Nothing was installed into app resources.' }
Copy-Item -LiteralPath (Join-Path $sidecarRoot 'models.json') -Destination (Join-Path $bundle 'attribution/model-provenance.json')
[System.IO.File]::WriteAllText((Join-Path $bundle 'attribution/source-hashes.json'), ($sourceHashes | ConvertTo-Json))
Copy-Item -LiteralPath $bundle -Destination $destination -Recurse
Copy-Item -LiteralPath $modelPath -Destination (Join-Path $destination 'models') -Recurse
Write-Host 'Prepared a smoke-tested local OCR bundle. Complete the transitive license/SBOM review before release.'
