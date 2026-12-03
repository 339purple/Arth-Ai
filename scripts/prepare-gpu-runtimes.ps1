param([ValidateSet('windows-x64','macos-arm64','macos-x64','linux-x64')][string]$Target = 'windows-x64')
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$cache = Join-Path $project '.toolchain/gpu-downloads'
$resources = Join-Path $project 'src-tauri/resources/backends'
$curl = if ($IsWindows) { 'curl.exe' } else { 'curl' }
New-Item -ItemType Directory -Force $cache, $resources | Out-Null
# Exact upstream b11146 release asset SHA-256 digests. Never download models here.
$artifacts = @{
  'windows-x64' = @(
    @('cpu','llama-b11146-bin-win-cpu-x64.zip','14cf1303ca9ac3abd94816850532f9f9a69ac66fbaca3776fc6f9061c2fac1d1'),
    @('vulkan','llama-b11146-bin-win-vulkan-x64.zip','55a378aa095b466979d85075234f66d7655c7a7483222af0c006c0e55b4d7bd6'),
    @('cuda','llama-b11146-bin-win-cuda-12.4-x64.zip','3c806a6ceccc3dae1c743ceb1a1fb2cce5b76f40bfbd4c6b7b8afb6ef45a5807'),
    @('cuda','cudart-llama-bin-win-cuda-12.4-x64.zip','8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded7e32ae1d6'))
  'macos-arm64' = @(,@('metal','llama-b11146-bin-macos-arm64.tar.gz','1ad3f9eff80edb9dbef4259ad564d1720612ef7eea48fa4afed0e54f5f3d5711'))
  'macos-x64' = @(,@('metal','llama-b11146-bin-macos-x64.tar.gz','305f0e3a17d2c01eb205cd0a62128357f1ec3b55329cb084d94e5ec0115d7a3b'))
  'linux-x64' = @(
    @('cpu','llama-b11146-bin-ubuntu-x64.tar.gz','c150306eb16b5ab696f76a8bdf810c35fd98a24e82158742e6fa28f420ff8410'),
    @('vulkan','llama-b11146-bin-ubuntu-vulkan-x64.tar.gz','d3ce40fce7403cc93bcf5718fc46c6efb61ed9709f8e5d9f10c86bf0e30e8fb3'))
}
foreach ($artifact in $artifacts[$Target]) {
  $backend, $name, $hash = $artifact
  $archive = Join-Path $cache $name
  if (-not (Test-Path -LiteralPath $archive)) {
    & $curl -fL --retry 3 -o $archive "https://github.com/ggml-org/llama.cpp/releases/download/b11146/$name"
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $name" }
  }
  if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) { throw "Checksum mismatch: $name" }
  $unpack = Join-Path $cache ($name + '.extracted')
  New-Item -ItemType Directory -Force $unpack | Out-Null
  if ($name.EndsWith('.zip')) {
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
      $boundary = [IO.Path]::GetFullPath($unpack) + [IO.Path]::DirectorySeparatorChar
      foreach ($entry in $zip.Entries) {
        if (-not [IO.Path]::GetFullPath((Join-Path $unpack $entry.FullName)).StartsWith($boundary,[StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe archive path' }
        if ((($entry.ExternalAttributes -shr 16) -band 0xF000) -eq 0xA000) { throw 'Archive symlink not allowed' }
      }
    } finally { $zip.Dispose() }
    Expand-Archive -LiteralPath $archive -DestinationPath $unpack -Force
  } else {
    # Pinned upstream archive, not arbitrary user input. Preserve its relative library layout.
    & tar -xzf $archive -C $unpack
    if ($LASTEXITCODE -ne 0) { throw 'Archive extraction failed' }
  }
  $destination = if ($backend -eq 'cpu') { Split-Path -Parent $resources } else { Join-Path $resources $backend }
  New-Item -ItemType Directory -Force $destination | Out-Null
  if ($name.EndsWith('.zip')) {
    Get-ChildItem -LiteralPath $unpack -Recurse -File | Where-Object { $_.Name -eq 'llama-server.exe' -or $_.Extension -eq '.dll' -or $_.Name -match 'LICENSE|NOTICE|EULA' } | ForEach-Object {
      $output = Join-Path $destination $_.Name
      if ((Test-Path -LiteralPath $output) -and (Get-FileHash -LiteralPath $output).Hash -ne (Get-FileHash -LiteralPath $_.FullName).Hash) { throw "Existing runtime differs: $output" }
      Copy-Item -LiteralPath $_.FullName -Destination $output
    }
  } else {
    $server = Get-ChildItem -LiteralPath $unpack -Recurse -File -Filter 'llama-server' | Select-Object -First 1
    if (-not $server) { throw 'Missing llama-server' }
    Copy-Item -Path (Join-Path $server.DirectoryName '*') -Destination $destination -Recurse -Force
    & chmod +x (Join-Path $destination 'llama-server')
    if ($backend -eq 'metal') {
      # This same native Metal build also implements CPU mode (--device none).
      Copy-Item -Path (Join-Path $server.DirectoryName '*') -Destination (Split-Path -Parent $resources) -Recurse -Force
    }
  }
  Write-Output "Verified and prepared $Target/$backend : $hash"
}
