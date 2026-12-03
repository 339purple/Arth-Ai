param(
  [Parameter(Mandatory = $true)][string]$ArchiveUrl,
  [Parameter(Mandatory = $true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Sha256
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$resourceRoot = Join-Path $projectRoot 'src-tauri/resources'
$temporaryRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("arthai-llama-" + [guid]::NewGuid())
$archiveName = [System.IO.Path]::GetFileName(([uri]$ArchiveUrl).AbsolutePath)
$archivePath = Join-Path $temporaryRoot $archiveName
$extractPath = Join-Path $temporaryRoot 'extracted'

New-Item -ItemType Directory -Force -Path $temporaryRoot, $extractPath, $resourceRoot | Out-Null
try {
  Invoke-WebRequest -Uri $ArchiveUrl -OutFile $archivePath
  $actualHash = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actualHash -ne $Sha256.ToLowerInvariant()) { throw "llama.cpp archive hash mismatch. Expected $Sha256, received $actualHash." }

  if ($archiveName.EndsWith('.zip')) {
    $zip = [System.IO.Compression.ZipFile]::OpenRead($archivePath)
    try {
      $boundary = [System.IO.Path]::GetFullPath($extractPath) + [System.IO.Path]::DirectorySeparatorChar
      foreach ($entry in $zip.Entries) {
        $target = [System.IO.Path]::GetFullPath((Join-Path $extractPath $entry.FullName))
        if (-not $target.StartsWith($boundary, [StringComparison]::OrdinalIgnoreCase)) { throw 'Unsafe archive path.' }
        if ((($entry.ExternalAttributes -shr 16) -band 0xF000) -eq 0xA000) { throw 'Archive links are not allowed.' }
      }
    } finally { $zip.Dispose() }
    Expand-Archive -LiteralPath $archivePath -DestinationPath $extractPath
  } elseif ($archiveName.EndsWith('.tar.gz')) {
    & tar -xzf $archivePath -C $extractPath
    if ($LASTEXITCODE -ne 0) { throw 'Unable to extract the llama.cpp archive.' }
  } else { throw 'Only .zip and .tar.gz archives are accepted.' }

  $server = Get-ChildItem -LiteralPath $extractPath -Recurse -File | Where-Object { $_.Name -in @('llama-server', 'llama-server.exe') } | Select-Object -First 1
  if (-not $server) { throw 'The verified archive did not contain llama-server.' }
  Get-ChildItem -LiteralPath $server.DirectoryName -File | Where-Object { $_.Name -eq $server.Name -or $_.Extension -in @('.dll','.so','.dylib') -or $_.Name -match 'LICENSE|NOTICE' } | ForEach-Object {
    $destination = Join-Path $resourceRoot $_.Name
    if ((Test-Path -LiteralPath $destination) -and (Get-FileHash -LiteralPath $destination).Hash -ne (Get-FileHash -LiteralPath $_.FullName).Hash) { throw "Existing runtime differs: $destination" }
    Copy-Item -LiteralPath $_.FullName -Destination $destination
  }
  if ($server.Name -eq 'llama-server') { & chmod +x (Join-Path $resourceRoot 'llama-server') }
  Write-Host "Prepared verified llama.cpp sidecar from $ArchiveUrl"
} finally {
  $resolvedTemp = [System.IO.Path]::GetFullPath($temporaryRoot)
  $expectedParent = [System.IO.Path]::GetFullPath([System.IO.Path]::GetTempPath()).TrimEnd('\','/')
  if ([System.IO.Path]::GetDirectoryName($resolvedTemp) -ne $expectedParent -or [System.IO.Path]::GetFileName($resolvedTemp) -notmatch '^arthai-llama-[0-9a-f-]{36}$') { throw 'Unsafe cleanup path.' }
  if (Test-Path -LiteralPath $resolvedTemp) { Remove-Item -LiteralPath $resolvedTemp -Recurse -Force }
}
